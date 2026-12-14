//! Independent geometry and actual observed-route checks for recipe lowering.
use super::{Constraints, Recipe, Request, compile_with_check};
use crate::furniture_allocation::Kind;
use crate::furniture_route_allocation as route;
use crate::live_jobs::LiveJobObservation;
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use crate::room_condition::preflight_with_check;
use crate::room_intent::RoomIntent;
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, DfmcpError, ErrorCode, MapCoord, MapCuboid,
    OperationContext, RequestId, Result, RiskTier, SessionId, WorkBudget,
};
use dfmcp_intent::blueprint::{BlueprintPlanner, BlueprintTemplate, ExcavationRole};
use dfmcp_world::map_region::{Cell, MapRegion, Shape, Tile};
use std::collections::{BTreeSet, VecDeque};

const WORK: u64 = 1_000_000;
const FOLDER: &str = "room-recipe-fixture";
const SITE: u32 = 2;

fn fixture_error() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::InternalInvariantViolation,
        "room recipe test fixture",
    )
}
fn request(recipe: Recipe) -> Request {
    Request {
        world_folder: FOLDER.into(),
        site: SITE,
        origin: [5, 5, 2],
        recipe,
        constraints: Constraints::default(),
        excluded_items: Vec::new(),
    }
}
fn point(value: MapCoord) -> Result<[u32; 3]> {
    Ok([
        u32::try_from(value.x).map_err(|_| fixture_error())?,
        u32::try_from(value.y).map_err(|_| fixture_error())?,
        u32::try_from(value.z).map_err(|_| fixture_error())?,
    ])
}
fn cuboid(area: MapCuboid) -> Result<BTreeSet<[u32; 3]>> {
    let mut cells = BTreeSet::new();
    for z in area.min.z..=area.max.z {
        for y in area.min.y..=area.max.y {
            for x in area.min.x..=area.max.x {
                cells.insert(point(MapCoord::new(x, y, z))?);
            }
        }
    }
    Ok(cells)
}
fn neighbors([x, y, z]: [u32; 3]) -> Vec<[u32; 3]> {
    [
        x.checked_sub(1).map(|nx| [nx, y, z]),
        x.checked_add(1).map(|nx| [nx, y, z]),
        y.checked_sub(1).map(|ny| [x, ny, z]),
        y.checked_add(1).map(|ny| [x, ny, z]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Separate coordinate-set oracle: every furnishing is occupied before traversal.
fn assert_complete_access(room: &RoomIntent) -> Result<()> {
    let targets: BTreeSet<_> = room
        .furniture()
        .request()
        .slots
        .iter()
        .map(|slot| slot.target)
        .collect();
    assert_eq!(targets.len(), room.furniture().request().slots.len());
    let floors: BTreeSet<_> = room.terrain().floors().iter().copied().collect();
    let walls: BTreeSet<_> = room.terrain().walls().iter().copied().collect();
    assert!(targets.is_subset(&floors));
    assert!(floors.is_disjoint(&walls));
    let walkable: BTreeSet<_> = floors.difference(&targets).copied().collect();
    let entrance = room.entrance().ok_or_else(fixture_error)?;
    assert!(walkable.contains(&entrance));
    let mut seen = BTreeSet::from([entrance]);
    let mut queue = VecDeque::from([entrance]);
    while let Some(position) = queue.pop_front() {
        for neighbor in neighbors(position) {
            if walkable.contains(&neighbor) && seen.insert(neighbor) {
                queue.push_back(neighbor);
            }
        }
    }
    assert_eq!(seen, walkable, "complete recipe left disconnected floors");
    for target in targets {
        assert!(
            neighbors(target)
                .iter()
                .any(|neighbor| seen.contains(neighbor)),
            "furnishing at {target:?} has no approach after all targets are occupied"
        );
    }
    Ok(())
}

#[test]
fn private_recipes_preserve_every_room_door_corridor_and_complete_wall_ring() -> Result<()> {
    for office in [false, true] {
        for rooms in 1..=24 {
            for width in 2..=4 {
                for height in 2..=4 {
                    let recipe = if office {
                        Recipe::OfficeCluster {
                            rooms,
                            room_size: [width, height],
                        }
                    } else {
                        Recipe::BedroomCluster {
                            rooms,
                            room_size: [width, height],
                        }
                    };
                    let template = if office {
                        BlueprintTemplate::OfficeCluster {
                            rooms_count: rooms,
                            room_size: (width, height),
                        }
                    } else {
                        BlueprintTemplate::BedroomCluster {
                            rooms_count: rooms,
                            room_size: (width, height),
                        }
                    };
                    let compiled = compile_with_check(&request(recipe), WORK, &mut || Ok(()))?;
                    let room = compiled.room();
                    let source = BlueprintPlanner.layout(MapCoord::new(5, 5, 2), template)?;
                    let mut expected_floors = BTreeSet::new();
                    let mut expected_walls = BTreeSet::new();
                    let mut expected_targets = BTreeSet::new();
                    for part in source.excavations() {
                        expected_floors.extend(cuboid(part.area)?);
                        if part.role != ExcavationRole::Room {
                            continue;
                        }
                        let a = part.area;
                        let doorway =
                            MapCoord::new(a.min.x + (a.max.x - a.min.x) / 2, a.max.y + 1, a.min.z);
                        for y in a.min.y - 1..=a.max.y + 1 {
                            for x in a.min.x - 1..=a.max.x + 1 {
                                let p = MapCoord::new(x, y, a.min.z);
                                if !a.contains(p) && p != doorway {
                                    expected_walls.insert(point(p)?);
                                }
                            }
                        }
                        assert!(room.terrain().floors().contains(&point(doorway)?));
                        assert!(!room.terrain().walls().contains(&point(doorway)?));
                        expected_targets.insert(point(MapCoord::new(
                            a.min.x + (a.max.x - a.min.x) / 2,
                            a.min.y + (a.max.y - a.min.y) / 2,
                            a.min.z,
                        ))?);
                    }
                    assert_eq!(
                        room.terrain()
                            .floors()
                            .iter()
                            .copied()
                            .collect::<BTreeSet<_>>(),
                        expected_floors
                    );
                    assert_eq!(
                        room.terrain()
                            .walls()
                            .iter()
                            .copied()
                            .collect::<BTreeSet<_>>(),
                        expected_walls
                    );
                    assert_eq!(
                        room.furniture()
                            .request()
                            .slots
                            .iter()
                            .map(|s| s.target)
                            .collect::<BTreeSet<_>>(),
                        expected_targets
                    );
                    assert_eq!(room.furniture().request().slots.len(), rooms as usize);
                    assert!(
                        room.furniture()
                            .request()
                            .slots
                            .iter()
                            .all(|slot| slot.kind == if office { Kind::Chair } else { Kind::Bed })
                    );
                    assert_eq!(
                        room.entrance(),
                        source.access_point().map(point).transpose()?
                    );
                    assert_complete_access(room)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn all_shared_room_shapes_keep_exact_blueprint_furniture_and_connected_aisles() -> Result<()> {
    for beds in 1..=16 {
        for columns in 1..=8 {
            let compiled = compile_with_check(
                &request(Recipe::Dormitory {
                    bed_count: beds,
                    columns,
                }),
                WORK,
                &mut || Ok(()),
            )?;
            let source = BlueprintPlanner.layout(
                MapCoord::new(5, 5, 2),
                BlueprintTemplate::Dormitory {
                    bed_count: beds,
                    columns,
                },
            )?;
            let expected = source
                .dormitory_beds()
                .iter()
                .copied()
                .map(point)
                .collect::<Result<BTreeSet<_>>>()?;
            assert_eq!(
                compiled
                    .room()
                    .furniture()
                    .request()
                    .slots
                    .iter()
                    .map(|s| s.target)
                    .collect::<BTreeSet<_>>(),
                expected
            );
            assert!(
                compiled
                    .room()
                    .furniture()
                    .request()
                    .slots
                    .iter()
                    .all(|s| s.kind == Kind::Bed)
            );
            let floors = source.excavations().iter().try_fold(
                BTreeSet::new(),
                |mut set, p| -> Result<_> {
                    set.extend(cuboid(p.area)?);
                    Ok(set)
                },
            )?;
            assert_eq!(
                compiled
                    .room()
                    .terrain()
                    .floors()
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>(),
                floors
            );
            assert!(compiled.room().terrain().walls().is_empty());
            assert_complete_access(compiled.room())?;
        }
    }
    for tables in 1..=8 {
        for columns in 1..=4 {
            let compiled = compile_with_check(
                &request(Recipe::DiningPairs {
                    table_count: tables,
                    columns,
                }),
                WORK,
                &mut || Ok(()),
            )?;
            let source = BlueprintPlanner.layout(
                MapCoord::new(5, 5, 2),
                BlueprintTemplate::DiningPairs {
                    table_count: tables,
                    columns,
                },
            )?;
            let chairs = source
                .dining_pairs()
                .iter()
                .map(|&(c, _)| point(c))
                .collect::<Result<BTreeSet<_>>>()?;
            let tables_at = source
                .dining_pairs()
                .iter()
                .map(|&(_, t)| point(t))
                .collect::<Result<BTreeSet<_>>>()?;
            for (kind, expected) in [(Kind::Chair, chairs), (Kind::Table, tables_at)] {
                assert_eq!(
                    compiled
                        .room()
                        .furniture()
                        .request()
                        .slots
                        .iter()
                        .filter(|s| s.kind == kind)
                        .map(|s| s.target)
                        .collect::<BTreeSet<_>>(),
                    expected
                );
            }
            let floors = source.excavations().iter().try_fold(
                BTreeSet::new(),
                |mut set, p| -> Result<_> {
                    set.extend(cuboid(p.area)?);
                    Ok(set)
                },
            )?;
            assert_eq!(
                compiled
                    .room()
                    .terrain()
                    .floors()
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>(),
                floors
            );
            assert!(compiled.room().terrain().walls().is_empty());
            assert_eq!(
                compiled.room().furniture().request().slots.len(),
                usize::from(tables) * 2
            );
            assert_complete_access(compiled.room())?;
        }
    }
    Ok(())
}

#[test]
fn recipe_retains_constraints_exclusions_world_and_original_access_identity() -> Result<()> {
    let mut original = request(Recipe::BedroomCluster {
        rooms: 3,
        room_size: [3, 3],
    });
    original.world_folder = "Fortress_雪".into();
    original.site = 25;
    original.constraints = Constraints {
        material: Some((419, -1)),
        subtype: Some(-1),
        max_distance: 17,
    };
    original.excluded_items = vec![90, 7, 21];
    let compiled = compile_with_check(&original, WORK, &mut || Ok(()))?;
    let room = compiled.room();
    assert_eq!(room.furniture().folder(), original.world_folder);
    assert_eq!(room.furniture().site(), 25);
    assert_eq!(room.furniture().request().excluded_items, [7, 21, 90]);
    for (index, slot) in room.furniture().request().slots.iter().enumerate() {
        assert_eq!(slot.name, format!("bed_{:04}", index + 1));
        assert!(slot.after.is_empty());
        assert_eq!(slot.material, original.constraints.material);
        assert_eq!(slot.subtype, original.constraints.subtype);
        assert_eq!(slot.max_distance, original.constraints.max_distance);
    }
    assert_eq!(&room.canonical_bytes()[..8], b"DFMRIN02");
    assert_eq!(RoomIntent::decode(room.canonical_bytes())?, *room);
    let mut reordered = original.clone();
    reordered.excluded_items.reverse();
    let reordered = compile_with_check(&reordered, WORK, &mut || Ok(()))?;
    assert_eq!(reordered.room().canonical_bytes(), room.canonical_bytes());
    assert_eq!(reordered.work_units, compiled.work_units);
    for changed in [
        Request {
            origin: [6, 5, 2],
            ..original.clone()
        },
        Request {
            constraints: Constraints {
                material: Some((0, 1)),
                ..original.constraints
            },
            ..original.clone()
        },
        Request {
            excluded_items: vec![7, 21],
            ..original.clone()
        },
    ] {
        assert_ne!(
            compile_with_check(&changed, WORK, &mut || Ok(()))?
                .room()
                .digest(),
            room.digest()
        );
    }
    Ok(())
}

#[test]
fn complete_hull_and_native_coordinate_bounds_never_clip_original_geometry() -> Result<()> {
    let exact = compile_with_check(
        &request(Recipe::BedroomCluster {
            rooms: 1,
            room_size: [61, 61],
        }),
        WORK,
        &mut || Ok(()),
    )?;
    assert_eq!(exact.room().terrain().region().size, [64, 64, 1]);
    assert_eq!(
        exact
            .room()
            .terrain()
            .region()
            .volume()
            .map_err(|_| fixture_error())?,
        4096
    );
    assert!(
        compile_with_check(
            &request(Recipe::BedroomCluster {
                rooms: 1,
                room_size: [62, 61]
            }),
            WORK,
            &mut || Ok(())
        )
        .is_err()
    );
    let edge = compile_with_check(
        &request(Recipe::OfficeCluster {
            rooms: 1,
            room_size: [125, 2],
        }),
        WORK,
        &mut || Ok(()),
    )?;
    assert_eq!(edge.room().terrain().region().size[0], 128);
    assert!(
        compile_with_check(
            &request(Recipe::OfficeCluster {
                rooms: 1,
                room_size: [126, 2]
            }),
            WORK,
            &mut || Ok(())
        )
        .is_err()
    );
    let mut original = request(Recipe::BedroomCluster {
        rooms: 1,
        room_size: [2, 2],
    });
    for origin in [[2, 1, 0], [32_764, 32_764, 32_767]] {
        original.origin = origin;
        assert_complete_access(compile_with_check(&original, WORK, &mut || Ok(()))?.room())?;
    }
    for origin in [
        [1, 1, 0],
        [5, 0, 2],
        [32_766, 32_766, 2],
        [5, 5, 32_768],
        [u32::MAX, 5, 2],
    ] {
        original.origin = origin;
        assert!(compile_with_check(&original, WORK, &mut || Ok(())).is_err());
    }
    Ok(())
}

#[test]
fn invalid_recipe_capacity_and_item_constraints_are_whole_request_refusals() {
    for recipe in [
        Recipe::BedroomCluster {
            rooms: 0,
            room_size: [3, 3],
        },
        Recipe::BedroomCluster {
            rooms: 25,
            room_size: [3, 3],
        },
        Recipe::BedroomCluster {
            rooms: 1,
            room_size: [1, 2],
        },
        Recipe::OfficeCluster {
            rooms: 1,
            room_size: [2, 1],
        },
        Recipe::Dormitory {
            bed_count: 0,
            columns: 1,
        },
        Recipe::Dormitory {
            bed_count: 17,
            columns: 1,
        },
        Recipe::Dormitory {
            bed_count: 1,
            columns: 0,
        },
        Recipe::Dormitory {
            bed_count: 1,
            columns: 9,
        },
        Recipe::DiningPairs {
            table_count: 0,
            columns: 1,
        },
        Recipe::DiningPairs {
            table_count: 9,
            columns: 1,
        },
        Recipe::DiningPairs {
            table_count: 1,
            columns: 0,
        },
        Recipe::DiningPairs {
            table_count: 1,
            columns: 5,
        },
    ] {
        assert!(compile_with_check(&request(recipe), WORK, &mut || Ok(())).is_err());
    }
    let original = request(Recipe::Dormitory {
        bed_count: 1,
        columns: 1,
    });
    for constraints in [
        Constraints {
            material: Some((-1, -1)),
            ..Constraints::default()
        },
        Constraints {
            material: Some((0, -2)),
            ..Constraints::default()
        },
        Constraints {
            subtype: Some(-2),
            ..Constraints::default()
        },
        Constraints {
            max_distance: 65_533,
            ..Constraints::default()
        },
    ] {
        assert!(
            compile_with_check(
                &Request {
                    constraints,
                    ..original.clone()
                },
                WORK,
                &mut || Ok(())
            )
            .is_err()
        );
    }
    for excluded_items in [vec![1, 1], vec![u32::MAX]] {
        assert!(
            compile_with_check(
                &Request {
                    excluded_items,
                    ..original.clone()
                },
                WORK,
                &mut || Ok(())
            )
            .is_err()
        );
    }
    assert!(
        compile_with_check(
            &Request {
                world_folder: String::new(),
                ..original
            },
            WORK,
            &mut || Ok(())
        )
        .is_err()
    );
}

#[test]
fn exact_work_and_every_cancellation_boundary_refuse_without_a_partial_room() -> Result<()> {
    let original = request(Recipe::BedroomCluster {
        rooms: 2,
        room_size: [2, 2],
    });
    let mut calls = 0;
    let baseline = compile_with_check(&original, WORK, &mut || {
        calls += 1;
        Ok(())
    })?;
    assert!(calls > 2);
    assert_eq!(
        compile_with_check(&original, baseline.work_units, &mut || Ok(()))?,
        baseline
    );
    for maximum in [0, baseline.work_units - 1] {
        assert_eq!(
            compile_with_check(&original, maximum, &mut || Ok(()))
                .err()
                .ok_or_else(fixture_error)?
                .code,
            ErrorCode::BudgetExceeded
        );
    }
    for stop in 1..=calls {
        let mut called = 0;
        let error = compile_with_check(&original, WORK, &mut || {
            called += 1;
            if called == stop {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "cancel recipe compilation",
                ))
            } else {
                Ok(())
            }
        })
        .err()
        .ok_or_else(fixture_error)?;
        assert_eq!(error.code, ErrorCode::CancellationRequested);
        assert_eq!(called, stop);
    }
    Ok(())
}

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
        temperature_1: 10_015,
        temperature_2: 10_015,
    })
}

fn published(
    room: &RoomIntent,
    missing_last: bool,
    blocked: Option<[u32; 3]>,
) -> Result<LiveSpatialState> {
    let region = room.terrain().region();
    let mut map = MapRegion {
        region,
        cells: vec![tile(Shape::Wall); region.volume().map_err(|_| fixture_error())?],
    };
    for &position in room.terrain().floors() {
        let index = map.region.index(position).ok_or_else(fixture_error)?;
        map.cells[index] = tile(Shape::Floor);
    }
    if let Some(position) = blocked {
        let index = map.region.index(position).ok_or_else(fixture_error)?;
        map.cells[index] = tile(Shape::Wall);
    }
    let entrance = room.entrance().ok_or_else(fixture_error)?;
    let slots = &room.furniture().request().slots;
    let count = slots.len() - usize::from(missing_last);
    let items = slots
        .iter()
        .take(count)
        .enumerate()
        .map(|(index, slot)| LiveItem {
            native_id: 100 + index as u32,
            item_type: 1,
            type_key: slot.kind.native_key().into(),
            subtype: -1,
            material_type: 419,
            material_index: -1,
            stack_size: 1,
            raw_position: MapCoord::new(entrance[0] as i32, entrance[1] as i32, entrance[2] as i32),
            flags: 64,
            container_native_id: None,
            holder_building_native_id: None,
        })
        .collect();
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "test-df".into(),
            dfhack_version: "test-dfhack".into(),
            year: 250,
            year_tick: 100,
            paused: true,
            site_id: SITE as i32,
            world_folder: FOLDER.into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: 100_000,
        buildings: Vec::new(),
        items,
        attachments: Vec::new(),
    };
    let terrain = LiveMapObservation {
        bridge_generation: 7,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
        year: 250,
        year_tick: 100,
        paused: true,
        site_id: SITE,
        world_folder: FOLDER.into(),
        map_dimensions: [256, 256, 128],
        map,
    };
    let operations_bytes = operations.encode_profile(OperationsProfile::PagedV1_4)?;
    let terrain_bytes = terrain.encode_payload()?;
    let mut bytes = b"DFMS1600".to_vec();
    for part in [&operations_bytes, &terrain_bytes] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(part);
    }
    let observed =
        LiveSpatialObservation::decode_payload(&bytes, 7, "test-df".into(), "test-dfhack".into())?;
    let mut state = LiveSpatialState::default();
    state.publish(observed)?;
    Ok(state)
}
fn context(state: &LiveSpatialState) -> Result<OperationContext> {
    Ok(OperationContext {
        session_id: SessionId::new(37),
        request_id: RequestId::new(1),
        anchor: state.snapshot().ok_or_else(fixture_error)?.anchor(),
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
    })
}

#[test]
fn complete_recipes_feed_actual_observed_delivery_and_retained_access_preflight() -> Result<()> {
    for recipe in [
        Recipe::BedroomCluster {
            rooms: 24,
            room_size: [2, 2],
        },
        Recipe::OfficeCluster {
            rooms: 24,
            room_size: [2, 2],
        },
        Recipe::Dormitory {
            bed_count: 16,
            columns: 8,
        },
        Recipe::DiningPairs {
            table_count: 8,
            columns: 4,
        },
    ] {
        let compiled = compile_with_check(&request(recipe), WORK, &mut || Ok(()))?;
        let room = compiled.room();
        let state = published(room, false, None)?;
        let ctx = context(&state)?;
        let planned = route::plan_sequenced(
            &state,
            &ctx,
            FOLDER,
            SITE,
            room.furniture().request(),
            route::Options {
                max_route_steps: route::MAX_ROUTE_STEPS,
                maximum_work: route::MAX_WORK,
            },
        )?;
        let allocation = planned
            .original
            .allocation
            .as_ref()
            .ok_or_else(fixture_error)?;
        assert!(allocation.shortage.is_none());
        assert_eq!(
            allocation.assignments.len(),
            room.furniture().request().slots.len()
        );
        let delivery = planned
            .delivery_sequence
            .as_ref()
            .ok_or_else(fixture_error)?;
        assert_ne!(delivery.status, route::DeliveryStatus::Blocked);
        assert_eq!(delivery.routes.len(), allocation.assignments.len());
        let map_digest = state
            .observation()
            .ok_or_else(fixture_error)?
            .terrain()
            .source_digest()?;
        let preflight =
            preflight_with_check(&state, &ctx, room, map_digest, route::MAX_WORK, &mut || {
                Ok(())
            })?;
        assert!(preflight.terrain.terrain_met());
        assert!(preflight.access.as_ref().is_some_and(|a| a.established()));
        assert_eq!(preflight.room_intent_digest, room.digest());

        let scarce = published(room, true, None)?;
        let shortage = route::plan_sequenced(
            &scarce,
            &context(&scarce)?,
            FOLDER,
            SITE,
            room.furniture().request(),
            route::Options {
                max_route_steps: route::MAX_ROUTE_STEPS,
                maximum_work: route::MAX_WORK,
            },
        )?;
        let missing = shortage.original.allocation.ok_or_else(fixture_error)?;
        assert!(missing.assignments.is_empty());
        assert_eq!(
            missing.maximum_assignable + 1,
            room.furniture().request().slots.len()
        );
        assert!(shortage.delivery_sequence.is_none());

        let obstructed = published(room, false, room.entrance())?;
        let observed = obstructed
            .observation()
            .ok_or_else(fixture_error)?
            .terrain()
            .source_digest()?;
        let preflight = preflight_with_check(
            &obstructed,
            &context(&obstructed)?,
            room,
            observed,
            route::MAX_WORK,
            &mut || Ok(()),
        )?;
        assert!(!preflight.terrain.terrain_met());
        assert!(preflight.access.as_ref().is_some_and(|a| !a.established()));
    }
    Ok(())
}
