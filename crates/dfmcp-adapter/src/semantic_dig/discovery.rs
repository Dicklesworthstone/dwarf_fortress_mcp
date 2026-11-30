//! Bounded candidate rectangles from retained spatial evidence. These are
//! suggestions for the ordinary Mine planner, never native eligibility proofs.
//! Spatial/1.8 does not observe aquifers, features or natural-wall material.

use std::collections::{BTreeMap, BTreeSet};

use dfmcp_core::{
    Capability, DfmcpError, ErrorCode, MapCoord, MapCuboid, OperationContext, Result, RiskTier,
};
use dfmcp_world::map_reachability::Reachability;
use dfmcp_world::map_region::{Cell, MAX_MAP_TILES, MapRegion, Shape};

use crate::dig_designation::DigRegion;

pub const MAX_ORIGINS_PER_PAGE: usize = 4096;
pub const MAX_CANDIDATES_PER_PAGE: usize = 32;
const MAX_OBSERVED_TEMPERATURE: u16 = 10080;

#[derive(Clone, Debug)]
pub struct DiscoveryPolicy {
    pub scope: MapCuboid,
    pub protected: Vec<MapCuboid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveryRequest {
    pub width: u32,
    pub height: u32,
    /// Offset in the complete z/y/x ordered origin grid, not in filtered results.
    pub offset: usize,
    pub limit: usize,
    pub max_origins: usize,
}

impl DiscoveryRequest {
    pub fn validate(self) -> Result<()> {
        if !(1..=8).contains(&self.width)
            || !(1..=8).contains(&self.height)
            || !(1..=MAX_CANDIDATES_PER_PAGE).contains(&self.limit)
            || !(1..=MAX_ORIGINS_PER_PAGE).contains(&self.max_origins)
            || self.offset > MAX_MAP_TILES
        {
            return Err(invalid(
                "mining discovery needs width/height 1..8, limit 1..32, max_origins 1..4096 and a bounded origin offset",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscoveryBlocker {
    OutsideScope,
    ProtectedBlock,
    MissingContext,
    HiddenContext,
    KnownHazard,
    NotWall,
    ExistingDesignation,
    OccupiedOrJob,
    NoObservedApproach,
}

impl DiscoveryBlocker {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OutsideScope => "outside_scope",
            Self::ProtectedBlock => "protected_block",
            Self::MissingContext => "missing_context",
            Self::HiddenContext => "hidden_context",
            Self::KnownHazard => "known_hazard",
            Self::NotWall => "not_wall",
            Self::ExistingDesignation => "existing_designation",
            Self::OccupiedOrJob => "occupied_or_job",
            Self::NoObservedApproach => "no_observed_approach",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryPage {
    pub candidates: Vec<DigRegion>,
    /// Target coordinates to closest side-adjacent stance and modeled step count.
    pub approaches: BTreeMap<[u32; 5], ([u32; 3], u32)>,
    /// First blocking reason per examined origin. Counts never imply global absence.
    pub rejected: BTreeMap<DiscoveryBlocker, usize>,
    pub offset: usize,
    pub examined: usize,
    pub total_origins: usize,
    pub next_offset: Option<usize>,
    pub work_units: u64,
}

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn intersects(a: MapCuboid, b: MapCuboid) -> bool {
    a.min.x <= b.max.x
        && b.min.x <= a.max.x
        && a.min.y <= b.max.y
        && b.min.y <= a.max.y
        && a.min.z <= b.max.z
        && b.min.z <= a.max.z
}

fn valid_area(area: MapCuboid) -> Result<()> {
    MapCuboid::new(area.min, area.max)?;
    if [
        area.min.x, area.min.y, area.min.z, area.max.x, area.max.y, area.max.z,
    ]
    .into_iter()
    .any(|n| !(0..32768).contains(&n))
    {
        return Err(invalid("discovery policy has invalid native coordinates"));
    }
    Ok(())
}

/// Conservative logical work reservation, including complete input validation,
/// job indexing, every protected-area comparison and every possible halo visit.
pub fn required_bytes(
    map: &MapRegion,
    job_count: usize,
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
) -> Result<u64> {
    required_bytes_from(map, job_count, policy, request, None)
}

/// Reserve a full route projection and flood when a staging tile is selected.
pub fn required_bytes_from(
    map: &MapRegion,
    job_count: usize,
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
    approach_from: Option<[u32; 3]>,
) -> Result<u64> {
    if approach_from.is_some_and(|p| p.iter().any(|&n| n > 32767)) {
        return Err(invalid("approach coordinates must be in the native range 0..32768"));
    }
    request.validate()?;
    if policy.protected.len() > 32 || job_count > MAX_MAP_TILES {
        return Err(invalid("mining discovery input exceeds its bounded census"));
    }
    valid_area(policy.scope)?;
    for &area in &policy.protected {
        valid_area(area)?;
    }
    let volume = map
        .region
        .volume()
        .map_err(|_| invalid("invalid discovery region"))?;
    if map.cells.len() != volume {
        return Err(invalid(
            "mining discovery requires the complete observed region",
        ));
    }
    let halo = u64::from((request.width + 2) * (request.height + 2) * 3);
    // Each indexed lookup is bounded by the native map extent. 128 bytes per
    // logical operation conservatively includes ordered-set and response work.
    let route_work = if approach_from.is_some() {
        volume as u64 * (32 + policy.protected.len() as u64)
            + request.max_origins as u64 * 2 * u64::from(request.width + request.height)
    } else {
        0
    };
    Ok((route_work + volume as u64
        + job_count as u64 * 16
        + request.max_origins as u64 * (halo * 2 + policy.protected.len() as u64 + 1)
        + request.limit as u64 * 16
        + 64)
        * 128)
}

/// Search only this authorized retained map. The shell supplies an independent
/// policy and a shrinking-deadline/cancellation checkpoint; no I/O or mutation is
/// performed by the search. Every origin is visited at most once across pages.
pub fn discover(
    map: &MapRegion,
    jobs: &[MapCoord],
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
    context: &OperationContext,
    checkpoint: impl FnMut() -> Result<()>,
) -> Result<DiscoveryPage> {
    discover_from(map, jobs, policy, request, None, context, checkpoint)
}

/// Optionally require a modeled route from one staging tile in this observation.
pub fn discover_from(
    map: &MapRegion,
    jobs: &[MapCoord],
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
    approach_from: Option<[u32; 3]>,
    context: &OperationContext,
    mut checkpoint: impl FnMut() -> Result<()>,
) -> Result<DiscoveryPage> {
    context.budget.validate()?;
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
    checkpoint()?;
    let bytes = required_bytes_from(map, jobs.len(), policy, request, approach_from)?;
    if context.budget.max_bytes < bytes
        || map.cells.len().saturating_add(jobs.len()) > context.budget.max_entities as usize
    {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "complete mining discovery work exceeds the operation allowance",
        ));
    }
    map.validate()
        .map_err(|_| invalid("invalid retained discovery terrain"))?;
    let occupied: BTreeSet<_> = jobs.iter().copied().collect();
    let [sx, sy, sz] = map.region.size;
    // Keep a full one-cell 3D halo inside the retained observation. Saturating
    // subtraction makes undersized maps an explicit complete empty domain.
    let nx = sx.saturating_sub(request.width + 1) as usize;
    let ny = sy.saturating_sub(request.height + 1) as usize;
    let nz = sz.saturating_sub(2) as usize;
    let total = nx * ny * nz;
    if request.offset > total {
        return Err(invalid(
            "mining discovery offset exceeds the observed origin domain",
        ));
    }
    let mut page = DiscoveryPage {
        candidates: Vec::new(),
        approaches: BTreeMap::new(),
        rejected: BTreeMap::new(),
        offset: request.offset,
        examined: 0,
        total_origins: total,
        next_offset: None,
        work_units: map.cells.len() as u64 + jobs.len() as u64,
    };
    let routes = approach_from.map(|root| {
        approach_routes(map, &occupied, policy, root, &mut page.work_units, &mut checkpoint)
    }).transpose()?;
    let end = request
        .offset
        .saturating_add(request.max_origins)
        .min(total);
    for index in request.offset..end {
        checkpoint()?;
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        let [ox, oy, oz] = map.region.origin;
        // total > 0 inside this loop, so nx and ny cannot be zero.
        let region = DigRegion::new(
            ox + 1 + (index % nx) as u32,
            oy + 1 + ((index / nx) % ny) as u32,
            oz + 1 + (index / (nx * ny)) as u32,
            request.width,
            request.height,
        )?;
        let blocker = candidate_blocker(map, &occupied, policy, region, &mut page.work_units)?;
        page.examined += 1;
        if let Some(blocker) = blocker {
            *page.rejected.entry(blocker).or_default() += 1;
        } else {
            if let Some(routes) = &routes {
                let stance = closest_stance(routes, region, &mut page.work_units);
                let Some(approach) = stance else {
                    *page.rejected.entry(DiscoveryBlocker::NoObservedApproach).or_default() += 1;
                    continue;
                };
                page.approaches.insert(region.coordinates(), approach);
            }
            page.candidates.push(region);
            if page.candidates.len() == request.limit {
                break;
            }
        }
    }
    let next = request.offset + page.examined;
    page.next_offset = (next < total).then_some(next);
    checkpoint()?;
    context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
    Ok(page)
}

/// Compare only side faces. A floor touching a corner or a different level
/// does not provide a stance for the first wall of this rectangle.
fn closest_stance(
    routes: &Reachability,
    region: DigRegion,
    work: &mut u64,
) -> Option<([u32; 3], u32)> {
    let [x, y, z, width, height] = region.coordinates();
    let north_south = (x..x + width).flat_map(|px| [[px, y - 1, z], [px, y + height, z]]);
    let east_west = (y..y + height).flat_map(|py| [[x - 1, py, z], [x + width, py, z]]);
    *work += 2 * u64::from(width + height);
    north_south.chain(east_west)
        .filter_map(|[px, py, pz]| {
            routes.distance_to([px, py, pz]).map(|distance| (distance, py, px))
        })
        .min()
        .map(|(distance, py, px)| ([px, py, z], distance))
}

/// Project the existing floor/stair route model onto the authorized terrain.
fn approach_routes(
    map: &MapRegion,
    occupied: &BTreeSet<MapCoord>,
    policy: &DiscoveryPolicy,
    root: [u32; 3],
    work: &mut u64,
    checkpoint: &mut impl FnMut() -> Result<()>,
) -> Result<Reachability> {
    let mut projection = map.clone();
    for (index, cell) in projection.cells.iter_mut().enumerate() {
        if index.is_multiple_of(128) {
            checkpoint()?;
        }
        let [x, y, z] = map.region.position(index).ok_or_else(|| invalid("invalid approach cell"))?;
        let pos = MapCoord::new(x as i32, y as i32, z as i32);
        *work += 1 + policy.protected.len() as u64;
        if !policy.scope.contains(pos) || policy.protected.iter().any(|a| a.contains(pos))
            || occupied.contains(&pos)
            || matches!(cell, Cell::Visible(t) if t.dig_designation != 0 || t.magma
                || t.temperature_1 > MAX_OBSERVED_TEMPERATURE || t.temperature_2 > MAX_OBSERVED_TEMPERATURE)
        {
            *cell = Cell::Unallocated;
        }
    }
    let routes = Reachability::compute(&projection, &[root], 8 * map.cells.len() as u64)
        .map_err(|_| invalid("approach_from must be an observed permitted route tile"))?;
    checkpoint()?;
    *work += routes.work_units;
    Ok(routes)
}

fn candidate_blocker(
    map: &MapRegion,
    jobs: &BTreeSet<MapCoord>,
    policy: &DiscoveryPolicy,
    region: DigRegion,
    work: &mut u64,
) -> Result<Option<DiscoveryBlocker>> {
    *work += 1;
    if !policy.scope.contains_cuboid(region.halo())
        || !policy.scope.contains_cuboid(region.write_area())
    {
        return Ok(Some(DiscoveryBlocker::OutsideScope));
    }
    for &protected in &policy.protected {
        *work += 1;
        if intersects(protected, region.write_area()) {
            return Ok(Some(DiscoveryBlocker::ProtectedBlock));
        }
    }
    let [x, y, z, width, height] = region.coordinates();
    for hz in z - 1..=z + 1 {
        for hy in y - 1..=y + height {
            for hx in x - 1..=x + width {
                *work += 1;
                let index = map
                    .region
                    .index([hx, hy, hz])
                    .ok_or_else(|| invalid("mining discovery lost its complete halo"))?;
                let tile = match map.cells[index] {
                    Cell::Unallocated => return Ok(Some(DiscoveryBlocker::MissingContext)),
                    Cell::Hidden => return Ok(Some(DiscoveryBlocker::HiddenContext)),
                    Cell::Visible(tile) => tile,
                };
                if tile.liquid_depth > 0
                    || tile.magma
                    || tile.temperature_1 > MAX_OBSERVED_TEMPERATURE
                    || tile.temperature_2 > MAX_OBSERVED_TEMPERATURE
                {
                    return Ok(Some(DiscoveryBlocker::KnownHazard));
                }
                if hz == z && (x..x + width).contains(&hx) && (y..y + height).contains(&hy) {
                    if tile.shape != Shape::Wall {
                        return Ok(Some(DiscoveryBlocker::NotWall));
                    }
                    if tile.dig_designation != 0 {
                        return Ok(Some(DiscoveryBlocker::ExistingDesignation));
                    }
                    if tile.building_occupancy != 0
                        || tile.unit_occupancy != 0
                        || jobs.contains(&MapCoord::new(hx as i32, hy as i32, hz as i32))
                    {
                        return Ok(Some(DiscoveryBlocker::OccupiedOrJob));
                    }
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[path = "discovery_tests.rs"]
mod tests;
