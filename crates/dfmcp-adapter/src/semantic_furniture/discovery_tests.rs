use super::*;
use crate::live_jobs::{LiveJob, LiveJobObservation};
use crate::live_operations::JobItemAttachment;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, Digest32, FortressId, GameTick, ObservationCursor, RequestId,
    SessionId, StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::Region;

#[path = "discovery_route_tests.rs"]
mod route_tests;

#[path = "discovery_ranked_tests.rs"]
mod ranked_tests;

fn fixture() -> (MapRegion, LiveOperationsObservation) {
    let tile = Tile {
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
    };
    let map = MapRegion {
        region: Region {
            origin: [10, 10, 2],
            size: [5, 4, 2],
        },
        cells: vec![Cell::Visible(tile); 40],
    };
    let items = [(7, [10, 10, 2]), (8, [14, 13, 3])]
        .into_iter()
        .map(|(native_id, p)| LiveItem {
            native_id,
            item_type: 1,
            type_key: "BED".into(),
            subtype: -1,
            material_type: 4,
            material_index: 2,
            stack_size: 1,
            raw_position: MapCoord::new(p[0], p[1], p[2]),
            flags: 1 << 6,
            container_native_id: None,
            holder_building_native_id: None,
        })
        .collect();
    let observed = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 3,
            df_version: "df".into(),
            dfhack_version: "dfhack".into(),
            year: 0,
            year_tick: 100,
            paused: true,
            site_id: 1,
            world_folder: "discovery".into(),
            next_job_id: 1,
            jobs: Vec::new(),
        },
        next_building_id: 1,
        next_item_id: 9,
        buildings: Vec::new(),
        items,
        attachments: Vec::new(),
    };
    (map, observed)
}
fn policy() -> DiscoveryPolicy {
    DiscoveryPolicy {
        scope: MapCuboid {
            min: MapCoord::new(0, 0, 0),
            max: MapCoord::new(63, 63, 7),
        },
        protected: Vec::new(),
    }
}
fn request() -> DiscoveryRequest {
    DiscoveryRequest {
        kind: BuildKind::Bed,
        item: None,
        target: None,
        offset: 0,
        limit: 32,
        max_pairs: 4096,
        route: None,
    }
}
fn context() -> OperationContext {
    OperationContext {
        session_id: SessionId::new(1),
        request_id: RequestId::new(2),
        anchor: StateAnchor {
            fortress_id: FortressId::new(1),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(100),
            state_hash: Digest32::of_bytes(b"furniture observation"),
        },
        budget: WorkBudget {
            max_bytes: 1024 * 1024 * 1024,
            max_entities: 32768,
            max_actions: 1,
            max_wall_millis: 60000,
            max_output_tokens: 32768,
            max_game_ticks: 0,
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                max_risk: RiskTier::ReadOnly,
                scope: CapabilityScope::default(),
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    }
}
fn search(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    request: DiscoveryRequest,
) -> Result<DiscoveryPage> {
    discover(map, observed, &policy(), request, &context(), || Ok(()))
}

#[test]
fn paging_covers_each_item_target_pair_once_in_source_order() -> Result<()> {
    let (map, observed) = fixture();
    let mut expected = Vec::new();
    for z in 2..=3 {
        for y in 11..=12 {
            for x in 11..=13 {
                for item in [7, 8] {
                    expected.push(BuildSelection::new(BuildKind::Bed, item, [x, y, z])?);
                }
            }
        }
    }
    for (limit, max_pairs) in [(1, 1), (3, 7), (7, 2), (32, 4096)] {
        let mut query = DiscoveryRequest {
            limit,
            max_pairs,
            ..request()
        };
        let mut found = Vec::new();
        let mut examined = 0;
        loop {
            let page = search(&map, &observed, query)?;
            assert_eq!(page.total_pairs, expected.len());
            assert_eq!(page.eligible_items, 2);
            assert!(page.rejected_pairs.is_empty());
            examined += page.examined;
            found.extend(page.candidates.iter().map(|candidate| candidate.selection));
            let Some(next) = page.next_offset else { break };
            assert_eq!(next, query.offset + page.examined);
            query.offset = next;
        }
        assert_eq!(found, expected);
        assert_eq!(examined, expected.len());
    }
    Ok(())
}

#[test]
fn item_and_target_filters_resolve_exact_canonical_identities() -> Result<()> {
    let (map, mut observed) = fixture();
    observed.items[1].type_key = "Bed".into();
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(8)),
        target: Some([12, 12, 3]),
        ..request()
    };
    let page = search(&map, &observed, selected)?;
    assert_eq!(page.candidates.len(), 1);
    assert_eq!(page.total_pairs, 1);
    assert_eq!(page.considered_items, 1);
    assert_eq!(page.candidates[0].selection.item_id(), 8);
    assert_eq!(page.candidates[0].selection.target(), [12, 12, 3]);
    assert!(
        search(
            &map,
            &observed,
            DiscoveryRequest {
                item: Some(EntityId::new(8)),
                ..selected
            }
        )
        .is_err()
    );
    assert!(
        search(
            &map,
            &observed,
            DiscoveryRequest {
                target: Some([10, 12, 3]),
                ..selected
            }
        )
        .is_err()
    );
    assert!(
        search(
            &map,
            &observed,
            DiscoveryRequest {
                offset: 2,
                ..selected
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn unsuitable_items_are_explained_without_substituting_a_selected_item() -> Result<()> {
    let (map, original) = fixture();
    for variant in 0..7 {
        let mut observed = original.clone();
        match variant {
            0 => observed.items[0].flags |= 1 << 1,
            1 => observed.items[0].stack_size = 2,
            2 => observed.items[0].material_type = -1,
            3 => observed.items[0].type_key = "TABLE".into(),
            4 => observed.items[0].raw_position = MapCoord::new(50, 50, 2),
            5 => observed.items[0].container_native_id = Some(8),
            _ => observed.items[0].raw_position = MapCoord::new(-1, -1, -1),
        }
        let page = search(
            &map,
            &observed,
            DiscoveryRequest {
                item: Some(item_entity_id(7)),
                ..request()
            },
        )?;
        assert!(page.candidates.is_empty(), "variant {variant}");
        assert_eq!(page.rejected_items.values().sum::<usize>(), 1);
        assert_eq!(page.total_pairs, 0);
        assert!(page.next_offset.is_none());
    }
    Ok(())
}

#[test]
fn hidden_missing_or_hazardous_halo_never_becomes_a_candidate() -> Result<()> {
    let (original, observed) = fixture();
    let selected = DiscoveryRequest {
        target: Some([11, 11, 2]),
        ..request()
    };
    for y in 10..=12 {
        for x in 10..=12 {
            for variant in 0..6 {
                let mut map = original.clone();
                let index = map
                    .region
                    .index([x, y, 2])
                    .ok_or_else(|| invalid("fixture halo"))?;
                let Cell::Visible(mut tile) = map.cells[index] else {
                    return Err(invalid("fixture tile"));
                };
                map.cells[index] = match variant {
                    0 => Cell::Hidden,
                    1 => Cell::Unallocated,
                    _ => {
                        match variant {
                            2 => tile.liquid_depth = 1,
                            3 => tile.magma = true,
                            4 => tile.temperature_1 = 10081,
                            _ => tile.temperature_2 = 10081,
                        }
                        Cell::Visible(tile)
                    }
                };
                assert!(
                    search(&map, &observed, selected)?.candidates.is_empty(),
                    "{x},{y} variant {variant}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn targets_need_clear_floor_and_a_side_stance_within_operator_bounds() -> Result<()> {
    let (original, observed) = fixture();
    let selected = DiscoveryRequest {
        target: Some([11, 11, 2]),
        ..request()
    };
    for variant in 0..5 {
        let mut map = original.clone();
        let index = map
            .region
            .index([11, 11, 2])
            .ok_or_else(|| invalid("fixture target"))?;
        let Cell::Visible(mut tile) = map.cells[index] else {
            return Err(invalid("fixture tile"));
        };
        match variant {
            0 => tile.shape = Shape::Wall,
            1 => tile.dig_designation = 1,
            2 => tile.building_occupancy = 1,
            3 => tile.unit_occupancy = 1,
            _ => {
                for p in [[10, 11, 2], [12, 11, 2], [11, 10, 2], [11, 12, 2]] {
                    let i = map
                        .region
                        .index(p)
                        .ok_or_else(|| invalid("fixture neighbor"))?;
                    let mut blocked = tile;
                    blocked.shape = Shape::Wall;
                    map.cells[i] = Cell::Visible(blocked);
                }
            }
        }
        map.cells[index] = Cell::Visible(tile);
        assert!(search(&map, &observed, selected)?.candidates.is_empty());
    }
    for protected in [false, true] {
        let mut restricted = policy();
        let area = MapCuboid {
            min: MapCoord::new(11, 11, 2),
            max: MapCoord::new(12, 12, 2),
        };
        if protected {
            restricted.protected.push(area);
        } else {
            restricted.scope = area;
        }
        let page = discover(
            &original,
            &observed,
            &restricted,
            selected,
            &context(),
            || Ok(()),
        )?;
        assert!(page.candidates.is_empty());
    }
    Ok(())
}

#[test]
fn jobs_and_item_attachments_exclude_observed_conflicts() -> Result<()> {
    let (map, mut observed) = fixture();
    observed.jobs.jobs.push(LiveJob {
        native_id: 0,
        job_type: 1,
        type_key: "ConstructBuilding".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(11, 11, 2),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 1,
        required_item_filter_count: 0,
    });
    observed.attachments.push(JobItemAttachment {
        job_native_id: 0,
        item_native_id: 7,
        role: 0,
        filter_index: -1,
    });
    let page = search(
        &map,
        &observed,
        DiscoveryRequest {
            target: Some([11, 11, 2]),
            ..request()
        },
    )?;
    assert_eq!(page.eligible_items, 1);
    assert_eq!(
        page.rejected_items.get("contained_held_or_job_attached"),
        Some(&1)
    );
    assert_eq!(page.rejected_pairs.get("occupied_or_job"), Some(&1));
    assert!(page.candidates.is_empty());
    Ok(())
}

#[test]
fn empty_pages_keep_continuation_and_empty_supply_does_not_scan_target_pairs() -> Result<()> {
    let (mut map, observed) = fixture();
    let index = map
        .region
        .index([11, 11, 2])
        .ok_or_else(|| invalid("fixture target"))?;
    map.cells[index] = Cell::Hidden;
    let mut query = DiscoveryRequest {
        max_pairs: 2,
        ..request()
    };
    let first = search(&map, &observed, query)?;
    assert!(first.candidates.is_empty());
    assert_eq!(first.next_offset, Some(2));
    query.offset = first
        .next_offset
        .ok_or_else(|| invalid("continuation absent"))?;
    let mut later = Vec::new();
    loop {
        let page = search(&map, &observed, query)?;
        later.extend(page.candidates);
        let Some(next) = page.next_offset else { break };
        query.offset = next;
    }
    assert!(!later.is_empty());
    let empty = search(
        &map,
        &observed,
        DiscoveryRequest {
            kind: BuildKind::Chair,
            ..request()
        },
    )?;
    assert_eq!(empty.examined, 0);
    assert_eq!(empty.total_pairs, 0);
    assert_eq!(empty.total_targets, 12);
    Ok(())
}

#[test]
fn bounds_cancellation_and_revoked_read_authority_fail_without_partial_pages() -> Result<()> {
    let (map, observed) = fixture();
    for gate in 0..4 {
        let mut c = context();
        match gate {
            0 => c.budget.max_bytes = required_bytes(&map, &observed, &policy(), request())? - 1,
            1 => c.budget.max_entities = 1,
            2 => c.cancellation_requested = true,
            _ => c.grants.retain(|g| g.capability != Capability::Observe),
        }
        assert!(discover(&map, &observed, &policy(), request(), &c, || Ok(())).is_err());
    }
    let mut calls = 0;
    let failure = discover(&map, &observed, &policy(), request(), &context(), || {
        calls += 1;
        if calls >= 4 {
            Err(DfmcpError::new(
                ErrorCode::CancellationRequested,
                "withdrawn",
            ))
        } else {
            Ok(())
        }
    });
    assert!(matches!(failure, Err(cause) if cause.code == ErrorCode::CancellationRequested));
    assert_eq!(calls, 4);
    Ok(())
}
