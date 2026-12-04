//! Choose a concrete original room from a bounded grid of possible origins.
//! Selection is performed once, before the ordinary room source is sealed.

use super::*;
use crate::server::connected_room::ConnectedRoomRequest;
use dfmcp_world::terrain::region_tiles;

const MAX_ORIGINS: u32 = 16;
const MAX_GEOMETRY_WORK: u64 = 131_072;
// Geometry visits, route visits and conservative bounded terrain lookups share
// this meter across every candidate; each access domain has at most 1024 cells.
const MAX_CONNECTED_RANKING_WORK: u64 = (MAX_ORIGINS as u64) * 1_024 * 514;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    template: String,
    version: u8,
    origin_grid: [u8; 2],
    #[serde(deserialize_with = "ProvisionedRoomRequest::deserialize_current")]
    room: ProvisionedRoomRequest,
}

pub(crate) fn is_request(raw: &str) -> bool {
    #[derive(Deserialize)]
    struct Header {
        template: String,
    }
    raw.len() <= MAX_REQUEST_BYTES
        && serde_json::from_str::<Header>(raw).is_ok_and(|header| {
            matches!(
                header.template.as_str(),
                "site_provisioned_room" | "site_connected_room"
            )
        })
}

impl Request {
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        if raw.len() > MAX_REQUEST_BYTES {
            return Err(bounds("room site request exceeds 65536 bytes"));
        }
        let request: Self = serde_json::from_str(raw)
            .map_err(|error| invalid(format!("invalid room site request: {error}")))?;
        let [width, height] = request.origin_grid;
        if request.template != "site_provisioned_room" || request.version != 1 {
            return Err(invalid(
                "room siting requires site_provisioned_room version 1",
            ));
        }
        if width == 0 || height == 0 || u32::from(width) * u32::from(height) > MAX_ORIGINS {
            return Err(bounds(
                "room siting requires one to sixteen possible origins",
            ));
        }
        Ok(request)
    }

    /// Only the room origin moves. Workshop sites, labor choices and finite
    /// resource permissions always retain their original absolute meaning.
    fn room_at(&self, dx: u8, dy: u8) -> Result<ProvisionedRoomRequest> {
        self.room.shifted_for_siting(dx, dy)
    }

    pub(crate) fn select<T>(
        &self,
        snapshot: &WorldSnapshot,
        check_budget: impl Fn() -> Result<()>,
        mut prepare: impl FnMut(&ProvisionedRoomRequest) -> Result<T>,
    ) -> Result<(T, Json)> {
        check_budget()?;
        let footprints = laboratory_building_footprints(snapshot)?;
        let mut work = 0_u64;
        let mut ranked = Vec::new();
        let [width, height] = self.origin_grid;
        for dy in 0..height {
            for dx in 0..width {
                check_budget()?;
                let room = self.room_at(dx, dy)?;
                let (origin, template) = room.layout.geometry();
                let layout = BlueprintPlanner.layout(origin, template)?;
                let regions = layout.excavations().len() + layout.office_walls().len();
                work =
                    work.saturating_add((regions as u64).saturating_mul(footprints.len() as u64));
                work = work.saturating_add(layout.tile_count());
                for wall in layout.office_walls() {
                    work = work.saturating_add(
                        wall.tile_count()
                            .ok_or_else(|| bounds("site wall area overflow"))?,
                    );
                }
                if work > MAX_GEOMETRY_WORK {
                    return Err(bounds(
                        "room site search exceeds its shared geometry work budget",
                    ));
                }
                if let Some(excavation_tiles) = excavation_cost(snapshot, &layout, &footprints) {
                    ranked.push((excavation_tiles, dy, dx));
                }
            }
        }
        // Ties prefer the lowest y and then the lowest x at the same z.
        ranked.sort_unstable();
        let mut first_refusal = None;
        let eligible = ranked.len();
        for (index, (cost, dy, dx)) in ranked.into_iter().enumerate() {
            check_budget()?;
            let room = self.room_at(dx, dy)?;
            match prepare(&room) {
                Ok(result) => {
                    let original: Json = serde_json::from_str(&room.canonical_json())
                        .map_err(|_| invariant("selected room lost its canonical source"))?;
                    let site = json!({
                        "policy":"fewest_excavation_tiles_then_y_x_v1",
                        "first_origin": self.room.layout.canonical_value()["origin"],
                        "origin_grid": self.origin_grid,
                        "origins_examined": u32::from(width) * u32::from(height),
                        "geometry_candidates": eligible,
                        "plans_examined": index + 1,
                        "tiles_requiring_excavation": cost,
                        "selected_room": original,
                    });
                    return Ok((result, site));
                }
                Err(error)
                    if matches!(
                        error.code,
                        ErrorCode::InvalidRequest
                            | ErrorCode::InvalidIntent
                            | ErrorCode::PreconditionsFailed
                    ) =>
                {
                    first_refusal.get_or_insert(error);
                }
                Err(error) => return Err(error),
            }
        }
        let error = precondition("no eligible room site in the requested origin grid");
        Err(match first_refusal {
            Some(cause) => error.with_detail("first_plan_refusal", cause.message),
            None => error,
        })
    }
}

fn excavation_cost(
    snapshot: &WorldSnapshot,
    layout: &BlueprintLayout,
    footprints: &BTreeMap<EntityId, MapCuboid>,
) -> Option<u64> {
    if layout
        .excavations()
        .iter()
        .map(|part| part.area)
        .chain(layout.office_walls().iter().copied())
        .any(|area| footprints.values().any(|building| overlap(*building, area)))
    {
        return None;
    }
    for wall in layout.office_walls() {
        if region_tiles(*wall)
            .any(|tile| snapshot.tile_code_at(tile) != Some(dfmcp_world::tile_codes::SOLID_WALL))
        {
            return None;
        }
    }
    let mut cost = 0;
    for part in layout.excavations() {
        let target = effects::dig_target_tile_code(part.mode);
        for tile in region_tiles(part.area) {
            let source = snapshot.tile_code_at(tile)?;
            if !effects::dig_transition_allowed(part.mode, source) {
                return None;
            }
            cost += u64::from(source != target);
        }
    }
    Some(cost)
}

/// The connected search chooses one complete feasible source. It does not
/// mutate the retained source or turn a route-only candidate into a plan.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConnectedRequest {
    template: String,
    version: u8,
    origin_grid: [u8; 2],
    #[serde(deserialize_with = "ConnectedRoomRequest::deserialize_current")]
    room: ConnectedRoomRequest,
}

pub(crate) fn is_connected_request(raw: &str) -> bool {
    #[derive(Deserialize)]
    struct Header {
        template: String,
    }
    raw.len() <= MAX_REQUEST_BYTES
        && serde_json::from_str::<Header>(raw)
            .is_ok_and(|header| header.template == "site_connected_room")
}

impl ConnectedRequest {
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        if raw.len() > MAX_REQUEST_BYTES {
            return Err(bounds("connected room site request exceeds 65536 bytes"));
        }
        let request: Self = serde_json::from_str(raw)
            .map_err(|error| invalid(format!("invalid connected room site request: {error}")))?;
        if request.template != "site_connected_room" || !matches!(request.version, 1 | 2) {
            return Err(invalid(
                "connected room siting requires site_connected_room version 1 or 2",
            ));
        }
        let [width, height] = request.origin_grid;
        if width == 0 || height == 0 || u32::from(width) * u32::from(height) > MAX_ORIGINS {
            return Err(bounds(
                "connected room siting requires one to sixteen possible origins",
            ));
        }
        Ok(request)
    }

    /// The owner prepays complete source scans for this entire domain. A
    /// failed candidate cannot reset its byte, record or wall-time allowance.
    pub(crate) fn candidate_count(&self) -> usize {
        usize::from(self.origin_grid[0]) * usize::from(self.origin_grid[1])
    }

    pub(crate) const fn version(&self) -> u8 {
        self.version
    }

    pub(crate) fn select<T>(
        &self,
        check_budget: impl Fn() -> Result<()>,
        mut prepare: impl FnMut(&ConnectedRoomRequest) -> Result<T>,
    ) -> Result<(T, Json)> {
        if self.version != 1 {
            return Err(invalid("version 2 requires complete cost-ranked selection"));
        }
        let [width, height] = self.origin_grid;
        let mut examined = 0_usize;
        let mut first_refusal = None;
        for dy in 0..height {
            for dx in 0..width {
                check_budget()?;
                examined += 1;
                let candidate = self.room.shifted_for_siting(dx, dy);
                let prepared = candidate.and_then(|candidate| {
                    let result = prepare(&candidate)?;
                    Ok((result, candidate))
                });
                check_budget()?;
                match prepared {
                    Ok((result, candidate)) => {
                        let selected: Json = serde_json::from_str(&candidate.canonical_json())
                            .map_err(|_| {
                                invariant("connected room site lost its complete source")
                            })?;
                        let site = json!({
                            "policy": "first_feasible_y_x_v1",
                            "first_origin": self.room.siting_origin(),
                            "origin_grid": self.origin_grid,
                            "candidate_count": self.candidate_count(),
                            "compiler_attempt_limit": self.candidate_count(),
                            "maximum_connected_access_structural_work": (self.candidate_count() as u64)
                                * ConnectedRoomRequest::compiler_work_limit(),
                            "origins_examined": examined,
                            "selected_offset": [dx, dy],
                            "selected_origin": candidate.siting_origin(),
                            "selection_complete": true,
                            "domain_exhausted": examined == self.candidate_count(),
                            "global_cost_optimality": false,
                            "feasibility_scope": "ordinary_complete_connected_room_compilation_and_preparation",
                            "selected_room": selected,
                            "search_repeated_on_commit": false,
                            "effect_evidence": false,
                        });
                        return Ok((result, site));
                    }
                    Err(error)
                        if matches!(
                            error.code,
                            ErrorCode::InvalidRequest
                                | ErrorCode::InvalidIntent
                                | ErrorCode::PreconditionsFailed
                        ) =>
                    {
                        first_refusal.get_or_insert(error);
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        let error = precondition("no feasible connected room site in the requested origin grid");
        Err(match first_refusal {
            Some(cause) => error.with_detail("first_plan_refusal", cause.message),
            None => error,
        })
    }

    /// Evaluate every ordinarily compiled and prepared source. The callback
    /// returns that compiler's complete analysis alongside its pending result;
    /// no second compilation or future-stage simulation is performed here.
    pub(crate) fn select_ranked<T>(
        &self,
        snapshot: &WorldSnapshot,
        check_budget: impl Fn() -> Result<()>,
        mut prepare: impl FnMut(&ConnectedRoomRequest) -> Result<(T, Json)>,
    ) -> Result<(T, Json)> {
        if self.version != 2 {
            return Err(invalid("complete cost-ranked selection requires version 2"));
        }
        let [width, height] = self.origin_grid;
        let mut ranking_work = 0_u64;
        let mut feasible = Vec::new();
        let mut first_refusal = None;
        let mut best = None;
        for dy in 0..height {
            for dx in 0..width {
                check_budget()?;
                let prepared = self.room.shifted_for_siting(dx, dy).and_then(|candidate| {
                    let (result, analysis) = prepare(&candidate)?;
                    Ok((result, analysis, candidate))
                });
                // Even an unsuitable final origin cannot hide exhaustion.
                check_budget()?;
                match prepared {
                    Ok((result, analysis, candidate)) => {
                        let (new_tiles, route_edges) = connected_cost(
                            &candidate,
                            snapshot,
                            &analysis,
                            &check_budget,
                            &mut ranking_work,
                        )?;
                        let rank = (new_tiles, route_edges, dy, dx);
                        feasible.push(json!({
                            "offset":[dx,dy], "origin":candidate.siting_origin(),
                            "new_excavation_tiles":new_tiles, "route_edges":route_edges,
                        }));
                        if best
                            .as_ref()
                            .is_none_or(|(previous, _, _)| rank < *previous)
                        {
                            best = Some((rank, result, candidate));
                        }
                    }
                    Err(error)
                        if matches!(
                            error.code,
                            ErrorCode::InvalidRequest
                                | ErrorCode::InvalidIntent
                                | ErrorCode::PreconditionsFailed
                        ) =>
                    {
                        first_refusal.get_or_insert(error);
                    }
                    Err(error) => return Err(error),
                }
            }
        }
        check_budget()?;
        let Some(((new_tiles, route_edges, dy, dx), result, candidate)) = best else {
            let error = precondition("no eligible room site in the requested origin grid");
            return Err(match first_refusal {
                Some(cause) => error.with_detail("first_plan_refusal", cause.message),
                None => error,
            });
        };
        let selected: Json = serde_json::from_str(&candidate.canonical_json())
            .map_err(|_| invariant("connected room site lost its complete source"))?;
        let site = json!({
            "policy":"fewest_complete_room_access_excavation_then_route_edges_y_x_v1",
            "first_origin":self.room.siting_origin(), "origin_grid":self.origin_grid,
            "candidate_count":self.candidate_count(),
            "compiler_attempt_limit":self.candidate_count(),
            "maximum_connected_access_structural_work":(self.candidate_count() as u64)
                * ConnectedRoomRequest::compiler_work_limit(),
            "maximum_ranking_work":MAX_CONNECTED_RANKING_WORK, "ranking_work":ranking_work,
            "origins_examined":self.candidate_count(),
            "feasible_candidates":feasible.len(),
            "rejected_candidates":self.candidate_count() - feasible.len(),
            "candidate_costs":feasible,
            "selected_offset":[dx,dy], "selected_origin":candidate.siting_origin(),
            "selected_cost":{"new_excavation_tiles":new_tiles,"route_edges":route_edges},
            "selection_complete":true, "domain_exhausted":true,
            "domain_cost_optimality":true, "global_cost_optimality":false,
            "feasibility_scope":"ordinary_complete_connected_room_compilation_and_preparation",
            "cost_scope":"distinct observed wall cells in original room excavation and compiled access route; route edges; canonical y then x",
            "unmodeled_costs":["workshop_preparation","materials","labor_time","future_stage_outcomes"],
            "selected_room":selected, "search_repeated_on_commit":false, "effect_evidence":false,
        });
        Ok((result, site))
    }
}

fn charge_ranking(work: &mut u64, amount: u64) -> Result<()> {
    *work = work
        .checked_add(amount)
        .ok_or_else(|| bounds("connected room ranking work overflow"))?;
    if *work > MAX_CONNECTED_RANKING_WORK {
        return Err(bounds(
            "connected room ranking exhausted its shared work budget",
        ));
    }
    Ok(())
}

fn connected_cost(
    room: &ConnectedRoomRequest,
    snapshot: &WorldSnapshot,
    analysis: &Json,
    check_budget: &impl Fn() -> Result<()>,
    work: &mut u64,
) -> Result<(u64, u64)> {
    let (layout, area, entry) = room.siting_geometry()?;
    let route = analysis["access"]["route"]
        .as_array()
        .ok_or_else(|| invariant("prepared connected candidate lost its complete route"))?;
    if route.is_empty() || route.len() > 1_024 || layout.tile_count() > 1_024 {
        return Err(invariant(
            "prepared connected candidate exceeds its geometry bound",
        ));
    }
    charge_ranking(work, layout.tile_count() + route.len() as u64)?;
    let mut cells = BTreeSet::new();
    for part in layout.excavations() {
        for at in region_tiles(part.area) {
            cells.insert(at);
        }
    }
    let mut route_cells = BTreeSet::new();
    let mut previous: Option<MapCoord> = None;
    for raw in route {
        let value: [i32; 3] = serde_json::from_value(raw.clone())
            .map_err(|_| invariant("prepared connected candidate has an invalid route point"))?;
        let at = MapCoord::new(value[0], value[1], value[2]);
        if !area.contains(at) || !route_cells.insert(at) {
            return Err(invariant(
                "prepared connected route leaves its domain or repeats a cell",
            ));
        }
        if let Some(before) = previous {
            let distance = u64::from(at.x.abs_diff(before.x))
                + u64::from(at.y.abs_diff(before.y))
                + u64::from(at.z.abs_diff(before.z));
            if distance != 1 {
                return Err(invariant("prepared connected route has a nonadjacent step"));
            }
        } else if at != entry {
            return Err(invariant(
                "prepared connected route starts at another entrance",
            ));
        }
        previous = Some(at);
        cells.insert(at);
    }
    // A path may cross the original room mask. One wall touched by a paired
    // stair edge is likewise one new tile, not one cost for each traversal.
    if cells.len() > 1_024 {
        return Err(invariant(
            "prepared connected cost exceeds its access domain",
        ));
    }
    let mut new_tiles = 0_u64;
    for (index, at) in cells.into_iter().enumerate() {
        if index % 64 == 0 {
            check_budget()?;
        }
        charge_ranking(work, 512)?;
        match snapshot.tile_code_at(at) {
            Some(dfmcp_world::tile_codes::SOLID_WALL) => new_tiles += 1,
            Some(dfmcp_world::tile_codes::FLOOR | dfmcp_world::tile_codes::STAIR) => {}
            _ => return Err(invariant("prepared connected cost has unavailable terrain")),
        }
    }
    check_budget()?;
    Ok((new_tiles, route.len() as u64 - 1))
}
