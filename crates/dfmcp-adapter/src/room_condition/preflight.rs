//! Assess declared terrain against the exact map already admitted for routing.
//! This read does not sample a construction goal or assert native suitability.

mod access;

use super::{TerrainAssessment, assess_terrain, bounded};
use crate::live_spatial::SpatialStateView;
use crate::room_intent::RoomIntent;
pub(super) use access::assess as assess_access;
pub use access::{Approach, RoomAccess};
use dfmcp_core::{Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPreflight {
    pub room_intent_digest: Digest32,
    pub map_digest: Digest32,
    pub terrain: TerrainAssessment,
    pub access: Option<RoomAccess>,
    pub work_units: u64,
}

/// Consume only the work left by an enclosing spatial analysis. The caller's
/// check keeps its original deadline and cancellation policy across both stages.
/// Missing cells inside the world but outside this capture remain unknown.
pub fn preflight_with_check<S: SpatialStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    expected_map: Digest32,
    remaining_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<RoomPreflight> {
    preflight_with_access_check(
        state,
        context,
        room,
        expected_map,
        remaining_work,
        None,
        check,
    )
}

/// With an entrance, additionally require a modeled cardinal approach to
/// every furnishing after removing all targets. A retained room entrance is
/// always checked; an explicit entrance cannot replace that original goal.
pub fn preflight_with_access_check<S: SpatialStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    expected_map: Digest32,
    remaining_work: u64,
    entrance: Option<[u32; 3]>,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<RoomPreflight> {
    if room.entrance().is_some() && entrance.is_some() && room.entrance() != entrance {
        return Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "room access check cannot replace the original entrance",
        ));
    }
    let entrance = room.entrance().or(entrance);
    let started = Instant::now();
    let mut checkpoint = || {
        check()?;
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if started.elapsed().as_millis() >= u128::from(context.budget.max_wall_millis) {
            return Err(bounded());
        }
        Ok(())
    };
    context.budget.validate()?;
    checkpoint()?;
    let stale = || {
        DfmcpError::new(
            ErrorCode::StaleAnchor,
            "room terrain differs from the selected spatial observation",
        )
    };
    if state
        .snapshot()
        .is_none_or(|s| s.anchor() != context.anchor)
    {
        return Err(stale());
    }
    let source = state.spatial_observation().ok_or_else(stale)?.terrain();
    let requirements = room.terrain();
    let region = requirements.region();
    let cells = source.map.cells.len();
    // Prepay map verification, normalization of the complete room region and
    // classification of every selected tile, including uncaptured coordinates.
    let selected = (requirements.floors().len() + requirements.walls().len()) as u64;
    let work_units = (cells as u64)
        .checked_add(region.volume().map_err(|_| bounded())? as u64)
        .and_then(|n| n.checked_add(selected))
        .ok_or_else(bounded)?;
    if work_units > remaining_work
        || cells > context.budget.max_entities as usize
        || (cells as u64).saturating_mul(20).saturating_add(1024) > context.budget.max_bytes
    {
        return Err(bounded());
    }
    if source.world_folder != room.furniture().folder()
        || source.site_id != room.furniture().site()
        || source.tick() != context.anchor.tick
        || source.source_digest()? != expected_map
        || source.fortress_id()? != context.anchor.fortress_id
    {
        return Err(stale());
    }
    if (0..3).any(|i| region.origin[i] + region.size[i] > source.map_dimensions[i]) {
        return Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "room region exceeds observed world dimensions",
        ));
    }
    let terrain = assess_terrain(requirements, &source.map, &mut checkpoint)?;
    let access = entrance
        .map(|position| {
            access::assess(
                room,
                &source.map,
                position,
                terrain.terrain_met(),
                remaining_work - work_units,
                &mut checkpoint,
            )
        })
        .transpose()?;
    let work_units = work_units + access.as_ref().map_or(0, |a| a.work_units);
    checkpoint()?;
    Ok(RoomPreflight {
        room_intent_digest: room.digest(),
        map_digest: expected_map,
        terrain,
        access,
        work_units,
    })
}
