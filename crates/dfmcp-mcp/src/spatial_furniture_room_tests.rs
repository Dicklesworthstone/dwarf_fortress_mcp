use super::*;
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::{FurnitureRequest, Handoff};
use dfmcp_adapter::room_intent::{RoomIntent, TerrainRequirements};

fn layout() -> Value {
    let mut input = request(vec![slot("bed", "bed", [10, 10, 0])]);
    input["query"]["room_terrain"] = json!({
        "region":{"origin":[8,8,0],"size":[6,6,1]},
        "floors":[[10,10,0],[9,10,0]], "walls":[[9,9,0]]
    });
    input
}

fn with_wall(cell: Cell) -> Result<LiveSpatialCitizenState> {
    let mut terrain = map();
    set_cell(&mut terrain, [9, 9, 0], cell)?;
    state(observation(
        vec![item(100, "BED", [12, 10, 0], 1)],
        terrain,
        "region1",
        3,
        "Urist",
    )?)
}

fn no_handoff(result: &Value) {
    assert!(result["plan"].is_null());
    assert!(result["plan_digest"].is_null());
    assert!(result["room_request"].is_null());
    assert_eq!(result["room_preflight"]["handoff_available"], false);
    if let Some(access) = result["room_preflight"].get("access") {
        assert_eq!(access["retained_in_room_request"], false);
    }
}

#[test]
fn complete_room_preserves_the_furniture_analysis_and_normalizes_geometry() -> Result<()> {
    let state = with_wall(wall())?;
    let c = context(&state)?;
    let mut input = layout();
    let result = execute(&state, &c, &input)?;
    assert_eq!(result["status"], "allocated");
    let preflight = &result["room_preflight"];
    assert_eq!(preflight["status"], "matched");
    assert_eq!(preflight["floors"]["matched"], 2);
    assert_eq!(preflight["walls"]["matched"], 1);
    assert_eq!(preflight["room_completion_proven"], false);
    assert_eq!(preflight["handoff_available"], true);
    assert_eq!(
        result["room_request"]["schema"],
        "dfmcp.room-construction-request/1"
    );
    assert_eq!(result["room_request"]["furniture"], result["request"]);
    assert_eq!(result["mutation_authority"], false);
    input["query"]["room_terrain"]["floors"] = json!([[9, 10, 0], [10, 10, 0]]);
    assert_eq!(execute(&state, &c, &input)?, result);
    assert_eq!(
        result["room_request"]["terrain"],
        input["query"]["room_terrain"]
    );
    input["query"]["room_terrain"]["floors"] = json!([[10, 10, 0]]);
    let smaller = execute(&state, &c, &input)?;
    assert_ne!(smaller["analysis_digest"], result["analysis_digest"]);
    assert_eq!(smaller["plan_digest"], result["plan_digest"]);
    input["query"]
        .as_object_mut()
        .ok_or_else(|| invariant("missing fixture query"))?
        .remove("room_terrain");
    let ordinary = execute(&state, &c, &input)?;
    assert!(ordinary.get("room_preflight").is_none());
    assert!(ordinary.get("room_request").is_none());
    assert_eq!(
        ordinary["analysis_digest"],
        preflight["furniture_analysis_digest"]
    );
    assert_eq!(ordinary["plan"], result["plan"]);
    Ok(())
}

#[test]
fn room_handoff_uses_effective_corridor_dependencies_and_validates_both_artifacts() -> Result<()> {
    let (state, mut input) = sequence::corridor(&[])?;
    input["query"]["sequence_deliveries"] = json!(true);
    input["query"]["room_terrain"] = json!({
        "region":{"origin":[9,10,0],"size":[3,1,1]},
        "floors":[[9,10,0],[11,10,0]], "walls":[]
    });
    let result = execute(&state, &context(&state)?, &input)?;
    let nested = &result["room_request"]["furniture"];
    assert_ne!(nested, &result["delivery_sequence"]["original_request"]);
    assert_eq!(nested, &result["request"]);
    let request = FurnitureRequest::decode(nested.to_string().as_bytes())?;
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    Handoff::validate_fixed_plan(&request, &plan)?;
    let terrain = TerrainRequirements::new(
        Region {
            origin: [9, 10, 0],
            size: [3, 1, 1],
        },
        vec![[9, 10, 0], [11, 10, 0]],
        vec![],
    )?;
    let room = RoomIntent::new(request, terrain)?;
    assert_eq!(
        result["room_preflight"]["room_intent_digest"],
        room.digest().to_string()
    );
    assert_eq!(
        plan.ordered_steps().next().map(|s| s.selection.item_id()),
        Some(101)
    );
    Ok(())
}

#[test]
fn missing_hidden_and_conflicting_room_terrain_withhold_only_the_joint_handoff() -> Result<()> {
    for (cell, reason, status) in [
        (Cell::Unallocated, "missing", "room_terrain_unknown"),
        (Cell::Hidden, "hidden", "room_terrain_unknown"),
        (floor(), "wrong_shape", "room_terrain_mismatch"),
    ] {
        let state = with_wall(cell)?;
        let c = context(&state)?;
        let mut input = layout();
        input["query"]["sequence_deliveries"] = json!(true);
        input["query"]["minimize_delivery_cost"] = json!(true);
        let result = execute(&state, &c, &input)?;
        assert_eq!(result["status"], status);
        assert_eq!(result["room_preflight"]["deficits"][0]["reason"], reason);
        assert_eq!(result["room_preflight"]["furniture_status"], "allocated");
        assert_eq!(result["model_feasible"], true);
        assert!(result["shortage"].is_null());
        no_handoff(&result);
    }
    Ok(())
}

#[test]
fn a_matching_room_cannot_override_shortage_blockage_or_a_strict_proof_cutoff() -> Result<()> {
    let mut shortage = layout();
    shortage["query"]["slots"][0]["kind"] = json!("chair");
    let ordinary = with_wall(wall())?;
    let (blocked, mut corridor) = sequence::corridor(&["a_near"])?;
    corridor["query"]["sequence_deliveries"] = json!(true);
    corridor["query"]["room_terrain"] = json!({
        "region":{"origin":[9,10,0],"size":[3,1,1]},
        "floors":[[9,10,0],[11,10,0]], "walls":[]
    });
    let (strict, mut optimized) = optimal::improvement()?;
    optimized["query"]["sequence_deliveries"] = json!(true);
    optimized["query"]["minimize_delivery_cost"] = json!(true);
    optimized["query"]["require_optimal_delivery"] = json!(true);
    optimized["query"]["delivery_search_nodes"] = json!(1);
    optimized["query"]["room_terrain"] = json!({
        "region":{"origin":[2,3,0],"size":[3,1,1]},
        "floors":[[2,3,0],[3,3,0],[4,3,0]], "walls":[]
    });
    for (state, input, status) in [
        (ordinary, shortage, "shortage"),
        (blocked, corridor, "delivery_order_blocked"),
        (strict, optimized, "delivery_optimization_incomplete"),
    ] {
        let result = execute(&state, &context(&state)?, &input)?;
        assert_eq!(result["status"], status);
        assert_eq!(result["room_preflight"]["status"], "matched");
        no_handoff(&result);
    }
    Ok(())
}

#[test]
fn invalid_or_ambiguous_terrain_never_yields_a_furniture_only_fallback() -> Result<()> {
    let state = with_wall(wall())?;
    let c = context(&state)?;
    for bad in [
        Value::Null,
        json!({}),
        json!([{"origin":[8,8,0],"size":[6,6,1]},[[10,10,0]],[]]),
        json!({"region":[[8,8,0],[6,6,1]],"floors":[[10,10,0]],"walls":[]}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,1]},"floors":[[10,10,0]],"walls":[],"unknown":0}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,1],"other":0},"floors":[[10,10,0]],"walls":[]}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,2]},"floors":[[10,10,0]],"walls":[]}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,1]},"floors":[[9,10,0]],"walls":[]}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,1]},"floors":[[10,10,0]],"walls":[[10,10,0]]}),
        json!({"region":{"origin":[8,8,0],"size":[6,6,1]},"floors":[[10,10,0],[10,10,0]],"walls":[]}),
    ] {
        let mut input = layout();
        input["query"]["room_terrain"] = bad;
        assert!(execute(&state, &c, &input).is_err());
    }
    Ok(())
}

#[test]
fn preflight_and_complete_output_remain_inside_the_original_allowances() -> Result<()> {
    let state = with_wall(wall())?;
    let c = context(&state)?;
    let mut input = layout();
    let result = execute(&state, &c, &input)?;
    let work = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("missing test work"))?;
    assert_eq!(result["room_preflight"]["work_units"], 64 + 36 + 3);
    input["query"]["maximum_work"] = json!(work - 1);
    assert!(matches!(
        execute(&state, &c, &input),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    input["query"]["maximum_work"] = json!(work);
    let exact = execute(&state, &c, &input)?;
    let size = exact.to_string().len() as u64;
    assert_eq!(execute_with_output_budget(&state, &c, &input, size)?, exact);
    assert!(matches!(
        execute_with_output_budget(&state, &c, &input, size - 1),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    Ok(())
}

fn entrance_layout() -> Value {
    let mut input = layout();
    let floors = (8..=11)
        .flat_map(|y| (8..=11).map(move |x| [x, y, 0]))
        .filter(|p| *p != [9, 9, 0])
        .collect::<Vec<_>>();
    input["query"]["room_terrain"]["floors"] = json!(floors);
    input["query"]["room_entrance"] = json!([8, 8, 0]);
    input
}

#[test]
fn entrance_checks_the_finished_layout_even_when_the_delivery_order_works() -> Result<()> {
    let (state, mut input) = sequence::corridor(&[])?;
    let c = context(&state)?;
    input["query"]["sequence_deliveries"] = json!(true);
    input["query"]["room_terrain"] = json!({
        "region":{"origin":[8,10,0],"size":[4,1,1]},
        "floors":[[8,10,0],[9,10,0],[10,10,0],[11,10,0]], "walls":[]
    });
    let delivery = execute(&state, &c, &input)?;
    assert_eq!(delivery["status"], "allocated");
    assert_eq!(
        delivery["delivery_sequence"]["order"],
        json!(["b_far", "a_near"])
    );
    assert!(delivery["room_preflight"].get("access").is_none());
    input["query"]["room_entrance"] = json!([8, 10, 0]);
    let result = execute(&state, &c, &input)?;
    assert_eq!(result["status"], "room_access_unestablished");
    assert_eq!(result["room_preflight"]["status"], "matched");
    let access = &result["room_preflight"]["access"];
    assert_eq!(access["status"], "disconnected");
    assert_eq!(access["visited"], 1);
    assert_eq!(access["approaches"][0]["steps"], 0);
    assert_eq!(access["approaches"][1]["slot"], "b_far");
    assert!(access["approaches"][1]["approach"].is_null());
    no_handoff(&result);
    Ok(())
}

#[test]
fn equal_length_approaches_use_tile_order_and_access_is_scoped_to_declared_floors() -> Result<()> {
    let state = with_wall(wall())?;
    let c = context(&state)?;
    let mut input = entrance_layout();
    let result = execute(&state, &c, &input)?;
    assert_eq!(result["status"], "allocated");
    let access = &result["room_preflight"]["access"];
    assert_eq!(access["status"], "all_reachable");
    assert_eq!(access["approaches"][0]["approach"], json!([10, 9, 0]));
    assert_eq!(access["approaches"][0]["steps"], 3);
    assert_eq!(access["retained_in_room_request"], true);
    assert_eq!(access["required_by_room_intent"], true);
    assert_eq!(access["required_by_completion_monitor"], true);
    assert_eq!(
        result["room_request"]["schema"],
        "dfmcp.room-construction-request/2"
    );
    assert_eq!(result["room_request"]["entrance"], json!([8, 8, 0]));
    assert_eq!(
        result["room_preflight"]["schema"],
        "dfmcp.room-terrain-preflight/2"
    );
    assert_eq!(result, execute(&state, &c, &input)?);
    input["query"]["room_entrance"] = json!([9, 10, 0]);
    let adjacent = execute(&state, &c, &input)?;
    assert_ne!(result["analysis_digest"], adjacent["analysis_digest"]);
    assert_ne!(result["room_request"], adjacent["room_request"]);
    assert_ne!(
        result["room_preflight"]["room_intent_digest"],
        adjacent["room_preflight"]["room_intent_digest"]
    );
    assert_eq!(result["plan"], adjacent["plan"]);
    assert_eq!(result["request"], adjacent["request"]);
    assert_eq!(
        adjacent["room_preflight"]["access"]["approaches"][0]["steps"],
        0
    );
    input["query"]["room_entrance"] = json!([8, 8, 0]);
    input["query"]["room_terrain"]["floors"] = json!([[8, 8, 0], [9, 10, 0], [10, 10, 0]]);
    let sparse = execute(&state, &c, &input)?;
    assert_eq!(sparse["room_preflight"]["access"]["status"], "disconnected");
    no_handoff(&sparse);
    Ok(())
}

#[test]
fn invalid_entrance_is_refused_and_occupied_root_does_not_prove_access() -> Result<()> {
    let mut terrain = map();
    set_cell(&mut terrain, [9, 9, 0], wall())?;
    let Cell::Visible(mut occupied) = floor() else {
        return Err(invariant("test floor is absent"));
    };
    occupied.unit_occupancy = 1;
    set_cell(&mut terrain, [8, 8, 0], Cell::Visible(occupied))?;
    let state = state(observation(
        vec![item(100, "BED", [12, 10, 0], 1)],
        terrain,
        "region1",
        3,
        "Urist",
    )?)?;
    let c = context(&state)?;
    let mut input = entrance_layout();
    let result = execute(&state, &c, &input)?;
    assert_eq!(
        result["room_preflight"]["access"]["status"],
        "entrance_excluded"
    );
    no_handoff(&result);
    for bad in [
        Value::Null,
        json!([8, 8]),
        json!([9, 9, 0]),
        json!([10, 10, 0]),
        json!([16, 8, 0]),
    ] {
        input["query"]["room_entrance"] = bad;
        assert!(execute(&state, &c, &input).is_err());
    }
    let mut no_room = request(vec![slot("bed", "bed", [10, 10, 0])]);
    no_room["query"]["room_entrance"] = json!([9, 10, 0]);
    assert!(execute(&state, &c, &no_room).is_err());
    Ok(())
}

#[test]
fn access_flood_shares_the_original_work_limit_and_cannot_clear_unknown_terrain() -> Result<()> {
    let mut input = entrance_layout();
    let good = with_wall(wall())?;
    let c = context(&good)?;
    let result = execute(&good, &c, &input)?;
    let work = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("work missing"))?;
    input["query"]["maximum_work"] = json!(work);
    assert_eq!(execute(&good, &c, &input)?["status"], "allocated");
    input["query"]["maximum_work"] = json!(work - 1);
    assert!(matches!(
        execute(&good, &c, &input),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    let hidden = with_wall(Cell::Hidden)?;
    let unknown = execute(&hidden, &context(&hidden)?, &entrance_layout())?;
    assert_eq!(unknown["status"], "room_terrain_unknown");
    assert_eq!(
        unknown["room_preflight"]["access"]["status"],
        "terrain_not_matched"
    );
    no_handoff(&unknown);
    Ok(())
}

#[test]
fn exported_access_room_binds_the_exact_complete_request_and_selected_plan() -> Result<()> {
    let state = with_wall(wall())?;
    let c = context(&state)?;
    let input = entrance_layout();
    let result = execute(&state, &c, &input)?;
    let handoff = &result["room_request"];
    let request = FurnitureRequest::decode(handoff["furniture"].to_string().as_bytes())?;
    let geometry = &handoff["terrain"];
    let terrain = TerrainRequirements::new(
        Region {
            origin: serde_json::from_value(geometry["region"]["origin"].clone())
                .map_err(|_| invariant("invalid exported region"))?,
            size: serde_json::from_value(geometry["region"]["size"].clone())
                .map_err(|_| invariant("invalid exported size"))?,
        },
        serde_json::from_value(geometry["floors"].clone())
            .map_err(|_| invariant("invalid exported floors"))?,
        serde_json::from_value(geometry["walls"].clone())
            .map_err(|_| invariant("invalid exported walls"))?,
    )?;
    let entrance = serde_json::from_value(handoff["entrance"].clone())
        .map_err(|_| invariant("missing exported entrance"))?;
    let room = RoomIntent::with_entrance(request, terrain, entrance)?;
    assert_eq!(room.entrance(), Some([8, 8, 0]));
    assert_eq!(RoomIntent::decode(room.canonical_bytes())?, room);
    assert_eq!(
        result["room_preflight"]["room_intent_digest"],
        room.digest().to_string()
    );
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    Handoff::validate_fixed_plan(room.furniture(), &plan)?;
    assert_eq!(plan.digest().to_string(), result["plan_digest"]);

    let mut legacy_input = input;
    legacy_input["query"]
        .as_object_mut()
        .ok_or_else(|| invariant("fixture query missing"))?
        .remove("room_entrance");
    let legacy = execute(&state, &c, &legacy_input)?;
    assert_eq!(
        legacy["room_request"]["schema"],
        "dfmcp.room-construction-request/1"
    );
    assert!(legacy["room_request"].get("entrance").is_none());
    assert!(legacy["room_preflight"].get("access").is_none());
    assert_ne!(
        legacy["room_preflight"]["room_intent_digest"],
        result["room_preflight"]["room_intent_digest"]
    );
    assert_eq!(legacy["plan"], result["plan"]);
    Ok(())
}
