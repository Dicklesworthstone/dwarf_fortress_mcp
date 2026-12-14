//! Whole-room stage selection through the real spatial query dispatcher.
use super::super::{execute as query, execute_with_output_budget, handles};
use crate::{room_construction_request, room_recipe_request};
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::Handoff;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_operations::{
    LiveBuilding, LiveItem, LiveOperationsObservation, OperationsProfile,
};
use dfmcp_adapter::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, DfmcpError, ErrorCode, MapCoord,
    OperationContext, RequestId, Result, RiskTier, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use serde_json::{Value, json};

fn fixture(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}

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
        temperature_1: 10015,
        temperature_2: 10015,
    })
}

fn wall() -> Cell {
    let Cell::Visible(mut tile) = floor() else {
        unreachable!()
    };
    tile.shape = Shape::Wall;
    tile.walkable_region = 0;
    Cell::Visible(tile)
}

fn set(map: &mut MapRegion, position: [u32; 3], cell: Cell) -> Result<()> {
    let index = map
        .region
        .index(position)
        .ok_or_else(|| fixture("fixture cell"))?;
    map.cells[index] = cell;
    Ok(())
}

fn ready_map() -> Result<MapRegion> {
    let mut map = MapRegion {
        region: Region {
            origin: [8, 8, 1],
            size: [8, 8, 3],
        },
        cells: vec![floor(); 192],
    };
    set(&mut map, [9, 9, 2], wall())?;
    Ok(map)
}

fn item(id: u32, kind: &str, position: [i32; 3]) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 5,
        type_key: kind.into(),
        subtype: -1,
        material_type: 419,
        material_index: 0,
        stack_size: 1,
        raw_position: MapCoord::new(position[0], position[1], position[2]),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}

fn operations(items: Vec<LiveItem>) -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "df".into(),
            dfhack_version: "dfhack".into(),
            year: 0,
            year_tick: 120,
            paused: true,
            site_id: 2,
            world_folder: "region1".into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: 1000,
        buildings: Vec::new(),
        items,
        attachments: Vec::new(),
    }
}

fn building(position: [i32; 3], stage: i32) -> LiveBuilding {
    LiveBuilding {
        native_id: 50,
        building_type: 1,
        type_key: "Bed".into(),
        x1: position[0],
        y1: position[1],
        x2: position[0],
        y2: position[1],
        z: position[2],
        build_stage: stage,
        max_build_stage: 3,
    }
}

/// Use the actual coherent native decoder and canonical state publication.
fn source(
    raw: LiveOperationsObservation,
    map: MapRegion,
) -> Result<(LiveSpatialState, OperationContext)> {
    let generation = raw.jobs.bridge_generation;
    let df_version = raw.jobs.df_version.clone();
    let dfhack_version = raw.jobs.dfhack_version.clone();
    let terrain = LiveMapObservation {
        bridge_generation: generation,
        df_version: df_version.clone(),
        dfhack_version: dfhack_version.clone(),
        year: raw.jobs.year,
        year_tick: raw.jobs.year_tick,
        paused: raw.jobs.paused,
        site_id: 2,
        world_folder: "region1".into(),
        map_dimensions: [128, 128, 16],
        map,
    };
    let mut bytes = b"DFMS1600".to_vec();
    for part in [
        raw.encode_profile(OperationsProfile::PagedV1_4)?,
        terrain.encode_payload()?,
    ] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&part);
    }
    let mut state = LiveSpatialState::default();
    state.publish(LiveSpatialObservation::decode_payload(
        &bytes,
        generation,
        df_version,
        dfhack_version,
    )?)?;
    let anchor = state
        .snapshot()
        .ok_or_else(|| fixture("fixture snapshot"))?
        .anchor();
    let context = OperationContext {
        session_id: SessionId::new(33),
        request_id: RequestId::new(1),
        anchor,
        budget: WorkBudget {
            max_wall_millis: 30_000,
            max_entities: 100_000,
            max_bytes: 32 * 1024 * 1024,
            max_output_tokens: 32_768,
            ..WorkBudget::default()
        },
        grants: vec![CapabilityGrant {
            capability: Capability::Query,
            scope: CapabilityScope::default(),
            max_risk: RiskTier::ReadOnly,
            expires_at_tick: None,
            remaining_uses: None,
        }],
        cancellation_requested: false,
    };
    Ok((state, context))
}

fn original() -> Value {
    let floors = (9..=11)
        .flat_map(|y| (9..=11).map(move |x| [x, y, 2]))
        .filter(|position| *position != [9, 9, 2])
        .collect::<Vec<_>>();
    json!({
        "schema":"dfmcp.room-construction-request/2",
        "entrance":[9,10,2],
        "terrain":{
            "region":{"origin":[9,9,2],"size":[3,3,1]},
            "floors":floors,"walls":[[9,9,2]]
        },
        "furniture":{
            "schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":[{
                "name":"bed","kind":"bed","target":[10,10,2],"after":[],
                "material":null,"subtype":null,"max_distance":10
            }],
            "excluded_items":[999]
        }
    })
}

fn input(room: &Value) -> Value {
    json!({
        "schema":"dfmcp.query/1",
        "query":{"kind":"room_plan","room_request":room.to_string()}
    })
}

fn selection() -> Value {
    json!({
        "expected_observation":"11".repeat(32),"units":["101"],
        "deadline_tick":1120,"poll_interval_ticks":5,"stable_samples":2
    })
}

fn same_original(result: &Value, requested: &Value) -> Result<()> {
    let before = room_construction_request::parse(&requested.to_string())?;
    let after = room_construction_request::parse(&result["room_request"].to_string())?;
    assert_eq!(before.canonical_bytes(), after.canonical_bytes());
    assert_eq!(result["room_intent_digest"], before.digest().to_string());
    assert_eq!(
        result["furniture_request_digest"],
        before.furniture().digest().to_string()
    );
    assert_eq!(result["kind"], "room_plan");
    assert_eq!(result["room_completion_proven"], false);
    let total = [
        "compilation_work_units",
        "source_work_units",
        "preparation_work_units",
        "delivery_work_units",
    ]
    .iter()
    .try_fold(0u64, |total, name| {
        result[*name]
            .as_u64()
            .and_then(|value| total.checked_add(value))
            .ok_or_else(|| fixture("complete stage work accounting"))
    })?;
    assert_eq!(result["work_units"], total);
    Ok(())
}

fn unavailable(result: &Value) {
    assert_eq!(result["handoff_available"], false);
    assert!(result["handoff"].is_null());
}

fn handoff_arguments<'a>(result: &'a Value, tool: &str) -> Result<&'a Value> {
    assert_eq!(result["handoff_available"], true);
    assert_eq!(result["status"], "actionable");
    assert_eq!(result["handoff"]["tool"], tool);
    assert!(
        result["handoff"]["owner"]
            .as_str()
            .is_some_and(|owner| !owner.is_empty())
    );
    result["handoff"]
        .get("arguments")
        .filter(|arguments| arguments.is_object())
        .ok_or_else(|| fixture("native handoff arguments"))
}

fn argument<'a>(arguments: &'a Value, name: &str) -> Result<&'a str> {
    arguments[name]
        .as_str()
        .ok_or_else(|| fixture("serialized native argument"))
}

#[test]
fn room_plan_selects_only_remaining_excavation_and_retains_the_whole_original() -> Result<()> {
    let mut map = ready_map()?;
    set(&mut map, [10, 10, 2], wall())?;
    let (state, context) = source(operations(Vec::new()), map)?;
    let room = original();
    let mut request = input(&room);
    // Missing stock and a selected production review cannot outrank excavation.
    request["query"]["production"] = selection();
    assert!(handles(&request));
    let result = query(&state, &context, &request)?;
    assert_eq!(result["stage"], "excavation");
    same_original(&result, &room)?;
    let arguments = handoff_arguments(&result, "fortress.plan")?;
    assert_eq!(arguments.as_object().map(|value| value.len()), Some(1));
    let dig: Value = serde_json::from_str(argument(arguments, "blueprint")?)
        .map_err(|_| fixture("native room excavation JSON"))?;
    assert_eq!(dig["schema"], "dfmcp.room-excavation-request/1");
    let retained = room_construction_request::parse(argument(&dig, "room_request")?)?;
    assert_eq!(
        retained,
        room_construction_request::parse(&room.to_string())?
    );
    let blueprint: Value = serde_json::from_str(argument(&dig, "blueprint")?)
        .map_err(|_| fixture("native residual blueprint JSON"))?;
    assert_eq!(
        blueprint["parts"],
        json!([{
            "region":{"origin":[10,10,2],"size":[1,1,1]},"shape":"floor"
        }])
    );
    assert_eq!(query(&state, &context, &request)?, result);
    Ok(())
}

#[test]
fn room_plan_production_handoff_uses_real_native_parser_and_independent_census_pin() -> Result<()> {
    let raw = operations(Vec::new());
    let census = raw.inventory_census_digest()?;
    let (state, context) = source(raw, ready_map()?)?;
    let room = original();
    let mut request = input(&room);
    request["query"]["production"] = selection();
    let result = query(&state, &context, &request)?;
    assert_eq!(result["stage"], "production");
    same_original(&result, &room)?;
    let arguments = handoff_arguments(&result, "fortress.plan")?;
    assert_eq!(arguments.as_object().map(|value| value.len()), Some(1));
    let raw_request = argument(arguments, "request")?;
    let parsed = crate::live_production_runtime::StockTargetsRequest::parse(raw_request)?;
    assert_eq!(parsed.inventory_source_digest()?, None);
    assert_eq!(parsed.inventory_census_digest()?, Some(census));
    let native: Value =
        serde_json::from_str(raw_request).map_err(|_| fixture("native production JSON"))?;
    assert_eq!(native["expected_observation"], "11".repeat(32));
    assert_eq!(native["quantity_policy"], "available_furniture");
    assert_eq!(native["labor"], "CARPENTER");
    assert_eq!(
        native["targets"],
        json!([{
            "recipe":"wooden_bed","minimum_stack_units":1,"max_order_amount":100
        }])
    );
    Ok(())
}

#[test]
fn room_plan_never_invents_workers_or_exports_an_order_above_the_explicit_cap() -> Result<()> {
    let (state, context) = source(operations(Vec::new()), ready_map()?)?;
    let mut room = original();
    room["furniture"]["slots"]
        .as_array_mut()
        .ok_or_else(|| fixture("fixture slots"))?
        .push(json!({
            "name":"bed2","kind":"bed","target":[11,10,2],"after":["bed"],
            "material":null,"subtype":null,"max_distance":10
        }));
    let mut request = input(&room);
    let no_workers = query(&state, &context, &request)?;
    assert_eq!(no_workers["stage"], "production");
    assert_eq!(no_workers["status"], "worker_selection_required");
    same_original(&no_workers, &room)?;
    unavailable(&no_workers);
    request["query"]["production"] = selection();
    request["query"]["production"]["max_order_amount"] = json!(1);
    let capped = query(&state, &context, &request)?;
    assert_eq!(capped["stage"], "production");
    assert_eq!(capped["status"], "blocked");
    same_original(&capped, &room)?;
    unavailable(&capped);
    Ok(())
}

#[test]
fn room_plan_delivery_imports_the_exact_plan_and_complete_original_together() -> Result<()> {
    let (state, context) = source(operations(vec![item(1, "BED", [12, 10, 2])]), ready_map()?)?;
    let room = original();
    let result = query(&state, &context, &input(&room))?;
    assert_eq!(result["stage"], "delivery");
    same_original(&result, &room)?;
    let arguments = handoff_arguments(&result, "fortress.open_session")?;
    assert_eq!(arguments.as_object().map(|value| value.len()), Some(2));
    let retained = room_construction_request::parse(argument(arguments, "room_request")?)?;
    let plan = FurniturePlan::decode(argument(arguments, "furniture_plan")?.as_bytes())?;
    Handoff::validate_fixed_plan(retained.furniture(), &plan)?;
    assert_eq!(
        retained,
        room_construction_request::parse(&room.to_string())?
    );
    assert_eq!(
        plan.ordered_steps()
            .map(|step| step.selection.item_id())
            .collect::<Vec<_>>(),
        vec![1]
    );
    Ok(())
}

#[test]
fn room_plan_occupied_and_pending_targets_suppress_even_an_available_dig_handoff() -> Result<()> {
    let room = original();
    for mode in 0..3 {
        let mut map = ready_map()?;
        // This unrelated original floor still has a valid residual dig proposal.
        set(&mut map, [11, 11, 2], wall())?;
        let mut raw = operations(Vec::new());
        if mode == 0 {
            let Cell::Visible(mut tile) = floor() else {
                unreachable!()
            };
            tile.building_occupancy = 1;
            set(&mut map, [10, 10, 2], Cell::Visible(tile))?;
        } else {
            raw.buildings
                .push(building([10, 10, 2], if mode == 1 { 0 } else { 3 }));
        }
        let (state, context) = source(raw, map)?;
        let mut request = input(&room);
        request["query"]["production"] = selection();
        let result = query(&state, &context, &request)?;
        assert_eq!(
            result["stage"],
            "existing_placement_requires_original_owner"
        );
        assert_eq!(result["status"], "blocked");
        same_original(&result, &room)?;
        unavailable(&result);
    }
    Ok(())
}

#[test]
fn room_plan_does_not_confuse_a_dwarf_or_an_unrelated_building_with_its_original_owner()
-> Result<()> {
    let room = original();
    let mut map = ready_map()?;
    let Cell::Visible(mut unit) = floor() else {
        unreachable!()
    };
    unit.unit_occupancy = 1;
    set(&mut map, [10, 10, 2], Cell::Visible(unit))?;
    let Cell::Visible(mut occupied) = floor() else {
        unreachable!()
    };
    occupied.building_occupancy = 1;
    set(&mut map, [11, 11, 2], Cell::Visible(occupied))?;
    let mut raw = operations(Vec::new());
    raw.buildings.push(building([11, 11, 2], 3));
    let (state, context) = source(raw, map)?;
    let mut request = input(&room);
    request["query"]["production"] = selection();
    let result = query(&state, &context, &request)?;
    assert_eq!(result["stage"], "production");
    same_original(&result, &room)?;
    handoff_arguments(&result, "fortress.plan")?;
    Ok(())
}

#[test]
fn room_plan_withholds_actions_for_unknown_terrain_access_and_hard_stock_constraints() -> Result<()>
{
    for mode in 0..3 {
        let mut map = ready_map()?;
        let mut room = original();
        match mode {
            0 => set(&mut map, [11, 11, 2], Cell::Hidden)?,
            1 => {
                room["terrain"]["floors"] = json!([[9, 10, 2], [10, 11, 2]]);
                room["furniture"]["slots"][0]["target"] = json!([10, 11, 2]);
            }
            _ => room["furniture"]["slots"][0]["material"] = json!([419, 0]),
        }
        let (state, context) = source(operations(Vec::new()), map)?;
        let mut request = input(&room);
        request["query"]["production"] = selection();
        let result = query(&state, &context, &request)?;
        assert_eq!(result["stage"], "blocked");
        assert_eq!(result["status"], "blocked");
        same_original(&result, &room)?;
        unavailable(&result);
    }
    Ok(())
}

#[test]
fn room_plan_cannot_strengthen_the_original_dependencies_to_export_a_delivery() -> Result<()> {
    let mut near = item(1, "BED", [8, 10, 2]);
    near.material_type = 0;
    near.material_index = 1;
    let mut far = item(2, "BED", [8, 10, 2]);
    far.material_type = 0;
    far.material_index = 2;
    let mut map = ready_map()?;
    // Restrict every possible route to the actual narrow captured corridor.
    map.region = Region {
        origin: [8, 10, 2],
        size: [4, 1, 1],
    };
    map.cells = vec![floor(); 4];
    let (state, context) = source(operations(vec![near, far]), map)?;
    let room = json!({
        "schema":"dfmcp.room-construction-request/1",
        "terrain":{
            "region":{"origin":[8,10,2],"size":[4,1,1]},
            "floors":[[8,10,2],[9,10,2],[10,10,2],[11,10,2]],"walls":[]
        },
        "furniture":{
            "schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "excluded_items":[],
            "slots":[
                {"name":"a_near","kind":"bed","target":[9,10,2],"after":[],
                 "material":[0,1],"subtype":null,"max_distance":12},
                {"name":"b_far","kind":"bed","target":[11,10,2],"after":[],
                 "material":[0,2],"subtype":null,"max_distance":12}
            ]
        }
    });
    let result = query(&state, &context, &input(&room))?;
    assert_eq!(result["stage"], "delivery");
    assert_eq!(result["status"], "blocked");
    same_original(&result, &room)?;
    unavailable(&result);
    assert_eq!(
        result["room_request"]["furniture"]["slots"][0]["after"],
        json!([])
    );
    assert_eq!(
        result["room_request"]["furniture"]["slots"][1]["after"],
        json!([])
    );
    Ok(())
}

#[test]
fn room_plan_compiles_all_shared_recipes_without_turning_unknown_geometry_into_progress()
-> Result<()> {
    let mut hidden = ready_map()?;
    hidden.cells.fill(Cell::Hidden);
    let (state, context) = source(operations(Vec::new()), hidden)?;
    for template in [
        json!({"kind":"bedroom_cluster","rooms":1,"room_size":[3,3]}),
        json!({"kind":"office_cluster","rooms":1,"room_size":[3,3]}),
        json!({"kind":"dormitory","bed_count":2,"columns":2}),
        json!({"kind":"dining_pairs","table_count":2,"columns":2}),
    ] {
        let layout = json!({"origin":[9,9,2],"template":template});
        let compiled = serde_json::from_value::<room_recipe_request::Input>(layout.clone())
            .map_err(|_| fixture("shared recipe fixture"))?
            .compile("region1", 2, vec![999], 1_000_000, &mut || Ok(()))?;
        let expected = room_construction_request::request(&compiled.room)?;
        let request = json!({
            "schema":"dfmcp.query/1",
            "query":{"kind":"room_plan","world_folder":"region1","site":2,
                "room_layout":layout,"excluded_items":[999]}
        });
        let result = query(&state, &context, &request)?;
        assert_eq!(result["stage"], "blocked");
        assert_eq!(result["status"], "blocked");
        same_original(&result, &expected)?;
        unavailable(&result);
        assert_eq!(result["compilation_work_units"], compiled.work_units);
        assert!(compiled.work_units > 0);
        let retained = query(&state, &context, &input(&expected))?;
        assert_eq!(retained["compilation_work_units"], 0);
        assert_eq!(retained["room_request"], result["room_request"]);
    }
    Ok(())
}

#[test]
fn room_plan_shares_exact_work_and_reserves_presentation_without_narrowing_the_source() -> Result<()>
{
    let (state, context) = source(operations(vec![item(1, "BED", [12, 10, 2])]), ready_map()?)?;
    let room = original();
    let mut request = input(&room);
    let result = query(&state, &context, &request)?;
    same_original(&result, &room)?;
    let work = result["work_units"]
        .as_u64()
        .ok_or_else(|| fixture("total work"))?;
    assert!(work > 1);
    request["query"]["max_work"] = json!(work - 1);
    assert!(matches!(query(&state, &context, &request),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    request["query"]["max_work"] = json!(work);
    let exact = query(&state, &context, &request)?;
    assert_eq!(exact["work_units"], work);
    assert_eq!(exact["stage"], "delivery");
    assert_eq!(exact["handoff_available"], true);
    let bytes = exact.to_string().len() as u64;
    assert_eq!(
        execute_with_output_budget(&state, &context, &request, bytes)?,
        exact
    );
    assert!(
        matches!(execute_with_output_budget(&state, &context, &request, bytes - 1),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut narrow = context.clone();
    narrow.budget.max_bytes = 128;
    assert!(matches!(query(&state, &narrow, &input(&room)),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    Ok(())
}

#[test]
fn room_plan_rejects_mixed_originals_malformed_selections_and_invalid_route_allowances()
-> Result<()> {
    let (state, context) = source(operations(Vec::new()), ready_map()?)?;
    let room = original();
    let base = input(&room);
    for (field, value) in [
        ("world_folder", json!("region1")),
        ("site", json!(2)),
        (
            "room_layout",
            json!({"origin":[9,9,2],
            "template":{"kind":"dormitory","bed_count":1,"columns":1}}),
        ),
        ("excluded_items", json!([])),
        ("slots", json!([])),
        ("max_route_steps", json!(16_384)),
        ("max_work", json!(0)),
        ("max_work", json!(1_000_001)),
        ("production", Value::Null),
    ] {
        let mut changed = base.clone();
        changed["query"][field] = value;
        assert!(query(&state, &context, &changed).is_err(), "{field}");
    }
    let raw = room.to_string();
    for bad in [
        raw.replace("\"site\":2", "\"site\":2,\"site\":2"),
        raw.replace("\"target\":[10,10,2]", "\"target\":[10.0,10,2]"),
        raw.replace("\"entrance\":[9,10,2]", "\"entrance\":null"),
    ] {
        let mut changed = base.clone();
        changed["query"]["room_request"] = json!(bad);
        assert!(query(&state, &context, &changed).is_err());
    }
    for (field, value) in [
        ("expected_observation", json!("00".repeat(32))),
        ("units", json!(["101", "101"])),
        ("deadline_tick", json!(120)),
    ] {
        let mut changed = base.clone();
        changed["query"]["production"] = selection();
        changed["query"]["production"][field] = value;
        assert!(query(&state, &context, &changed).is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn room_plan_uses_current_query_authority_and_never_returns_a_completed_room() -> Result<()> {
    let (state, context) = source(operations(vec![item(1, "BED", [12, 10, 2])]), ready_map()?)?;
    let room = original();
    let request = input(&room);
    let mut denied = context.clone();
    denied.grants.clear();
    assert!(matches!(query(&state, &denied, &request),
        Err(error) if error.code == ErrorCode::CapabilityDenied));
    let mut cancelled = context.clone();
    cancelled.cancellation_requested = true;
    assert!(matches!(query(&state, &cancelled, &request),
        Err(error) if error.code == ErrorCode::CancellationRequested));
    let mut stale = request.clone();
    stale["expected_anchor"] = json!({});
    assert!(matches!(query(&state, &context, &stale),
        Err(error) if error.code == ErrorCode::StaleAnchor));
    let mut wrong = room.clone();
    wrong["furniture"]["world_folder"] = json!("other");
    assert!(matches!(query(&state, &context, &input(&wrong)),
        Err(error) if error.code == ErrorCode::StaleAnchor));
    let result = query(&state, &context, &request)?;
    same_original(&result, &room)?;
    assert_eq!(result["stage"], "delivery");
    assert_eq!(result["room_completion_proven"], false);
    assert_eq!(query(&state, &context, &request)?, result);
    Ok(())
}
