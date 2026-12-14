//! Conservative access after every selected target becomes an obstacle.
//! Movement stays on observed, declared floor cells on the original level.

use super::bounded;
use crate::live_map::map_error;
use crate::room_intent::RoomIntent;
use dfmcp_core::{DfmcpError, ErrorCode, Result};
use dfmcp_world::map_reachability::{MapCheckError, Reachability};
use dfmcp_world::map_region::{Cell, MAX_ROUTE_WORK, MapRegion};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approach {
    pub slot: String,
    pub target: [u32; 3],
    pub position: Option<[u32; 3]>,
    pub steps: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomAccess {
    pub entrance: [u32; 3],
    pub status: &'static str,
    pub visited: u32,
    pub approaches: Vec<Approach>,
    pub work_units: u64,
}

impl RoomAccess {
    pub fn established(&self) -> bool {
        self.status == "all_reachable"
    }
}

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn graph_error(error: MapCheckError<DfmcpError>) -> DfmcpError {
    match error {
        MapCheckError::Map(error) => map_error(error),
        MapCheckError::Control(error) => error,
    }
}

pub(in crate::room_condition) fn assess(
    intent: &RoomIntent,
    source: &MapRegion,
    entrance: [u32; 3],
    terrain_matched: bool,
    remaining: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<RoomAccess> {
    check()?;
    let terrain = intent.terrain();
    let region = terrain.region();
    let slots = &intent.furniture().request().slots;
    let volume = region.volume().map_err(map_error)?;
    let preparation = (volume + terrain.floors().len() + 6 * slots.len()) as u64;
    let allowance = remaining.checked_sub(preparation).ok_or_else(bounded)?;
    let start = region
        .index(entrance)
        .ok_or_else(|| invalid("entrance outside room"))?;
    if terrain.floor_mask()[start / 8] & (1 << (start % 8)) == 0
        || slots.iter().any(|slot| slot.target == entrance)
    {
        return Err(invalid(
            "room entrance requires a declared non-target floor",
        ));
    }
    let mut result = RoomAccess {
        entrance,
        status: "terrain_not_matched",
        visited: 0,
        approaches: Vec::new(),
        work_units: preparation,
    };
    if !terrain_matched {
        return Ok(result);
    }
    let mut projected = MapRegion {
        region,
        cells: vec![Cell::Unallocated; volume],
    };
    for (i, &position) in terrain.floors().iter().enumerate() {
        if i % 64 == 0 {
            check()?;
        }
        let local = region
            .index(position)
            .ok_or_else(|| invalid("invalid declared floor"))?;
        let observed = source
            .region
            .index(position)
            .and_then(|index| source.cells.get(index))
            .ok_or_else(|| invalid("matched floor absent from observation"))?;
        projected.cells[local] = *observed;
    }
    for slot in slots {
        let index = region
            .index(slot.target)
            .ok_or_else(|| invalid("target outside room"))?;
        projected.cells[index] = Cell::Unallocated;
    }
    if !projected.candidate(start) {
        result.status = "entrance_excluded";
        return Ok(result);
    }
    let field = Reachability::compute_checked(
        &projected,
        &[entrance],
        allowance.min(MAX_ROUTE_WORK),
        &mut *check,
    )
    .map_err(graph_error)?;
    result.work_units += field.work_units;
    result.visited = field.visited_tiles;
    result.status = "all_reachable";
    for slot in slots {
        check()?;
        // Slot coordinates are interior map coordinates. Still use checked
        // arithmetic so no neighbor can wrap at a representational edge.
        let mut best = None;
        for (axis, delta) in [(0, -1), (0, 1), (1, -1), (1, 1)] {
            let mut pos = slot.target;
            let Some(value) = pos[axis].checked_add_signed(delta) else {
                continue;
            };
            pos[axis] = value;
            if let (Some(distance), Some(index)) = (field.distance_to(pos), region.index(pos)) {
                let key = (distance, index, pos);
                if best.is_none_or(|current| key < current) {
                    best = Some(key);
                }
            }
        }
        if best.is_none() {
            result.status = "disconnected";
        }
        result.approaches.push(Approach {
            slot: slot.name.clone(),
            target: slot.target,
            position: best.map(|(_, _, pos)| pos),
            steps: best.map(|(distance, _, _)| distance),
        });
    }
    Ok(result)
}
