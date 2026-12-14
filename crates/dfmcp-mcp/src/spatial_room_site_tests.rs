//! Whole-room site selection over a finite, deterministic origin domain.
use super::*;

fn one_bed() -> Result<Fixture> {
    fixture(
        Recipe::Dormitory {
            bed_count: 1,
            columns: 1,
        },
        json!({"kind":"dormitory","bed_count":1,"columns":1}),
    )
}
fn with_grid(f: &Fixture, grid: Value) -> Value {
    let mut input = f.input.clone();
    input["query"]["room_layout"]["origin_grid"] = grid;
    input
}
fn attempts(result: &Value) -> Result<&Vec<Value>> {
    result["site_search"]["attempts"]
        .as_array()
        .ok_or_else(|| invariant("site attempts absent"))
}
fn assert_same_artifacts(a: &Value, b: &Value) {
    for field in [
        "plan",
        "plan_digest",
        "request",
        "request_digest",
        "room_request",
        "assignments",
    ] {
        assert_eq!(a[field], b[field], "site changed artifact {field}");
    }
}

#[test]
fn search_selects_the_first_complete_x_fastest_origin_and_freezes_its_room() -> Result<()> {
    let mut f = one_bed()?;
    assert!(f.room.terrain().floors().contains(&[12, 13, 0]));
    set_cell(&mut f.terrain, [12, 13, 0], wall())?;
    let source = f.published()?;
    let c = context(&source)?;
    let input = with_grid(&f, json!([2, 2]));
    let result = execute(&source, &c, &input)?;
    let search = &result["site_search"];
    assert_eq!(result["status"], "allocated");
    assert_eq!(
        search["policy"],
        "first-established-complete-room-x-fastest/1"
    );
    assert_eq!(search["candidate_count"], 4);
    assert_eq!(search["candidates_tested"], 2);
    assert_eq!(search["entire_domain_evaluated"], false);
    assert_eq!(search["selected_origin"], json!([13, 12, 0]));
    assert_eq!(search["status"], "selected");
    assert_eq!(search["native_site_impossibility_proven"], false);
    assert_eq!(search["selected_site_frozen_in_handoff"], true);
    assert_eq!(search["recovery_reruns_search"], false);
    let rows = attempts(&result)?;
    assert_eq!(rows[0]["origin"], json!([12, 12, 0]));
    assert_eq!(rows[0]["status"], "room_terrain_mismatch");
    assert_eq!(rows[0]["terrain_status"], "mismatch");
    assert_eq!(rows[0]["handoff_available"], false);
    assert_eq!(rows[1]["origin"], json!([13, 12, 0]));
    assert_eq!(rows[1]["handoff_available"], true);
    assert_eq!(result["room_layout"]["origin"], json!([13, 12, 0]));
    let room = retained_room(&result)?;
    assert_eq!(room.entrance(), Some([13, 12, 0]));
    assert!(!room.terrain().floors().contains(&[12, 13, 0]));
    assert_eq!(room.furniture().request().slots.len(), 1);
    assert_eq!(room.furniture().request().slots[0].target, [14, 13, 0]);
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    Handoff::validate_fixed_plan(room.furniture(), &plan)?;
    let mut fixed = f.input.clone();
    fixed["query"]["room_layout"]["origin"] = json!([13, 12, 0]);
    let selected = execute(&source, &c, &fixed)?;
    assert_same_artifacts(&result, &selected);
    assert_eq!(result["anchor"], selected["anchor"]);
    assert_eq!(result["source_digest"], selected["source_digest"]);
    assert_eq!(
        result["room_preflight"]["map_digest"],
        selected["room_preflight"]["map_digest"]
    );
    assert_ne!(result["analysis_digest"], selected["analysis_digest"]);
    let repeated = execute(&source, &c, &input)?;
    assert_eq!(result["analysis_digest"], repeated["analysis_digest"]);
    assert_eq!(result["site_search"], repeated["site_search"]);
    Ok(())
}

#[test]
fn unknown_first_sites_remain_unknown_while_a_later_complete_site_can_be_selected() -> Result<()> {
    for cell in [Cell::Hidden, Cell::Unallocated] {
        let mut f = one_bed()?;
        set_cell(&mut f.terrain, [12, 13, 0], cell)?;
        let source = f.published()?;
        let input = with_grid(&f, json!([2, 2]));
        let result = execute(&source, &context(&source)?, &input)?;
        assert_eq!(result["status"], "allocated");
        assert_eq!(result["site_search"]["selected_origin"], json!([13, 12, 0]));
        assert_eq!(result["site_search"]["candidates_tested"], 2);
        let rows = attempts(&result)?;
        assert_eq!(rows[0]["status"], "room_terrain_unknown");
        assert_eq!(rows[0]["terrain_status"], "unknown");
        assert_eq!(rows[0]["handoff_available"], false);
        assert_eq!(rows[1]["handoff_available"], true);
        assert_eq!(result["room_preflight"]["terrain_matched"], true);
        assert_eq!(
            result["site_search"]["native_site_impossibility_proven"],
            false
        );
    }
    Ok(())
}

#[test]
fn exhausted_finite_domain_retains_each_shortage_without_partial_handoff_or_impossibility()
-> Result<()> {
    let mut f = one_bed()?;
    f.items.clear();
    let source = f.published()?;
    let input = with_grid(&f, json!([2, 1]));
    let result = execute(&source, &context(&source)?, &input)?;
    assert_eq!(result["status"], "room_site_unestablished");
    assert_eq!(result["site_search"]["status"], "unestablished");
    assert_eq!(result["site_search"]["candidate_count"], 2);
    assert_eq!(result["site_search"]["candidates_tested"], 2);
    assert_eq!(result["site_search"]["entire_domain_evaluated"], true);
    assert!(result["site_search"]["selected_origin"].is_null());
    assert_eq!(
        result["site_search"]["native_site_impossibility_proven"],
        false
    );
    assert_eq!(
        result["site_search"]["selected_site_frozen_in_handoff"],
        false
    );
    assert_eq!(result["site_search"]["recovery_reruns_search"], false);
    assert_eq!(result["room_layout"]["origin"], json!([13, 12, 0]));
    assert_eq!(result["shortage"]["missing"], 1);
    for row in attempts(&result)? {
        assert_eq!(row["status"], "shortage");
        assert_eq!(row["terrain_status"], "matched");
        assert_eq!(row["handoff_available"], false);
    }
    no_handoff(&result);
    Ok(())
}

#[test]
fn all_attempts_share_exact_work_and_the_final_combined_output_allowance() -> Result<()> {
    let mut f = one_bed()?;
    set_cell(&mut f.terrain, [12, 13, 0], wall())?;
    let source = f.published()?;
    let c = context(&source)?;
    let input = with_grid(&f, json!([2, 2]));
    let result = execute(&source, &c, &input)?;
    let used = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("site work absent"))?;
    let sum = attempts(&result)?.iter().try_fold(0u64, |sum, row| {
        row["work_units"]
            .as_u64()
            .map(|n| sum + n)
            .ok_or_else(|| invariant("candidate work absent"))
    })?;
    assert_eq!(used, sum + 5);
    assert_eq!(result["site_search"]["work_units"], used);
    for maximum in [0, 5, used - 1] {
        let mut limited = input.clone();
        limited["query"]["maximum_work"] = json!(maximum);
        assert!(matches!(execute(&source, &c, &limited),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    }
    let mut exact_input = input.clone();
    exact_input["query"]["maximum_work"] = json!(used);
    let exact = execute(&source, &c, &exact_input)?;
    assert_eq!(exact["work_units"], used);
    assert_same_artifacts(&exact, &result);
    let bytes = serde_json::to_vec(&result)
        .map_err(|_| invariant("site result encoding"))?
        .len() as u64;
    let fits = execute_with_output_budget(&source, &c, &input, bytes)?;
    assert_eq!(fits["analysis_digest"], result["analysis_digest"]);
    assert_eq!(fits["site_search"], result["site_search"]);
    assert!(
        matches!(execute_with_output_budget(&source, &c, &input, bytes - 1),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn invalid_grids_and_whole_translated_hulls_outside_the_world_are_refused() -> Result<()> {
    let f = one_bed()?;
    let source = f.published()?;
    let c = context(&source)?;
    for grid in [
        Value::Null,
        json!([]),
        json!([1]),
        json!([1, 1, 1]),
        json!([0, 1]),
        json!([1, 0]),
        json!([5, 4]),
        json!([u32::MAX, 2]),
        json!([-1, 1]),
        json!([1.5, 1]),
        json!([true, 1]),
        json!({"x":1,"y":1}),
    ] {
        let input = with_grid(&f, grid);
        assert!(
            execute(&source, &c, &input).is_err(),
            "accepted invalid origin grid"
        );
    }
    let mut edge = one_bed()?;
    edge.input["query"]["room_layout"]["origin"] = json!([126, 12, 0]);
    edge.terrain = MapRegion {
        region: Region {
            origin: [124, 10, 0],
            size: [4, 6, 1],
        },
        cells: vec![floor(); 24],
    };
    edge.items[0].raw_position = MapCoord::new(124, 12, 0);
    let source = edge.published()?;
    let c = context(&source)?;
    assert_eq!(execute(&source, &c, &edge.input)?["status"], "allocated");
    let invalid_domain = with_grid(&edge, json!([2, 1]));
    assert!(matches!(execute(&source, &c, &invalid_domain),
        Err(error) if error.code == ErrorCode::InvalidRequest));
    Ok(())
}

#[test]
fn singleton_site_domain_preserves_exact_artifacts_and_source_but_binds_search_identity()
-> Result<()> {
    let f = one_bed()?;
    let source = f.published()?;
    let c = context(&source)?;
    let fixed = execute(&source, &c, &f.input)?;
    let result = execute(&source, &c, &with_grid(&f, json!([1, 1])))?;
    assert_same_artifacts(&result, &fixed);
    assert_eq!(result["anchor"], fixed["anchor"]);
    assert_eq!(result["source_digest"], fixed["source_digest"]);
    assert_eq!(
        result["room_preflight"]["map_digest"],
        fixed["room_preflight"]["map_digest"]
    );
    assert_eq!(result["site_search"]["candidate_count"], 1);
    assert_eq!(result["site_search"]["candidates_tested"], 1);
    assert_eq!(result["site_search"]["entire_domain_evaluated"], true);
    assert_eq!(result["site_search"]["selected_origin"], json!([12, 12, 0]));
    assert_ne!(result["analysis_digest"], fixed["analysis_digest"]);
    assert_eq!(
        result["work_units"].as_u64(),
        fixed["work_units"].as_u64().map(|n| n + 2)
    );
    Ok(())
}

#[test]
fn site_search_propagates_control_source_and_authority_errors_without_site_diagnoses() -> Result<()>
{
    let f = one_bed()?;
    let source = f.published()?;
    let c = context(&source)?;
    let original = source
        .snapshot()
        .ok_or_else(|| invariant("site snapshot absent"))?
        .anchor();
    let input = with_grid(&f, json!([2, 2]));
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(matches!(execute(&source, &denied, &input),
        Err(error) if error.code == ErrorCode::CapabilityDenied));
    let mut cancelled = c.clone();
    cancelled.cancellation_requested = true;
    assert!(matches!(execute(&source, &cancelled, &input),
        Err(error) if error.code == ErrorCode::CancellationRequested));
    let mut limited = c.clone();
    limited.budget.max_bytes = 128;
    assert!(matches!(execute(&source, &limited, &input),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    let mut stale = input.clone();
    stale["expected_anchor"] = json!({});
    assert!(matches!(execute(&source, &c, &stale),
        Err(error) if error.code == ErrorCode::StaleAnchor));
    stale["expected_anchor"] = anchor_json(c.anchor);
    let good = execute(&source, &c, &stale)?;
    assert_eq!(good["anchor"], anchor_json(c.anchor));
    assert_eq!(
        source
            .snapshot()
            .ok_or_else(|| invariant("site snapshot absent"))?
            .anchor(),
        original
    );
    Ok(())
}
