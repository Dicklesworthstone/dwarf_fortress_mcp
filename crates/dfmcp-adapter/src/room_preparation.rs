//! Select the next bounded preparation stage for one complete original room.
//!
//! This coordinator borrows one published spatial/operations state. It creates
//! no native owner, receipt, eligibility or completion evidence. A caller may
//! expose only the action family selected by `stage`; child assessments remain
//! diagnostics and retain their own exact source identities and digests.

use std::time::Instant;

use dfmcp_core::{Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier};
use dfmcp_world::map_region::Cell;

use crate::live_operations::MAX_BUILDINGS;
use crate::live_spatial::SpatialStateView;
use crate::operations_analysis::OperationsStateView;
use crate::room_excavation;
use crate::room_intent::RoomIntent;
use crate::room_stock;

pub const POLICY: &str = "complete-original-room-preparation/1";
pub const MAX_WORK: u64 = 1_000_000;

fn bounded() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "room preparation exceeds its shared work, source or scratch allowance",
    )
}

fn stale() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::StaleAnchor,
        "room preparation requires one current coherent spatial/operations source",
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    ExistingPlacementRequiresOriginalOwner,
    Excavation,
    Blocked,
    Production,
    /// Inventory matches the complete original. Exact delivery routes and the
    /// original dependency graph still require the ordinary routing analysis.
    Delivery,
}
impl Stage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExistingPlacementRequiresOriginalOwner => {
                "existing_placement_requires_original_owner"
            }
            Self::Excavation => "excavation",
            Self::Blocked => "blocked",
            Self::Production => "production",
            Self::Delivery => "delivery",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocker {
    pub reason: &'static str,
    pub position: Option<[u32; 3]>,
    /// A current roster identity is a diagnostic, never proof that the building
    /// belongs to this room's original native construction owner.
    pub building_native_id: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub stage: Stage,
    /// Preserve the child's complete diagnostic report and digest. Its layout
    /// is a selected handoff candidate only when stage is Excavation.
    pub excavation: room_excavation::Assessment,
    pub stock: Option<room_stock::Report>,
    /// At most one placement blocker per original target, or one stage blocker.
    /// Detailed terrain and inventory reasons remain in the child assessments.
    pub blockers: Vec<Blocker>,
    pub work_units: u64,
}

struct Work<'a> {
    context: &'a OperationContext,
    check: &'a mut dyn FnMut() -> Result<()>,
    started: Instant,
    used: u64,
    maximum: u64,
}
impl Work<'_> {
    fn checkpoint(&mut self) -> Result<()> {
        (self.check)()?;
        self.context
            .authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if self.started.elapsed().as_millis() >= u128::from(self.context.budget.max_wall_millis) {
            return Err(bounded());
        }
        Ok(())
    }

    fn admit(&self, amount: u64) -> Result<()> {
        if self
            .used
            .checked_add(amount)
            .is_none_or(|n| n > self.maximum)
        {
            return Err(bounded());
        }
        Ok(())
    }

    fn charge(&mut self, amount: u64) -> Result<()> {
        self.admit(amount)?;
        let previous = self.used;
        self.used += amount;
        if self.used / 64 != previous / 64 {
            self.checkpoint()?;
        }
        Ok(())
    }

    fn remaining(&self) -> Result<u64> {
        self.maximum
            .checked_sub(self.used)
            .filter(|n| *n > 0)
            .ok_or_else(bounded)
    }
}

/// Inspect all original targets against both map flags and the complete native
/// building roster. Pending construction can already have a footprint before
/// map occupancy appears; neither observation proves ownership or completion.
fn existing_placements<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    excavation: &room_excavation::Assessment,
    work: &mut Work<'_>,
) -> Result<Vec<Blocker>> {
    let source = state.spatial_observation().ok_or_else(stale)?;
    let observed = state.operations_observation().ok_or_else(stale)?;
    let map = &source.terrain().map;
    if state
        .operations_snapshot()
        .is_none_or(|snapshot| snapshot.anchor() != context.anchor)
        || observed.jobs.bridge_generation != source.terrain().bridge_generation
        || observed.jobs.tick() != context.anchor.tick
        || observed.jobs.paused != source.terrain().paused
        || observed.jobs.world_folder != room.furniture().folder()
        || i64::from(observed.jobs.site_id) != i64::from(room.furniture().site())
    {
        return Err(stale());
    }

    let slots = &room.furniture().request().slots;
    let buildings = &observed.buildings;
    // Published operations states have already validated fixed-size building
    // fields and type keys (<=128 bytes). Admit the entire roster and every
    // comparison before reading footprints or allocating any diagnostics.
    if buildings.len() > MAX_BUILDINGS
        || map.cells.len().saturating_add(buildings.len()) > context.budget.max_entities as usize
    {
        return Err(bounded());
    }
    let scan_work = (slots.len() as u64)
        .checked_mul(buildings.len() as u64 + 1)
        .and_then(|n| n.checked_add(1))
        .ok_or_else(bounded)?;
    work.admit(scan_work)?;
    let bytes = (map.cells.len() as u64)
        .saturating_mul(80)
        .saturating_add((buildings.len() as u64).saturating_mul(256))
        .saturating_add((room.canonical_bytes().len() as u64).saturating_mul(4))
        .saturating_add((room.terrain().floors().len() as u64).saturating_mul(128))
        .saturating_add((room.terrain().walls().len() as u64).saturating_mul(128))
        .saturating_add((slots.len() as u64).saturating_mul(256))
        .saturating_add(excavation.residual_mask.len() as u64)
        .saturating_add(65_536);
    if bytes > context.budget.max_bytes {
        return Err(bounded());
    }
    work.charge(1)?;
    work.checkpoint()?;
    let mut blockers = Vec::new();
    for slot in slots {
        work.charge(1)?;
        let occupied = matches!(
            map.region.index(slot.target).and_then(|index| map.cells.get(index)),
            Some(Cell::Visible(tile)) if tile.building_occupancy != 0
        );
        let [x, y, z] = slot.target.map(i64::from);
        let mut building_native_id = None;
        // Do not stop at the first match: complete admitted work and the minimum
        // native ID make diagnostics independent of incidental roster ordering.
        for building in buildings {
            work.charge(1)?;
            if i64::from(building.z) == z
                && i64::from(building.x1) <= x
                && x <= i64::from(building.x2)
                && i64::from(building.y1) <= y
                && y <= i64::from(building.y2)
            {
                building_native_id = Some(
                    building_native_id.map_or(building.native_id, |current: u32| {
                        current.min(building.native_id)
                    }),
                );
            }
        }
        if occupied || building_native_id.is_some() {
            blockers.push(Blocker {
                reason: if occupied {
                    "existing_building_occupancy"
                } else {
                    "existing_building_footprint"
                },
                position: Some(slot.target),
                building_native_id,
            });
        }
    }
    work.checkpoint()?;
    Ok(blockers)
}

fn finish(mut assessment: Assessment, work: &mut Work<'_>) -> Result<Assessment> {
    work.charge(1)?;
    work.checkpoint()?;
    assessment.work_units = work.used;
    Ok(assessment)
}

fn block(assessment: &mut Assessment, reason: &'static str) {
    assessment.stage = Stage::Blocked;
    assessment.blockers.push(Blocker {
        reason,
        position: None,
        building_native_id: None,
    });
}

/// Choose one next stage without weakening any original floor, wall, entrance,
/// furniture constraint, exclusion or dependency. Child analysis shares this
/// operation's cumulative work allowance, deadline and cooperative caller check.
///
/// Already occupied original targets require their original receipt-backed
/// owner; this function never treats installed furniture as an inventory deficit
/// and never declares a completed room. Delivery remains a separate exact route
/// assessment, and future produced furniture has no guaranteed position/access.
pub fn prepare_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    expected_map_digest: Digest32,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Assessment> {
    if maximum_work == 0 || maximum_work > MAX_WORK {
        return Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "room preparation requires work within 1..1000000",
        ));
    }
    let mut work = Work {
        context,
        check,
        started: Instant::now(),
        used: 0,
        maximum: maximum_work,
    };
    work.checkpoint()?;
    let excavation = room_excavation::assess_with_check(
        state,
        context,
        room,
        expected_map_digest,
        work.remaining()?,
        &mut || work.checkpoint(),
    )?;
    work.charge(excavation.work_units)?;
    let blockers = existing_placements(state, context, room, &excavation, &mut work)?;
    let mut assessment = Assessment {
        stage: Stage::Blocked,
        excavation,
        stock: None,
        blockers,
        work_units: 0,
    };
    if !assessment.blockers.is_empty() {
        assessment.stage = Stage::ExistingPlacementRequiresOriginalOwner;
        return finish(assessment, &mut work);
    }
    match assessment.excavation.status {
        room_excavation::Status::Blocked => {
            block(&mut assessment, "excavation_blocked");
            return finish(assessment, &mut work);
        }
        room_excavation::Status::ExcavationProposed => {
            assessment.stage = Stage::Excavation;
            return finish(assessment, &mut work);
        }
        room_excavation::Status::TerrainShapesSatisfiedAtSample => {}
    }
    if !assessment.excavation.terrain.terrain_met() {
        block(&mut assessment, "terrain_not_satisfied");
        return finish(assessment, &mut work);
    }
    if room.entrance().is_some()
        && assessment
            .excavation
            .access
            .as_ref()
            .is_none_or(|access| !access.established())
    {
        block(&mut assessment, "retained_access_unestablished");
        return finish(assessment, &mut work);
    }
    // Only the terrain-satisfied branch reaches stock: residual geometry and
    // deficit diagnostics are empty. Reserve the retained report and bounded
    // access approaches before the stock analyzer admits its larger scratch.
    let retained_bytes = 4096u64
        .saturating_add(assessment.excavation.residual_mask.len() as u64)
        .saturating_add((room.furniture().request().slots.len() as u64).saturating_mul(256));
    let mut stock_context = context.clone();
    stock_context.budget.max_bytes = context
        .budget
        .max_bytes
        .checked_sub(retained_bytes)
        .filter(|n| *n > 0)
        .ok_or_else(bounded)?;
    work.checkpoint()?;
    let stock =
        room_stock::assess_with_check(state, &stock_context, room, work.remaining()?, &mut || {
            work.checkpoint()
        })?;
    work.charge(stock.work_units)?;
    if !stock.blockers.is_empty() {
        block(&mut assessment, "stock_blocked");
    } else if stock.proposal_available() {
        assessment.stage = Stage::Production;
    } else if stock.rows.iter().all(|row| row.additional_needed == 0) {
        assessment.stage = Stage::Delivery;
    } else {
        return Err(DfmcpError::new(
            ErrorCode::InternalInvariantViolation,
            "room stock omitted a positive unblocked original deficit",
        ));
    }
    assessment.stock = Some(stock);
    finish(assessment, &mut work)
}

#[cfg(test)]
mod tests;
