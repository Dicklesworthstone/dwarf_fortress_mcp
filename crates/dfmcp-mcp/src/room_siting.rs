//! Choose a concrete original room from a bounded grid of possible origins.
//! Selection is performed once, before the ordinary room source is sealed.

use super::*;
use crate::connected_room::ConnectedRoomRequest;
use dfmcp_world::terrain::region_tiles;

const MAX_ORIGINS: u32 = 16;
const MAX_GEOMETRY_WORK: u64 = 131_072;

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
        if request.template != "site_connected_room" || request.version != 1 {
            return Err(invalid(
                "connected room siting requires site_connected_room version 1",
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

    pub(crate) fn select<T>(
        &self,
        check_budget: impl Fn() -> Result<()>,
        mut prepare: impl FnMut(&ConnectedRoomRequest) -> Result<T>,
    ) -> Result<(T, Json)> {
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
}
