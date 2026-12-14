use super::*;
use crate::furniture_allocation::{Candidate, Slot};
use crate::furniture_route_allocation::{self as route, ItemEvidence, MAX_ROUTE_STEPS, MAX_WORK};
use crate::live_jobs::{LiveJob, LiveJobObservation};
use crate::live_map::LiveMapObservation;
use crate::live_operations::{JobItemAttachment, LiveBuilding, LiveItem, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, DfmcpError, MapCoord, RequestId, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use std::cell::Cell as Counter;

const FOLDER: &str = "room-supply-test";
const SITE: u32 = 2;

fn floor() -> Cell {
    Cell::Visible(Tile {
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
    })
}

fn grid(size: [u32; 3]) -> MapRegion {
    let region = Region { origin: [1, 1, 0], size };
    MapRegion { region, cells: vec![floor(); region.volume().unwrap()] }
}

fn item(id: u32, kind: Kind, p: [u32; 3]) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 1,
        type_key: kind.native_key().into(),
        subtype: -1,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(p[0] as i32, p[1] as i32, p[2] as i32),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}

fn slot(name: &str, kind: Kind, target: [u32; 3]) -> Slot {
    Slot {
        name: name.into(), kind, target, after: Vec::new(), material: None, subtype: None,
        max_distance: crate::furniture_allocation::MAX_DISTANCE,
    }
}

fn request(slots: Vec<Slot>) -> Request {
    Request { slots, excluded_items: Vec::new() }
}

fn operations(mut items: Vec<LiveItem>) -> LiveOperationsObservation {
    items.sort_by_key(|item| item.native_id);
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7, df_version: "test-df".into(), dfhack_version: "test-dfhack".into(),
            year: 250, year_tick: 100, paused: true, site_id: SITE as i32,
            world_folder: FOLDER.into(), next_job_id: 100, jobs: Vec::new(),
        },
        next_building_id: 100, next_item_id: 100_000,
        buildings: Vec::new(), items, attachments: Vec::new(),
    }
}

fn published(operations: &LiveOperationsObservation, map: MapRegion) -> LiveSpatialState {
    let jobs = &operations.jobs;
    let terrain = LiveMapObservation {
        bridge_generation: jobs.bridge_generation, df_version: jobs.df_version.clone(),
        dfhack_version: jobs.dfhack_version.clone(), year: jobs.year, year_tick: jobs.year_tick,
        paused: jobs.paused, site_id: SITE, world_folder: jobs.world_folder.clone(),
        map_dimensions: [256, 256, 128], map,
    };
    let inventory = operations.encode_profile(OperationsProfile::PagedV1_4).unwrap();
    let terrain = terrain.encode_payload().unwrap();
    let mut bytes = b"DFMS1600".to_vec();
    for part in [&inventory, &terrain] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(part);
    }
    let observation = LiveSpatialObservation::decode_payload(
        &bytes, jobs.bridge_generation, jobs.df_version.clone(), jobs.dfhack_version.clone(),
    ).unwrap();
    let mut state = LiveSpatialState::default();
    state.publish(observation).unwrap();
    state
}

fn context(state: &LiveSpatialState) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(37), request_id: RequestId::new(1),
        anchor: state.snapshot().unwrap().anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000, max_entities: 100_000, max_bytes: 16 * 1024 * 1024,
            ..WorkBudget::default()
        },
        grants: vec![CapabilityGrant {
            capability: Capability::Query, scope: CapabilityScope::default(),
            max_risk: RiskTier::ReadOnly, expires_at_tick: None, remaining_uses: None,
        }],
        cancellation_requested: false,
    }
}

fn options() -> SupplyOptions {
    SupplyOptions {
        routes: Options { max_route_steps: MAX_ROUTE_STEPS, maximum_work: MAX_WORK },
        max_order_amount: 100,
    }
}

fn supply(state: &LiveSpatialState, requested: &Request) -> SupplyReport {
    plan_supply(state, &context(state), FOLDER, SITE, requested, options()).unwrap()
}

fn row(report: &SupplyReport, kind: Kind) -> &SupplyQuantity {
    report.quantities.iter().find(|row| row.kind == kind).unwrap()
}

#[test]
fn complete_multikind_shortage_sizes_growth_against_exact_inventory_content() {
    let observed = operations(vec![
        item(1, Kind::Bed, [1, 1, 0]), item(2, Kind::Chair, [2, 1, 0]),
    ]);
    let state = published(&observed, grid([6, 2, 1]));
    let requested = request(vec![
        slot("bed_a", Kind::Bed, [1, 2, 0]), slot("bed_b", Kind::Bed, [2, 2, 0]),
        slot("chair_a", Kind::Chair, [3, 2, 0]), slot("chair_b", Kind::Chair, [4, 2, 0]),
        slot("table", Kind::Table, [5, 2, 0]),
    ]);
    let result = supply(&state, &requested);
    assert_eq!(result.inventory_content_digest, Some(inventory_content_digest(&observed).unwrap()));
    assert_ne!(result.inventory_content_digest, Some(result.original.source_digest));
    assert_eq!(result.original.allocation.as_ref().unwrap().maximum_assignable, 2);
    assert_eq!(result.original.allocation.as_ref().unwrap().shortage.as_ref().unwrap().missing, 3);
    assert!(result.original.allocation.as_ref().unwrap().assignments.is_empty());
    assert!(result.blockers.is_empty());
    assert_eq!(result.targets.iter().map(|target| (
        target.recipe, target.baseline_available, target.additional_units, target.minimum_stack_units,
    )).collect::<Vec<_>>(), [
        ("wooden_bed", 1, 1, 2), ("wooden_chair", 1, 1, 2), ("wooden_table", 0, 1, 1),
    ]);
    let legacy = route::plan(&state, &context(&state), FOLDER, SITE, &requested, options().routes).unwrap();
    assert_eq!(result.original, legacy, "the additive analysis preserves every legacy result byte");
    assert!(result.work_units > result.original.work_units);
    let mut reversed = requested.clone();
    reversed.slots.reverse();
    assert_eq!(supply(&state, &reversed), result);
}

#[test]
fn hall_competition_counts_global_missing_items_not_individual_slot_candidates() {
    let state = published(&operations(vec![item(7, Kind::Bed, [2, 1, 0])]), grid([3, 2, 1]));
    let requested = request(vec![
        slot("left", Kind::Bed, [1, 1, 0]), slot("middle", Kind::Bed, [2, 2, 0]),
        slot("right", Kind::Bed, [3, 1, 0]),
    ]);
    let result = supply(&state, &requested);
    assert!(result.original.allocation.as_ref().unwrap().compatible_counts.iter().all(|(_, n)| *n == 1));
    assert_eq!(row(&result, Kind::Bed).maximum_assignable, Some(1));
    assert_eq!(row(&result, Kind::Bed).deficit, Some(2));
    assert_eq!(result.targets[0].minimum_stack_units, 3);
    assert_eq!(result.targets[0].additional_units, 2);
}

#[test]
fn excluded_distant_disconnected_and_other_level_items_stay_in_the_stock_baseline() {
    let mut map = grid([5, 3, 1]);
    for y in 1..=3 {
        let index = map.region.index([3, y, 0]).unwrap();
        map.cells[index] = Cell::Hidden;
    }
    let observed = operations(vec![
        item(1, Kind::Bed, [1, 1, 0]), // only routed supply
        item(2, Kind::Bed, [1, 2, 0]), // explicitly excluded
        item(3, Kind::Bed, [5, 2, 0]), // disconnected
        item(4, Kind::Bed, [200, 200, 0]), // outside capture and distance
        item(5, Kind::Bed, [1, 1, 1]), // wrong endpoint level
    ]);
    let state = published(&observed, map);
    let mut requested = request(vec![
        slot("a", Kind::Bed, [2, 1, 0]), slot("b", Kind::Bed, [2, 2, 0]),
    ]);
    requested.excluded_items.push(2);
    requested.slots.iter_mut().for_each(|slot| slot.max_distance = 10);
    let result = supply(&state, &requested);
    assert_eq!(row(&result, Kind::Bed).available_furniture, 5);
    assert_eq!(row(&result, Kind::Bed).maximum_assignable, Some(1));
    assert_eq!(row(&result, Kind::Bed).deficit, Some(1));
    assert_eq!(result.targets[0].minimum_stack_units, 6);
    assert_eq!(result.targets[0].baseline_available, 5);
    assert_eq!(result.inventory_content_digest, Some(inventory_content_digest(&observed).unwrap()));
}

#[test]
fn complete_availability_census_excludes_flags_holders_containment_attachments_and_stacks() {
    let mut observed = operations((1..=9).map(|id| item(id, Kind::Bed, [1, 1, 0])).collect());
    observed.items[1].flags = 65;
    observed.items[2].holder_building_native_id = Some(9);
    observed.items[3].container_native_id = Some(5);
    observed.items[5].stack_size = 2;
    observed.items[6].material_type = -1;
    observed.items[7].raw_position.x = -1;
    observed.buildings.push(LiveBuilding {
        native_id: 9, building_type: 1, type_key: "BED".into(), x1: 1, y1: 1,
        x2: 1, y2: 1, z: 0, build_stage: 1, max_build_stage: 1,
    });
    observed.jobs.jobs.push(LiveJob {
        native_id: 1, job_type: 1, type_key: "ConstructBed".into(), reaction: String::new(),
        suspended: false, repeating: false, position: MapCoord::new(1, 1, 0),
        worker_native_id: None, holder_native_id: None, completion_timer: -1,
        attached_item_count: 1, required_item_filter_count: 1,
    });
    observed.attachments.push(JobItemAttachment {
        job_native_id: 1, item_native_id: 9, role: 0, filter_index: 0,
    });
    let state = published(&observed, grid([3, 2, 1]));
    let requested = request(vec![
        slot("a", Kind::Bed, [2, 1, 0]), slot("b", Kind::Bed, [3, 1, 0]),
    ]);
    let result = supply(&state, &requested);
    assert_eq!(row(&result, Kind::Bed).available_furniture, 1);
    assert_eq!(row(&result, Kind::Bed).deficit, Some(1));
    assert_eq!(result.targets[0].minimum_stack_units, 2);
}

#[test]
fn allocated_needs_no_production_and_unknown_targets_never_become_zero_supply() {
    let observed = operations(vec![item(1, Kind::Bed, [1, 1, 0])]);
    let requested = request(vec![slot("bed", Kind::Bed, [2, 1, 0])]);
    let state = published(&observed, grid([2, 1, 1]));
    let allocated = supply(&state, &requested);
    assert!(allocated.targets.is_empty());
    assert!(allocated.blockers.is_empty());
    assert_eq!(row(&allocated, Kind::Bed).deficit, Some(0));
    assert_eq!(row(&allocated, Kind::Bed).maximum_assignable, Some(1));
    for unknown in [Cell::Hidden, Cell::Unallocated] {
        let mut map = grid([2, 1, 1]);
        map.cells[1] = unknown;
        let result = supply(&published(&observed, map), &requested);
        assert!(result.original.allocation.is_none());
        assert!(result.targets.is_empty());
        assert_eq!(result.blockers[0].reason, "route_target_unestablished");
        assert_eq!(result.blockers[0].slot.as_deref(), Some("bed"));
        assert!(result.quantities.iter().all(|q| q.deficit.is_none() && q.maximum_assignable.is_none()));
        assert_eq!(row(&result, Kind::Bed).available_furniture, 1);
    }
}

#[test]
fn hard_material_and_subtype_constraints_withhold_the_complete_positive_deficit_vector() {
    let observed = operations(vec![item(1, Kind::Chair, [1, 1, 0])]);
    let state = published(&observed, grid([4, 2, 1]));
    let mut requested = request(vec![
        slot("bed", Kind::Bed, [2, 1, 0]), slot("chair", Kind::Chair, [3, 1, 0]),
        slot("table", Kind::Table, [4, 1, 0]),
    ]);
    for (material, subtype, reason) in [
        (Some((0, 1)), None, "material_not_guaranteed_by_wooden_recipe"),
        (None, Some(-1), "subtype_not_guaranteed_by_wooden_recipe"),
    ] {
        requested.slots[0].material = material;
        requested.slots[0].subtype = subtype;
        let result = supply(&state, &requested);
        assert!(result.targets.is_empty(), "do not leak the unconstrained table target");
        assert_eq!(result.blockers.len(), 1);
        assert_eq!(result.blockers[0].reason, reason);
        assert_eq!(result.blockers[0].kind, Some(Kind::Bed));
        assert_eq!(row(&result, Kind::Bed).deficit, Some(1));
        assert_eq!(row(&result, Kind::Table).deficit, Some(1));
    }
    requested.slots[0].material = None;
    requested.slots[0].subtype = None;
    requested.slots[1].material = Some((0, 1));
    requested.slots[1].subtype = Some(-1);
    let result = supply(&state, &requested);
    assert!(result.blockers.is_empty(), "satisfied constrained kinds need no speculative recipe");
    assert_eq!(result.targets.len(), 2);
    assert!(result.targets.iter().all(|target| target.kind != Kind::Chair));
}

#[test]
fn any_constrained_slot_in_a_deficient_kind_blocks_even_when_outside_the_hall_set() {
    let observed = operations(vec![item(1, Kind::Bed, [1, 1, 0])]);
    let state = published(&observed, grid([4, 1, 1]));
    let mut requested = request(vec![
        slot("existing", Kind::Bed, [1, 1, 0]), slot("new", Kind::Bed, [4, 1, 0]),
    ]);
    requested.slots[0].material = Some((0, 1));
    requested.slots[1].max_distance = 0;
    let result = supply(&state, &requested);
    assert_eq!(result.original.allocation.as_ref().unwrap().shortage.as_ref().unwrap().slots, ["new"]);
    assert!(result.targets.is_empty());
    assert_eq!(result.blockers[0].slot.as_deref(), Some("existing"));
}

#[test]
fn finite_cap_refuses_all_targets_and_exact_cap_preserves_the_complete_vector() {
    let state = published(&operations(Vec::new()), grid([4, 1, 1]));
    let requested = request(vec![
        slot("bed_a", Kind::Bed, [1, 1, 0]), slot("bed_b", Kind::Bed, [2, 1, 0]),
        slot("chair", Kind::Chair, [3, 1, 0]),
    ]);
    let limited = plan_supply(&state, &context(&state), FOLDER, SITE, &requested,
        SupplyOptions { max_order_amount: 1, ..options() }).unwrap();
    assert!(limited.targets.is_empty());
    assert_eq!(limited.blockers, [SupplyBlocker {
        kind: Some(Kind::Bed), slot: None, reason: "finite_order_amount_exceeded",
    }]);
    let exact = plan_supply(&state, &context(&state), FOLDER, SITE, &requested,
        SupplyOptions { max_order_amount: 2, ..options() }).unwrap();
    assert_eq!(exact.targets.len(), 2);
    assert!(exact.blockers.is_empty());
    for invalid in [0, 101, u32::MAX] {
        assert_eq!(plan_supply(&state, &context(&state), FOLDER, SITE, &requested,
            SupplyOptions { max_order_amount: invalid, ..options() }).unwrap_err().code,
            ErrorCode::InvalidRequest);
    }
}

#[test]
fn content_digest_changes_with_inventory_position_but_does_not_relabel_map_changes() {
    let mut observed = operations(vec![item(1, Kind::Bed, [200, 200, 0])]);
    let requested = request(vec![slot("bed", Kind::Bed, [1, 1, 0])]);
    let first = supply(&published(&observed, grid([3, 1, 1])), &requested);
    let second = supply(&published(&observed, grid([4, 1, 1])), &requested);
    assert_eq!(first.inventory_content_digest, second.inventory_content_digest);
    assert_ne!(first.original.source_digest, second.original.source_digest);
    observed.items[0].raw_position.x += 1;
    let third = supply(&published(&observed, grid([4, 1, 1])), &requested);
    assert_eq!(second.quantities, third.quantities);
    assert_ne!(second.inventory_content_digest, third.inventory_content_digest);
}

#[test]
fn content_digest_crosses_independent_plugin_generations_without_claiming_source_identity() {
    let observed = operations(vec![item(1, Kind::Bed, [1, 1, 0])]);
    let expected = inventory_content_digest(&observed).unwrap();
    assert_ne!(expected, observed.source_digest().unwrap());
    for generation in [1, 8, u64::MAX] {
        let mut independent = observed.clone();
        independent.jobs.bridge_generation = generation;
        assert_ne!(independent.source_digest().unwrap(), observed.source_digest().unwrap());
        assert_eq!(inventory_content_digest(&independent).unwrap(), expected);
    }
    let mut invalid = observed.clone();
    invalid.jobs.bridge_generation = 0;
    assert_eq!(inventory_content_digest(&invalid).unwrap_err().code, ErrorCode::AdapterRejected);

    // Manifest fields absent from the payload still participate, with explicit
    // boundaries so concatenation cannot alias distinct engine version pairs.
    let mut first = observed.clone();
    first.jobs.df_version = "a".into();
    first.jobs.dfhack_version = "bc".into();
    let mut second = observed;
    second.jobs.df_version = "ab".into();
    second.jobs.dfhack_version = "c".into();
    assert_eq!(first.encode_payload().unwrap(), second.encode_payload().unwrap());
    assert_ne!(inventory_content_digest(&first).unwrap(), inventory_content_digest(&second).unwrap());
    second.jobs.df_version.clear();
    assert_eq!(inventory_content_digest(&second).unwrap_err().code, ErrorCode::AdapterRejected);
}

#[test]
fn content_digest_binds_every_manifest_context_and_operations_record_field() {
    let mut observed = operations(vec![
        item(1, Kind::Bed, [1, 1, 0]), item(2, Kind::Chair, [2, 1, 0]),
    ]);
    observed.buildings.push(LiveBuilding {
        native_id: 9, building_type: 1, type_key: "BED".into(),
        x1: 1, y1: 1, x2: 1, y2: 1, z: 0, build_stage: 1, max_build_stage: 1,
    });
    observed.jobs.jobs.push(LiveJob {
        native_id: 1, job_type: 1, type_key: "ConstructBed".into(), reaction: String::new(),
        suspended: false, repeating: false, position: MapCoord::new(1, 1, 0),
        worker_native_id: None, holder_native_id: None, completion_timer: -1,
        attached_item_count: 1, required_item_filter_count: 1,
    });
    observed.attachments.push(JobItemAttachment {
        job_native_id: 1, item_native_id: 1, role: 0, filter_index: 0,
    });
    let expected = inventory_content_digest(&observed).unwrap();
    type Drift = (&'static str, fn(&mut LiveOperationsObservation));
    let drifts: &[Drift] = &[
        ("DF version", |o| o.jobs.df_version.push('2')),
        ("DFHack version", |o| o.jobs.dfhack_version.push('2')),
        ("year", |o| o.jobs.year += 1),
        ("tick", |o| o.jobs.year_tick += 1),
        ("paused", |o| o.jobs.paused = false),
        ("site", |o| o.jobs.site_id += 1),
        ("world folder", |o| o.jobs.world_folder.push('2')),
        ("job horizon", |o| o.jobs.next_job_id += 1),
        ("building horizon", |o| o.next_building_id += 1),
        ("item horizon", |o| o.next_item_id += 1),
        ("job identity", |o| { o.jobs.jobs[0].native_id = 2; o.attachments[0].job_native_id = 2; }),
        ("job type", |o| o.jobs.jobs[0].job_type += 1),
        ("job key", |o| o.jobs.jobs[0].type_key.push('2')),
        ("job reaction", |o| o.jobs.jobs[0].reaction = "test".into()),
        ("job suspended", |o| o.jobs.jobs[0].suspended = true),
        ("job repeating", |o| o.jobs.jobs[0].repeating = true),
        ("job x", |o| o.jobs.jobs[0].position.x += 1),
        ("job y", |o| o.jobs.jobs[0].position.y += 1),
        ("job z", |o| o.jobs.jobs[0].position.z += 1),
        ("job worker", |o| o.jobs.jobs[0].worker_native_id = Some(7)),
        ("job holder", |o| o.jobs.jobs[0].holder_native_id = Some(9)),
        ("job timer", |o| o.jobs.jobs[0].completion_timer = 0),
        ("job filters", |o| o.jobs.jobs[0].required_item_filter_count = 2),
        ("job attachments", |o| { o.jobs.jobs[0].attached_item_count = 0; o.attachments.clear(); }),
        ("building identity", |o| o.buildings[0].native_id = 10),
        ("building type", |o| o.buildings[0].building_type += 1),
        ("building key", |o| o.buildings[0].type_key.push('2')),
        ("building x1", |o| o.buildings[0].x1 -= 1),
        ("building y1", |o| o.buildings[0].y1 -= 1),
        ("building x2", |o| o.buildings[0].x2 += 1),
        ("building y2", |o| o.buildings[0].y2 += 1),
        ("building z", |o| o.buildings[0].z += 1),
        ("building stage", |o| o.buildings[0].build_stage = 0),
        ("building max stage", |o| o.buildings[0].max_build_stage += 1),
        ("item identity", |o| { o.items[0].native_id = 0; o.attachments[0].item_native_id = 0; }),
        ("item type", |o| o.items[0].item_type += 1),
        ("item key", |o| o.items[0].type_key = "TABLE".into()),
        ("item subtype", |o| o.items[0].subtype = 0),
        ("item material type", |o| o.items[0].material_type += 1),
        ("item material index", |o| o.items[0].material_index += 1),
        ("item stack", |o| o.items[0].stack_size += 1),
        ("item x", |o| o.items[0].raw_position.x += 1),
        ("item y", |o| o.items[0].raw_position.y += 1),
        ("item z", |o| o.items[0].raw_position.z += 1),
        ("item flags", |o| o.items[0].flags += 1),
        ("item container", |o| o.items[0].container_native_id = Some(2)),
        ("item holder", |o| o.items[0].holder_building_native_id = Some(9)),
        ("attachment item", |o| o.attachments[0].item_native_id = 2),
        ("attachment role", |o| o.attachments[0].role += 1),
        ("attachment filter", |o| o.attachments[0].filter_index = -1),
        ("job roster", |o| {
            let mut extra = o.jobs.jobs[0].clone();
            extra.native_id = 2; extra.attached_item_count = 0;
            o.jobs.jobs.push(extra);
        }),
        ("building roster", |o| {
            let mut extra = o.buildings[0].clone(); extra.native_id = 10;
            o.buildings.push(extra);
        }),
        ("item roster", |o| o.items.push(item(3, Kind::Table, [1, 1, 0]))),
        ("attachment roster", |o| {
            let mut extra = o.attachments[0].clone(); extra.role = 1;
            o.attachments.push(extra); o.jobs.jobs[0].attached_item_count = 2;
        }),
    ];
    for (name, change) in drifts {
        let mut changed = observed.clone();
        change(&mut changed);
        assert_ne!(inventory_content_digest(&changed).unwrap(), expected, "unbound {name}");
    }
}

#[test]
fn exact_shared_work_and_every_callback_refusal_cover_supply_and_hashing_without_renewal() {
    let state = published(&operations(vec![item(1, Kind::Bed, [4, 1, 0])]), grid([4, 2, 1]));
    let requested = request(vec![
        slot("a", Kind::Bed, [1, 1, 0]), slot("b", Kind::Bed, [2, 1, 0]),
    ]);
    let expected = supply(&state, &requested);
    let bounded = |maximum_work| SupplyOptions {
        routes: Options { maximum_work, ..options().routes }, ..options()
    };
    assert_eq!(plan_supply(&state, &context(&state), FOLDER, SITE, &requested,
        bounded(expected.work_units)).unwrap(), expected);
    for maximum in [expected.original.work_units, expected.work_units - 1] {
        assert_eq!(plan_supply(&state, &context(&state), FOLDER, SITE, &requested,
            bounded(maximum)).unwrap_err().code, ErrorCode::BudgetExceeded);
    }
    let calls = Counter::new(0usize);
    plan_supply_with_check(&state, &context(&state), FOLDER, SITE, &requested, options(), &mut || {
        calls.set(calls.get() + 1); Ok(())
    }).unwrap();
    for code in [ErrorCode::CancellationRequested, ErrorCode::CapabilityDenied, ErrorCode::BudgetExceeded] {
        for stop in 1..=calls.get() {
            let reached = Counter::new(0);
            let result = plan_supply_with_check(&state, &context(&state), FOLDER, SITE, &requested,
                options(), &mut || {
                    reached.set(reached.get() + 1);
                    if reached.get() == stop { Err(DfmcpError::new(code, "owner refused")) }
                    else { Ok(()) }
                });
            assert_eq!(result.unwrap_err().code, code, "callback={stop}");
            assert_eq!(reached.get(), stop);
        }
    }
}

#[test]
fn supply_preserves_current_query_authority_anchor_and_complete_source_admission() {
    let state = published(&operations(vec![item(1, Kind::Bed, [1, 1, 0])]), grid([3, 1, 1]));
    let requested = request(vec![slot("a", Kind::Bed, [2, 1, 0]), slot("b", Kind::Bed, [3, 1, 0])]);
    let expected = supply(&state, &requested);
    for mode in 0..5 {
        let mut c = context(&state);
        let code = match mode {
            0 => { c.grants.clear(); ErrorCode::CapabilityDenied }
            1 => { c.cancellation_requested = true; ErrorCode::CancellationRequested }
            2 => { c.anchor.cursor.sequence += 1; ErrorCode::StaleAnchor }
            3 => { c.budget.max_bytes = expected.original.source_bytes - 1; ErrorCode::BudgetExceeded }
            _ => { c.budget.max_entities = expected.original.source_records as u32 - 1; ErrorCode::BudgetExceeded }
        };
        assert_eq!(plan_supply(&state, &c, FOLDER, SITE, &requested, options()).unwrap_err().code, code);
    }
    assert_eq!(plan_supply(&state, &context(&state), "other", SITE, &requested,
        options()).unwrap_err().code, ErrorCode::StaleAnchor);
    let mut exact_source = context(&state);
    exact_source.budget.max_bytes = expected.original.source_bytes;
    assert_eq!(plan_supply(&state, &exact_source, FOLDER, SITE, &requested,
        options()).unwrap(), expected);
}

#[test]
fn native_encoding_capacity_withholds_growth_and_invalid_native_data_is_not_a_capacity_blocker() {
    // Exercise the actual native generation codec without materializing a
    // canonical graph too large for the separate 16 MiB source-admission cap.
    let mut observed = operations((0..=32_768).map(|id| item(id, Kind::Bed, [1, 1, 0])).collect());
    observed.validate_profile(OperationsProfile::PagedV1_4).unwrap();
    let mut check = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut check).unwrap();
    assert_eq!(inventory_digest(&observed, 2 * 1024 * 1024, &mut work).unwrap(), None);
    observed.items.truncate(32_768);
    observed.items.iter_mut().for_each(|item| item.type_key = "X".repeat(128));
    observed.validate().unwrap();
    assert_eq!(inventory_digest(&observed, 8 * 1024 * 1024, &mut work).unwrap(), None);
    observed.items.truncate(1);
    observed.items[0].type_key = String::new();
    assert_eq!(inventory_digest(&observed, 256, &mut work).unwrap_err().code, ErrorCode::AdapterRejected);

    let state = published(&operations(Vec::new()), grid([1, 1, 1]));
    let result = supply(&state, &request(vec![slot("a", Kind::Bed, [1, 1, 0])]));
    let (proposed, blockers) = targets(&result.original, &result.quantities, None, 100, &mut work).unwrap();
    assert!(proposed.is_empty());
    assert_eq!(blockers[0].reason, "native_inventory_capacity_exceeded");
}

#[test]
fn stock_minimum_bound_and_checked_arithmetic_never_publish_partial_targets() {
    let state = published(&operations(Vec::new()), grid([2, 1, 1]));
    let result = supply(&state, &request(vec![
        slot("a", Kind::Bed, [1, 1, 0]), slot("b", Kind::Chair, [2, 1, 0]),
    ]));
    let mut rows = result.quantities.clone();
    let mut check = || Ok(());
    let mut work = Work::new(MAX_WORK, 60_000, &mut check).unwrap();
    rows[0].available_furniture = MAX_STOCK_TARGET - 1;
    let (at_limit, blockers) = targets(&result.original, &rows, result.inventory_content_digest, 100, &mut work).unwrap();
    assert_eq!(at_limit[0].minimum_stack_units, MAX_STOCK_TARGET);
    assert!(blockers.is_empty());
    rows[0].available_furniture = MAX_STOCK_TARGET;
    let (over_limit, blockers) = targets(&result.original, &rows, result.inventory_content_digest, 100, &mut work).unwrap();
    assert!(over_limit.is_empty());
    assert_eq!(blockers[0].reason, "stock_target_minimum_exceeded");
    rows[0].available_furniture = u64::MAX;
    assert_eq!(targets(&result.original, &rows, result.inventory_content_digest, 100, &mut work).unwrap_err().code,
        ErrorCode::BudgetExceeded);
}

fn exhaustive_maximum(edges: &[BTreeSet<u32>]) -> u32 {
    fn search(edges: &[BTreeSet<u32>], next: usize, used: &mut BTreeSet<u32>) -> u32 {
        if next == edges.len() { return used.len() as u32; }
        let mut best = search(edges, next + 1, used);
        for &item in &edges[next] {
            if used.insert(item) {
                best = best.max(search(edges, next + 1, used));
                used.remove(&item);
            }
        }
        best
    }
    search(edges, 0, &mut BTreeSet::new())
}

#[test]
fn every_small_disjoint_multikind_graph_matches_independent_cardinality_enumeration() {
    let observed = operations(vec![
        item(1, Kind::Bed, [1, 1, 0]), item(2, Kind::Bed, [2, 1, 0]),
        item(3, Kind::Chair, [3, 1, 0]), item(4, Kind::Chair, [4, 1, 0]),
    ]);
    let state = published(&observed, grid([4, 2, 1]));
    let requested = request(vec![
        slot("a", Kind::Bed, [1, 2, 0]), slot("b", Kind::Bed, [2, 2, 0]),
        slot("c", Kind::Chair, [3, 2, 0]), slot("d", Kind::Chair, [4, 2, 0]),
    ]);
    let baseline = supply(&state, &requested);
    for mask in 0..256_u32 {
        let edges: Vec<BTreeSet<u32>> = (0..4).map(|row| {
            (0..2).filter(|col| mask & (1 << (row * 2 + col)) != 0)
                .map(|col| 1 + row / 2 * 2 + col).collect()
        }).collect();
        let counts = edges.iter().map(|row| row.len() as u32).collect();
        let best = edges.iter().map(|row| row.iter().map(|&id| (0, id)).collect()).collect();
        let allocation = crate::furniture_allocation::finish(&requested, counts, best, &mut || Ok(())).unwrap();
        let mut report = baseline.original.clone();
        report.allocation = Some(allocation);
        // Preserve complete original item handles, independent of which Hall
        // component each graph uses. No fabricated executable request is made.
        for (index, source) in observed.items.iter().enumerate() {
            let identity = crate::live_operations::item_entity_id(source.native_id);
            let entity = &state.snapshot().unwrap().graph.entities[&identity];
            report.items.insert(source.native_id, ItemEvidence {
                candidate: Candidate {
                    native_id: source.native_id, kind: if index < 2 { Kind::Bed } else { Kind::Chair },
                    position: [index as u32 + 1, 1, 0], material_type: 0, material_index: 1, subtype: -1,
                },
                handle: crate::operations_analysis::AnalysisHandle {
                    entity_id: identity, generation: entity.generation, revision: entity.revision,
                },
            });
        }
        let mut check = || Ok(());
        let mut work = Work::new(MAX_WORK, 60_000, &mut check).unwrap();
        let rows = quantities(&report, &BTreeMap::from([(Kind::Bed, 2), (Kind::Chair, 2)]), &mut work).unwrap();
        let beds = exhaustive_maximum(&edges[..2]);
        let chairs = exhaustive_maximum(&edges[2..]);
        assert_eq!(rows[0].maximum_assignable, Some(beds), "mask={mask}");
        assert_eq!(rows[0].deficit, Some(2 - beds), "mask={mask}");
        assert_eq!(rows[1].maximum_assignable, Some(chairs), "mask={mask}");
        assert_eq!(rows[1].deficit, Some(2 - chairs), "mask={mask}");
        assert_eq!(rows[2].deficit, Some(0));
    }
}
