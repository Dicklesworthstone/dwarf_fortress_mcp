use super::*;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, Digest32, FortressId, GameTick, ObservationCursor, RequestId,
    SessionId, StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::{Region, Tile};

fn fixture_map(region: Region) -> Result<MapRegion> {
    let tile = Tile {
        native_tiletype: 1,
        shape: Shape::Wall,
        liquid_depth: 0,
        magma: false,
        traffic: 0,
        dig_designation: 0,
        building_occupancy: 0,
        unit_occupancy: 0,
        walkable_region: 0,
        temperature_1: 10015,
        temperature_2: 10015,
    };
    Ok(MapRegion {
        region,
        cells: vec![Cell::Visible(tile); region.volume().map_err(|_| invalid("fixture region"))?],
    })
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
        width: 2,
        height: 2,
        offset: 0,
        limit: 32,
        max_origins: 4096,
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
            state_hash: Digest32::of_bytes(b"observed map"),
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
    jobs: &[MapCoord],
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
) -> Result<DiscoveryPage> {
    discover(map, jobs, policy, request, &context(), || Ok(()))
}

#[test]
fn pages_cover_every_origin_once_including_block_boundaries_and_z_levels() -> Result<()> {
    let map = fixture_map(Region {
        origin: [12, 12, 1],
        size: [9, 8, 4],
    })?;
    let mut expected = Vec::new();
    for z in 2..=3 {
        for y in 13..=17 {
            for x in 13..=18 {
                expected.push([x, y, z, 2, 2]);
            }
        }
    }
    for (limit, max_origins) in [(1, 1), (2, 7), (7, 2), (32, 4096)] {
        let mut request = DiscoveryRequest {
            limit,
            max_origins,
            ..request()
        };
        let mut found = Vec::new();
        let mut examined = 0;
        loop {
            let page = search(&map, &[], &policy(), request)?;
            assert_eq!(page.total_origins, expected.len());
            assert!(page.rejected.is_empty());
            examined += page.examined;
            found.extend(page.candidates.iter().map(|r| r.coordinates()));
            let Some(next) = page.next_offset else { break };
            assert_eq!(next, request.offset + page.examined);
            request.offset = next;
        }
        assert_eq!(found, expected);
        assert_eq!(examined, expected.len());
        assert!(found.iter().any(|r| r[0] == 15));
    }
    Ok(())
}

#[test]
fn hidden_missing_and_known_hazards_anywhere_in_full_halo_refuse() -> Result<()> {
    let original = fixture_map(Region {
        origin: [2, 2, 1],
        size: [4, 4, 3],
    })?;
    assert_eq!(
        search(&original, &[], &policy(), request())?
            .candidates
            .len(),
        1
    );
    for index in 0..original.cells.len() {
        for variant in 0..6 {
            let mut changed = original.clone();
            changed.cells[index] = match variant {
                0 => Cell::Hidden,
                1 => Cell::Unallocated,
                _ => {
                    let Cell::Visible(mut tile) = original.cells[index] else {
                        return Err(invalid("visible fixture tile missing"));
                    };
                    match variant {
                        2 => tile.liquid_depth = 1,
                        3 => tile.magma = true,
                        4 => tile.temperature_1 = 10081,
                        _ => tile.temperature_2 = 10081,
                    }
                    Cell::Visible(tile)
                }
            };
            let page = search(&changed, &[], &policy(), request())?;
            assert!(
                page.candidates.is_empty(),
                "halo cell {index}, variant {variant}"
            );
            assert_eq!(page.rejected.values().sum::<usize>(), 1);
            assert!(page.next_offset.is_none());
        }
    }
    Ok(())
}

#[test]
fn target_shape_designations_occupancy_and_observed_jobs_are_not_offered() -> Result<()> {
    let original = fixture_map(Region {
        origin: [2, 2, 1],
        size: [4, 4, 3],
    })?;
    for position in [[3, 3, 2], [4, 3, 2], [3, 4, 2], [4, 4, 2]] {
        let index = original
            .region
            .index(position)
            .ok_or_else(|| invalid("fixture target index"))?;
        for variant in 0..6 {
            let mut changed = original.clone();
            let Cell::Visible(tile) = &mut changed.cells[index] else {
                return Err(invalid("visible fixture tile missing"));
            };
            match variant {
                0 => tile.shape = Shape::Floor,
                1 => tile.shape = Shape::Other,
                2 => tile.dig_designation = 1,
                3 => tile.building_occupancy = 1,
                4 => tile.unit_occupancy = 1,
                _ => tile.unit_occupancy = 2,
            }
            assert!(
                search(&changed, &[], &policy(), request())?
                    .candidates
                    .is_empty()
            );
        }
        let job = MapCoord::new(position[0] as i32, position[1] as i32, position[2] as i32);
        assert_eq!(
            search(&original, &[job], &policy(), request())?.rejected,
            BTreeMap::from([(DiscoveryBlocker::OccupiedOrJob, 1)])
        );
    }
    // A job elsewhere in the halo cannot manufacture a target occupancy claim.
    assert_eq!(
        search(&original, &[MapCoord::new(2, 2, 1)], &policy(), request())?
            .candidates
            .len(),
        1
    );
    Ok(())
}

#[test]
fn policy_covers_whole_shared_blocks_and_search_continues_after_rejection() -> Result<()> {
    let map = fixture_map(Region {
        origin: [13, 2, 1],
        size: [7, 4, 3],
    })?;
    let mut policy = policy();
    // Target [14,3,2] is clear; a protected tile elsewhere in its scheduling
    // block still rules it out. The crossing origin x=15 is also refused.
    policy.protected.push(MapCuboid::new(
        MapCoord::new(0, 0, 2),
        MapCoord::new(0, 0, 2),
    )?);
    let page = search(&map, &[], &policy, request())?;
    assert_eq!(
        page.candidates
            .iter()
            .map(|r| r.coordinates())
            .collect::<Vec<_>>(),
        vec![[16, 3, 2, 2, 2], [17, 3, 2, 2, 2]]
    );
    assert_eq!(
        page.rejected.get(&DiscoveryBlocker::ProtectedBlock),
        Some(&2)
    );
    policy.protected.clear();
    policy.scope = MapCuboid::new(MapCoord::new(13, 2, 1), MapCoord::new(19, 5, 3))?;
    let page = search(&map, &[], &policy, request())?;
    assert!(page.candidates.is_empty());
    assert_eq!(page.rejected.get(&DiscoveryBlocker::OutsideScope), Some(&4));
    Ok(())
}

#[test]
fn bounded_search_has_resumable_negative_pages_and_exact_empty_domains() -> Result<()> {
    let mut map = fixture_map(Region {
        origin: [0, 0, 0],
        size: [8, 8, 3],
    })?;
    map.cells.fill(Cell::Hidden);
    let page = search(
        &map,
        &[],
        &policy(),
        DiscoveryRequest {
            max_origins: 3,
            ..request()
        },
    )?;
    assert_eq!(
        (page.examined, page.total_origins, page.next_offset),
        (3, 25, Some(3))
    );
    assert!(page.candidates.is_empty());
    let last = search(
        &map,
        &[],
        &policy(),
        DiscoveryRequest {
            offset: 24,
            ..request()
        },
    )?;
    assert_eq!((last.examined, last.next_offset), (1, None));
    let empty = search(
        &map,
        &[],
        &policy(),
        DiscoveryRequest {
            offset: 25,
            ..request()
        },
    )?;
    assert_eq!(empty.examined, 0);
    assert!(
        search(
            &map,
            &[],
            &policy(),
            DiscoveryRequest {
                offset: 26,
                ..request()
            }
        )
        .is_err()
    );
    for size in [[2, 2, 3], [8, 8, 2], [1, 1, 1]] {
        let small = fixture_map(Region {
            origin: [0, 0, 0],
            size,
        })?;
        let page = search(&small, &[], &policy(), request())?;
        assert_eq!(
            (page.examined, page.total_origins, page.next_offset),
            (0, 0, None)
        );
    }
    Ok(())
}

#[test]
fn authority_work_budgets_and_interruptions_never_return_a_successful_prefix() -> Result<()> {
    let map = fixture_map(Region {
        origin: [0, 0, 0],
        size: [8, 8, 3],
    })?;
    let original = map.clone();
    for capability in [Capability::Observe, Capability::Query] {
        let mut c = context();
        c.grants.retain(|g| g.capability != capability);
        assert_eq!(
            discover(&map, &[], &policy(), request(), &c, || Ok(()))
                .err()
                .ok_or_else(|| invalid("expected discovery refusal"))?
                .code,
            ErrorCode::CapabilityDenied
        );
    }
    let mut c = context();
    c.budget.max_bytes = required_bytes(&map, 0, &policy(), request())? - 1;
    assert_eq!(
        discover(&map, &[], &policy(), request(), &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected discovery refusal"))?
            .code,
        ErrorCode::BudgetExceeded
    );
    c = context();
    c.budget.max_entities = (map.cells.len() - 1) as u32;
    assert_eq!(
        discover(&map, &[], &policy(), request(), &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected discovery refusal"))?
            .code,
        ErrorCode::BudgetExceeded
    );
    let mut checks = 0;
    assert_eq!(
        discover(&map, &[], &policy(), request(), &context(), || {
            checks += 1;
            if checks == 4 {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "cancelled",
                ))
            } else {
                Ok(())
            }
        })
        .err()
        .ok_or_else(|| invalid("expected interruption"))?
        .code,
        ErrorCode::CancellationRequested
    );
    assert_eq!(map, original);
    for changed in [
        DiscoveryRequest {
            width: 0,
            ..request()
        },
        DiscoveryRequest {
            height: 9,
            ..request()
        },
        DiscoveryRequest {
            limit: 33,
            ..request()
        },
        DiscoveryRequest {
            max_origins: 4097,
            ..request()
        },
    ] {
        assert!(search(&map, &[], &policy(), changed).is_err());
    }
    let mut malformed = map;
    malformed.cells.pop();
    assert!(search(&malformed, &[], &policy(), request()).is_err());
    Ok(())
}

fn search_from(
    map: &MapRegion,
    jobs: &[MapCoord],
    policy: &DiscoveryPolicy,
    request: DiscoveryRequest,
    root: [u32; 3],
) -> Result<DiscoveryPage> {
    discover_from(map, jobs, policy, request, Some(root), &context(), || Ok(()))
}

#[test]
fn modeled_approach_requires_a_connected_side_stance_and_retains_canonical_distance() -> Result<()> {
    let mut map = fixture_map(Region { origin: [0, 0, 0], size: [9, 7, 3] })?;
    let root = [1, 3, 1];
    let target = [5, 3, 1, 2, 2];
    let request = request();
    assert!(search_from(&map, &[], &policy(), request, root).is_err());
    for x in 1..=4 {
        let index = map.region.index([x, 3, 1]).ok_or_else(|| invalid("fixture index"))?;
        let Cell::Visible(tile) = &mut map.cells[index] else { return Err(invalid("fixture tile")); };
        tile.shape = Shape::Floor;
        tile.walkable_region = 1;
    }
    let result = search_from(&map, &[], &policy(), request, root)?;
    assert_eq!(result.approaches.get(&target), Some(&([4, 3, 1], 3)));
    assert!(result.rejected.contains_key(&DiscoveryBlocker::NoObservedApproach));
    assert_eq!(result.approaches.len(), result.candidates.len());
    let blocked = search_from(&map, &[MapCoord::new(3, 3, 1)], &policy(), request, root)?;
    assert!(!blocked.approaches.contains_key(&target));
    assert!(search_from(&map, &[MapCoord::new(1, 3, 1)], &policy(), request, root).is_err());
    let root = [4, 3, 1];
    assert_eq!(search_from(&map, &[], &policy(), request, root)?.approaches.get(&target), Some(&([4, 3, 1], 0)));
    Ok(())
}

#[test]
fn route_to_mining_stance_checks_intermediate_terrain_and_keeps_paged_results() -> Result<()> {
    let mut map = fixture_map(Region {
        origin: [11, 2, 1],
        size: [12, 8, 3],
    })?;
    let root = [12, 4, 2];
    for x in 12..=18 {
        let index = map.region.index([x, 4, 2]).ok_or_else(|| invalid("route fixture index"))?;
        let Cell::Visible(tile) = &mut map.cells[index] else { return Err(invalid("fixture tile")); };
        tile.shape = Shape::Floor;
        tile.walkable_region = 2;
    }
    let target = [19, 4, 2, 2, 2];
    let request = request();
    let full = search_from(&map, &[], &policy(), request, root)?;
    assert_eq!(full.approaches.get(&target), Some(&([18, 4, 2], 6)));
    let mut next = DiscoveryRequest { limit: 2, max_origins: 3, ..request };
    let mut paged = Vec::new();
    loop {
        let page = search_from(&map, &[], &policy(), next, root)?;
        paged.extend(page.candidates);
        let Some(offset) = page.next_offset else { break };
        next.offset = offset;
    }
    assert_eq!(paged, full.candidates);
    // Outside the target's scheduling block and halo, but on its only approach.
    let gate = [14, 4, 2];
    let idx = map.region.index(gate).ok_or_else(|| invalid("gate index"))?;
    for variant in 0..7 {
        let mut changed = map.clone();
        let Cell::Visible(tile) = &mut changed.cells[idx] else { return Err(invalid("fixture tile")); };
        match variant {
            0 => tile.temperature_2 = MAX_OBSERVED_TEMPERATURE + 1,
            1 => tile.dig_designation = 1,
            2 => tile.walkable_region = 0,
            3 => tile.unit_occupancy = 1,
            4 => tile.liquid_depth = 1,
            5 => changed.cells[idx] = Cell::Hidden,
            _ => changed.cells[idx] = Cell::Unallocated,
        }
        assert!(!search_from(&changed, &[], &policy(), request, root)?.approaches.contains_key(&target));
    }
    let p = MapCoord::new(14, 4, 2);
    let mut protected = policy();
    protected.protected.push(MapCuboid::new(p, p)?);
    assert!(!search_from(&map, &[], &protected, request, root)?.approaches.contains_key(&target));
    Ok(())
}
