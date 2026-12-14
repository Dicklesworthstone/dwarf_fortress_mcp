use super::*;
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::FurnitureRequest;

fn optimized(mut input: Value) -> Value {
    input["query"]["sequence_deliveries"] = json!(true);
    input["query"]["minimize_delivery_cost"] = json!(true);
    input
}

fn alternative_corridor(with_alternative: bool) -> Result<(LiveSpatialCitizenState, Value)> {
    let terrain = MapRegion {
        region: Region {
            origin: [1, 1, 0],
            size: [11, 1, 1],
        },
        cells: vec![floor(); 11],
    };
    let mut items = vec![
        item(100, "BED", [1, 1, 0], 1),
        item(101, "CHAIR", [3, 1, 0], 2),
    ];
    if with_alternative {
        items.push(item(102, "CHAIR", [8, 1, 0], 2));
    }
    let mut chair = slot("b_chair", "chair", [5, 1, 0]);
    chair["after"] = json!(["a_bed"]);
    chair["material"] = json!([0, 2]);
    chair["subtype"] = json!(-1);
    chair["max_distance"] = json!(8);
    let input = request(vec![slot("a_bed", "bed", [4, 1, 0]), chair]);
    let state = state(observation(items, terrain, "region1", 3, "Urist")?)?;
    Ok((state, input))
}

pub(super) fn improvement() -> Result<(LiveSpatialCitizenState, Value)> {
    let mut terrain = MapRegion {
        region: Region {
            origin: [1, 1, 0],
            size: [4, 4, 1],
        },
        cells: vec![floor(); 16],
    };
    terrain.cells[14] = Cell::Hidden;
    let state = state(observation(
        vec![
            item(100, "BED", [1, 2, 0], 1),
            item(101, "BED", [1, 4, 0], 1),
            item(102, "BED", [1, 3, 0], 1),
            item(103, "BED", [1, 3, 0], 1),
        ],
        terrain,
        "region1",
        3,
        "Urist",
    )?)?;
    let input = request(vec![
        slot("a", "bed", [3, 3, 0]),
        slot("b", "bed", [2, 3, 0]),
        slot("c", "bed", [4, 3, 0]),
    ]);
    Ok((state, input))
}

fn handoff(result: &Value) -> Result<FurniturePlan> {
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    let request = FurnitureRequest::decode(result["request"].to_string().as_bytes())?;
    assert_eq!(result["plan_digest"], plan.digest().to_string());
    assert_eq!(result["request_digest"], request.digest().to_string());
    assert_eq!(
        plan.ordered_steps()
            .map(|step| step.name.clone())
            .collect::<Vec<_>>(),
        result["delivery_sequence"]["order"]
            .as_array()
            .ok_or_else(|| invariant("optimized order is absent"))?
            .iter()
            .map(|name| name
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invariant("invalid slot")))
            .collect::<Result<Vec<_>>>()?
    );
    Ok(plan)
}

#[test]
fn optimized_query_rescues_the_complete_constrained_layout_and_exports_exact_handoff() -> Result<()>
{
    let (state, input) = alternative_corridor(true)?;
    let context = context(&state)?;
    let plain = execute(&state, &context, &input)?;
    let mut fixed = input.clone();
    fixed["query"]["sequence_deliveries"] = json!(true);
    assert_eq!(
        execute(&state, &context, &fixed)?["status"],
        "delivery_order_blocked"
    );
    let result = execute(&state, &context, &optimized(input))?;
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["assignments"][0]["item"], 100);
    assert_eq!(result["assignments"][1]["item"], 102);
    assert_eq!(
        result["delivery_sequence"]["order"],
        json!(["a_bed", "b_chair"])
    );
    assert_eq!(result["delivery_sequence"]["total_delivery_route_steps"], 6);
    assert_eq!(
        result["delivery_sequence"]["original_plan_digest"],
        plain["plan_digest"]
    );
    assert_eq!(
        result["delivery_sequence"]["original_request"],
        plain["request"]
    );
    assert_eq!(
        result["delivery_sequence"]["selected_items_preserved"],
        false
    );
    assert_eq!(
        result["delivery_sequence"]["policy"],
        route::OPTIMIZATION_POLICY
    );
    assert_eq!(
        result["delivery_sequence"]["route_witness_policy"],
        route::SEQUENCE_POLICY
    );
    assert_eq!(
        result["delivery_sequence"]["alternative_item_assignments_searched"],
        true
    );
    assert_eq!(
        result["delivery_sequence"]["candidate_model_sequence_proven"],
        true
    );
    assert_eq!(
        result["delivery_optimization"]["cost_optimality_proven"],
        true
    );
    assert_eq!(result["delivery_optimization"]["best_complete_cost"], 6);
    assert_eq!(result["delivery_optimization"]["cost_lower_bound"], 6);
    assert_eq!(result["delivery_optimization"]["absolute_cost_gap"], 0);
    assert_eq!(result["request"]["slots"][1]["material"], json!([0, 2]));
    assert_eq!(result["request"]["slots"][1]["subtype"], -1);
    assert_eq!(result["request"]["slots"][1]["max_distance"], 8);
    assert_eq!(result["request"]["slots"][1]["after"], json!(["a_bed"]));
    let plan = handoff(&result)?;
    assert_eq!(
        plan.ordered_steps()
            .map(|step| step.selection.item_id())
            .collect::<Vec<_>>(),
        vec![100, 102]
    );
    for field in [
        "mutation_authority",
        "items_reserved",
        "future_routes_preserved",
        "game_effect_performed",
    ] {
        assert_eq!(result[field], false);
    }
    assert_eq!(
        result["delivery_optimization"]["retained_reviews_modified"],
        false
    );
    assert_eq!(
        result["delivery_optimization"]["native_hauling_time_minimized"],
        false
    );
    Ok(())
}

#[test]
fn optimized_query_improves_complete_delivery_cost_and_keeps_initial_cost_distinct() -> Result<()> {
    let (state, input) = improvement()?;
    let context = context(&state)?;
    let mut fixed = input.clone();
    fixed["query"]["sequence_deliveries"] = json!(true);
    let baseline = execute(&state, &context, &fixed)?;
    assert_eq!(
        baseline["delivery_sequence"]["total_delivery_route_steps"],
        9
    );
    let result = execute(&state, &context, &optimized(input))?;
    assert_eq!(result["delivery_optimization"]["initial_complete_cost"], 9);
    assert_eq!(result["delivery_optimization"]["best_complete_cost"], 7);
    assert_eq!(
        result["delivery_optimization"]["cost_optimality_proven"],
        true
    );
    assert_eq!(result["delivery_sequence"]["total_delivery_route_steps"], 7);
    assert_ne!(result["objective"], baseline["objective"]);
    assert_eq!(
        result["delivery_optimization"]["initial_total_route_steps"],
        baseline["total_route_steps"]
    );
    handoff(&result)?;
    Ok(())
}

#[test]
fn optimized_query_node_cutoff_returns_only_a_complete_incumbent_or_strict_refusal() -> Result<()> {
    let (state, input) = improvement()?;
    let context = context(&state)?;
    let mut input = optimized(input);
    input["query"]["delivery_search_nodes"] = json!(1);
    let feasible = execute(&state, &context, &input)?;
    assert_eq!(feasible["status"], "allocated");
    assert_eq!(feasible["delivery_sequence"]["status"], "feasible_unproven");
    assert_eq!(
        feasible["delivery_optimization"]["node_limit_reached"],
        true
    );
    assert_eq!(
        feasible["delivery_optimization"]["cost_optimality_proven"],
        false
    );
    assert_eq!(feasible["delivery_optimization"]["best_complete_cost"], 9);
    assert_eq!(feasible["delivery_optimization"]["cost_lower_bound"], 7);
    assert_eq!(feasible["delivery_optimization"]["absolute_cost_gap"], 2);
    handoff(&feasible)?;
    input["query"]["require_optimal_delivery"] = json!(true);
    let strict = execute(&state, &context, &input)?;
    assert_eq!(strict["status"], "delivery_optimization_incomplete");
    assert_eq!(strict["delivery_optimization"]["best_complete_cost"], 9);
    assert_eq!(strict["delivery_optimization"]["absolute_cost_gap"], 2);
    assert!(strict["plan"].is_null());
    assert!(strict["plan_digest"].is_null());
    assert!(strict["total_route_steps"].is_null());
    assert_eq!(strict["assignments"], json!([]));
    assert_eq!(strict["delivery_sequence"]["order"], json!([]));
    assert_eq!(strict["delivery_sequence"]["routes"], json!([]));
    assert!(strict["delivery_sequence"]["total_delivery_route_steps"].is_null());
    assert_eq!(
        strict["delivery_sequence"]["candidate_model_sequence_proven"],
        false
    );
    assert_eq!(
        strict["request"],
        strict["delivery_sequence"]["original_request"]
    );
    assert_ne!(strict["analysis_digest"], feasible["analysis_digest"]);
    Ok(())
}

#[test]
fn optimized_query_distinguishes_no_incumbent_cutoff_from_complete_joint_infeasibility()
-> Result<()> {
    let (state, input) = alternative_corridor(true)?;
    let mut input = optimized(input);
    input["query"]["delivery_search_nodes"] = json!(1);
    let limited = execute(&state, &context(&state)?, &input)?;
    assert_eq!(limited["status"], "delivery_optimization_incomplete");
    assert!(limited["delivery_optimization"]["best_complete_cost"].is_null());
    assert_eq!(
        limited["delivery_optimization"]["infeasibility_proven_in_supplied_model"],
        false
    );
    assert_eq!(limited["delivery_sequence"]["routes"], json!([]));
    assert!(limited["plan"].is_null());
    let (blocked_state, input) = alternative_corridor(false)?;
    let blocked = execute(&blocked_state, &context(&blocked_state)?, &optimized(input))?;
    assert_eq!(blocked["status"], "delivery_assignment_blocked");
    assert_eq!(
        blocked["delivery_optimization"]["infeasibility_proven_in_supplied_model"],
        true
    );
    assert_eq!(blocked["delivery_optimization"]["search_complete"], true);
    assert_eq!(
        blocked["delivery_optimization"]["cost_optimality_proven"],
        false
    );
    assert_eq!(blocked["model_feasible"], true);
    assert_eq!(
        blocked["model_feasibility_scope"],
        "initial_observed_candidate_graph"
    );
    assert!(blocked["shortage"].is_null());
    assert!(blocked["plan"].is_null());
    assert_eq!(blocked["assignments"], json!([]));
    Ok(())
}

#[test]
fn optimized_query_options_are_closed_and_refused_before_source_access() -> Result<()> {
    let state = LiveSpatialCitizenState::default();
    let (known, base) = alternative_corridor(true)?;
    let context = context(&known)?;
    let mut invalid_inputs = Vec::new();
    for name in ["minimize_delivery_cost", "require_optimal_delivery"] {
        for value in [Value::Null, json!("true"), json!(1), json!([]), json!({})] {
            let mut input = optimized(base.clone());
            input["query"][name] = value;
            invalid_inputs.push(input);
        }
    }
    for nodes in [
        Value::Null,
        json!(0),
        json!(4097),
        json!(-1),
        json!(1.5),
        json!(true),
        json!("1"),
    ] {
        let mut input = optimized(base.clone());
        input["query"]["delivery_search_nodes"] = nodes;
        invalid_inputs.push(input);
    }
    let mut without_sequence = base.clone();
    without_sequence["query"]["minimize_delivery_cost"] = json!(true);
    invalid_inputs.push(without_sequence);
    let mut without_optimization = base.clone();
    without_optimization["query"]["require_optimal_delivery"] = json!(true);
    invalid_inputs.push(without_optimization);
    let mut nodes_only = base;
    nodes_only["query"]["delivery_search_nodes"] = json!(4096);
    invalid_inputs.push(nodes_only);
    for input in invalid_inputs {
        let result = execute(&state, &context, &input);
        assert!(
            matches!(&result, Err(error) if error.code == ErrorCode::InvalidRequest
                && !error.message.contains("published spatial")),
            "invalid options must fail before source access: {result:?}"
        );
    }
    Ok(())
}

#[test]
fn optimized_query_omitted_and_false_preserve_each_legacy_mode_exactly() -> Result<()> {
    let (state, input) = alternative_corridor(true)?;
    for sequenced in [false, true] {
        let mut input = input.clone();
        input["query"]["sequence_deliveries"] = json!(sequenced);
        let baseline = execute(&state, &context(&state)?, &input)?;
        input["query"]["minimize_delivery_cost"] = json!(false);
        input["query"]["require_optimal_delivery"] = json!(false);
        let explicit = execute(&state, &context(&state)?, &input)?;
        assert_eq!(baseline.to_string(), explicit.to_string());
        assert!(explicit.get("delivery_optimization").is_none());
        assert!(explicit.get("selection_policy").is_none());
    }
    Ok(())
}

#[test]
fn optimized_query_preserves_static_shortage_and_unknown_targets_without_fake_search_proof()
-> Result<()> {
    for hidden in [false, true] {
        let mut terrain = map();
        if hidden {
            set_cell(&mut terrain, [10, 10, 0], Cell::Hidden)?;
        }
        let state = state(observation(Vec::new(), terrain, "region1", 3, "Urist")?)?;
        let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
        let baseline = execute(&state, &context(&state)?, &input)?;
        let result = execute(&state, &context(&state)?, &optimized(input))?;
        for field in [
            "status",
            "model_feasible",
            "summary",
            "shortage",
            "unestablished_targets",
        ] {
            assert_eq!(result[field], baseline[field]);
        }
        assert_eq!(result["delivery_optimization"]["status"], "not_attempted");
        assert_eq!(
            result["delivery_optimization"]["cost_optimality_proven"],
            false
        );
        assert_eq!(result["delivery_optimization"]["visited_nodes"], 0);
        assert!(result["delivery_optimization"]["cost_lower_bound"].is_null());
        assert!(result["plan"].is_null());
    }
    Ok(())
}

#[test]
fn optimized_query_source_search_limit_and_strict_policy_bind_the_decision() -> Result<()> {
    let (state, input) = alternative_corridor(true)?;
    let mut input = optimized(input);
    let baseline = execute(&state, &context(&state)?, &input)?;
    input["query"]["delivery_search_nodes"] = json!(4095);
    let limit = execute(&state, &context(&state)?, &input)?;
    assert_eq!(baseline["plan_digest"], limit["plan_digest"]);
    assert_ne!(baseline["analysis_digest"], limit["analysis_digest"]);
    input["query"]["require_optimal_delivery"] = json!(true);
    let strict = execute(&state, &context(&state)?, &input)?;
    assert_eq!(limit["plan_digest"], strict["plan_digest"]);
    assert_ne!(limit["analysis_digest"], strict["analysis_digest"]);
    let source = state
        .observation_full()
        .ok_or_else(|| invariant("test source absent"))?;
    let changed = super::state(observation(
        source.spatial().operations().items.clone(),
        source.spatial().terrain().map.clone(),
        "region1",
        3,
        "Domas",
    )?)?;
    let changed = execute(&changed, &context(&changed)?, &input)?;
    assert_eq!(strict["plan_digest"], changed["plan_digest"]);
    assert_ne!(strict["source_digest"], changed["source_digest"]);
    assert_ne!(
        strict["delivery_sequence"]["routes"][0]["path_witness"],
        changed["delivery_sequence"]["routes"][0]["path_witness"]
    );
    assert_ne!(strict["analysis_digest"], changed["analysis_digest"]);
    input["query"]["slots"]
        .as_array_mut()
        .ok_or_else(|| invariant("test slots absent"))?
        .reverse();
    assert_eq!(strict, execute(&state, &context(&state)?, &input)?);
    Ok(())
}

#[test]
fn optimized_query_uses_one_hard_work_allowance_and_complete_output_boundary() -> Result<()> {
    let (state, input) = improvement()?;
    let context = context(&state)?;
    let mut input = optimized(input);
    let complete = execute(&state, &context, &input)?;
    let required = complete["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("missing work"))?;
    assert!(required > 1);
    let bytes = complete.to_string().len() as u64;
    assert_eq!(
        execute_with_output_budget(&state, &context, &input, bytes)?,
        complete
    );
    assert!(
        matches!(execute_with_output_budget(&state, &context, &input, bytes - 1),
            Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    input["query"]["maximum_work"] = json!(required - 1);
    assert!(matches!(execute(&state, &context, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    input["query"]["maximum_work"] = json!(required);
    assert_eq!(execute(&state, &context, &input)?["status"], "allocated");
    let mut cancelled = context.clone();
    cancelled.cancellation_requested = true;
    assert!(execute(&state, &cancelled, &input).is_err());
    let mut denied = context;
    denied.grants.clear();
    assert!(execute(&state, &denied, &input).is_err());
    Ok(())
}

#[test]
fn optimized_query_schema_declares_bounded_conditional_options() -> Result<()> {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../schemas/mcp_spatial_furniture_allocation_v1.json"
    ))
    .map_err(|_| invariant("route schema invalid"))?;
    for name in ["minimize_delivery_cost", "require_optimal_delivery"] {
        assert_eq!(schema["properties"][name]["type"], "boolean");
        assert_eq!(schema["properties"][name]["default"], false);
    }
    assert_eq!(
        schema["properties"]["delivery_search_nodes"]["type"],
        "integer"
    );
    assert_eq!(schema["properties"]["delivery_search_nodes"]["minimum"], 1);
    assert_eq!(
        schema["properties"]["delivery_search_nodes"]["maximum"],
        route::MAX_SEARCH_NODES
    );
    assert_eq!(
        schema["properties"]["delivery_search_nodes"]["default"],
        route::MAX_SEARCH_NODES
    );
    let conditions = schema["allOf"]
        .as_array()
        .ok_or_else(|| invariant("route schema conditions missing"))?;
    for (option, required) in [
        ("minimize_delivery_cost", "sequence_deliveries"),
        ("require_optimal_delivery", "minimize_delivery_cost"),
        ("delivery_search_nodes", "minimize_delivery_cost"),
    ] {
        let condition = conditions
            .iter()
            .find(|value| value["if"]["required"] == json!([option]))
            .ok_or_else(|| invariant("optimization implication missing"))?;
        assert_eq!(condition["then"]["required"], json!([required]));
        assert_eq!(condition["then"]["properties"][required]["const"], true);
        if option != "delivery_search_nodes" {
            assert_eq!(condition["if"]["properties"][option]["const"], true);
        }
    }
    assert_eq!(schema["additionalProperties"], false);
    Ok(())
}
