use super::*;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_operations::{
    LiveItem, LiveOperationsObservation, OperationsProfile, item_entity_id,
};
use dfmcp_adapter::live_spatial::citizens::{
    LiveSpatialCitizenObservation, LiveSpatialCitizenState,
};
use dfmcp_core::{CapabilityGrant, CapabilityScope, MapCoord, RequestId, SessionId, WorkBudget};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};

// Keep the comparison independent of which native host embeds this executor.
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "operations_production.rs"]
mod shared;

fn floor() -> Cell {
    Cell::Visible(Tile {
        native_tiletype: 1,
        shape: Shape::Floor,
        liquid_depth: 0,
        magma: false,
        traffic: 0,
        dig_designation: 0,
        building_occupancy: 0,
        unit_occupancy: 0,
        walkable_region: 1,
        temperature_1: 10_015,
        temperature_2: 10_015,
    })
}

fn map() -> MapRegion {
    MapRegion {
        region: Region {
            origin: [8, 8, 0],
            size: [8, 8, 1],
        },
        cells: vec![floor(); 64],
    }
}

fn set_cell(map: &mut MapRegion, position: [u32; 3], cell: Cell) -> Result<()> {
    let index = map
        .region
        .index(position)
        .ok_or_else(|| invariant("test tile is outside region"))?;
    map.cells[index] = cell;
    Ok(())
}

fn wall() -> Cell {
    let Cell::Visible(mut tile) = floor() else {
        unreachable!()
    };
    tile.shape = Shape::Wall;
    Cell::Visible(tile)
}

fn item(id: u32, kind: &str, position: [i32; 3], material: i32) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 1,
        type_key: kind.to_owned(),
        subtype: -1,
        material_type: 0,
        material_index: material,
        stack_size: 1,
        raw_position: MapCoord::new(position[0], position[1], position[2]),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}

fn part(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}

fn text(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value.as_bytes());
}

/// Publish through the real coherent observation decoder, with operations,
/// terrain and a strict citizen in the same source. No transport is substituted.
fn observation(
    items: Vec<LiveItem>,
    map: MapRegion,
    folder: &str,
    tick: u32,
    citizen: &str,
) -> Result<LiveSpatialCitizenObservation> {
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "df".to_owned(),
            dfhack_version: "dfhack".to_owned(),
            year: 105,
            year_tick: tick,
            paused: true,
            site_id: 2,
            world_folder: folder.to_owned(),
            next_job_id: 10_000,
            jobs: Vec::new(),
        },
        next_building_id: 10_000,
        next_item_id: 10_000,
        buildings: Vec::new(),
        items,
        attachments: Vec::new(),
    };
    let terrain = LiveMapObservation {
        bridge_generation: 7,
        df_version: "df".to_owned(),
        dfhack_version: "dfhack".to_owned(),
        year: 105,
        year_tick: tick,
        paused: true,
        site_id: 2,
        world_folder: folder.to_owned(),
        map_dimensions: [128, 128, 16],
        map,
    };
    let mut spatial = b"DFMS1600".to_vec();
    part(
        &mut spatial,
        &operations.encode_profile(OperationsProfile::PagedV1_4)?,
    );
    part(&mut spatial, &terrain.encode_payload()?);
    let mut citizens = b"DFMC1800".to_vec();
    citizens.extend_from_slice(&1u32.to_be_bytes());
    citizens.extend_from_slice(&10u32.to_be_bytes());
    text(&mut citizens, citizen);
    text(&mut citizens, "DWARF");
    for value in [0u32, 8, 8, 0] {
        citizens.extend_from_slice(&value.to_be_bytes());
    }
    citizens.extend_from_slice(&0x11fu16.to_be_bytes());
    citizens.extend_from_slice(&0u32.to_be_bytes());
    citizens.extend_from_slice(&[1, 1]);
    citizens.extend_from_slice(&0u16.to_be_bytes());
    let mut complete = b"DFMS1800".to_vec();
    part(&mut complete, &spatial);
    part(&mut complete, &citizens);
    LiveSpatialCitizenObservation::decode_payload(&complete, 7, "df".into(), "dfhack".into())
}

fn state(observed: LiveSpatialCitizenObservation) -> Result<LiveSpatialCitizenState> {
    let mut state = LiveSpatialCitizenState::default();
    state.publish(observed)?;
    Ok(state)
}

fn context(state: &LiveSpatialCitizenState) -> Result<OperationContext> {
    let anchor = state
        .snapshot()
        .ok_or_else(|| invariant("test snapshot missing"))?
        .anchor();
    Ok(OperationContext {
        session_id: SessionId::new(57),
        request_id: RequestId::new(1),
        anchor,
        budget: WorkBudget {
            max_wall_millis: 30_000,
            max_game_ticks: 1_000,
            max_entities: 100_000,
            max_bytes: 1_048_576,
            max_output_tokens: 16_384,
            max_actions: 1,
        },
        grants: vec![CapabilityGrant {
            capability: Capability::Query,
            scope: CapabilityScope {
                fortress_id: Some(anchor.fortress_id),
                ..CapabilityScope::default()
            },
            max_risk: RiskTier::ReadOnly,
            expires_at_tick: None,
            remaining_uses: None,
        }],
        cancellation_requested: false,
    })
}

fn slot(name: &str, kind: &str, position: [u32; 3]) -> Value {
    json!({"name":name,"kind":kind,"target":position})
}

fn request(slots: Vec<Value>) -> Value {
    json!({"schema":"dfmcp.query/1","query":{"kind":"furniture_route_allocation",
        "world_folder":"region1","site":2,"slots":slots}})
}

#[test]
fn route_query_avoids_a_disconnected_nearer_item_and_preserves_exact_handoff() -> Result<()> {
    let mut terrain = map();
    for y in 8..16 {
        set_cell(&mut terrain, [9, y, 0], wall())?;
    }
    let observed = observation(
        vec![
            item(100, "BED", [8, 10, 0], 1),
            item(101, "BED", [13, 10, 0], 1),
        ],
        terrain,
        "region1",
        3,
        "Urist",
    )?;
    let source = observed.source_digest()?;
    let inner_source = observed.spatial().source_digest()?;
    let state = state(observed)?;
    let context = context(&state)?;
    let result = execute(
        &state,
        &context,
        &request(vec![slot("bed", "bed", [10, 10, 0])]),
    )?;
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["assignments"][0]["item"], 101);
    assert_eq!(
        result["assignments"][0]["item_handle"]["entity_id"],
        item_entity_id(101).to_string()
    );
    assert_eq!(result["assignments"][0]["route_steps"], 3);
    assert_eq!(
        result["assignments"][0]["route"]["source"],
        json!([13, 10, 0])
    );
    assert_eq!(
        result["assignments"][0]["route"]["target"],
        json!([10, 10, 0])
    );
    assert_eq!(
        result["assignments"][0]["route"]["path_witness"]
            .as_str()
            .map(str::len),
        Some(64)
    );
    assert_eq!(result["total_route_steps"], 3);
    assert_eq!(
        result["compatible_counts"],
        json!([{"slot":"bed","count":1}])
    );
    assert_eq!(result["source_digest"], source.to_string());
    assert_ne!(source, inner_source);
    assert_eq!(result["anchor"], anchor_json(context.anchor));
    assert_eq!(
        result["plan"],
        json!({"schema":"dfmcp.furniture-plan/1","steps":[
            {"name":"bed","kind":"bed","item":101,"target":[10,10,0],"after":[]}
        ]})
    );
    assert_eq!(result["coverage"]["candidate_graph_complete"], true);
    assert_eq!(
        result["coverage"]["observed_map_region"],
        json!({"origin":[8,8,0],"size":[8,8,1]})
    );
    for field in [
        "mutation_authority",
        "commit_compatible",
        "items_reserved",
        "placement_eligibility_proven",
        "native_pathfinding_proven",
        "future_routes_preserved",
        "game_effect_performed",
        "production_admitted",
        "truncated",
    ] {
        assert_eq!(result[field], false, "{field}");
    }
    assert!(result["shortage"].is_null());
    Ok(())
}

#[test]
fn route_query_globally_protects_material_constraints_and_normalizes_dependencies() -> Result<()> {
    let state = state(observation(
        vec![
            item(100, "BED", [10, 10, 0], 1),
            item(101, "BED", [12, 10, 0], 2),
        ],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let mut special = slot("b-special", "bed", [11, 10, 0]);
    special["material"] = json!([0, 1]);
    special["after"] = json!(["a-generic"]);
    let generic = slot("a-generic", "bed", [10, 10, 0]);
    let first = execute(
        &state,
        &context(&state)?,
        &request(vec![special.clone(), generic.clone()]),
    )?;
    let reordered = execute(&state, &context(&state)?, &request(vec![generic, special]))?;
    assert_eq!(first, reordered);
    assert_eq!(first["assignments"][0]["item"], 101);
    assert_eq!(first["assignments"][1]["item"], 100);
    assert_eq!(first["total_route_steps"], 3);
    assert_eq!(first["plan"]["steps"][1]["after"], json!(["a-generic"]));
    Ok(())
}

#[test]
fn route_query_preserves_python_and_legacy_ascii_artifact_digests() -> Result<()> {
    let folder = "région🪨\u{7f}";
    let state = state(observation(
        vec![item(100, "BED", [10, 10, 0], 0)],
        map(),
        folder,
        3,
        "Urist",
    )?)?;
    let mut input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    input["query"]["world_folder"] = json!(folder);
    let result = execute(&state, &context(&state)?, &input)?;
    // Same independent Python golden artifacts as operations_furniture_tests.rs.
    assert_eq!(
        result["request_digest"],
        "d873e71ebb429a94c7fc33acc107a56fcac41bb3f644a1dd99985e6e355e9b5c"
    );
    assert_eq!(
        result["plan_digest"],
        "0b4afcf7bb06e0be09117df20dfeac5dfc2944d1b829f73609d0290ac90a6a10"
    );
    assert_eq!(result["assignments"][0]["route_steps"], 0);
    Ok(())
}

#[test]
fn route_query_does_not_widen_operations_and_preserves_legacy_artifacts() -> Result<()> {
    let state = state(observation(
        vec![item(100, "BED", [12, 10, 0], 1)],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let context = context(&state)?;
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    assert!(!shared::handles(&input));
    assert!(matches!(shared::execute(&state, &context, &input),
        Err(error) if error.code == ErrorCode::InvalidRequest));
    let legacy_schema = shared::query_schema()?;
    assert!(
        !legacy_schema["$defs"]["query"]["oneOf"]
            .as_array()
            .ok_or_else(|| invariant("legacy schema variants missing"))?
            .iter()
            .any(|query| query["properties"]["kind"]["const"] == "furniture_route_allocation")
    );
    let routed = execute(&state, &context, &input)?;
    let mut geometric = input;
    geometric["query"]["kind"] = json!("furniture_allocation");
    let legacy = shared::execute(&state, &context, &geometric)?;
    for field in [
        "request",
        "request_digest",
        "plan",
        "plan_digest",
        "source_digest",
        "anchor",
    ] {
        assert_eq!(routed[field], legacy[field], "{field}");
    }
    Ok(())
}

#[test]
fn route_query_returns_complete_hall_shortage_without_a_partial_executable_plan() -> Result<()> {
    let state = state(observation(
        vec![
            item(100, "BED", [10, 10, 0], 1),
            item(101, "CHAIR", [12, 10, 0], 1),
        ],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let result = execute(
        &state,
        &context(&state)?,
        &request(vec![
            slot("a", "bed", [10, 10, 0]),
            slot("b", "bed", [11, 10, 0]),
            slot("chair", "chair", [12, 10, 0]),
        ]),
    )?;
    assert_eq!(result["status"], "shortage");
    assert_eq!(result["model_feasible"], false);
    assert_eq!(result["summary"]["maximum_assignable"], 2);
    assert_eq!(result["shortage"]["slots"], json!(["a", "b"]));
    assert_eq!(result["shortage"]["candidate_items"], json!([100]));
    assert_eq!(result["shortage"]["missing"], 1);
    assert_eq!(
        result["shortage"]["candidate_evidence"][0]["item_handle"]["entity_id"],
        item_entity_id(100).to_string()
    );
    assert_eq!(result["assignments"], json!([]));
    assert!(result["plan"].is_null());
    assert!(result["plan_digest"].is_null());
    assert!(result["total_route_steps"].is_null());
    Ok(())
}

#[test]
fn route_query_unknown_targets_never_become_complete_shortage_claims() -> Result<()> {
    for (cell, target, reason) in [
        (Cell::Hidden, [10, 10, 0], "hidden_target"),
        (Cell::Unallocated, [10, 10, 0], "unallocated_target"),
        (wall(), [10, 10, 0], "excluded_route_tile"),
        (floor(), [20, 10, 0], "outside_observed_region"),
    ] {
        let mut terrain = map();
        set_cell(&mut terrain, [10, 10, 0], cell)?;
        let state = state(observation(Vec::new(), terrain, "region1", 3, "Urist")?)?;
        let result = execute(
            &state,
            &context(&state)?,
            &request(vec![slot("bed", "bed", target)]),
        )?;
        assert_eq!(result["status"], "target_unestablished");
        assert_eq!(
            result["unestablished_targets"],
            json!([{"slot":"bed","target":target,"reason":reason}])
        );
        assert!(result["model_feasible"].is_null());
        assert!(result["summary"]["maximum_assignable"].is_null());
        assert!(result["compatible_counts"].is_null());
        assert!(result["shortage"].is_null());
        assert!(result["plan"].is_null());
        assert_eq!(result["assignments"], json!([]));
        assert_eq!(result["coverage"]["candidate_graph_complete"], false);
    }
    Ok(())
}

#[test]
fn route_query_keeps_geometric_and_route_limits_separate() -> Result<()> {
    let state = state(observation(
        vec![item(100, "BED", [13, 10, 0], 1)],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let context = context(&state)?;
    let mut input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    input["query"]["max_route_steps"] = json!(2);
    let bounded = execute(&state, &context, &input)?;
    assert_eq!(bounded["status"], "shortage");
    assert_eq!(bounded["compatible_counts"][0]["count"], 0);
    input["query"]["max_route_steps"] = json!(3);
    assert_eq!(execute(&state, &context, &input)?["status"], "allocated");
    input["query"]["slots"][0]["max_distance"] = json!(2);
    assert_eq!(execute(&state, &context, &input)?["status"], "shortage");
    input["query"]["slots"][0]["target"] = json!([13, 10, 0]);
    input["query"]["max_route_steps"] = json!(0);
    assert_eq!(execute(&state, &context, &input)?["total_route_steps"], 0);
    Ok(())
}

#[test]
fn route_query_identity_binds_citizens_nonwinning_terrain_and_effective_limits() -> Result<()> {
    let items = vec![item(100, "BED", [12, 10, 0], 1)];
    let first = state(observation(items.clone(), map(), "region1", 3, "Urist")?)?;
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    let original = execute(&first, &context(&first)?, &input)?;
    let changed = state(observation(items.clone(), map(), "region1", 3, "Domas")?)?;
    let citizen = execute(&changed, &context(&changed)?, &input)?;
    assert_ne!(original["source_digest"], citizen["source_digest"]);
    assert_ne!(original["analysis_digest"], citizen["analysis_digest"]);
    assert_eq!(original["map_digest"], citizen["map_digest"]);
    assert_eq!(original["plan_digest"], citizen["plan_digest"]);
    assert_ne!(
        original["assignments"][0]["route"]["path_witness"],
        citizen["assignments"][0]["route"]["path_witness"]
    );
    // The witness pins the full source even when item and route geometry agree.
    let mut comparable = citizen["assignments"].clone();
    comparable[0]["route"]["path_witness"] =
        original["assignments"][0]["route"]["path_witness"].clone();
    assert_eq!(original["assignments"], comparable);
    let mut terrain = map();
    set_cell(&mut terrain, [15, 15, 0], wall())?;
    let changed = state(observation(items, terrain, "region1", 3, "Urist")?)?;
    let terrain = execute(&changed, &context(&changed)?, &input)?;
    assert_eq!(original["plan_digest"], terrain["plan_digest"]);
    assert_ne!(original["map_digest"], terrain["map_digest"]);
    assert_ne!(original["analysis_digest"], terrain["analysis_digest"]);
    assert_ne!(
        original["assignments"][0]["route"]["path_witness"],
        terrain["assignments"][0]["route"]["path_witness"]
    );
    let mut limited = input;
    limited["query"]["max_route_steps"] = json!(2);
    let limit = execute(&first, &context(&first)?, &limited)?;
    assert_eq!(original["plan_digest"], limit["plan_digest"]);
    assert_ne!(original["analysis_digest"], limit["analysis_digest"]);
    limited["query"]["maximum_work"] = json!(10_000);
    let work = execute(&first, &context(&first)?, &limited)?;
    assert_ne!(limit["analysis_digest"], work["analysis_digest"]);
    Ok(())
}

#[test]
fn route_query_never_reuses_a_disappeared_items_canonical_generation() -> Result<()> {
    let items = vec![item(100, "BED", [10, 10, 0], 1)];
    let mut state = state(observation(items.clone(), map(), "region1", 3, "Urist")?)?;
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    let first = execute(&state, &context(&state)?, &input)?;
    state.publish(observation(Vec::new(), map(), "region1", 4, "Urist")?)?;
    state.publish(observation(items, map(), "region1", 5, "Urist")?)?;
    let returned = execute(&state, &context(&state)?, &input)?;
    assert_eq!(first["assignments"][0]["item_handle"]["generation"], 1);
    assert_eq!(returned["assignments"][0]["item_handle"]["generation"], 2);
    assert_ne!(first["source_digest"], returned["source_digest"]);
    assert_ne!(first["analysis_digest"], returned["analysis_digest"]);
    Ok(())
}

#[test]
fn route_query_strict_intake_anchor_authority_and_whole_output_fail_closed() -> Result<()> {
    let state = state(observation(
        vec![item(100, "BED", [10, 10, 0], 1)],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let context = context(&state)?;
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    for (key, value) in [
        ("world_folder", json!("elsewhere")),
        ("site", json!(3)),
        ("limit", json!(1)),
        ("continuation", Value::Null),
        ("max_route_steps", json!(16_384)),
        ("max_route_steps", json!(-1)),
        ("maximum_work", json!(0)),
        ("maximum_work", json!(1)),
        ("maximum_work", json!(10_000_001)),
        ("excluded_items", Value::Null),
        ("excluded_items", json!([100, 100])),
    ] {
        let mut invalid = input.clone();
        invalid["query"][key] = value;
        assert!(execute(&state, &context, &invalid).is_err(), "{key}");
    }
    for key in ["max_distance", "after", "target"] {
        let mut invalid = input.clone();
        invalid["query"]["slots"][0][key] = Value::Null;
        assert!(execute(&state, &context, &invalid).is_err(), "{key}");
    }
    let mut unknown = input.clone();
    unknown["query"]["slots"][0]["allow_cross_level"] = json!(true);
    assert!(execute(&state, &context, &unknown).is_err());
    let mut stale = input.clone();
    stale["expected_anchor"] = json!({});
    assert!(
        matches!(execute(&state, &context, &stale), Err(error) if error.code == ErrorCode::StaleAnchor)
    );
    let mut valid = input.clone();
    valid["expected_anchor"] = anchor_json(context.anchor);
    assert_eq!(execute(&state, &context, &valid)?["status"], "allocated");
    let mut denied = context.clone();
    denied.grants.clear();
    assert!(
        matches!(execute(&state, &denied, &input), Err(error) if error.code == ErrorCode::CapabilityDenied)
    );
    denied = context.clone();
    denied.cancellation_requested = true;
    assert!(execute(&state, &denied, &input).is_err());
    for field in 0..3 {
        denied = context.clone();
        match field {
            0 => denied.budget.max_entities = 1,
            1 => denied.budget.max_bytes = 100,
            _ => denied.budget.max_output_tokens = 1,
        }
        let result = execute(&state, &denied, &input);
        assert!(
            matches!(&result, Err(error) if error.code == ErrorCode::BudgetExceeded),
            "positive exhausted budget {field}: {result:?}"
        );
    }
    // A zero dimension is an invalid context before any query work begins.
    denied = context.clone();
    denied.budget.max_wall_millis = 0;
    assert!(
        matches!(execute(&state, &denied, &input), Err(error) if error.code == ErrorCode::InvalidRequest)
    );
    let mut oversized = input;
    oversized["query"]["excluded_items"] = json!((1_000_000..1_002_400).collect::<Vec<_>>());
    assert!(
        matches!(execute(&state, &context, &oversized), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn route_query_source_admission_and_agent_turn_render_allowance_are_separate() -> Result<()> {
    let state = state(observation(
        vec![item(100, "BED", [10, 10, 0], 1)],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let context = context(&state)?;
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    let result = execute_with_output_budget(&state, &context, &input, 8_192)?;
    assert_eq!(result["status"], "allocated");
    assert!(
        result["source_bytes"]
            .as_u64()
            .is_some_and(|bytes| bytes > 8_192)
    );
    assert!(
        matches!(execute_with_output_budget(&state, &context, &input, 100),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut narrowed_source = context.clone();
    narrowed_source.budget.max_bytes = 8_192;
    assert!(
        matches!(execute_with_output_budget(&state, &narrowed_source, &input, 8_192),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn route_query_schema_is_additive_closed_and_nonpaginated() -> Result<()> {
    let mut base: Value = serde_json::from_str(include_str!("../../../schemas/mcp_query_v1.json"))
        .map_err(|_| invariant("base schema invalid"))?;
    let operations: Value = serde_json::from_str(include_str!(
        "../../../schemas/mcp_operations_query_extensions_v1.json"
    ))
    .map_err(|_| invariant("operations schema invalid"))?;
    base["$defs"]["operations_furniture_slot"] =
        operations["definitions"]["operations_furniture_slot"].clone();
    let before = base["$defs"]["query"]["oneOf"]
        .as_array()
        .ok_or_else(|| invariant("schema variants missing"))?
        .len();
    let schema = extend_schema(base)?;
    let variants = schema["$defs"]["query"]["oneOf"]
        .as_array()
        .ok_or_else(|| invariant("schema variants missing"))?;
    assert_eq!(variants.len(), before + 1);
    let route = variants
        .last()
        .ok_or_else(|| invariant("route schema missing"))?;
    assert_eq!(
        route["properties"]["kind"]["const"],
        "furniture_route_allocation"
    );
    assert_eq!(route["additionalProperties"], false);
    assert_eq!(
        route["properties"]["max_route_steps"]["maximum"],
        route::MAX_ROUTE_STEPS
    );
    assert_eq!(
        route["properties"]["maximum_work"]["maximum"],
        route::MAX_WORK
    );
    assert_eq!(
        route["properties"]["slots"]["items"]["$ref"],
        "#/$defs/operations_furniture_slot"
    );
    assert!(route["properties"].get("limit").is_none());
    assert!(route["properties"].get("continuation").is_none());
    assert_eq!(
        schema["$defs"]["operations_furniture_slot"],
        operations["definitions"]["operations_furniture_slot"]
    );
    assert!(extend_schema(schema).is_err());
    let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    assert!(handles(&input));
    let mut legacy = input;
    legacy["query"]["kind"] = json!("furniture_allocation");
    assert!(!handles(&legacy));
    assert!(
        !operations["queries"]
            .as_array()
            .ok_or_else(|| invariant("operations variants missing"))?
            .iter()
            .any(|query| query["properties"]["kind"]["const"] == "furniture_route_allocation")
    );
    Ok(())
}

#[path = "spatial_furniture_room_tests.rs"]
mod room_tests;

#[path = "spatial_room_layout_tests.rs"]
mod room_layout_tests;

#[path = "spatial_furniture_sequence_tests.rs"]
mod sequence;

#[path = "spatial_furniture_optimal_tests.rs"]
mod optimal;
