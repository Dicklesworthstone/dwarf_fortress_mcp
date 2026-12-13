use super::*;
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::FurnitureRequest;

pub(super) fn corridor(after: &[&str]) -> Result<(LiveSpatialCitizenState, Value)> {
    let terrain = MapRegion {
        region: Region {
            origin: [8, 10, 0],
            size: [4, 1, 1],
        },
        cells: vec![floor(); 4],
    };
    let mut near = slot("a_near", "bed", [9, 10, 0]);
    near["material"] = json!([0, 1]);
    near["max_distance"] = json!(12);
    let mut far = slot("b_far", "bed", [11, 10, 0]);
    far["material"] = json!([0, 2]);
    far["after"] = json!(after);
    let mut input = request(vec![far, near]);
    input["query"]["excluded_items"] = json!([999]);
    let state = state(observation(
        vec![
            item(100, "BED", [8, 10, 0], 1),
            item(101, "BED", [8, 10, 0], 2),
        ],
        terrain,
        "region1",
        3,
        "Urist",
    )?)?;
    Ok((state, input))
}

fn opted(mut input: Value) -> Value {
    input["query"]["sequence_deliveries"] = json!(true);
    input
}

/// Exercise the same exact-item artifact decoder used by the native batch host.
/// Importing only a furniture_request would allocate again and is not this handoff.
fn exact_handoff(result: &Value) -> Result<FurniturePlan> {
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    assert_eq!(result["plan_digest"], plan.digest().to_string());
    let request = FurnitureRequest::decode(result["request"].to_string().as_bytes())?;
    assert_eq!(result["request_digest"], request.digest().to_string());
    Ok(plan)
}

fn order(plan: &FurniturePlan) -> Vec<String> {
    plan.ordered_steps().map(|step| step.name.clone()).collect()
}

#[test]
fn delivery_sequence_absent_and_false_keep_complete_result_bytes_identical() -> Result<()> {
    let (state, input) = corridor(&[])?;
    let context = context(&state)?;
    let baseline = execute(&state, &context, &input)?;
    let mut explicit = input;
    explicit["query"]["sequence_deliveries"] = json!(false);
    let unchanged = execute(&state, &context, &explicit)?;
    assert_eq!(baseline.to_string(), unchanged.to_string());
    assert!(baseline.get("sequence_deliveries").is_none());
    assert!(baseline.get("delivery_sequence").is_none());
    assert!(baseline.get("model_feasibility_scope").is_none());
    assert_eq!(order(&exact_handoff(&baseline)?), vec!["a_near", "b_far"]);
    Ok(())
}

#[test]
fn delivery_sequence_reorders_a_blocking_corridor_and_imports_the_exact_complete_plan() -> Result<()>
{
    let (state, input) = corridor(&[])?;
    let context = context(&state)?;
    let original = execute(&state, &context, &input)?;
    let result = execute(&state, &context, &opted(input))?;
    let sequence = &result["delivery_sequence"];
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["assignments"], original["assignments"]);
    assert_eq!(result["total_route_steps"], 4);
    assert_eq!(sequence["status"], "reordered");
    assert_eq!(sequence["original_order"], json!(["a_near", "b_far"]));
    assert_eq!(sequence["order"], json!(["b_far", "a_near"]));
    assert_eq!(sequence["original_order_first_blocked_slot"], "b_far");
    assert_eq!(sequence["original_request"], original["request"]);
    assert_eq!(
        sequence["original_request_digest"],
        original["request_digest"]
    );
    assert_eq!(sequence["original_plan_digest"], original["plan_digest"]);
    assert_eq!(
        sequence["effective_request_digest"],
        result["request_digest"]
    );
    assert_ne!(result["request_digest"], original["request_digest"]);
    assert_ne!(result["plan_digest"], original["plan_digest"]);
    assert_eq!(result["request"]["slots"][0]["after"], json!(["b_far"]));
    let mut constraints = result["request"].clone();
    for index in 0..2 {
        constraints["slots"][index]["after"] = original["request"]["slots"][index]["after"].clone();
    }
    assert_eq!(constraints, original["request"]);
    let plan = exact_handoff(&result)?;
    assert_eq!(order(&plan), vec!["b_far", "a_near"]);
    assert_eq!(
        plan.ordered_steps()
            .map(|step| step.selection.item_id())
            .collect::<Vec<_>>(),
        vec![101, 100]
    );
    assert_eq!(sequence["routes"][0]["slot"], "b_far");
    assert_eq!(sequence["routes"][0]["route_steps"], 3);
    assert_eq!(sequence["routes"][1]["route_steps"], 1);
    assert_eq!(sequence["routes"][0]["blocked_target_count"], 0);
    assert_eq!(sequence["routes"][1]["blocked_target_count"], 1);
    assert_ne!(
        sequence["routes"][0]["blocked_targets_digest"],
        sequence["routes"][1]["blocked_targets_digest"]
    );
    assert_eq!(sequence["candidate_model_sequence_proven"], true);
    assert_eq!(sequence["selected_items_preserved"], true);
    assert_eq!(sequence["original_constraints_preserved"], true);
    assert_eq!(sequence["alternative_item_assignments_searched"], false);
    assert_eq!(sequence["native_pathfinding_proven"], false);
    assert_eq!(sequence["future_routes_guaranteed"], false);
    assert_eq!(result["future_routes_preserved"], false);
    assert_eq!(result["items_reserved"], false);
    assert_eq!(
        result["model_feasibility_scope"],
        "initial_observed_candidate_graph"
    );
    Ok(())
}

#[test]
fn delivery_sequence_safe_existing_order_preserves_artifacts_and_original_dependency_identity()
-> Result<()> {
    let (state, input) = corridor(&[])?;
    let context = context(&state)?;
    let reordered = execute(&state, &context, &opted(input.clone()))?;
    let mut safe = input;
    // Input order is far, near; make the caller's near placement explicitly last.
    safe["query"]["slots"][1]["after"] = json!(["b_far"]);
    let original = execute(&state, &context, &safe)?;
    let result = execute(&state, &context, &opted(safe))?;
    for field in [
        "request",
        "request_digest",
        "plan",
        "plan_digest",
        "assignments",
        "total_route_steps",
    ] {
        assert_eq!(result[field], original[field], "{field}");
    }
    assert_eq!(result["delivery_sequence"]["status"], "preserved");
    assert_eq!(result["delivery_sequence"]["reverse_route_probes"], 0);
    assert_eq!(
        exact_handoff(&result)?.canonical_bytes(),
        exact_handoff(&original)?.canonical_bytes()
    );
    // Same effective plan, distinct original dependency request and decision.
    assert_eq!(reordered["request_digest"], result["request_digest"]);
    assert_eq!(reordered["plan_digest"], result["plan_digest"]);
    assert_ne!(
        reordered["delivery_sequence"]["original_request_digest"],
        result["delivery_sequence"]["original_request_digest"]
    );
    assert_ne!(
        reordered["delivery_sequence"]["witness_digest"],
        result["delivery_sequence"]["witness_digest"]
    );
    assert_ne!(reordered["analysis_digest"], result["analysis_digest"]);
    Ok(())
}

#[test]
fn delivery_sequence_dependency_blockage_retains_diagnostics_but_no_executable_artifact()
-> Result<()> {
    let (state, input) = corridor(&["a_near"])?;
    let context = context(&state)?;
    let original = execute(&state, &context, &input)?;
    let result = execute(&state, &context, &opted(input))?;
    let sequence = &result["delivery_sequence"];
    assert_eq!(result["status"], "delivery_order_blocked");
    assert_eq!(result["model_feasible"], true);
    assert_eq!(
        result["model_feasibility_scope"],
        "initial_observed_candidate_graph"
    );
    assert_eq!(result["summary"]["maximum_assignable"], 2);
    assert_eq!(result["assignments"], original["assignments"]);
    assert_eq!(result["total_route_steps"], original["total_route_steps"]);
    assert_eq!(result["request"], original["request"]);
    assert_eq!(sequence["original_plan_digest"], original["plan_digest"]);
    assert_eq!(sequence["status"], "blocked");
    assert_eq!(sequence["candidate_model_sequence_proven"], false);
    assert_eq!(sequence["alternative_item_assignments_searched"], false);
    assert_eq!(
        sequence["blockage"]["remaining_slots"],
        json!(["a_near", "b_far"])
    );
    assert_eq!(
        sequence["blockage"]["infeasible_final_steps"],
        json!(["b_far"])
    );
    assert_eq!(sequence["order"], json!([]));
    assert_eq!(sequence["routes"], json!([]));
    assert!(sequence["total_delivery_route_steps"].is_null());
    assert!(result["plan"].is_null());
    assert!(result["plan_digest"].is_null());
    assert!(result["shortage"].is_null());
    assert!(FurniturePlan::decode(result["plan"].to_string().as_bytes()).is_err());
    Ok(())
}

#[test]
fn delivery_sequence_matches_the_actual_lexically_first_ready_batch_order() -> Result<()> {
    let state = state(observation(
        vec![
            item(100, "BED", [9, 10, 0], 1),
            item(101, "BED", [10, 10, 0], 1),
            item(102, "BED", [11, 10, 0], 1),
        ],
        map(),
        "region1",
        3,
        "Urist",
    )?)?;
    let mut a = slot("a", "bed", [9, 10, 0]);
    a["after"] = json!(["b"]);
    let input = opted(request(vec![
        a,
        slot("b", "bed", [10, 10, 0]),
        slot("c", "bed", [11, 10, 0]),
    ]));
    let result = execute(&state, &context(&state)?, &input)?;
    assert_eq!(result["delivery_sequence"]["status"], "preserved");
    assert_eq!(
        result["delivery_sequence"]["original_order"],
        json!(["b", "a", "c"])
    );
    assert_eq!(order(&exact_handoff(&result)?), vec!["b", "a", "c"]);
    Ok(())
}

#[test]
fn delivery_sequence_rechecks_postplacement_route_lengths_without_relabeling_the_initial_objective()
-> Result<()> {
    let terrain = MapRegion {
        region: Region {
            origin: [8, 8, 0],
            size: [3, 3, 1],
        },
        cells: vec![floor(); 9],
    };
    let state = state(observation(
        vec![
            item(100, "BED", [8, 9, 0], 1),
            item(101, "BED", [8, 9, 0], 2),
        ],
        terrain,
        "region1",
        3,
        "Urist",
    )?)?;
    let mut a = slot("a", "bed", [9, 9, 0]);
    a["material"] = json!([0, 1]);
    let mut b = slot("b", "bed", [10, 9, 0]);
    b["material"] = json!([0, 2]);
    let mut input = opted(request(vec![a, b]));
    input["query"]["max_route_steps"] = json!(4);
    let roomy = execute(&state, &context(&state)?, &input)?;
    assert_eq!(roomy["delivery_sequence"]["status"], "preserved");
    assert_eq!(roomy["total_route_steps"], 3);
    assert_eq!(roomy["delivery_sequence"]["total_delivery_route_steps"], 5);
    assert_eq!(roomy["delivery_sequence"]["routes"][1]["route_steps"], 4);
    input["query"]["max_route_steps"] = json!(3);
    let limited = execute(&state, &context(&state)?, &input)?;
    assert_eq!(limited["delivery_sequence"]["status"], "reordered");
    assert_eq!(limited["total_route_steps"], 3);
    assert_eq!(
        limited["delivery_sequence"]["total_delivery_route_steps"],
        3
    );
    assert_eq!(order(&exact_handoff(&limited)?), vec!["b", "a"]);
    assert_eq!(limited["objective"], roomy["objective"]);
    Ok(())
}

#[test]
fn delivery_sequence_shortage_and_unknown_targets_remain_distinct_unattempted_outcomes()
-> Result<()> {
    for hidden in [false, true] {
        let mut terrain = map();
        if hidden {
            set_cell(&mut terrain, [10, 10, 0], Cell::Hidden)?;
        }
        let state = state(observation(Vec::new(), terrain, "region1", 3, "Urist")?)?;
        let input = request(vec![slot("bed", "bed", [10, 10, 0])]);
        let original = execute(&state, &context(&state)?, &input)?;
        let result = execute(&state, &context(&state)?, &opted(input))?;
        for field in [
            "status",
            "model_feasible",
            "summary",
            "shortage",
            "unestablished_targets",
            "plan",
            "plan_digest",
        ] {
            assert_eq!(result[field], original[field], "{field}");
        }
        assert_eq!(result["delivery_sequence"]["status"], "not_attempted");
        assert_eq!(
            result["delivery_sequence"]["not_attempted_reason"],
            original["status"]
        );
        assert_eq!(
            result["delivery_sequence"]["candidate_model_sequence_proven"],
            false
        );
        assert_eq!(result["delivery_sequence"]["route_probes"], 0);
        assert_eq!(result["delivery_sequence"]["routes"], json!([]));
        assert_ne!(result["analysis_digest"], original["analysis_digest"]);
    }
    Ok(())
}

#[test]
fn delivery_sequence_bool_is_closed_and_schema_default_does_not_admit_null() -> Result<()> {
    let (state, input) = corridor(&[])?;
    for value in [Value::Null, json!(1), json!("true"), json!([]), json!({})] {
        let mut invalid = input.clone();
        invalid["query"]["sequence_deliveries"] = value;
        assert!(
            matches!(execute(&state, &context(&state)?, &invalid), Err(error) if error.code == ErrorCode::InvalidRequest)
        );
    }
    let schema: Value = serde_json::from_str(include_str!(
        "../../../schemas/mcp_spatial_furniture_allocation_v1.json"
    ))
    .map_err(|_| invariant("route schema invalid"))?;
    assert_eq!(
        schema["properties"]["sequence_deliveries"]["type"],
        "boolean"
    );
    assert_eq!(
        schema["properties"]["sequence_deliveries"]["default"],
        false
    );
    assert_eq!(schema["additionalProperties"], false);
    Ok(())
}

#[test]
fn delivery_sequence_full_witness_binds_source_and_effective_budgets_with_stable_input_normalization()
-> Result<()> {
    let (state, input) = corridor(&[])?;
    let mut input = opted(input);
    let original = execute(&state, &context(&state)?, &input)?;
    input["query"]["slots"]
        .as_array_mut()
        .ok_or_else(|| invariant("test slots missing"))?
        .reverse();
    assert_eq!(original, execute(&state, &context(&state)?, &input)?);
    input["query"]["maximum_work"] = json!(9_000_000);
    let limit = execute(&state, &context(&state)?, &input)?;
    assert_eq!(original["plan_digest"], limit["plan_digest"]);
    assert_ne!(original["analysis_digest"], limit["analysis_digest"]);
    let observed = state
        .observation_full()
        .ok_or_else(|| invariant("test observation missing"))?;
    let changed = super::state(observation(
        observed.spatial().operations().items.clone(),
        observed.spatial().terrain().map.clone(),
        "region1",
        3,
        "Domas",
    )?)?;
    let changed = execute(&changed, &context(&changed)?, &input)?;
    assert_eq!(limit["plan_digest"], changed["plan_digest"]);
    assert_eq!(limit["request_digest"], changed["request_digest"]);
    assert_ne!(limit["source_digest"], changed["source_digest"]);
    assert_ne!(
        limit["delivery_sequence"]["routes"][0]["path_witness"],
        changed["delivery_sequence"]["routes"][0]["path_witness"]
    );
    assert_ne!(
        limit["delivery_sequence"]["witness_digest"],
        changed["delivery_sequence"]["witness_digest"]
    );
    assert_ne!(limit["analysis_digest"], changed["analysis_digest"]);
    Ok(())
}

#[test]
fn delivery_sequence_shares_allocation_work_and_admits_only_complete_response_evidence()
-> Result<()> {
    let (state, input) = corridor(&[])?;
    let context = context(&state)?;
    let original = execute(&state, &context, &input)?;
    let mut input = opted(input);
    let complete = execute(&state, &context, &input)?;
    let required = complete["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("test work missing"))?;
    let original_work = original["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("test original work missing"))?;
    assert!(required > original_work);
    assert_eq!(
        complete["delivery_sequence"]["initial_allocation_work_units"],
        original_work
    );
    assert_eq!(complete["delivery_sequence"]["work_units"], required);
    let bytes = complete.to_string().len() as u64;
    assert_eq!(
        execute_with_output_budget(&state, &context, &input, bytes)?,
        complete
    );
    assert!(
        matches!(execute_with_output_budget(&state, &context, &input, bytes-1), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    assert!(
        matches!(execute_with_output_budget(&state, &context, &input, original.to_string().len() as u64),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    for maximum in [original_work, required - 1] {
        input["query"]["maximum_work"] = json!(maximum);
        assert!(
            matches!(execute(&state, &context, &input), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
    }
    input["query"]["maximum_work"] = json!(required);
    assert_eq!(
        execute(&state, &context, &input)?["delivery_sequence"]["status"],
        "reordered"
    );
    Ok(())
}

#[test]
fn delivery_sequence_retains_all_thirty_two_original_steps_and_prefix_routes() -> Result<()> {
    let terrain = MapRegion {
        region: Region {
            origin: [8, 10, 0],
            size: [33, 1, 1],
        },
        cells: vec![floor(); 33],
    };
    let items = (0..32)
        .map(|index| item(100 + index, "BED", [8, 10, 0], 1))
        .collect();
    let slots = (0..32)
        .map(|index| slot(&format!("slot{index:02}"), "bed", [9 + index, 10, 0]))
        .collect();
    let state = state(observation(items, terrain, "region1", 3, "Urist")?)?;
    let result = execute(&state, &context(&state)?, &opted(request(slots)))?;
    let expected = (0..32)
        .rev()
        .map(|index| format!("slot{index:02}"))
        .collect::<Vec<_>>();
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["delivery_sequence"]["status"], "reordered");
    assert_eq!(result["assignments"].as_array().map(Vec::len), Some(32));
    assert_eq!(
        result["delivery_sequence"]["routes"]
            .as_array()
            .map(Vec::len),
        Some(32)
    );
    assert_eq!(result["delivery_sequence"]["order"], json!(expected));
    assert_eq!(order(&exact_handoff(&result)?), expected);
    assert_eq!(
        result["delivery_sequence"]["routes"][31]["blocked_target_count"],
        31
    );
    assert_eq!(result["truncated"], false);
    assert!(result["continuation"].is_null());
    Ok(())
}
