//! Route a retained room without changing its original terrain or constraints.
use super::*;
use crate::room_construction_request;

fn retained_input(original: &RoomIntent) -> Result<Value> {
    Ok(json!({"schema":"dfmcp.query/1","query":{
        "kind":"furniture_route_allocation",
        "world_folder":original.furniture().folder(),
        "site":original.furniture().site(),
        "sequence_deliveries":true,
        "room_request":room_construction_request::request(original)?.to_string()
    }}))
}

fn assert_original(result: &Value, original: &RoomIntent) -> Result<()> {
    let retained = FurnitureRequest::decode(result["request"].to_string().as_bytes())?;
    assert_eq!(
        retained.canonical_bytes(),
        original.furniture().canonical_bytes()
    );
    assert_eq!(
        result["request_digest"],
        original.furniture().digest().to_string()
    );
    assert_eq!(
        result["room_preflight"]["room_intent_digest"],
        original.digest().to_string()
    );
    let evidence = &result["room_original"];
    assert_eq!(evidence["schema"], "dfmcp.room-original-route/1");
    assert_eq!(
        evidence["room_intent_digest"],
        original.digest().to_string()
    );
    assert_eq!(
        evidence["furniture_request_digest"],
        original.furniture().digest().to_string()
    );
    assert_eq!(evidence["original_preserved"], true);
    assert_eq!(evidence["native_infeasibility_proven"], false);
    assert_eq!(result["room_preflight"]["room_completion_proven"], false);
    for field in [
        "mutation_authority",
        "commit_compatible",
        "items_reserved",
        "placement_eligibility_proven",
        "native_pathfinding_proven",
        "game_effect_performed",
        "production_admitted",
    ] {
        assert_eq!(result[field], false, "{field}");
    }
    Ok(())
}

fn assert_available(result: &Value, original: &RoomIntent) -> Result<FurniturePlan> {
    assert_original(result, original)?;
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["room_original"]["handoff_available"], true);
    assert_eq!(
        result["room_original"]["candidate_dependencies_match_original"],
        true
    );
    assert_eq!(result["room_preflight"]["handoff_available"], true);
    let exported = room_construction_request::parse(&result["room_request"].to_string())?;
    assert_eq!(exported.canonical_bytes(), original.canonical_bytes());
    assert_eq!(RoomIntent::decode(exported.canonical_bytes())?, *original);
    let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
    assert_eq!(result["plan_digest"], plan.digest().to_string());
    Handoff::validate_fixed_plan(original.furniture(), &plan)?;
    assert_eq!(
        result["room_original"]["candidate_request_digest"],
        result["request_digest"]
    );
    assert_eq!(
        result["room_original"]["candidate_plan_digest"],
        result["plan_digest"]
    );
    Ok(plan)
}

fn assert_unavailable(result: &Value, original: &RoomIntent) -> Result<()> {
    assert_original(result, original)?;
    assert!(result["plan"].is_null());
    assert!(result["plan_digest"].is_null());
    assert!(result["room_request"].is_null());
    assert_eq!(result["room_preflight"]["handoff_available"], false);
    assert_eq!(result["room_original"]["handoff_available"], false);
    if let Some(access) = result["room_preflight"].get("access") {
        assert_eq!(access["retained_in_room_request"], false);
    }
    Ok(())
}

fn constrained(access: bool) -> Result<(RoomIntent, MapRegion, Vec<LiveItem>)> {
    let mut terrain = map();
    set_cell(&mut terrain, [9, 9, 0], wall())?;
    let floors = (9..=11)
        .flat_map(|y| (9..=11).map(move |x| [x, y, 0]))
        .filter(|position| *position != [9, 9, 0])
        .collect::<Vec<_>>();
    let mut raw = json!({
        "schema":"dfmcp.room-construction-request/1",
        "terrain":{"region":{"origin":[9,9,0],"size":[3,3,1]},
            "floors":floors,"walls":[[9,9,0]]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":[{"name":"bed","kind":"bed","target":[10,10,0],
                "material":[0,1],"subtype":-1,"max_distance":3,"after":[]}],
            "excluded_items":[999,100]}
    });
    if access {
        raw["schema"] = json!("dfmcp.room-construction-request/2");
        raw["entrance"] = json!([9, 10, 0]);
    }
    let room = room_construction_request::parse(&raw.to_string())?;
    let mut wrong_subtype = item(102, "BED", [11, 10, 0], 1);
    wrong_subtype.subtype = 3;
    let items = vec![
        item(100, "BED", [10, 10, 0], 1),
        item(101, "BED", [10, 11, 0], 2),
        wrong_subtype,
        item(103, "BED", [15, 15, 0], 1),
        item(104, "BED", [12, 10, 0], 1),
        item(105, "CHAIR", [10, 11, 0], 1),
    ];
    Ok((room, terrain, items))
}

fn corridor_original(input: &Value, entrance: bool) -> Result<RoomIntent> {
    let mut raw = json!({
        "schema":"dfmcp.room-construction-request/1",
        "terrain":{"region":{"origin":[8,10,0],"size":[4,1,1]},
            "floors":[[8,10,0],[9,10,0],[10,10,0],[11,10,0]],"walls":[]},
        "furniture":{"schema":"dfmcp.furniture-request/1",
            "world_folder":input["query"]["world_folder"],"site":input["query"]["site"],
            "slots":input["query"]["slots"],"excluded_items":input["query"]["excluded_items"]}
    });
    if entrance {
        raw["schema"] = json!("dfmcp.room-construction-request/2");
        raw["entrance"] = json!([8, 10, 0]);
    }
    room_construction_request::parse(&raw.to_string())
}

#[test]
fn retained_v1_and_v2_export_exact_originals_and_preserve_every_furniture_constraint() -> Result<()>
{
    let mut identities = Vec::new();
    let mut plans = Vec::new();
    for access in [false, true] {
        let (original, terrain, items) = constrained(access)?;
        let source = state(observation(items, terrain, "region1", 3, "Urist")?)?;
        let c = context(&source)?;
        let input = retained_input(&original)?;
        let result = execute(&source, &c, &input)?;
        let plan = assert_available(&result, &original)?;
        assert_eq!(
            plan.ordered_steps()
                .map(|step| step.selection.item_id())
                .collect::<Vec<_>>(),
            vec![104]
        );
        assert_eq!(result["request"]["excluded_items"], json!([100, 999]));
        assert_eq!(result["request"]["slots"][0]["material"], json!([0, 1]));
        assert_eq!(result["request"]["slots"][0]["subtype"], -1);
        assert_eq!(result["request"]["slots"][0]["max_distance"], 3);
        assert_eq!(result["delivery_sequence"]["status"], "preserved");
        assert_eq!(result["room_request"].get("entrance").is_some(), access);
        assert_eq!(result["room_preflight"].get("access").is_some(), access);
        if access {
            assert_eq!(result["room_preflight"]["access"]["all_reachable"], true);
            assert_eq!(
                result["room_preflight"]["access"]["retained_in_room_request"],
                true
            );
        }
        let mut normalized = room_construction_request::request(&original)?;
        normalized["terrain"]["floors"]
            .as_array_mut()
            .ok_or_else(|| invariant("fixture floors absent"))?
            .reverse();
        normalized["furniture"]["excluded_items"] = json!([999, 100]);
        let mut alternate = input;
        alternate["query"]["room_request"] = json!(
            serde_json::to_string_pretty(&normalized)
                .map_err(|_| invariant("fixture original JSON"))?
        );
        assert_eq!(execute(&source, &c, &alternate)?, result);
        identities.push(result["room_original"]["room_intent_digest"].clone());
        plans.push(result["plan"].clone());
    }
    assert_ne!(identities[0], identities[1]);
    assert_eq!(plans[0], plans[1]);
    Ok(())
}

#[test]
fn recipe_excavation_original_routes_after_fresh_complete_terrain_and_furniture_arrive()
-> Result<()> {
    let compiled = room_layout::compile_with_check(
        &room_layout::Request {
            world_folder: "region1".into(),
            site: 2,
            origin: [12, 12, 2],
            recipe: Recipe::BedroomCluster {
                rooms: 2,
                room_size: [3, 3],
            },
            constraints: Constraints::default(),
            excluded_items: vec![],
        },
        room_layout::MAX_WORK,
        &mut || Ok(()),
    )?;
    let original = compiled.into_room();
    let bounds = original.terrain().region();
    let region = Region {
        origin: [bounds.origin[0] - 1, bounds.origin[1] - 1, 1],
        size: [bounds.size[0] + 2, bounds.size[1] + 2, 3],
    };
    let mut terrain = MapRegion {
        region,
        cells: vec![
            floor();
            region
                .volume()
                .map_err(|_| invariant("fixture capture volume"))?
        ],
    };
    for &position in original.terrain().walls() {
        set_cell(&mut terrain, position, wall())?;
    }
    for slot in &original.furniture().request().slots {
        set_cell(&mut terrain, slot.target, wall())?;
    }
    let before = state(observation(vec![], terrain.clone(), "region1", 3, "Urist")?)?;
    let mut c = context(&before)?;
    let inherited_source_bytes = c.budget.max_bytes;
    // The complete three-level dig halo retains more facts than the ordinary
    // one-level route fixtures. Negotiate its source allowance independently
    // while preserving the existing output-token and other limits.
    c.budget.max_bytes = 8 * 1024 * 1024;
    let recipe = json!({"schema":"dfmcp.query/1","query":{
        "kind":"room_excavation","world_folder":"region1","site":2,
        "room_layout":{"origin":[12,12,2],
            "template":{"kind":"bedroom_cluster","rooms":2,"room_size":[3,3]}}
    }});
    let survey = crate::live_spatial_server::room_query_for_test(&before, &c, &recipe)?;
    assert_eq!(survey["status"], "excavation_proposed");
    assert_eq!(survey["residual"]["target_count"], 2);
    let retained = survey["dig_request"]["room_request"]
        .as_str()
        .ok_or_else(|| invariant("complete excavation original absent"))?;
    assert_eq!(
        room_construction_request::parse(retained)?.canonical_bytes(),
        original.canonical_bytes()
    );
    let mut route = retained_input(&original)?;
    route["query"]["room_request"] = json!(retained);
    let mut narrow = c.clone();
    narrow.budget.max_bytes = inherited_source_bytes;
    assert!(matches!(execute(&before, &narrow, &route),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    let unavailable = execute(&before, &c, &route)?;
    let before_bytes = unavailable["source_bytes"]
        .as_u64()
        .ok_or_else(|| invariant("complete before-source charge absent"))?;
    assert!(before_bytes > inherited_source_bytes);
    assert!(before_bytes <= c.budget.max_bytes);
    assert_unavailable(&unavailable, &original)?;
    assert_eq!(unavailable["status"], "target_unestablished");
    let entrance = original
        .entrance()
        .ok_or_else(|| invariant("compiled entrance absent"))?;
    let mut items = Vec::new();
    for (index, slot) in original.furniture().request().slots.iter().enumerate() {
        set_cell(&mut terrain, slot.target, floor())?;
        items.push(item(
            100 + index as u32,
            slot.kind.native_key(),
            entrance.map(|coordinate| coordinate as i32),
            1,
        ));
    }
    let after = state(observation(items, terrain, "region1", 4, "Urist")?)?;
    let mut fresh = context(&after)?;
    fresh.budget.max_bytes = 8 * 1024 * 1024;
    let result = execute(&after, &fresh, &route)?;
    let after_bytes = result["source_bytes"]
        .as_u64()
        .ok_or_else(|| invariant("complete after-source charge absent"))?;
    assert!(after_bytes > inherited_source_bytes);
    assert!(after_bytes <= fresh.budget.max_bytes);
    let plan = assert_available(&result, &original)?;
    assert_eq!(plan.ordered_steps().count(), 2);
    assert_eq!(result["delivery_sequence"]["status"], "preserved");
    assert_ne!(result["source_digest"], survey["source_digest"]);
    assert_ne!(result["anchor"], survey["anchor"]);
    assert_eq!(
        result["room_original"]["room_intent_digest"],
        survey["room_intent_digest"]
    );
    assert_eq!(result["request"]["slots"][0]["after"], json!([]));
    assert_eq!(result["request"]["slots"][1]["after"], json!([]));
    Ok(())
}

#[test]
fn reordered_delivery_keeps_original_dependencies_and_withholds_both_handoff_artifacts()
-> Result<()> {
    let (source, basic) = sequence::corridor(&[])?;
    let c = context(&source)?;
    let original = corridor_original(&basic, false)?;
    for optimize in [false, true] {
        let mut ordinary = basic.clone();
        ordinary["query"]["sequence_deliveries"] = json!(true);
        ordinary["query"]["room_terrain"] =
            room_construction_request::request(&original)?["terrain"].clone();
        let mut retained = retained_input(&original)?;
        if optimize {
            for request in [&mut ordinary, &mut retained] {
                request["query"]["minimize_delivery_cost"] = json!(true);
                request["query"]["require_optimal_delivery"] = json!(true);
                request["query"]["delivery_search_nodes"] = json!(128);
            }
        }
        let candidate = execute(&source, &c, &ordinary)?;
        assert_eq!(candidate["status"], "allocated");
        assert_eq!(
            candidate["delivery_sequence"]["order"],
            json!(["b_far", "a_near"])
        );
        let result = execute(&source, &c, &retained)?;
        assert_eq!(result["status"], "room_original_dependency_conflict");
        assert_unavailable(&result, &original)?;
        assert_eq!(
            result["room_original"]["candidate_dependencies_match_original"],
            false
        );
        assert_eq!(
            result["room_original"]["candidate_request_digest"],
            candidate["request_digest"]
        );
        assert_eq!(
            result["room_original"]["candidate_plan_digest"],
            candidate["plan_digest"]
        );
        assert_eq!(result["delivery_sequence"], candidate["delivery_sequence"]);
        assert_eq!(
            result["delivery_optimization"],
            candidate["delivery_optimization"]
        );
        assert_ne!(result["request_digest"], candidate["request_digest"]);
        assert_ne!(result["analysis_digest"], candidate["analysis_digest"]);
        assert_eq!(result["request"]["slots"][0]["after"], json!([]));
        assert_eq!(result["request"]["slots"][1]["after"], json!([]));
        assert_eq!(candidate["request"]["slots"][0]["after"], json!(["b_far"]));
        assert_eq!(result["room_preflight"]["terrain_matched"], true);
        assert_eq!(result["room_preflight"]["handoff_available"], false);
    }
    Ok(())
}

#[test]
fn original_delivery_dependencies_can_succeed_while_finished_room_access_still_fails() -> Result<()>
{
    let (source, mut basic) = sequence::corridor(&[])?;
    let c = context(&source)?;
    let slots = basic["query"]["slots"]
        .as_array_mut()
        .ok_or_else(|| invariant("corridor slots absent"))?;
    slots
        .iter_mut()
        .find(|slot| slot["name"] == "a_near")
        .ok_or_else(|| invariant("near slot absent"))?["after"] = json!(["b_far"]);
    let original = corridor_original(&basic, false)?;
    let result = execute(&source, &c, &retained_input(&original)?)?;
    let plan = assert_available(&result, &original)?;
    assert_eq!(
        plan.ordered_steps()
            .map(|step| step.name.as_str())
            .collect::<Vec<_>>(),
        vec!["b_far", "a_near"]
    );
    assert_eq!(result["request"]["slots"][0]["after"], json!(["b_far"]));
    let access_original = corridor_original(&basic, true)?;
    let blocked = execute(&source, &c, &retained_input(&access_original)?)?;
    assert_unavailable(&blocked, &access_original)?;
    assert_eq!(blocked["status"], "room_access_unestablished");
    assert_eq!(
        blocked["room_original"]["candidate_dependencies_match_original"],
        true
    );
    assert_eq!(blocked["room_preflight"]["terrain_matched"], true);
    assert_eq!(
        blocked["room_preflight"]["access"]["status"],
        "disconnected"
    );
    assert_eq!(
        blocked["delivery_sequence"]["candidate_model_sequence_proven"],
        true
    );
    assert_eq!(
        blocked["room_original"]["candidate_plan_digest"],
        result["plan_digest"]
    );
    Ok(())
}

#[test]
fn retained_terrain_unknowns_mismatches_and_missing_stock_never_export_partial_rooms() -> Result<()>
{
    let (original, terrain, items) = constrained(true)?;
    let input = retained_input(&original)?;
    for (position, cell, expected) in [
        ([9, 9, 0], Cell::Hidden, "room_terrain_unknown"),
        ([9, 9, 0], Cell::Unallocated, "room_terrain_unknown"),
        ([9, 9, 0], floor(), "room_terrain_mismatch"),
        ([11, 11, 0], Cell::Hidden, "room_terrain_unknown"),
        ([10, 10, 0], Cell::Hidden, "target_unestablished"),
    ] {
        let mut changed = terrain.clone();
        set_cell(&mut changed, position, cell)?;
        let source = state(observation(items.clone(), changed, "region1", 3, "Urist")?)?;
        let result = execute(&source, &context(&source)?, &input)?;
        assert_eq!(result["status"], expected);
        assert_unavailable(&result, &original)?;
    }
    let source = state(observation(vec![], terrain, "region1", 3, "Urist")?)?;
    let result = execute(&source, &context(&source)?, &input)?;
    assert_eq!(result["status"], "shortage");
    assert_eq!(result["room_preflight"]["terrain_matched"], true);
    assert_eq!(result["shortage"]["missing"], 1);
    assert_unavailable(&result, &original)?;
    Ok(())
}

#[test]
fn retained_room_mode_rejects_mixed_null_malformed_and_scope_conflicting_inputs() -> Result<()> {
    let (original, terrain, items) = constrained(true)?;
    let source = state(observation(items, terrain, "region1", 3, "Urist")?)?;
    let c = context(&source)?;
    let input = retained_input(&original)?;
    let full = room_construction_request::request(&original)?;
    for (field, values) in [
        (
            "slots",
            vec![Value::Null, json!([]), full["furniture"]["slots"].clone()],
        ),
        (
            "room_layout",
            vec![Value::Null, json!({}), json!({"origin_grid":[1,1]})],
        ),
        ("room_terrain", vec![Value::Null, full["terrain"].clone()]),
        ("room_entrance", vec![Value::Null, full["entrance"].clone()]),
        (
            "excluded_items",
            vec![Value::Null, json!([]), json!([100, 999])],
        ),
    ] {
        for value in values {
            let mut mixed = input.clone();
            mixed["query"][field] = value;
            assert!(execute(&source, &c, &mixed).is_err(), "{field}");
        }
    }
    for value in [Value::Null, json!(""), json!({}), full.clone()] {
        let mut changed = input.clone();
        changed["query"]["room_request"] = value;
        assert!(execute(&source, &c, &changed).is_err());
    }
    for value in [Value::Null, json!(false)] {
        let mut changed = input.clone();
        changed["query"]["sequence_deliveries"] = value;
        assert!(execute(&source, &c, &changed).is_err());
    }
    for field in [
        "room_request",
        "sequence_deliveries",
        "world_folder",
        "site",
    ] {
        let mut missing = input.clone();
        missing["query"]
            .as_object_mut()
            .ok_or_else(|| invariant("fixture query absent"))?
            .remove(field);
        assert!(execute(&source, &c, &missing).is_err(), "{field}");
    }
    for (field, value) in [
        ("world_folder", json!("different")),
        ("site", json!(3)),
        ("world_folder", Value::Null),
        ("site", Value::Null),
        ("site", json!(2.0)),
        ("allow_dig", json!(true)),
        ("origin_grid", json!([1, 1])),
        ("max_route_steps", json!(16384)),
        ("maximum_work", json!(10_000_001)),
    ] {
        let mut changed = input.clone();
        changed["query"][field] = value;
        assert!(execute(&source, &c, &changed).is_err(), "{field}");
    }
    let raw = full.to_string();
    for changed in [
        raw.replace("\"site\":2", "\"site\":2,\"site\":2"),
        raw.replace("\"target\":[10,10,0]", "\"target\":[10.0,10,0]"),
        raw.replace("\"entrance\":[9,10,0]", "\"entrance\":null"),
        raw.replace("\"max_distance\":3", "\"max_distance\":65533"),
        " ".repeat(131_073),
    ] {
        let mut malformed = input.clone();
        malformed["query"]["room_request"] = json!(changed);
        assert!(execute(&source, &c, &malformed).is_err());
    }
    for (field, value) in [
        ("region", json!({"origin":[32768,9,0],"size":[3,3,1]})),
        ("floors", json!([[9, 10, 0]])),
        ("walls", json!([[9, 9, 0], [10, 10, 0]])),
    ] {
        let mut invalid_original = full.clone();
        invalid_original["terrain"][field] = value;
        let mut invalid_input = input.clone();
        invalid_input["query"]["room_request"] = json!(invalid_original.to_string());
        assert!(execute(&source, &c, &invalid_input).is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn retained_original_uses_current_authority_and_the_exact_live_source_anchor() -> Result<()> {
    let (original, terrain, items) = constrained(true)?;
    let source = state(observation(
        items.clone(),
        terrain.clone(),
        "region1",
        3,
        "Urist",
    )?)?;
    let c = context(&source)?;
    let input = retained_input(&original)?;
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(matches!(execute(&source, &denied, &input),
        Err(error) if error.code == ErrorCode::CapabilityDenied));
    denied = c.clone();
    denied.cancellation_requested = true;
    assert!(matches!(execute(&source, &denied, &input),
        Err(error) if error.code == ErrorCode::CancellationRequested));
    let mut stale = input.clone();
    stale["expected_anchor"] = json!({});
    assert!(matches!(execute(&source, &c, &stale),
        Err(error) if error.code == ErrorCode::StaleAnchor));
    stale["expected_anchor"] = anchor_json(c.anchor);
    let result = execute(&source, &c, &stale)?;
    assert_available(&result, &original)?;
    let newer = state(observation(items, terrain, "region1", 4, "Urist")?)?;
    assert!(matches!(execute(&newer, &c, &input),
        Err(error) if error.code == ErrorCode::StaleAnchor));
    let fresh = execute(&newer, &context(&newer)?, &input)?;
    assert_available(&fresh, &original)?;
    assert_ne!(result["source_digest"], fresh["source_digest"]);
    assert_ne!(result["analysis_digest"], fresh["analysis_digest"]);
    assert_eq!(
        result["room_original"]["room_intent_digest"],
        fresh["room_original"]["room_intent_digest"]
    );
    Ok(())
}

#[test]
fn retained_complete_handoffs_share_exact_work_source_and_final_output_limits() -> Result<()> {
    let f = bedrooms(4)?;
    let source = f.published()?;
    let c = context(&source)?;
    let mut input = retained_input(&f.room)?;
    let result = execute(&source, &c, &input)?;
    assert_available(&result, &f.room)?;
    let work = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("complete route work absent"))?;
    let delivery = result["delivery_sequence"]["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("delivery work absent"))?;
    let terrain = result["room_preflight"]["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("room preflight work absent"))?;
    assert_eq!(work, delivery + terrain);
    input["query"]["maximum_work"] = json!(work - 1);
    assert!(matches!(execute(&source, &c, &input),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    input["query"]["maximum_work"] = json!(work);
    let exact = execute(&source, &c, &input)?;
    assert_available(&exact, &f.room)?;
    assert_eq!(exact["work_units"], work);
    let bytes = exact.to_string().len() as u64;
    assert_eq!(
        execute_with_output_budget(&source, &c, &input, bytes)?,
        exact
    );
    assert!(
        matches!(execute_with_output_budget(&source, &c, &input, bytes - 1),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    for field in 0..3 {
        let mut limited = c.clone();
        match field {
            0 => limited.budget.max_entities = 1,
            1 => limited.budget.max_bytes = 100,
            _ => limited.budget.max_output_tokens = 1,
        }
        assert!(matches!(execute(&source, &limited, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    }
    assert_eq!(execute(&source, &c, &input)?, exact);
    Ok(())
}

#[test]
fn parent_room_delivery_preserves_regular_artifacts_and_original_dependency_refusals() -> Result<()>
{
    for access in [false, true] {
        let (original, terrain, items) = constrained(access)?;
        let source = state(observation(items, terrain, "region1", 3, "Urist")?)?;
        let c = context(&source)?;
        let raw = room_construction_request::request(&original)?.to_string();
        let regular = execute(&source, &c, &retained_input(&original)?)?;
        let mut checkpoints = 0usize;
        let nested = room_delivery_with_check(
            &source,
            &c,
            &raw,
            route::MAX_WORK,
            route::MAX_ROUTE_STEPS,
            c.budget.max_bytes,
            &mut || {
                checkpoints += 1;
                Ok(())
            },
        )?;
        assert!(checkpoints > 4);
        assert_available(&nested, &original)?;
        assert_eq!(nested, regular);
    }

    // A parent cannot turn a selected delivery's extra dependency into an
    // authorized replacement for the original room's graph.
    let (source, basic) = sequence::corridor(&[])?;
    let original = corridor_original(&basic, false)?;
    let c = context(&source)?;
    let raw = room_construction_request::request(&original)?.to_string();
    let regular = execute(&source, &c, &retained_input(&original)?)?;
    let nested = room_delivery_with_check(
        &source,
        &c,
        &raw,
        route::MAX_WORK,
        route::MAX_ROUTE_STEPS,
        c.budget.max_bytes,
        &mut || Ok(()),
    )?;
    assert_eq!(nested["status"], "room_original_dependency_conflict");
    assert_unavailable(&nested, &original)?;
    assert_eq!(nested, regular);
    Ok(())
}

#[test]
fn parent_room_delivery_cancellation_covers_intake_search_and_final_export() -> Result<()> {
    let (original, terrain, items) = constrained(true)?;
    let source = state(observation(items, terrain, "region1", 3, "Urist")?)?;
    let c = context(&source)?;
    let raw = room_construction_request::request(&original)?.to_string();
    let mut total = 0usize;
    let complete = room_delivery_with_check(
        &source,
        &c,
        &raw,
        route::MAX_WORK,
        route::MAX_ROUTE_STEPS,
        c.budget.max_bytes,
        &mut || {
            total += 1;
            Ok(())
        },
    )?;
    assert_available(&complete, &original)?;
    assert!(total > 4);
    for stop in [1, 2, total / 2, total] {
        let mut checked = 0usize;
        let outcome = room_delivery_with_check(
            &source,
            &c,
            &raw,
            route::MAX_WORK,
            route::MAX_ROUTE_STEPS,
            c.budget.max_bytes,
            &mut || {
                checked += 1;
                if checked == stop {
                    return Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "parent room planning cancelled",
                    ));
                }
                Ok(())
            },
        );
        assert!(matches!(outcome,
            Err(error) if error.code == ErrorCode::CancellationRequested));
        assert_eq!(checked, stop);
    }
    assert_eq!(
        room_delivery_with_check(
            &source,
            &c,
            &raw,
            route::MAX_WORK,
            route::MAX_ROUTE_STEPS,
            c.budget.max_bytes,
            &mut || Ok(()),
        )?,
        complete
    );
    Ok(())
}
