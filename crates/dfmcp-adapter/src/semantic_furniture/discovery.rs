//! Bounded item/target choices from one retained spatial observation.
//! Suggestions preserve exact item identities but establish neither native
//! placement eligibility, hauling access, reservations nor current availability.
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::build_placement::{BuildKind, BuildSelection};
use crate::live_operations::{
    LiveItem, LiveOperationsObservation, OperationsProfile, item_entity_id,
};
use dfmcp_core::{
    Capability, DfmcpError, EntityId, ErrorCode, MapCoord, MapCuboid, OperationContext, Result,
    RiskTier,
};
use dfmcp_world::map_region::{Cell, MAX_MAP_TILES, MapRegion, Shape, Tile};

#[path = "discovery_routes.rs"]
mod routes;
pub use routes::{
    CandidateRoute, MAX_ROUTE_STEPS, MAX_ROUTE_WORK, PATH_POLICY, ROUTE_POLICY, RouteCoverage,
    RouteRequest,
};

#[path = "discovery_ranked.rs"]
mod ranked;
pub use ranked::{
    RankedDiscoveryPage, RankedDiscoveryRequest, SHORTEST_DELIVERY_POLICY, discover_ranked,
    required_ranked_bytes,
};

pub const MAX_PAIRS_PER_PAGE: usize = 4096;
pub const MAX_CANDIDATES_PER_PAGE: usize = 32;
pub const MAX_ITEMS: usize = 65_536;
pub const MAX_PAIR_OFFSET: usize = MAX_MAP_TILES * MAX_ITEMS;
const MAX_OBSERVED_TEMPERATURE: u16 = 10080;

#[derive(Clone, Debug)]
pub struct DiscoveryPolicy {
    pub scope: MapCuboid,
    pub protected: Vec<MapCuboid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveryRequest {
    pub kind: BuildKind,
    /// Canonical item identity, resolved only by searching the retained roster.
    pub item: Option<EntityId>,
    pub target: Option<[u32; 3]>,
    /// Offset in target z/y/x then eligible native-item-ID order, not results.
    pub offset: usize,
    pub limit: usize,
    pub max_pairs: usize,
    /// Optional bounded observed delivery model; never native hauling authority.
    pub route: Option<RouteRequest>,
}
impl DiscoveryRequest {
    pub fn validate(self) -> Result<()> {
        if !(1..=MAX_CANDIDATES_PER_PAGE).contains(&self.limit)
            || !(1..=MAX_PAIRS_PER_PAGE).contains(&self.max_pairs)
            || self.offset > MAX_PAIR_OFFSET
            || self.item.is_some_and(|id| id.get() == 0)
            || self.target.is_some_and(|p| {
                !(1..32767).contains(&p[0]) || !(1..32767).contains(&p[1]) || p[2] >= 32768
            })
        {
            return Err(invalid(
                "furniture discovery requires bounded item/target, offset, limit 1..32 and max_pairs 1..4096",
            ));
        }
        if let Some(route) = self.route {
            route.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryCandidate {
    pub selection: BuildSelection,
    pub position: [u32; 3],
    pub material_type: i32,
    pub material_index: i32,
    pub route: Option<CandidateRoute>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryPage {
    pub candidates: Vec<DiscoveryCandidate>,
    pub rejected_items: BTreeMap<&'static str, usize>,
    pub rejected_pairs: BTreeMap<&'static str, usize>,
    pub observed_items: usize,
    pub considered_items: usize,
    pub eligible_items: usize,
    pub total_targets: usize,
    pub total_pairs: usize,
    pub offset: usize,
    pub examined: usize,
    pub next_offset: Option<usize>,
    pub work_units: u64,
    pub routes: Option<RouteCoverage>,
}
fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}
fn exhausted() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "furniture discovery exhausted its bounded allowance",
    )
}
fn valid_area(area: MapCuboid) -> Result<()> {
    MapCuboid::new(area.min, area.max)?;
    if [
        area.min.x, area.min.y, area.min.z, area.max.x, area.max.y, area.max.z,
    ]
    .into_iter()
    .any(|v| !(0..32768).contains(&v))
    {
        return Err(invalid("invalid furniture discovery policy coordinates"));
    }
    Ok(())
}

/// Reserve complete source validation, census indexing and every possible pair.
/// The source owner separately reserves canonical evidence-policy verification.
pub fn required_bytes(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
) -> Result<u64> {
    request.validate()?;
    if policy.protected.len() > 32
        || observed.items.len() > MAX_ITEMS
        || observed.jobs.jobs.len() > 4096
        || observed.buildings.len() > 4096
        || observed.attachments.len() > 65_536
    {
        return Err(invalid(
            "furniture discovery input exceeds its complete census bounds",
        ));
    }
    valid_area(policy.scope)?;
    for &area in &policy.protected {
        valid_area(area)?;
    }
    let volume = map
        .region
        .volume()
        .map_err(|_| invalid("invalid furniture discovery region"))?;
    if map.cells.len() != volume {
        return Err(invalid(
            "furniture discovery requires a complete observed region",
        ));
    }
    let units = volume as u64
        + observed.items.len() as u64 * (32 + policy.protected.len() as u64)
        + (observed.jobs.jobs.len() + observed.attachments.len() + observed.buildings.len()) as u64
            * 32
        + request.max_pairs as u64 * (32 + policy.protected.len() as u64)
        + request.limit as u64 * 32
        + request.route.map_or(0, |route| route.max_work)
        + 128;
    Ok(units * 128)
}

struct Work<'a> {
    context: &'a OperationContext,
    deadline: Instant,
    check: &'a mut dyn FnMut() -> Result<()>,
    units: u64,
}
impl Work<'_> {
    fn checkpoint(&mut self) -> Result<()> {
        if Instant::now() >= self.deadline {
            return Err(exhausted());
        }
        self.context
            .authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        self.context
            .authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
        (self.check)()?;
        if Instant::now() >= self.deadline {
            return Err(exhausted());
        }
        Ok(())
    }
    fn charge(&mut self, count: u64) -> Result<()> {
        let previous = self.units / 128;
        self.units = self.units.checked_add(count).ok_or_else(exhausted)?;
        if self.units / 128 != previous {
            self.checkpoint()?;
        }
        Ok(())
    }
}

fn reported_kind(item: &LiveItem) -> Option<BuildKind> {
    match item.type_key.as_str() {
        "BED" | "Bed" => Some(BuildKind::Bed),
        "CHAIR" | "Chair" => Some(BuildKind::Chair),
        "TABLE" | "Table" => Some(BuildKind::Table),
        _ => None,
    }
}
fn hazardous(tile: Tile) -> bool {
    tile.liquid_depth != 0
        || tile.magma
        || tile.temperature_1 > MAX_OBSERVED_TEMPERATURE
        || tile.temperature_2 > MAX_OBSERVED_TEMPERATURE
}
fn clear_floor(tile: Tile) -> bool {
    tile.shape == Shape::Floor
        && !hazardous(tile)
        && tile.dig_designation == 0
        && tile.building_occupancy == 0
        && tile.unit_occupancy == 0
}
fn item_blocker(
    map: &MapRegion,
    item: &LiveItem,
    kind: BuildKind,
    unavailable: &BTreeSet<u32>,
    policy: &DiscoveryPolicy,
    work: &mut Work<'_>,
) -> Result<Option<&'static str>> {
    work.charge(1)?;
    if reported_kind(item) != Some(kind) {
        return Ok(Some("different_or_unknown_kind"));
    }
    if item.flags != 1 << 6 {
        return Ok(Some("not_exclusively_ground_flags"));
    }
    if item.container_native_id.is_some()
        || item.holder_building_native_id.is_some()
        || unavailable.contains(&item.native_id)
    {
        return Ok(Some("contained_held_or_job_attached"));
    }
    if item.stack_size != 1 {
        return Ok(Some("not_singleton"));
    }
    if item.material_type < 0 {
        return Ok(Some("unknown_material"));
    }
    let p = item.raw_position;
    if [p.x, p.y, p.z].iter().any(|n| !(0..32768).contains(n)) {
        return Ok(Some("unestablished_position"));
    }
    if !policy.scope.contains(p) {
        return Ok(Some("outside_scope"));
    }
    for protected in &policy.protected {
        work.charge(1)?;
        if protected.contains(p) {
            return Ok(Some("protected_item"));
        }
    }
    let Some(index) = map.region.index([p.x as u32, p.y as u32, p.z as u32]) else {
        return Ok(Some("missing_item_terrain"));
    };
    Ok(match map.cells[index] {
        Cell::Unallocated => Some("missing_item_terrain"),
        Cell::Hidden => Some("hidden_item_terrain"),
        Cell::Visible(tile) if !clear_floor(tile) => Some("item_not_on_clear_dry_floor"),
        Cell::Visible(_) => None,
    })
}
fn target_blocker(
    map: &MapRegion,
    target: [u32; 3],
    jobs: &BTreeSet<MapCoord>,
    policy: &DiscoveryPolicy,
    work: &mut Work<'_>,
) -> Result<Option<&'static str>> {
    let [x, y, z] = target;
    let center = MapCoord::new(x as i32, y as i32, z as i32);
    let halo = MapCuboid::new(
        MapCoord::new(x as i32 - 1, y as i32 - 1, z as i32),
        MapCoord::new(x as i32 + 1, y as i32 + 1, z as i32),
    )?;
    work.charge(1)?;
    if !policy.scope.contains_cuboid(halo) {
        return Ok(Some("outside_scope"));
    }
    for protected in &policy.protected {
        work.charge(1)?;
        if dfmcp_core::cuboids_intersect(protected, &halo) {
            return Ok(Some("protected_halo"));
        }
    }
    for hy in y - 1..=y + 1 {
        for hx in x - 1..=x + 1 {
            work.charge(1)?;
            let index = map
                .region
                .index([hx, hy, z])
                .ok_or_else(|| invalid("furniture discovery lost the complete target halo"))?;
            match map.cells[index] {
                Cell::Unallocated => return Ok(Some("missing_context")),
                Cell::Hidden => return Ok(Some("hidden_context")),
                Cell::Visible(tile) if hazardous(tile) => return Ok(Some("known_hazard")),
                Cell::Visible(_) => {}
            }
        }
    }
    let index = map
        .region
        .index(target)
        .ok_or_else(|| invalid("missing furniture target"))?;
    let Cell::Visible(tile) = map.cells[index] else {
        return Err(invalid("furniture discovery lost its visible target"));
    };
    if tile.shape != Shape::Floor {
        return Ok(Some("not_floor"));
    }
    if tile.dig_designation != 0 {
        return Ok(Some("existing_designation"));
    }
    if tile.building_occupancy != 0 || tile.unit_occupancy != 0 || jobs.contains(&center) {
        return Ok(Some("occupied_or_job"));
    }
    for p in [[x - 1, y, z], [x + 1, y, z], [x, y - 1, z], [x, y + 1, z]] {
        work.charge(1)?;
        let index = map
            .region
            .index(p)
            .ok_or_else(|| invalid("missing furniture stance"))?;
        if matches!(map.cells[index], Cell::Visible(t) if clear_floor(t))
            && !jobs.contains(&MapCoord::new(p[0] as i32, p[1] as i32, p[2] as i32))
        {
            return Ok(None);
        }
    }
    Ok(Some("no_clear_floor_neighbor"))
}

/// Enumerate a source-bound Cartesian domain without materializing it. Empty
/// pages retain continuation; no rejected pair or item implies global absence.
pub fn discover(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
    context: &OperationContext,
    mut checkpoint: impl FnMut() -> Result<()>,
) -> Result<DiscoveryPage> {
    context.budget.validate()?;
    let mut work = Work {
        context,
        deadline: Instant::now()
            .checked_add(Duration::from_millis(context.budget.max_wall_millis))
            .ok_or_else(exhausted)?,
        check: &mut checkpoint,
        units: 0,
    };
    work.checkpoint()?;
    let bytes = required_bytes(map, observed, policy, request)?;
    let entities = map.cells.len()
        + observed.items.len()
        + observed.jobs.jobs.len()
        + observed.buildings.len()
        + 1;
    if context.budget.max_bytes < bytes || entities > context.budget.max_entities as usize {
        return Err(exhausted());
    }
    map.validate()
        .map_err(|_| invalid("invalid retained furniture terrain"))?;
    observed.validate_profile(OperationsProfile::PagedV1_4)?;
    if !observed.jobs.paused {
        return Err(invalid("furniture discovery requires a paused source"));
    }
    work.charge(entities as u64 + observed.attachments.len() as u64)?;
    work.checkpoint()?;
    let [sx, sy, sz] = map.region.size;
    let nx = sx.saturating_sub(2) as usize;
    let ny = sy.saturating_sub(2) as usize;
    let total_targets = if let Some(target) = request.target {
        let [ox, oy, _] = map.region.origin;
        if map.region.index(target).is_none()
            || target[0] <= ox
            || target[1] <= oy
            || target[0] >= ox + sx - 1
            || target[1] >= oy + sy - 1
        {
            return Err(invalid(
                "selected target requires a complete retained same-level halo",
            ));
        }
        1
    } else {
        nx * ny * sz as usize
    };
    let mut unavailable = BTreeSet::new();
    for attachment in &observed.attachments {
        work.charge(1)?;
        unavailable.insert(attachment.item_native_id);
    }
    for item in &observed.items {
        work.charge(1)?;
        if let Some(container) = item.container_native_id {
            unavailable.insert(container);
        }
    }
    let mut jobs = BTreeSet::new();
    for job in &observed.jobs.jobs {
        work.charge(1)?;
        jobs.insert(job.position);
    }
    let mut route_model = request
        .route
        .map(|route| routes::Model::new(map, observed, policy, &jobs, route, &mut work))
        .transpose()?;
    let mut eligible = Vec::new();
    let mut rejected_items = BTreeMap::new();
    let mut considered_items = 0;
    for item in &observed.items {
        work.charge(1)?;
        if request
            .item
            .is_some_and(|id| item_entity_id(item.native_id) != id)
        {
            continue;
        }
        considered_items += 1;
        if let Some(reason) =
            item_blocker(map, item, request.kind, &unavailable, policy, &mut work)?
        {
            *rejected_items.entry(reason).or_default() += 1;
        } else {
            eligible.push(item);
        }
    }
    if request.item.is_some() && considered_items == 0 {
        return Err(invalid(
            "selected canonical item is absent from this exact observation",
        ));
    }
    let total_pairs = total_targets
        .checked_mul(eligible.len())
        .ok_or_else(exhausted)?;
    if request.offset > total_pairs {
        return Err(invalid(
            "furniture discovery offset exceeds the retained pair domain",
        ));
    }
    let mut page = DiscoveryPage {
        candidates: Vec::new(),
        rejected_items,
        rejected_pairs: BTreeMap::new(),
        observed_items: observed.items.len(),
        considered_items,
        eligible_items: eligible.len(),
        total_targets,
        total_pairs,
        offset: request.offset,
        examined: 0,
        next_offset: None,
        work_units: 0,
        routes: None,
    };
    let end = request
        .offset
        .saturating_add(request.max_pairs)
        .min(total_pairs);
    for index in request.offset..end {
        work.checkpoint()?;
        let origin = index / eligible.len();
        let item = eligible[index % eligible.len()];
        let [ox, oy, oz] = map.region.origin;
        let target = request.target.unwrap_or_else(|| {
            [
                ox + 1 + (origin % nx) as u32,
                oy + 1 + ((origin / nx) % ny) as u32,
                oz + (origin / (nx * ny)) as u32,
            ]
        });
        page.examined += 1;
        if let Some(reason) = target_blocker(map, target, &jobs, policy, &mut work)? {
            *page.rejected_pairs.entry(reason).or_default() += 1;
            continue;
        }
        let route = if let Some(model) = &mut route_model {
            match model.select(item, target, &mut work)? {
                routes::Selection::Candidate(route) => Some(route),
                routes::Selection::Rejected(reason) => {
                    *page.rejected_pairs.entry(reason).or_default() += 1;
                    continue;
                }
            }
        } else {
            None
        };
        page.candidates.push(DiscoveryCandidate {
            selection: BuildSelection::new(request.kind, item.native_id, target)?,
            position: [
                item.raw_position.x as u32,
                item.raw_position.y as u32,
                item.raw_position.z as u32,
            ],
            material_type: item.material_type,
            material_index: item.material_index,
            route,
        });
        if page.candidates.len() == request.limit {
            break;
        }
    }
    let next = request.offset + page.examined;
    page.next_offset = (next < total_pairs).then_some(next);
    work.checkpoint()?;
    page.work_units = work.units;
    page.routes = route_model.map(routes::Model::coverage);
    Ok(page)
}

#[cfg(test)]
#[path = "discovery_tests.rs"]
mod tests;
