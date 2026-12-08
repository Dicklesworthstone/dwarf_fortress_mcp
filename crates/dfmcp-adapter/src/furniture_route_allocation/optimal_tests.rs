//! Joint delivery choices checked against independent forward assignment/order search.
//! Fixtures are decoded synthetic observations, never native acquisition evidence.

#![allow(clippy::unwrap_used, reason = "fixture and independent-oracle assertions require complete expected values")]

use crate::furniture_allocation::{self as allocation, Kind, Request, Slot};
use crate::furniture_batch::FurniturePlan;
use crate::furniture_route_allocation::{
    MAX_ROUTE_STEPS, MAX_SEARCH_NODES, MAX_WORK, OptimizationOptions, OptimizedReport, Options,
    SequencedReport, plan_optimized, plan_optimized_with_check, plan_sequenced,
};
use crate::live_jobs::LiveJobObservation;
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, DfmcpError, ErrorCode, MapCoord,
    OperationContext, RequestId, RiskTier, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use std::cell::Cell as Counter;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const FOLDER: &str = "optimal-delivery-test";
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

fn item(id: u32, kind: Kind, position: [u32; 3]) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: match kind {
            Kind::Bed => 1,
            Kind::Chair => 2,
            Kind::Table => 3,
        },
        type_key: kind.native_key().into(),
        subtype: -1,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(
            position[0] as i32,
            position[1] as i32,
            position[2] as i32,
        ),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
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
    LiveSpatialObservation::decode_payload(
        &bytes,
        7,
        "test-df".into(),
        "test-dfhack".into(),
    )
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

fn blocked_case() -> (Request, Vec<LiveItem>, MapRegion) {
    let mut later = slot("b", Kind::Chair, [5, 1, 0]);
    later.after = vec!["a".into()];
    (
        request(vec![slot("a", Kind::Bed, [4, 1, 0]), later]),
        vec![
            item(1, Kind::Bed, [1, 1, 0]),
            item(2, Kind::Chair, [3, 1, 0]),
            item(3, Kind::Chair, [8, 1, 0]),
        ],
        grid([11, 1, 1]),
    )
}

fn detour_case() -> (Request, Vec<LiveItem>, MapRegion) {
    let requested = request(
        [10, 9, 11]
            .iter()
            .enumerate()
            .map(|(row, &index)| {
                slot(
                    ["a", "b", "c"][row],
                    Kind::Bed,
                    [index % 4 + 1, index / 4 + 1, 0],
                )
            })
            .collect(),
    );
    let items = vec![
        item(1, Kind::Bed, [1, 2, 0]),
        item(2, Kind::Bed, [1, 4, 0]),
        item(3, Kind::Bed, [1, 3, 0]),
        item(4, Kind::Bed, [1, 3, 0]),
    ];
    let mut map = grid([4, 4, 1]);
    set(&mut map, [3, 4, 0], Cell::Hidden);
    (requested, items, map)
}

// The oracle has no production matching, adjacency, distance or sequencing calls.
// It enumerates dependency-ready forward deliveries AND all unused items, then
// removes the chosen target. It therefore tests assignment/order optimality, not
// only feasibility of a solver-selected assignment.
fn floors(map: &MapRegion) -> BTreeSet<[u32; 3]> {
    map.cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| match cell {
            Cell::Visible(tile) if tile.shape == Shape::Floor => {
                Some(map.region.position(index).unwrap())
            }
            _ => None,
        })
        .collect()
}

fn compatible(slot: &Slot, item: &LiveItem, excluded: &[u32]) -> bool {
    let position = [
        item.raw_position.x as u32,
        item.raw_position.y as u32,
        item.raw_position.z as u32,
    ];
    !excluded.contains(&item.native_id)
        && item.type_key == slot.kind.native_key()
        && slot
            .material
            .is_none_or(|material| material == (item.material_type, item.material_index))
        && slot.subtype.is_none_or(|subtype| subtype == item.subtype)
        && slot.target[2] == position[2]
        && slot.target[0].abs_diff(position[0]) + slot.target[1].abs_diff(position[1])
            <= slot.max_distance
}

fn oracle_path(
    source: [u32; 3],
    target: [u32; 3],
    floors: &BTreeSet<[u32; 3]>,
    blocked: &BTreeSet<[u32; 3]>,
    limit: u32,
) -> Option<u32> {
    if !floors.contains(&source)
        || !floors.contains(&target)
        || blocked.contains(&source)
        || blocked.contains(&target)
    {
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
        for other in floors {
            if other[2] == current[2]
                && current[0].abs_diff(other[0]) + current[1].abs_diff(other[1]) == 1
                && !blocked.contains(other)
                && visited.insert(*other)
            {
                queue.push_back((*other, distance + 1));
            }
        }
    }
    None
}

struct Oracle<'a> {
    requested: &'a Request,
    items: &'a [LiveItem],
    floors: BTreeSet<[u32; 3]>,
    limit: u32,
}

impl Oracle<'_> {
    fn visit(
        &self,
        done: &mut BTreeSet<String>,
        used: &mut BTreeSet<u32>,
        blocked: &mut BTreeSet<[u32; 3]>,
        cost: u64,
    ) -> Option<u64> {
        if done.len() == self.requested.slots.len() {
            return Some(cost);
        }
        let mut best: Option<u64> = None;
        for slot in &self.requested.slots {
            if done.contains(&slot.name) || slot.after.iter().any(|name| !done.contains(name)) {
                continue;
            }
            for item in self.items {
                if used.contains(&item.native_id)
                    || !compatible(slot, item, &self.requested.excluded_items)
                {
                    continue;
                }
                let source = [
                    item.raw_position.x as u32,
                    item.raw_position.y as u32,
                    item.raw_position.z as u32,
                ];
                let Some(length) =
                    oracle_path(source, slot.target, &self.floors, blocked, self.limit)
                else {
                    continue;
                };
                done.insert(slot.name.clone());
                used.insert(item.native_id);
                blocked.insert(slot.target);
                if let Some(total) = self.visit(done, used, blocked, cost + u64::from(length)) {
                    best = Some(best.map_or(total, |prior| prior.min(total)));
                }
                blocked.remove(&slot.target);
                used.remove(&item.native_id);
                done.remove(&slot.name);
            }
        }
        best
    }
}

fn oracle_cost(requested: &Request, items: &[LiveItem], map: &MapRegion, limit: u32) -> Option<u64> {
    Oracle {
        requested,
        items,
        floors: floors(map),
        limit,
    }
    .visit(
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
        0,
    )
}

fn run(
    state: &LiveSpatialState,
    requested: &Request,
    limit: u32,
    max_search_nodes: u32,
    require_optimal: bool,
) -> OptimizedReport {
    plan_optimized(
        state,
        &context(state),
        FOLDER,
        SITE,
        requested,
        options(limit),
        OptimizationOptions {
            max_search_nodes,
            require_optimal,
        },
    )
    .unwrap()
}

fn execution_plan(report: &SequencedReport) -> FurniturePlan {
    let assignments = &report.original.allocation.as_ref().unwrap().assignments;
    let steps = report
        .effective_request
        .slots
        .iter()
        .zip(assignments)
        .map(|(slot, assignment)| {
            assert_eq!(slot.name, assignment.slot);
            let after = slot
                .after
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(",");
            let [x, y, z] = slot.target;
            format!(
                "{{\"name\":\"{}\",\"kind\":\"{}\",\"item\":{},\"target\":[{x},{y},{z}],\"after\":[{after}]}}",
                slot.name,
                slot.kind.as_str(),
                assignment.item_id
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    FurniturePlan::decode(
        format!("{{\"schema\":\"dfmcp.furniture-plan/1\",\"steps\":[{steps}]}}").as_bytes(),
    )
    .unwrap()
}

fn chosen_ids(report: &OptimizedReport) -> Vec<u32> {
    report
        .selected
        .as_ref()
        .unwrap()
        .original
        .allocation
        .as_ref()
        .unwrap()
        .assignments
        .iter()
        .map(|assignment| assignment.item_id)
        .collect()
}

fn assert_complete(
    result: &OptimizedReport,
    items: &[LiveItem],
    map: &MapRegion,
    limit: u32,
) {
    let selected = result.selected.as_ref().unwrap();
    let proof = result.optimization.as_ref().unwrap();
    let original = &result.initial.original;
    assert_eq!(selected.original.request, original.request);
    assert_eq!(selected.original.anchor, original.anchor);
    assert_eq!(selected.original.source_digest, original.source_digest);
    assert_eq!(selected.original.map_digest, original.map_digest);
    assert_eq!(
        selected.effective_request.excluded_items,
        original.request.excluded_items
    );
    for (before, after) in original
        .request
        .slots
        .iter()
        .zip(&selected.effective_request.slots)
    {
        let mut expected = before.clone();
        expected.after = after.after.clone();
        assert_eq!(&expected, after);
        assert!(before.after.iter().all(|edge| after.after.contains(edge)));
    }
    let sequence = selected.delivery_sequence.as_ref().unwrap();
    let actual_plan = execution_plan(selected);
    let order: Vec<_> = actual_plan
        .ordered_steps()
        .map(|step| step.name.clone())
        .collect();
    assert_eq!(order, sequence.order);
    assert_eq!(sequence.routes.len(), original.request.slots.len());
    assert!(sequence.blockage.is_none());
    let assignments = &selected.original.allocation.as_ref().unwrap().assignments;
    let by_slot: BTreeMap<_, _> = assignments
        .iter()
        .map(|assignment| (assignment.slot.as_str(), assignment.item_id))
        .collect();
    let mut used = BTreeSet::new();
    let mut done = BTreeSet::new();
    let mut blocked = BTreeSet::new();
    let floors = floors(map);
    let mut total = 0u64;
    for (index, (name, route)) in order.iter().zip(&sequence.routes).enumerate() {
        let slot = original
            .request
            .slots
            .iter()
            .find(|slot| slot.name == *name)
            .unwrap();
        let id = by_slot[name.as_str()];
        let item = items.iter().find(|item| item.native_id == id).unwrap();
        assert!(used.insert(id), "selected item reused");
        assert!(slot.after.iter().all(|edge| done.contains(edge)));
        assert!(compatible(slot, item, &original.request.excluded_items));
        let source = [
            item.raw_position.x as u32,
            item.raw_position.y as u32,
            item.raw_position.z as u32,
        ];
        let length = oracle_path(source, slot.target, &floors, &blocked, limit).unwrap();
        assert_eq!(route.slot, *name);
        assert_eq!(route.item_id, id);
        assert_eq!(route.source, source);
        assert_eq!(route.target, slot.target);
        assert_eq!(route.steps, length);
        assert_eq!(route.blocked_target_count, index as u32);
        total += u64::from(length);
        blocked.insert(slot.target);
        done.insert(name.clone());
    }
    assert_eq!(sequence.total_delivery_route_steps, Some(total));
    assert_eq!(proof.best_complete_cost, Some(total));
    assert_eq!(used.len(), original.request.slots.len());
}

#[test]
fn alternative_chair_rescues_the_complete_original_dependency_without_rewriting_input() {
    let (requested, items, map) = blocked_case();
    let state = published(items.clone(), map.clone());
    let source_anchor = context(&state).anchor;
    let original = requested.clone();
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(
        result.initial.delivery_sequence.as_ref().unwrap().status.as_str(),
        "blocked"
    );
    assert_eq!(
        result
            .initial
            .original
            .allocation
            .as_ref()
            .unwrap()
            .assignments
            .iter()
            .map(|assignment| assignment.item_id)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(chosen_ids(&result), [1, 3]);
    let proof = result.optimization.as_ref().unwrap();
    assert_eq!(proof.initial_complete_cost, None);
    assert_eq!(proof.best_complete_cost, Some(6));
    assert_eq!(proof.cost_lower_bound, 6);
    assert_eq!(proof.absolute_cost_gap, Some(0));
    assert!(proof.cost_optimality_proven);
    assert!(!proof.selected_items_preserved);
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
    assert_eq!(requested, original);
    assert_eq!(context(&state).anchor, source_anchor);
}

#[test]
fn optimization_minimizes_delivery_cost_after_each_prefix_not_initial_matching_distance() {
    let (requested, items, map) = detour_case();
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let proof = result.optimization.as_ref().unwrap();
    assert_eq!(proof.initial_complete_cost, Some(9));
    assert_eq!(proof.best_complete_cost, Some(7));
    assert_eq!(proof.cost_lower_bound, 7);
    assert_eq!(proof.absolute_cost_gap, Some(0));
    assert!(proof.cost_optimality_proven);
    assert_eq!(oracle_cost(&requested, &items, &map, MAX_ROUTE_STEPS), Some(7));
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
}

#[test]
fn search_does_not_stop_at_the_first_cost_improvement() {
    let requested = request(
        [13, 11, 15]
            .iter()
            .enumerate()
            .map(|(row, &index)| {
                slot(
                    ["a", "b", "c"][row],
                    Kind::Bed,
                    [index % 4 + 1, index / 4 + 1, 0],
                )
            })
            .collect(),
    );
    let items = vec![
        item(1, Kind::Bed, [4, 1, 0]),
        item(2, Kind::Bed, [1, 3, 0]),
        item(3, Kind::Bed, [3, 1, 0]),
        item(4, Kind::Bed, [2, 1, 0]),
    ];
    let mut map = grid([4, 4, 1]);
    for index in [5, 6, 12] {
        set(&mut map, [index % 4 + 1, index / 4 + 1, 0], Cell::Hidden);
    }
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let proof = result.optimization.as_ref().unwrap();
    assert_eq!(proof.initial_complete_cost, Some(12));
    assert_eq!(proof.best_complete_cost, Some(8));
    assert!(proof.cost_optimality_proven);
    assert_eq!(oracle_cost(&requested, &items, &map, MAX_ROUTE_STEPS), Some(8));
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
}

#[test]
fn cutoff_retains_only_a_complete_feasible_incumbent_and_strict_mode_withholds_it() {
    let (requested, items, map) = detour_case();
    let state = published(items.clone(), map.clone());
    let feasible = run(&state, &requested, MAX_ROUTE_STEPS, 1, false);
    let proof = feasible.optimization.as_ref().unwrap();
    assert_eq!(proof.visited_nodes, 1);
    assert!(proof.node_limit_reached);
    assert!(!proof.search_complete);
    assert!(!proof.cost_optimality_proven);
    assert!(!proof.infeasibility_proven_in_supplied_model);
    assert_eq!(proof.best_complete_cost, Some(9));
    assert_eq!(proof.cost_lower_bound, 7);
    assert_eq!(proof.absolute_cost_gap, Some(2));
    assert_complete(&feasible, &items, &map, MAX_ROUTE_STEPS);
    let strict = run(&state, &requested, MAX_ROUTE_STEPS, 1, true);
    assert!(strict.selected.is_none());
    let proof = strict.optimization.as_ref().unwrap();
    assert_eq!(proof.best_complete_cost, Some(9));
    assert_eq!(proof.absolute_cost_gap, Some(2));
    assert!(!proof.cost_optimality_proven);
    assert!(!proof.infeasibility_proven_in_supplied_model);
    assert_eq!(strict.initial, feasible.initial);
}

#[test]
fn no_incumbent_cutoff_is_distinct_from_complete_infeasibility() {
    let (requested, items, map) = blocked_case();
    let state = published(items.clone(), map.clone());
    let incomplete = run(&state, &requested, MAX_ROUTE_STEPS, 1, false);
    let proof = incomplete.optimization.as_ref().unwrap();
    assert!(incomplete.selected.is_none());
    assert_eq!(proof.best_complete_cost, None);
    assert_eq!(proof.absolute_cost_gap, None);
    assert!(proof.node_limit_reached);
    assert!(!proof.search_complete);
    assert!(!proof.infeasibility_proven_in_supplied_model);
    let absent = published(items[..2].to_vec(), map);
    let failed = run(&absent, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let proof = failed.optimization.as_ref().unwrap();
    assert!(failed.selected.is_none());
    assert_eq!(proof.best_complete_cost, None);
    assert_eq!(proof.absolute_cost_gap, None);
    assert!(proof.search_complete);
    assert!(!proof.cost_optimality_proven);
    assert!(proof.infeasibility_proven_in_supplied_model);
    assert!(
        failed
            .initial
            .original
            .allocation
            .as_ref()
            .unwrap()
            .shortage
            .is_none()
    );
}

#[test]
fn full_inventory_is_routed_before_reducing_choices() {
    let (requested, initial, map) = blocked_case();
    let mut items = vec![initial[0].clone()];
    items.extend((2..66).map(|id| item(id, Kind::Chair, [3, 1, 0])));
    items.push(item(90, Kind::Chair, [8, 1, 0]));
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(chosen_ids(&result), [1, 90]);
    assert_eq!(result.optimization.as_ref().unwrap().best_complete_cost, Some(6));
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
}

#[test]
fn shared_material_critical_item_is_preserved_for_the_only_eligible_slot() {
    let mut a = slot("a", Kind::Bed, [3, 1, 0]);
    a.material = Some((0, 1));
    let mut b = slot("b", Kind::Bed, [4, 1, 0]);
    b.after = vec!["a".into()];
    let requested = request(vec![a, b]);
    let mut items = vec![
        item(1, Kind::Bed, [7, 1, 0]),
        item(2, Kind::Bed, [8, 1, 0]),
        item(3, Kind::Bed, [2, 1, 0]),
    ];
    items[1].material_index = 2;
    items[2].material_index = 2;
    let map = grid([8, 1, 1]);
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(chosen_ids(&result), [1, 2]);
    assert_eq!(oracle_cost(&requested, &items, &map, MAX_ROUTE_STEPS), Some(8));
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
}

#[test]
fn every_original_item_selector_and_route_limit_remains_a_hard_constraint() {
    let (requested, original_items, map) = blocked_case();
    for restriction in ["excluded", "material", "subtype", "distance", "route", "level"] {
        let mut requested = requested.clone();
        let mut items = original_items.clone();
        let mut limit = MAX_ROUTE_STEPS;
        match restriction {
            "excluded" => requested.excluded_items = vec![3],
            "material" => {
                requested.slots[1].material = Some((0, 1));
                items[2].material_index = 2;
            }
            "subtype" => {
                requested.slots[1].subtype = Some(-1);
                items[2].subtype = 2;
            }
            "distance" => requested.slots[1].max_distance = 2,
            "route" => {
                // Keep the first delivery feasible so the second is the reason.
                items[0].raw_position.x = 4;
                limit = 2;
            }
            "level" => items[2].raw_position.z = 1,
            _ => unreachable!(),
        }
        let state = published(items, map.clone());
        let result = run(&state, &requested, limit, MAX_SEARCH_NODES, true);
        assert!(result.selected.is_none(), "restriction={restriction}");
        let proof = result.optimization.as_ref().unwrap();
        assert!(proof.infeasibility_proven_in_supplied_model, "{restriction}");
        assert_eq!(proof.best_complete_cost, None, "{restriction}");
        assert!(
            result
                .initial
                .original
                .allocation
                .as_ref()
                .unwrap()
                .shortage
                .is_none(),
            "{restriction}"
        );
    }
}

#[test]
fn existing_zero_cost_optimum_preserves_the_actual_execution_plan_bytes() {
    let mut a = slot("a", Kind::Bed, [1, 1, 0]);
    a.after = vec!["b".into()];
    let mut b = slot("b", Kind::Chair, [2, 1, 0]);
    b.subtype = Some(3);
    let requested = request(vec![slot("c", Kind::Table, [3, 1, 0]), a, b]);
    let mut chair = item(2, Kind::Chair, [2, 1, 0]);
    chair.subtype = 3;
    let items = vec![
        item(1, Kind::Bed, [1, 1, 0]),
        chair,
        item(3, Kind::Table, [3, 1, 0]),
    ];
    let map = grid([3, 1, 1]);
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, 0, 1, true);
    let selected = result.selected.as_ref().unwrap();
    let proof = result.optimization.as_ref().unwrap();
    assert_eq!(proof.best_complete_cost, Some(0));
    assert_eq!(proof.cost_lower_bound, 0);
    assert_eq!(proof.absolute_cost_gap, Some(0));
    assert!(proof.cost_optimality_proven);
    assert_eq!(proof.visited_nodes, 0);
    assert!(proof.selected_items_preserved);
    assert_eq!(
        execution_plan(selected).canonical_bytes(),
        execution_plan(&result.initial).canonical_bytes()
    );
    assert_eq!(selected.effective_request, result.initial.effective_request);
    assert_complete(&result, &items, &map, 0);
}

#[test]
fn incomplete_source_and_complete_initial_shortage_cannot_acquire_optimization_proofs() {
    let (requested, items, map) = blocked_case();
    let mut hidden = map.clone();
    set(&mut hidden, [5, 1, 0], Cell::Hidden);
    for state in [
        published(items.clone(), hidden),
        published(items[..1].to_vec(), map),
    ] {
        let ordinary = plan_sequenced(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
        )
        .unwrap();
        let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
        assert_eq!(result.initial, ordinary);
        assert!(result.selected.is_none());
        assert!(result.optimization.is_none());
        assert_eq!(result.work_units, ordinary.work_units);
    }
}

#[test]
fn every_obstacle_mask_matches_independent_complete_assignment_and_order_cost() {
    let mut b = slot("b", Kind::Bed, [2, 2, 0]);
    b.after = vec!["a".into()];
    let requested = request(vec![
        slot("a", Kind::Bed, [1, 1, 0]),
        b,
        slot("c", Kind::Bed, [3, 3, 0]),
    ]);
    let items = vec![
        item(1, Kind::Bed, [1, 3, 0]),
        item(2, Kind::Bed, [3, 1, 0]),
        item(3, Kind::Bed, [2, 1, 0]),
        item(4, Kind::Bed, [2, 3, 0]),
    ];
    for mask in 0..512 {
        let mut map = grid([3, 3, 1]);
        for index in 0..9 {
            if mask & (1 << index) != 0 {
                set(
                    &mut map,
                    [index % 3 + 1, index / 3 + 1, 0],
                    Cell::Hidden,
                );
            }
        }
        let expected = oracle_cost(&requested, &items, &map, 8);
        let state = published(items.clone(), map.clone());
        let result = run(&state, &requested, 8, MAX_SEARCH_NODES, true);
        assert_eq!(result.selected.is_some(), expected.is_some(), "mask={mask}");
        if let Some(cost) = expected {
            let proof = result.optimization.as_ref().unwrap();
            assert!(proof.cost_optimality_proven, "mask={mask}");
            assert_eq!(proof.best_complete_cost, Some(cost), "mask={mask}");
            assert_eq!(proof.cost_lower_bound, cost, "mask={mask}");
            assert_complete(&result, &items, &map, 8);
        } else if let Some(proof) = &result.optimization {
            assert!(proof.search_complete, "mask={mask}");
            assert!(proof.infeasibility_proven_in_supplied_model, "mask={mask}");
            assert!(!proof.cost_optimality_proven, "mask={mask}");
        }
    }
}

#[test]
fn constrained_seeded_domains_match_an_unpruned_forward_oracle() {
    let mut seed = 482731u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let coordinates: Vec<_> = (1..=3)
        .flat_map(|y| (1..=3).map(move |x| [x, y, 0]))
        .collect();
    for case in 0..160 {
        let mut indices: Vec<_> = (0..9).collect();
        for last in (1..9).rev() {
            let chosen = random() as usize % (last + 1);
            indices.swap(last, chosen);
        }
        let mut requested = request(
            indices[..3]
                .iter()
                .enumerate()
                .map(|(row, &index)| slot(["a", "b", "c"][row], Kind::Bed, coordinates[index]))
                .collect(),
        );
        for row in 0..3 {
            if row > 0 && random() % 2 == 0 {
                requested.slots[row].after = vec!["a".into()];
            }
            if random() % 3 == 0 {
                requested.slots[row].material = Some((0, 1));
            }
            if random() % 3 == 0 {
                requested.slots[row].subtype = Some(-1);
            }
            requested.slots[row].max_distance = random() % 6;
        }
        if case % 5 == 0 {
            requested.excluded_items = vec![4];
        }
        let items: Vec<_> = (1..=4)
            .map(|id| {
                let mut item = item(id, Kind::Bed, coordinates[random() as usize % 9]);
                item.material_index = (random() % 2 + 1) as i32;
                item.subtype = if random() % 3 == 0 { 0 } else { -1 };
                item
            })
            .collect();
        let mut map = grid([3, 3, 1]);
        for point in &coordinates {
            if random() % 6 == 0 {
                set(&mut map, *point, Cell::Hidden);
            }
        }
        let limit = random() % 9;
        let expected = oracle_cost(&requested, &items, &map, limit);
        let state = published(items.clone(), map.clone());
        let result = run(&state, &requested, limit, MAX_SEARCH_NODES, true);
        assert_eq!(result.selected.is_some(), expected.is_some(), "case={case}");
        if let Some(cost) = expected {
            let proof = result.optimization.as_ref().unwrap();
            assert!(proof.cost_optimality_proven, "case={case}");
            assert_eq!(proof.best_complete_cost, Some(cost), "case={case}");
            assert_complete(&result, &items, &map, limit);
        } else if let Some(proof) = &result.optimization {
            assert!(proof.search_complete, "case={case}");
            assert!(proof.infeasibility_proven_in_supplied_model, "case={case}");
        }
    }
}

#[test]
fn all_thirty_two_slots_remain_one_complete_proposal() {
    let (mut requested, mut items, _) = blocked_case();
    for index in 0..30 {
        let point = [index + 12, 2, 0];
        let mut next = slot(&format!("t{index:02}"), Kind::Table, point);
        next.subtype = Some(index as i32);
        requested.slots.push(next);
        let mut candidate = item(index + 100, Kind::Table, point);
        candidate.subtype = index as i32;
        items.push(candidate);
    }
    let mut map = grid([48, 2, 1]);
    for x in 1..=48 {
        if !(12..=41).contains(&x) {
            set(&mut map, [x, 2, 0], Cell::Hidden);
        }
    }
    let state = published(items.clone(), map.clone());
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(chosen_ids(&result).len(), 32);
    assert_eq!(chosen_ids(&result).into_iter().collect::<BTreeSet<_>>().len(), 32);
    assert_eq!(result.optimization.as_ref().unwrap().best_complete_cost, Some(6));
    assert!(result.optimization.as_ref().unwrap().cost_optimality_proven);
    assert_complete(&result, &items, &map, MAX_ROUTE_STEPS);
}

#[test]
fn request_and_inventory_permutations_preserve_complete_results() {
    let (requested, items, map) = detour_case();
    let state = published(items.clone(), map.clone());
    let expected = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let mut reversed_request = requested.clone();
    reversed_request.slots.reverse();
    let mut reversed_items = items.clone();
    reversed_items.reverse();
    let permuted = published(reversed_items, map);
    assert_eq!(
        expected,
        run(&permuted, &reversed_request, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true)
    );
    assert_eq!(
        expected.initial,
        plan_sequenced(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
        )
        .unwrap()
    );
}

#[test]
fn work_cutoff_and_each_owner_cancellation_publish_no_incumbent() {
    let (requested, items, map) = detour_case();
    let state = published(items, map);
    let baseline = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let optimization = OptimizationOptions {
        max_search_nodes: MAX_SEARCH_NODES,
        require_optimal: true,
    };
    assert!(baseline.work_units > baseline.initial.work_units);
    let exact = plan_optimized(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        Options {
            maximum_work: baseline.work_units,
            ..options(MAX_ROUTE_STEPS)
        },
        optimization,
    )
    .unwrap();
    assert_eq!(exact.work_units, baseline.work_units);
    assert_eq!(chosen_ids(&exact), chosen_ids(&baseline));
    assert_eq!(
        exact.optimization.as_ref().unwrap().best_complete_cost,
        baseline.optimization.as_ref().unwrap().best_complete_cost
    );
    for maximum in [1, baseline.initial.work_units, baseline.work_units - 1] {
        assert_eq!(
            plan_optimized(
                &state,
                &context(&state),
                FOLDER,
                SITE,
                &requested,
                Options {
                    maximum_work: maximum,
                    ..options(MAX_ROUTE_STEPS)
                },
                optimization,
            )
            .unwrap_err()
            .code,
            ErrorCode::BudgetExceeded
        );
    }
    let calls = Counter::new(0usize);
    plan_optimized_with_check(
        &state,
        &context(&state),
        FOLDER,
        SITE,
        &requested,
        options(MAX_ROUTE_STEPS),
        optimization,
        &mut || {
            calls.set(calls.get() + 1);
            Ok(())
        },
    )
    .unwrap();
    assert!(calls.get() > 0);
    for stop in 1..=calls.get() {
        let count = Counter::new(0usize);
        let result = plan_optimized_with_check(
            &state,
            &context(&state),
            FOLDER,
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
            optimization,
            &mut || {
                count.set(count.get() + 1);
                if count.get() == stop {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "owner stopped during complete delivery search",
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
        assert_eq!(count.get(), stop);
    }
}

#[test]
fn authority_fortress_source_bounds_and_invalid_budgets_fail_closed() {
    let (requested, items, map) = blocked_case();
    let state = published(items, map);
    let baseline = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let optimization = OptimizationOptions {
        max_search_nodes: MAX_SEARCH_NODES,
        require_optimal: false,
    };
    let mut cases = Vec::new();
    let mut denied = context(&state);
    denied.grants.clear();
    cases.push((denied, ErrorCode::CapabilityDenied));
    let mut cancelled = context(&state);
    cancelled.cancellation_requested = true;
    cases.push((cancelled, ErrorCode::CancellationRequested));
    let mut stale = context(&state);
    stale.anchor.cursor.sequence += 1;
    cases.push((stale, ErrorCode::StaleAnchor));
    let mut records = context(&state);
    records.budget.max_entities = baseline.initial.original.source_records as u32 - 1;
    cases.push((records, ErrorCode::BudgetExceeded));
    let mut bytes = context(&state);
    bytes.budget.max_bytes = baseline.initial.original.source_bytes - 1;
    cases.push((bytes, ErrorCode::BudgetExceeded));
    let mut deadline = context(&state);
    deadline.budget.max_wall_millis = 0;
    cases.push((deadline, ErrorCode::InvalidRequest));
    for (context, expected) in cases {
        assert_eq!(
            plan_optimized(
                &state,
                &context,
                FOLDER,
                SITE,
                &requested,
                options(MAX_ROUTE_STEPS),
                optimization,
            )
            .unwrap_err()
            .code,
            expected
        );
    }
    assert_eq!(
        plan_optimized(
            &state,
            &context(&state),
            "another-fortress",
            SITE,
            &requested,
            options(MAX_ROUTE_STEPS),
            optimization,
        )
        .unwrap_err()
        .code,
        ErrorCode::StaleAnchor
    );
    for maximum in [0, MAX_SEARCH_NODES + 1] {
        assert_eq!(
            plan_optimized(
                &state,
                &context(&state),
                FOLDER,
                SITE,
                &requested,
                options(MAX_ROUTE_STEPS),
                OptimizationOptions {
                    max_search_nodes: maximum,
                    ..optimization
                },
            )
            .unwrap_err()
            .code,
            ErrorCode::InvalidRequest
        );
    }
}

#[test]
fn optimized_routes_bind_the_complete_source_and_reused_item_generation() {
    let (requested, items, map) = blocked_case();
    let base = published(items.clone(), map.clone());
    let baseline = run(&base, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    let mut modified_map = map;
    let Cell::Visible(floor) = modified_map.cells[10] else {
        unreachable!()
    };
    modified_map.cells[10] = Cell::Visible(Tile {
        temperature_1: 10016,
        ..floor
    });
    let changed = published(items.clone(), modified_map.clone());
    let changed = run(&changed, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(chosen_ids(&baseline), chosen_ids(&changed));
    assert_eq!(
        baseline.optimization.as_ref().unwrap().best_complete_cost,
        changed.optimization.as_ref().unwrap().best_complete_cost
    );
    let initial_routes = &baseline.selected.as_ref().unwrap().delivery_sequence.as_ref().unwrap().routes;
    let changed_routes = &changed.selected.as_ref().unwrap().delivery_sequence.as_ref().unwrap().routes;
    assert_ne!(initial_routes[1].path_witness, changed_routes[1].path_witness);
    let mut reused = published(items.clone(), modified_map.clone());
    reused
        .publish(observation(items[..2].to_vec(), modified_map.clone(), 101))
        .unwrap();
    reused
        .publish(observation(items, modified_map, 102))
        .unwrap();
    let reused = run(&reused, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert_eq!(chosen_ids(&reused), [1, 3]);
    assert!(
        reused.selected.as_ref().unwrap().original.items[&3].handle.generation
            > changed.selected.as_ref().unwrap().original.items[&3].handle.generation
    );
    assert_ne!(
        reused.selected.as_ref().unwrap().delivery_sequence.as_ref().unwrap().routes[1].path_witness,
        changed_routes[1].path_witness
    );
}

#[test]
fn mandatory_predecessor_stair_detours_raise_the_bound_without_widening_endpoint_levels() {
    let mut b = slot("b", Kind::Chair, [3, 1, 0]);
    b.after = vec!["a".into()];
    let requested = request(vec![slot("a", Kind::Bed, [2, 1, 0]), b]);
    let items = vec![
        item(1, Kind::Bed, [1, 1, 0]),
        item(2, Kind::Chair, [1, 1, 0]),
    ];
    let mut map = grid([3, 1, 2]);
    for x in [1, 3] {
        set(&mut map, [x, 1, 0], tile(Shape::StairUp));
        set(&mut map, [x, 1, 1], tile(Shape::StairDown));
    }
    let state = published(items, map);
    let result = run(&state, &requested, 4, 1, true);
    let proof = result.optimization.as_ref().unwrap();
    assert_eq!(
        result.initial.original.allocation.as_ref().unwrap().total_distance,
        Some(3)
    );
    assert_eq!(proof.best_complete_cost, Some(5));
    assert_eq!(proof.cost_lower_bound, 5);
    assert!(proof.cost_optimality_proven);
    assert!(proof.visited_nodes <= 1);
    assert_eq!(
        result
            .selected
            .as_ref()
            .unwrap()
            .delivery_sequence
            .as_ref()
            .unwrap()
            .routes
            .iter()
            .map(|route| route.steps)
            .collect::<Vec<_>>(),
        [1, 4]
    );
    let limited = run(&state, &requested, 3, MAX_SEARCH_NODES, true);
    assert!(limited.selected.is_none());
    assert!(
        limited
            .optimization
            .as_ref()
            .unwrap()
            .infeasibility_proven_in_supplied_model
    );

    // The alternative source is truly stair-connected, but a furniture request
    // still requires its item and target to have the same z coordinate.
    let (requested, mut items, _) = blocked_case();
    items[2].raw_position.z = 1;
    let mut map = grid([11, 1, 2]);
    for x in 1..=11 {
        set(&mut map, [x, 1, 1], Cell::Hidden);
    }
    set(&mut map, [8, 1, 0], tile(Shape::StairUp));
    set(&mut map, [8, 1, 1], tile(Shape::StairDown));
    let state = published(items, map);
    let result = run(&state, &requested, MAX_ROUTE_STEPS, MAX_SEARCH_NODES, true);
    assert!(result.selected.is_none());
    assert!(
        result
            .optimization
            .as_ref()
            .unwrap()
            .infeasibility_proven_in_supplied_model
    );
}
