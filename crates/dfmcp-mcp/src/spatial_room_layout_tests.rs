//! Complete room recipes through the actual spatial query and native artifacts.
use super::*;
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::{FurnitureRequest, Handoff};
use dfmcp_adapter::room_intent::{RoomIntent, TerrainRequirements};
use dfmcp_adapter::room_layout::{self, Constraints, Recipe};

struct Fixture {
    input: Value,
    room: RoomIntent,
    terrain: MapRegion,
    items: Vec<LiveItem>,
}
impl Fixture {
    fn published(&self) -> Result<LiveSpatialCitizenState> {
        state(observation(
            self.items.clone(),
            self.terrain.clone(),
            "region1",
            3,
            "Urist",
        )?)
    }
}
fn fixture(recipe: Recipe, template: Value) -> Result<Fixture> {
    let layout = room_layout::compile_with_check(
        &room_layout::Request {
            world_folder: "region1".into(),
            site: 2,
            origin: [12, 12, 0],
            recipe,
            constraints: Constraints::default(),
            excluded_items: Vec::new(),
        },
        room_layout::MAX_WORK,
        &mut || Ok(()),
    )?;
    let room = layout.into_room();
    let bounds = room.terrain().region();
    let region = Region {
        origin: [bounds.origin[0] - 2, bounds.origin[1] - 2, 0],
        size: [bounds.size[0] + 4, bounds.size[1] + 4, 1],
    };
    let mut terrain = MapRegion {
        region,
        cells: vec![
            floor();
            region
                .volume()
                .map_err(|_| invariant("invalid recipe fixture map"))?
        ],
    };
    for &position in room.terrain().walls() {
        set_cell(&mut terrain, position, wall())?;
    }
    let entrance = room
        .entrance()
        .ok_or_else(|| invariant("recipe entrance absent"))?;
    let items = room
        .furniture()
        .request()
        .slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            item(
                100 + index as u32,
                slot.kind.native_key(),
                [entrance[0] as i32, entrance[1] as i32, entrance[2] as i32],
                1,
            )
        })
        .collect();
    Ok(Fixture {
        input: json!({"schema":"dfmcp.query/1","query":{
            "kind":"furniture_route_allocation", "world_folder":"region1", "site":2,
            "sequence_deliveries":true,
            "room_layout":{"origin":[12,12,0],"template":template}
        }}),
        room,
        terrain,
        items,
    })
}
fn bedrooms(rooms: u32) -> Result<Fixture> {
    fixture(
        Recipe::BedroomCluster {
            rooms,
            room_size: [3, 3],
        },
        json!({"kind":"bedroom_cluster","rooms":rooms,"room_size":[3,3]}),
    )
}
fn no_handoff(result: &Value) {
    assert!(result["plan"].is_null());
    assert!(result["plan_digest"].is_null());
    assert!(result["room_request"].is_null());
    assert_eq!(result["room_preflight"]["handoff_available"], false);
    assert_eq!(
        result["room_preflight"]["access"]["retained_in_room_request"],
        false
    );
}
fn retained_room(result: &Value) -> Result<RoomIntent> {
    let handoff = &result["room_request"];
    assert_eq!(handoff["schema"], "dfmcp.room-construction-request/2");
    let furniture = FurnitureRequest::decode(handoff["furniture"].to_string().as_bytes())?;
    let terrain = &handoff["terrain"];
    let coordinates = |value: Value| {
        serde_json::from_value(value).map_err(|_| invariant("invalid recipe output coordinate"))
    };
    let region = Region {
        origin: coordinates(terrain["region"]["origin"].clone())?,
        size: coordinates(terrain["region"]["size"].clone())?,
    };
    let floors = serde_json::from_value(terrain["floors"].clone())
        .map_err(|_| invariant("invalid recipe floors"))?;
    let walls = serde_json::from_value(terrain["walls"].clone())
        .map_err(|_| invariant("invalid recipe walls"))?;
    RoomIntent::with_entrance(
        furniture,
        TerrainRequirements::new(region, floors, walls)?,
        coordinates(handoff["entrance"].clone())?,
    )
}

#[test]
fn each_recipe_exports_complete_native_room_and_exact_selected_delivery_plan() -> Result<()> {
    for (recipe, template, count) in [
        (
            Recipe::BedroomCluster {
                rooms: 4,
                room_size: [3, 3],
            },
            json!({"kind":"bedroom_cluster","rooms":4,"room_size":[3,3]}),
            4,
        ),
        (
            Recipe::OfficeCluster {
                rooms: 4,
                room_size: [3, 3],
            },
            json!({"kind":"office_cluster","rooms":4,"room_size":[3,3]}),
            4,
        ),
        (
            Recipe::Dormitory {
                bed_count: 16,
                columns: 8,
            },
            json!({"kind":"dormitory","bed_count":16,"columns":8}),
            16,
        ),
        (
            Recipe::DiningPairs {
                table_count: 8,
                columns: 4,
            },
            json!({"kind":"dining_pairs","table_count":8,"columns":4}),
            16,
        ),
    ] {
        let f = fixture(recipe, template)?;
        let source = f.published()?;
        let c = context(&source)?;
        let result = execute(&source, &c, &f.input)?;
        assert_eq!(result["status"], "allocated");
        assert_eq!(result["room_layout"]["slot_count"], count);
        assert_eq!(result["room_layout"]["policy"], room_layout::POLICY);
        for field in [
            "geometry_is_observation",
            "excavation_performed",
            "room_assignment_created",
        ] {
            assert_eq!(result["room_layout"][field], false);
        }
        assert_eq!(result["room_preflight"]["terrain_matched"], true);
        assert_eq!(
            result["room_preflight"]["access"]["status"],
            "all_reachable"
        );
        assert_eq!(
            result["room_preflight"]["access"]["required_by_completion_monitor"],
            true
        );
        assert_eq!(result["room_preflight"]["room_completion_proven"], false);
        assert_eq!(result["room_request"]["furniture"], result["request"]);
        assert_eq!(result["mutation_authority"], false);
        assert_eq!(result["game_effect_performed"], false);
        let room = retained_room(&result)?;
        assert_eq!(room.terrain(), f.room.terrain());
        assert_eq!(room.entrance(), f.room.entrance());
        assert_eq!(RoomIntent::decode(room.canonical_bytes())?, room);
        assert_eq!(
            result["room_preflight"]["room_intent_digest"],
            room.digest().to_string()
        );
        let plan = FurniturePlan::decode(result["plan"].to_string().as_bytes())?;
        Handoff::validate_fixed_plan(room.furniture(), &plan)?;
        assert_eq!(plan.digest().to_string(), result["plan_digest"]);
        assert_eq!(plan.ordered_steps().count(), count);
        assert_eq!(result, execute(&source, &c, &f.input)?);
    }
    Ok(())
}

#[test]
fn recipe_lowering_matches_explicit_original_slots_geometry_and_entrance() -> Result<()> {
    let f = bedrooms(3)?;
    let source = f.published()?;
    let c = context(&source)?;
    let result = execute(&source, &c, &f.input)?;
    let furniture: Value = serde_json::from_slice(f.room.furniture().canonical_bytes())
        .map_err(|_| invariant("fixture furniture encoding"))?;
    let bounds = f.room.terrain().region();
    let manual = json!({"schema":"dfmcp.query/1","query":{
        "kind":"furniture_route_allocation","world_folder":"region1","site":2,
        "slots":furniture["slots"],"excluded_items":furniture["excluded_items"],
        "sequence_deliveries":true,
        "room_terrain":{"region":{"origin":bounds.origin,"size":bounds.size},
            "floors":f.room.terrain().floors(),"walls":f.room.terrain().walls()},
        "room_entrance":f.room.entrance()
    }});
    let explicit = execute(&source, &c, &manual)?;
    for key in [
        "plan",
        "plan_digest",
        "request",
        "request_digest",
        "room_request",
        "assignments",
    ] {
        assert_eq!(result[key], explicit[key], "different lowering: {key}");
    }
    assert_eq!(
        result["room_preflight"]["room_intent_digest"],
        explicit["room_preflight"]["room_intent_digest"]
    );
    assert_eq!(
        result["room_preflight"]["access"],
        explicit["room_preflight"]["access"]
    );
    assert_ne!(result["analysis_digest"], explicit["analysis_digest"]);
    let used = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("recipe work absent"))?;
    let plain = explicit["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("explicit work absent"))?;
    assert_eq!(
        used - plain,
        result["room_layout"]["work_units"]
            .as_u64()
            .ok_or_else(|| invariant("layout work absent"))?
    );
    assert!(explicit.get("room_layout").is_none());
    Ok(())
}

#[test]
fn shortages_and_unknown_or_broken_private_walls_never_export_half_a_recipe() -> Result<()> {
    let mut f = bedrooms(2)?;
    let _ = f.items.pop();
    let source = f.published()?;
    let shortage = execute(&source, &context(&source)?, &f.input)?;
    assert_eq!(shortage["status"], "shortage");
    assert_eq!(shortage["shortage"]["missing"], 1);
    assert_eq!(shortage["room_layout"]["slot_count"], 2);
    assert_eq!(shortage["room_preflight"]["terrain_matched"], true);
    no_handoff(&shortage);
    for (cell, status, reason) in [
        (Cell::Hidden, "room_terrain_unknown", "hidden"),
        (Cell::Unallocated, "room_terrain_unknown", "missing"),
        (floor(), "room_terrain_mismatch", "wrong_shape"),
    ] {
        let mut f = bedrooms(2)?;
        let wall_position = *f
            .room
            .terrain()
            .walls()
            .first()
            .ok_or_else(|| invariant("fixture wall absent"))?;
        set_cell(&mut f.terrain, wall_position, cell)?;
        let source = f.published()?;
        let result = execute(&source, &context(&source)?, &f.input)?;
        assert_eq!(result["status"], status);
        assert_eq!(result["room_preflight"]["deficits"][0]["reason"], reason);
        assert_eq!(result["room_preflight"]["furniture_status"], "allocated");
        assert_eq!(
            result["room_layout"]["original_room_intent_digest"],
            f.room.digest().to_string()
        );
        no_handoff(&result);
    }
    Ok(())
}

#[test]
fn uniform_constraints_exclusions_and_explicit_defaults_keep_canonical_meanings() -> Result<()> {
    let f = bedrooms(2)?;
    let source = f.published()?;
    let c = context(&source)?;
    let original = execute(&source, &c, &f.input)?;
    let mut input = f.input.clone();
    input["query"]["room_layout"]["material"] = Value::Null;
    input["query"]["room_layout"]["subtype"] = Value::Null;
    input["query"]["room_layout"]["max_distance"] = json!(65_532);
    input["query"]["excluded_items"] = json!([]);
    assert_eq!(execute(&source, &c, &input)?, original);
    input["query"]["room_layout"]["material"] = json!([0, 1]);
    input["query"]["room_layout"]["subtype"] = json!(-1);
    input["query"]["room_layout"]["max_distance"] = json!(100);
    input["query"]["excluded_items"] = json!([999, 998]);
    let constrained = execute(&source, &c, &input)?;
    assert_eq!(constrained["status"], "allocated");
    assert_eq!(constrained["request"]["excluded_items"], json!([998, 999]));
    for slot in constrained["request"]["slots"]
        .as_array()
        .ok_or_else(|| invariant("slots absent"))?
    {
        assert_eq!(slot["material"], json!([0, 1]));
        assert_eq!(slot["subtype"], -1);
        assert_eq!(slot["max_distance"], 100);
    }
    input["query"]["excluded_items"] = json!([998, 999]);
    assert_eq!(execute(&source, &c, &input)?, constrained);
    assert_ne!(
        constrained["room_layout"]["original_room_intent_digest"],
        original["room_layout"]["original_room_intent_digest"]
    );
    for (field, value) in [
        ("material", json!([0, 2])),
        ("subtype", json!(1)),
        ("max_distance", json!(0)),
    ] {
        let mut impossible = input.clone();
        impossible["query"]["room_layout"][field] = value;
        let result = execute(&source, &c, &impossible)?;
        assert_eq!(result["status"], "shortage");
        no_handoff(&result);
    }
    input["query"]["excluded_items"] = json!([100]);
    let excluded = execute(&source, &c, &input)?;
    assert_eq!(excluded["shortage"]["missing"], 1);
    no_handoff(&excluded);
    Ok(())
}

#[test]
fn recipe_grammar_refuses_ambiguous_manual_modes_and_unknown_or_null_structure() -> Result<()> {
    let f = bedrooms(1)?;
    let source = f.published()?;
    let c = context(&source)?;
    for (field, value) in [
        ("slots", Value::Null),
        ("slots", json!([])),
        ("room_terrain", Value::Null),
        ("room_terrain", json!({})),
        ("room_entrance", Value::Null),
        ("room_entrance", json!([12, 12, 0])),
        ("sequence_deliveries", Value::Null),
        ("sequence_deliveries", json!(false)),
        ("allow_dig", json!(true)),
    ] {
        let mut input = f.input.clone();
        input["query"][field] = value;
        assert!(
            execute(&source, &c, &input).is_err(),
            "accepted mixed field {field}"
        );
    }
    for value in [
        Value::Null,
        json!([]),
        json!({}),
        json!({"origin":[12,12,0],"template":null}),
    ] {
        let mut input = f.input.clone();
        input["query"]["room_layout"] = value;
        assert!(execute(&source, &c, &input).is_err());
    }
    for (field, value) in [
        ("origin", Value::Null),
        ("origin", json!([12, 12])),
        ("origin", json!([12.5, 12, 0])),
        ("origin", json!([-1, 12, 0])),
        ("origin", json!([32_768, 12, 0])),
        ("max_distance", Value::Null),
        ("material", json!([0])),
        ("material", json!([0, -2])),
        ("subtype", json!(-2)),
        ("rotate", json!(90)),
    ] {
        let mut input = f.input.clone();
        input["query"]["room_layout"][field] = value;
        assert!(
            execute(&source, &c, &input).is_err(),
            "accepted layout field {field}"
        );
    }
    for (field, value) in [
        ("rooms", Value::Null),
        ("rooms", json!(0)),
        ("rooms", json!(25)),
        ("room_size", json!([1, 2])),
        ("room_size", json!([3, 3, 3])),
        ("room_size", json!([256, 3])),
        ("kind", json!("dining_hall")),
        ("columns", json!(1)),
    ] {
        let mut input = f.input.clone();
        input["query"]["room_layout"]["template"][field] = value;
        assert!(
            execute(&source, &c, &input).is_err(),
            "accepted template field {field}"
        );
    }
    let mut input = f.input.clone();
    input["query"]
        .as_object_mut()
        .ok_or_else(|| invariant("query object absent"))?
        .remove("sequence_deliveries");
    assert!(execute(&source, &c, &input).is_err());
    input["query"]
        .as_object_mut()
        .ok_or_else(|| invariant("query object absent"))?
        .remove("room_layout");
    assert!(execute(&source, &c, &input).is_err());
    Ok(())
}

#[test]
fn full_recipe_delivery_and_access_share_exact_work_and_complete_output_bounds() -> Result<()> {
    let f = bedrooms(2)?;
    let source = f.published()?;
    let c = context(&source)?;
    let result = execute(&source, &c, &f.input)?;
    let used = result["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("complete work absent"))?;
    let geometry = result["room_layout"]["work_units"]
        .as_u64()
        .ok_or_else(|| invariant("geometry work absent"))?;
    assert!(used > geometry);
    for maximum in [0, geometry, used - 1] {
        let mut input = f.input.clone();
        input["query"]["maximum_work"] = json!(maximum);
        assert!(
            matches!(execute(&source, &c, &input), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
    }
    let mut input = f.input.clone();
    input["query"]["maximum_work"] = json!(used);
    let exact = execute(&source, &c, &input)?;
    assert_eq!(exact["work_units"], used);
    assert_eq!(exact["plan"], result["plan"]);
    assert_eq!(exact["room_request"], result["room_request"]);
    let bytes = serde_json::to_vec(&result)
        .map_err(|_| invariant("result encoding"))?
        .len() as u64;
    assert_eq!(
        execute_with_output_budget(&source, &c, &f.input, bytes)?,
        result
    );
    assert!(
        matches!(execute_with_output_budget(&source, &c, &f.input, bytes - 1),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut narrow = c.clone();
    narrow.budget.max_output_tokens = 1;
    assert!(
        matches!(execute(&source, &narrow, &f.input), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn recipe_queries_preserve_current_authority_source_scope_and_observation() -> Result<()> {
    let f = bedrooms(1)?;
    let source = f.published()?;
    let c = context(&source)?;
    let original_anchor = source
        .snapshot()
        .ok_or_else(|| invariant("snapshot absent"))?
        .anchor();
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(
        matches!(execute(&source, &denied, &f.input), Err(error) if error.code == ErrorCode::CapabilityDenied)
    );
    let mut cancelled = c.clone();
    cancelled.cancellation_requested = true;
    assert!(
        matches!(execute(&source, &cancelled, &f.input), Err(error) if error.code == ErrorCode::CancellationRequested)
    );
    for field in 0..2 {
        let mut narrow = c.clone();
        if field == 0 {
            narrow.budget.max_entities = 1;
        } else {
            narrow.budget.max_bytes = 128;
        }
        assert!(
            matches!(execute(&source, &narrow, &f.input), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
    }
    let mut invalid = c.clone();
    invalid.budget.max_wall_millis = 0;
    assert!(
        matches!(execute(&source, &invalid, &f.input), Err(error) if error.code == ErrorCode::InvalidRequest)
    );
    for (field, value) in [("world_folder", json!("other")), ("site", json!(3))] {
        let mut foreign = f.input.clone();
        foreign["query"][field] = value;
        assert!(execute(&source, &c, &foreign).is_err());
    }
    let mut pinned = f.input.clone();
    pinned["expected_anchor"] = json!({});
    assert!(
        matches!(execute(&source, &c, &pinned), Err(error) if error.code == ErrorCode::StaleAnchor)
    );
    pinned["expected_anchor"] = anchor_json(c.anchor);
    let result = execute(&source, &c, &pinned)?;
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["anchor"], anchor_json(c.anchor));
    assert_eq!(
        source
            .snapshot()
            .ok_or_else(|| invariant("snapshot absent"))?
            .anchor(),
        original_anchor
    );
    Ok(())
}

#[test]
fn maximum_private_room_count_is_complete_or_wholly_refused_at_the_response_bound() -> Result<()> {
    let f = bedrooms(24)?;
    let source = f.published()?;
    let mut c = context(&source)?;
    c.budget.max_output_tokens = 131_072;
    // The expanded coherent source has a separate negotiated admission bound.
    // A larger presentation allowance must not silently increase that bound.
    assert!(matches!(
        execute_with_output_budget(&source, &c, &f.input, 524_288),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    c.budget.max_bytes = 8_388_608;
    let result = execute_with_output_budget(&source, &c, &f.input, 524_288)?;
    let source_bytes = result["source_bytes"]
        .as_u64()
        .ok_or_else(|| invariant("large result lost source accounting"))?;
    assert!(source_bytes > 1_048_576 && source_bytes <= 8_388_608);
    assert_eq!(result["status"], "allocated");
    assert_eq!(result["room_layout"]["slot_count"], 24);
    assert_eq!(result["assignments"].as_array().map(Vec::len), Some(24));
    assert_eq!(
        result["room_preflight"]["access"]["approaches"]
            .as_array()
            .map(Vec::len),
        Some(24)
    );
    assert_eq!(
        retained_room(&result)?.furniture().request().slots.len(),
        24
    );
    let bytes = serde_json::to_vec(&result)
        .map_err(|_| invariant("large result encoding"))?
        .len();
    if bytes <= 65_536 {
        let bounded = execute_with_output_budget(&source, &c, &f.input, 65_536)?;
        assert_eq!(bounded["plan"], result["plan"]);
        assert_eq!(bounded["room_request"], result["room_request"]);
        assert_eq!(bounded["assignments"].as_array().map(Vec::len), Some(24));
    } else {
        assert!(
            matches!(execute_with_output_budget(&source, &c, &f.input, 65_536),
            Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
    }
    Ok(())
}

#[path = "spatial_room_site_tests.rs"]
mod room_site_tests;

#[path = "spatial_furniture_original_tests.rs"]
mod original_tests;
