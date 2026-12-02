//! One bounded read-only root search before any root-bound custody is opened.
//! Discovery never grants a designation permit and never runs during recovery.
use super::{
    Binding, CONNECT_BYTES, Capture, Config, DfmcpError, Digest32, ErrorCode, GameTick,
    MapCoord, MapCuboid, Mode, OperationContext, RESPONSE_BYTES, Result, TreeRpc, TurnWork,
    denied, error,
};
use dfmcp_core::{Capability, RiskTier};
use dfmcp_adapter::tree_harvest::approach::Model;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const CONFIG_SCHEMA: &str = "dfmcp.tree-harvest-search-mcp-development/1";
const REPORT_SCHEMA: &str = "dfmcp.tree-root-search/1";
const REPORT_DETAIL: &str = "tree_root_search_report";
const MAX_ROOTS: u32 = 32;
const MAX_REPORT_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug)]
pub(super) struct Domain {
    pub(super) origin: [u32; 3],
    pub(super) extent: [u32; 3],
    last: [u32; 3],
    count: u32,
}
impl Domain {
    pub(super) fn new(
        origin: [u32; 3],
        extent: [u32; 3],
        dimensions: [u32; 3],
        scope: MapCuboid,
    ) -> Result<Self> {
        if dimensions.iter().any(|n| !(1..=32768).contains(n)) {
            return Err(denied("tree search requires bounded positive map dimensions"));
        }
        let count = extent
            .iter()
            .try_fold(1u32, |total, n| total.checked_mul(*n))
            .filter(|n| (1..=MAX_ROOTS).contains(n))
            .ok_or_else(|| denied("tree search requires 1..32 positive root combinations"))?;
        let mut last = origin;
        for axis in 0..3 {
            last[axis] = origin[axis]
                .checked_add(extent[axis] - 1)
                .filter(|end| *end < dimensions[axis])
                .ok_or_else(|| denied("tree root-search domain exceeds the pinned map"))?;
        }
        let area = MapCuboid::new(
            MapCoord::new(origin[0] as i32, origin[1] as i32, origin[2] as i32),
            MapCoord::new(last[0] as i32, last[1] as i32, last[2] as i32),
        )?;
        if !scope.contains_cuboid(area) {
            return Err(denied("tree root-search domain must fit the host effect ceiling"));
        }
        Ok(Self { origin, extent, last, count })
    }

    pub(super) fn contains(&self, root: [u32; 3]) -> bool {
        (0..3).all(|axis| (self.origin[axis]..=self.last[axis]).contains(&root[axis]))
    }

    fn roots(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        (self.origin[2]..=self.last[2]).flat_map(move |z| {
            (self.origin[1]..=self.last[1])
                .flat_map(move |y| (self.origin[0]..=self.last[0]).map(move |x| [x, y, z]))
        })
    }

    fn native_allowance(&self, context: &OperationContext) -> Result<u64> {
        if self.count > context.budget.max_entities {
            return Err(error(ErrorCode::BudgetExceeded, "tree search root allowance exhausted"));
        }
        // One handshake connection, every candidate, and one exact winner reread.
        Ok((u64::from(self.count) + 2) * CONNECT_BYTES)
    }
}

pub(super) struct Outcome {
    pub(super) selected: Option<Capture>,
    pub(super) report: Value,
}

/// Only the existing read is exposed to the selection algorithm.
trait Source {
    fn binding(&self) -> &Binding;
    fn registry(&self) -> (bool, u64);
    fn observe(&mut self, root: [u32; 3], context: &OperationContext) -> Result<Capture>;
}
impl Source for TreeRpc {
    fn binding(&self) -> &Binding {
        TreeRpc::binding(self)
    }
    fn registry(&self) -> (bool, u64) {
        (self.unresolved, self.retained_records())
    }
    fn observe(&mut self, root: [u32; 3], context: &OperationContext) -> Result<Capture> {
        TreeRpc::observe(self, root, context)
    }
}

impl Config {
    pub(super) fn discover_root(
        &self,
        work: &mut TurnWork,
        context: &OperationContext,
        mode: Mode,
    ) -> Result<Outcome> {
        let domain = self.root_search.as_ref().ok_or_else(|| denied("tree search is not configured"))?;
        if !self.input.initialize || mode != Mode::Control {
            return Err(denied("retained tree custody cannot discover a replacement root"));
        }
        let allowance = domain.native_allowance(context)?;
        let staging_allowance = if let Some(policy) = &self.staging {
            policy.preflight(context)?;
            super::staging::WORK_BYTES
        } else { 0 };
        // Preflight the complete opening before contact, including Tree journal,
        // final ACK verification, entropy, bounded publication and optional clock.
        // The 32-root maximum fits the existing 512 MiB profile ceiling.
        let after = staging_allowance + 64 * 1024 * 1024 + 32 + RESPONSE_BYTES
            + if self.has_clock() {
                6 * dfmcp_adapter::tree_harvest::clock::VIEW_BYTES
            } else {
                0
            };
        if work.left < allowance + after {
            return Err(error(ErrorCode::BudgetExceeded, "complete tree search and opening exceed the remaining allowance"));
        }
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], Some(self.binding.read_scope()?))?;
        context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], Some(self.binding.read_scope()?))?;
        context.authorize(Capability::Plan, RiskTier::Irreversible, &[], Some(self.scope))?;
        self.project_effect_deadline(context.anchor.tick.get())?;
        work.reserve(context, allowance)?;
        work.reserve(context, staging_allowance)?;
        let mut current = context.clone();
        let mut approach = if self.staging.is_some() {
            let before = self.staging_map(work, &current)?;
            current.anchor.tick = GameTick(current.anchor.tick.get().max(before.tick().get()));
            Some(self.staging_model(before, work, &current)
                .map_err(|cause| retain_tick(cause, current.anchor.tick.get()))?)
        } else { None };
        let result = (|| {
            // Recompute remaining wall time after Map acquisition. Its work and
            // every Tree read were prepaid before the first native connection.
            let mut opening = work.reserve(&current, 0)?;
            opening.budget.max_bytes = allowance;
            let mut source = self.connect(&opening, mode)?;
            let result = if let Some(model) = approach.as_mut() {
                scan_with_approach(
                    self, domain, &mut source, &current, work,
                    allowance - CONNECT_BYTES, Some(model), &|| self.current(),
                )
            } else {
                scan(self, domain, &mut source, &current, work, allowance - CONNECT_BYTES)
            };
            source.fence();
            drop(source);
            let mut outcome = result?;
            if let Some(model) = &approach {
                let after = self.staging_map(work, &current)?;
                current.anchor.tick = GameTick(current.anchor.tick.get().max(after.tick().get()));
                super::staging::verify_bracket(model.observation(), &after)?;
                outcome.report["staging_source"]["equal_map_endpoints_verified"] = json!(true);
                outcome.report["staging_source"]["map_observation_reads"] = json!(2);
                // The completed bracket is still only historical opening
                // evidence. It is never a retained current route precondition.
                outcome.report["staging_source"]["atomic_snapshot_proven"] = json!(false);
                check_report_size(&outcome.report)?;
            }
            self.current()?;
            work.reserve(&current, 0)?;
            Ok(outcome)
        })();
        result.map_err(|cause| retain_tick(cause, current.anchor.tick.get()))
    }
}

fn same_frontier(first: &Capture, next: &Capture) -> bool {
    first.source == next.source
        && first.generation == next.generation
        && first.dimensions == next.dimensions
        && first.sequence == next.sequence
        && first.tick == next.tick
        && first.next_item == next.next_item
        && first.paused == next.paused
}

struct Scanner<'a, S> {
    config: &'a Config,
    source: &'a mut S,
    initial: &'a OperationContext,
    work: &'a mut TurnWork,
    remaining: u64,
    high_tick: u64,
    binding: Binding,
    registry: (bool, u64),
    first: Option<Capture>,
    reads: u32,
    captures_digest: Digest32,
    approach: Option<&'a mut Model>,
    checkpoint: &'a dyn Fn() -> Result<()>,
}
impl<S: Source> Scanner<'_, S> {
    fn guard_work(&mut self) -> Result<()> {
        let mut current = self.initial.clone();
        current.anchor.tick = GameTick(self.high_tick);
        (self.checkpoint)()?;
        self.work.reserve(&current, 0)?;
        Ok(())
    }

    fn read(&mut self, root: [u32; 3]) -> Result<Capture> {
        self.guard_work()?;
        let mut current = self.work.reserve(self.initial, 0)?;
        current.anchor.tick = GameTick(self.high_tick);
        current.budget.max_bytes = self.remaining;
        self.remaining = self.remaining.checked_sub(CONNECT_BYTES).ok_or_else(|| {
            error(ErrorCode::BudgetExceeded, "tree search consumed its prepaid capture allowance")
        })?;
        let capture = self.source.observe(root, &current)?;
        self.high_tick = self.high_tick.max(capture.tick);
        self.reads += 1;
        // Capture has public projections; the exact decoded bytes remain the authority.
        if Capture::decode(capture.bytes())? != capture {
            return Err(denied("tree search capture differs from its canonical bytes"));
        }
        self.config.binding.capture(&capture)?;
        if capture.root != root
            || capture.tick < self.initial.anchor.tick.get()
            || !capture.paused
            || self.source.binding() != &self.binding
            || self.source.registry() != self.registry
            || self.first.as_ref().is_some_and(|first| !same_frontier(first, &capture))
        {
            return Err(error(ErrorCode::StaleAnchor, "tree source, root or registry changed during search"));
        }
        current.anchor.tick = GameTick(self.high_tick);
        current.authorize(Capability::Plan, RiskTier::Irreversible, &[], Some(self.config.scope))?;
        self.config.project_effect_deadline(self.high_tick)?;
        self.work.reserve(&current, 0)?;
        (self.checkpoint)()?;
        if let Some(model) = &mut self.approach {
            let work = &mut *self.work;
            let checkpoint = self.checkpoint;
            model.verify(&capture, &self.binding, || {
                checkpoint()?;
                work.reserve(&current, 0)?;
                Ok(())
            })?;
        }
        if self.first.is_none() {
            self.first = Some(capture.clone());
        }
        let mut witness = b"dfmcp-tree-root-search-captures/1".to_vec();
        witness.extend_from_slice(self.captures_digest.as_bytes());
        witness.extend_from_slice(capture.witness().as_bytes());
        self.captures_digest = Digest32::of_bytes(&witness);
        Ok(capture)
    }
}

fn unknown_eligibility(capture: &Capture) -> bool {
    capture.root_presence != 2 || (capture.mature && !capture.complete)
}

fn blockers(config: &Config, capture: &Capture) -> Result<Vec<&'static str>> {
    let mut reasons = Vec::new();
    if !capture.eligible() {
        reasons.push("native_offer_ineligible");
        if capture.root_presence != 2 {
            reasons.push("root_not_visible");
        } else if !capture.mature {
            reasons.push("not_a_mature_tree");
        } else {
            if !capture.complete {
                reasons.push("native_readiness_incomplete");
            }
            if !capture.alive {
                reasons.push("tree_not_alive");
            }
            if capture.existing_job {
                reasons.push("existing_felling_job");
            }
            if !capture.workers.iter().any(|worker| worker.eligible()) {
                reasons.push("no_observed_eligible_woodcutter");
            }
            if !capture.tools.iter().any(|tool| tool.offered()) {
                reasons.push("no_observed_axe_offer");
            }
        }
    } else {
        let effect = capture.effect_scope()?;
        if !config.scope.contains_cuboid(effect) {
            reasons.push("tree_effect_exceeds_host_scope");
        }
        if config.protected.iter().any(|area| dfmcp_core::cuboids_intersect(area, &effect)) {
            reasons.push("tree_effect_intersects_protected_region");
        }
    }
    Ok(reasons)
}

fn scan(
    config: &Config,
    domain: &Domain,
    source: &mut impl Source,
    context: &OperationContext,
    work: &mut TurnWork,
    remaining: u64,
) -> Result<Outcome> {
    scan_with_approach(config, domain, source, context, work, remaining, None, &|| Ok(()))
}

#[allow(clippy::too_many_arguments)]
fn scan_with_approach(
    config: &Config,
    domain: &Domain,
    source: &mut impl Source,
    context: &OperationContext,
    work: &mut TurnWork,
    remaining: u64,
    approach: Option<&mut Model>,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<Outcome> {
    let binding = source.binding().clone();
    let registry = source.registry();
    if binding != config.binding || registry.0 || registry.1 >= 64 {
        return Err(denied("tree discovery requires its pinned source and an available native registry"));
    }
    let mut policy = json!({
        "root_origin":domain.origin, "root_extent":domain.extent,
        "root_order":"z_then_y_then_x", "scope":config.input.scope,
        "protected":config.input.protected,
    });
    if let Some(model) = &approach {
        let staging = config.staging.as_ref().ok_or_else(|| denied("unconfigured Tree staging model"))?;
        policy["staging"] = staging.policy();
        policy["staging"]["map_source_sha256"] = json!(model.observation().source_digest()?.to_hex());
    } else if config.staging.is_some() {
        return Err(denied("configured Tree staging cannot bypass its Map model"));
    }
    let policy_digest = Digest32::of_bytes(policy.to_string().as_bytes());
    let mut scanner = Scanner {
        config, source, initial:context, work, remaining,
        high_tick:context.anchor.tick.get(), binding, registry,
        first:None, reads:0, captures_digest:policy_digest, approach, checkpoint,
    };
    let result = (|| {
        let mut selected = None;
        let mut checked = 0u32;
        let mut unknown = 0u32;
        let mut rejected: BTreeMap<&'static str, u32> = BTreeMap::new();
        for root in domain.roots() {
            let capture = scanner.read(root)?;
            checked += 1;
            unknown += u32::from(unknown_eligibility(&capture));
            let reasons = blockers(config, &capture)?;
            if !reasons.is_empty() {
                for reason in reasons {
                    *rejected.entry(reason).or_default() += 1;
                }
                continue;
            }
            scanner.guard_work()?;
            let approach_blocker = match &mut scanner.approach {
                Some(model) => model.blocker(&capture)?,
                None => None,
            };
            scanner.guard_work()?;
            if let Some(blocker) = approach_blocker {
                *rejected.entry(blocker).or_default() += 1;
                continue;
            }
            let confirmed = scanner.read(root)?;
            if confirmed != capture {
                return Err(error(ErrorCode::StaleAnchor, "selected tree changed before confirmation"));
            }
            selected = Some(confirmed);
            break;
        }
        let first = scanner.first.as_ref().ok_or_else(|| denied("empty tree search domain"))?;
        let mut report = json!({
            "schema":REPORT_SCHEMA, "profile":"tree-harvest/1.21",
            "status":if selected.is_some() {"root_found"} else {"no_eligible_root_observed"},
            "root_origin":domain.origin, "root_extent":domain.extent, "root_order":"z_then_y_then_x",
            "roots_examined":checked, "total_roots":domain.count, "observation_reads":scanner.reads,
            "unknown_eligibility_roots":unknown, "examined_eligibility_complete":unknown == 0,
            "entire_domain_examined":checked == domain.count,
            "complete_negative":selected.is_none() && checked == domain.count && unknown == 0,
            "rejected_root_counts":rejected,
            "selected_root":selected.as_ref().map(|capture|capture.root),
            "selected_witness":selected.as_ref().map(|capture|capture.witness().to_hex()),
            "policy_sha256":policy_digest.to_hex(), "capture_chain_sha256":scanner.captures_digest.to_hex(),
            "prepaid_native_byte_work":(u64::from(domain.count)+2)*CONNECT_BYTES,
            "source":{
                "endpoint":scanner.binding.endpoint.to_string(),
                "df_version":scanner.binding.df_version, "dfhack_version":scanner.binding.dfhack_version,
                "world_folder":first.source.folder(), "site_id":first.source.site(),
                "generation":first.generation, "map_dimensions":first.dimensions,
                "tick":first.tick, "intervention_sequence":first.sequence, "next_item_id":first.next_item,
                "paused":true, "native_unresolved":registry.0, "native_retained_records":registry.1
            },
            "read_only":true, "game_mutation_dispatched":false, "custody_created_by_search":false,
            "negative_scope":"only this bounded root domain, observed native readiness and the configured host effect/protected policy during this opening",
            "evidence_scope":"historical opening observations; every later operation retains and rereads the selected root",
            "stable_plant_identity_proven":false, "felling_or_supply_proven":false,
        });
        scanner.guard_work()?;
        if let Some(model) = &mut scanner.approach {
            let map = model.observation();
            let coverage = model.coverage();
            report["staging_source"] = json!({
                "policy":config.staging.as_ref().ok_or_else(|| denied("missing staging policy"))?.policy(),
                "map_source_sha256":map.source_digest()?.to_hex(),
                "map_payload_sha256":Digest32::of_bytes(&map.encode_payload()?).to_hex(),
                "map_generation":map.bridge_generation,
                "map_observation_reads":1, "equal_map_endpoints_verified":false,
                "coverage":{"tiles":coverage.tiles,"visible":coverage.visible,"hidden":coverage.hidden,
                    "missing":coverage.missing,"modeled_route_tiles":coverage.modeled_route_tiles,
                    "excluded_visible_tiles":coverage.excluded_visible_tiles},
                "atomic_snapshot_proven":false,"continuous_stability_proven":false,
            });
            report["native_tree_evidence_complete"] = json!(unknown == 0);
            report["complete_observed_model_negative"] = report["complete_negative"].clone();
            report["complete_negative"] = json!(false);
            report["negative_scope"] = json!("only inspected native-ready roots with a route in this bounded observed floor/stair model; no game-unreachability or future-safety claim");
            report["staging_approach"] = match selected.as_ref() {
                Some(capture) => {
                    let route = model.selected(capture)?;
                    json!({
                        "staging":route.staging,"tree_root":route.tree_root,"designation":route.designation,
                        "stance":route.stance,"steps":route.steps,"path":route.path,
                        "tree_witness":route.tree_witness.to_hex(),
                        "map_source_sha256":route.map_source_digest.to_hex(),
                        "map_payload_sha256":route.map_payload_digest.to_hex(),
                        "policy_sha256":route.policy_digest.to_hex(),
                        "path_witness":route.path_witness.to_hex(),
                        "witness_schema":"dfmcp-tree-staging-approach-rust/1",
                        "native_staging_pathfinding_proven":false,"haul_route_proven":false,
                        "harvest_completion_proven":false,"route_currently_verified_after_opening":false,
                    })
                }
                None => Value::Null,
            };
            report["staging_source"]["model_work_units"] = json!(model.work_units());
            report["prepaid_staging_byte_work"] = json!(super::staging::WORK_BYTES);
        }
        check_report_size(&report)?;
        scanner.guard_work()?;
        Ok(Outcome { selected, report })
    })();
    result.map_err(|cause| retain_tick(cause, scanner.high_tick))
}

fn check_report_size(report: &Value) -> Result<()> {
    if report.to_string().len() > MAX_REPORT_BYTES {
        return Err(error(ErrorCode::BudgetExceeded, "complete tree search report exceeds its publication bound"));
    }
    Ok(())
}

/// A failed entered read still narrows the caller's consumed game-time floor.
/// Preserve an adapter's greater floor, including an error after decoding.
pub(super) fn retain_tick(cause: DfmcpError, tick: u64) -> DfmcpError {
    let high = cause.details.iter()
        .filter(|(key, _)| key == "consumed_tree_tick")
        .filter_map(|(_, value)| value.parse::<u64>().ok())
        .fold(tick, u64::max);
    cause.with_detail("consumed_tree_tick", high.to_string())
}

pub(super) fn no_candidate(report: &Value) -> DfmcpError {
    retain_tick(
        error(ErrorCode::AdapterRejected, "no eligible tree root observed in the configured domain")
            .with_detail(REPORT_DETAIL, report.to_string()),
        report["source"]["tick"].as_u64().unwrap_or(0),
    )
}

pub(super) fn retain_opening_failure(mut cause: DfmcpError, report: Option<&Value>) -> DfmcpError {
    if let Some(report) = report {
        let mut report = report.clone();
        report["status"] = json!("selected_root_opening_failed");
        report["selection_currently_verified"] = json!(false);
        report["custody_creation_may_have_started"] = json!(true);
        cause = retain_tick(
            cause.with_detail(REPORT_DETAIL, report.to_string()),
            report["source"]["tick"].as_u64().unwrap_or(0),
        );
    }
    cause
}

/// Publish only the bounded, internally named search report, never arbitrary
/// native or custody error details.
pub(super) fn failure_report(cause: &DfmcpError) -> Option<Value> {
    let raw = cause.details.iter().find_map(|(key, value)| {
        (key == REPORT_DETAIL && value.len() <= MAX_REPORT_BYTES).then_some(value)
    })?;
    let value: Value = serde_json::from_str(raw).ok()?;
    (value["schema"] == REPORT_SCHEMA
        && value["read_only"] == true
        && value["game_mutation_dispatched"] == false
        && matches!(value["status"].as_str(), Some("no_eligible_root_observed" | "selected_root_opening_failed")))
        .then_some(value)
}

#[cfg(test)]
#[path = "root_search_tests.rs"]
mod tests;
