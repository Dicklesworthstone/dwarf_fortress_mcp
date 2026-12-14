//! Recipes preserve their whole original through the finite stock consumer.
use super::*;

fn recipe(template: Value) -> Value {
    json!({"schema":"dfmcp.query/1","query":{
        "kind":"room_stock","world_folder":"region1","site":2,
        "room_layout":{"origin":[10,10,2],"template":template},
        "production":selection()
    }})
}

#[test]
fn all_four_recipes_export_the_complete_original_and_native_stock_request() -> Result<()> {
    let (state, c) = source(operations(Vec::new()), true)?;
    for (template, expected) in [
        (
            json!({"kind":"bedroom_cluster","rooms":2,"room_size":[3,3]}),
            vec![("bed", 2)],
        ),
        (
            json!({"kind":"office_cluster","rooms":2,"room_size":[2,3]}),
            vec![("chair", 2)],
        ),
        (
            json!({"kind":"dormitory","bed_count":4,"columns":2}),
            vec![("bed", 4)],
        ),
        (
            json!({"kind":"dining_pairs","table_count":3,"columns":2}),
            vec![("chair", 3), ("table", 3)],
        ),
    ] {
        let request = recipe(template);
        let out = query(&state, &c, &request)?;
        let compiled: room_recipe_request::Input =
            serde_json::from_value(request["query"]["room_layout"].clone())
                .map_err(|_| invalid("recipe fixture"))?;
        let room = compiled
            .compile("region1", 2, Vec::new(), room_stock::MAX_WORK, &mut || {
                Ok(())
            })?
            .room;
        same_original(&out, &room_construction_request::request(&room)?)?;
        assert_eq!(out["production_status"], "ready_for_separate_review");
        assert_eq!(out["terrain_checked"], false);
        assert_eq!(
            out["room_layout"]["original_room_intent_digest"],
            out["room_intent_digest"]
        );
        for (kind, count) in expected {
            assert_eq!(row(&out, kind)?["additional_needed"], count);
            assert_eq!(row(&out, kind)?["minimum_stack_units"], count);
        }
        let parsed = crate::live_production_runtime::StockTargetsRequest::parse(
            &out["production_request"].to_string(),
        )?;
        assert!(parsed.inventory_census_digest()?.is_some());
        let mut explicit = input(&out["room_request"]);
        explicit["query"]["production"] = selection();
        let repeated = query(&state, &c, &explicit)?;
        for field in [
            "room_request",
            "room_intent_digest",
            "furniture_request_digest",
            "rows",
            "production_targets",
            "production_request",
            "inventory_census_digest",
        ] {
            assert_eq!(out[field], repeated[field], "{field}");
        }
        assert_eq!(
            out["work_units"].as_u64(),
            repeated["work_units"]
                .as_u64()
                .zip(out["compilation_work_units"].as_u64())
                .map(|(a, b)| a + b)
        );
        assert_eq!(out, query(&state, &c, &request)?);
    }
    Ok(())
}

#[test]
fn recipe_constraints_and_exclusions_cannot_be_lost_to_production() -> Result<()> {
    let (state, c) = source(operations(vec![item(1, "BED", [10, 10, 2])]), false)?;
    let mut request = recipe(json!({"kind":"dormitory","bed_count":2,"columns":1}));
    request["query"]["excluded_items"] = json!([1]);
    request["query"]["room_layout"]["material"] = json!([419, 0]);
    request["query"]["room_layout"]["subtype"] = json!(-1);
    request["query"]["room_layout"]["max_distance"] = json!(7);
    let out = query(&state, &c, &request)?;
    assert_eq!(out["production_status"], "blocked");
    assert_eq!(out["production_request"], Value::Null);
    assert_eq!(out["production_targets"], json!([]));
    assert_eq!(row(&out, "bed")?["additional_needed"], 2);
    let retained = room_construction_request::parse(&out["room_request"].to_string())?;
    assert_eq!(retained.furniture().request().excluded_items, vec![1]);
    assert!(retained.entrance().is_some());
    for slot in &retained.furniture().request().slots {
        assert_eq!(slot.material, Some((419, 0)));
        assert_eq!(slot.subtype, Some(-1));
        assert_eq!(slot.max_distance, 7);
    }
    Ok(())
}

#[test]
fn compilation_and_stock_share_one_work_and_complete_output_allowance() -> Result<()> {
    let (state, c) = source(operations(Vec::new()), false)?;
    let request = recipe(json!({"kind":"dining_pairs","table_count":3,"columns":2}));
    let out = query(&state, &c, &request)?;
    let total = out["work_units"]
        .as_u64()
        .ok_or_else(|| invalid("work missing"))?;
    let compilation = out["compilation_work_units"]
        .as_u64()
        .ok_or_else(|| invalid("compilation missing"))?;
    assert!(compilation > 0);
    assert_eq!(
        out["assessment_work_units"].as_u64(),
        Some(total - compilation)
    );
    for limit in [compilation, total - 1] {
        let mut limited = request.clone();
        limited["query"]["max_work"] = json!(limit);
        assert_eq!(
            query(&state, &c, &limited).unwrap_err().code,
            ErrorCode::BudgetExceeded
        );
    }
    let mut exact = request.clone();
    exact["query"]["max_work"] = json!(total);
    let exact = query(&state, &c, &exact)?;
    assert_eq!(exact["work_units"], total);
    assert_eq!(exact["production_request"], out["production_request"]);
    let bytes = out.to_string().len() as u64;
    assert_eq!(
        execute_with_output_budget(&state, &c, &request, bytes)?,
        out
    );
    assert_eq!(
        execute_with_output_budget(&state, &c, &request, bytes - 1)
            .unwrap_err()
            .code,
        ErrorCode::BudgetExceeded
    );
    Ok(())
}

#[test]
fn recipe_intake_rejects_mixed_originals_positional_shapes_and_scope_changes() -> Result<()> {
    let (state, c) = source(operations(Vec::new()), false)?;
    let request = recipe(json!({"kind":"dormitory","bed_count":2,"columns":1}));
    for (field, value) in [
        ("room_request", Value::Null),
        ("room_request", json!(original(&["bed"]).to_string())),
        (
            "room_layout",
            json!([[10,10,2], {"kind":"dormitory","bed_count":2,"columns":1}, null, null, 100]),
        ),
        ("room_layout", Value::Null),
        ("production", Value::Null),
        ("excluded_items", json!([1, 1])),
        ("origin_grid", json!([2, 2])),
        ("sequence_deliveries", json!(true)),
    ] {
        let mut bad = request.clone();
        bad["query"][field] = value;
        assert!(query(&state, &c, &bad).is_err(), "{field}");
    }
    let mut bad = request.clone();
    bad["query"]["room_layout"]["template"] = json!(["dormitory", 2, 1]);
    assert!(query(&state, &c, &bad).is_err());
    for (field, value) in [("world_folder", json!("different")), ("site", json!(3))] {
        let mut changed = request.clone();
        changed["query"][field] = value;
        assert_eq!(
            query(&state, &c, &changed).unwrap_err().code,
            ErrorCode::StaleAnchor
        );
    }
    Ok(())
}
