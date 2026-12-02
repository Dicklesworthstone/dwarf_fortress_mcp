//! Closed read-only Map policy for selecting the original Tree root.
//! The two Map connections bracket discovery and close before custody opens.
use super::{Config as TreeConfig, Input as TreeInput, OperationContext, TurnWork, denied, error, nonce, root_search, runtime_io};
use dfmcp_adapter::build_placement::rpc::BuildCancellation;
use dfmcp_adapter::live_map::{LiveMapObservation, map_error};
use dfmcp_adapter::tree_harvest::{approach::Model, map_rpc};
use dfmcp_core::{Capability, ErrorCode, GameTick, MapCoord, MapCuboid, Result, RiskTier};
use dfmcp_world::map_region::Region;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) const CONFIG_SCHEMA: &str = "dfmcp.tree-harvest-staging-mcp-development/1";
pub(super) const OPT_IN: &str = "DFMCP_ALLOW_UNADMITTED_TREE_STAGING";
// Environment-variable name, never a credential value.
pub(super) const TOKEN: &str = "DFMCP_MAP_TOKEN";
// Two fixed native reads, entropy, the bounded model and complete report.
// This allowance is prepaid in addition to every Tree read and custody opening.
pub(super) const WORK_BYTES: u64 = 2 * map_rpc::WORK_BYTES + 32 * 1024 * 1024;
const MAX_MODEL_WORK: u64 = 1_000_000;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    map_generation: u64,
    region_origin: [u32; 3],
    region_size: [u32; 3],
    from: [u32; 3],
}

#[derive(Clone)]
pub(super) struct Config {
    generation: u64,
    region: Region,
    from: [u32; 3],
}
impl Config {
    pub(super) fn parse(input: Input, tree: &TreeInput, domain: &root_search::Domain) -> Result<Self> {
        let region = Region { origin: input.region_origin, size: input.region_size };
        let cells = region.volume().map_err(map_error)?;
        if input.map_generation == 0 || input.map_generation == u64::MAX
            || cells > map_rpc::MAX_TILES
            || region.index(input.from).is_none()
            || (0..3).any(|axis| {
                region.origin[axis].checked_add(region.size[axis])
                    .is_none_or(|end| end > tree.map_dimensions[axis])
            })
            || region.index(domain.origin).is_none()
            || region.index(std::array::from_fn(|axis| {
                domain.origin[axis] + domain.extent[axis] - 1
            })).is_none()
        {
            return Err(denied("Tree staging needs a pinned Map generation and a bounded region containing staging and every root"));
        }
        Ok(Self { generation: input.map_generation, region, from: input.from })
    }

    fn area(&self) -> Result<MapCuboid> {
        MapCuboid::new(
            MapCoord::new(self.region.origin[0] as i32, self.region.origin[1] as i32, self.region.origin[2] as i32),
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
            "region_origin":self.region.origin, "region_size":self.region.size, "from":self.from,
            "route_policy":"observed-cardinal-floor-stairs-to-tree-chopping-side/1",
            "path_policy":"staging-rooted-bfs-stable-tile-index/1",
            "maximum_model_work":MAX_MODEL_WORK,
        })
    }

    pub(super) fn preflight(&self, context: &OperationContext) -> Result<()> {
        if self.region.volume().map_err(map_error)? > context.budget.max_entities as usize {
            return Err(error(ErrorCode::BudgetExceeded, "Tree staging exceeds the observed tile allowance"));
        }
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], Some(self.area()?))?;
        context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], Some(self.area()?))
    }
}

impl TreeConfig {
    pub(super) fn staging_environment(&self) -> Result<()> {
        let enabled = std::env::var(OPT_IN).ok().as_deref() == Some("1");
        if enabled != self.staging.is_some()
            || (self.staging.is_none() && self.parent_check.is_none() && std::env::var_os(TOKEN).is_some())
        {
            return Err(denied("Tree staging requires its independent opt-in and exact closed host policy"));
        }
        Ok(())
    }

    pub(super) fn staging_map(
        &self,
        work: &mut TurnWork,
        context: &OperationContext,
    ) -> Result<LiveMapObservation> {
        let policy = self.staging.as_ref().ok_or_else(|| denied("Tree staging is not configured"))?;
        self.current()?;
        policy.preflight(context)?;
        let token = std::env::var(TOKEN).map_err(|_| denied("Map read credential unavailable"))?.into_bytes();
        let pinned = token.clone();
        let mut current = work.reserve(context, 0)?;
        current.budget.max_bytes = map_rpc::WORK_BYTES;
        let challenge = nonce(&current, policy.area()?)?;
        current = work.reserve(context, 0)?;
        current.budget.max_bytes = map_rpc::WORK_BYTES;
        let config = self.clone();
        let observation = map_rpc::acquire(
            &self.binding, policy.generation, policy.region, token, challenge, &current,
            BuildCancellation::with_check(Arc::new(runtime_io)),
            Box::new(move || {
                config.current()?;
                if std::env::var(TOKEN).ok().map(String::into_bytes).as_ref() != Some(&pinned) {
                    return Err(denied("Map read credential changed during Tree discovery"));
                }
                Ok(())
            }),
        )?;
        let mut current = context.clone();
        current.anchor.tick = GameTick(current.anchor.tick.get().max(observation.tick().get()));
        let result = (|| {
            self.current()?;
            current.authorize(Capability::Plan, RiskTier::Irreversible, &[], Some(self.scope))?;
            self.project_effect_deadline(current.anchor.tick.get())?;
            work.reserve(&current, 0)?;
            Ok(observation)
        })();
        result.map_err(|cause| root_search::retain_tick(cause, current.anchor.tick.get()))
    }

    pub(super) fn staging_model(
        &self,
        observation: LiveMapObservation,
        work: &mut TurnWork,
        context: &OperationContext,
    ) -> Result<Model> {
        let policy = self.staging.as_ref().ok_or_else(|| denied("Tree staging is not configured"))?;
        Model::new(observation, policy.from, &self.protected, MAX_MODEL_WORK, || {
            self.current()?;
            work.reserve(context, 0)?;
            Ok(())
        })
    }
}

/// Equal complete endpoints are bracket evidence, never an atomic mixed snapshot.
pub(super) fn verify_bracket(before: &LiveMapObservation, after: &LiveMapObservation) -> Result<()> {
    before.validate()?;
    after.validate()?;
    if !before.paused || before != after {
        return Err(error(ErrorCode::StaleAnchor, "staging Map changed across Tree discovery; no root selected"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "staging_tests.rs"]
mod tests;
