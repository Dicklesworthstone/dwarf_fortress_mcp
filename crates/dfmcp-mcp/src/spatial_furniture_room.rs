//! Optional whole-room preflight on the enclosing furniture route source.
//! No terrain result here is a receipt-linked construction sample.

use super::{artifact_digest, budget, invariant};
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::{FurnitureRequest, Handoff};
use dfmcp_adapter::live_spatial::SpatialStateView;
use dfmcp_adapter::room_condition::{Counts, preflight_with_access_check};
use dfmcp_adapter::room_intent::{RoomIntent, TerrainRequirements};
use dfmcp_core::{Digest32, OperationContext, Result};
use dfmcp_world::map_region::Region;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    origin: [u32; 3],
    size: [u32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    region: Bounds,
    floors: Vec<[u32; 3]>,
    walls: Vec<[u32; 3]>,
}

pub(super) struct Layout {
    requirements: TerrainRequirements,
    entrance: Option<[u32; 3]>,
}

impl Layout {
    pub(super) fn from_intent(intent: &RoomIntent) -> Self {
        Self {
            requirements: intent.terrain().clone(),
            entrance: intent.entrance(),
        }
    }
}

impl Input {
    pub(super) fn normalize(self, entrance: Option<[u32; 3]>) -> Result<Layout> {
        let requirements = TerrainRequirements::new(
            Region {
                origin: self.region.origin,
                size: self.region.size,
            },
            self.floors,
            self.walls,
        )?;
        Ok(Layout {
            requirements,
            entrance,
        })
    }
}

fn counts(value: &Counts) -> Value {
    json!({
        "total": value.total, "matched": value.matched,
        "hidden": value.hidden, "missing": value.missing,
        "wrong_shape": value.wrong_shape, "liquid": value.liquid,
        "designated": value.designated, "occupied": value.occupied
    })
}

pub(super) fn apply<S: SpatialStateView + ?Sized>(
    payload: &mut Value,
    state: &S,
    context: &OperationContext,
    layout: Layout,
    map_digest: Digest32,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    check()?;
    // Use the final effective dependencies, including a sequencer's new edges.
    // Round-trip the actual artifacts through the placement host's codecs.
    let request = FurnitureRequest::decode(payload["request"].to_string().as_bytes())?;
    if payload["request_digest"] != request.digest().to_string() {
        return Err(invariant(
            "room request lost its effective furniture identity",
        ));
    }
    let intent = match layout.entrance {
        Some(entrance) => RoomIntent::with_entrance(request, layout.requirements, entrance)?,
        None => RoomIntent::new(request, layout.requirements)?,
    };
    let used = payload["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("missing route work accounting"))?;
    let remaining = maximum_work
        .checked_sub(used)
        .ok_or_else(|| budget("no work remains for room terrain"))?;
    let result = preflight_with_access_check(
        state,
        context,
        &intent,
        map_digest,
        remaining,
        layout.entrance,
        check,
    )?;
    let assessment = &result.terrain;
    let matched = assessment.terrain_met();
    let unknown = assessment.unknown();
    let unknown_count = assessment.floors.hidden
        + assessment.floors.missing
        + assessment.walls.hidden
        + assessment.walls.missing;
    let conflicts = assessment.deficit_count() - unknown_count;
    let status = if matched {
        "matched"
    } else if conflicts > 0 {
        "mismatch"
    } else {
        "unknown"
    };
    let terrain = intent.terrain();
    let region = terrain.region();
    let previous = payload["analysis_digest"].clone();
    let allocation_status = payload["status"].clone();
    let proposed_plan = payload["plan_digest"].clone();
    let has_plan = !payload["plan"].is_null();
    if has_plan != (allocation_status == "allocated") {
        return Err(invariant("room handoff and furniture outcome disagree"));
    }
    let accessible = result
        .access
        .as_ref()
        .is_none_or(|access| access.established());
    let export = has_plan && matched && accessible;
    payload["room_request"] = Value::Null;
    if export {
        let plan = FurniturePlan::decode(payload["plan"].to_string().as_bytes())?;
        Handoff::validate_fixed_plan(intent.furniture(), &plan)?;
        if proposed_plan != plan.digest().to_string() {
            return Err(invariant("room handoff changed the furniture plan"));
        }
        let mut room = json!({
            "schema": "dfmcp.room-construction-request/1",
            "terrain": {
                "region": {"origin": region.origin, "size": region.size},
                "floors": terrain.floors(), "walls": terrain.walls()
            },
            "furniture": payload["request"]
        });
        if let Some(entrance) = intent.entrance() {
            room["schema"] = json!("dfmcp.room-construction-request/2");
            room["entrance"] = json!(entrance);
        }
        if room.to_string().len() > 128 * 1024 {
            return Err(budget(
                "complete room handoff exceeds placement intake bound",
            ));
        }
        payload["room_request"] = room;
    } else if has_plan {
        // Keep independent route diagnostics, but never export half a room.
        payload["plan"] = Value::Null;
        payload["plan_digest"] = Value::Null;
        payload["status"] = json!(if matched {
            "room_access_unestablished"
        } else if conflicts > 0 {
            "room_terrain_mismatch"
        } else {
            "room_terrain_unknown"
        });
    }
    let deficits = assessment
        .deficits
        .iter()
        .map(|d| json!({"position":d.position,"requirement":d.requirement,"reason":d.status}))
        .collect::<Vec<_>>();
    let mut evidence = json!({
        "schema": "dfmcp.room-terrain-preflight/1",
        "status": status,
        "room_intent_digest": result.room_intent_digest.to_string(),
        "map_digest": result.map_digest.to_string(),
        "region": {"origin":region.origin, "size":region.size},
        "floors": counts(&assessment.floors), "walls": counts(&assessment.walls),
        "all_required_cells_observed": !unknown,
        "unknown_cells": unknown_count, "conflicting_cells": conflicts,
        "deficit_count": assessment.deficit_count(),
        "deficits_truncated": deficits.len() < assessment.deficit_count() as usize,
        "deficits": deficits,
        "terrain_matched": matched,
        "room_completion_proven": false,
        "room_assignment_created": false,
        "handoff_available": export
    });
    if intent.entrance().is_some() {
        evidence["schema"] = json!("dfmcp.room-terrain-preflight/2");
    }
    evidence["furniture_status"] = allocation_status;
    evidence["furniture_analysis_digest"] = previous;
    evidence["furniture_plan_digest"] = proposed_plan;
    evidence["work_units"] = json!(result.work_units);
    let access_evidence = result.access.as_ref().map(|access| {
        let approaches = access
            .approaches
            .iter()
            .map(|row| {
                json!({"slot":row.slot,"target":row.target,
                "approach":row.position,"steps":row.steps})
            })
            .collect::<Vec<_>>();
        json!({
            "policy":"declared-floor-cardinal-access-after-target-removal/1",
            "entrance":access.entrance,"status":access.status,
            "visited":access.visited,"work_units":access.work_units,
            "all_reachable":access.established(),"approaches":approaches,
            "tie_break":"shortest_steps_then_x_fastest_tile_index",
            "required_by_room_intent":true,
            "retained_in_room_request":export,
            "required_by_completion_monitor":true,
            "native_pathfinding_proven":false
        })
    });
    if let Some(access) = &access_evidence {
        let witness = artifact_digest(access, b"dfmcp-room-access/1\0")?;
        evidence["access_digest"] = json!(witness.to_string());
    }
    let digest = artifact_digest(&evidence, b"dfmcp-room-route-analysis/1\0")?;
    if let Some(access) = access_evidence {
        evidence["access"] = access;
    }
    payload["analysis_digest"] = json!(digest.to_string());
    payload["work_units"] = json!(used + result.work_units);
    payload["room_preflight"] = evidence;
    payload["room_interpretation"] = json!(
        "The furniture analysis and model_feasible describe delivery alone. Use plan and room_request together only when handoff_available. Terrain covers declared cells at this observation. Placement requires fresh review and completion requires separate joint monitoring."
    );
    check()
}
