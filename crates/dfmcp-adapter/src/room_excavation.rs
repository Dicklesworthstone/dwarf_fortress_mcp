//! Complete original room assessment and exact residual mining candidates.
//!
//! A candidate is derived from one retained spatial map. It imports no native
//! source binding, prepare token, eligibility, receipt, or dispatch authority.
//! Every native child still requires its ordinary fresh DigPlan preparation.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use dfmcp_core::{
    Capability, DfmcpError, Digest32, ErrorCode, GameTick, OperationContext, Result, RiskTier,
    StateAnchor,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape};

use crate::dig_blueprint::{self, BlueprintPart, Layout};
use crate::dig_designation::MAX_OBSERVED_TEMPERATURE;
use crate::live_spatial::SpatialStateView;
use crate::room_condition::{self, RoomAccess, TerrainAssessment};
use crate::room_intent::RoomIntent;

mod wire;

pub const POLICY: &str = "complete-original-room-residual-excavation/1";
pub const MAX_WORK: u64 = 1_000_000;
pub const MAX_BLOCKERS: usize = 128;

fn bounded() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "room excavation assessment exceeds its shared allowance",
    )
}
fn invariant() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::InternalInvariantViolation,
        "room excavation selection disagrees with its validated original region",
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    ExcavationProposed,
    TerrainShapesSatisfiedAtSample,
    Blocked,
}
impl Status {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExcavationProposed => "excavation_proposed",
            Self::TerrainShapesSatisfiedAtSample => "terrain_shapes_satisfied_at_sample",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceIdentity {
    pub anchor: StateAnchor,
    pub map_digest: Digest32,
    pub generation: u64,
    pub df_version: String,
    pub dfhack_version: String,
    pub world_folder: String,
    pub site_id: u32,
    pub map_dimensions: [u32; 3],
    pub capture_region: Region,
    pub tick: GameTick,
    pub paused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocker {
    pub domain: &'static str,
    pub reason: &'static str,
    /// None denotes an aggregate capacity refusal or an unrepresentable halo
    /// neighbor below coordinate zero, never an omitted valid target.
    pub position: Option<[u32; 3]>,
}

/// Unique non-target cells in the full three-dimensional one-cell halo.
/// Categories are exclusive, in missing/hidden/liquid/designated/hot order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HaloCounts {
    pub total: u32,
    pub matched: u32,
    pub hidden: u32,
    pub missing: u32,
    pub liquid: u32,
    pub designated: u32,
    pub hot: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub room_intent_digest: Digest32,
    pub furniture_request_digest: Digest32,
    pub source: SourceIdentity,
    pub terrain: TerrainAssessment,
    /// Current observed access only. A proposed excavation does not establish
    /// future access or native worker reachability.
    pub access: Option<RoomAccess>,
    /// Complete observed dry, undesignated, unoccupied wall selection among the
    /// required floors. Unsafe or unknown requirements remain explicit blockers.
    pub residual_targets: Vec<[u32; 3]>,
    /// Original room region, x-fastest cells, least-significant-bit first.
    pub residual_mask: Vec<u8>,
    pub layout: Option<Layout>,
    pub status: Status,
    pub blocker_count: u32,
    pub blocker_counts: BTreeMap<String, u32>,
    /// Bounded diagnostics; blocker_count and blocker_counts remain complete.
    pub blockers: Vec<Blocker>,
    pub halo: HaloCounts,
    pub occupied_floors: u32,
    pub work_units: u64,
    digest: Digest32,
}
impl Assessment {
    pub fn digest(&self) -> Digest32 {
        self.digest
    }
    fn block(&mut self, domain: &'static str, reason: &'static str, position: Option<[u32; 3]>) {
        self.blocker_count += 1;
        *self
            .blocker_counts
            .entry(format!("{domain}.{reason}"))
            .or_default() += 1;
        if self.blockers.len() < MAX_BLOCKERS {
            self.blockers.push(Blocker {
                domain,
                reason,
                position,
            });
        }
    }
}

struct Work<'a> {
    context: &'a OperationContext,
    check: &'a mut dyn FnMut() -> Result<()>,
    started: Instant,
    maximum: u64,
    used: u64,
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
    fn add(&mut self, amount: u64) -> Result<()> {
        let next = self.used.checked_add(amount).ok_or_else(bounded)?;
        if next > self.maximum {
            return Err(bounded());
        }
        if next / 64 != self.used / 64 {
            self.checkpoint()?;
        }
        self.used = next;
        Ok(())
    }
}

fn cell(map: &MapRegion, position: [u32; 3]) -> Option<&Cell> {
    map.region.index(position).and_then(|i| map.cells.get(i))
}
fn hot(cell: &Cell) -> bool {
    matches!(cell, Cell::Visible(tile)
        if tile.temperature_1 > MAX_OBSERVED_TEMPERATURE
            || tile.temperature_2 > MAX_OBSERVED_TEMPERATURE)
}

/// Assess the complete original room against one source, then compile all of
/// its residual wall targets or refuse the entire proposal. No partial layout
/// survives an unknown requirement, halo hazard, or native geometry bound.
pub fn assess_with_check<S: SpatialStateView + ?Sized>(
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
            "room excavation requires work within 1..1000000",
        ));
    }
    let mut work = Work {
        context,
        check,
        started: Instant::now(),
        maximum: maximum_work,
        used: 0,
    };
    work.checkpoint()?;
    let observed = state
        .spatial_observation()
        .ok_or_else(|| {
            DfmcpError::new(
                ErrorCode::StaleAnchor,
                "room excavation has no spatial source",
            )
        })?
        .terrain();
    let region = room.terrain().region();
    let volume = region.volume().map_err(|_| invariant())?;
    // Bound scratch allocations and source/digest copies before any expansion.
    // Single-level RoomIntent bounds the complete unique 3D halo to this box.
    let halo_bound = u64::from(region.size[0] + 2) * u64::from(region.size[1] + 2) * 3;
    let bytes = (observed.map.cells.len() as u64)
        .saturating_mul(80)
        .saturating_add(halo_bound.saturating_mul(96))
        .saturating_add((room.terrain().floors().len() as u64).saturating_mul(128))
        .saturating_add((room.canonical_bytes().len() as u64).saturating_mul(4))
        .saturating_add((volume as u64).saturating_mul(4))
        .saturating_add(65_536);
    if bytes > context.budget.max_bytes {
        return Err(bounded());
    }
    let preflight = room_condition::preflight_with_check(
        state,
        context,
        room,
        expected_map_digest,
        maximum_work,
        &mut || work.checkpoint(),
    )?;
    work.add(preflight.work_units)?;
    let mut out = Assessment {
        room_intent_digest: preflight.room_intent_digest,
        furniture_request_digest: room.furniture().digest(),
        source: SourceIdentity {
            anchor: context.anchor,
            map_digest: preflight.map_digest,
            generation: observed.bridge_generation,
            df_version: observed.df_version.clone(),
            dfhack_version: observed.dfhack_version.clone(),
            world_folder: observed.world_folder.clone(),
            site_id: observed.site_id,
            map_dimensions: observed.map_dimensions,
            capture_region: observed.map.region,
            tick: observed.tick(),
            paused: observed.paused,
        },
        terrain: preflight.terrain,
        access: preflight.access,
        residual_targets: Vec::new(),
        residual_mask: vec![0; volume.div_ceil(8)],
        layout: None,
        status: Status::Blocked,
        blocker_count: 0,
        blocker_counts: BTreeMap::new(),
        blockers: Vec::new(),
        halo: HaloCounts::default(),
        occupied_floors: 0,
        work_units: 0,
        digest: Digest32::ZERO,
    };
    if !observed.paused {
        out.block("source", "unpaused", None);
    }
    for &position in room.terrain().floors() {
        work.add(1)?;
        let value = cell(&observed.map, position);
        let status = room_condition::cell_status(value, "floor");
        if status == "matched" {
            if matches!(value, Some(Cell::Visible(tile))
                if tile.building_occupancy != 0 || tile.unit_occupancy != 0)
            {
                out.occupied_floors += 1;
            }
        } else if let Some(Cell::Visible(tile)) = value
            && status == "wrong_shape"
            && tile.shape == Shape::Wall
        {
            if tile.building_occupancy != 0 || tile.unit_occupancy != 0 {
                out.block("target", "occupied", Some(position));
                continue;
            }
            let index = region.index(position).ok_or_else(invariant)?;
            out.residual_mask[index / 8] |= 1 << (index % 8);
            out.residual_targets.push(position);
            if value.is_some_and(hot) {
                out.block("target", "hot", Some(position));
            }
        } else {
            out.block("target", status, Some(position));
        }
    }
    for &position in room.terrain().walls() {
        work.add(1)?;
        let status = room_condition::cell_status(cell(&observed.map, position), "wall");
        if status != "matched" {
            out.block("required_wall", status, Some(position));
        }
    }
    assess_halo(&mut out, &observed.map, &mut work)?;
    let layout = compile(&mut out, &mut work)?;
    if out.blocker_count == 0 {
        out.status = if layout.is_some() {
            Status::ExcavationProposed
        } else {
            Status::TerrainShapesSatisfiedAtSample
        };
        out.layout = layout;
    }
    // Include final bounded serialization work in the one shared allowance.
    work.add((room.canonical_bytes().len() + out.residual_mask.len()) as u64)?;
    work.add((out.blockers.len() + out.residual_targets.len()) as u64)?;
    out.work_units = work.used;
    out.digest = wire::digest(room, &out);
    work.checkpoint()?;
    Ok(out)
}

fn assess_halo(out: &mut Assessment, map: &MapRegion, work: &mut Work<'_>) -> Result<()> {
    let targets: BTreeSet<_> = out
        .residual_targets
        .iter()
        .map(|&[x, y, z]| (z as i32, y as i32, x as i32))
        .collect();
    let mut halo = BTreeSet::new();
    for &(z, y, x) in &targets {
        for pz in z - 1..=z + 1 {
            for py in y - 1..=y + 1 {
                for px in x - 1..=x + 1 {
                    work.add(1)?;
                    if !targets.contains(&(pz, py, px)) {
                        halo.insert((pz, py, px));
                    }
                }
            }
        }
    }
    for (z, y, x) in halo {
        work.add(1)?;
        out.halo.total += 1;
        let position = if x < 0 || y < 0 || z < 0 {
            None
        } else {
            Some([x as u32, y as u32, z as u32])
        };
        let value = position
            .filter(|p| (0..3).all(|i| p[i] < out.source.map_dimensions[i]))
            .and_then(|p| cell(map, p));
        // Shared classifier supplies presence/liquid/designation precedence;
        // the shape itself is unrestricted for non-target halo context.
        let status = room_condition::cell_status(value, "floor");
        let reason = match status {
            "missing" => {
                out.halo.missing += 1;
                Some("missing")
            }
            "hidden" => {
                out.halo.hidden += 1;
                Some("hidden")
            }
            "liquid" => {
                out.halo.liquid += 1;
                Some("liquid")
            }
            "designated" => {
                out.halo.designated += 1;
                Some("designated")
            }
            _ if value.is_some_and(hot) => {
                out.halo.hot += 1;
                Some("hot")
            }
            _ => {
                out.halo.matched += 1;
                None
            }
        };
        if let Some(reason) = reason {
            out.block("remaining_halo", reason, position);
        }
    }
    Ok(())
}

fn compile(out: &mut Assessment, work: &mut Work<'_>) -> Result<Option<Layout>> {
    if out.residual_targets.is_empty() {
        return Ok(None);
    }
    if out.residual_targets.len() > dig_blueprint::MAX_TARGETS {
        out.block("capacity", "targets", None);
    }
    let mut low = [u32::MAX; 3];
    let mut high = [0; 3];
    for &position in &out.residual_targets {
        work.add(1)?;
        for i in 0..3 {
            low[i] = low[i].min(position[i]);
            high[i] = high[i].max(position[i] + 1);
        }
    }
    if low.into_iter().any(|n| n == 0) || high.into_iter().any(|n| n > 32767) {
        out.block("capacity", "native_coordinates", None);
    }
    let size: [u32; 3] = std::array::from_fn(|i| high[i] - low[i]);
    if size.into_iter().any(|n| n > 128)
        || size.into_iter().map(u64::from).product::<u64>() > dig_blueprint::MAX_VOLUME
    {
        out.block("capacity", "capture_volume", None);
    }
    let parts = partition(&out.residual_targets, 128, work)?;
    if parts.len() > dig_blueprint::MAX_PARTS {
        out.block("capacity", "parts", None);
    }
    if partition(&out.residual_targets, 8, work)?.len() > dig_blueprint::MAX_STEPS {
        out.block("capacity", "native_regions", None);
    }
    if out.blocker_count != 0 {
        return Ok(None);
    }
    work.add(out.residual_targets.len() as u64 * 8 + parts.len() as u64)?;
    let layout = Layout::new(parts)?;
    if layout.targets() != out.residual_targets {
        return Err(invariant());
    }
    Ok(Some(layout))
}

/// Deterministic z/y/x, width-first exact cover. It never covers an already
/// satisfied floor or unselected gap and makes no minimum-part-count claim.
fn partition(targets: &[[u32; 3]], span: u32, work: &mut Work<'_>) -> Result<Vec<BlueprintPart>> {
    work.add(targets.len() as u64)?;
    let mut remaining: BTreeSet<_> = targets.iter().map(|&[x, y, z]| (z, y, x)).collect();
    let mut parts = Vec::new();
    while let Some(&(z, y, x)) = remaining.first() {
        let mut width = 1;
        while width < span {
            work.add(1)?;
            if !remaining.contains(&(z, y, x + width)) {
                break;
            }
            width += 1;
        }
        let mut height = 1;
        'rows: while height < span {
            for px in x..x + width {
                work.add(1)?;
                if !remaining.contains(&(z, y + height, px)) {
                    break 'rows;
                }
            }
            height += 1;
        }
        for py in y..y + height {
            for px in x..x + width {
                work.add(1)?;
                remaining.remove(&(z, py, px));
            }
        }
        parts.push(BlueprintPart {
            origin: [x, y, z],
            size: [width, height, 1],
        });
    }
    Ok(parts)
}

#[cfg(test)]
mod tests;
