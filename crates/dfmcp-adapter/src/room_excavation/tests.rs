use super::*;
use crate::furniture_allocation::{Kind, Request, Slot};
use crate::furniture_handoff::FurnitureRequest;
use crate::live_jobs::LiveJobObservation;
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveOperationsObservation, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use crate::room_intent::TerrainRequirements;
use dfmcp_core::{CapabilityGrant, CapabilityScope, RequestId, SessionId, WorkBudget};
use dfmcp_world::map_region::Tile;
use std::cell::Cell as Counter;

const FOLDER: &str = "room-excavation-test";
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
fn map(size: [u32; 3]) -> MapRegion {
    let region = Region {
        origin: [1, 1, 1],
        size,
    };
    MapRegion {
        region,
        cells: vec![tile(Shape::Floor); region.volume().unwrap()],
    }
}
fn set(map: &mut MapRegion, position: [u32; 3], value: Cell) {
    let index = map.region.index(position).unwrap();
    map.cells[index] = value;
}
fn edit(map: &mut MapRegion, position: [u32; 3], change: impl FnOnce(&mut Tile)) {
    let index = map.region.index(position).unwrap();
    if let Cell::Visible(value) = &mut map.cells[index] {
        change(value);
    } else {
        panic!("expected visible fixture tile");
    }
}
fn requested(region: Region, floors: Vec<[u32; 3]>, walls: Vec<[u32; 3]>) -> RoomIntent {
    let furniture = FurnitureRequest::new(
        FOLDER.into(),
        SITE,
        Request {
            slots: vec![Slot {
                name: "bed".into(),
                kind: Kind::Bed,
                target: floors[0],
                after: Vec::new(),
                material: None,
                subtype: None,
                max_distance: 100,
            }],
            excluded_items: vec![17],
        },
    )
    .unwrap();
    RoomIntent::new(
        furniture,
        TerrainRequirements::new(region, floors, walls).unwrap(),
    )
    .unwrap()
}
fn fixture() -> (MapRegion, RoomIntent) {
    let mut source = map([7, 6, 3]);
    for position in [[3, 2, 2], [4, 2, 2], [3, 3, 2], [5, 3, 2]] {
        set(&mut source, position, tile(Shape::Wall));
    }
    let room = requested(
        Region {
            origin: [2, 2, 2],
            size: [5, 4, 1],
        },
        vec![
            [4, 3, 2],
            [2, 2, 2],
            [3, 2, 2],
            [4, 2, 2],
            [2, 3, 2],
            [3, 3, 2],
        ],
        vec![[5, 3, 2]],
    );
    let room =
        RoomIntent::with_entrance(room.furniture().clone(), room.terrain().clone(), [2, 2, 2])
            .unwrap();
    (source, room)
}
fn observation(map: MapRegion, generation: u64, paused: bool) -> LiveSpatialObservation {
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: generation,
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
        next_building_id: 100,
        next_item_id: 100,
        buildings: Vec::new(),
        items: Vec::new(),
        attachments: Vec::new(),
    };
    let terrain = LiveMapObservation {
        bridge_generation: generation,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
        year: 250,
        year_tick: 100,
        paused,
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
    LiveSpatialObservation::decode_payload(
        &bytes,
        generation,
        "test-df".into(),
        "test-dfhack".into(),
    )
    .unwrap()
}
fn published(map: MapRegion) -> LiveSpatialState {
    let mut state = LiveSpatialState::default();
    state.publish(observation(map, 7, true)).unwrap();
    state
}
fn context(state: &LiveSpatialState) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(41),
        request_id: RequestId::new(1),
        anchor: state.snapshot().unwrap().anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_entities: 100_000,
            max_bytes: 16 * 1024 * 1024,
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
fn assess(state: &LiveSpatialState, room: &RoomIntent) -> Assessment {
    assess_with_check(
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
fn mixed_original_room_compiles_only_complete_residual_and_preserves_source_and_access() {
    let (map, room) = fixture();
    let state = published(map);
    let result = assess(&state, &room);
    assert_eq!(result.status, Status::ExcavationProposed);
    assert_eq!(result.room_intent_digest, room.digest());
    assert_eq!(result.furniture_request_digest, room.furniture().digest());
    assert_eq!(result.source.anchor, context(&state).anchor);
    assert_eq!(result.source.map_digest, map_digest(&state));
    assert_eq!(result.source.generation, 7);
    assert_eq!(result.terrain.floors.total, 6);
    assert_eq!(result.terrain.floors.matched, 3);
    assert_eq!(result.terrain.walls.matched, 1);
    assert_eq!(result.access.as_ref().unwrap().entrance, [2, 2, 2]);
    assert_eq!(
        result.access.as_ref().unwrap().status,
        "terrain_not_matched"
    );
    assert_eq!(result.residual_targets, [[3, 2, 2], [4, 2, 2], [3, 3, 2]]);
    assert_eq!(
        result.layout.as_ref().unwrap().targets(),
        result.residual_targets
    );
    let region = room.terrain().region();
    for index in 0..region.volume().unwrap() {
        assert_eq!(
            result.residual_mask[index / 8] & (1 << (index % 8)) != 0,
            result
                .residual_targets
                .contains(&region.position(index).unwrap())
        );
    }
    assert_eq!(result.blocker_count, 0);
    assert_eq!(result.halo.matched, result.halo.total);
    assert_eq!(
        result,
        assess(&state, &RoomIntent::decode(room.canonical_bytes()).unwrap())
    );
}

#[test]
fn all_floor_shapes_produce_no_excavation_and_only_current_observed_access() {
    let (mut map, room) = fixture();
    for &position in room.terrain().floors() {
        set(&mut map, position, tile(Shape::Floor));
    }
    edit(&mut map, [4, 3, 2], |tile| tile.building_occupancy = 1);
    let result = assess(&published(map), &room);
    assert_eq!(result.status, Status::TerrainShapesSatisfiedAtSample);
    assert!(result.layout.is_none());
    assert!(result.residual_targets.is_empty());
    assert!(result.residual_mask.iter().all(|&byte| byte == 0));
    assert_eq!(result.occupied_floors, 1);
    assert!(result.terrain.terrain_met());
    assert!(!result.terrain.condition_met());
    assert!(result.access.as_ref().unwrap().established());
    assert_eq!(result.halo.total, 0);
}

#[test]
fn complete_required_walls_and_every_unsafe_target_refuse_without_partial_layout() {
    let (source, room) = fixture();
    for (position, value, reason) in [
        ([5, 3, 2], Cell::Hidden, "required_wall.hidden"),
        ([5, 3, 2], tile(Shape::Floor), "required_wall.wrong_shape"),
        ([3, 2, 2], Cell::Hidden, "target.hidden"),
        ([3, 2, 2], Cell::Unallocated, "target.missing"),
        ([3, 2, 2], tile(Shape::Ramp), "target.wrong_shape"),
    ] {
        let mut map = source.clone();
        set(&mut map, position, value);
        let result = assess(&published(map), &room);
        assert_eq!(result.status, Status::Blocked, "{reason}");
        assert!(result.layout.is_none(), "{reason}");
        assert!(result.blocker_counts.contains_key(reason), "{reason}");
        assert_eq!(result.terrain.floors.total, 6);
        assert_eq!(result.terrain.walls.total, 1);
    }
    for reason in ["liquid", "designated", "occupied", "hot"] {
        let mut map = source.clone();
        edit(&mut map, [3, 2, 2], |tile| match reason {
            "liquid" => tile.liquid_depth = 1,
            "designated" => tile.dig_designation = 1,
            "occupied" => tile.unit_occupancy = 1,
            _ => tile.temperature_2 = MAX_OBSERVED_TEMPERATURE + 1,
        });
        let result = assess(&published(map), &room);
        assert!(result.layout.is_none());
        assert!(
            result
                .blocker_counts
                .contains_key(&format!("target.{reason}"))
        );
    }
}

#[test]
fn full_three_dimensional_halo_includes_diagonals_and_only_remaining_targets() {
    let (source, room) = fixture();
    for reason in ["hidden", "missing", "liquid", "designated", "hot"] {
        let mut map = source.clone();
        let position = [4, 1, 3];
        match reason {
            "hidden" => set(&mut map, position, Cell::Hidden),
            "missing" => set(&mut map, position, Cell::Unallocated),
            _ => edit(&mut map, position, |tile| match reason {
                "liquid" => tile.magma = true,
                "designated" => tile.dig_designation = 1,
                _ => tile.temperature_1 = MAX_OBSERVED_TEMPERATURE + 1,
            }),
        }
        let result = assess(&published(map), &room);
        assert_eq!(result.status, Status::Blocked);
        assert!(result.layout.is_none());
        assert_eq!(
            result.blocker_counts[&format!("remaining_halo.{reason}")],
            1
        );
        assert_eq!(result.halo.total, result.halo.matched + 1);
        assert_eq!(result.residual_targets.len(), 3);
    }
    let mut map = source;
    set(&mut map, [7, 6, 3], Cell::Hidden); // unused capture cell, outside all target halos
    assert_eq!(
        assess(&published(map), &room).status,
        Status::ExcavationProposed
    );
}

#[test]
fn uncaptured_vertical_context_is_unknown_and_blockers_are_bounded_but_counts_complete() {
    let region = Region {
        origin: [2, 2, 2],
        size: [16, 16, 1],
    };
    let floors = (0..region.volume().unwrap())
        .map(|i| region.position(i).unwrap())
        .collect();
    let room = requested(region, floors, Vec::new());
    let map = MapRegion {
        region,
        cells: vec![tile(Shape::Wall); region.volume().unwrap()],
    };
    let result = assess(&published(map), &room);
    assert_eq!(result.residual_targets.len(), 256);
    assert_eq!(result.blockers.len(), MAX_BLOCKERS);
    assert!(result.blocker_count > MAX_BLOCKERS as u32);
    assert_eq!(
        result.blocker_counts.values().sum::<u32>(),
        result.blocker_count
    );
    assert_eq!(
        result.blocker_counts["remaining_halo.missing"],
        result.halo.missing
    );
    assert!(result.layout.is_none());
}

#[test]
fn native_target_part_and_capture_caps_refuse_the_whole_complete_selection() {
    for (size, floors, expected) in [
        (
            [27, 19, 1],
            (0..513)
                .map(|i| [2 + i % 27, 2 + i / 27, 2])
                .collect::<Vec<_>>(),
            "targets",
        ),
        (
            [66, 2, 1],
            (0..33).map(|i| [2 + i * 2, 2, 2]).collect(),
            "parts",
        ),
        ([33, 33, 1], vec![[2, 2, 2], [34, 34, 2]], "capture_volume"),
    ] {
        let room = requested(
            Region {
                origin: [2, 2, 2],
                size,
            },
            floors.clone(),
            Vec::new(),
        );
        let mut map = map([size[0] + 2, size[1] + 2, 3]);
        for &position in &floors {
            set(&mut map, position, tile(Shape::Wall));
        }
        let result = assess(&published(map), &room);
        assert_eq!(result.residual_targets.len(), floors.len());
        assert!(result.layout.is_none());
        assert_eq!(result.status, Status::Blocked);
        assert_eq!(result.blocker_counts[&format!("capacity.{expected}")], 1);
    }
}

#[test]
fn every_small_residual_mask_has_exact_cover_without_touching_satisfied_floors() {
    let region = Region {
        origin: [2, 2, 2],
        size: [3, 2, 1],
    };
    let floors: Vec<_> = (0..6).map(|i| region.position(i).unwrap()).collect();
    let room = requested(region, floors.clone(), Vec::new());
    for mask in 1..64 {
        let mut map = map([5, 4, 3]);
        let mut expected = BTreeSet::new();
        for (i, &position) in floors.iter().enumerate() {
            if mask & (1 << i) != 0 {
                set(&mut map, position, tile(Shape::Wall));
                expected.insert(position);
            }
        }
        let result = assess(&published(map), &room);
        let mut actual = BTreeSet::new();
        for region in result.layout.as_ref().unwrap().regions() {
            let [x, y, z, w, h] = region.coordinates();
            for py in y..y + h {
                for px in x..x + w {
                    assert!(actual.insert([px, py, z]));
                }
            }
        }
        assert_eq!(actual, expected);
        assert_eq!(result.residual_mask, vec![mask as u8]);
    }
}

#[test]
fn evidence_identity_binds_original_constraints_and_changed_source_even_with_same_layout() {
    let (map, room) = fixture();
    let state = published(map.clone());
    let original = assess(&state, &room);
    let mut request = room.furniture().request().clone();
    request.excluded_items.push(18);
    let changed = RoomIntent::with_entrance(
        FurnitureRequest::new(FOLDER.into(), SITE, request).unwrap(),
        room.terrain().clone(),
        [2, 2, 2],
    )
    .unwrap();
    let changed = assess(&state, &changed);
    assert_eq!(original.layout, changed.layout);
    assert_ne!(original.digest(), changed.digest());
    let mut state = LiveSpatialState::default();
    state.publish(observation(map, 8, true)).unwrap();
    let changed = assess(&state, &room);
    assert_eq!(original.layout, changed.layout);
    assert_ne!(original.digest(), changed.digest());
}

#[test]
fn stale_sources_current_authority_and_shared_work_budget_are_checked_before_disclosure() {
    let (map, room) = fixture();
    let state = published(map);
    let cx = context(&state);
    let source = map_digest(&state);
    let result = assess(&state, &room);
    let run = |context: &OperationContext, digest, maximum| {
        assess_with_check(&state, context, &room, digest, maximum, &mut || Ok(()))
    };
    assert_eq!(run(&cx, source, result.work_units).unwrap(), result);
    assert_eq!(
        run(&cx, source, result.work_units - 1).unwrap_err().code,
        ErrorCode::BudgetExceeded
    );
    assert_eq!(
        run(&cx, Digest32::ZERO, MAX_WORK).unwrap_err().code,
        ErrorCode::StaleAnchor
    );
    let mut changed = cx.clone();
    changed.anchor.cursor.sequence += 1;
    assert_eq!(
        run(&changed, source, MAX_WORK).unwrap_err().code,
        ErrorCode::StaleAnchor
    );
    changed = cx.clone();
    changed.grants.clear();
    assert_eq!(
        run(&changed, source, MAX_WORK).unwrap_err().code,
        ErrorCode::CapabilityDenied
    );
    changed = cx.clone();
    changed.cancellation_requested = true;
    assert_eq!(
        run(&changed, source, MAX_WORK).unwrap_err().code,
        ErrorCode::CancellationRequested
    );
    changed = cx.clone();
    changed.budget.max_entities = 1;
    assert_eq!(
        run(&changed, source, MAX_WORK).unwrap_err().code,
        ErrorCode::BudgetExceeded
    );
    changed = cx.clone();
    changed.budget.max_bytes = 1;
    assert_eq!(
        run(&changed, source, MAX_WORK).unwrap_err().code,
        ErrorCode::BudgetExceeded
    );
    for maximum in [0, MAX_WORK + 1] {
        assert_eq!(
            run(&cx, source, maximum).unwrap_err().code,
            ErrorCode::InvalidRequest
        );
    }
}

#[test]
fn cancellation_at_every_checkpoint_cannot_publish_a_partial_assessment() {
    let (map, room) = fixture();
    let state = published(map);
    let cx = context(&state);
    let source = map_digest(&state);
    let calls = Counter::new(0);
    assess_with_check(&state, &cx, &room, source, MAX_WORK, &mut || {
        calls.set(calls.get() + 1);
        Ok(())
    })
    .unwrap();
    for cancel_at in 1..=calls.get() {
        let seen = Counter::new(0);
        let error = assess_with_check(&state, &cx, &room, source, MAX_WORK, &mut || {
            seen.set(seen.get() + 1);
            if seen.get() == cancel_at {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "injected cancellation",
                ))
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error.code, ErrorCode::CancellationRequested);
    }
}
