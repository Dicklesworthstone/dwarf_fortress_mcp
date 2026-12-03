//! Availability stock targets share the real allocation policy and retain
//! original source, semantics and temporal custody across fresh samples.
use crate::furniture_allocation::{Kind, Request, Slot};
use crate::live_jobs::{LiveJob, LiveJobObservation};
use crate::live_operations::{
    JobItemAttachment, LiveBuilding, LiveItem, LiveOperationsObservation, LiveOperationsState,
};
use crate::semantic_work_orders::{
    AVAILABLE_FURNITURE_DERIVATION, AVAILABLE_FURNITURE_QUANTITY_FIELD,
    InventoryBaselineProjection, InventoryQuantityPolicy, ObservedInventoryGoal,
    ObservedInventoryIncreaseObjective, StockTargetAssessment, StockTargetWatch, StockTargetsWatch,
};
use crate::work_orders::WorkOrderRecipe;
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, Digest32, ErrorCode, GameTick, IntentId,
    MapCoord, ObservationCursor, OperationContext, RequestId, Result, RiskTier, SessionId, StepId,
    WorkBudget,
};
use dfmcp_intent::{Action, ObligationSpec, PlanStep, PreparedPlan, derive_step_idempotency_key};
use dfmcp_world::{
    CompareOp, EntityKind, EvidenceCoverage, EvidencePolicy, EvidenceSource, Predicate,
    PredicateTruth, Value, WorldGraph, WorldSnapshot,
};
use std::collections::BTreeSet;

const AVAILABLE: InventoryQuantityPolicy = InventoryQuantityPolicy::AvailableFurniture;
const LEGACY: InventoryQuantityPolicy = InventoryQuantityPolicy::AllObservedTypeStackUnits;

fn raw(rows: &[(u32, &str, u32)]) -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 601,
            df_version: "0.51.11".into(),
            dfhack_version: "0.51.11-r1".into(),
            year: 0,
            year_tick: 120,
            paused: true,
            site_id: 4,
            world_folder: "region1".into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 200,
        next_item_id: 300,
        buildings: Vec::new(),
        items: rows
            .iter()
            .map(|(native_id, kind, stack_size)| LiveItem {
                native_id: *native_id,
                item_type: 5,
                type_key: (*kind).into(),
                subtype: -1,
                material_type: 420,
                material_index: 0,
                stack_size: *stack_size,
                raw_position: MapCoord::new(1, 1, 1),
                flags: 64,
                container_native_id: None,
                holder_building_native_id: None,
            })
            .collect(),
        attachments: Vec::new(),
    }
}

fn context(raw: &LiveOperationsObservation, sequence: u64) -> Result<OperationContext> {
    let snapshot = WorldSnapshot::new(
        raw.jobs.fortress_id()?,
        raw.jobs.tick(),
        ObservationCursor { epoch: 2, sequence },
        true,
        WorldGraph::default(),
    );
    Ok(OperationContext {
        session_id: SessionId::new(1),
        request_id: RequestId::new(1),
        anchor: snapshot.anchor(),
        budget: WorkBudget {
            max_wall_millis: 10_000,
            max_bytes: 256 * 1024 * 1024,
            max_output_tokens: 65_536,
            max_entities: 4096,
            max_actions: 1,
            max_game_ticks: 0,
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                scope: CapabilityScope {
                    fortress_id: Some(snapshot.fortress_id),
                    ..CapabilityScope::default()
                },
                max_risk: RiskTier::ReadOnly,
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    })
}

fn projection(
    raw: LiveOperationsObservation,
    quantity_policy: InventoryQuantityPolicy,
    sequence: u64,
) -> Result<(InventoryBaselineProjection, OperationContext)> {
    let context = context(&raw, sequence)?;
    let projection = InventoryBaselineProjection::new_with_quantity_policy(
        context.anchor,
        raw,
        quantity_policy,
        &context,
    )?;
    Ok((projection, context))
}

fn accepted(projection: &InventoryBaselineProjection) -> EvidencePolicy {
    let mut policy = EvidencePolicy::at(projection.snapshot().anchor());
    policy.paused = true;
    policy
        .entity_kinds
        .insert(EntityKind::Item, EvidenceCoverage::Complete);
    policy.sources = projection.observed_sources();
    policy.sources.extend(projection.certified_sources());
    policy
}

fn assess(
    projection: &InventoryBaselineProjection,
    context: &OperationContext,
    recipe: WorkOrderRecipe,
    target: u64,
) -> Result<StockTargetAssessment> {
    projection.stock_target(recipe, target, 100, accepted(projection), context)
}

fn job() -> LiveJob {
    LiveJob {
        native_id: 7,
        job_type: 13,
        type_key: "StoreItemInStockpile".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(1, 1, 1),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 1,
        required_item_filter_count: 0,
    }
}

fn building() -> LiveBuilding {
    LiveBuilding {
        native_id: 10,
        building_type: 1,
        type_key: "Workshop".into(),
        x1: 1,
        y1: 1,
        x2: 3,
        y2: 3,
        z: 1,
        build_stage: 3,
        max_build_stage: 3,
    }
}

fn allocation_candidates(raw: LiveOperationsObservation) -> Result<usize> {
    let mut state = LiveOperationsState::default();
    state.publish(raw.clone())?;
    let mut c = context(&raw, 7)?;
    c.anchor = state.snapshot().unwrap().anchor();
    let request = Request {
        slots: vec![Slot {
            name: "bed".into(),
            kind: Kind::Bed,
            target: [1, 1, 1],
            after: Vec::new(),
            material: None,
            subtype: None,
            max_distance: 65_532,
        }],
        excluded_items: Vec::new(),
    };
    Ok(crate::furniture_supply::plan(
        &state,
        &c,
        "region1",
        4,
        &request,
        crate::furniture_supply::MAX_WORK,
    )?
    .candidate_count)
}

#[test]
fn available_stock_exactly_matches_allocation_eligibility_and_counts_singletons() -> Result<()> {
    for case in 0..22 {
        let mut capture = raw(&[(1, "BED", 1), (2, "WOOD", 1)]);
        match case {
            0 => {}
            1 => capture.items[0].flags = 0,
            2..=9 => capture.items[0].flags |= [1, 2, 4, 8, 16, 32, 128, 256][case - 2],
            10 => capture.items[0].container_native_id = Some(2),
            11 => {
                capture.items[1].container_native_id = Some(1);
            }
            12 => {
                capture.buildings.push(building());
                capture.items[0].holder_building_native_id = Some(10);
            }
            13 => {
                capture.jobs.jobs.push(job());
                capture.attachments.push(JobItemAttachment {
                    job_native_id: 7,
                    item_native_id: 1,
                    role: 0,
                    filter_index: -1,
                });
            }
            14 => capture.items[0].stack_size = 0,
            15 => capture.items[0].stack_size = 2,
            16 => capture.items[0].material_type = -1,
            17 => capture.items[0].raw_position.x = -1,
            18 => capture.items[0].raw_position.y = 32_768,
            19 => capture.items[0].raw_position.z = -1,
            20 => capture.items[0].type_key = "DOOR".into(),
            _ => capture.items[0].type_key = "THRONE".into(),
        }
        let candidates = allocation_candidates(capture.clone())?;
        let (p, c) = projection(capture, AVAILABLE, 7)?;
        let assessment = assess(&p, &c, WorkOrderRecipe::WoodenBed, 2)?;
        assert_eq!(
            assessment.baseline_stack_units(),
            u64::from(case == 0),
            "case {case}"
        );
        assert_eq!(
            assessment.baseline_stack_units() as usize,
            candidates,
            "case {case}"
        );
        assert_eq!(assessment.amount(), Some(if case == 0 { 1 } else { 2 }));
        assert_eq!(assessment.quantity_policy(), AVAILABLE);
    }
    Ok(())
}

#[test]
fn available_policy_is_generic_material_supply_not_slot_fit_or_production_attribution() -> Result<()>
{
    let mut capture = raw(&[(1, "BED", 1), (2, "CHAIR", 1), (3, "TABLE", 1)]);
    capture.items[0].material_type = 0;
    capture.items[0].material_index = 99;
    capture.items[1].subtype = 7;
    capture.items[2].raw_position = MapCoord::new(32_767, 32_767, 32_767);
    let (p, c) = projection(capture, AVAILABLE, 7)?;
    for recipe in [
        WorkOrderRecipe::WoodenBed,
        WorkOrderRecipe::WoodenChair,
        WorkOrderRecipe::WoodenTable,
    ] {
        assert_eq!(assess(&p, &c, recipe, 1)?.amount(), None);
    }
    assert!(assess(&p, &c, WorkOrderRecipe::WoodenDoor, 1).is_err());
    assert!(p.increase("DOOR", 1, accepted(&p), &c).is_err());
    Ok(())
}

#[test]
fn unavailable_stacks_cannot_satisfy_available_target_and_legacy_counts_remain_unchanged()
-> Result<()> {
    let mut capture = raw(&[(1, "BED", 1), (2, "BED", 99), (3, "BED", 1)]);
    capture.items[0].flags |= 1;
    capture.items[2].flags |= 256;
    let (old, old_c) = projection(capture.clone(), LEGACY, 7)?;
    let (new, new_c) = projection(capture, AVAILABLE, 7)?;
    assert_eq!(
        assess(&old, &old_c, WorkOrderRecipe::WoodenBed, 3)?.baseline_stack_units(),
        101
    );
    let assessment = assess(&new, &new_c, WorkOrderRecipe::WoodenBed, 3)?;
    assert_eq!(assessment.baseline_stack_units(), 0);
    assert_eq!(assessment.amount(), Some(3));
    let objective = assessment.objective().unwrap();
    assert_eq!(objective.quantity_policy(), AVAILABLE);
    assert!(
        matches!(objective.predicate(), Predicate::EntityQuantityIncrease {
        quantity_field: Some(field), baseline: 0, increase: 3, ..
    } if field == AVAILABLE_FURNITURE_QUANTITY_FIELD)
    );
    Ok(())
}

#[test]
fn availability_requires_exact_certified_source_even_for_an_empty_complete_census() -> Result<()> {
    for rows in [vec![], vec![(1, "BED", 1)]] {
        let (p, c) = projection(raw(&rows), AVAILABLE, 7)?;
        assert_eq!(
            p.certified_sources(),
            BTreeSet::from([EvidenceSource::CertifiedDerived {
                derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
                source_digest: p.source_digest(),
            }])
        );
        for case in 0..4 {
            let mut policy = accepted(&p);
            policy
                .sources
                .retain(|source| !matches!(source, EvidenceSource::CertifiedDerived { .. }));
            match case {
                0 => {}
                1 => {
                    policy.sources.insert(EvidenceSource::Observed {
                        field: AVAILABLE_FURNITURE_DERIVATION.into(),
                        source_digest: p.source_digest(),
                    });
                }
                2 => {
                    policy.sources.insert(EvidenceSource::CertifiedDerived {
                        derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
                        source_digest: Digest32::of_bytes(b"old census"),
                    });
                }
                _ => {
                    policy.sources.insert(EvidenceSource::CertifiedDerived {
                        derivation: "other policy".into(),
                        source_digest: p.source_digest(),
                    });
                }
            }
            assert!(
                p.stock_target(WorkOrderRecipe::WoodenBed, 2, 100, policy.clone(), &c)
                    .is_err()
            );
            assert!(p.increase("BED", 1, policy, &c).is_err());
        }
        assert_eq!(
            assess(&p, &c, WorkOrderRecipe::WoodenBed, 2)?.baseline_stack_units(),
            rows.len() as u64
        );
    }
    Ok(())
}

#[test]
fn available_quantity_keeps_incomplete_and_unqualified_item_domains_unknown() -> Result<()> {
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    for case in 0..3 {
        let mut policy = accepted(&p);
        match case {
            0 => policy.entity_kinds.clear(),
            1 => {
                policy
                    .entity_kinds
                    .insert(EntityKind::Item, EvidenceCoverage::Observed);
            }
            _ => policy.sources.retain(|source| {
                !matches!(source, EvidenceSource::Observed { field, .. }
                if field == "operations/1.3.item.type_key")
            }),
        }
        assert_eq!(
            p.evidence(policy.clone())?.entity_quantity_total(
                &EntityKind::Item,
                "type_key",
                &Value::Text("BED".into()),
                Some(AVAILABLE_FURNITURE_QUANTITY_FIELD),
            )?,
            None
        );
        assert!(
            p.stock_target(WorkOrderRecipe::WoodenBed, 2, 100, policy, &c)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn legacy_snapshot_sources_and_exact_v1_assessment_bytes_do_not_change() -> Result<()> {
    let capture = raw(&[(1, "BED", 1), (2, "BED", 2)]);
    let c = context(&capture, 7)?;
    let mut state = LiveOperationsState::default();
    state.publish(capture.clone())?;
    let p = InventoryBaselineProjection::new(c.anchor, capture.clone(), &c)?;
    let (explicit, _) = projection(capture.clone(), LEGACY, 7)?;
    assert_eq!(p.snapshot(), state.snapshot().unwrap());
    assert_eq!(p.snapshot(), explicit.snapshot());
    // Independently generated from git HEAD ad5db13 before these edits.
    assert_eq!(
        p.snapshot().state_hash.to_hex(),
        "b5b0b5e33e8f0e54f8546fb942913c5f8e10e60d0918094e2a6b1b2151262e13"
    );
    assert!(p.certified_sources().is_empty());
    assert!(p.snapshot().graph.entities.values().all(|entity| {
        !entity
            .fields
            .contains_key(AVAILABLE_FURNITURE_QUANTITY_FIELD)
    }));
    let assessment = assess(&p, &c, WorkOrderRecipe::WoodenBed, 3)?;
    let mut expected = b"dfmcp-native-stock-target-assessment-v1\0".to_vec();
    expected.push(WorkOrderRecipe::WoodenBed as u8);
    expected.extend_from_slice(&3_u64.to_be_bytes());
    expected.extend_from_slice(&100_u32.to_be_bytes());
    expected.extend_from_slice(&3_u64.to_be_bytes());
    expected.extend_from_slice(&0_u64.to_be_bytes());
    for value in [
        c.anchor.fortress_id.get(),
        c.anchor.cursor.epoch,
        c.anchor.cursor.sequence,
        c.anchor.tick.get(),
    ] {
        expected.extend_from_slice(&value.to_be_bytes());
    }
    expected.extend_from_slice(c.anchor.state_hash.as_bytes());
    expected.extend_from_slice(capture.source_digest()?.as_bytes());
    for value in [601_u64, 100, 200, 300] {
        expected.extend_from_slice(&value.to_be_bytes());
    }
    expected.extend_from_slice(&2_u32.to_be_bytes());
    assert_eq!(assessment.canonical_bytes(), expected);
    assert_eq!(assessment.witness(), Digest32::of_bytes(&expected));
    assert_eq!(
        assessment.witness().to_hex(),
        "24b2fc370c959bb461c27e489bd2aa3f242f21a08f4e1cc74252d6fc57275517"
    );
    let watch = StockTargetWatch::new(assessment, GameTick(220), 10, 2, &c)?;
    let checkpoint = watch.checkpoint_bytes();
    assert_eq!(
        Digest32::of_bytes(&checkpoint).to_hex(),
        "17140edd7c0d5d4fea3984c556214ac9e5209af8003aebf3e2d9f19e4cd629ac"
    );
    let recovered = StockTargetWatch::recover(&checkpoint, &c)?;
    assert_eq!(recovered.checkpoint_bytes(), checkpoint);
    assert_eq!(
        StockTargetWatch::checkpoint_terms(&checkpoint)?.quantity_policy(),
        LEGACY
    );
    Ok(())
}

#[test]
fn available_derivation_preserves_item_identity_but_changes_only_explicit_projection() -> Result<()>
{
    let capture = raw(&[(1, "BED", 1)]);
    let (old, old_c) = projection(capture.clone(), LEGACY, 7)?;
    let (new, new_c) = projection(capture, AVAILABLE, 7)?;
    assert_eq!(old.source_digest(), new.source_digest());
    assert_eq!(old.original_anchor(), new.original_anchor());
    assert_ne!(old.snapshot().anchor(), new.snapshot().anchor());
    for (id, entity) in &old.snapshot().graph.entities {
        let derived = &new.snapshot().graph.entities[id];
        assert_eq!(
            (entity.generation, entity.revision),
            (derived.generation, derived.revision)
        );
        for (name, fact) in &entity.fields {
            assert_eq!(derived.fields.get(name), Some(fact));
        }
    }
    let old_a = assess(&old, &old_c, WorkOrderRecipe::WoodenBed, 1)?;
    let new_a = assess(&new, &new_c, WorkOrderRecipe::WoodenBed, 1)?;
    assert_ne!(old_a.witness(), new_a.witness());
    assert!(
        new_a
            .canonical_bytes()
            .starts_with(b"dfmcp-native-stock-target-assessment-v2\0\x01")
    );
    let mut bad = accepted(&old);
    bad.sources.extend(new.certified_sources());
    assert!(old.evidence(bad).is_err());
    assert!(new_a.revalidate(&old, accepted(&old), &old_c).is_err());
    assert!(old_a.revalidate(&new, accepted(&new), &new_c).is_err());
    new_a.revalidate(&new, accepted(&new), &new_c)?;
    Ok(())
}

#[test]
fn available_assessment_binds_whole_source_even_when_count_and_selected_item_are_unchanged()
-> Result<()> {
    let initial = raw(&[(1, "BED", 1), (2, "WOOD", 1)]);
    let (p, c) = projection(initial.clone(), AVAILABLE, 7)?;
    let original = assess(&p, &c, WorkOrderRecipe::WoodenBed, 2)?;
    for case in 0..6 {
        let mut changed = initial.clone();
        match case {
            0 => changed.jobs.bridge_generation += 1,
            1 => changed.jobs.dfhack_version.push_str("-changed"),
            2 => changed.items[1].flags |= 1,
            3 => changed.items[1].material_index += 1,
            4 => changed.next_item_id += 1,
            _ => changed.items[1].container_native_id = Some(1),
        }
        let (fresh, current) = projection(changed, AVAILABLE, 7)?;
        let assessment = assess(&fresh, &current, WorkOrderRecipe::WoodenBed, 2)?;
        assert_ne!(assessment.source_digest(), original.source_digest());
        assert_ne!(assessment.witness(), original.witness());
        assert!(
            original
                .revalidate(&fresh, accepted(&fresh), &current)
                .is_err()
        );
        if case != 5 {
            assert_eq!(assessment.baseline_stack_units(), 1);
        } else {
            assert_eq!(assessment.baseline_stack_units(), 0);
        }
    }
    Ok(())
}

#[test]
fn available_projection_rejects_incomplete_relations_and_original_authority_failures() -> Result<()>
{
    for case in 0..6 {
        let mut capture = raw(&[(1, "BED", 1)]);
        let mut c = context(&capture, 7)?;
        match case {
            0 => capture.items[0].container_native_id = Some(99),
            1 => capture.items[0].holder_building_native_id = Some(99),
            2 => capture.attachments.push(JobItemAttachment {
                job_native_id: 7,
                item_native_id: 1,
                role: 0,
                filter_index: -1,
            }),
            3 => c.cancellation_requested = true,
            4 => c
                .grants
                .retain(|grant| grant.capability != Capability::Observe),
            _ => c.budget.max_bytes = 1,
        }
        assert!(
            InventoryBaselineProjection::new_with_quantity_policy(c.anchor, capture, AVAILABLE, &c)
                .is_err(),
            "case {case}"
        );
    }
    Ok(())
}

fn plan(c: &OperationContext, terminal: Predicate) -> PreparedPlan {
    let intent = IntentId::new(71);
    let action = Action::CreateWorkOrder {
        name: "finite bed stock".into(),
        job_token: "CONSTRUCT_BED".into(),
        amount: 1,
        conditions: Vec::new(),
    };
    let step = PlanStep {
        id: StepId::ZERO,
        preconditions: vec![Predicate::Paused(true)],
        postconditions: vec![terminal.clone()],
        compensation: None,
        obligation: Some(ObligationSpec {
            terminal: terminal.clone(),
            failure: None,
            deadline_tick: GameTick(220),
            poll_interval_ticks: 10,
            stable_for_observations: 2,
        }),
        depends_on: Vec::new(),
        risk: action.risk(),
        required_capability: action.capability(),
        idempotency_key: derive_step_idempotency_key(intent, c.anchor, StepId::ZERO, &action),
        action,
    };
    PreparedPlan::builder(intent, c.anchor, "exact original inventory goal", terminal)
        .steps(vec![step])
        .max_risk(RiskTier::Reversible)
        .required_capabilities(BTreeSet::from([Capability::ConfigureProduction]))
        .expires_at_tick(GameTick(220))
        .build()
}

fn minimum(policy: InventoryQuantityPolicy, item_type: &str) -> Predicate {
    Predicate::EntityQuantity {
        kind: EntityKind::Item,
        filter_field: "type_key".into(),
        filter_value: Value::Text(item_type.into()),
        quantity_field: Some(policy.quantity_field().into()),
        op: CompareOp::Ge,
        value: 1,
    }
}

#[test]
fn original_objectives_recover_policy_from_exact_quantity_field_and_preserve_source_frontier()
-> Result<()> {
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    let objective = p.increase("BED", 1, accepted(&p), &c)?;
    let original = plan(&c, objective.predicate());
    original.validate_structure()?;
    assert_eq!(
        ObservedInventoryIncreaseObjective::from_plan(&original),
        Some(objective.clone())
    );
    assert_eq!(
        ObservedInventoryGoal::from_selected_plan(&original, StepId::ZERO)
            .unwrap()
            .quantity_policy(),
        AVAILABLE
    );
    let minimum_original = plan(&c, minimum(AVAILABLE, "BED"));
    assert_eq!(
        ObservedInventoryGoal::from_plan(&minimum_original)
            .unwrap()
            .quantity_policy(),
        AVAILABLE
    );
    assert_eq!(InventoryQuantityPolicy::from_plan(&original)?, AVAILABLE);
    let mut changed = p.operations().clone();
    changed.jobs.bridge_generation += 1;
    assert_eq!(
        objective.validate_operations(&changed).unwrap_err().code,
        ErrorCode::StaleAnchor
    );
    Ok(())
}

#[test]
fn complete_original_policy_includes_no_order_minima_and_rejects_mixed_semantics() -> Result<()> {
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    let objective = p.increase("BED", 1, accepted(&p), &c)?;
    let mut original = plan(&c, objective.predicate());
    original.terminal_condition =
        Predicate::All(vec![objective.predicate(), minimum(AVAILABLE, "TABLE")]).normalized();
    original.digest = original.compute_digest();
    original.id = original.expected_id();
    assert_eq!(InventoryQuantityPolicy::from_plan(&original)?, AVAILABLE);
    original.terminal_condition =
        Predicate::All(vec![objective.predicate(), minimum(LEGACY, "TABLE")]).normalized();
    assert!(InventoryQuantityPolicy::from_plan(&original).is_err());
    original.terminal_condition = minimum(AVAILABLE, "DOOR");
    assert!(InventoryQuantityPolicy::from_plan(&original).is_err());
    let old = plan(&c, minimum(LEGACY, "BED"));
    assert_eq!(InventoryQuantityPolicy::from_plan(&old)?, LEGACY);
    Ok(())
}

fn available_sample(
    watch: &mut StockTargetWatch,
    tick: u32,
    sequence: u64,
    flags: u32,
) -> Result<crate::semantic_work_orders::StockTargetWatchProgress> {
    let mut capture = raw(&[(1, "BED", 1)]);
    capture.jobs.year_tick = tick;
    capture.items[0].flags = flags;
    let (p, c) = projection(capture, AVAILABLE, sequence)?;
    watch.sample(&p, accepted(&p), &c)
}

#[test]
fn available_watch_loses_stability_when_existing_furniture_is_forbidden_or_installed() -> Result<()>
{
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    let initial = assess(&p, &c, WorkOrderRecipe::WoodenBed, 1)?;
    let mut watch = StockTargetWatch::new(initial, GameTick(220), 10, 2, &c)?;
    assert_eq!(
        available_sample(&mut watch, 130, 8, 64)?.stable_samples_observed,
        1
    );
    let lost = available_sample(&mut watch, 140, 9, 64 | 1)?;
    assert_eq!(lost.observed_stack_units, Some(0));
    assert_eq!(lost.current_truth, PredicateTruth::False);
    assert_eq!(lost.stable_samples_observed, 0);
    assert_eq!(
        available_sample(&mut watch, 150, 10, 64)?.stable_samples_observed,
        1
    );
    assert!(available_sample(&mut watch, 160, 11, 64)?.current_goal_proven);
    let installed = available_sample(&mut watch, 170, 12, 64 | 256)?;
    assert_eq!(installed.achieved_at, Some(GameTick(160)));
    assert!(!installed.current_goal_proven);
    assert_eq!(installed.observed_stack_units, Some(0));
    Ok(())
}

#[test]
fn available_watch_refuses_legacy_projection_and_missing_certificate_without_rewinding_floor()
-> Result<()> {
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    let mut watch = StockTargetWatch::new(
        assess(&p, &c, WorkOrderRecipe::WoodenBed, 1)?,
        GameTick(220),
        10,
        1,
        &c,
    )?;
    assert!(available_sample(&mut watch, 130, 8, 64)?.current_goal_proven);
    let mut capture = raw(&[(1, "BED", 99)]);
    capture.jobs.year_tick = 140;
    let (legacy, legacy_c) = projection(capture, LEGACY, 9)?;
    assert!(watch.sample(&legacy, accepted(&legacy), &legacy_c).is_err());
    assert_eq!(watch.high_tick(), GameTick(140));
    assert_eq!(watch.high_cursor().sequence, 9);
    assert!(watch.latest().is_none());
    for (index, rows) in [vec![], vec![(1, "BED", 1)]].into_iter().enumerate() {
        let mut capture = raw(&rows);
        capture.jobs.year_tick = 150 + index as u32 * 10;
        let (fresh, current) = projection(capture, AVAILABLE, 10 + index as u64)?;
        let mut policy = accepted(&fresh);
        policy
            .sources
            .retain(|source| !matches!(source, EvidenceSource::CertifiedDerived { .. }));
        assert!(watch.sample(&fresh, policy, &current).is_err());
        assert_eq!(watch.high_tick(), fresh.original_anchor().tick);
        assert!(!watch.current_goal_proven());
    }
    assert_eq!(watch.achieved_at(), Some(GameTick(130)));
    Ok(())
}

#[test]
fn available_watch_checkpoint_retains_policy_achievement_and_no_current_proof() -> Result<()> {
    let (p, c) = projection(raw(&[(1, "BED", 1)]), AVAILABLE, 7)?;
    let initial = assess(&p, &c, WorkOrderRecipe::WoodenBed, 1)?;
    let mut watch = StockTargetWatch::new(initial.clone(), GameTick(220), 10, 1, &c)?;
    available_sample(&mut watch, 130, 8, 64)?;
    let checkpoint = watch.checkpoint_bytes();
    let terms = StockTargetWatch::checkpoint_terms(&checkpoint)?;
    assert_eq!(terms.quantity_policy(), AVAILABLE);
    assert_eq!(terms.achieved_at, Some(GameTick(130)));
    let mut restored = StockTargetWatch::recover(&checkpoint, &c)?;
    assert_eq!(restored.original(), &initial);
    assert_eq!(restored.original().quantity_policy(), AVAILABLE);
    assert!(restored.latest().is_none());
    assert!(!restored.current_goal_proven());
    let bad_current = available_sample(&mut restored, 140, 9, 64 | 1)?;
    assert_eq!(bad_current.achieved_at, Some(GameTick(130)));
    assert!(!bad_current.current_goal_proven);
    StockTargetWatch::verify_checkpoint_continuity(&checkpoint, &restored.checkpoint_bytes())?;
    let domain = b"dfmcp-native-stock-target-assessment-v2\0";
    let offset = checkpoint
        .windows(domain.len())
        .position(|window| window == domain)
        .unwrap()
        + domain.len();
    for tag in [0, 2, 255] {
        let mut changed = checkpoint.clone();
        changed[offset] = tag;
        assert!(StockTargetWatch::recover(&changed, &c).is_err());
    }
    Ok(())
}

#[test]
fn available_portfolio_uses_one_policy_and_current_complete_cohort_after_recovery() -> Result<()> {
    let initial_raw = raw(&[(1, "BED", 1), (2, "TABLE", 1)]);
    let (p, c) = projection(initial_raw.clone(), AVAILABLE, 7)?;
    let originals = vec![
        assess(&p, &c, WorkOrderRecipe::WoodenBed, 1)?,
        assess(&p, &c, WorkOrderRecipe::WoodenTable, 1)?,
    ];
    let (old, old_c) = projection(initial_raw.clone(), LEGACY, 7)?;
    let mixed = vec![
        originals[0].clone(),
        assess(&old, &old_c, WorkOrderRecipe::WoodenTable, 1)?,
    ];
    assert!(StockTargetsWatch::new(mixed, GameTick(220), 10, 2, &c).is_err());
    let mut watch = StockTargetsWatch::new(originals, GameTick(220), 10, 2, &c)?;
    for (tick, sequence, table_flags, expected_stable) in
        [(130, 8, 65, 0), (140, 9, 64, 1), (150, 10, 64, 2)]
    {
        let mut capture = initial_raw.clone();
        capture.jobs.year_tick = tick;
        capture.items[1].flags = table_flags;
        let (fresh, current) = projection(capture, AVAILABLE, sequence)?;
        let sample = watch.sample(&fresh, accepted(&fresh), &current)?;
        assert_eq!(sample.stable_samples_observed, expected_stable);
        assert_eq!(sample.current_goal_proven, expected_stable == 2);
    }
    let checkpoint = watch.checkpoint_bytes();
    assert_eq!(
        StockTargetsWatch::checkpoint_terms(&checkpoint)?.quantity_policy(),
        AVAILABLE
    );
    let restored = StockTargetsWatch::recover(&checkpoint, &c)?;
    assert!(
        restored
            .originals()
            .iter()
            .all(|target| target.quantity_policy() == AVAILABLE)
    );
    assert_eq!(restored.achieved_at(), Some(GameTick(150)));
    assert!(!restored.current_goal_proven());
    assert!(restored.latest().is_none());
    Ok(())
}
