//! One strict original-room wire codec shared by survey and execution hosts.
//! Parsing preserves duplicate-field checks in the nested furniture request.
use dfmcp_adapter::dig_blueprint::Layout;
use dfmcp_adapter::furniture_handoff::FurnitureRequest;
use dfmcp_adapter::room_intent::{RoomIntent, TerrainRequirements};
use dfmcp_core::{ErrorCode, Result};
use dfmcp_world::map_region::Region;
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) const SCHEMA: &str = "dfmcp.room-construction-request/1";
pub(crate) const ACCESS_SCHEMA: &str = "dfmcp.room-construction-request/2";
const MAX_INPUT_BYTES: usize = 128 * 1024;
/// Half of the existing 32-KiB dig packet is reserved for framing, inventory and
/// recovery. The complete original and residual share the other half.
pub(crate) const MAX_DIG_PAIR_BYTES: usize = 16 * 1024;

fn invalid() -> dfmcp_core::DfmcpError {
    dfmcp_core::DfmcpError::new(
        ErrorCode::InvalidRequest,
        "invalid bounded room construction request",
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionInput {
    origin: [u32; 3],
    size: [u32; 3],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainInput {
    region: RegionInput,
    floors: Vec<[u32; 3]>,
    walls: Vec<[u32; 3]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    schema: String,
    terrain: TerrainInput,
    #[serde(default, deserialize_with = "entrance")]
    entrance: Option<[u32; 3]>,
    // The exact raw value is passed to FurnitureRequest's existing strict
    // decoder below. Ignoring it here cannot erase duplicate nested fields or
    // normalize a floating-point identifier before that decoder sees it.
    furniture: serde::de::IgnoredAny,
}

fn entrance<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> std::result::Result<Option<[u32; 3]>, D::Error> {
    // Absence selects the legacy shape; an explicit null cannot erase a v2
    // condition or sneak an additional field into the v1 contract.
    <[u32; 3]>::deserialize(decoder).map(Some)
}

fn shape(raw: &[u8]) -> Result<()> {
    if raw.is_empty() || raw.len() > MAX_INPUT_BYTES || raw.contains(&0) {
        return Err(invalid());
    }
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for &byte in raw {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > 16 {
                        return Err(invalid());
                    }
                }
                b'}' | b']' => depth = depth.checked_sub(1).ok_or_else(invalid)?,
                _ => {}
            }
        }
    }
    if depth != 0 || quoted {
        return Err(invalid());
    }
    Ok(())
}

fn whitespace(raw: &[u8], at: &mut usize) {
    while raw.get(*at).is_some_and(u8::is_ascii_whitespace) {
        *at += 1;
    }
}
fn string_end(raw: &[u8], start: usize) -> Result<usize> {
    if raw.get(start) != Some(&b'"') {
        return Err(invalid());
    }
    let mut escaped = false;
    for (index, &byte) in raw.iter().enumerate().skip(start + 1) {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Ok(index + 1);
        }
    }
    Err(invalid())
}
fn value_end(raw: &[u8], start: usize) -> Result<usize> {
    let mut at = start;
    let mut depth = 0usize;
    while let Some(&byte) = raw.get(at) {
        match byte {
            b'"' => {
                at = string_end(raw, at)?;
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return Ok(at + 1);
                }
            }
            b',' | b'}' | b']' if depth == 0 => return Ok(at),
            _ => {}
        }
        at += 1;
    }
    Err(invalid())
}
/// The enclosing closed object has already passed serde syntax and duplicate
/// checks. Locate its original nested bytes without reparsing them into Value.
fn furniture_bytes(raw: &[u8]) -> Result<&[u8]> {
    let mut at = 0;
    whitespace(raw, &mut at);
    if raw.get(at) != Some(&b'{') {
        return Err(invalid());
    }
    at += 1;
    loop {
        whitespace(raw, &mut at);
        let end = string_end(raw, at)?;
        let name: String = serde_json::from_slice(&raw[at..end]).map_err(|_| invalid())?;
        at = end;
        whitespace(raw, &mut at);
        if raw.get(at) != Some(&b':') {
            return Err(invalid());
        }
        at += 1;
        whitespace(raw, &mut at);
        let end = value_end(raw, at)?;
        if name == "furniture" {
            return Ok(&raw[at..end]);
        }
        at = end;
        whitespace(raw, &mut at);
        if raw.get(at) != Some(&b',') {
            return Err(invalid());
        }
        at += 1;
    }
}

pub(crate) fn parse(raw: &str) -> Result<RoomIntent> {
    shape(raw.as_bytes())?;
    let input: Input = serde_json::from_str(raw).map_err(|_| invalid())?;
    if !matches!(
        (input.schema.as_str(), input.entrance),
        (SCHEMA, None) | (ACCESS_SCHEMA, Some(_))
    ) {
        return Err(invalid());
    }
    let _ = input.furniture;
    let furniture = FurnitureRequest::decode(furniture_bytes(raw.as_bytes())?)?;
    let terrain = TerrainRequirements::new(
        Region {
            origin: input.terrain.region.origin,
            size: input.terrain.region.size,
        },
        input.terrain.floors,
        input.terrain.walls,
    )?;
    match input.entrance {
        Some(entrance) => RoomIntent::with_entrance(furniture, terrain, entrance),
        None => RoomIntent::new(furniture, terrain),
    }
}

/// Re-export every original constraint, independent of prerequisite readiness.
pub(crate) fn request(room: &RoomIntent) -> Result<Value> {
    let furniture: Value =
        serde_json::from_slice(room.furniture().canonical_bytes()).map_err(|_| {
            dfmcp_core::DfmcpError::new(
                ErrorCode::InternalInvariantViolation,
                "canonical furniture request cannot be exported",
            )
        })?;
    let terrain = room.terrain();
    let region = terrain.region();
    let mut value = json!({"schema":SCHEMA,
        "terrain":{"region":{"origin":region.origin,"size":region.size},
            "floors":terrain.floors(),"walls":terrain.walls()},
        "furniture":furniture});
    if let Some(entrance) = room.entrance() {
        value["schema"] = json!(ACCESS_SCHEMA);
        value["entrance"] = json!(entrance);
    }
    if value.to_string().len() > MAX_INPUT_BYTES {
        return Err(dfmcp_core::DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "complete original room request exceeds intake bound",
        ));
    }
    Ok(value)
}

/// The survey and native intake share this complete, non-truncating export gate.
/// `original` must be the normalized output of `request` above.
pub(crate) fn excavation_request(original: &Value, layout: &Layout) -> Result<Value> {
    let room_request = original.to_string();
    let blueprint = std::str::from_utf8(layout.canonical_bytes()).map_err(|_| {
        dfmcp_core::DfmcpError::new(
            ErrorCode::InternalInvariantViolation,
            "canonical residual blueprint is not UTF-8",
        )
    })?;
    if room_request.len() + blueprint.len() > MAX_DIG_PAIR_BYTES {
        return Err(dfmcp_core::DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "complete room and excavation export exceed the retained response bound",
        ));
    }
    Ok(json!({"schema":"dfmcp.room-excavation-request/1",
        "room_request":room_request,"blueprint":blueprint}))
}
