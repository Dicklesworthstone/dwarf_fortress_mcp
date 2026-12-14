use super::super::{execute as query, execute_with_output_budget, handles, schema};
use super::*;
#[path = "spatial_room_recipe_stock_tests.rs"]
mod recipe_tests;
use dfmcp_adapter::live_jobs::{LiveJob, LiveJobObservation};
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use dfmcp_adapter::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_adapter::semantic_work_orders::{InventoryBaselineProjection, InventoryQuantityPolicy};
use dfmcp_adapter::work_orders::WorkOrderRecipe;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, ErrorCode, MapCoord, RequestId, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use dfmcp_world::{EntityKind, EvidenceCoverage, EvidencePolicy};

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

fn source(
    raw: LiveOperationsObservation,
    hidden: bool,
) -> Result<(LiveSpatialState, OperationContext)> {
    let cell = if hidden {
        Cell::Hidden
    } else {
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
    };
    let terrain = LiveMapObservation {
        bridge_generation: 7,
        df_version: "df".into(),
        dfhack_version: "dfhack".into(),
        year: 0,
        year_tick: 120,
        paused: raw.jobs.paused,
        site_id: 2,
        world_folder: "region1".into(),
        map_dimensions: [128, 128, 16],
        map: MapRegion {
            region: Region {
                origin: [8, 8, 2],
                size: [12, 6, 1],
            },
            cells: vec![cell; 72],
        },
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
        7,
        "df".into(),
        "dfhack".into(),
    )?)?;
    let anchor = dfmcp_adapter::live_spatial::SpatialStateView::snapshot(&state)
        .ok_or_else(|| invalid("stock fixture snapshot absent"))?
        .anchor();
    let context = OperationContext {
        session_id: SessionId::new(3),
        request_id: RequestId::new(1),
        anchor,
        budget: WorkBudget {
            max_wall_millis: 30_000,
            max_entities: 100_000,
            max_bytes: 8 * 1024 * 1024,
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

fn original(kinds: &[&str]) -> Value {
    let slots = kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            json!({
                "name":format!("slot{index}"),"kind":kind,"target":[10+index,10,2],
                "material":null,"subtype":null,"max_distance":10,
                "after":if index==0 {Vec::new()} else {vec![format!("slot{}",index-1)]}
            })
        })
        .collect::<Vec<_>>();
    json!({"schema":"dfmcp.room-construction-request/2","entrance":[10,11,2],
        "terrain":{"region":{"origin":[9,10,2],"size":[10,2,1]},
            "floors":(10..19).flat_map(|x|[[x,10,2],[x,11,2]]).collect::<Vec<_>>(),
            "walls":[[9,10,2],[9,11,2]]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":slots,"excluded_items":[]}})
}

fn input(room: &Value) -> Value {
    json!({"schema":"dfmcp.query/1","query":{"kind":"room_stock","room_request":room.to_string()}})
}
fn selection() -> Value {
    json!({"expected_observation":"11".repeat(32),"units":["101"],
        "deadline_tick":1120,"poll_interval_ticks":5,"stable_samples":2})
}
fn row<'a>(result: &'a Value, kind: &str) -> Result<&'a Value> {
    result["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["kind"] == kind))
        .ok_or_else(|| invalid("stock assessment row absent"))
}
fn same_original(result: &Value, requested: &Value) -> Result<()> {
    let before = room_construction_request::parse(&requested.to_string())?;
    let after = room_construction_request::parse(&result["room_request"].to_string())?;
    assert_eq!(before, after);
    assert_eq!(result["room_intent_digest"], before.digest().to_string());
    assert_eq!(
        result["furniture_request_digest"],
        before.furniture().digest().to_string()
    );
    Ok(())
}

#[test]
fn complete_original_shortages_export_one_cross_plugin_census_pinned_native_request() -> Result<()>
{
    let raw = operations(vec![item(1, "BED", [9, 10, 2])]);
    let inventory = raw.source_digest()?;
    let census = raw.inventory_census_digest()?;
    let (state, c) = source(raw.clone(), false)?;
    let room = original(&["bed", "bed", "chair", "chair"]);
    let mut request = input(&room);
    request["query"]["production"] = selection();
    assert!(handles(&request));
    let out = query(&state, &c, &request)?;
    same_original(&out, &room)?;
    assert_eq!(out["inventory_source_digest"], inventory.to_string());
    assert_eq!(out["inventory_census_digest"], census.to_string());
    assert_ne!(out["source_digest"], out["inventory_source_digest"]);
    assert_eq!(row(&out, "bed")?["additional_needed"], 1);
    assert_eq!(row(&out, "chair")?["additional_needed"], 2);
    assert_eq!(out["production_status"], "ready_for_separate_review");
    assert_eq!(out["production_request_available"], true);
    let proposed = &out["production_request"];
    assert_eq!(
        proposed["expected_inventory_census_digest"],
        census.to_string()
    );
    assert!(proposed.get("expected_inventory_source_digest").is_none());
    assert_eq!(proposed["expected_observation"], "11".repeat(32));
    assert_eq!(proposed["quantity_policy"], "available_furniture");
    assert_eq!(proposed["labor"], "CARPENTER");
    assert_eq!(proposed["assign_labor"], false);
    assert_eq!(
        proposed["targets"],
        json!([
            {"recipe":"wooden_bed","minimum_stack_units":2,"max_order_amount":100},
            {"recipe":"wooden_chair","minimum_stack_units":2,"max_order_amount":100}
        ])
    );
    let parsed = crate::live_production_runtime::StockTargetsRequest::parse(&proposed.to_string())?;
    assert_eq!(parsed.inventory_source_digest()?, None);
    assert_eq!(parsed.inventory_census_digest()?, Some(census));
    // Real spatial and native operations plugins have independent generations.
    // The shared census matches without forging either plugin's source identity.
    let mut native_raw = raw;
    native_raw.jobs.bridge_generation = 99;
    let native_inventory = native_raw.source_digest()?;
    assert_ne!(native_inventory, inventory);
    assert_eq!(native_raw.inventory_census_digest()?, census);
    // The real consumer receives independently issued fixture evidence. The
    // query itself never grants this inventory qualification policy.
    let mut native = c.clone();
    native.budget.max_bytes = 256 * 1024 * 1024;
    native.grants.push(CapabilityGrant {
        capability: Capability::Observe,
        scope: CapabilityScope::default(),
        max_risk: RiskTier::ReadOnly,
        expires_at_tick: None,
        remaining_uses: None,
    });
    let projection = InventoryBaselineProjection::new_with_quantity_policy(
        native.anchor,
        native_raw,
        InventoryQuantityPolicy::AvailableFurniture,
        &native,
    )?;
    for (recipe, target, amount) in [
        (WorkOrderRecipe::WoodenBed, 2, 1),
        (WorkOrderRecipe::WoodenChair, 2, 2),
    ] {
        let mut policy = EvidencePolicy::at(projection.snapshot().anchor());
        policy.paused = true;
        policy
            .entity_kinds
            .insert(EntityKind::Item, EvidenceCoverage::Complete);
        policy.sources = projection.observed_sources();
        policy.sources.extend(projection.certified_sources());
        let assessment = projection.stock_target(recipe, target, 100, policy, &native)?;
        assert_eq!(assessment.amount(), Some(amount));
        assert_eq!(assessment.source_digest(), native_inventory);
    }
    for flag in [
        "mutation_authority_granted",
        "native_eligibility_proven",
        "worker_selection_verified",
        "production_attribution_proven",
        "terrain_checked",
        "routes_checked",
        "reservation_created",
        "room_completion_proven",
    ] {
        assert_eq!(out[flag], false, "{flag}");
    }
    assert_eq!(out["native_captures"], 0);
    assert_eq!(query(&state, &c, &request)?, out);
    Ok(())
}

#[test]
fn complete_native_baseline_offsets_excluded_and_distant_available_items() -> Result<()> {
    let raw = operations(vec![
        item(1, "BED", [9, 10, 2]),
        item(2, "BED", [10, 10, 2]),
        item(3, "BED", [90, 90, 2]),
    ]);
    let (state, c) = source(raw, false)?;
    let mut room = original(&["bed", "bed"]);
    room["furniture"]["excluded_items"] = json!([2]);
    let out = query(&state, &c, &input(&room))?;
    let bed = row(&out, "bed")?;
    assert_eq!(bed["available_units"], 3);
    assert_eq!(bed["maximum_assignable"], 1);
    assert_eq!(bed["additional_needed"], 1);
    assert_eq!(bed["minimum_stack_units"], 4);
    assert_eq!(out["production_targets_available"], true);
    assert_eq!(out["production_request"], Value::Null);
    assert_eq!(out["production_status"], "worker_selection_required");
    same_original(&out, &room)?;
    Ok(())
}

#[test]
fn deficient_hard_constraints_block_the_complete_proposal_without_erasing_diagnostics() -> Result<()>
{
    let (state, c) = source(operations(Vec::new()), false)?;
    let mut room = original(&["bed", "chair"]);
    room["furniture"]["slots"][0]["material"] = json!([419, 0]);
    let mut request = input(&room);
    request["query"]["production"] = selection();
    let out = query(&state, &c, &request)?;
    assert_eq!(out["production_status"], "blocked");
    assert_eq!(row(&out, "bed")?["additional_needed"], 1);
    assert_eq!(row(&out, "chair")?["additional_needed"], 1);
    assert_eq!(out["production_targets"], json!([]));
    assert_eq!(out["production_request"], Value::Null);
    assert!(
        !out["blockers"]
            .as_array()
            .ok_or_else(|| invalid("blockers missing"))?
            .is_empty()
    );
    same_original(&out, &room)?;
    let (matched, c) = source(operations(vec![item(1, "BED", [10, 10, 2])]), false)?;
    let out = query(&matched, &c, &request)?;
    assert_eq!(
        out["production_request"]["targets"],
        json!([
            {"recipe":"wooden_chair","minimum_stack_units":1,"max_order_amount":100}
        ])
    );
    same_original(&out, &room)?;
    Ok(())
}

#[test]
fn complete_stock_never_orders_again_or_confuses_hidden_terrain_with_a_shortage() -> Result<()> {
    let (state, c) = source(operations(vec![item(1, "BED", [10, 10, 2])]), true)?;
    let room = original(&["bed"]);
    let mut request = input(&room);
    request["query"]["production"] = selection();
    let out = query(&state, &c, &request)?;
    assert_eq!(row(&out, "bed")?["additional_needed"], 0);
    assert_eq!(out["production_status"], "not_needed");
    assert_eq!(out["production_targets"], json!([]));
    assert_eq!(out["production_request"], Value::Null);
    assert_eq!(out["terrain_checked"], false);
    assert_eq!(out["room_completion_proven"], false);
    same_original(&out, &room)?;
    Ok(())
}

#[test]
fn explicit_finite_limit_blocks_every_target_and_assignment_changes_only_the_new_review()
-> Result<()> {
    let (state, c) = source(operations(Vec::new()), false)?;
    let room = original(&["bed", "bed", "chair"]);
    let mut request = input(&room);
    request["query"]["production"] = selection();
    request["query"]["production"]["max_order_amount"] = json!(1);
    let limited = query(&state, &c, &request)?;
    assert_eq!(limited["production_status"], "blocked");
    assert_eq!(limited["production_request"], Value::Null);
    assert_eq!(limited["production_targets"], json!([]));
    assert!(
        limited["blockers"]
            .as_array()
            .ok_or_else(|| invalid("blockers missing"))?
            .iter()
            .any(|row| row["reason"] == "finite_order_limit_exceeded")
    );
    request["query"]["production"]["max_order_amount"] = json!(2);
    let plain = query(&state, &c, &request)?;
    request["query"]["production"]["assign_labor"] = json!(true);
    let assigned = query(&state, &c, &request)?;
    assert_eq!(assigned["production_request"]["assign_labor"], true);
    assert_eq!(plain["assessment_digest"], assigned["assessment_digest"]);
    assert_ne!(plain["analysis_digest"], assigned["analysis_digest"]);
    assert_eq!(
        assigned["production_request"]["targets"][0]["max_order_amount"],
        2
    );
    same_original(&assigned, &room)?;
    Ok(())
}

#[test]
fn malformed_selections_overrides_and_originals_never_export_a_production_request() -> Result<()> {
    let (state, c) = source(operations(Vec::new()), false)?;
    let base = input(&original(&["bed"]));
    for bad in [Value::Null, json!([]), json!("selection")] {
        let mut request = base.clone();
        request["query"]["production"] = bad;
        assert!(query(&state, &c, &request).is_err());
    }
    for (field, bad) in [
        ("expected_observation", json!("00".repeat(32))),
        ("expected_observation", json!("AA".repeat(32))),
        ("units", json!([])),
        ("units", json!(["01"])),
        ("units", json!(["1", "1"])),
        ("units", json!(["18446744073709551616"])),
        ("units", json!([1])),
        ("assign_labor", Value::Null),
        ("assign_labor", json!(1)),
        ("deadline_tick", json!(120)),
        ("deadline_tick", json!(u64::MAX)),
        ("deadline_tick", json!(125)),
        ("stable_samples", json!(0)),
        ("poll_interval_ticks", json!(0)),
        ("max_order_amount", json!(0)),
        ("max_order_amount", json!(101)),
        ("labor", json!("MINING")),
        ("quantity_policy", json!("all_observed_type_stack_units")),
        ("targets", json!([])),
        ("expected_inventory_source_digest", json!("11".repeat(32))),
        ("expected_inventory_census_digest", json!("11".repeat(32))),
    ] {
        let mut request = base.clone();
        request["query"]["production"] = selection();
        request["query"]["production"][field] = bad;
        assert!(query(&state, &c, &request).is_err(), "{request}");
    }
    for field in [
        "slots",
        "excluded_items",
        "room_layout",
        "world_folder",
        "site",
        "room_terrain",
    ] {
        let mut request = base.clone();
        request["query"][field] = Value::Null;
        assert!(query(&state, &c, &request).is_err(), "{field}");
    }
    let mut duplicate = base.clone();
    let raw = original(&["bed"])
        .to_string()
        .replace("\"site\":2", "\"site\":2,\"site\":2");
    duplicate["query"]["room_request"] = json!(raw);
    assert!(query(&state, &c, &duplicate).is_err());
    Ok(())
}

#[test]
fn current_authority_complete_work_and_whole_output_are_required() -> Result<()> {
    let unrelated = (1..=80).map(|id| item(id, "BOULDER", [9, 9, 2])).collect();
    let (state, c) = source(operations(unrelated), false)?;
    let request = input(&original(&["bed", "chair"]));
    let out = query(&state, &c, &request)?;
    let size = out.to_string().len() as u64;
    assert_eq!(execute_with_output_budget(&state, &c, &request, size)?, out);
    assert_eq!(
        execute_with_output_budget(&state, &c, &request, size - 1)
            .unwrap_err()
            .code,
        ErrorCode::BudgetExceeded
    );
    assert!(
        out["source_bytes"]
            .as_u64()
            .is_some_and(|bytes| bytes > size)
    );
    let mut narrowed = c.clone();
    narrowed.budget.max_bytes = size;
    assert_eq!(
        query(&state, &narrowed, &request).unwrap_err().code,
        ErrorCode::BudgetExceeded
    );
    let mut cancelled = c.clone();
    cancelled.cancellation_requested = true;
    assert_eq!(
        query(&state, &cancelled, &request).unwrap_err().code,
        ErrorCode::CancellationRequested
    );
    let mut denied = c.clone();
    denied.grants.clear();
    assert_eq!(
        query(&state, &denied, &request).unwrap_err().code,
        ErrorCode::CapabilityDenied
    );
    let mut stale = c.clone();
    stale.anchor.cursor.sequence += 1;
    assert_eq!(
        query(&state, &stale, &request).unwrap_err().code,
        ErrorCode::StaleAnchor
    );
    for value in [json!(0), json!(1), json!(1_000_001)] {
        let mut small = request.clone();
        small["query"]["max_work"] = value;
        assert_eq!(
            query(&state, &c, &small).unwrap_err().code,
            ErrorCode::BudgetExceeded
        );
    }
    let mut anchored = request.clone();
    anchored["expected_anchor"] = json!({});
    assert_eq!(
        query(&state, &c, &anchored).unwrap_err().code,
        ErrorCode::StaleAnchor
    );
    Ok(())
}

#[test]
fn competing_jobs_and_unpaused_sources_preserve_room_diagnostics_without_handoff() -> Result<()> {
    let room = original(&["bed", "chair"]);
    let mut request = input(&room);
    request["query"]["production"] = selection();
    for kind in ["ConstructBed", "CustomReaction"] {
        let mut raw = operations(Vec::new());
        raw.jobs.jobs.push(LiveJob {
            native_id: 7,
            job_type: 13,
            type_key: kind.into(),
            reaction: String::new(),
            suspended: true,
            repeating: false,
            position: MapCoord::new(1, 1, 2),
            worker_native_id: None,
            holder_native_id: None,
            completion_timer: -1,
            attached_item_count: 0,
            required_item_filter_count: 0,
        });
        let (state, c) = source(raw, false)?;
        let out = query(&state, &c, &request)?;
        assert_eq!(out["production_status"], "blocked");
        assert_eq!(out["production_request"], Value::Null);
        assert_eq!(out["rows"].as_array().map(Vec::len), Some(2));
        same_original(&out, &room)?;
    }
    let mut raw = operations(Vec::new());
    raw.jobs.paused = false;
    let (state, c) = source(raw, false)?;
    let out = query(&state, &c, &request)?;
    assert_eq!(out["production_status"], "blocked");
    assert_eq!(out["production_request"], Value::Null);
    same_original(&out, &room)?;
    Ok(())
}

#[test]
fn schema_discovery_exposes_the_closed_room_stock_query() -> Result<()> {
    let schema = schema()?;
    let queries = schema["$defs"]["query"]["oneOf"]
        .as_array()
        .ok_or_else(|| invalid("query schemas missing"))?;
    let stock = queries
        .iter()
        .find(|q| q["properties"]["kind"]["const"] == "room_stock")
        .ok_or_else(|| invalid("room stock schema missing"))?;
    assert_eq!(stock["additionalProperties"], false);
    assert_eq!(
        stock["properties"]["production"]["additionalProperties"],
        false
    );
    assert_eq!(
        stock["properties"]["production"]["properties"]["assign_labor"]["default"],
        false
    );
    assert_eq!(
        stock["properties"]["max_work"]["maximum"],
        room_stock::MAX_WORK
    );
    Ok(())
}
