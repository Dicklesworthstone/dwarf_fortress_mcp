use super::*;
use crate::furniture_allocation::{Kind, Request, Slot};
use crate::furniture_handoff::FurnitureRequest;
use crate::live_jobs::{LiveJob, LiveJobObservation};
use crate::live_map::LiveMapObservation;
use crate::live_operations::{
    LiveBuilding, LiveItem, LiveOperationsObservation, OperationsProfile,
};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use crate::room_intent::TerrainRequirements;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, GameTick, MapCoord, RequestId, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{MapRegion, Region, Shape, Tile};
use std::cell::Cell as Counter;

const FOLDER: &str = "room-preparation-tests";
const SITE: u32 = 2;

fn tile(shape: Shape) -> Cell {
    Cell::Visible(Tile {
        native_tiletype: 1,
        shape,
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
fn map() -> MapRegion {
    let region = Region {
        origin: [1, 1, 1],
        size: [7, 7, 3],
    };
    let mut map = MapRegion {
        region,
        cells: vec![tile(Shape::Floor); region.volume().unwrap()],
    };
    set(&mut map, [6, 6, 2], tile(Shape::Wall));
    map
}
fn set(map: &mut MapRegion, position: [u32; 3], cell: Cell) {
    let index = map.region.index(position).unwrap();
    map.cells[index] = cell;
}
fn edit(map: &mut MapRegion, position: [u32; 3], change: impl FnOnce(&mut Tile)) {
    let index = map.region.index(position).unwrap();
    if let Cell::Visible(value) = &mut map.cells[index] {
        change(value);
    } else {
        panic!("expected visible fixture tile");
    }
}
fn slot(name: &str, kind: Kind, target: [u32; 3]) -> Slot {
    Slot {
        name: name.into(),
        kind,
        target,
        after: Vec::new(),
        material: None,
        subtype: None,
        max_distance: 100,
    }
}
fn original() -> RoomIntent {
    let mut chair = slot("chair", Kind::Chair, [5, 3, 2]);
    chair.after.push("bed".into());
    let furniture = FurnitureRequest::new(
        FOLDER.into(),
        SITE,
        Request {
            slots: vec![
                slot("bed", Kind::Bed, [3, 3, 2]),
                chair,
                slot("table", Kind::Table, [4, 5, 2]),
            ],
            excluded_items: vec![9],
        },
    )
    .unwrap();
    let floors = (2..=6)
        .flat_map(|y| (2..=6).map(move |x| [x, y, 2]))
        .filter(|position| *position != [6, 6, 2])
        .collect();
    RoomIntent::with_entrance(
        furniture,
        TerrainRequirements::new(
            Region {
                origin: [2, 2, 2],
                size: [5, 5, 1],
            },
            floors,
            vec![[6, 6, 2]],
        )
        .unwrap(),
        [2, 2, 2],
    )
    .unwrap()
}
fn item(id: u32, kind: Kind, position: [i32; 3]) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 1,
        type_key: kind.native_key().into(),
        subtype: -1,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(position[0], position[1], position[2]),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}
fn ready_items() -> Vec<LiveItem> {
    vec![
        item(1, Kind::Bed, [2, 3, 2]),
        item(2, Kind::Chair, [2, 4, 2]),
        item(3, Kind::Table, [2, 5, 2]),
    ]
}
fn building(id: u32, position: [i32; 3], stage: i32) -> LiveBuilding {
    LiveBuilding {
        native_id: id,
        building_type: 1,
        type_key: "Bed".into(),
        x1: position[0],
        y1: position[1],
        x2: position[0],
        y2: position[1],
        z: position[2],
        build_stage: stage,
        max_build_stage: 1,
    }
}
fn operations(
    items: Vec<LiveItem>,
    buildings: Vec<LiveBuilding>,
    paused: bool,
) -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "test-df".into(),
            dfhack_version: "test-dfhack".into(),
            year: 250,
            year_tick: 100,
            paused,
            site_id: SITE as i32,
            world_folder: FOLDER.into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 10_000,
        next_item_id: 10_000,
        buildings,
        items,
        attachments: Vec::new(),
    }
}
fn published(map: MapRegion, operations: LiveOperationsObservation) -> LiveSpatialState {
    let terrain = LiveMapObservation {
        bridge_generation: operations.jobs.bridge_generation,
        df_version: operations.jobs.df_version.clone(),
        dfhack_version: operations.jobs.dfhack_version.clone(),
        year: operations.jobs.year,
        year_tick: operations.jobs.year_tick,
        paused: operations.jobs.paused,
        site_id: SITE,
        world_folder: FOLDER.into(),
        map_dimensions: [256, 256, 128],
        map,
    };
    let mut bytes = b"DFMS1600".to_vec();
    for part in [
        operations
            .encode_profile(OperationsProfile::PagedV1_4)
            .unwrap(),
        terrain.encode_payload().unwrap(),
    ] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&part);
    }
    let observation =
        LiveSpatialObservation::decode_payload(&bytes, 7, "test-df".into(), "test-dfhack".into())
            .unwrap();
    let mut state = LiveSpatialState::default();
    state.publish(observation).unwrap();
    state
}
fn context(state: &LiveSpatialState) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(47),
        request_id: RequestId::new(1),
        anchor: state.snapshot().unwrap().anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_entities: 10_000,
            max_bytes: 32 * 1024 * 1024,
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
    }
}
fn map_digest(state: &LiveSpatialState) -> Digest32 {
    state
        .spatial_observation()
        .unwrap()
        .terrain()
        .source_digest()
        .unwrap()
}
fn prepare(state: &LiveSpatialState, room: &RoomIntent) -> Assessment {
    prepare_with_check(
        state,
        &context(state),
        room,
        map_digest(state),
        MAX_WORK,
        &mut || Ok(()),
    )
    .unwrap()
}

#[test]
fn residual_excavation_precedes_stock_and_preserves_the_complete_original() {
    let original = original();
    let before = original.clone();
    let mut map = map();
    set(&mut map, [4, 4, 2], tile(Shape::Wall));
    let state = published(map, operations(Vec::new(), Vec::new(), true));
    let context = context(&state);
    let before_context = context.clone();
    let report = prepare_with_check(
        &state,
        &context,
        &original,
        map_digest(&state),
        MAX_WORK,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(report.stage, Stage::Excavation);
    assert_eq!(report.stage.as_str(), "excavation");
    assert_eq!(report.excavation.residual_targets, [[4, 4, 2]]);
    assert_eq!(
        report.excavation.layout.as_ref().unwrap().targets(),
        [[4, 4, 2]]
    );
    assert!(report.stock.is_none());
    assert!(report.blockers.is_empty());
    assert_eq!(report.excavation.source.anchor, context.anchor);
    assert_eq!(report.excavation.source.map_digest, map_digest(&state));
    assert_eq!(report.excavation.room_intent_digest, original.digest());
    assert_eq!(
        report.excavation.access.as_ref().unwrap().status,
        "terrain_not_matched"
    );
    assert!(report.work_units > report.excavation.work_units);
    assert_eq!(original, before);
    assert_eq!(context, before_context);
}

#[test]
fn complete_terrain_selects_all_missing_kinds_for_finite_production() {
    let original = original();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Production);
    assert_eq!(report.stage.as_str(), "production");
    assert!(report.excavation.terrain.terrain_met());
    assert!(report.excavation.access.as_ref().unwrap().established());
    assert!(report.excavation.layout.is_none());
    let stock = report.stock.as_ref().unwrap();
    assert_eq!(
        stock
            .targets
            .iter()
            .map(|target| (target.kind, target.minimum_stack_units))
            .collect::<Vec<_>>(),
        vec![(Kind::Bed, 1), (Kind::Chair, 1), (Kind::Table, 1)]
    );
    assert_eq!(stock.room_intent_digest, original.digest());
    assert_eq!(stock.anchor, report.excavation.source.anchor);
    assert_eq!(
        stock.inventory_census_digest,
        state
            .operations_observation()
            .unwrap()
            .inventory_census_digest()
            .unwrap()
    );
    assert_eq!(report, prepare(&state, &original));
}

#[test]
fn matching_inventory_only_unlocks_separate_delivery_analysis() {
    let original = original();
    let mut request = original.furniture().request().clone();
    request.slots[0].material = Some((0, 1));
    request.slots[0].subtype = Some(-1);
    let original = RoomIntent::with_entrance(
        FurnitureRequest::new(FOLDER.into(), SITE, request).unwrap(),
        original.terrain().clone(),
        original.entrance().unwrap(),
    )
    .unwrap();
    let before = original.clone();
    let state = published(map(), operations(ready_items(), Vec::new(), true));
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Delivery);
    assert_eq!(report.stage.as_str(), "delivery");
    let stock = report.stock.unwrap();
    assert!(stock.targets.is_empty());
    assert!(stock.rows.iter().all(|row| row.additional_needed == 0));
    assert!(!report.excavation.terrain.condition_met());
    assert_eq!(original, before);
}

#[test]
fn occupied_original_target_prevents_selected_dig_and_stock_handoffs() {
    let mut map = map();
    edit(&mut map, [3, 3, 2], |tile| tile.building_occupancy = 1);
    set(&mut map, [4, 4, 2], tile(Shape::Wall));
    let state = published(map, operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &original());
    assert_eq!(report.stage, Stage::ExistingPlacementRequiresOriginalOwner);
    assert_eq!(
        report.stage.as_str(),
        "existing_placement_requires_original_owner"
    );
    assert_eq!(
        report.blockers,
        vec![Blocker {
            reason: "existing_building_occupancy",
            position: Some([3, 3, 2]),
            building_native_id: None,
        }]
    );
    assert!(report.stock.is_none());
    // The child retains its exact digest. Only the outer stage selects a handoff.
    assert!(report.excavation.layout.is_some());
}

#[test]
fn pending_and_finished_footprints_need_original_owner_even_without_map_flags() {
    for stage in [0, 1] {
        let mut existing = building(7, [2, 2, 2], stage);
        existing.x2 = 3;
        existing.y2 = 3;
        let state = published(map(), operations(Vec::new(), vec![existing], true));
        let report = prepare(&state, &original());
        assert_eq!(report.stage, Stage::ExistingPlacementRequiresOriginalOwner);
        assert_eq!(
            report.blockers,
            vec![Blocker {
                reason: "existing_building_footprint",
                position: Some([3, 3, 2]),
                building_native_id: Some(7),
            }]
        );
        assert!(report.stock.is_none());
    }
}

#[test]
fn every_original_target_is_checked_and_each_has_one_diagnostic() {
    let mut map = map();
    edit(&mut map, [4, 5, 2], |tile| tile.building_occupancy = 1);
    let state = published(
        map,
        operations(
            Vec::new(),
            vec![
                building(2, [5, 3, 2], 0),
                building(3, [5, 3, 2], 1),
                building(4, [4, 5, 2], 1),
            ],
            true,
        ),
    );
    let report = prepare(&state, &original());
    assert_eq!(report.stage, Stage::ExistingPlacementRequiresOriginalOwner);
    assert_eq!(
        report.blockers,
        vec![
            Blocker {
                reason: "existing_building_footprint",
                position: Some([5, 3, 2]),
                building_native_id: Some(2)
            },
            Blocker {
                reason: "existing_building_occupancy",
                position: Some([4, 5, 2]),
                building_native_id: Some(4)
            },
        ]
    );
}

#[test]
fn unrelated_and_other_level_buildings_do_not_become_original_placements() {
    let state = published(
        map(),
        operations(
            Vec::new(),
            vec![
                building(1, [20, 20, 2], 0),
                building(2, [3, 3, 1], 1),
                building(3, [5, 3, 3], 0),
            ],
            true,
        ),
    );
    let report = prepare(&state, &original());
    assert_eq!(report.stage, Stage::Production);
    assert!(report.blockers.is_empty());
}

#[test]
fn terrain_unknowns_liquid_and_missing_halo_never_become_inventory_shortages() {
    for variant in 0..3 {
        let mut map = map();
        match variant {
            0 => set(&mut map, [4, 4, 2], Cell::Hidden),
            1 => edit(&mut map, [4, 4, 2], |tile| tile.liquid_depth = 1),
            _ => {
                set(&mut map, [4, 4, 2], tile(Shape::Wall));
                set(&mut map, [4, 4, 1], Cell::Unallocated);
            }
        }
        let state = published(map, operations(ready_items(), Vec::new(), true));
        let report = prepare(&state, &original());
        assert_eq!(report.stage, Stage::Blocked);
        assert_eq!(report.blockers[0].reason, "excavation_blocked");
        assert!(report.stock.is_none());
        assert!(report.excavation.layout.is_none());
    }
}

#[test]
fn disconnected_retained_entrance_blocks_production_after_terrain_matches() {
    let original = original();
    let mut floors: Vec<_> = original
        .furniture()
        .request()
        .slots
        .iter()
        .map(|slot| slot.target)
        .collect();
    floors.push([2, 2, 2]);
    let original = RoomIntent::with_entrance(
        original.furniture().clone(),
        TerrainRequirements::new(original.terrain().region(), floors, Vec::new()).unwrap(),
        [2, 2, 2],
    )
    .unwrap();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Blocked);
    assert!(report.excavation.terrain.terrain_met());
    assert_eq!(
        report.excavation.access.as_ref().unwrap().status,
        "disconnected"
    );
    assert_eq!(report.blockers[0].reason, "retained_access_unestablished");
    assert!(report.stock.is_none());
}

#[test]
fn original_without_entrance_is_not_silently_given_a_new_requirement() {
    let original = original();
    let original =
        RoomIntent::new(original.furniture().clone(), original.terrain().clone()).unwrap();
    let before = original.clone();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Production);
    assert!(report.excavation.access.is_none());
    assert_eq!(original, before);
}

#[test]
fn unpaused_constrained_and_inflight_deficits_are_explicit_blocked_stages() {
    let original = original();
    let state = published(map(), operations(Vec::new(), Vec::new(), false));
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Blocked);
    assert!(report.stock.is_none());

    let mut request = original.furniture().request().clone();
    request.slots[0].material = Some((0, 1));
    let constrained = RoomIntent::with_entrance(
        FurnitureRequest::new(FOLDER.into(), SITE, request).unwrap(),
        original.terrain().clone(),
        original.entrance().unwrap(),
    )
    .unwrap();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &constrained);
    assert_eq!(report.stage, Stage::Blocked);
    assert_eq!(report.blockers[0].reason, "stock_blocked");
    assert_eq!(
        report.stock.unwrap().blockers,
        vec![room_stock::Blocker::ConstrainedDeficit(Kind::Bed)]
    );

    let mut operations = operations(Vec::new(), Vec::new(), true);
    operations.jobs.jobs.push(LiveJob {
        native_id: 1,
        job_type: 1,
        type_key: "ConstructBed".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(20, 20, 2),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 0,
        required_item_filter_count: 0,
    });
    let state = published(map(), operations);
    let report = prepare(&state, &original);
    assert_eq!(report.stage, Stage::Blocked);
    assert_eq!(
        report.stock.unwrap().blockers,
        vec![room_stock::Blocker::MatchingProduction(Kind::Bed)]
    );
}

#[test]
fn exact_map_anchor_current_query_and_cancellation_are_required() {
    let original = original();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let mut context = context(&state);
    let run = |context: &OperationContext, digest| {
        prepare_with_check(&state, context, &original, digest, MAX_WORK, &mut || Ok(()))
            .unwrap_err()
            .code
    };
    assert_eq!(run(&context, Digest32::ZERO), ErrorCode::StaleAnchor);
    context.anchor.tick = GameTick(context.anchor.tick.0 + 1);
    assert_eq!(run(&context, map_digest(&state)), ErrorCode::StaleAnchor);
    context.anchor = state.snapshot().unwrap().anchor();
    context.grants[0].expires_at_tick = Some(GameTick(0));
    assert_eq!(
        run(&context, map_digest(&state)),
        ErrorCode::CapabilityDenied
    );
    context.grants[0].expires_at_tick = None;
    context.grants[0].remaining_uses = Some(1);
    assert_eq!(
        run(&context, map_digest(&state)),
        ErrorCode::CapabilityDenied
    );
    assert_eq!(context.grants[0].remaining_uses, Some(1));
    context.grants[0].remaining_uses = None;
    context.cancellation_requested = true;
    assert_eq!(
        run(&context, map_digest(&state)),
        ErrorCode::CancellationRequested
    );
}

#[test]
fn one_cumulative_work_allowance_covers_both_children_and_the_guard() {
    let original = original();
    let state = published(map(), operations(Vec::new(), Vec::new(), true));
    let context = context(&state);
    let report = prepare(&state, &original);
    assert!(
        report.work_units
            > report.excavation.work_units + report.stock.as_ref().unwrap().work_units
    );
    let exact = prepare_with_check(
        &state,
        &context,
        &original,
        map_digest(&state),
        report.work_units,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(exact.work_units, report.work_units);
    assert_eq!(exact.stage, Stage::Production);
    for (limit, code) in [
        (report.work_units - 1, ErrorCode::BudgetExceeded),
        (0, ErrorCode::InvalidRequest),
        (MAX_WORK + 1, ErrorCode::InvalidRequest),
    ] {
        assert_eq!(
            prepare_with_check(
                &state,
                &context,
                &original,
                map_digest(&state),
                limit,
                &mut || Ok(()),
            )
            .unwrap_err()
            .code,
            code
        );
    }
}

#[test]
fn full_building_roster_and_source_bytes_are_admitted_before_footprint_scans() {
    let original = original();
    let state = published(
        map(),
        operations(Vec::new(), vec![building(1, [20, 20, 2], 0)], true),
    );
    let mut small_context = context(&state);
    small_context.budget.max_entities = state
        .spatial_observation()
        .unwrap()
        .terrain()
        .map
        .cells
        .len() as u32;
    assert_eq!(
        prepare_with_check(
            &state,
            &small_context,
            &original,
            map_digest(&state),
            MAX_WORK,
            &mut || Ok(()),
        )
        .unwrap_err()
        .code,
        ErrorCode::BudgetExceeded
    );

    let buildings = (1..=400).map(|id| building(id, [20, 20, 2], 0)).collect();
    let state = published(map(), operations(Vec::new(), buildings, true));
    let mut small_context = context(&state);
    small_context.budget.max_bytes = 120_000;
    // Terrain alone fits; adding the complete building roster does not.
    room_excavation::assess_with_check(
        &state,
        &small_context,
        &original,
        map_digest(&state),
        MAX_WORK,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(
        prepare_with_check(
            &state,
            &small_context,
            &original,
            map_digest(&state),
            MAX_WORK,
            &mut || Ok(()),
        )
        .unwrap_err()
        .code,
        ErrorCode::BudgetExceeded
    );
}

#[test]
fn caller_cancellation_remains_live_late_in_inventory_analysis() {
    let original = original();
    let state = published(map(), operations(ready_items(), Vec::new(), true));
    let context = context(&state);
    let calls = Counter::new(0);
    prepare_with_check(
        &state,
        &context,
        &original,
        map_digest(&state),
        MAX_WORK,
        &mut || {
            calls.set(calls.get() + 1);
            Ok(())
        },
    )
    .unwrap();
    let stop_at = calls.get() - 1;
    assert!(stop_at > 20);
    calls.set(0);
    let error = prepare_with_check(
        &state,
        &context,
        &original,
        map_digest(&state),
        MAX_WORK,
        &mut || {
            calls.set(calls.get() + 1);
            if calls.get() >= stop_at {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "test caller cancelled after prior stages",
                ))
            } else {
                Ok(())
            }
        },
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::CancellationRequested);
    assert_eq!(calls.get(), stop_at);
}

#[test]
fn temporary_unit_occupancy_is_not_mistaken_for_installed_furniture() {
    let mut map = map();
    edit(&mut map, [3, 3, 2], |tile| tile.unit_occupancy = 1);
    let state = published(map, operations(Vec::new(), Vec::new(), true));
    let report = prepare(&state, &original());
    assert_eq!(report.stage, Stage::Production);
    assert!(report.blockers.is_empty());
}
