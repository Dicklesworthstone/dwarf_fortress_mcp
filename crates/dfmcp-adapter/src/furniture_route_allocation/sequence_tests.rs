use super::super::{
    MAX_ROUTE_STEPS, MAX_WORK, Options, SequencedReport, plan, plan_sequenced,
    plan_sequenced_with_check,
};
use super::*;
use crate::furniture_allocation::{Kind, Slot};
use crate::furniture_batch::FurniturePlan;
use crate::live_jobs::LiveJobObservation;
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, DfmcpError, ErrorCode, MapCoord,
    OperationContext, RequestId, RiskTier, SessionId, WorkBudget,
};
use dfmcp_world::map_reachability::Reachability;
use dfmcp_world::map_region::{MAX_ROUTE_WORK, Shape, Tile};
use std::cell::Cell as Counter;
use std::time::{Duration, Instant};

const FOLDER: &str = "sequence-test";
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
fn set(map: &mut MapRegion, coordinate: [u32; 3], value: Cell) {
    let index = map.region.index(coordinate).unwrap();
    map.cells[index] = value;
}
fn item(id: u32, position: [u32; 3], subtype: i32) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 1,
        type_key: "BED".into(),
        subtype,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(position[0] as i32, position[1] as i32, position[2] as i32),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}
fn slot(name: &str, target: [u32; 3], subtype: i32) -> Slot {
    Slot {
        name: name.into(),
        kind: Kind::Bed,
        target,
        after: Vec::new(),
        material: Some((0, 1)),
        subtype: Some(subtype),
        max_distance: allocation::MAX_DISTANCE,
    }
}
fn request(slots: Vec<Slot>) -> Request {
    Request {
        slots,
        excluded_items: Vec::new(),
    }
}
fn observation(mut items: Vec<LiveItem>, map: MapRegion, tick: u32) -> LiveSpatialObservation {
    items.sort_by_key(|item| item.native_id);
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "test-df".into(),
            dfhack_version: "test-dfhack".into(),
            year: 250,
            year_tick: tick,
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
        year_tick: tick,
        paused: true,
        site_id: SITE,
        world_folder: FOLDER.into(),
        map_dimensions: [256, 256, 128],
        map,
    };
    let operations = operations
        .encode_profile(OperationsProfile::PagedV1_4)
        .unwrap();
    let terrain = terrain.encode_payload().unwrap();
    let mut bytes = b"DFMS1600".to_vec();
    for part in [&operations, &terrain] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(part);
    }
    LiveSpatialObservation::decode_payload(&bytes, 7, "test-df".into(), "test-dfhack".into())
        .unwrap()
}
fn published(items: Vec<LiveItem>, map: MapRegion) -> LiveSpatialState {
    let mut state = LiveSpatialState::default();
    state.publish(observation(items, map, 100)).unwrap();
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
fn options(limit: u32) -> Options {
    Options {
        max_route_steps: limit,
        maximum_work: MAX_WORK,
    }
}
fn run(state: &LiveSpatialState, request: &Request, limit: u32) -> SequencedReport {
    plan_sequenced(
        state,
        &context(state),
        FOLDER,
        SITE,
        request,
        options(limit),
    )
    .unwrap()
}
fn corridor() -> (LiveSpatialState, Request) {
    (
        published(
            vec![item(1, [1, 1, 0], 1), item(2, [1, 1, 0], 2)],
            grid([4, 1, 1]),
        ),
        request(vec![
            slot("a_near", [2, 1, 0], 1),
            slot("b_far", [4, 1, 0], 2),
        ]),
    )
}

// Decode the actual execution plan contract rather than borrowing the new
// sequencer's topological sorter. All fixture names are validated ASCII names.
fn execution_plan(report: &SequencedReport, effective: bool) -> FurniturePlan {
    let request = if effective {
        &report.effective_request
    } else {
        &report.original.request
    };
    let assignments = &report.original.allocation.as_ref().unwrap().assignments;
    let steps = request.slots.iter().zip(assignments).map(|(slot, assignment)| {
        let after = slot.after.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(",");
        let [x, y, z] = slot.target;
        format!("{{\"name\":\"{}\",\"kind\":\"{}\",\"item\":{},\"target\":[{x},{y},{z}],\"after\":[{after}]}}",
            slot.name, slot.kind.as_str(), assignment.item_id)
    }).collect::<Vec<_>>().join(",");
    FurniturePlan::decode(
        format!("{{\"schema\":\"dfmcp.furniture-plan/1\",\"steps\":[{steps}]}}").as_bytes(),
    )
    .unwrap()
}
fn execution_order(plan: &FurniturePlan) -> Vec<String> {
    plan.ordered_steps().map(|step| step.name.clone()).collect()
}

#[test]
fn near_door_first_is_reordered_without_reselection_or_constraint_loss() {
    let (state, mut requested) = corridor();
    requested.excluded_items = vec![99];
    requested.slots[1].max_distance = 4;
    let result = run(&state, &requested, MAX_ROUTE_STEPS);
    let sequence = result.delivery_sequence.as_ref().unwrap();
    assert_eq!(sequence.status, DeliveryStatus::Reordered);
    assert_eq!(sequence.original_order, ["a_near", "b_far"]);
    assert_eq!(
        sequence.original_order_first_blocked_slot.as_deref(),
        Some("b_far")
    );
    assert_eq!(sequence.order, ["b_far", "a_near"]);
    assert_eq!(
        sequence
            .routes
            .iter()
            .map(|r| r.item_id)
            .collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(
        sequence.routes.iter().map(|r| r.steps).collect::<Vec<_>>(),
        [3, 1]
    );
    assert_eq!(sequence.total_delivery_route_steps, Some(4));
    assert_eq!(
        sequence
            .routes
            .iter()
            .map(|r| r.blocked_target_count)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert_ne!(
        sequence.routes[0].blocked_targets_digest,
        sequence.routes[1].blocked_targets_digest
    );
    assert_eq!(
        result.original,
        plan(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS)
        )
        .unwrap()
    );
    for (original, effective) in result
        .original
        .request
        .slots
        .iter()
        .zip(&result.effective_request.slots)
    {
        let mut expected = original.clone();
        expected.after = effective.after.clone();
        assert_eq!(&expected, effective);
        assert!(
            original
                .after
                .iter()
                .all(|name| effective.after.contains(name))
        );
    }
    assert_eq!(result.effective_request.excluded_items, [99]);
    assert_eq!(result.effective_request.slots[0].after, ["b_far"]);
    assert_eq!(
        execution_order(&execution_plan(&result, true)),
        sequence.order
    );
    assert_ne!(
        execution_plan(&result, true).digest(),
        execution_plan(&result, false).digest()
    );
}

#[test]
fn safe_canonical_plan_preserves_bytes_and_uses_first_ready_after_each_removal() {
    let mut a = slot("a", [1, 1, 0], 1);
    a.after = vec!["b".into()];
    let requested = request(vec![slot("c", [3, 1, 0], 3), a, slot("b", [2, 1, 0], 2)]);
    let state = published(
        vec![
            item(1, [1, 1, 0], 1),
            item(2, [2, 1, 0], 2),
            item(3, [3, 1, 0], 3),
        ],
        grid([3, 1, 1]),
    );
    let result = run(&state, &requested, 0);
    let sequence = result.delivery_sequence.as_ref().unwrap();
    assert_eq!(sequence.status, DeliveryStatus::Preserved);
    assert_eq!(sequence.order, ["b", "a", "c"]);
    assert_eq!(
        sequence.order,
        execution_order(&execution_plan(&result, false))
    );
    assert_eq!(result.effective_request, result.original.request);
    assert_eq!(
        execution_plan(&result, false).canonical_bytes(),
        execution_plan(&result, true).canonical_bytes()
    );
    assert_eq!(sequence.reverse_route_probes, 0);
    assert_eq!(sequence.route_probes, 3);

    let requested = request(vec![slot("z", [3, 1, 0], 3), slot("a", [1, 1, 0], 1)]);
    let result = run(&state, &requested, 0);
    assert_eq!(result.delivery_sequence.as_ref().unwrap().order, ["a", "z"]);
    assert_eq!(
        execution_plan(&result, true).digest(),
        execution_plan(&result, false).digest()
    );
}

#[test]
fn original_dependency_conflict_returns_scoped_blockage_without_partial_certificate() {
    let (state, mut requested) = corridor();
    requested.slots[1].after = vec!["a_near".into()];
    let result = run(&state, &requested, MAX_ROUTE_STEPS);
    let sequence = result.delivery_sequence.as_ref().unwrap();
    assert_eq!(sequence.status, DeliveryStatus::Blocked);
    assert!(sequence.order.is_empty());
    assert!(sequence.routes.is_empty());
    assert_eq!(sequence.total_delivery_route_steps, None);
    assert_eq!(
        sequence.blockage.as_ref().unwrap().remaining_slots,
        ["a_near", "b_far"]
    );
    assert_eq!(
        sequence.blockage.as_ref().unwrap().infeasible_final_steps,
        ["b_far"]
    );
    assert_eq!(result.effective_request, result.original.request);
    let original = result.original.allocation.as_ref().unwrap();
    assert!(original.shortage.is_none());
    assert_eq!(original.maximum_assignable, 2);
    assert_eq!(original.assignments.len(), 2);
}

#[test]
fn post_placement_detours_must_still_fit_the_original_route_limit() {
    let requested = request(vec![slot("a", [2, 2, 0], 1), slot("b", [3, 2, 0], 2)]);
    let state = published(
        vec![item(1, [1, 2, 0], 1), item(2, [1, 2, 0], 2)],
        grid([3, 3, 1]),
    );
    let roomy = run(&state, &requested, 4);
    let strict = run(&state, &requested, 3);
    assert_eq!(
        roomy.delivery_sequence.as_ref().unwrap().status,
        DeliveryStatus::Preserved
    );
    assert_eq!(
        roomy
            .delivery_sequence
            .as_ref()
            .unwrap()
            .routes
            .iter()
            .map(|r| r.steps)
            .collect::<Vec<_>>(),
        [1, 4]
    );
    assert_eq!(strict.delivery_sequence.as_ref().unwrap().order, ["b", "a"]);
    assert_eq!(
        strict
            .delivery_sequence
            .as_ref()
            .unwrap()
            .routes
            .iter()
            .map(|r| r.steps)
            .collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(roomy.original.allocation, strict.original.allocation);
}

#[test]
fn earlier_furniture_can_cover_an_unhauled_source_without_erasing_its_identity() {
    let requested = request(vec![slot("a", [2, 1, 0], 1), slot("b", [3, 1, 0], 2)]);
    let state = published(
        vec![item(1, [1, 1, 0], 1), item(2, [2, 1, 0], 2)],
        grid([3, 1, 1]),
    );
    let result = run(&state, &requested, MAX_ROUTE_STEPS);
    assert_eq!(result.delivery_sequence.as_ref().unwrap().order, ["b", "a"]);
    assert_eq!(
        result.delivery_sequence.as_ref().unwrap().routes[0].source,
        [2, 1, 0]
    );
    let cycle = published(
        vec![item(1, [3, 1, 0], 1), item(2, [2, 1, 0], 2)],
        grid([3, 1, 1]),
    );
    assert_eq!(
        run(&cycle, &requested, MAX_ROUTE_STEPS)
            .delivery_sequence
            .unwrap()
            .status,
        DeliveryStatus::Blocked
    );
}

#[test]
fn complementary_stairs_support_prefix_detours_without_widening_endpoint_levels() {
    let mut map = grid([3, 1, 2]);
    for x in [1, 3] {
        set(&mut map, [x, 1, 0], tile(Shape::StairUp));
        set(&mut map, [x, 1, 1], tile(Shape::StairDown));
    }
    let requested = request(vec![slot("a", [2, 1, 0], 1), slot("b", [3, 1, 0], 2)]);
    let items = vec![item(1, [1, 1, 0], 1), item(2, [1, 1, 0], 2)];
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, 4);
    assert_eq!(
        result.delivery_sequence.as_ref().unwrap().status,
        DeliveryStatus::Preserved
    );
    assert_eq!(
        result
            .delivery_sequence
            .as_ref()
            .unwrap()
            .routes
            .iter()
            .map(|r| r.steps)
            .collect::<Vec<_>>(),
        [1, 4]
    );
    assert_eq!(
        run(&state, &requested, 3).delivery_sequence.unwrap().order,
        ["b", "a"]
    );
    set(&mut map, [3, 1, 1], tile(Shape::StairUp));
    assert_eq!(
        run(&published(items, map), &requested, 4)
            .delivery_sequence
            .unwrap()
            .status,
        DeliveryStatus::Reordered
    );
    let high = published(vec![item(1, [1, 1, 1], 1)], grid([1, 1, 2]));
    let result = run(
        &high,
        &request(vec![slot("low", [1, 1, 0], 1)]),
        MAX_ROUTE_STEPS,
    );
    assert!(result.delivery_sequence.is_none());
    assert!(result.original.allocation.unwrap().shortage.is_some());
}

#[test]
fn unknown_targets_and_initial_shortage_are_exact_passthrough_outcomes() {
    let (complete, requested) = corridor();
    let mut hidden = grid([4, 1, 1]);
    set(&mut hidden, [4, 1, 0], Cell::Hidden);
    let sources = [
        published(vec![item(1, [1, 1, 0], 1)], grid([4, 1, 1])),
        published(vec![item(1, [1, 1, 0], 1), item(2, [1, 1, 0], 2)], hidden),
    ];
    for state in &sources {
        let base = plan(
            state,
            &context(state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
        )
        .unwrap();
        let result = run(state, &requested, MAX_ROUTE_STEPS);
        assert_eq!(result.original, base);
        assert_eq!(result.effective_request, base.request);
        assert!(result.delivery_sequence.is_none());
        assert_eq!(result.work_units, base.work_units);
    }
    assert!(
        run(&complete, &requested, MAX_ROUTE_STEPS)
            .delivery_sequence
            .is_some()
    );
}

#[test]
fn strengthened_chain_preserves_all_original_edges_and_actual_32_step_execution_order() {
    let requested = request(
        (0..32)
            .map(|i| slot(&format!("s{i:02}"), [i + 2, 1, 0], i as i32))
            .collect(),
    );
    let state = published(
        (0..32).map(|i| item(i + 1, [1, 1, 0], i as i32)).collect(),
        grid([33, 1, 1]),
    );
    let result = run(&state, &requested, MAX_ROUTE_STEPS);
    let sequence = result.delivery_sequence.as_ref().unwrap();
    let order: Vec<_> = (0..32).rev().map(|i| format!("s{i:02}")).collect();
    assert_eq!(sequence.status, DeliveryStatus::Reordered);
    assert_eq!(sequence.order, order);
    assert_eq!(execution_order(&execution_plan(&result, true)), order);
    assert_eq!(sequence.routes.len(), 32);
    assert_eq!(sequence.reverse_route_probes, 32 * 33 / 2);
    assert_eq!(sequence.route_probes, 2 + 32 * 33 / 2 + 32);
    assert_eq!(sequence.total_delivery_route_steps, Some(528));
    assert!(result.work_units < MAX_WORK);

    let mut constrained = requested;
    constrained.slots[0].after = vec!["s02".into(), "s31".into()];
    let result = run(&state, &constrained, MAX_ROUTE_STEPS);
    assert!(
        result.effective_request.slots[0]
            .after
            .contains(&"s02".into())
    );
    assert!(
        result.effective_request.slots[0]
            .after
            .contains(&"s31".into())
    );
    assert_eq!(
        execution_order(&execution_plan(&result, true)),
        result.delivery_sequence.unwrap().order
    );
}

// Independent coordinate BFS and enumeration of every dependency-valid order.
// No production adjacency, shortest-path, canonical-order or sink helper is used.
fn oracle_path(
    source: [u32; 3],
    target: [u32; 3],
    floors: &BTreeSet<[u32; 3]>,
    blocked: &BTreeSet<[u32; 3]>,
    limit: u32,
) -> Option<u32> {
    if blocked.contains(&source) || blocked.contains(&target) {
        return None;
    }
    let mut queue = VecDeque::from([(source, 0)]);
    let mut visited = BTreeSet::from([source]);
    while let Some((current, distance)) = queue.pop_front() {
        if current == target {
            return Some(distance);
        }
        if distance == limit {
            continue;
        }
        for axis in 0..2 {
            for change in [-1i32, 1] {
                let mut next = current;
                let n = current[axis] as i32 + change;
                if !(1..=3).contains(&n) {
                    continue;
                }
                next[axis] = n as u32;
                if floors.contains(&next) && !blocked.contains(&next) && visited.insert(next) {
                    queue.push_back((next, distance + 1));
                }
            }
        }
    }
    None
}
fn oracle_orders(
    requested: &Request,
    sources: &[[u32; 3]],
    floors: &BTreeSet<[u32; 3]>,
    limit: u32,
) -> BTreeMap<Vec<String>, Vec<u32>> {
    fn visit(
        requested: &Request,
        sources: &[[u32; 3]],
        floors: &BTreeSet<[u32; 3]>,
        limit: u32,
        order: &mut Vec<String>,
        lengths: &mut Vec<u32>,
        blocked: &mut BTreeSet<[u32; 3]>,
        output: &mut BTreeMap<Vec<String>, Vec<u32>>,
    ) {
        if order.len() == requested.slots.len() {
            output.insert(order.clone(), lengths.clone());
            return;
        }
        for (row, slot) in requested.slots.iter().enumerate() {
            if order.contains(&slot.name) || slot.after.iter().any(|name| !order.contains(name)) {
                continue;
            }
            let manhattan =
                slot.target[0].abs_diff(sources[row][0]) + slot.target[1].abs_diff(sources[row][1]);
            if manhattan > slot.max_distance {
                continue;
            }
            if let Some(distance) = oracle_path(sources[row], slot.target, floors, blocked, limit) {
                order.push(slot.name.clone());
                lengths.push(distance);
                blocked.insert(slot.target);
                visit(
                    requested, sources, floors, limit, order, lengths, blocked, output,
                );
                blocked.remove(&slot.target);
                lengths.pop();
                order.pop();
            }
        }
    }
    let mut output = BTreeMap::new();
    visit(
        requested,
        sources,
        floors,
        limit,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut BTreeSet::new(),
        &mut output,
    );
    output
}

#[test]
fn five_hundred_fixed_selection_instances_match_every_dependency_valid_permutation() {
    let mut seed = 51013u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let coordinates: Vec<_> = (1..=3)
        .flat_map(|y| (1..=3).map(move |x| [x, y, 0]))
        .collect();
    for case in 0..500 {
        let count = (random() % 5 + 1) as usize;
        let mut indices: Vec<_> = (0..9).collect();
        for last in (1..9).rev() {
            let chosen = random() as usize % (last + 1);
            indices.swap(last, chosen);
        }
        let targets: Vec<_> = indices[..count].iter().map(|&i| coordinates[i]).collect();
        let sources: Vec<_> = (0..count)
            .map(|_| coordinates[random() as usize % 9])
            .collect();
        let mut floors: BTreeSet<_> = coordinates
            .iter()
            .filter(|_| random() % 4 != 0)
            .copied()
            .collect();
        floors.extend(targets.iter().copied());
        floors.extend(sources.iter().copied());
        let mut rank: Vec<_> = (0..count).collect();
        for last in (1..count).rev() {
            let chosen = random() as usize % (last + 1);
            rank.swap(last, chosen);
        }
        let mut slots: Vec<_> = targets
            .iter()
            .enumerate()
            .map(|(i, &p)| slot(&format!("s{i}"), p, i as i32))
            .collect();
        for (position, &row) in rank.iter().enumerate() {
            slots[row].after = rank[..position]
                .iter()
                .filter(|_| random() % 4 == 0)
                .map(|before| format!("s{before}"))
                .collect();
        }
        slots[0].max_distance = random() % 5;
        let requested = request(slots);
        let limit = random() % 9;
        let expected = oracle_orders(&requested, &sources, &floors, limit);
        let mut map = grid([3, 3, 1]);
        for coordinate in &coordinates {
            if !floors.contains(coordinate) {
                set(&mut map, *coordinate, Cell::Hidden);
            }
        }
        let items = sources
            .iter()
            .enumerate()
            .map(|(i, &p)| item(i as u32 + 1, p, i as i32))
            .collect();
        let result = run(&published(items, map), &requested, limit);
        match result.delivery_sequence.as_ref() {
            None => {
                assert!(expected.is_empty(), "case={case}");
                assert!(
                    result
                        .original
                        .allocation
                        .as_ref()
                        .unwrap()
                        .shortage
                        .is_some()
                );
            }
            Some(sequence) if sequence.status == DeliveryStatus::Blocked => {
                assert!(expected.is_empty(), "case={case}");
                assert!(sequence.order.is_empty());
                assert!(sequence.routes.is_empty());
            }
            Some(sequence) => {
                let distances = expected
                    .get(&sequence.order)
                    .unwrap_or_else(|| panic!("unexpected order in case={case}"));
                assert_eq!(
                    sequence.routes.iter().map(|r| r.steps).collect::<Vec<_>>(),
                    *distances,
                    "case={case}"
                );
                assert_eq!(
                    execution_order(&execution_plan(&result, true)),
                    sequence.order,
                    "case={case}"
                );
                let original_order = execution_order(&execution_plan(&result, false));
                assert_eq!(sequence.original_order, original_order);
                if expected.contains_key(&original_order) {
                    assert_eq!(sequence.status, DeliveryStatus::Preserved);
                    assert_eq!(result.effective_request, result.original.request);
                } else {
                    assert_eq!(sequence.status, DeliveryStatus::Reordered);
                }
                assert!(sequence.reverse_route_probes <= (count * (count + 1) / 2) as u32);
            }
        }
    }
}

#[test]
fn adjacency_projection_matches_existing_observed_floor_stair_paths_with_all_tile_exclusions() {
    let Cell::Visible(floor) = tile(Shape::Floor) else {
        unreachable!()
    };
    for obstruction in [
        Cell::Hidden,
        Cell::Unallocated,
        tile(Shape::Ramp),
        tile(Shape::Wall),
        Cell::Visible(Tile {
            liquid_depth: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            unit_occupancy: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            building_occupancy: 1,
            ..floor
        }),
        Cell::Visible(Tile {
            walkable_region: 0,
            ..floor
        }),
    ] {
        let mut map = grid([3, 2, 2]);
        set(&mut map, [1, 1, 0], tile(Shape::StairUp));
        set(&mut map, [1, 1, 1], tile(Shape::StairDown));
        set(&mut map, [2, 1, 0], obstruction);
        let mut idle = || Ok(());
        let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
        let graph = Graph::new(&map, &mut work).unwrap();
        for target in 0..map.cells.len() {
            if !map.candidate(target) {
                continue;
            }
            let field = Reachability::compute(
                &map,
                &[map.region.position(target).unwrap()],
                MAX_ROUTE_WORK,
            )
            .unwrap();
            for source in 0..map.cells.len() {
                if !map.candidate(source) {
                    continue;
                }
                let path = graph
                    .path(
                        source,
                        target,
                        &BTreeSet::new(),
                        MAX_ROUTE_STEPS,
                        &mut Probes::default(),
                        &mut work,
                    )
                    .unwrap();
                assert_eq!(
                    path.map(|p| p.distance),
                    field.distance_to(map.region.position(source).unwrap())
                );
            }
        }
    }
}

#[test]
fn prefix_witnesses_bind_full_source_generation_limit_and_complete_path() {
    let (state, requested) = corridor();
    let baseline = run(&state, &requested, 3);
    let larger_limit = run(&state, &requested, 4);
    let before = baseline.delivery_sequence.as_ref().unwrap();
    let after = larger_limit.delivery_sequence.as_ref().unwrap();
    assert_eq!(before.order, after.order);
    assert_eq!(before.routes[0].steps, after.routes[0].steps);
    assert_ne!(before.routes[0].path_witness, after.routes[0].path_witness);
    assert_eq!(
        before.routes[0].blocked_targets_digest,
        after.routes[0].blocked_targets_digest
    );
    let mut map = grid([4, 1, 1]);
    let Cell::Visible(floor) = map.cells[2] else {
        unreachable!()
    };
    map.cells[2] = Cell::Visible(Tile {
        temperature_1: 10016,
        ..floor
    });
    let items = vec![item(1, [1, 1, 0], 1), item(2, [1, 1, 0], 2)];
    let altered = run(&published(items.clone(), map.clone()), &requested, 3);
    assert_eq!(
        before.order,
        altered.delivery_sequence.as_ref().unwrap().order
    );
    assert_ne!(
        before.routes[0].path_witness,
        altered.delivery_sequence.as_ref().unwrap().routes[0].path_witness
    );
    let mut reused = published(items.clone(), map.clone());
    reused
        .publish(observation(vec![items[0].clone()], map.clone(), 101))
        .unwrap();
    reused.publish(observation(items, map, 102)).unwrap();
    let reused = run(&reused, &requested, 3);
    assert!(
        reused.original.items[&2].handle.generation > altered.original.items[&2].handle.generation
    );
    assert_ne!(
        reused.delivery_sequence.as_ref().unwrap().routes[0].path_witness,
        altered.delivery_sequence.as_ref().unwrap().routes[0].path_witness
    );

    // Reconstruct the witness independently for the explicit far-first path.
    let route = &before.routes[0];
    let item = &baseline.original.items[&2];
    let mut prefix = b"dfmcp-spatial-furniture-blocked-targets/1\0".to_vec();
    prefix.extend_from_slice(baseline.original.map_digest.as_bytes());
    prefix.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(route.blocked_targets_digest, Digest32::of_bytes(&prefix));
    let mut bytes = b"dfmcp-spatial-furniture-delivery-route/1\0".to_vec();
    for policy in [
        POLICY,
        SUPPLY_POLICY,
        ROUTE_POLICY,
        PATH_POLICY,
        SEQUENCE_POLICY,
        SEQUENCE_MODEL,
        SEQUENCE_SCOPE,
    ] {
        bytes.extend_from_slice(&(policy.len() as u32).to_be_bytes());
        bytes.extend_from_slice(policy.as_bytes());
    }
    let anchor = baseline.original.anchor;
    for value in [
        anchor.fortress_id.get(),
        anchor.cursor.epoch,
        anchor.cursor.sequence,
        anchor.tick.0,
    ] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    for digest in [
        anchor.state_hash,
        baseline.original.source_digest,
        baseline.original.map_digest,
        route.blocked_targets_digest,
    ] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    bytes.extend_from_slice(&5u32.to_be_bytes());
    bytes.extend_from_slice(b"b_far");
    bytes.extend_from_slice(&2u32.to_be_bytes());
    bytes.extend_from_slice(&item.handle.entity_id.get().to_be_bytes());
    bytes.extend_from_slice(&item.handle.generation.to_be_bytes());
    bytes.extend_from_slice(&item.handle.revision.to_be_bytes());
    bytes.extend_from_slice(&3u32.to_be_bytes());
    bytes.extend_from_slice(&3u32.to_be_bytes());
    for point in [[1u32, 1, 0], [2, 1, 0], [3, 1, 0], [4, 1, 0]] {
        for coordinate in point {
            bytes.extend_from_slice(&coordinate.to_be_bytes());
        }
    }
    assert_eq!(route.path_witness, Digest32::of_bytes(&bytes));
}

#[test]
fn one_shared_work_deadline_and_every_owner_abort_cover_initial_allocation_through_final_replay() {
    let (state, requested) = corridor();
    let result = run(&state, &requested, MAX_ROUTE_STEPS);
    assert!(result.work_units > result.original.work_units);
    let exact = Options {
        maximum_work: result.work_units,
        ..options(MAX_ROUTE_STEPS)
    };
    assert_eq!(
        plan_sequenced(&state, &context(&state), FOLDER, SITE, &requested, exact).unwrap(),
        result
    );
    for maximum in [1, result.original.work_units, result.work_units - 1] {
        assert_eq!(
            plan_sequenced(
                &state,
                &context(&state),
                FOLDER,
                SITE,
                &requested,
                Options {
                    maximum_work: maximum,
                    ..exact
                }
            )
            .unwrap_err()
            .code,
            ErrorCode::BudgetExceeded
        );
    }
    let calls = Counter::new(0usize);
    plan_sequenced_with_check(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        options(MAX_ROUTE_STEPS),
        &mut || {
            calls.set(calls.get() + 1);
            Ok(())
        },
    )
    .unwrap();
    for stop in 1..=calls.get() {
        let count = Counter::new(0);
        let actual = plan_sequenced_with_check(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
            &mut || {
                count.set(count.get() + 1);
                if count.get() == stop {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "owner stopped",
                    ))
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(
            actual.unwrap_err().code,
            ErrorCode::CancellationRequested,
            "stop={stop}"
        );
        assert_eq!(count.get(), stop);
    }
    let mut idle = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut idle).unwrap();
    work.used = result.original.work_units;
    work.started = Instant::now() - Duration::from_millis(60_001);
    assert!(
        matches!(sequence(&state.observation().unwrap().terrain().map, &result.original, &mut work),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut denied = context(&state);
    denied.grants.clear();
    assert_eq!(
        plan_sequenced(
            &state,
            &denied,
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS)
        )
        .unwrap_err()
        .code,
        ErrorCode::CapabilityDenied
    );
    denied = context(&state);
    denied.anchor.cursor.sequence += 1;
    assert_eq!(
        plan_sequenced(
            &state,
            &denied,
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS)
        )
        .unwrap_err()
        .code,
        ErrorCode::StaleAnchor
    );
}

#[test]
fn request_item_order_and_dependencies_are_deterministic() {
    let (state, mut requested) = corridor();
    let first = run(&state, &requested, MAX_ROUTE_STEPS);
    requested.slots.reverse();
    assert_eq!(first, run(&state, &requested, MAX_ROUTE_STEPS));
    assert_eq!(
        first.original,
        plan(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS)
        )
        .unwrap()
    );
    assert_eq!(DeliveryStatus::Preserved.as_str(), "preserved");
    assert_eq!(DeliveryStatus::Reordered.as_str(), "reordered");
    assert_eq!(DeliveryStatus::Blocked.as_str(), "blocked");
}
