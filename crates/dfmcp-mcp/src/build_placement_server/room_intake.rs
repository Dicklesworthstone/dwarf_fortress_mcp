//! Immutable declared room geometry travels with the complete allocated request.
//! Intake observes inventory only; it does not establish any terrain condition.
use super::{Config, allocation, batch, error};
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::room_intent::RoomIntent;
use dfmcp_core::{ErrorCode, Result};
use serde_json::{Value, json};

pub(super) use crate::room_construction_request::parse;
#[cfg(test)]
pub(super) use crate::room_construction_request::{ACCESS_SCHEMA, SCHEMA};

pub(super) fn exclusive(inputs: [bool; 4]) -> Result<()> {
    // Exactly one request can constrain a fixed plan. A room already owns
    // its complete nested request, so there is no second source of constraints.
    let [selection, plan, furniture, room] = inputs;
    if (selection && (plan || furniture || room)) || (furniture && room) {
        return Err(error(
            ErrorCode::InvalidRequest,
            "pair furniture_plan with at most one furniture_request or room_request, or use selection alone",
        ));
    }
    Ok(())
}

pub(super) fn validate(room: &RoomIntent, config: &Config) -> Result<()> {
    allocation::validate_request(room.furniture(), config)?;
    let region = room.terrain().region();
    let low = [config.scope.min.x, config.scope.min.y, config.scope.min.z];
    let high = [config.scope.max.x, config.scope.max.y, config.scope.max.z];
    if (0..3).any(|axis| {
        i64::from(region.origin[axis]) < i64::from(low[axis])
            || i64::from(region.origin[axis]) + i64::from(region.size[axis]) - 1
                > i64::from(high[axis])
    }) {
        return Err(error(
            ErrorCode::CapabilityDenied,
            "complete room terrain region exceeds operator scope",
        ));
    }
    Ok(())
}

pub(super) fn validate_dimensions(room: &RoomIntent, dimensions: [u32; 3]) -> Result<()> {
    let region = room.terrain().region();
    if (0..3).any(|axis| {
        u64::from(region.origin[axis]) + u64::from(region.size[axis]) > u64::from(dimensions[axis])
    }) {
        return Err(error(
            ErrorCode::StaleAnchor,
            "complete room terrain region exceeds the observed map",
        ));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 15)] as char);
    }
    out
}

pub(super) fn display(room: &RoomIntent) -> Value {
    let request = room.furniture();
    let slots = request
        .request()
        .slots
        .iter()
        .map(|slot| {
            let mut row = json!({"name":slot.name,"kind":slot.kind.as_str(),"target":slot.target,
            "after":slot.after,"max_distance":slot.max_distance});
            if let Some(material) = slot.material {
                row["material"] = json!([material.0, material.1]);
            }
            if let Some(subtype) = slot.subtype {
                row["subtype"] = json!(subtype);
            }
            row
        })
        .collect::<Vec<_>>();
    let terrain = room.terrain();
    let region = terrain.region();
    let mut value = json!({"schema":"dfmcp.room-intent/1","room_intent_digest":room.digest().to_string(),
        "furniture_request_digest":request.digest().to_string(),
        "furniture_request":{"schema":"dfmcp.furniture-request/1","world_folder":request.folder(),
            "site":request.site(),"slots":slots,"excluded_items":request.request().excluded_items},
        "terrain":{"region":{"origin":region.origin,"size":region.size},
            "mask_encoding":"x-fastest-row-major-lsb0-hex","floor_mask":hex(terrain.floor_mask()),
            "wall_mask":hex(terrain.wall_mask()),"floor_tiles":terrain.floors().len(),"wall_tiles":terrain.walls().len()},
        "complete_declared_room_intent_retained":true,"terrain_observed":false,
        "room_condition_sampled":false,"room_completion_proven":false,
        "room_assignment_created":false,"native_pathfinding_proven":false});
    if let Some(entrance) = room.entrance() {
        value["schema"] = json!("dfmcp.room-intent/2");
        value["entrance"] = json!(entrance);
        value["access_required"] = json!(true);
        value["access_policy"] = json!("declared-floor-cardinal-access-after-target-removal/1");
        value["access_observed"] = json!(false);
    }
    value
}

pub(super) fn reserve_output(plan: &FurniturePlan, room: Option<&RoomIntent>) -> Result<()> {
    match room {
        Some(room) => batch::reserve_output_with_extra(plan, display(room).to_string().len() + 32),
        None => batch::reserve_output(plan),
    }
}
