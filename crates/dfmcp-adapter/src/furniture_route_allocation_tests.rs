use super::*;
use crate::furniture_allocation::{Kind, Slot};
use crate::live_jobs::LiveJobObservation;
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{CapabilityGrant, CapabilityScope, MapCoord, RequestId, SessionId, WorkBudget};
use dfmcp_world::map_region::{Region, Shape, Tile};
use std::cell::Cell as Counter;
use std::time::Duration;

const FOLDER: &str = "furniture-route-test";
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
fn grid(size: [u32; 3]) -> MapRegion {
    let region = Region {
        origin: [1, 1, 0],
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
fn item(native_id: u32, position: [u32; 3]) -> LiveItem {
    LiveItem {
        native_id,
        item_type: 1,
        type_key: "BED".into(),
        subtype: -1,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(position[0] as i32, position[1] as i32, position[2] as i32),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}
fn slot(name: &str, target: [u32; 3]) -> Slot {
    Slot {
        name: name.into(),
        kind: Kind::Bed,
        target,
        after: Vec::new(),
        material: None,
        subtype: None,
        max_distance: allocation::MAX_DISTANCE,
    }
}
fn request(slots: Vec<Slot>) -> Request {
    Request {
        slots,
        excluded_items: Vec::new(),
    }
}
fn operations(mut items: Vec<LiveItem>) -> LiveOperationsObservation {
    items.sort_by_key(|item| item.native_id);
    LiveOperationsObservation {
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
    }
}
fn observation(operations: &LiveOperationsObservation, map: MapRegion) -> LiveSpatialObservation {
    let jobs = &operations.jobs;
    let terrain = LiveMapObservation {
        bridge_generation: jobs.bridge_generation,
        df_version: jobs.df_version.clone(),
        dfhack_version: jobs.dfhack_version.clone(),
        year: jobs.year,
        year_tick: jobs.year_tick,
        paused: jobs.paused,
        site_id: SITE,
        world_folder: jobs.world_folder.clone(),
        map_dimensions: [256, 256, 128],
        map,
    };
    let operations_bytes = operations
        .encode_profile(OperationsProfile::PagedV1_4)
        .unwrap();
    let terrain_bytes = terrain.encode_payload().unwrap();
    let mut bytes = b"DFMS1600".to_vec();
    for part in [&operations_bytes, &terrain_bytes] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(part);
    }
    LiveSpatialObservation::decode_payload(
        &bytes,
        jobs.bridge_generation,
        jobs.df_version.clone(),
        jobs.dfhack_version.clone(),
    )
    .unwrap()
}
fn published(map: MapRegion, items: Vec<LiveItem>) -> LiveSpatialState {
    let mut state = LiveSpatialState::default();
    state.publish(observation(&operations(items), map)).unwrap();
    state
}
fn context(state: &LiveSpatialState) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(37),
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
fn options() -> Options {
    Options {
        max_route_steps: MAX_ROUTE_STEPS,
        maximum_work: MAX_WORK,
    }
}
fn report(state: &LiveSpatialState, requested: &Request) -> Report {
    plan(state, &context(state), FOLDER, SITE, requested, options()).unwrap()
}
fn ids(report: &Report) -> Vec<u32> {
    report
        .allocation
        .as_ref()
        .unwrap()
        .assignments
        .iter()
        .map(|a| a.item_id)
        .collect()
}
fn candidate(id: u32, position: [u32; 3]) -> Candidate {
    Candidate {
        native_id: id,
        kind: Kind::Bed,
        position,
        material_type: 0,
        material_index: 1,
        subtype: -1,
    }
}

#[test]
fn disconnected_near_item_is_rejected_without_changing_legacy_distance_choice() {
    let mut map = grid([5, 7, 1]);
    for y in 1..=7 {
        set(&mut map, [2, y, 0], Cell::Hidden);
    }
    let state = published(map, vec![item(1, [3, 4, 0]), item(2, [1, 1, 0])]);
    let requested = request(vec![slot("bed", [1, 4, 0])]);
    let old =
        crate::furniture_supply::plan(&state, &context(&state), FOLDER, SITE, &requested, MAX_WORK)
            .unwrap();
    assert_eq!(old.allocation.assignments[0].item_id, 1);
    assert_eq!(old.allocation.total_distance, Some(2));
    let routed = report(&state, &requested);
    assert_eq!(ids(&routed), [2]);
    assert_eq!(routed.allocation.as_ref().unwrap().total_distance, Some(3));
    assert_eq!(
        routed.allocation.as_ref().unwrap().compatible_counts,
        [("bed".into(), 1)]
    );
    assert_eq!(routed.routes["bed"].steps, 3);
    assert_eq!(routed.routes["bed"].source, [1, 1, 0]);
    assert_eq!(routed.routes["bed"].target, [1, 4, 0]);
    assert_eq!(routed.item_counts["candidate_furniture"], 2);
}

#[test]
fn observed_detour_cost_beats_the_smaller_manhattan_distance() {
    let mut map = grid([5, 5, 1]);
    for y in 2..=4 {
        set(&mut map, [2, y, 0], tile(Shape::Wall));
    }
    let state = published(map, vec![item(1, [3, 3, 0]), item(2, [4, 1, 0])]);
    let requested = request(vec![slot("bed", [1, 3, 0])]);
    let result = report(&state, &requested);
    assert_eq!(ids(&result), [2]);
    assert_eq!(result.routes["bed"].steps, 5);
    let old =
        crate::furniture_supply::plan(&state, &context(&state), FOLDER, SITE, &requested, MAX_WORK)
            .unwrap();
    assert_eq!(old.allocation.assignments[0].item_id, 1);
    assert_eq!(old.allocation.total_distance, Some(2));
}

#[test]
fn global_matching_preserves_scarce_material_and_complete_hall_shortage() {
    let scarce = item(1, [1, 1, 0]);
    let mut ordinary = item(2, [7, 1, 0]);
    ordinary.material_index = 2;
    let state = published(grid([7, 1, 1]), vec![scarce, ordinary]);
    let mut constrained = slot("z_specific", [2, 1, 0]);
    constrained.material = Some((0, 1));
    let result = report(
        &state,
        &request(vec![constrained, slot("a_generic", [1, 1, 0])]),
    );
    assert_eq!(ids(&result), [2, 1]);
    assert_eq!(result.allocation.as_ref().unwrap().total_distance, Some(7));
    assert_eq!(
        result.allocation.as_ref().unwrap().compatible_counts,
        [("a_generic".into(), 2), ("z_specific".into(), 1)]
    );
    let shortage = report(
        &state,
        &request(vec![
            slot("c", [3, 1, 0]),
            slot("b", [2, 1, 0]),
            slot("a", [1, 1, 0]),
        ]),
    );
    let allocation = shortage.allocation.as_ref().unwrap();
    assert!(allocation.assignments.is_empty());
    assert!(shortage.routes.is_empty());
    assert_eq!(allocation.total_distance, None);
    assert_eq!(allocation.maximum_assignable, 2);
    let witness = allocation.shortage.as_ref().unwrap();
    assert_eq!(witness.slots, ["a", "b", "c"]);
    assert_eq!(witness.candidate_items, [1, 2]);
    assert_eq!(witness.missing, 1);
    assert_eq!(shortage.items.keys().copied().collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn paired_stairs_allow_same_level_detour_but_unpaired_and_cross_level_supply_do_not() {
    let mut map = grid([3, 1, 2]);
    set(&mut map, [1, 1, 0], tile(Shape::StairUp));
    set(&mut map, [2, 1, 0], tile(Shape::Wall));
    set(&mut map, [3, 1, 0], tile(Shape::StairUp));
    set(&mut map, [1, 1, 1], tile(Shape::StairDown));
    set(&mut map, [3, 1, 1], tile(Shape::StairDown));
    let requested = request(vec![slot("bed", [3, 1, 0])]);
    let items = vec![item(1, [1, 1, 0]), item(2, [3, 1, 1])];
    let state = published(map.clone(), items.clone());
    let result = report(&state, &requested);
    assert_eq!(ids(&result), [1]);
    assert_eq!(result.routes["bed"].steps, 4);
    assert_eq!(
        result.allocation.as_ref().unwrap().compatible_counts,
        [("bed".into(), 1)]
    );
    let capped = plan(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        Options {
            max_route_steps: 3,
            ..options()
        },
    )
    .unwrap();
    assert!(capped.allocation.unwrap().shortage.is_some());
    set(&mut map, [3, 1, 1], tile(Shape::Floor));
    let broken = report(&published(map, items), &requested);
    assert!(broken.allocation.unwrap().shortage.is_some());
    assert!(broken.routes.is_empty());
}

#[test]
fn boundary_contact_describes_the_selected_path_instead_of_its_entire_component() {
    let map = grid([5, 5, 3]);
    let target = [3, 3, 1];
    let component = Reachability::compute(&map, &[target], MAX_ROUTE_WORK).unwrap();
    assert!(component.touched_region_boundary);
    let requested = request(vec![slot("bed", target)]);
    let inside = report(
        &published(map.clone(), vec![item(1, [2, 3, 1])]),
        &requested,
    );
    assert_eq!(inside.routes["bed"].steps, 1);
    assert!(!inside.routes["bed"].touched_region_boundary);
    let boundary = report(&published(map, vec![item(1, [1, 3, 1])]), &requested);
    assert_eq!(boundary.routes["bed"].steps, 2);
    assert!(boundary.routes["bed"].touched_region_boundary);
}

#[test]
fn unestablished_target_is_not_a_shortage_or_partial_assignment() {
    for (cell, target, reason) in [
        (Cell::Hidden, [2, 1, 0], "hidden_target"),
        (Cell::Unallocated, [2, 1, 0], "unallocated_target"),
        (tile(Shape::Wall), [2, 1, 0], "excluded_route_tile"),
        (tile(Shape::Floor), [3, 1, 0], "outside_observed_region"),
    ] {
        let mut map = grid([2, 1, 1]);
        set(&mut map, [2, 1, 0], cell);
        let state = published(map, vec![item(1, [1, 1, 0]), item(2, [1, 1, 0])]);
        let result = report(
            &state,
            &request(vec![slot("a_known", [1, 1, 0]), slot("z_unknown", target)]),
        );
        assert_eq!(result.allocation, None);
        assert!(result.items.is_empty());
        assert!(result.routes.is_empty());
        assert_eq!(
            result.unestablished_targets,
            [TargetIssue {
                slot: "z_unknown".into(),
                target,
                reason
            }]
        );
        assert_eq!(result.candidate_count, 2);
    }
    let known_empty = report(
        &published(grid([1, 1, 1]), Vec::new()),
        &request(vec![slot("known", [1, 1, 0])]),
    );
    assert!(known_empty.unestablished_targets.is_empty());
    assert_eq!(known_empty.allocation.unwrap().shortage.unwrap().missing, 1);
}

#[test]
fn route_limit_manhattan_selectors_and_disjoint_inventory_accounting_are_separate() {
    let mut excluded = item(2, [1, 1, 0]);
    excluded.material_index = 2;
    let mut wrong_subtype = item(3, [1, 1, 0]);
    wrong_subtype.subtype = 1;
    let mut wrong_kind = item(4, [1, 1, 0]);
    wrong_kind.type_key = "CHAIR".into();
    let mut bad_flags = item(5, [1, 1, 0]);
    bad_flags.flags = 0;
    let mut stack = item(6, [1, 1, 0]);
    stack.stack_size = 2;
    let mut unsupported = item(7, [1, 1, 0]);
    unsupported.type_key = "BOULDER".into();
    let state = published(
        grid([4, 1, 2]),
        vec![
            item(1, [3, 1, 0]),
            excluded,
            wrong_subtype,
            wrong_kind,
            bad_flags,
            stack,
            unsupported,
            item(8, [1, 1, 1]),
        ],
    );
    let mut selected = slot("bed", [1, 1, 0]);
    selected.material = Some((0, 1));
    selected.subtype = Some(-1);
    let mut requested = request(vec![selected]);
    requested.excluded_items = vec![2];
    let result = report(&state, &requested);
    assert_eq!(ids(&result), [1]);
    assert_eq!(result.observed_items, 8);
    assert_eq!(result.item_counts.values().sum::<u64>(), 8);
    assert_eq!(result.item_counts["candidate_furniture"], 4);
    assert_eq!(result.item_counts["explicitly_excluded_item"], 1);
    assert_eq!(result.item_counts["not_exclusively_ground_flags"], 1);
    assert_eq!(result.item_counts["not_singleton"], 1);
    assert_eq!(result.item_counts["unsupported_furniture_type"], 1);
    assert_eq!(
        result.allocation.as_ref().unwrap().compatible_counts,
        [("bed".into(), 1)]
    );
    requested.slots[0].max_distance = 1;
    assert!(
        report(&state, &requested)
            .allocation
            .unwrap()
            .shortage
            .is_some()
    );
    requested.slots[0].max_distance = 2;
    assert!(
        plan(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            Options {
                max_route_steps: 1,
                ..options()
            }
        )
        .unwrap()
        .allocation
        .unwrap()
        .shortage
        .is_some()
    );
    let same_tile = published(grid([1, 1, 1]), vec![item(1, [1, 1, 0])]);
    let zero = plan(
        &same_tile,
        &context(&same_tile),
        FOLDER,
        SITE,
        &request(vec![slot("bed", [1, 1, 0])]),
        Options {
            max_route_steps: 0,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(zero.routes["bed"].steps, 0);
}

#[test]
fn every_excluded_route_tile_breaks_access_in_the_declared_model() {
    let Cell::Visible(floor) = tile(Shape::Floor) else {
        unreachable!()
    };
    for middle in [
        Cell::Hidden,
        Cell::Unallocated,
        tile(Shape::Ramp),
        tile(Shape::Wall),
        Cell::Visible(Tile {
            liquid_depth: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            building_occupancy: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            unit_occupancy: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            walkable_region: 0,
            ..floor
        }),
    ] {
        let mut map = grid([3, 1, 1]);
        set(&mut map, [2, 1, 0], middle);
        let result = report(
            &published(map, vec![item(1, [3, 1, 0])]),
            &request(vec![slot("bed", [1, 1, 0])]),
        );
        assert_eq!(
            result.allocation.unwrap().shortage.unwrap().candidate_items,
            []
        );
        assert!(result.unestablished_targets.is_empty());
    }
}

#[test]
fn lexical_ties_input_order_full_source_and_generation_are_bound() {
    let map = grid([4, 1, 1]);
    let requested = request(vec![slot("z", [3, 1, 0]), slot("a", [1, 1, 0])]);
    let mut items = vec![item(9, [2, 1, 0]), item(2, [2, 1, 0]), item(10, [4, 1, 0])];
    let baseline = report(&published(map.clone(), items.clone()), &requested);
    assert_eq!(ids(&baseline), [2, 9]);
    items.reverse();
    let mut reordered = requested.clone();
    reordered.slots.reverse();
    assert_eq!(
        baseline,
        report(&published(map.clone(), items.clone()), &reordered)
    );
    items
        .iter_mut()
        .find(|i| i.native_id == 10)
        .unwrap()
        .subtype = 3;
    let unselected_changed = report(&published(map.clone(), items.clone()), &requested);
    assert_eq!(ids(&unselected_changed), ids(&baseline));
    assert_ne!(baseline.source_digest, unselected_changed.source_digest);
    assert_ne!(
        baseline.routes["a"].path_witness,
        unselected_changed.routes["a"].path_witness
    );
    let mut other_map = map.clone();
    let Cell::Visible(floor) = other_map.cells[3] else {
        unreachable!()
    };
    other_map.cells[3] = Cell::Visible(Tile {
        temperature_1: 10016,
        ..floor
    });
    let map_changed = report(&published(other_map, items.clone()), &requested);
    assert_eq!(ids(&map_changed), ids(&baseline));
    assert_ne!(unselected_changed.map_digest, map_changed.map_digest);
    assert_ne!(
        unselected_changed.routes["a"].path_witness,
        map_changed.routes["a"].path_witness
    );

    let mut state = published(map.clone(), items.clone());
    let before = report(&state, &requested);
    let mut removed = operations(items.iter().filter(|i| i.native_id != 2).cloned().collect());
    removed.jobs.year_tick += 1;
    state.publish(observation(&removed, map.clone())).unwrap();
    let mut restored = operations(items);
    restored.jobs.year_tick += 2;
    state.publish(observation(&restored, map)).unwrap();
    let after = report(&state, &requested);
    assert_eq!(ids(&before), ids(&after));
    assert!(after.items[&2].handle.generation > before.items[&2].handle.generation);
    assert_eq!(
        after.items[&2].handle.generation,
        state.snapshot().unwrap().graph.entities[&item_entity_id(2)].generation
    );
    assert_ne!(
        before.routes["a"].path_witness,
        after.routes["a"].path_witness
    );
    assert_eq!(after.source_digest, state.source_digest().unwrap());
}

// Independent all-pairs Floyd-Warshall distances and exhaustive assignments.
// It does not call the production flood, pruning, matching or cost solver.
fn oracle_edges(
    mask: u32,
    requested: &Request,
    candidates: &[Candidate],
    maximum_steps: u32,
) -> Vec<BTreeMap<u32, u32>> {
    const INF: u32 = 1_000_000;
    let mut distances = [[INF; 9]; 9];
    for (a, row) in distances.iter_mut().enumerate() {
        if mask & (1 << a) != 0 {
            continue;
        }
        row[a] = 0;
        for (b, distance) in row.iter_mut().enumerate() {
            if mask & (1 << b) == 0 && (a % 3).abs_diff(b % 3) + (a / 3).abs_diff(b / 3) == 1 {
                *distance = 1;
            }
        }
    }
    for via in 0..9 {
        for from in 0..9 {
            for to in 0..9 {
                distances[from][to] =
                    distances[from][to].min(distances[from][via] + distances[via][to]);
            }
        }
    }
    requested
        .slots
        .iter()
        .map(|slot| {
            let target = ((slot.target[1] - 1) * 3 + slot.target[0] - 1) as usize;
            candidates
                .iter()
                .filter_map(|candidate| {
                    let source =
                        ((candidate.position[1] - 1) * 3 + candidate.position[0] - 1) as usize;
                    let distance = distances[target][source];
                    let manhattan = slot.target[0].abs_diff(candidate.position[0])
                        + slot.target[1].abs_diff(candidate.position[1]);
                    (candidate.kind == slot.kind
                        && candidate.position[2] == slot.target[2]
                        && slot.material.is_none_or(|m| {
                            m == (candidate.material_type, candidate.material_index)
                        })
                        && slot.subtype.is_none_or(|s| s == candidate.subtype)
                        && manhattan <= slot.max_distance
                        && distance <= maximum_steps)
                        .then_some((candidate.native_id, distance))
                })
                .collect()
        })
        .collect()
}
#[derive(Default)]
struct Oracle {
    maximum: usize,
    optimum: Option<(u64, Vec<u32>)>,
}
fn brute(edges: &[BTreeMap<u32, u32>]) -> Oracle {
    fn visit(
        edges: &[BTreeMap<u32, u32>],
        row: usize,
        used: &mut BTreeSet<u32>,
        chosen: &mut Vec<u32>,
        total: u64,
        result: &mut Oracle,
    ) {
        if row == edges.len() {
            result.maximum = result.maximum.max(used.len());
            if used.len() == edges.len() {
                let objective = (total, chosen.clone());
                if result.optimum.as_ref().is_none_or(|best| &objective < best) {
                    result.optimum = Some(objective);
                }
            }
            return;
        }
        visit(edges, row + 1, used, chosen, total, result);
        for (&id, &distance) in &edges[row] {
            if used.insert(id) {
                chosen.push(id);
                visit(
                    edges,
                    row + 1,
                    used,
                    chosen,
                    total + u64::from(distance),
                    result,
                );
                chosen.pop();
                used.remove(&id);
            }
        }
    }
    let mut result = Oracle::default();
    visit(
        edges,
        0,
        &mut BTreeSet::new(),
        &mut Vec::new(),
        0,
        &mut result,
    );
    result
}
fn compare_oracle(
    map: &MapRegion,
    requested: &Request,
    candidates: &[Candidate],
    mask: u32,
    maximum_steps: u32,
) {
    let edges = oracle_edges(mask, requested, candidates, maximum_steps);
    let expected = brute(&edges);
    let mut idle = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
    let result = allocate_model(map, requested, candidates, maximum_steps, &mut work).unwrap();
    assert_eq!(result.maximum_assignable, expected.maximum, "mask={mask}");
    assert_eq!(
        result
            .compatible_counts
            .iter()
            .map(|(_, n)| *n)
            .collect::<Vec<_>>(),
        edges.iter().map(|row| row.len() as u32).collect::<Vec<_>>()
    );
    if let Some((cost, ids)) = expected.optimum {
        assert_eq!(result.total_distance, Some(cost), "mask={mask}");
        assert_eq!(
            result
                .assignments
                .iter()
                .map(|a| a.item_id)
                .collect::<Vec<_>>(),
            ids,
            "mask={mask}"
        );
        assert!(result.shortage.is_none());
    } else {
        assert!(result.assignments.is_empty());
        assert!(result.total_distance.is_none());
        let shortage = result.shortage.unwrap();
        let neighbors: BTreeSet<_> = requested
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| shortage.slots.contains(&slot.name))
            .flat_map(|(row, _)| edges[row].keys().copied())
            .collect();
        assert_eq!(
            shortage.candidate_items,
            neighbors.into_iter().collect::<Vec<_>>()
        );
        assert_eq!(
            shortage.missing as usize,
            shortage.slots.len() - shortage.candidate_items.len()
        );
        assert!(shortage.missing > 0);
    }
}

#[test]
fn all_three_by_three_obstacles_and_route_caps_match_independent_full_graph_oracle() {
    let requested = request(vec![slot("a", [1, 1, 0]), slot("b", [3, 3, 0])]);
    let candidates = [
        candidate(7, [3, 1, 0]),
        candidate(3, [1, 3, 0]),
        candidate(9, [2, 2, 0]),
    ];
    for mask in 0u32..512 {
        // Root uncertainty is independently covered above, never fed to a
        // shortest-path oracle as evidence of zero candidates.
        if mask & ((1 << 0) | (1 << 8)) != 0 {
            continue;
        }
        let mut map = grid([3, 3, 1]);
        for (i, cell) in map.cells.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *cell = Cell::Hidden;
            }
        }
        for limit in [0, 2, 4, MAX_ROUTE_STEPS] {
            compare_oracle(&map, &requested, &candidates, mask, limit);
        }
    }
}

#[test]
fn varied_material_subtype_and_distance_constraints_match_exhaustive_assignment_oracle() {
    let mut seed = 0x2918_7a4cu32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    for _ in 0..120 {
        let mask = random() & 511 & !((1 << 0) | (1 << 4) | (1 << 8));
        let mut map = grid([3, 3, 1]);
        for (i, cell) in map.cells.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *cell = Cell::Hidden;
            }
        }
        let mut requested = request(vec![
            slot("a", [1, 1, 0]),
            slot("b", [2, 2, 0]),
            slot("c", [3, 3, 0]),
        ]);
        requested.slots[1].material = Some((0, (random() % 3) as i32));
        requested.slots[2].subtype = Some((random() % 2) as i32 - 1);
        requested.slots[0].max_distance = random() % 5;
        let candidates: Vec<_> = (0..5)
            .map(|id| {
                let mut candidate = candidate(id, [random() % 3 + 1, random() % 3 + 1, 0]);
                candidate.material_index = (random() % 3) as i32;
                candidate.subtype = (random() % 2) as i32 - 1;
                candidate
            })
            .collect();
        compare_oracle(&map, &requested, &candidates, mask, random() % 9);
    }
}

#[test]
fn shared_work_exact_boundary_and_every_cooperative_abort_are_atomic() {
    let state = published(
        grid([7, 3, 1]),
        vec![item(1, [7, 3, 0]), item(2, [7, 1, 0])],
    );
    let requested = request(vec![slot("a", [1, 1, 0]), slot("b", [1, 3, 0])]);
    let result = report(&state, &requested);
    let exact = plan(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        Options {
            maximum_work: result.work_units,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(exact, result);
    assert_eq!(
        plan(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            Options {
                maximum_work: result.work_units - 1,
                ..options()
            }
        )
        .unwrap_err()
        .code,
        ErrorCode::BudgetExceeded
    );
    let count = Counter::new(0usize);
    plan_with_check(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        options(),
        &mut || {
            count.set(count.get() + 1);
            Ok(())
        },
    )
    .unwrap();
    assert!(count.get() > 10);
    for stop in 1..=count.get() {
        let reached = Counter::new(0);
        let result = plan_with_check(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(),
            &mut || {
                reached.set(reached.get() + 1);
                if reached.get() == stop {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "owner cancelled",
                    ))
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(
            result.unwrap_err().code,
            ErrorCode::CancellationRequested,
            "stop={stop}"
        );
        assert_eq!(reached.get(), stop);
    }
    let mut idle = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
    work.started = Instant::now() - Duration::from_millis(60_001);
    assert_eq!(work.charge(1).unwrap_err().code, ErrorCode::BudgetExceeded);
    assert_eq!(
        work.checkpoint().unwrap_err().code,
        ErrorCode::BudgetExceeded
    );
}

#[test]
fn authority_anchor_fortress_and_complete_source_admission_cannot_be_bypassed_by_one_slot() {
    let state = published(
        grid([3, 3, 1]),
        vec![item(1, [1, 1, 0]), item(2, [3, 3, 0])],
    );
    let requested = request(vec![slot("bed", [1, 1, 0])]);
    let baseline = report(&state, &requested);
    let mut c = context(&state);
    c.budget.max_bytes = baseline.source_bytes;
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options()).unwrap(),
        baseline
    );
    c.budget.max_bytes -= 1;
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options())
            .unwrap_err()
            .code,
        ErrorCode::BudgetExceeded
    );
    c = context(&state);
    c.budget.max_entities = baseline.source_records as u32 - 1;
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options())
            .unwrap_err()
            .code,
        ErrorCode::BudgetExceeded
    );
    c = context(&state);
    c.grants.clear();
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options())
            .unwrap_err()
            .code,
        ErrorCode::CapabilityDenied
    );
    c = context(&state);
    c.cancellation_requested = true;
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options())
            .unwrap_err()
            .code,
        ErrorCode::CancellationRequested
    );
    c = context(&state);
    c.anchor.cursor.sequence += 1;
    assert_eq!(
        plan(&state, &c, FOLDER, SITE, &requested, options())
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    assert_eq!(
        plan(
            &state,
            &context(&state),
            "wrong",
            SITE,
            &requested,
            options()
        )
        .unwrap_err()
        .code,
        ErrorCode::StaleAnchor
    );
    for bad in [
        Options {
            maximum_work: 0,
            ..options()
        },
        Options {
            maximum_work: MAX_WORK + 1,
            ..options()
        },
    ] {
        assert_eq!(
            plan(&state, &context(&state), FOLDER, SITE, &requested, bad)
                .unwrap_err()
                .code,
            ErrorCode::BudgetExceeded
        );
    }
    assert_eq!(
        plan(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            Options {
                max_route_steps: MAX_ROUTE_STEPS + 1,
                ..options()
            }
        )
        .unwrap_err()
        .code,
        ErrorCode::InvalidRequest
    );
}

#[test]
fn source_preflight_counts_unselected_hidden_backing_facts_before_hashing() {
    use dfmcp_world::{Fact, FactPresence, FactSource, Value};
    let state = published(
        grid([2, 1, 1]),
        vec![item(1, [1, 1, 0]), item(2, [2, 1, 0])],
    );
    let mut snapshot = state.snapshot().unwrap().clone();
    let mut c = context(&state);
    c.budget.max_bytes = 100_000;
    let mut fact = Fact::known(
        Value::Text("x".repeat(200_000)),
        snapshot.tick,
        FactSource::Derived("unselected".into()),
        Digest32::ZERO,
    );
    fact.presence = Some(FactPresence::Unknown("not selected".into()));
    snapshot
        .graph
        .entities
        .get_mut(&item_entity_id(2))
        .unwrap()
        .fields
        .insert("unselected".into(), fact);
    let mut idle = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
    assert!(matches!(source::preflight(&snapshot, &c, &mut work),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    // The preflight itself never needs to allocate/hash a replacement source.
    assert!(!snapshot.hash_is_valid());
}

#[test]
fn maximum_inventory_uses_bounded_reduced_matching_graph() {
    let map = grid([32, 1, 1]);
    let requested = request(
        (0..32)
            .map(|i| slot(&format!("s{i:02}"), [i + 1, 1, 0]))
            .collect(),
    );
    let candidates: Vec<_> = (0..allocation::MAX_CANDIDATES as u32)
        .map(|id| candidate(id, [1, 1, 0]))
        .collect();
    let mut idle = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
    let result = allocate_model(&map, &requested, &candidates, MAX_ROUTE_STEPS, &mut work).unwrap();
    assert_eq!(
        result
            .assignments
            .iter()
            .map(|a| a.item_id)
            .collect::<Vec<_>>(),
        (0..32).collect::<Vec<_>>()
    );
    assert!(
        result
            .compatible_counts
            .iter()
            .all(|(_, count)| *count == 65_536)
    );
    assert_eq!(result.maximum_assignable, 32);
    assert_eq!(result.total_distance, Some(496));
    assert!(work.used <= MAX_WORK);
}

#[path = "room_preflight_tests.rs"]
mod room_preflight;
