//! Source-bound Map qualification for native Workshop material/site discovery.
//! The route is an observed model; native readiness and every effect review remain separate.
use super::{
    Config as WorkshopConfig, Input as WorkshopInput, OperationContext, Work, WorkshopPlan, denied,
    error, exhausted, invalid, nonce, runtime_io, site_search,
};
use dfmcp_adapter::build_placement::rpc::BuildCancellation;
use dfmcp_adapter::live_map::{LiveMapObservation, map_error};
use dfmcp_adapter::tree_harvest::{map_rpc, rpc::Binding as MapHostBinding};
use dfmcp_adapter::workshop_construction::approach::{self as route, Model};
use dfmcp_core::{
    Capability, DfmcpError, Digest32, ErrorCode, MapCoord, MapCuboid, Result, RiskTier,
};
use dfmcp_world::map_region::Region;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) const SCHEMA: &str = "dfmcp.workshop-site-approach-mcp-development/1";
pub(super) const TREE_PAIR_SCHEMA: &str =
    "dfmcp.workshop-tree-material-pair-approach-mcp-development/1";
pub(super) const PROJECT_TREE_PAIR_SCHEMA: &str =
    "dfmcp.workshop-project-tree-material-pair-approach-mcp-development/1";
pub(super) const OPT_IN: &str = "DFMCP_ALLOW_UNADMITTED_WORKSHOP_APPROACH";
pub(super) const TOKEN: &str = "DFMCP_MAP_TOKEN";
pub(super) const WORK_BYTES: u64 = 2 * map_rpc::WORK_BYTES + 32 * 1024 * 1024;
pub(super) const MAX_REPORT_BYTES: usize = 32 * 1024;
const MAX_PATH_PREVIEW: usize = 256;
const ORIGINAL_PREFIX: &str = "workshop-approach-";

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    map_generation: u64,
    region_origin: [u32; 3],
    region_size: [u32; 3],
    max_route_steps: u32,
    max_model_work: u64,
}

#[derive(Clone)]
pub(super) struct Config {
    generation: u64,
    region: Region,
    max_steps: u32,
    max_work: u64,
}
impl Config {
    pub(super) fn parse(input: Input, workshop: &WorkshopInput) -> Result<Self> {
        let region = Region {
            origin: input.region_origin,
            size: input.region_size,
        };
        let cells = region.volume().map_err(map_error)?;
        let extent = workshop
            .center_extent
            .ok_or_else(|| invalid("Workshop approach requires a center domain"))?;
        let first_x = workshop.center[0]
            .checked_sub(1)
            .ok_or_else(|| invalid("Workshop center has no complete footprint"))?;
        let first_y = workshop.center[1]
            .checked_sub(1)
            .ok_or_else(|| invalid("Workshop center has no complete footprint"))?;
        let last: [u32; 3] = std::array::from_fn(|axis| {
            workshop.center[axis]
                .checked_add(extent[axis].saturating_sub(1))
                .unwrap_or(u32::MAX)
        });
        if input.map_generation == 0
            || input.map_generation == u64::MAX
            || cells > route::MAX_TILES
            || input.max_route_steps > route::MAX_STEPS
            || !(1..=route::MAX_WORK).contains(&input.max_model_work)
            || (0..3).any(|axis| {
                region.origin[axis]
                    .checked_add(region.size[axis])
                    .is_none_or(|end| end > workshop.map_dimensions[axis])
                    || extent[axis] == 0
                    || last[axis] >= workshop.map_dimensions[axis]
            })
            || region
                .index([first_x, first_y, workshop.center[2]])
                .is_none()
            || region
                .index([
                    last[0].saturating_add(1),
                    last[1].saturating_add(1),
                    last[2],
                ])
                .is_none()
        {
            return Err(invalid(
                "Workshop approach needs a pinned Map generation, bounded work and a region containing every candidate footprint",
            ));
        }
        Ok(Self {
            generation: input.map_generation,
            region,
            max_steps: input.max_route_steps,
            max_work: input.max_model_work,
        })
    }

    fn area(&self) -> Result<MapCuboid> {
        MapCuboid::new(
            MapCoord::new(
                self.region.origin[0] as i32,
                self.region.origin[1] as i32,
                self.region.origin[2] as i32,
            ),
            MapCoord::new(
                (self.region.origin[0] + self.region.size[0] - 1) as i32,
                (self.region.origin[1] + self.region.size[1] - 1) as i32,
                (self.region.origin[2] + self.region.size[2] - 1) as i32,
            ),
        )
    }

    pub(super) fn policy(&self) -> Value {
        json!({
            "map_profile":"map/1.5", "map_generation":self.generation,
            "region_origin":self.region.origin, "region_size":self.region.size,
            "max_route_steps":self.max_steps, "max_model_work":self.max_work,
            "route_policy":route::POLICY, "path_policy":route::PATH_POLICY,
            "footprint_traversal_allowed":false,
        })
    }

    pub(super) fn preflight(&self, context: &OperationContext) -> Result<()> {
        if self.region.volume().map_err(map_error)? > context.budget.max_entities as usize {
            return Err(error(
                ErrorCode::BudgetExceeded,
                "Workshop approach exceeds the observed tile allowance",
            ));
        }
        context.authorize(
            Capability::Query,
            RiskTier::ReadOnly,
            &[],
            Some(self.area()?),
        )?;
        context.authorize(
            Capability::Observe,
            RiskTier::ReadOnly,
            &[],
            Some(self.area()?),
        )
    }
}

impl WorkshopConfig {
    pub(super) fn approach_environment(&self) -> Result<()> {
        let enabled = std::env::var(OPT_IN).ok().as_deref() == Some("1");
        if enabled != self.approach.is_some()
            || (self.approach.is_none()
                && self.parent_check.is_none()
                && self.parent_guard.is_none()
                && std::env::var_os(TOKEN).is_some())
        {
            return Err(denied(
                "Workshop approach requires its independent opt-in and exact closed host policy",
            ));
        }
        Ok(())
    }

    pub(super) fn approach_map(&self, work: &mut Work) -> Result<LiveMapObservation> {
        let policy = self
            .approach
            .as_ref()
            .ok_or_else(|| denied("Workshop approach is not configured"))?;
        self.current()?;
        let current = work.current(map_rpc::WORK_BYTES)?;
        policy.preflight(&current)?;
        let token = std::env::var(TOKEN)
            .map_err(|_| denied("Map read credential unavailable"))?
            .into_bytes();
        let pinned = token.clone();
        // The existing reader consumes only these shared source pins. This
        // binding creates no Tree source, native method, journal or authority.
        let binding = MapHostBinding {
            endpoint: self.endpoint,
            source: self.identity.clone(),
            generation: self.input.generation,
            dimensions: self.input.map_dimensions,
            scope: self.scope,
            df_version: self.input.df_version.clone(),
            dfhack_version: self.input.dfhack_version.clone(),
        };
        let challenge = nonce(&current)?;
        let current = work.current(map_rpc::WORK_BYTES)?;
        let config = self.clone();
        let observed = map_rpc::acquire(
            &binding,
            policy.generation,
            policy.region,
            token,
            challenge,
            &current,
            BuildCancellation::with_check(Arc::new(runtime_io)),
            Box::new(move || {
                config.current()?;
                if std::env::var(TOKEN).ok().map(String::into_bytes).as_ref() != Some(&pinned) {
                    return Err(denied(
                        "Map read credential changed during Workshop discovery",
                    ));
                }
                Ok(())
            }),
        );
        let observed = match observed {
            Ok(observed) => {
                work.advance_authorization_tick(observed.tick().get());
                observed
            }
            Err(cause) => return Err(retain_failure(work, cause)),
        };
        let result = (|| {
            self.current()?;
            let current = work.current(map_rpc::WORK_BYTES)?;
            policy.preflight(&current)?;
            current.authorize(Capability::Plan, RiskTier::Guarded, &[], Some(self.scope))?;
            self.project_effect_deadline(current.anchor.tick.get())?;
            Ok(observed)
        })();
        result.map_err(|cause| retain_failure(work, cause))
    }

    pub(super) fn approach_model(
        &self,
        observation: LiveMapObservation,
        work: &Work,
        checkpoint: &dyn Fn() -> Result<()>,
    ) -> Result<Model> {
        let policy = self
            .approach
            .as_ref()
            .ok_or_else(|| denied("Workshop approach is not configured"))?;
        if observation.bridge_generation != policy.generation
            || observation.map.region != policy.region
        {
            return Err(denied(
                "Map observation differs from the exact Workshop approach policy",
            ));
        }
        Model::new(
            observation,
            self.scope,
            &self.protected,
            policy.max_steps,
            policy.max_work,
            || check_model(work, checkpoint),
        )
    }

    /// The immutable original key binds the complete normalized host policy.
    /// Reopening changes only the existing explicit recovery selectors.
    pub(super) fn original_key(&self, journal: Digest32) -> String {
        if self.approach.is_none() {
            return format!("workshop-{}", journal.to_hex());
        }
        let mut bytes = b"dfmcp-workshop-approach-original/1\0".to_vec();
        bytes.extend_from_slice(journal.as_bytes());
        bytes.extend_from_slice(self.project_identity().as_bytes());
        format!("{ORIGINAL_PREFIX}{}", Digest32::of_bytes(&bytes).to_hex())
    }

    pub(super) fn validate_original_policy(
        &self,
        journal: Digest32,
        plan: Option<&WorkshopPlan>,
    ) -> Result<()> {
        if let Some(plan) = plan {
            if (self.approach.is_some() && plan.key() != self.original_key(journal))
                || (self.approach.is_none() && plan.key().starts_with(ORIGINAL_PREFIX))
            {
                return Err(denied(
                    "retained Workshop original differs from its complete approach policy",
                ));
            }
        }
        Ok(())
    }
}

/// Map's existing reader names its decoded rejection floor consumed_tree_tick.
/// Translate it while preserving the cause and every larger observed floor.
pub(super) fn error_floor(mut tick: u64, cause: &DfmcpError) -> u64 {
    for (key, value) in &cause.details {
        if key == "consumed_tree_tick" || key == "consumed_workshop_tick" {
            tick = tick.max(
                value
                    .parse::<u64>()
                    .ok()
                    .filter(|tick| {
                        value == &tick.to_string()
                            && *tick <= dfmcp_adapter::bounded_run::MAX_NATIVE_TICK
                    })
                    .unwrap_or(dfmcp_adapter::bounded_run::MAX_NATIVE_TICK),
            );
        }
    }
    tick
}

pub(super) fn retain_failure(work: &mut Work, cause: DfmcpError) -> DfmcpError {
    let tick = error_floor(work.context.anchor.tick.get(), &cause);
    work.advance_authorization_tick(tick);
    cause.with_detail("consumed_workshop_tick", tick.to_string())
}

pub(super) fn check_model(work: &Work, checkpoint: &dyn Fn() -> Result<()>) -> Result<()> {
    checkpoint()?;
    if work.context.cancellation_requested {
        return Err(error(
            ErrorCode::CancellationRequested,
            "Workshop approach search cancelled",
        ));
    }
    let current = work.current(16 * 1024)?;
    current.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
}

pub(super) fn verify_bracket(
    before: &LiveMapObservation,
    after: &LiveMapObservation,
) -> Result<()> {
    before.validate()?;
    after.validate()?;
    if !before.paused || before != after {
        return Err(error(
            ErrorCode::StaleAnchor,
            "Map endpoints changed around Workshop discovery",
        ));
    }
    Ok(())
}

pub(super) fn complete_report(
    config: &WorkshopConfig,
    model: &mut Model,
    outcome: &mut site_search::Outcome,
    work: &Work,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<()> {
    check_model(work, checkpoint)?;
    let map = model.observation();
    let coverage = model.coverage();
    outcome.report["approach_source"] = json!({
        "policy":config.approach.as_ref().ok_or_else(|| invalid("missing approach policy"))?.policy(),
        "map_source_sha256":map.source_digest()?.to_hex(),
        "map_payload_sha256":Digest32::of_bytes(&map.encode_payload()?).to_hex(),
        "map_generation":map.bridge_generation, "map_observation_reads":2,
        "equal_map_endpoints_verified":true,
        "coverage":{"tiles":coverage.tiles,"visible":coverage.visible,"hidden":coverage.hidden,
            "missing":coverage.missing,"modeled_route_tiles":coverage.modeled_route_tiles,
            "excluded_visible_tiles":coverage.excluded_visible_tiles},
        "atomic_snapshot_proven":false,"continuous_stability_proven":false,
    });
    outcome.report["native_workshop_evidence_complete"] =
        outcome.report["examined_eligibility_complete"].clone();
    outcome.report["complete_negative"] = json!(false);
    outcome.report["global_unreachability_proven"] = json!(false);
    outcome.report["negative_scope"] = json!(
        "only inspected native-ready pairs and paths in the bounded filtered observation; no global or native-pathfinding negative"
    );
    outcome.report["material_approach"] = match outcome.selected.as_ref() {
        Some(capture) => {
            let selected = model.selected(capture, || check_model(work, checkpoint))?;
            json!({
                "item_id":selected.item_id,"item_position":selected.item_position,
                "center":selected.center,"stance":selected.stance,"steps":selected.steps,
                "path_prefix":selected.path.iter().take(MAX_PATH_PREVIEW).collect::<Vec<_>>(),
                "path_vertex_count":selected.path.len(),
                "path_output_complete":selected.path.len() <= MAX_PATH_PREVIEW,
                "complete_route_verified":true,"path_witness_covers_complete_path":true,
                "map_source_sha256":selected.map_source_digest.to_hex(),
                "map_payload_sha256":selected.map_payload_digest.to_hex(),
                "workshop_witness":selected.workshop_witness.to_hex(),
                "workshop_source_sha256":selected.workshop_source_digest.to_hex(),
                "policy_sha256":selected.policy_digest.to_hex(),"path_witness":selected.path_witness.to_hex(),
                "native_hauling_pathfinding_proven":false,"construction_completion_proven":false,
                "route_currently_verified_after_selection":false,
            })
        }
        None => Value::Null,
    };
    outcome.report["approach_source"]["model_work_units"] = json!(model.work_units());
    outcome.report["prepaid_approach_byte_work"] = json!(WORK_BYTES);
    if outcome.report.to_string().len() > MAX_REPORT_BYTES {
        return Err(exhausted());
    }
    check_model(work, checkpoint)
}

#[cfg(test)]
#[path = "approach_tests.rs"]
mod tests;
