//! Closed, read-only site discovery before an immutable Workshop original exists.
//! Every candidate and its confirmation share one paused native source frontier.
use super::{
    CONNECT_BYTES, Config, ErrorCode, Work, WorkshopCapture, WorkshopMode, WorkshopSelection,
    WorkshopSource, approach, area, cuboids_intersect, denied, error, exhausted, invalid,
};
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::workshop_construction::{WorkshopItem, approach::Model, rpc::WorkshopManifest};
use dfmcp_core::{Capability, MapCoord, MapCuboid, OperationContext, Result, RiskTier};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

pub(super) const SCHEMA: &str = "dfmcp.workshop-site-search-mcp-development/1";
pub(super) const TREE_SCHEMA: &str = "dfmcp.workshop-tree-material-site-search-mcp-development/1";
pub(super) const PROJECT_TREE_SCHEMA: &str =
    "dfmcp.workshop-project-tree-material-site-search-mcp-development/1";
pub(super) const TREE_PAIR_SCHEMA: &str =
    "dfmcp.workshop-tree-material-pair-search-mcp-development/1";
pub(super) const PROJECT_TREE_PAIR_SCHEMA: &str =
    "dfmcp.workshop-project-tree-material-pair-search-mcp-development/1";
const MAX_CENTERS: u32 = 64;
const MAX_MATERIALS: usize = 64;
const MAX_PAIRS: u32 = 128;

#[derive(Clone, Debug)]
pub(super) struct Domain {
    origin: [u32; 3],
    extent: [u32; 3],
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
        let count = extent
            .iter()
            .try_fold(1u32, |total, n| total.checked_mul(*n))
            .filter(|n| (1..=MAX_CENTERS).contains(n))
            .ok_or_else(|| {
                invalid("workshop site search requires 1..64 positive center combinations")
            })?;
        let mut last = origin;
        for axis in 0..3 {
            last[axis] = origin[axis]
                .checked_add(extent[axis] - 1)
                .ok_or_else(|| invalid("workshop site search center range overflow"))?;
        }
        WorkshopSelection::new(0, origin)?;
        WorkshopSelection::new(0, last)?;
        let footprint = area(
            [
                origin[0] - 1,
                origin[1] - 1,
                origin[2],
                last[0] + 1,
                last[1] + 1,
                last[2],
            ],
            dimensions,
        )?;
        if !scope.contains_cuboid(footprint) {
            return Err(invalid(
                "the complete workshop site-search footprint domain must fit the operator scope",
            ));
        }
        Ok(Self {
            origin,
            extent,
            last,
            count,
        })
    }
    pub(super) fn contains(&self, center: [u32; 3]) -> bool {
        (0..3).all(|axis| (self.origin[axis]..=self.last[axis]).contains(&center[axis]))
    }
    pub(super) fn extent(&self) -> [u32; 3] {
        self.extent
    }
    pub(super) fn centers(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        (self.origin[2]..=self.last[2]).flat_map(move |z| {
            (self.origin[1]..=self.last[1])
                .flat_map(move |y| (self.origin[0]..=self.last[0]).map(move |x| [x, y, z]))
        })
    }
    fn allowance(&self, work: &Work) -> Result<u64> {
        self.allowance_for_count(self.count, work)
    }
    fn pair_count(&self, items: &[u32]) -> Result<u32> {
        if items.is_empty()
            || items.len() > MAX_MATERIALS
            || items.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(invalid(
                "workshop pair search requires 1..64 distinct ascending material IDs",
            ));
        }
        for &item in items {
            WorkshopSelection::new(item, self.origin)?;
        }
        self.count
            .checked_mul(items.len() as u32)
            .filter(|count| *count <= MAX_PAIRS)
            .ok_or_else(|| {
                invalid("the complete workshop material/site domain must contain at most 128 pairs")
            })
    }
    fn pair_allowance(&self, items: &[u32], work: &Work) -> Result<u64> {
        self.allowance_for_count(self.pair_count(items)?, work)
    }
    fn allowance_for_count(&self, count: u32, work: &Work) -> Result<u64> {
        if count > work.context.budget.max_entities {
            return Err(exhausted());
        }
        // Handshake, every configured pair, then an independent repeat of the
        // winner. Never scan a budget-selected prefix of a larger domain.
        Ok((u64::from(count) + 2) * CONNECT_BYTES)
    }
}

pub(super) struct Outcome {
    pub(super) anchor: WorkshopCapture,
    pub(super) selected: Option<WorkshopCapture>,
    pub(super) report: Value,
}

impl Config {
    pub(super) fn discover_site(&self, work: &mut Work, mode: WorkshopMode) -> Result<Outcome> {
        let item = self
            .input
            .item_id
            .ok_or_else(|| invalid("site search requires one selected log"))?;
        self.discover_site_for_material(item, work, mode, &mut |_, _| Ok(()))
    }

    pub(super) fn discover_site_for_material(
        &self,
        item: u32,
        work: &mut Work,
        mode: WorkshopMode,
        qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    ) -> Result<Outcome> {
        let domain = self
            .site_search
            .as_ref()
            .ok_or_else(|| invalid("workshop site search is not configured"))?;
        self.discover_site_domain(domain, &[item], work, mode, qualify)
    }

    pub(super) fn discover_site_for_materials(
        &self,
        items: &[u32],
        work: &mut Work,
        mode: WorkshopMode,
        qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    ) -> Result<Outcome> {
        if !self.has_joint_material_search() {
            return Err(invalid(
                "joint workshop material/site discovery requires its explicit pair-search schema",
            ));
        }
        let domain = self
            .site_search
            .as_ref()
            .ok_or_else(|| invalid("workshop site search is not configured"))?;
        self.discover_site_domain(domain, items, work, mode, qualify)
    }

    /// Planning an explicitly chosen offer rechecks exactly that pair. A
    /// newly blocked route cannot silently move the chosen site or material.
    pub(super) fn recheck_approach_selection(
        &self,
        before: &WorkshopCapture,
        work: &mut Work,
        mode: WorkshopMode,
    ) -> Result<Outcome> {
        if self.approach.is_none() || !self.selection_allowed(before.selection()) {
            return Err(denied(
                "Workshop approach recheck requires its exact selected offer",
            ));
        }
        let domain = Domain::new(
            before.selection().center(),
            [1, 1, 1],
            self.input.map_dimensions,
            self.scope,
        )?;
        let mut outcome = self.discover_site_domain(
            &domain,
            &[before.selection().item_id()],
            work,
            mode,
            &mut |_, _| Ok(()),
        )?;
        if outcome
            .selected
            .as_ref()
            .is_some_and(|capture| capture != before)
        {
            return Err(approach::retain_failure(
                work,
                error(
                    ErrorCode::StaleAnchor,
                    "selected Workshop offer changed during approach recheck",
                ),
            ));
        }
        outcome.report["selection_recheck"] = json!(true);
        outcome.report["configured_center_domain_rescanned"] = json!(false);
        Ok(outcome)
    }

    fn discover_site_domain(
        &self,
        domain: &Domain,
        items: &[u32],
        work: &mut Work,
        mode: WorkshopMode,
        qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    ) -> Result<Outcome> {
        scan_with_sources(
            self,
            domain,
            items,
            work,
            mode,
            qualify,
            &mut |work| self.approach_map(work),
            &mut |context| self.source(context, mode),
            &|| self.current(),
        )
    }
}

/// Shared production control flow. Source ports allow tests to exercise the
/// exact prepayment, connection fencing and final bracket without runtime I/O.
fn scan_with_sources<S: WorkshopSource>(
    config: &Config,
    domain: &Domain,
    items: &[u32],
    work: &mut Work,
    mode: WorkshopMode,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    map_read: &mut impl FnMut(&mut Work) -> Result<LiveMapObservation>,
    source_open: &mut impl FnMut(&OperationContext) -> Result<S>,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<Outcome> {
    if !config.input.initialize || mode != WorkshopMode::Control {
        return Err(denied(
            "recovery cannot discover another Workshop material or site",
        ));
    }
    let result = (|| {
        // Validate and prepay the complete native Cartesian product and both
        // complete Map observations before contacting either source.
        domain.pair_count(items)?;
        let allowance = if items.len() == 1 {
            domain.allowance(work)?
        } else {
            domain.pair_allowance(items, work)?
        };
        if let Some(policy) = &config.approach {
            policy.preflight(&work.current(approach::WORK_BYTES)?)?;
        }
        work.reserve(
            allowance
                .checked_add(config.approach_work_bytes())
                .ok_or_else(exhausted)?,
        )?;
        let mut model = if config.approach.is_some() {
            let observation = map_read(work)?;
            work.advance_authorization_tick(observation.tick().get());
            Some(config.approach_model(observation, work, checkpoint)?)
        } else {
            None
        };
        let connect = work.current(allowance)?;
        connect.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
        let mut source = source_open(&connect)?;
        let result = match model.as_mut() {
            Some(model) => scan_many_with_approach(
                config,
                domain,
                items,
                &mut source,
                work,
                allowance - CONNECT_BYTES,
                qualify,
                Some(model),
                checkpoint,
            ),
            None if items.len() == 1 => scan(
                config,
                domain,
                items[0],
                &mut source,
                work,
                allowance - CONNECT_BYTES,
                qualify,
            ),
            None => scan_many(
                config,
                domain,
                items,
                &mut source,
                work,
                allowance - CONNECT_BYTES,
                qualify,
            ),
        };
        // Release the Workshop connection before the final Map read, including
        // every rejection and partial scan. No original intent is opened here.
        source.fence();
        let mut outcome = result?;
        if let Some(model) = model.as_mut() {
            let final_map = map_read(work)?;
            work.advance_authorization_tick(final_map.tick().get());
            approach::verify_bracket(model.observation(), &final_map)?;
            approach::complete_report(config, model, &mut outcome, work, checkpoint)?;
        }
        Ok(outcome)
    })();
    result.map_err(|cause| approach::retain_failure(work, cause))
}

fn same_frontier(first: &WorkshopCapture, next: &WorkshopCapture) -> bool {
    first.fortress() == next.fortress()
        && first.generation() == next.generation()
        && first.dimensions() == next.dimensions()
        && first.sequence() == next.sequence()
        && first.tick() == next.tick()
        && first.paused() == next.paused()
        && first.next_building_id() == next.next_building_id()
        && first.next_job_id() == next.next_job_id()
        && first.building_count() == next.building_count()
        && first.zone_count() == next.zone_count()
}

fn host_blockers(config: &Config, capture: &WorkshopCapture) -> Result<Vec<&'static str>> {
    let mut blockers = Vec::new();
    let [x1, y1, x2, y2, z] = capture.selection().footprint();
    let footprint = area([x1, y1, z, x2, y2, z], config.input.map_dimensions)?;
    if !config.scope.contains_cuboid(footprint) {
        blockers.push("footprint_outside_host_scope");
    }
    if config
        .protected
        .iter()
        .any(|p| cuboids_intersect(p, &footprint))
    {
        blockers.push("footprint_intersects_protected_region");
    }
    if let Some(p) = capture.item_position() {
        let material = area(
            [p[0], p[1], p[2], p[0], p[1], p[2]],
            config.input.map_dimensions,
        )?;
        if !config.scope.contains_cuboid(material) {
            blockers.push("material_outside_host_scope");
        }
        if config
            .protected
            .iter()
            .any(|p| cuboids_intersect(p, &material))
        {
            blockers.push("material_intersects_protected_region");
        }
    }
    if !capture.workers().iter().any(|worker| {
        worker.eligible()
            && config.scope.contains(MapCoord::new(
                worker.position()[0] as i32,
                worker.position()[1] as i32,
                worker.position()[2] as i32,
            ))
    }) {
        blockers.push("no_observed_eligible_carpenter_in_host_scope");
    }
    Ok(blockers)
}

fn observe(
    config: &Config,
    source: &mut impl WorkshopSource,
    selection: WorkshopSelection,
    work: &mut Work,
    remaining: &mut u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
) -> Result<WorkshopCapture> {
    let current = work.current(*remaining)?;
    *remaining = remaining.checked_sub(CONNECT_BYTES).ok_or_else(exhausted)?;
    let capture = source.observe(
        selection,
        &current,
        Duration::from_millis(current.budget.max_wall_millis),
    )?;
    // Consume every decoded clock before any later qualification can fail.
    work.advance_authorization_tick(capture.tick());
    config.capture(&capture)?;
    if capture.selection() != selection {
        return Err(denied("workshop site search returned another candidate"));
    }
    if capture.tick() < current.anchor.tick.get() {
        return Err(error(
            ErrorCode::StaleAnchor,
            "workshop site search clock regressed",
        ));
    }
    if !capture.paused() {
        return Err(denied("workshop site search requires a paused source"));
    }
    // The prepaid per-read allowance covers this bounded 16 KiB join as well
    // as the <=8 KiB native reply. Never allocate a fresh 1 MiB projection for
    // every candidate: a maximum-size domain must fit the request ceiling.
    let join = work.current(16 * 1024)?;
    join.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
    qualify(&capture, &join)?;
    Ok(capture)
}

fn scan(
    config: &Config,
    domain: &Domain,
    item: u32,
    source: &mut impl WorkshopSource,
    work: &mut Work,
    remaining: u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
) -> Result<Outcome> {
    // Explicit material selection continues to search only that original log,
    // including when its operator configuration permits joint discovery.
    scan_many(config, domain, &[item], source, work, remaining, qualify)
}

fn scan_many(
    config: &Config,
    domain: &Domain,
    items: &[u32],
    source: &mut impl WorkshopSource,
    work: &mut Work,
    remaining: u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
) -> Result<Outcome> {
    scan_many_with_approach(
        config,
        domain,
        items,
        source,
        work,
        remaining,
        qualify,
        None,
        &|| Ok(()),
    )
}

fn scan_many_with_approach(
    config: &Config,
    domain: &Domain,
    items: &[u32],
    source: &mut impl WorkshopSource,
    work: &mut Work,
    mut remaining: u64,
    qualify: &mut impl FnMut(&WorkshopCapture, &OperationContext) -> Result<()>,
    mut model: Option<&mut Model>,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<Outcome> {
    let joint = config.has_joint_material_search();
    if !joint && items.len() != 1 {
        return Err(invalid(
            "legacy workshop site search selects exactly one material",
        ));
    }
    let total_pairs = domain.pair_count(items)?;
    let manifest: WorkshopManifest = source.manifest().clone();
    let summary = source.native_summary();
    let mut first: Option<WorkshopCapture> = None;
    let mut selected = None;
    let mut checked = 0u32;
    let mut centers_checked = 0u32;
    let mut reads = 0u32;
    let mut unknown = 0u32;
    let mut incomplete_footprint = 0u32;
    let mut unobserved_material = 0u32;
    let mut incomplete_census = 0u32;
    let mut rejected: BTreeMap<&'static str, u32> = BTreeMap::new();
    let mut approach_rejected: BTreeMap<&'static str, u32> = BTreeMap::new();
    'centers: for center in domain.centers() {
        centers_checked += 1;
        for &item in items {
            let capture = observe(
                config,
                source,
                WorkshopSelection::new(item, center)?,
                work,
                &mut remaining,
                qualify,
            )?;
            reads += 1;
            checked += 1;
            if source.manifest() != &manifest
                || source.native_summary() != summary
                || first
                    .as_ref()
                    .is_some_and(|anchor| !same_frontier(anchor, &capture))
            {
                return Err(error(
                    ErrorCode::StaleAnchor,
                    "workshop source frontier changed during site search",
                ));
            }
            if let Some(model) = model.as_deref_mut() {
                model.verify(&capture, &manifest, || {
                    approach::check_model(work, checkpoint)
                })?;
            }
            if first.is_none() {
                first = Some(capture.clone());
            }
            // Missing/hidden facts and a clipped census cannot establish a
            // complete negative, even when every configured pair was read.
            let footprint_unknown = capture.tiles().iter().any(|tile| !tile.visible());
            let material_unknown = !matches!(capture.item(), WorkshopItem::Visible(_));
            let census_unknown = !capture.census_complete();
            incomplete_footprint += u32::from(footprint_unknown);
            unobserved_material += u32::from(material_unknown);
            incomplete_census += u32::from(census_unknown);
            unknown += u32::from(footprint_unknown || material_unknown || census_unknown);
            let mut blockers: Vec<_> = capture.blockers().iter().map(|b| b.as_str()).collect();
            blockers.extend(host_blockers(config, &capture)?);
            if !summary.prepare_available() {
                blockers.push("native_preparation_unavailable");
            }
            if !blockers.is_empty() {
                for blocker in blockers {
                    *rejected.entry(blocker).or_default() += 1;
                }
                continue;
            }
            if let Some(model) = model.as_deref_mut() {
                if let Some(blocker) =
                    model.blocker(&capture, || approach::check_model(work, checkpoint))?
                {
                    *approach_rejected.entry(blocker).or_default() += 1;
                    continue;
                }
            }
            // Repeat the complete winning pair witness. A changed material,
            // site or source aborts; it never selects a substitute after drift.
            let confirmed = observe(
                config,
                source,
                capture.selection(),
                work,
                &mut remaining,
                qualify,
            )?;
            reads += 1;
            if source.manifest() != &manifest
                || source.native_summary() != summary
                || confirmed != capture
            {
                return Err(error(
                    ErrorCode::StaleAnchor,
                    "selected workshop site changed before confirmation",
                ));
            }
            if let Some(model) = model.as_deref_mut() {
                model.verify(&confirmed, &manifest, || {
                    approach::check_model(work, checkpoint)
                })?;
            }
            selected = Some(confirmed);
            break 'centers;
        }
    }
    let anchor = first.ok_or_else(|| invalid("empty workshop site-search domain"))?;
    let complete_coverage = checked == total_pairs;
    let source_report = json!({
        "endpoint":manifest.endpoint.to_string(), "df_version":manifest.df_version,
        "dfhack_version":manifest.dfhack_version, "world_folder":anchor.folder(),
        "site_id":anchor.site(), "generation":anchor.generation(),
        "map_dimensions":anchor.dimensions(), "tick":anchor.tick(),
        "intervention_sequence":anchor.sequence(), "next_building_id":anchor.next_building_id(),
        "next_job_id":anchor.next_job_id(), "building_count":anchor.building_count(),
        "zone_count":anchor.zone_count(), "paused_at_anchor":true,
        "native_unresolved":summary.unresolved(), "native_retained_records":summary.retained_records()
    });
    let mut report = json!({
        "schema":if joint {"dfmcp.workshop-material-site-search/1"}
            else {"dfmcp.workshop-site-search/1"},
        "profile":"workshop/1.20",
        "status":if selected.is_some() {"site_found"} else {"no_eligible_site_observed"},
        "center_origin":domain.origin, "center_extent":domain.extent,
        "order":if joint {"z_then_y_then_x_then_item_id"} else {"z_then_y_then_x"},
        "ordered_item_ids":items, "total_materials":items.len(),
        "total_centers":domain.count, "centers_checked":centers_checked,
        "total_pairs":total_pairs, "pairs_checked":checked,
        "native_capture_reads":reads, "complete_pair_coverage":complete_coverage,
        "unknown_eligibility_pairs":unknown,
        "incomplete_footprint_pairs":incomplete_footprint,
        "unobserved_material_pairs":unobserved_material,
        "incomplete_worker_census_pairs":incomplete_census,
        "examined_eligibility_complete":unknown == 0,
        "complete_negative":model.is_none() && selected.is_none() && complete_coverage && unknown == 0,
        "rejected_pair_counts":rejected,
        "anchor_item_id":anchor.selection().item_id(),
        "selected_item_id":selected.as_ref().map(|c| c.selection().item_id()),
        "selected_center":selected.as_ref().map(|c| c.selection().center()),
        "selected_witness":selected.as_ref().map(|c| c.witness().to_hex()),
        "source":source_report,
        "read_only":true, "game_mutation_dispatched":false,
        "assignment_or_scheduling_proven":false, "construction_completion_proven":false,
        "negative_scope":if joint {
            "only the complete configured center/material domain at this source frontier; unknown readiness is not a negative"
        } else {
            "only the configured center domain and pinned material at this source frontier"
        }
    });
    if model.is_some() {
        report["approach_rejected_pair_counts"] = json!(approach_rejected);
        report["native_pathfinding_proven"] = json!(false);
    }
    if !joint {
        // Preserve the existing one-material report fields and their meaning.
        report["item_id"] = json!(items[0]);
        report["rejected_center_counts"] = json!(rejected);
    }
    Ok(Outcome {
        anchor,
        selected,
        report,
    })
}

#[cfg(test)]
#[path = "site_search_tests.rs"]
mod tests;
