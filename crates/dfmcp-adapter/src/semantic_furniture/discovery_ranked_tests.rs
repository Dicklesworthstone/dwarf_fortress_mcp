use super::*;

fn ranked_request() -> RankedDiscoveryRequest {
    RankedDiscoveryRequest {
        kind: BuildKind::Bed,
        item: None,
        target: None,
        rank_offset: 0,
        limit: 32,
        max_pairs: 4096,
        route: RouteRequest {
            max_steps: MAX_ROUTE_STEPS,
            max_work: MAX_ROUTE_WORK,
        },
    }
}

fn ranked(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    request: RankedDiscoveryRequest,
) -> Result<RankedDiscoveryPage> {
    discover_ranked(map, observed, &policy(), request, &context(), || Ok(()))
}

fn edit_tile(map: &mut MapRegion, p: [u32; 3], edit: impl FnOnce(&mut Tile)) -> Result<()> {
    let index = map
        .region
        .index(p)
        .ok_or_else(|| invalid("rank fixture coordinate"))?;
    let Cell::Visible(tile) = &mut map.cells[index] else {
        return Err(invalid("rank fixture tile is not visible"));
    };
    edit(tile);
    Ok(())
}

fn key(candidate: &DiscoveryCandidate) -> Result<[u32; 5]> {
    let route = candidate
        .route
        .as_ref()
        .ok_or_else(|| invalid("ranked candidate route absent"))?;
    let [x, y, z] = candidate.selection.target();
    Ok([route.steps, z, y, x, candidate.selection.item_id()])
}

fn keys(page: &RankedDiscoveryPage) -> Result<Vec<[u32; 5]>> {
    page.candidates.iter().map(key).collect()
}

fn square_fixture() -> Result<(MapRegion, LiveOperationsObservation)> {
    let (original, mut observed) = fixture();
    let region = Region {
        origin: [10, 10, 2],
        size: [5, 5, 1],
    };
    let map = MapRegion {
        region,
        cells: vec![original.cells[0]; region.volume().map_err(|_| invalid("rank volume"))?],
    };
    observed.items[1].raw_position = MapCoord::new(14, 14, 2);
    Ok((map, observed))
}

#[test]
fn later_zero_step_choice_beats_the_first_pair_without_changing_legacy_order() -> Result<()> {
    let (map, mut observed) = fixture();
    observed.items[0].raw_position = MapCoord::new(13, 12, 2);
    let query = RankedDiscoveryRequest {
        limit: 1,
        ..ranked_request()
    };
    let page = ranked(&map, &observed, query)?;
    assert_eq!(keys(&page)?, vec![[0, 2, 12, 13, 7]]);
    assert_eq!(page.examined, 24);
    assert_eq!(page.total_pairs, 24);
    assert_eq!(page.eligible_pairs, 12);
    assert_eq!(page.rejected_pairs.get("no_observed_delivery_route"), Some(&12));
    assert_eq!(page.next_rank_offset, Some(1));
    let legacy = search(
        &map,
        &observed,
        DiscoveryRequest {
            limit: 1,
            route: Some(query.route),
            ..request()
        },
    )?;
    assert_eq!(legacy.candidates[0].selection.target(), [11, 11, 2]);
    assert_eq!(legacy.candidates[0].route.as_ref().map(|r| r.steps), Some(3));
    assert_eq!(legacy.examined, 1);
    Ok(())
}

#[test]
fn fixed_targets_rank_items_by_distance_then_identity_and_allow_zero_steps() -> Result<()> {
    let (map, mut observed) = square_fixture()?;
    observed.items[1].raw_position = MapCoord::new(13, 12, 2);
    let query = RankedDiscoveryRequest {
        target: Some([13, 12, 2]),
        ..ranked_request()
    };
    assert_eq!(keys(&ranked(&map, &observed, query)?)?, vec![[0, 2, 12, 13, 8], [5, 2, 12, 13, 7]]);
    let zero = RankedDiscoveryRequest {
        route: RouteRequest { max_steps: 0, ..query.route },
        ..query
    };
    let page = ranked(&map, &observed, zero)?;
    assert_eq!(keys(&page)?, vec![[0, 2, 12, 13, 8]]);
    assert_eq!(page.rejected_pairs.get("observed_delivery_route_exceeds_limit"), Some(&1));
    observed.items[0].raw_position = observed.items[1].raw_position;
    assert_eq!(keys(&ranked(&map, &observed, zero)?)?, vec![[0, 2, 12, 13, 7], [0, 2, 12, 13, 8]]);
    let selected = ranked(
        &map,
        &observed,
        RankedDiscoveryRequest { item: Some(item_entity_id(8)), ..zero },
    )?;
    assert_eq!(keys(&selected)?, vec![[0, 2, 12, 13, 8]]);
    assert_eq!(selected.considered_items, 1);
    assert_eq!(selected.total_pairs, 1);
    assert!(matches!(ranked(&map, &observed, RankedDiscoveryRequest {
        item: Some(item_entity_id(99)), ..zero
    }), Err(error) if error.code == ErrorCode::InvalidRequest));
    Ok(())
}

// Independent one-route-at-a-time oracle, without the scanner's filtering,
// target flood, heap, decision hashing or ranked-page implementation. This
// fixture has only visible dry floor/walls and two free floor-ground items.
fn square_oracle(map: &MapRegion, observed: &LiveOperationsObservation) -> Result<Vec<[u32; 5]>> {
    let mut result = Vec::new();
    for y in 11..=13 {
        for x in 11..=13 {
            let target = [x, y, 2];
            let index = map.region.index(target).ok_or_else(|| invalid("oracle target"))?;
            if !matches!(map.cells[index], Cell::Visible(tile) if tile.shape == Shape::Floor) {
                continue;
            }
            if ![[x-1,y,2],[x+1,y,2],[x,y-1,2],[x,y+1,2]].into_iter().any(|p| {
                map.region.index(p).is_some_and(|i| matches!(map.cells[i], Cell::Visible(tile) if tile.shape == Shape::Floor))
            }) {
                continue;
            }
            for item in &observed.items {
                let start = [item.raw_position.x as u32, item.raw_position.y as u32, item.raw_position.z as u32];
                let path = map.route(target, start, MAX_ROUTE_WORK).map_err(|_| invalid("oracle route"))?.path;
                if let Some(steps) = path.len().checked_sub(1) {
                    result.push([steps as u32, 2, y, x, item.native_id]);
                }
            }
        }
    }
    result.sort_unstable();
    Ok(result)
}

#[test]
fn all_small_floor_wall_maps_match_independent_complete_rankings_and_pages() -> Result<()> {
    let (original, observed) = square_fixture()?;
    for mask in 0..512u32 {
        let mut map = original.clone();
        for bit in 0..9u32 {
            if mask & (1 << bit) != 0 {
                edit_tile(&mut map, [11+bit%3,11+bit/3,2], |t| t.shape = Shape::Wall)?;
            }
        }
        let expected = square_oracle(&map, &observed)?;
        let mut witness = None;
        for limit in [1, 3, 32] {
            let mut request = RankedDiscoveryRequest { limit, max_pairs: 18, ..ranked_request() };
            let mut found = Vec::new();
            loop {
                let page = ranked(&map, &observed, request)?;
                assert_eq!(page.total_pairs, 18, "mask {mask}");
                assert_eq!(page.examined, 18, "mask {mask}");
                assert_eq!(page.eligible_pairs, expected.len(), "mask {mask}");
                assert_eq!(page.eligible_pairs + page.rejected_pairs.values().sum::<usize>(), 18);
                if let Some(witness) = witness {
                    assert_eq!(page.selection_witness, witness, "mask {mask}");
                } else {
                    witness = Some(page.selection_witness);
                }
                found.extend(keys(&page)?);
                let Some(next) = page.next_rank_offset else { break; };
                assert_eq!(next, request.rank_offset + page.candidates.len());
                assert!(!page.candidates.is_empty());
                request.rank_offset = next;
            }
            assert_eq!(found, expected, "mask {mask}, limit {limit}");
            request.rank_offset = expected.len();
            let terminal = ranked(&map, &observed, request)?;
            assert!(terminal.candidates.is_empty());
            assert_eq!(terminal.next_rank_offset, None);
            assert_eq!(Some(terminal.selection_witness), witness);
        }
    }
    Ok(())
}

#[test]
fn complete_pair_bound_and_complete_route_work_refuse_early_winners() -> Result<()> {
    let (map, mut observed) = fixture();
    observed.items[0].raw_position = MapCoord::new(11, 11, 2);
    let request = RankedDiscoveryRequest { limit: 1, max_pairs: 24, ..ranked_request() };
    let full = ranked(&map, &observed, request)?;
    assert_eq!(keys(&full)?[0][0], 0);
    for max_pairs in [1, 23] {
        assert!(matches!(ranked(&map, &observed, RankedDiscoveryRequest { max_pairs, ..request }), Err(e) if e.code == ErrorCode::BudgetExceeded));
    }
    let used = full.routes.work_units;
    let exact = RankedDiscoveryRequest { route: RouteRequest { max_work: used, ..request.route }, ..request };
    assert_eq!(ranked(&map, &observed, exact)?.selection_witness, full.selection_witness);
    assert!(matches!(ranked(&map, &observed, RankedDiscoveryRequest {
        route: RouteRequest { max_work: used - 1, ..request.route }, ..request
    }), Err(e) if e.code == ErrorCode::BudgetExceeded));
    let bytes = required_ranked_bytes(&map, &observed, &policy(), request)?;
    let mut c = context();
    c.budget.max_bytes = bytes;
    assert_eq!(discover_ranked(&map, &observed, &policy(), request, &c, || Ok(()))?.selection_witness, full.selection_witness);
    c.budget.max_bytes -= 1;
    let mut calls = 0;
    assert!(matches!(discover_ranked(&map, &observed, &policy(), request, &c, || { calls += 1; Ok(()) }), Err(e) if e.code == ErrorCode::BudgetExceeded));
    assert_eq!(calls, 0);
    Ok(())
}

#[test]
fn complete_rankings_refuse_every_interrupted_checkpoint_and_source_mutation() -> Result<()> {
    let (map, observed) = square_fixture()?;
    let original_map = map.clone();
    let original_observed = observed.clone();
    let request = RankedDiscoveryRequest { limit: 1, ..ranked_request() };
    let mut calls = 0;
    let page = discover_ranked(&map, &observed, &policy(), request, &context(), || { calls += 1; Ok(()) })?;
    assert_eq!(page.examined, 18);
    assert!(calls > 20);
    for fail_at in 1..=calls {
        let mut seen = 0;
        let result = discover_ranked(&map, &observed, &policy(), request, &context(), || {
            seen += 1;
            if seen == fail_at { Err(DfmcpError::new(ErrorCode::CancellationRequested, "ranking authority withdrawn")) } else { Ok(()) }
        });
        assert!(matches!(result, Err(e) if e.code == ErrorCode::CancellationRequested), "checkpoint {fail_at}");
        assert_eq!(seen, fail_at);
    }
    assert_eq!(map, original_map);
    assert_eq!(observed, original_observed);
    for variant in 0..5 {
        let mut c = context();
        match variant {
            0 => c.cancellation_requested = true,
            1 => c.grants.retain(|g| g.capability != Capability::Observe),
            2 => c.grants.retain(|g| g.capability != Capability::Query),
            3 => c.budget.max_entities = 1,
            _ => c.grants[0].expires_at_tick = Some(GameTick(99)),
        }
        assert!(discover_ranked(&map, &observed, &policy(), request, &c, || Ok(())).is_err());
    }
    let mut invalid_source = observed;
    invalid_source.items[1].native_id = invalid_source.items[0].native_id;
    assert!(ranked(&map, &invalid_source, request).is_err());
    Ok(())
}

#[test]
fn selection_witness_binds_nonwinning_source_filters_and_canonical_host_policy() -> Result<()> {
    let (map, observed) = square_fixture()?;
    let request = RankedDiscoveryRequest { item: Some(item_entity_id(7)), target: Some([11, 11, 2]), ..ranked_request() };
    let base = ranked(&map, &observed, request)?;
    for variant in 0..7 {
        let mut next = observed.clone();
        match variant {
            0 => next.jobs.bridge_generation += 1,
            1 => next.jobs.site_id += 1,
            2 => next.jobs.year_tick += 1,
            3 => next.jobs.world_folder.push('2'),
            4 => next.items[1].material_index += 1,
            5 => next.jobs.df_version.push('2'),
            _ => next.jobs.dfhack_version.push('2'),
        }
        let changed = ranked(&map, &next, request)?;
        assert_eq!(keys(&base)?, keys(&changed)?);
        assert_ne!(base.selection_witness, changed.selection_witness, "source variant {variant}");
    }
    let mut changed_map = map.clone();
    edit_tile(&mut changed_map, [14, 14, 2], |t| t.native_tiletype += 1)?;
    let changed = ranked(&changed_map, &observed, request)?;
    assert_eq!(keys(&base)?, keys(&changed)?);
    assert_ne!(base.selection_witness, changed.selection_witness);
    let mut host = policy();
    let outside = MapCuboid { min: MapCoord::new(30, 30, 2), max: MapCoord::new(31, 31, 2) };
    host.protected.push(outside);
    let a = discover_ranked(&map, &observed, &host, request, &context(), || Ok(()))?;
    assert_eq!(keys(&base)?, keys(&a)?);
    assert_ne!(base.selection_witness, a.selection_witness);
    host.protected.push(outside);
    let b = discover_ranked(&map, &observed, &host, request, &context(), || Ok(()))?;
    assert_eq!(a.selection_witness, b.selection_witness);
    let wider_limit = ranked(&map, &observed, RankedDiscoveryRequest { route: RouteRequest { max_steps: 100, ..request.route }, ..request })?;
    assert_eq!(keys(&base)?, keys(&wider_limit)?);
    assert_ne!(base.selection_witness, wider_limit.selection_witness);
    let all_items = ranked(&map, &observed, RankedDiscoveryRequest { item: None, ..request })?;
    assert_ne!(base.selection_witness, all_items.selection_witness);
    Ok(())
}

#[test]
fn empty_domains_and_invalid_rank_offsets_keep_explicit_scope() -> Result<()> {
    let (map, observed) = fixture();
    let query = RankedDiscoveryRequest { kind: BuildKind::Chair, ..ranked_request() };
    let page = ranked(&map, &observed, query)?;
    assert_eq!(page.total_targets, 12);
    assert_eq!(page.eligible_items, 0);
    assert_eq!(page.total_pairs, 0);
    assert_eq!(page.examined, 0);
    assert_eq!(page.eligible_pairs, 0);
    assert_eq!(page.next_rank_offset, None);
    assert!(matches!(ranked(&map, &observed, RankedDiscoveryRequest { rank_offset: 1, ..query }), Err(e) if e.code == ErrorCode::InvalidRequest));
    let query = RankedDiscoveryRequest { rank_offset: 13, ..ranked_request() };
    assert!(matches!(ranked(&map, &observed, query), Err(e) if e.code == ErrorCode::InvalidRequest));
    for request in [
        RankedDiscoveryRequest { rank_offset: 4097, ..ranked_request() },
        RankedDiscoveryRequest { limit: 0, ..ranked_request() },
        RankedDiscoveryRequest { limit: 33, ..ranked_request() },
        RankedDiscoveryRequest { max_pairs: 0, ..ranked_request() },
        RankedDiscoveryRequest { max_pairs: 4097, ..ranked_request() },
        RankedDiscoveryRequest { route: RouteRequest { max_work: 0, max_steps: 1 }, ..ranked_request() },
        RankedDiscoveryRequest { target: Some([10, 10, 2]), ..ranked_request() },
    ] {
        assert!(matches!(ranked(&map, &observed, request), Err(e) if e.code == ErrorCode::InvalidRequest));
    }
    Ok(())
}

#[test]
fn ranking_uses_observed_stairs_and_keeps_complete_rejection_evidence() -> Result<()> {
    let (mut map, observed) = fixture();
    let query = RankedDiscoveryRequest { target: Some([11, 11, 2]), ..ranked_request() };
    let disconnected = ranked(&map, &observed, query)?;
    assert_eq!(keys(&disconnected)?, vec![[2, 2, 11, 11, 7]]);
    assert_eq!(disconnected.rejected_pairs.get("no_observed_delivery_route"), Some(&1));
    edit_tile(&mut map, [13, 10, 2], |t| t.shape = Shape::StairUp)?;
    edit_tile(&mut map, [13, 10, 3], |t| t.shape = Shape::StairDown)?;
    let connected = ranked(&map, &observed, query)?;
    assert_eq!(keys(&connected)?, vec![[2, 2, 11, 11, 7], [8, 2, 11, 11, 8]]);
    assert!(connected.rejected_pairs.is_empty());
    assert_ne!(disconnected.selection_witness, connected.selection_witness);
    edit_tile(&mut map, [13, 10, 2], |t| t.shape = Shape::StairDown)?;
    let mismatched = ranked(&map, &observed, query)?;
    assert_eq!(keys(&disconnected)?, keys(&mismatched)?);
    assert_eq!(disconnected.rejected_pairs, mismatched.rejected_pairs);
    assert_ne!(disconnected.selection_witness, mismatched.selection_witness);
    Ok(())
}

#[test]
fn complete_selection_witness_reconstructs_from_independent_framed_decisions() -> Result<()> {
    let (map, mut observed) = square_fixture()?;
    observed.jobs.jobs.push(LiveJob {
        native_id: 0,
        job_type: 1,
        type_key: "ConstructBuilding".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(10, 10, 2),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 0,
        required_item_filter_count: 0,
    });
    let target = [11u32, 11, 2];
    let page = ranked(&map, &observed, RankedDiscoveryRequest { target: Some(target), ..ranked_request() })?;
    assert_eq!(keys(&page)?, vec![[6, 2, 11, 11, 8]]);
    assert_eq!(page.rejected_pairs.get("item_route_endpoint_excluded"), Some(&1));
    let coverage = &page.routes;
    let mut path = map.route(target, [14, 14, 2], MAX_ROUTE_WORK)
        .map_err(|_| invalid("witness oracle route"))?.path;
    path.reverse();
    let mut path_bytes = b"dfmcp-furniture-delivery-path/1\0".to_vec();
    for digest in [coverage.map_digest, coverage.operations_source_digest, coverage.policy_digest] {
        path_bytes.extend_from_slice(digest.as_bytes());
    }
    path_bytes.extend_from_slice(&item_entity_id(8).get().to_be_bytes());
    for value in [14u32, 14, 2].into_iter().chain(target).chain([6u32, 7]) {
        path_bytes.extend_from_slice(&value.to_be_bytes());
    }
    for position in path {
        for value in position {
            path_bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    let expected_path = Digest32::of_bytes(&path_bytes);
    assert_eq!(page.candidates[0].route.as_ref().map(|r| r.path_witness), Some(expected_path));

    let mut seed = b"dfmcp.furniture-ranked-selection/1\0".to_vec();
    seed.extend_from_slice(b"observed_shortest_delivery_steps_z_y_x_item/1\0");
    for digest in [coverage.map_digest, coverage.operations_source_digest, coverage.policy_digest] {
        seed.extend_from_slice(digest.as_bytes());
    }
    // Bed; no selected item; one explicitly selected target.
    seed.extend_from_slice(&[1, 0, 1]);
    for value in target.into_iter().chain([1u32, 2, 2, 2, 0]) {
        seed.extend_from_slice(&value.to_be_bytes());
    }
    let mut digest = Digest32::of_bytes(&seed);
    for index in 0..2u32 {
        let mut record = b"dfmcp.furniture-ranked-pair/1\0".to_vec();
        record.extend_from_slice(digest.as_bytes());
        record.extend_from_slice(&index.to_be_bytes());
        record.extend_from_slice(&item_entity_id(7+index).get().to_be_bytes());
        for value in target {
            record.extend_from_slice(&value.to_be_bytes());
        }
        if index == 0 {
            let reason = b"item_route_endpoint_excluded";
            record.push(0);
            record.extend_from_slice(&(reason.len() as u32).to_be_bytes());
            record.extend_from_slice(reason);
        } else {
            record.push(1);
            record.extend_from_slice(&6u32.to_be_bytes());
            record.extend_from_slice(expected_path.as_bytes());
        }
        digest = Digest32::of_bytes(&record);
    }
    let mut completed = b"dfmcp.furniture-ranked-complete/1\0".to_vec();
    completed.extend_from_slice(digest.as_bytes());
    completed.extend_from_slice(&2u32.to_be_bytes());
    completed.extend_from_slice(&1u32.to_be_bytes());
    assert_eq!(page.selection_witness, Digest32::of_bytes(&completed));
    Ok(())
}
