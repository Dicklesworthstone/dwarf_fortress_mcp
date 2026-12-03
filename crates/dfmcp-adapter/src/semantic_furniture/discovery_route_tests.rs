use super::*;

fn routed() -> DiscoveryRequest {
    DiscoveryRequest {
        route: Some(RouteRequest {
            max_steps: MAX_ROUTE_STEPS,
            max_work: MAX_ROUTE_WORK,
        }),
        ..request()
    }
}
fn point_area(p: [i32; 3]) -> MapCuboid {
    let point = MapCoord::new(p[0], p[1], p[2]);
    MapCuboid {
        min: point,
        max: point,
    }
}
fn edit_tile(map: &mut MapRegion, p: [u32; 3], edit: impl FnOnce(&mut Tile)) -> Result<()> {
    let i = map
        .region
        .index(p)
        .ok_or_else(|| invalid("test coordinate"))?;
    let Cell::Visible(tile) = &mut map.cells[i] else {
        return Err(invalid("test tile is not visible"));
    };
    edit(tile);
    Ok(())
}
fn route(page: &DiscoveryPage) -> Result<&CandidateRoute> {
    page.candidates
        .first()
        .and_then(|v| v.route.as_ref())
        .ok_or_else(|| invalid("test route absent"))
}
fn coverage(page: &DiscoveryPage) -> Result<&RouteCoverage> {
    page.routes
        .as_ref()
        .ok_or_else(|| invalid("test route coverage absent"))
}
fn corridor() -> Result<(MapRegion, LiveOperationsObservation)> {
    let (original, mut observed) = fixture();
    let Cell::Visible(mut tile) = original.cells[0] else {
        return Err(invalid("test fixture tile"));
    };
    tile.shape = Shape::Wall;
    let region = Region {
        origin: [10, 10, 2],
        size: [9, 5, 1],
    };
    let mut map = MapRegion {
        region,
        cells: vec![Cell::Visible(tile); region.volume().map_err(|_| invalid("test volume"))?],
    };
    for x in 10..=18 {
        edit_tile(&mut map, [x, 12, 2], |t| t.shape = Shape::Floor)?;
    }
    observed.items[0].raw_position = MapCoord::new(10, 12, 2);
    Ok((map, observed))
}
fn job_at(position: [i32; 3]) -> LiveJob {
    LiveJob {
        native_id: 0,
        job_type: 1,
        type_key: "ConstructBuilding".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(position[0], position[1], position[2]),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 0,
        required_item_filter_count: 0,
    }
}
fn oracle_witness(
    page: &DiscoveryPage,
    candidate: &DiscoveryCandidate,
    path: &[[u32; 3]],
) -> Result<Digest32> {
    let model = coverage(page)?;
    let mut bytes = b"dfmcp-furniture-delivery-path/1\0".to_vec();
    bytes.extend_from_slice(model.map_digest.as_bytes());
    bytes.extend_from_slice(model.operations_source_digest.as_bytes());
    bytes.extend_from_slice(model.policy_digest.as_bytes());
    bytes.extend_from_slice(
        &item_entity_id(candidate.selection.item_id())
            .get()
            .to_be_bytes(),
    );
    for p in [candidate.position, candidate.selection.target()] {
        for value in p {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    let steps = path
        .len()
        .checked_sub(1)
        .ok_or_else(|| invalid("empty oracle path"))? as u32;
    bytes.extend_from_slice(&steps.to_be_bytes());
    bytes.extend_from_slice(&(path.len() as u32).to_be_bytes());
    for p in path {
        for value in p {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    Ok(Digest32::of_bytes(&bytes))
}

#[test]
fn optional_routes_preserve_legacy_pages_and_pair_domain() -> Result<()> {
    let (map, observed) = fixture();
    let legacy = search(&map, &observed, request())?;
    assert_eq!(legacy.candidates.len(), 24);
    assert!(legacy.routes.is_none());
    assert!(legacy.candidates.iter().all(|v| v.route.is_none()));
    let expected = search(&map, &observed, routed())?;
    assert_eq!(expected.total_pairs, legacy.total_pairs);
    assert_eq!(expected.candidates.len(), 12);
    assert_eq!(
        expected.rejected_pairs.get("no_observed_delivery_route"),
        Some(&12)
    );
    assert_eq!(coverage(&expected)?.modeled_tiles, 40);
    assert!(expected.work_units >= coverage(&expected)?.work_units);
    for candidate in &expected.candidates {
        // Independent existing single-goal BFS supplies the target-rooted tie
        // oracle; reversal must hash every vertex in item-to-target order.
        let mut path = map
            .route(
                candidate.selection.target(),
                candidate.position,
                MAX_ROUTE_WORK,
            )
            .map_err(|_| invalid("oracle route"))?
            .path;
        path.reverse();
        assert_eq!(
            candidate.route.as_ref().map(|r| r.steps),
            Some(path.len() as u32 - 1)
        );
        assert_eq!(
            candidate.route.as_ref().map(|r| r.path_witness),
            Some(oracle_witness(&expected, candidate, &path)?)
        );
    }
    for (limit, max_pairs) in [(1, 1), (3, 7), (7, 2)] {
        let mut query = DiscoveryRequest {
            limit,
            max_pairs,
            ..routed()
        };
        let mut candidates = Vec::new();
        let mut examined = 0;
        loop {
            let page = search(&map, &observed, query)?;
            examined += page.examined;
            candidates.extend(page.candidates);
            let Some(next) = page.next_offset else { break };
            query.offset = next;
        }
        assert_eq!(examined, 24);
        assert_eq!(candidates, expected.candidates);
    }
    Ok(())
}

#[test]
fn disconnected_first_item_keeps_an_empty_continuation_to_later_supply() -> Result<()> {
    let (mut map, mut observed) = fixture();
    observed.items[1].raw_position = MapCoord::new(14, 13, 2);
    for y in 10..=13 {
        edit_tile(&mut map, [11, y, 2], |t| t.shape = Shape::Wall)?;
    }
    let query = DiscoveryRequest {
        target: Some([13, 12, 2]),
        max_pairs: 1,
        ..routed()
    };
    let first = search(&map, &observed, query)?;
    assert!(first.candidates.is_empty());
    assert_eq!(first.next_offset, Some(1));
    assert_eq!(first.total_pairs, 2);
    assert_eq!(
        first.rejected_pairs.get("no_observed_delivery_route"),
        Some(&1)
    );
    let later = search(&map, &observed, DiscoveryRequest { offset: 1, ..query })?;
    assert_eq!(later.candidates[0].selection.item_id(), 8);
    assert_eq!(route(&later)?.steps, 2);
    assert_eq!(later.next_offset, None);
    Ok(())
}

#[test]
fn unknown_hazardous_and_occupied_route_cells_cannot_bridge_a_corridor() -> Result<()> {
    let (original, observed) = corridor()?;
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([17, 12, 2]),
        ..routed()
    };
    assert_eq!(route(&search(&original, &observed, selected)?)?.steps, 7);
    for variant in 0..12 {
        let mut map = original.clone();
        let i = map
            .region
            .index([13, 12, 2])
            .ok_or_else(|| invalid("barrier index"))?;
        if variant < 2 {
            map.cells[i] = if variant == 0 {
                Cell::Hidden
            } else {
                Cell::Unallocated
            };
        } else {
            edit_tile(&mut map, [13, 12, 2], |tile| match variant {
                2 => tile.magma = true,
                3 => tile.liquid_depth = 1,
                4 => tile.temperature_1 = 10081,
                5 => tile.temperature_2 = 10081,
                6 => tile.dig_designation = 1,
                7 => tile.building_occupancy = 1,
                8 => tile.unit_occupancy = 1,
                9 => tile.walkable_region = 0,
                10 => tile.shape = Shape::Ramp,
                _ => tile.shape = Shape::Wall,
            })?;
        }
        let page = search(&map, &observed, selected)?;
        assert!(page.candidates.is_empty(), "variant {variant}");
        assert_eq!(
            page.rejected_pairs.get("no_observed_delivery_route"),
            Some(&1),
            "variant {variant}"
        );
        let model = coverage(&page)?;
        assert_eq!(model.tiles, 45);
        assert_eq!(model.hidden_tiles, usize::from(variant == 0));
        assert_eq!(model.unallocated_tiles, usize::from(variant == 1));
        assert_eq!(
            model.visible_tiles + model.hidden_tiles + model.unallocated_tiles,
            model.tiles
        );
        assert_eq!(
            model.modeled_tiles + model.excluded_visible_tiles,
            model.visible_tiles
        );
    }
    Ok(())
}

#[test]
fn delivery_routes_respect_jobs_protected_cells_and_scope_before_expansion() -> Result<()> {
    let (map, original) = corridor()?;
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([17, 12, 2]),
        ..routed()
    };
    let mut observed = original.clone();
    observed.jobs.jobs.push(job_at([13, 12, 2]));
    let job_page = search(&map, &observed, selected)?;
    assert_eq!(
        job_page.rejected_pairs.get("no_observed_delivery_route"),
        Some(&1)
    );
    let mut restricted = policy();
    restricted.protected.push(point_area([13, 12, 2]));
    let protected_page = discover(
        &map,
        &original,
        &restricted,
        selected,
        &context(),
        || Ok(()),
    )?;
    assert_eq!(
        protected_page
            .rejected_pairs
            .get("no_observed_delivery_route"),
        Some(&1)
    );

    let mut detour = map;
    for cell in &mut detour.cells {
        if let Cell::Visible(tile) = cell {
            tile.shape = Shape::Floor;
        }
    }
    for y in 11..=13 {
        edit_tile(&mut detour, [13, y, 2], |t| t.shape = Shape::Wall)?;
    }
    let wide = search(&detour, &original, selected)?;
    assert_eq!(route(&wide)?.steps, 11);
    restricted = policy();
    restricted.scope = MapCuboid {
        min: MapCoord::new(10, 11, 2),
        max: MapCoord::new(18, 13, 2),
    };
    let narrow = discover(
        &detour,
        &original,
        &restricted,
        selected,
        &context(),
        || Ok(()),
    )?;
    assert!(narrow.candidates.is_empty());
    assert_eq!(
        narrow.rejected_pairs.get("no_observed_delivery_route"),
        Some(&1)
    );
    assert_eq!(coverage(&wide)?.map_digest, coverage(&narrow)?.map_digest);
    assert_ne!(
        coverage(&wide)?.policy_digest,
        coverage(&narrow)?.policy_digest
    );
    Ok(())
}

#[test]
fn routes_use_complementary_stairs_in_both_directions_and_exact_step_limits() -> Result<()> {
    let (mut map, observed) = fixture();
    let down = DiscoveryRequest {
        item: Some(item_entity_id(8)),
        target: Some([11, 11, 2]),
        ..routed()
    };
    assert!(search(&map, &observed, down)?.candidates.is_empty());
    edit_tile(&mut map, [13, 10, 2], |t| t.shape = Shape::StairUp)?;
    edit_tile(&mut map, [13, 10, 3], |t| t.shape = Shape::StairDown)?;
    let down = DiscoveryRequest {
        route: Some(RouteRequest {
            max_steps: 8,
            max_work: MAX_ROUTE_WORK,
        }),
        ..down
    };
    assert_eq!(route(&search(&map, &observed, down)?)?.steps, 8);
    let too_far = search(
        &map,
        &observed,
        DiscoveryRequest {
            route: Some(RouteRequest {
                max_steps: 7,
                max_work: MAX_ROUTE_WORK,
            }),
            ..down
        },
    )?;
    assert!(too_far.candidates.is_empty());
    assert_eq!(
        too_far
            .rejected_pairs
            .get("observed_delivery_route_exceeds_limit"),
        Some(&1)
    );
    let up = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([12, 12, 3]),
        ..routed()
    };
    assert_eq!(route(&search(&map, &observed, up)?)?.steps, 7);
    edit_tile(&mut map, [13, 10, 2], |t| t.shape = Shape::StairDown)?;
    assert!(search(&map, &observed, down)?.candidates.is_empty());
    assert!(search(&map, &observed, up)?.candidates.is_empty());
    Ok(())
}

#[test]
fn zero_length_and_unestablished_endpoints_keep_distinct_meanings() -> Result<()> {
    let (mut map, mut observed) = fixture();
    observed.items[0].raw_position = MapCoord::new(11, 11, 2);
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([11, 11, 2]),
        route: Some(RouteRequest {
            max_steps: 0,
            max_work: MAX_ROUTE_WORK,
        }),
        ..request()
    };
    assert_eq!(route(&search(&map, &observed, selected)?)?.steps, 0);
    edit_tile(&mut map, [11, 11, 2], |t| t.walkable_region = 0)?;
    let excluded_item = search(&map, &observed, selected)?;
    assert_eq!(
        excluded_item
            .rejected_pairs
            .get("item_route_endpoint_excluded"),
        Some(&1)
    );
    observed.items[0].raw_position = MapCoord::new(10, 10, 2);
    let excluded_target = search(&map, &observed, selected)?;
    assert_eq!(
        excluded_target
            .rejected_pairs
            .get("target_route_endpoint_excluded"),
        Some(&1)
    );
    let legacy = search(
        &map,
        &observed,
        DiscoveryRequest {
            route: None,
            ..selected
        },
    )?;
    assert_eq!(legacy.candidates.len(), 1);
    Ok(())
}

#[test]
fn witnesses_bind_complete_map_operations_and_canonical_host_policy() -> Result<()> {
    let (map, original) = fixture();
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([11, 11, 2]),
        ..routed()
    };
    let base = search(&map, &original, selected)?;
    assert_eq!(
        coverage(&base)?.operations_source_digest,
        original.source_digest_profile(OperationsProfile::PagedV1_4)?
    );
    for variant in 0..8 {
        let mut observed = original.clone();
        match variant {
            0 => observed.jobs.bridge_generation += 1,
            1 => observed.jobs.site_id += 1,
            2 => observed.jobs.year_tick += 1,
            3 => observed.jobs.world_folder.push('2'),
            4 => observed.jobs.df_version.push('2'),
            5 => observed.jobs.dfhack_version.push('2'),
            6 => observed.items[0].material_index += 1,
            _ => observed.items[1].material_index += 1,
        }
        let changed = search(&map, &observed, selected)?;
        assert_eq!(route(&base)?.steps, route(&changed)?.steps);
        assert_eq!(coverage(&base)?.map_digest, coverage(&changed)?.map_digest);
        assert_ne!(
            coverage(&base)?.operations_source_digest,
            coverage(&changed)?.operations_source_digest,
            "variant {variant}"
        );
        assert_ne!(
            coverage(&base)?.policy_digest,
            coverage(&changed)?.policy_digest,
            "variant {variant}"
        );
        assert_ne!(
            route(&base)?.path_witness,
            route(&changed)?.path_witness,
            "variant {variant}"
        );
    }
    let mut changed_map = map.clone();
    edit_tile(&mut changed_map, [14, 13, 3], |t| t.native_tiletype += 1)?;
    let changed = search(&changed_map, &original, selected)?;
    assert_eq!(route(&base)?.steps, route(&changed)?.steps);
    assert_ne!(coverage(&base)?.map_digest, coverage(&changed)?.map_digest);
    assert_ne!(route(&base)?.path_witness, route(&changed)?.path_witness);
    let mut restricted = policy();
    restricted.protected = vec![point_area([14, 13, 2]), point_area([14, 12, 2])];
    let a = discover(
        &map,
        &original,
        &restricted,
        selected,
        &context(),
        || Ok(()),
    )?;
    restricted.protected.reverse();
    restricted.protected.push(restricted.protected[0]);
    let b = discover(
        &map,
        &original,
        &restricted,
        selected,
        &context(),
        || Ok(()),
    )?;
    assert_eq!(coverage(&a)?.policy_digest, coverage(&b)?.policy_digest);
    assert_eq!(route(&a)?, route(&b)?);
    assert_eq!(route(&base)?.steps, route(&a)?.steps);
    assert_ne!(coverage(&base)?.policy_digest, coverage(&a)?.policy_digest);
    assert_ne!(route(&base)?.path_witness, route(&a)?.path_witness);
    Ok(())
}

#[test]
fn route_bounds_prepay_work_and_refuse_exhaustion_without_partial_candidates() -> Result<()> {
    let (map, observed) = fixture();
    let selected = DiscoveryRequest {
        item: Some(item_entity_id(7)),
        target: Some([11, 11, 2]),
        ..routed()
    };
    let base = search(&map, &observed, selected)?;
    let used = coverage(&base)?.work_units;
    let exact = DiscoveryRequest {
        route: Some(RouteRequest {
            max_steps: MAX_ROUTE_STEPS,
            max_work: used,
        }),
        ..selected
    };
    assert_eq!(route(&search(&map, &observed, exact)?)?, route(&base)?);
    let insufficient = DiscoveryRequest {
        route: Some(RouteRequest {
            max_steps: MAX_ROUTE_STEPS,
            max_work: used - 1,
        }),
        ..selected
    };
    assert!(
        matches!(search(&map, &observed, insufficient), Err(e) if e.code == ErrorCode::BudgetExceeded)
    );
    let legacy = DiscoveryRequest {
        route: None,
        ..selected
    };
    assert_eq!(
        required_bytes(&map, &observed, &policy(), selected)?
            - required_bytes(&map, &observed, &policy(), legacy)?,
        MAX_ROUTE_WORK * 128
    );
    let mut denied = context();
    denied.budget.max_bytes = required_bytes(&map, &observed, &policy(), selected)? - 1;
    assert!(
        matches!(discover(&map, &observed, &policy(), selected, &denied, || Ok(())), Err(e) if e.code == ErrorCode::BudgetExceeded)
    );
    for bound in [
        RouteRequest {
            max_steps: MAX_ROUTE_STEPS + 1,
            max_work: MAX_ROUTE_WORK,
        },
        RouteRequest {
            max_steps: 1,
            max_work: 0,
        },
        RouteRequest {
            max_steps: 1,
            max_work: MAX_ROUTE_WORK + 1,
        },
    ] {
        assert!(
            matches!(search(&map, &observed, DiscoveryRequest { route: Some(bound), ..selected }), Err(e) if e.code == ErrorCode::InvalidRequest)
        );
    }
    Ok(())
}

#[test]
fn route_control_failure_never_publishes_even_a_previously_found_candidate() -> Result<()> {
    let (map, observed) = fixture();
    let map_before = map.clone();
    let observed_before = observed.clone();
    let mut successful_calls = 0;
    let page = discover(&map, &observed, &policy(), routed(), &context(), || {
        successful_calls += 1;
        Ok(())
    })?;
    assert!(!page.candidates.is_empty());
    assert!(successful_calls > 10);
    for fail_at in [4, successful_calls - 2, successful_calls] {
        let mut calls = 0;
        let result = discover(&map, &observed, &policy(), routed(), &context(), || {
            calls += 1;
            if calls == fail_at {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "route authority withdrawn",
                ))
            } else {
                Ok(())
            }
        });
        assert!(matches!(result, Err(e) if e.code == ErrorCode::CancellationRequested));
        assert_eq!(calls, fail_at);
    }
    assert_eq!(map, map_before);
    assert_eq!(observed, observed_before);
    Ok(())
}
