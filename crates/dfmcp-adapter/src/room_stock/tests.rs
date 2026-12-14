use super::*;
use crate::furniture_allocation::Slot;
use crate::furniture_handoff::FurnitureRequest;
use crate::live_jobs::{LiveJob, LiveJobObservation};
use crate::live_map::LiveMapObservation;
use crate::live_operations::{LiveItem, LiveOperationsState, OperationsProfile};
use crate::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use crate::room_intent::TerrainRequirements;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, GameTick, MapCoord, RequestId, SessionId, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Region};

const FOLDER: &str = "room-stock-tests";
fn item(id: u32, kind: Kind, position: [i32; 3]) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 1,
        type_key: kind.native_key().into(),
        subtype: -1,
        material_type: 0,
        material_index: 1,
        stack_size: 1,
        raw_position: MapCoord::new(position[0], position[1], position[2]),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}
fn observation(items: Vec<LiveItem>) -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "df-test".into(),
            dfhack_version: "dfhack-test".into(),
            year: 250,
            year_tick: 100,
            paused: true,
            site_id: 2,
            world_folder: FOLDER.into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: items.iter().map(|i| i.native_id).max().unwrap_or(0) + 1,
        buildings: Vec::new(),
        items,
        attachments: Vec::new(),
    }
}
fn published(value: LiveOperationsObservation) -> LiveOperationsState {
    let mut state = LiveOperationsState::with_profile(OperationsProfile::PagedV1_4);
    state.publish(value).unwrap();
    state
}
fn context<S: OperationsStateView + ?Sized>(state: &S) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(37),
        request_id: RequestId::new(1),
        anchor: state.operations_snapshot().unwrap().anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_entities: 4096,
            max_bytes: 64 * 1024 * 1024,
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
fn slot(name: &str, kind: Kind, x: u32) -> Slot {
    Slot {
        name: name.into(),
        kind,
        target: [x, 10, 2],
        after: Vec::new(),
        material: None,
        subtype: None,
        max_distance: allocation::MAX_DISTANCE,
    }
}
fn room(slots: Vec<Slot>, excluded_items: Vec<u32>) -> RoomIntent {
    let mut floors: Vec<_> = slots.iter().map(|s| s.target).collect();
    floors.push([1, 1, 2]);
    RoomIntent::with_entrance(
        FurnitureRequest::new(
            FOLDER.into(),
            2,
            Request {
                slots,
                excluded_items,
            },
        )
        .unwrap(),
        TerrainRequirements::new(
            Region {
                origin: [0, 0, 2],
                size: [64, 64, 1],
            },
            floors,
            vec![[0, 0, 2]],
        )
        .unwrap(),
        [1, 1, 2],
    )
    .unwrap()
}
fn assess(state: &impl OperationsStateView, original: &RoomIntent) -> Report {
    assess_with_check(state, &context(state), original, MAX_WORK, &mut || Ok(())).unwrap()
}
fn job(key: &str) -> LiveJob {
    LiveJob {
        native_id: 1,
        job_type: 1,
        type_key: key.into(),
        reaction: String::new(),
        suspended: true,
        repeating: true,
        position: MapCoord::new(2, 2, 2),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 0,
        required_item_filter_count: 0,
    }
}

#[test]
fn complete_multikind_deficits_retain_original_dependencies_and_identity() {
    let mut chair = slot("chair", Kind::Chair, 12);
    chair.after = vec!["bed_a".into()];
    let original = room(
        vec![
            slot("bed_a", Kind::Bed, 10),
            slot("bed_b", Kind::Bed, 11),
            chair,
            slot("table", Kind::Table, 13),
        ],
        vec![],
    );
    let before = original.clone();
    let state = published(observation(vec![item(1, Kind::Bed, [9, 10, 2])]));
    let report = assess(&state, &original);
    assert_eq!(report.status(), "stock_proposed");
    assert!(report.proposal_available());
    assert_eq!(
        report
            .rows
            .iter()
            .map(|r| (
                r.kind,
                r.required_slots,
                r.maximum_assignable,
                r.additional_needed
            ))
            .collect::<Vec<_>>(),
        vec![
            (Kind::Bed, 2, 1, 1),
            (Kind::Chair, 1, 0, 1),
            (Kind::Table, 1, 0, 1)
        ]
    );
    assert_eq!(
        report
            .targets
            .iter()
            .map(|t| (t.recipe(), t.minimum_stack_units))
            .collect::<Vec<_>>(),
        vec![("wooden_bed", 2), ("wooden_chair", 1), ("wooden_table", 1)]
    );
    assert!(report.targets.iter().all(|t| t.max_order_amount == 100));
    assert_eq!(original, before);
    assert_eq!(report.room_intent_digest, original.digest());
    assert_eq!(
        report.furniture_request_digest,
        original.furniture().digest()
    );
}

#[test]
fn target_offsets_full_native_baseline_before_exclusions_distance_and_level() {
    let mut first = slot("first", Kind::Bed, 10);
    first.max_distance = 2;
    let mut second = slot("second", Kind::Bed, 11);
    second.max_distance = 2;
    let mut forbidden = item(5, Kind::Bed, [10, 10, 2]);
    forbidden.flags |= 1;
    let state = published(observation(vec![
        item(1, Kind::Bed, [10, 10, 2]),
        item(2, Kind::Bed, [10, 10, 2]),
        item(3, Kind::Bed, [60, 60, 2]),
        item(4, Kind::Bed, [10, 10, 3]),
        forbidden,
    ]));
    let report = assess(&state, &room(vec![first, second], vec![2]));
    assert_eq!(report.rows[0].available_units, 4);
    assert_eq!(report.rows[0].maximum_assignable, 1);
    assert_eq!(report.rows[0].additional_needed, 1);
    assert_eq!(report.targets[0].minimum_stack_units, 5);
}

#[test]
fn shared_candidate_cannot_fill_two_slots_even_if_both_are_individually_compatible() {
    let original = room(
        vec![slot("first", Kind::Bed, 10), slot("second", Kind::Bed, 11)],
        vec![],
    );
    let state = published(observation(vec![item(1, Kind::Bed, [10, 10, 2])]));
    let report = assess(&state, &original);
    assert_eq!(report.rows[0].maximum_assignable, 1);
    assert_eq!(report.rows[0].additional_needed, 1);
}

#[test]
fn exact_matching_preserves_scarce_material_and_only_deficient_constraints_block() {
    let generic = slot("a_generic", Kind::Bed, 10);
    let mut specific = slot("z_specific", Kind::Bed, 11);
    specific.material = Some((0, 1));
    let original = room(
        vec![generic, specific, slot("chair", Kind::Chair, 12)],
        vec![],
    );
    let mut alternative = item(2, Kind::Bed, [10, 10, 2]);
    alternative.material_index = 2;
    let report = assess(
        &published(observation(vec![
            item(1, Kind::Bed, [10, 10, 2]),
            alternative,
        ])),
        &original,
    );
    assert_eq!(report.rows[0].maximum_assignable, 2);
    assert!(report.rows[0].constrained);
    assert!(report.blockers.is_empty());
    assert_eq!(report.targets.len(), 1);
    assert_eq!(report.targets[0].kind, Kind::Chair);
    let blocked = assess(
        &published(observation(vec![item(1, Kind::Bed, [10, 10, 2])])),
        &original,
    );
    assert_eq!(blocked.status(), "blocked");
    assert_eq!(blocked.rows[0].additional_needed, 1);
    assert_eq!(blocked.rows[1].additional_needed, 1);
    assert_eq!(
        blocked.blockers,
        vec![Blocker::ConstrainedDeficit(Kind::Bed)]
    );
    assert!(blocked.targets.is_empty());
}

#[test]
fn subtype_deficit_never_suggests_unqualified_production() {
    let mut specific = slot("specific", Kind::Table, 10);
    specific.subtype = Some(7);
    let report = assess(
        &published(observation(vec![item(1, Kind::Table, [10, 10, 2])])),
        &room(vec![specific], vec![]),
    );
    assert_eq!(report.rows[0].available_units, 1);
    assert_eq!(report.rows[0].additional_needed, 1);
    assert_eq!(
        report.blockers,
        vec![Blocker::ConstrainedDeficit(Kind::Table)]
    );
    assert!(report.targets.is_empty());
}

#[test]
fn satisfied_inventory_emits_no_production_and_no_room_completion_claim() {
    let state = published(observation(vec![item(1, Kind::Bed, [10, 10, 2])]));
    let report = assess(&state, &room(vec![slot("bed", Kind::Bed, 10)], vec![]));
    assert_eq!(report.status(), "available_at_sample");
    assert!(!report.proposal_available());
    assert_eq!(report.rows[0].additional_needed, 0);
    assert!(report.blockers.is_empty());
}

#[test]
fn paused_and_competing_job_guards_keep_full_shortage_diagnostics() {
    let original = room(
        vec![slot("bed", Kind::Bed, 10), slot("chair", Kind::Chair, 11)],
        vec![],
    );
    for (key, blocker) in [
        ("ConstructBed", Blocker::MatchingProduction(Kind::Bed)),
        ("CustomReaction", Blocker::UnknownOutputProduction),
    ] {
        let mut value = observation(vec![]);
        value.jobs.jobs.push(job(key));
        let report = assess(&published(value), &original);
        assert_eq!(report.blockers, vec![blocker]);
        assert_eq!(report.rows.len(), 2);
        assert!(report.rows.iter().all(|row| row.additional_needed == 1));
        assert!(report.targets.is_empty());
    }
    let mut value = observation(vec![]);
    value.jobs.paused = false;
    let report = assess(&published(value), &original);
    assert_eq!(report.blockers, vec![Blocker::SourceUnpaused]);
    assert!(report.targets.is_empty());
}

#[test]
fn named_reactions_block_but_unrelated_jobs_do_not() {
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    let mut value = observation(vec![]);
    value.jobs.jobs.push(job("ConstructChair"));
    assert!(assess(&published(value.clone()), &original).proposal_available());
    value.jobs.jobs[0].reaction = "UNKNOWN_OUTPUT".into();
    assert_eq!(
        assess(&published(value), &original).blockers,
        vec![Blocker::UnknownOutputProduction]
    );
}

fn spatial(operations: &LiveOperationsObservation, dimensions: [u32; 3]) -> LiveSpatialState {
    let jobs = &operations.jobs;
    let terrain = LiveMapObservation {
        bridge_generation: jobs.bridge_generation,
        df_version: jobs.df_version.clone(),
        dfhack_version: jobs.dfhack_version.clone(),
        year: jobs.year,
        year_tick: jobs.year_tick,
        paused: jobs.paused,
        site_id: 2,
        world_folder: jobs.world_folder.clone(),
        map_dimensions: dimensions,
        map: MapRegion {
            region: Region {
                origin: [0, 0, 0],
                size: [1, 1, 1],
            },
            cells: vec![Cell::Hidden],
        },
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
    let spatial = LiveSpatialObservation::decode_payload(
        &bytes,
        jobs.bridge_generation,
        jobs.df_version.clone(),
        jobs.dfhack_version.clone(),
    )
    .unwrap();
    let mut state = LiveSpatialState::default();
    state.publish(spatial).unwrap();
    state
}

#[test]
fn enclosing_spatial_identity_is_separate_from_exact_native_inventory_pin() {
    let raw = observation(vec![item(1, Kind::Bed, [10, 10, 2])]);
    let original = room(
        vec![slot("first", Kind::Bed, 10), slot("second", Kind::Bed, 11)],
        vec![],
    );
    let first = spatial(&raw, [64, 64, 4]);
    let second = spatial(&raw, [80, 80, 4]);
    let a = assess(&first, &original);
    let b = assess(&second, &original);
    // Neither source captures the room terrain; inventory analysis still works.
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.targets, b.targets);
    assert_eq!(a.inventory_source_digest, raw.source_digest().unwrap());
    assert_eq!(a.inventory_source_digest, b.inventory_source_digest);
    assert_ne!(a.source_digest, b.source_digest);
    assert_eq!(a.source_digest, first.operations_source_digest().unwrap());
    assert_eq!(b.source_digest, second.operations_source_digest().unwrap());
    assert_ne!(a.analysis_digest, b.analysis_digest);
    assert_ne!(a.inventory_source_digest, a.source_digest);
}

#[test]
fn analysis_digest_commits_complete_original_and_bounds() {
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    let state = published(observation(vec![]));
    let report = assess(&state, &original);
    assert_eq!(report, assess(&state, &original));
    let changed = RoomIntent::new(
        original.furniture().clone(),
        TerrainRequirements::new(
            original.terrain().region(),
            original.terrain().floors().to_vec(),
            vec![[0, 1, 2]],
        )
        .unwrap(),
    )
    .unwrap();
    let other = assess(&state, &changed);
    assert_eq!(report.rows, other.rows);
    assert_ne!(report.analysis_digest, other.analysis_digest);
    let bounded = assess_with_check(
        &state,
        &context(&state),
        &original,
        MAX_WORK - 1,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(report.rows, bounded.rows);
    assert_ne!(report.analysis_digest, bounded.analysis_digest);
}

#[test]
fn authority_and_cancellation_are_required_before_source_work() {
    let state = published(observation(vec![]));
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    for mode in 0..5 {
        let mut ctx = context(&state);
        match mode {
            0 => ctx.grants.clear(),
            1 => ctx.grants[0].capability = Capability::Plan,
            2 => {
                ctx.grants[0].scope.entity_ids.insert(EntityId::new(1));
            }
            3 => ctx.grants[0].remaining_uses = Some(1),
            _ => ctx.grants[0].expires_at_tick = Some(GameTick(1)),
        }
        let mut calls = 0;
        let result = assess_with_check(&state, &ctx, &original, MAX_WORK, &mut || {
            calls += 1;
            Ok(())
        });
        assert_eq!(result.unwrap_err().code, ErrorCode::CapabilityDenied);
        assert_eq!(calls, 0);
    }
    let mut ctx = context(&state);
    ctx.cancellation_requested = true;
    let error = assess_with_check(&state, &ctx, &original, MAX_WORK, &mut || Ok(())).unwrap_err();
    assert_eq!(error.code, ErrorCode::CancellationRequested);
}

#[test]
fn stale_anchor_and_other_original_fortress_are_rejected() {
    let state = published(observation(vec![]));
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    let mut ctx = context(&state);
    ctx.anchor.cursor.sequence += 1;
    assert_eq!(
        assess_with_check(&state, &ctx, &original, MAX_WORK, &mut || Ok(()))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    let wrong = RoomIntent::new(
        FurnitureRequest::new(
            "other-fortress".into(),
            2,
            original.furniture().request().clone(),
        )
        .unwrap(),
        original.terrain().clone(),
    )
    .unwrap();
    assert_eq!(
        assess_with_check(&state, &context(&state), &wrong, MAX_WORK, &mut || Ok(()))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
}

#[test]
fn complete_source_and_scratch_are_admitted_before_hashing() {
    let state = published(observation(
        (1..=24)
            .map(|i| item(i, Kind::Table, [10, 10, 2]))
            .collect(),
    ));
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    for mode in 0..3 {
        let mut ctx = context(&state);
        match mode {
            0 => ctx.budget.max_entities = 1,
            1 => ctx.budget.max_bytes = 1,
            _ => ctx.budget.max_bytes = 65_535,
        }
        assert_eq!(
            assess_with_check(&state, &ctx, &original, MAX_WORK, &mut || Ok(()))
                .unwrap_err()
                .code,
            ErrorCode::BudgetExceeded
        );
    }
    let full = assess(&state, &original);
    assert_eq!(
        assess_with_check(
            &state,
            &context(&state),
            &original,
            full.work_units - 1,
            &mut || Ok(())
        )
        .unwrap_err()
        .code,
        ErrorCode::BudgetExceeded
    );
    let exact = assess_with_check(
        &state,
        &context(&state),
        &original,
        full.work_units,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(exact.work_units, full.work_units);
    assert_eq!(exact.rows, full.rows);
}

#[test]
fn cooperative_owner_can_revoke_during_scan_and_final_return() {
    let state = published(observation(
        (1..=64).map(|i| item(i, Kind::Bed, [10, 10, 2])).collect(),
    ));
    let original = room(vec![slot("bed", Kind::Bed, 10)], vec![]);
    let mut calls = 0;
    assess_with_check(&state, &context(&state), &original, MAX_WORK, &mut || {
        calls += 1;
        Ok(())
    })
    .unwrap();
    assert!(calls > 10);
    for fail_at in [1, 5, calls - 1, calls] {
        let mut count = 0;
        let error = assess_with_check(&state, &context(&state), &original, MAX_WORK, &mut || {
            count += 1;
            if count == fail_at {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "owner stopped room analysis",
                ))
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error.code, ErrorCode::CancellationRequested);
        assert_eq!(count, fail_at);
    }
}

#[test]
fn native_size_admission_matches_encoded_payload_with_all_reference_shapes() {
    let mut value = observation(vec![
        item(1, Kind::Bed, [10, 10, 2]),
        item(2, Kind::Table, [10, 10, 2]),
    ]);
    value.items[0].container_native_id = Some(2);
    let mut producer = job("ConstructBed");
    producer.worker_native_id = Some(4);
    value.jobs.jobs.push(producer);
    let state = published(value.clone());
    let ctx = context(&state);
    let mut check = || Ok(());
    let mut work = Work {
        context: &ctx,
        check: &mut check,
        started: Instant::now(),
        used: 0,
        maximum: MAX_WORK,
    };
    let estimated = inventory_bytes(&value, &mut work).unwrap();
    assert_eq!(
        estimated,
        value.encode_payload().unwrap().len() as u64
            + value.jobs.df_version.len() as u64
            + value.jobs.dfhack_version.len() as u64
            + 128
    );
}

#[test]
fn containing_furniture_and_attached_or_non_singleton_items_do_not_inflate_stock() {
    let mut nested = item(1, Kind::Bed, [10, 10, 2]);
    nested.container_native_id = Some(2);
    let holder = item(2, Kind::Bed, [10, 10, 2]);
    let mut stack = item(3, Kind::Bed, [10, 10, 2]);
    stack.stack_size = 2;
    let attached = item(4, Kind::Bed, [10, 10, 2]);
    let mut value = observation(vec![nested, holder, stack, attached]);
    let mut hauling = job("StoreItemInStockpile");
    hauling.attached_item_count = 1;
    value.jobs.jobs.push(hauling);
    value
        .attachments
        .push(crate::live_operations::JobItemAttachment {
            job_native_id: 1,
            item_native_id: 4,
            role: 0,
            filter_index: -1,
        });
    let state = published(value);
    let report = assess(&state, &room(vec![slot("bed", Kind::Bed, 10)], vec![]));
    assert_eq!(report.rows[0].available_units, 0);
    assert_eq!(report.targets[0].minimum_stack_units, 1);
}
