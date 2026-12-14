//! Complete recipes enter residual surveying before any furniture exists.
use super::*;
use dfmcp_adapter::dig_blueprint::{BatchDefinition, BlueprintPart, Layout};
use dfmcp_adapter::dig_designation::journal::DigBinding;
use dfmcp_adapter::dig_designation::rpc::DigManifest;
use dfmcp_adapter::dig_designation::{DigObservation, DigRegion};
use dfmcp_adapter::room_layout::{self, Constraints, Recipe};
use dfmcp_core::{MapCoord, MapCuboid};
use std::collections::BTreeSet;

struct Fixture {
    input: Value,
    original: RoomIntent,
    map: MapRegion,
    residual: BTreeSet<[u32; 3]>,
}

fn fixture(recipe: Recipe, template: Value) -> Result<Fixture> {
    let compiled = room_layout::compile_with_check(
        &room_layout::Request {
            world_folder: "region1".into(),
            site: 2,
            origin: [12, 12, 2],
            recipe,
            constraints: Constraints {
                material: Some((419, -1)),
                subtype: Some(-1),
                max_distance: 71,
            },
            excluded_items: vec![90, 7],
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
    let mut map = MapRegion {
        region,
        cells: vec![
            floor();
            region
                .volume()
                .map_err(|_| invalid("recipe fixture volume"))?
        ],
    };
    for &position in original.terrain().walls() {
        set(&mut map, position, wall())?;
    }
    let residual: BTreeSet<_> = original
        .furniture()
        .request()
        .slots
        .iter()
        .map(|slot| slot.target)
        .collect();
    for &position in &residual {
        set(&mut map, position, wall())?;
    }
    Ok(Fixture {
        input: json!({"schema":"dfmcp.query/1","query":{
            "kind":"room_excavation","world_folder":"region1","site":2,
            "room_layout":{"origin":[12,12,2],"template":template,
                "material":[419,-1],"subtype":-1,"max_distance":71},
            "excluded_items":[90,7]
        }}),
        original,
        map,
        residual,
    })
}

fn bedrooms() -> Result<Fixture> {
    fixture(
        Recipe::BedroomCluster {
            rooms: 2,
            room_size: [3, 3],
        },
        json!({"kind":"bedroom_cluster","rooms":2,"room_size":[3,3]}),
    )
}

fn original_from(result: &Value) -> Result<RoomIntent> {
    room_construction_request::parse(&result["room_request"].to_string())
}

fn layout_from(result: &Value) -> Result<Layout> {
    let raw = result["dig_request"]["blueprint"]
        .as_str()
        .ok_or_else(|| invalid("exported excavation blueprint absent"))?;
    let value: Value = serde_json::from_str(raw).map_err(|_| invalid("exported blueprint JSON"))?;
    assert_eq!(value["schema"], dfmcp_adapter::dig_blueprint::SCHEMA);
    let parts = value["parts"]
        .as_array()
        .ok_or_else(|| invalid("exported blueprint parts absent"))?
        .iter()
        .map(|part| {
            assert_eq!(part["shape"], "floor");
            Ok(BlueprintPart {
                origin: serde_json::from_value(part["region"]["origin"].clone())
                    .map_err(|_| invalid("exported blueprint origin"))?,
                size: serde_json::from_value(part["region"]["size"].clone())
                    .map_err(|_| invalid("exported blueprint size"))?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let layout = Layout::new(parts)?;
    assert_eq!(layout.canonical_bytes(), raw.as_bytes());
    Ok(layout)
}

fn output(
    source: &LiveSpatialState,
    context: &OperationContext,
    request: &Value,
    maximum_output_bytes: u64,
) -> Result<Value> {
    super::super::super::execute_with_output_budget(source, context, request, maximum_output_bytes)
}

fn native_parent(layout: Layout, original: RoomIntent, tick: u64) -> Result<BatchDefinition> {
    let region: DigRegion = *layout
        .regions()
        .first()
        .ok_or_else(|| invalid("native fixture region absent"))?;
    // Native bootstrap is separately decoded; a spatial survey never substitutes
    // for the later native capture or claims that this fixture dispatched effects.
    let mut raw = b"DFMDG016".to_vec();
    for value in [7u64, 1, tick] {
        raw.extend_from_slice(&value.to_be_bytes());
    }
    for value in [2u32, 128, 128, 16] {
        raw.extend_from_slice(&value.to_be_bytes());
    }
    for value in region.coordinates() {
        raw.extend_from_slice(&value.to_be_bytes());
    }
    raw.push(1);
    raw.extend_from_slice(&7u16.to_be_bytes());
    raw.extend_from_slice(b"region1");
    raw.extend_from_slice(&(region.halo_count() as u16).to_be_bytes());
    for _ in 0..region.halo_count() {
        raw.push(2);
        for value in [200u32, 0, 0, 0, 0, 0] {
            raw.extend_from_slice(&value.to_be_bytes());
        }
        raw.extend_from_slice(&10000u16.to_be_bytes());
        raw.extend_from_slice(&10000u16.to_be_bytes());
        raw.extend_from_slice(&[0, 0, 1]);
    }
    let bootstrap = DigObservation::decode(&raw)?;
    let binding = DigBinding::new(
        "127.0.0.1:5000"
            .parse()
            .map_err(|_| invalid("native fixture endpoint"))?,
        DigManifest {
            generation: 7,
            df_version: "df".into(),
            dfhack_version: "dfhack".into(),
        },
        &bootstrap,
        MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(127, 127, 15))?,
    )?;
    BatchDefinition::new_for_room(
        layout,
        binding,
        Digest32::of_bytes(b"recipe excavation independent native journal"),
        bootstrap,
        original,
    )
}

#[test]
fn all_four_recipes_retain_complete_originals_through_real_native_dig_parent_codecs() -> Result<()>
{
    for (recipe, template, slots) in [
        (
            Recipe::BedroomCluster {
                rooms: 2,
                room_size: [3, 3],
            },
            json!({"kind":"bedroom_cluster","rooms":2,"room_size":[3,3]}),
            2,
        ),
        (
            Recipe::OfficeCluster {
                rooms: 2,
                room_size: [2, 3],
            },
            json!({"kind":"office_cluster","rooms":2,"room_size":[2,3]}),
            2,
        ),
        (
            Recipe::Dormitory {
                bed_count: 4,
                columns: 2,
            },
            json!({"kind":"dormitory","bed_count":4,"columns":2}),
            4,
        ),
        (
            Recipe::DiningPairs {
                table_count: 3,
                columns: 2,
            },
            json!({"kind":"dining_pairs","table_count":3,"columns":2}),
            6,
        ),
    ] {
        let f = fixture(recipe, template)?;
        let (source, c) = state(f.map)?;
        assert!(
            source
                .operations_observation()
                .ok_or_else(|| invalid("fixture operations absent"))?
                .items
                .is_empty()
        );
        assert!(handles(&f.input));
        let result = query(&source, &c, &f.input)?;
        assert_eq!(result["status"], "excavation_proposed");
        assert_eq!(result["dig_request_available"], true);
        assert_eq!(result["residual"]["target_count"], f.residual.len());
        assert_eq!(original_from(&result)?, f.original);
        assert_eq!(
            result["room_intent_digest"],
            f.original.digest().to_string()
        );
        assert_eq!(
            result["furniture_request_digest"],
            f.original.furniture().digest().to_string()
        );
        assert_eq!(result["room_layout"]["slot_count"], slots);
        assert_eq!(
            result["room_layout"]["floor_count"],
            f.original.terrain().floors().len()
        );
        assert_eq!(
            result["room_layout"]["wall_count"],
            f.original.terrain().walls().len()
        );
        assert_eq!(
            result["room_layout"]["original_room_intent_digest"],
            result["room_intent_digest"]
        );
        assert_eq!(
            result["source_digest"],
            source
                .spatial_observation()
                .ok_or_else(|| invalid("fixture spatial source absent"))?
                .source_digest()?
                .to_string()
        );
        for field in [
            "geometry_is_observation",
            "excavation_performed",
            "room_assignment_created",
        ] {
            assert_eq!(result["room_layout"][field], false, "{field}");
        }
        for field in [
            "furniture_allocated",
            "room_completion_proven",
            "native_eligibility_proven",
            "mutation_authority_granted",
        ] {
            assert_eq!(result[field], false, "{field}");
        }
        let nested = room_construction_request::parse(
            result["dig_request"]["room_request"]
                .as_str()
                .ok_or_else(|| invalid("dig original absent"))?,
        )?;
        assert_eq!(nested.canonical_bytes(), f.original.canonical_bytes());
        let layout = layout_from(&result)?;
        assert_eq!(
            layout.targets().iter().copied().collect::<BTreeSet<_>>(),
            f.residual
        );
        layout.validate_room(&nested)?;
        let parent = native_parent(layout.clone(), nested, c.anchor.tick.get())?;
        assert!(parent.canonical_bytes().starts_with(b"DFMDBD02"));
        assert_eq!(parent.room(), Some(&f.original));
        assert_eq!(BatchDefinition::decode(&parent.canonical_bytes())?, parent);
        let mut different = result["room_request"].clone();
        different["furniture"]["excluded_items"] = json!([7, 90, 99]);
        let different = room_construction_request::parse(&different.to_string())?;
        let other = native_parent(layout, different, c.anchor.tick.get())?;
        assert_ne!(parent.id(), other.id());
        assert_ne!(parent.key(0)?, other.key(0)?);
    }
    Ok(())
}

#[test]
fn direct_recipe_and_explicit_original_have_identical_survey_and_execution_artifacts() -> Result<()>
{
    let f = bedrooms()?;
    let (source, c) = state(f.map)?;
    let recipe = query(&source, &c, &f.input)?;
    let explicit = query(
        &source,
        &c,
        &input(room_construction_request::request(&f.original)?),
    )?;
    for field in [
        "room_request",
        "room_intent_digest",
        "furniture_request_digest",
        "dig_request",
        "residual",
        "source",
        "source_digest",
        "terrain",
        "halo",
        "access",
    ] {
        assert_eq!(recipe[field], explicit[field], "{field}");
    }
    let compilation = recipe["compilation_work_units"]
        .as_u64()
        .ok_or_else(|| invalid("compilation charge absent"))?;
    assert!(compilation > 0);
    assert_eq!(recipe["room_layout"]["work_units"], compilation);
    assert_eq!(
        recipe["work_units"].as_u64(),
        explicit["work_units"].as_u64().map(|n| n + compilation)
    );
    // Both forms assess the same exact original against the same capture.
    assert_eq!(recipe["analysis_digest"], explicit["analysis_digest"]);
    assert!(explicit.get("room_layout").is_none());
    assert!(explicit.get("compilation_work_units").is_none());
    let mut recipe_common = recipe;
    let mut explicit_common = explicit;
    for result in [&mut recipe_common, &mut explicit_common] {
        let object = result
            .as_object_mut()
            .ok_or_else(|| invalid("query result object"))?;
        for field in [
            "room_layout",
            "compilation_work_units",
            "work_units",
            "analysis_digest",
        ] {
            object.remove(field);
        }
    }
    assert_eq!(recipe_common, explicit_common);
    Ok(())
}

#[test]
fn unknown_terrain_or_lost_required_walls_keep_the_complete_recipe_without_a_dig_subset()
-> Result<()> {
    let f = bedrooms()?;
    let target = *f
        .residual
        .first()
        .ok_or_else(|| invalid("residual absent"))?;
    let required_wall = *f
        .original
        .terrain()
        .walls()
        .first()
        .ok_or_else(|| invalid("required wall absent"))?;
    for (position, cell) in [
        (target, Cell::Hidden),
        (target, Cell::Unallocated),
        ([target[0], target[1], target[2] + 1], Cell::Hidden),
        (required_wall, floor()),
    ] {
        let mut map = f.map.clone();
        set(&mut map, position, cell)?;
        let (source, c) = state(map)?;
        let result = query(&source, &c, &f.input)?;
        assert_eq!(result["status"], "blocked");
        assert_eq!(result["dig_request_available"], false);
        assert!(result["dig_request"].is_null());
        assert!(result["blocker_count"].as_u64().is_some_and(|n| n > 0));
        assert_eq!(original_from(&result)?, f.original);
        assert_eq!(result["room_layout"]["slot_count"], 2);
        assert_eq!(result["furniture_allocated"], false);
        assert_eq!(result["room_completion_proven"], false);
    }
    let mut map = f.map;
    for &target in &f.residual {
        set(&mut map, target, floor())?;
    }
    let (source, c) = state(map)?;
    let result = query(&source, &c, &f.input)?;
    assert_eq!(result["status"], "terrain_shapes_satisfied_at_sample");
    assert_eq!(result["residual"]["target_count"], 0);
    assert_eq!(result["access"]["all_reachable"], true);
    assert!(result["dig_request"].is_null());
    assert_eq!(original_from(&result)?, f.original);
    assert_eq!(result["furniture_allocated"], false);
    assert_eq!(result["room_completion_proven"], false);
    Ok(())
}

#[test]
fn constraints_exclusions_and_default_aliases_retain_one_canonical_original() -> Result<()> {
    let f = bedrooms()?;
    let (source, c) = state(f.map)?;
    let constrained = query(&source, &c, &f.input)?;
    let retained = original_from(&constrained)?;
    assert_eq!(retained.furniture().request().excluded_items, vec![7, 90]);
    for slot in &retained.furniture().request().slots {
        assert_eq!(slot.material, Some((419, -1)));
        assert_eq!(slot.subtype, Some(-1));
        assert_eq!(slot.max_distance, 71);
    }
    let mut reordered = f.input.clone();
    reordered["query"]["excluded_items"] = json!([7, 90]);
    assert_eq!(query(&source, &c, &reordered)?, constrained);
    let mut defaults = f.input;
    defaults["query"]
        .as_object_mut()
        .ok_or_else(|| invalid("query object"))?
        .remove("excluded_items");
    let layout = defaults["query"]["room_layout"]
        .as_object_mut()
        .ok_or_else(|| invalid("recipe object"))?;
    for field in ["material", "subtype", "max_distance"] {
        layout.remove(field);
    }
    let default_result = query(&source, &c, &defaults)?;
    defaults["query"]["excluded_items"] = json!([]);
    defaults["query"]["room_layout"]["material"] = Value::Null;
    defaults["query"]["room_layout"]["subtype"] = Value::Null;
    defaults["query"]["room_layout"]["max_distance"] = json!(65532);
    assert_eq!(query(&source, &c, &defaults)?, default_result);
    assert_ne!(
        default_result["room_intent_digest"],
        constrained["room_intent_digest"]
    );
    assert_eq!(default_result["residual"], constrained["residual"]);
    Ok(())
}

#[test]
fn recipe_and_original_modes_refuse_mixing_nulls_unknown_fields_and_native_bounds() -> Result<()> {
    let f = bedrooms()?;
    let (source, c) = state(f.map)?;
    let explicit = input(room_construction_request::request(&f.original)?);
    for original in [Value::Null, explicit["query"]["room_request"].clone()] {
        let mut mixed = f.input.clone();
        mixed["query"]["room_request"] = original;
        assert!(query(&source, &c, &mixed).is_err());
    }
    for (field, value) in [
        ("world_folder", Value::Null),
        ("world_folder", json!("region1")),
        ("site", Value::Null),
        ("site", json!(2)),
        ("room_layout", Value::Null),
        ("room_layout", f.input["query"]["room_layout"].clone()),
        ("excluded_items", Value::Null),
        ("excluded_items", json!([])),
    ] {
        let mut mixed = explicit.clone();
        mixed["query"][field] = value;
        assert!(query(&source, &c, &mixed).is_err(), "{field}");
    }
    for field in ["world_folder", "site", "room_layout"] {
        let mut missing = f.input.clone();
        missing["query"]
            .as_object_mut()
            .ok_or_else(|| invalid("query object"))?
            .remove(field);
        assert!(query(&source, &c, &missing).is_err(), "{field}");
        let mut null = f.input.clone();
        null["query"][field] = Value::Null;
        assert!(query(&source, &c, &null).is_err(), "{field}");
    }
    for (field, value) in [
        ("excluded_items", Value::Null),
        ("excluded_items", json!([7, 7])),
        ("excluded_items", json!([u32::MAX])),
        ("world_folder", json!("")),
        ("site", json!(u64::from(u32::MAX) + 1)),
        ("origin_grid", json!([1, 1])),
        ("sequence_deliveries", json!(true)),
        ("allow_dig", json!(true)),
        (
            "room_layout",
            json!([[12,12,2],
            {"kind":"bedroom_cluster","rooms":2,"room_size":[3,3]},
            [419,-1],-1,71]),
        ),
    ] {
        let mut invalid_request = f.input.clone();
        invalid_request["query"][field] = value;
        assert!(query(&source, &c, &invalid_request).is_err(), "{field}");
    }
    for (field, value) in [
        ("origin", json!([12, 12])),
        ("origin", json!([12.0, 12, 2])),
        ("origin", json!([0, 0, 2])),
        ("origin", json!([32768, 12, 2])),
        ("origin", json!([127, 12, 2])),
        ("origin_grid", json!([1, 1])),
        ("max_distance", Value::Null),
        ("max_distance", json!(65533)),
        ("material", json!([419])),
        ("material", json!([419, -2])),
        ("subtype", json!(-2)),
        ("template", Value::Null),
    ] {
        let mut invalid_request = f.input.clone();
        invalid_request["query"]["room_layout"][field] = value;
        assert!(query(&source, &c, &invalid_request).is_err(), "{field}");
    }
    for (field, value) in [
        ("rooms", json!(0)),
        ("rooms", json!(25)),
        ("rooms", Value::Null),
        ("room_size", json!([1, 2])),
        ("room_size", json!([255, 255])),
        ("room_size", json!([256, 3])),
        ("room_size", json!([3, 3, 3])),
        ("kind", json!("dining_hall")),
        ("columns", json!(2)),
    ] {
        let mut invalid_request = f.input.clone();
        invalid_request["query"]["room_layout"]["template"][field] = value;
        assert!(query(&source, &c, &invalid_request).is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn compilation_source_and_residual_assessment_share_one_exact_work_ceiling() -> Result<()> {
    let f = bedrooms()?;
    let (source, c) = state(f.map)?;
    let result = query(&source, &c, &f.input)?;
    let charge = |field| {
        result[field]
            .as_u64()
            .ok_or_else(|| invalid("missing logical work charge"))
    };
    let compilation = charge("compilation_work_units")?;
    let source_work = charge("source_work_units")?;
    let assessment = charge("assessment_work_units")?;
    let total = charge("work_units")?;
    assert!(compilation > 0 && source_work > 0 && assessment > 0);
    assert_eq!(total, compilation + source_work + assessment);
    assert!(total < room_excavation::MAX_WORK);
    for allowance in [
        0,
        compilation - 1,
        compilation,
        compilation + source_work,
        total - 1,
    ] {
        let mut limited = f.input.clone();
        limited["query"]["max_work"] = json!(allowance);
        assert!(
            matches!(query(&source, &c, &limited),
                Err(error) if error.code == ErrorCode::BudgetExceeded),
            "allowance {allowance}"
        );
    }
    let mut exact = f.input;
    exact["query"]["max_work"] = json!(total);
    let admitted = query(&source, &c, &exact)?;
    assert_eq!(admitted["work_units"], total);
    for field in ["room_request", "dig_request", "residual"] {
        assert_eq!(admitted[field], result[field], "{field}");
    }
    Ok(())
}

#[test]
fn complete_output_and_source_admission_remain_distinct_and_atomic() -> Result<()> {
    let f = bedrooms()?;
    let map_cells = f.map.cells.len() as u64;
    let (source, c) = state(f.map)?;
    let result = query(&source, &c, &f.input)?;
    let bytes = result.to_string().len() as u64;
    assert_eq!(output(&source, &c, &f.input, bytes)?, result);
    assert!(matches!(output(&source, &c, &f.input, bytes - 1),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    let source_bytes = map_cells * 80 + 4096;
    assert!(bytes < source_bytes);
    let mut small = c.clone();
    small.budget.max_bytes = source_bytes - 1;
    assert!(matches!(output(&source, &small, &f.input, bytes),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    small = c.clone();
    small.budget.max_entities = (map_cells - 1) as u32;
    assert!(matches!(query(&source, &small, &f.input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    small = c.clone();
    small.budget.max_output_tokens = 1;
    assert!(matches!(query(&source, &small, &f.input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    assert_eq!(
        query(&source, &c, &f.input)?["analysis_digest"],
        result["analysis_digest"]
    );
    Ok(())
}

#[test]
fn current_authority_exact_fortress_and_stale_sources_apply_before_any_handoff() -> Result<()> {
    let f = bedrooms()?;
    let (source, c) = state(f.map.clone())?;
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(matches!(query(&source, &denied, &f.input),
            Err(error) if error.code == ErrorCode::CapabilityDenied));
    denied = c.clone();
    denied.cancellation_requested = true;
    assert!(matches!(query(&source, &denied, &f.input),
            Err(error) if error.code == ErrorCode::CancellationRequested));
    for (field, value) in [("world_folder", json!("different")), ("site", json!(3))] {
        let mut changed = f.input.clone();
        changed["query"][field] = value;
        assert!(
            matches!(query(&source, &c, &changed),
                Err(error) if error.code == ErrorCode::StaleAnchor),
            "{field}"
        );
    }
    let mut anchored = f.input.clone();
    anchored["expected_anchor"] = json!({});
    assert!(matches!(query(&source, &c, &anchored),
            Err(error) if error.code == ErrorCode::StaleAnchor));
    anchored["expected_anchor"] = anchor_json(c.anchor);
    assert_eq!(
        query(&source, &c, &anchored)?["anchor"],
        anchor_json(c.anchor)
    );
    let mut changed_map = f.map;
    changed_map.cells[0] = Cell::Hidden;
    let (changed_source, _) = state(changed_map)?;
    assert!(matches!(query(&changed_source, &c, &f.input),
            Err(error) if error.code == ErrorCode::StaleAnchor));
    assert_eq!(
        source
            .snapshot()
            .ok_or_else(|| invalid("source snapshot absent"))?
            .anchor(),
        c.anchor
    );
    Ok(())
}
