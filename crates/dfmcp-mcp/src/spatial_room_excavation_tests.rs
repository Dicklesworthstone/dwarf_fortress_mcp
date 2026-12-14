use super::super::{execute as query, handles, schema};
use super::*;

#[path = "spatial_room_recipe_excavation_tests.rs"]
mod recipe_tests;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_operations::{LiveOperationsObservation, OperationsProfile};
use dfmcp_adapter::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{CapabilityGrant, CapabilityScope, ErrorCode, RequestId, SessionId, WorkBudget};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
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
fn set(map: &mut MapRegion, p: [u32; 3], cell: Cell) -> Result<()> {
    let i = map
        .region
        .index(p)
        .ok_or_else(|| invalid("fixture position"))?;
    map.cells[i] = cell;
    Ok(())
}
fn terrain() -> Result<MapRegion> {
    let mut map = MapRegion {
        region: Region {
            origin: [8, 8, 1],
            size: [8, 8, 3],
        },
        cells: vec![floor(); 192],
    };
    for p in [[9, 10, 2], [10, 10, 2], [11, 10, 2]] {
        set(&mut map, p, wall())?;
    }
    Ok(map)
}
fn state(map: MapRegion) -> Result<(LiveSpatialState, OperationContext)> {
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "df".into(),
            dfhack_version: "dfhack".into(),
            year: 105,
            year_tick: 3,
            paused: true,
            site_id: 2,
            world_folder: "region1".into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: 100,
        buildings: Vec::new(),
        items: Vec::new(),
        attachments: Vec::new(),
    };
    let terrain = LiveMapObservation {
        bridge_generation: 7,
        df_version: "df".into(),
        dfhack_version: "dfhack".into(),
        year: 105,
        year_tick: 3,
        paused: true,
        site_id: 2,
        world_folder: "region1".into(),
        map_dimensions: [128, 128, 16],
        map,
    };
    let mut bytes = b"DFMS1600".to_vec();
    for part in [
        operations.encode_profile(OperationsProfile::PagedV1_4)?,
        terrain.encode_payload()?,
    ] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&part);
    }
    let mut state = LiveSpatialState::default();
    state.publish(LiveSpatialObservation::decode_payload(
        &bytes,
        7,
        "df".into(),
        "dfhack".into(),
    )?)?;
    let anchor = state
        .snapshot()
        .ok_or_else(|| invalid("fixture snapshot"))?
        .anchor();
    let c = OperationContext {
        session_id: SessionId::new(3),
        request_id: RequestId::new(1),
        anchor,
        budget: WorkBudget {
            max_wall_millis: 30_000,
            max_entities: 100_000,
            max_bytes: 1_048_576,
            max_output_tokens: 16_384,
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
    Ok((state, c))
}
fn room() -> Value {
    json!({"schema":"dfmcp.room-construction-request/2","entrance":[11,11,2],
        "terrain":{"region":{"origin":[9,10,2],"size":[3,2,1]},"floors":[[10,10,2],[11,10,2],[11,11,2]],"walls":[[9,10,2]]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":[{"name":"bed","kind":"bed","target":[10,10,2],"material":[0,1],"subtype":-1,"max_distance":100,"after":[]}],"excluded_items":[31]}})
}
fn input(room: Value) -> Value {
    json!({"schema":"dfmcp.query/1","query":{"kind":"room_excavation","room_request":room.to_string()}})
}

#[test]
fn exports_exact_residual_and_unchanged_original_without_furniture_stock() -> Result<()> {
    let (state, c) = state(terrain()?)?;
    let request = input(room());
    assert!(handles(&request));
    let out = query(&state, &c, &request)?;
    assert_eq!(out["status"], "excavation_proposed");
    assert_eq!(out["residual"]["target_count"], 2);
    assert_eq!(out["residual"]["floor_mask"], "06");
    assert_eq!(out["terrain"]["floors"]["matched"], 1);
    assert_eq!(out["terrain"]["walls"]["matched"], 1);
    let original = room_construction_request::parse(&room().to_string())?;
    assert_eq!(out["room_intent_digest"], original.digest().to_string());
    let retained = room_construction_request::parse(
        out["dig_request"]["room_request"]
            .as_str()
            .ok_or_else(|| invalid("exported original"))?,
    )?;
    assert_eq!(retained, original);
    let blueprint: Value = serde_json::from_str(
        out["dig_request"]["blueprint"]
            .as_str()
            .ok_or_else(|| invalid("exported blueprint"))?,
    )
    .map_err(|_| invalid("blueprint JSON"))?;
    assert_eq!(
        blueprint["parts"],
        json!([{"region":{"origin":[10,10,2],"size":[2,1,1]},"shape":"floor"}])
    );
    for field in [
        "native_eligibility_proven",
        "mutation_authority_granted",
        "furniture_allocated",
        "room_completion_proven",
        "commit_compatible",
        "reservation_created",
    ] {
        assert_eq!(out[field], false, "{field}");
    }
    assert_eq!(query(&state, &c, &request)?, out);
    let mut equivalent = room();
    equivalent["terrain"]["floors"] = json!([[11, 11, 2], [11, 10, 2], [10, 10, 2]]);
    assert_eq!(query(&state, &c, &input(equivalent))?, out);
    Ok(())
}

#[test]
fn wall_or_halo_failure_withholds_whole_residual_and_preserves_original() -> Result<()> {
    for (p, cell) in [
        ([9, 10, 2], Cell::Hidden),
        ([9, 10, 2], floor()),
        ([10, 10, 3], Cell::Hidden),
        ([11, 10, 2], Cell::Unallocated),
    ] {
        let mut map = terrain()?;
        set(&mut map, p, cell)?;
        let (state, c) = state(map)?;
        let out = query(&state, &c, &input(room()))?;
        assert_eq!(out["status"], "blocked");
        assert_eq!(out["dig_request_available"], false);
        assert!(out["dig_request"].is_null());
        assert!(out["blocker_count"].as_u64().is_some_and(|n| n > 0));
        assert_eq!(
            out["room_request"]["terrain"]["floors"],
            room()["terrain"]["floors"]
        );
        assert_eq!(
            out["room_request"]["terrain"]["walls"],
            room()["terrain"]["walls"]
        );
    }
    Ok(())
}

#[test]
fn matching_shapes_never_create_an_empty_dig_batch_or_claim_a_finished_room() -> Result<()> {
    let mut map = terrain()?;
    set(&mut map, [10, 10, 2], floor())?;
    set(&mut map, [11, 10, 2], floor())?;
    let (state, c) = state(map)?;
    let out = query(&state, &c, &input(room()))?;
    assert_eq!(out["status"], "terrain_shapes_satisfied_at_sample");
    assert_eq!(out["residual"]["target_count"], 0);
    assert!(out["dig_request"].is_null());
    assert_eq!(out["terrain"]["terrain_matched"], true);
    assert_eq!(out["access"]["all_reachable"], true);
    assert_eq!(out["room_completion_proven"], false);
    assert_eq!(out["furniture_allocated"], false);
    Ok(())
}

#[test]
fn strict_original_codec_current_authority_and_complete_budgets_apply() -> Result<()> {
    let (state, c) = state(terrain()?)?;
    let raw = room().to_string();
    for changed in [
        raw.replace("\"site\":2", "\"site\":2,\"site\":2"),
        raw.replace("\"target\":[10,10,2]", "\"target\":[10.0,10,2]"),
        raw.replace("\"entrance\":[11,11,2]", "\"entrance\":null"),
    ] {
        let mut request = input(room());
        request["query"]["room_request"] = json!(changed);
        assert!(query(&state, &c, &request).is_err());
    }
    let mut wrong = room();
    wrong["furniture"]["world_folder"] = json!("different");
    assert!(matches!(query(&state,&c,&input(wrong)),Err(e) if e.code==ErrorCode::StaleAnchor));
    let mut small = input(room());
    small["query"]["max_work"] = json!(1);
    assert!(matches!(query(&state,&c,&small),Err(e) if e.code==ErrorCode::BudgetExceeded));
    let mut output = c.clone();
    output.budget.max_output_tokens = 16;
    assert!(
        matches!(query(&state,&output,&input(room())),Err(e) if e.code==ErrorCode::BudgetExceeded)
    );
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(query(&state, &denied, &input(room())).is_err());
    denied = c.clone();
    denied.cancellation_requested = true;
    assert!(query(&state, &denied, &input(room())).is_err());
    let mut stale = input(room());
    stale["expected_anchor"] = json!({"tick":0});
    assert!(matches!(query(&state,&c,&stale),Err(e) if e.code==ErrorCode::StaleAnchor));
    let discovery = schema()?;
    assert!(
        discovery["$defs"]["query"]["oneOf"]
            .as_array()
            .is_some_and(|variants| variants
                .iter()
                .any(|v| v["properties"]["kind"]["const"] == "room_excavation"))
    );
    Ok(())
}

#[test]
fn source_admission_keeps_its_allowance_after_packet_and_watch_reservations() -> Result<()> {
    let (state, c) = state(terrain()?)?;
    let out = super::super::execute_with_output_budget(&state, &c, &input(room()), 16_384)?;
    assert_eq!(out["status"], "excavation_proposed");
    assert!(out.to_string().len() <= 16_384);
    assert!(
        matches!(super::super::execute_with_output_budget(&state,&c,&input(room()),128),
        Err(e) if e.code==ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn a_large_original_with_one_residual_never_advertises_an_unusable_dig_request() -> Result<()> {
    let mut map = MapRegion {
        region: Region {
            origin: [9, 9, 1],
            size: [34, 14, 3],
        },
        cells: vec![floor(); 34 * 14 * 3],
    };
    set(&mut map, [10, 10, 2], wall())?;
    let (state, c) = state(map)?;
    let names = (0..32)
        .map(|i| format!("b{i:02}{}", "x".repeat(45)))
        .collect::<Vec<_>>();
    let slots = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            json!({
                "name":name,"kind":"bed","target":[10 + i as u32,10,2],
                "material":[0,1],"subtype":-1,"max_distance":100,
                "after":if i == 0 {Vec::<&str>::new()} else {vec![names[i - 1].as_str()]}
            })
        })
        .collect::<Vec<_>>();
    let floors = (10..22)
        .flat_map(|y| (10..42).map(move |x| [x, y, 2]))
        .collect::<Vec<_>>();
    let original = json!({"schema":"dfmcp.room-construction-request/2","entrance":[10,11,2],
        "terrain":{"region":{"origin":[10,10,2],"size":[32,12,1]},"floors":floors,"walls":[]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":slots,"excluded_items":(2_000_000_000u32..2_000_000_646).collect::<Vec<_>>()}});
    // Both the original room and its single residual are individually valid.
    // The composed export must preserve the full original or withhold the
    // wrapper; the survey may not advertise something native intake refuses.
    let room = room_construction_request::parse(&original.to_string())?;
    assert!(room.furniture().canonical_bytes().len() <= 16 * 1024);
    let out = query(&state, &c, &input(original))?;
    assert_eq!(out["status"], "dig_intake_capacity_exceeded");
    assert_eq!(out["assessment_status"], "excavation_proposed");
    assert_eq!(out["residual"]["target_count"], 1);
    assert_eq!(out["dig_request_available"], false);
    assert!(out["dig_request"].is_null());
    assert_eq!(out["dig_intake_blocker"]["original_reduced"], false);
    assert_eq!(
        out["dig_intake_blocker"]["maximum_json_bytes"],
        room_construction_request::MAX_DIG_PAIR_BYTES
    );
    assert!(
        out["dig_intake_blocker"]["required_json_bytes"]
            .as_u64()
            .is_some_and(|n| n > room_construction_request::MAX_DIG_PAIR_BYTES as u64)
    );
    assert_eq!(out["room_intent_digest"], room.digest().to_string());
    assert_eq!(
        room_construction_request::parse(&out["room_request"].to_string())?,
        room
    );
    assert_eq!(out["room_completion_proven"], false);
    Ok(())
}
