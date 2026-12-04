//! The MCP stock compilers use the same qualified quantity as placement supply.
use super::super::{
    inventory_quantity_policy::StockQuantityPolicy,
    stock_target_binding,
    stock_target_request::tests::{stock_fixture, stock_policy, stock_request, stock_workers},
    stock_targets_binding,
    stock_targets_request::StockTargetsRequest,
};
use crate::semantic_work_order_runtime::policy::{ACCEPTANCE_KIND, SourceAcceptance};
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_operations::{LiveItem, LiveOperationsObservation};
use dfmcp_adapter::live_production::ProductionLayout;
use dfmcp_adapter::semantic_work_orders::{
    AVAILABLE_FURNITURE_DERIVATION, InventoryBaselineProjection, InventoryQuantityPolicy,
    StockTargetAssessment,
};
use dfmcp_adapter::work_orders::WorkOrderRecipe;
use dfmcp_core::{Digest32, MapCoord, OperationContext, Result};
use dfmcp_intent::{Action, PreparedPlan};
use dfmcp_world::{EvidenceSource, Predicate, PredicateEvidence};
use serde_json::json;

const AVAILABLE: InventoryQuantityPolicy = InventoryQuantityPolicy::AvailableFurniture;

fn source() -> SourceAcceptance {
    SourceAcceptance {
        kind: ACCEPTANCE_KIND.into(),
        world_folder: "region1".into(),
        site_id: 4,
        df_version: "0.51.11".into(),
        dfhack_version: "0.51.11-r1".into(),
        citizen_bridge_version: "0.1.0".into(),
        citizen_generation: 701,
        work_order_generation: 401,
        progress_generation: 501,
        operations_generation: 601,
    }
}

fn raw() -> LiveOperationsObservation {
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
        // Legacy quantity reports eight beds. Only the first two are eligible
        // singleton ground furniture; the stack and flagged item are excluded.
        items: [
            (1, "BED", 1, 64),
            (2, "BED", 1, 64),
            (3, "BED", 5, 64),
            (4, "BED", 1, 65),
            (5, "TABLE", 1, 64),
        ]
        .into_iter()
        .map(|(native_id, type_key, stack_size, flags)| LiveItem {
            native_id,
            item_type: 5,
            type_key: type_key.into(),
            subtype: -1,
            material_type: 420,
            material_index: 0,
            stack_size,
            raw_position: MapCoord::new(1, 1, 1),
            flags,
            container_native_id: None,
            holder_building_native_id: None,
        })
        .collect(),
        attachments: Vec::new(),
    }
}

fn projection(c: &OperationContext) -> Result<InventoryBaselineProjection> {
    InventoryBaselineProjection::new_with_quantity_policy(c.anchor, raw(), AVAILABLE, c)
}

fn assess(
    projection: &InventoryBaselineProjection,
    recipe: WorkOrderRecipe,
    target: u64,
    context: &OperationContext,
) -> Result<StockTargetAssessment> {
    projection.stock_target(
        recipe,
        target,
        10,
        source().baseline(projection, context)?,
        context,
    )
}

fn roundtrip(plan: &PreparedPlan) -> Result<PreparedPlan> {
    let limits = dfmcp_adapter::live_production::archive_limits();
    let (bytes, seal) = dfmcp_intent::plan_archive::encode(plan, limits)?;
    let recovered = dfmcp_intent::plan_archive::decode(&bytes, seal, limits)?;
    assert_eq!(&recovered, plan);
    assert_eq!(InventoryQuantityPolicy::from_plan(&recovered)?, AVAILABLE);
    Ok(recovered)
}

#[test]
fn available_stock_source_requires_exact_derived_grant_including_empty_census() -> Result<()> {
    let (_, context) = stock_fixture()?;
    for empty in [false, true] {
        let mut capture = raw();
        if empty {
            capture.items.clear();
        }
        let projection = InventoryBaselineProjection::new_with_quantity_policy(
            context.anchor,
            capture,
            AVAILABLE,
            &context,
        )?;
        let accepted = source().baseline(&projection, &context)?;
        let derivation = EvidenceSource::CertifiedDerived {
            derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
            source_digest: projection.source_digest(),
        };
        assert!(accepted.sources.contains(&derivation));
        assert_eq!(
            projection
                .stock_target(
                    WorkOrderRecipe::WoodenBed,
                    4,
                    10,
                    accepted.clone(),
                    &context
                )?
                .baseline_stack_units(),
            if empty { 0 } else { 2 }
        );
        let mut absent = accepted.clone();
        absent.sources.remove(&derivation);
        assert!(
            projection
                .stock_target(WorkOrderRecipe::WoodenBed, 4, 10, absent.clone(), &context)
                .is_err(),
            "missing qualification cannot become zero"
        );
        absent.sources.insert(EvidenceSource::CertifiedDerived {
            derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
            source_digest: Digest32::of_bytes(b"a different complete census"),
        });
        assert!(projection.evidence(absent).is_err());
        let mut stale = source();
        stale.operations_generation += 1;
        assert!(stale.baseline(&projection, &context).is_err());
        let mut unobserved = context.clone();
        unobserved
            .grants
            .retain(|g| g.capability != dfmcp_core::Capability::Observe);
        assert!(source().baseline(&projection, &unobserved).is_err());
    }
    Ok(())
}

#[test]
fn available_scalar_compiles_actual_deficit_and_recovers_exact_original_for_both_labor_paths()
-> Result<()> {
    let (citizens, mut context) = stock_fixture()?;
    context.budget.max_actions = 3;
    let evidence = PredicateEvidence::scoped(&citizens.snapshot, stock_policy(&citizens.snapshot))?;
    let source = projection(&context)?;
    let assessment = assess(&source, WorkOrderRecipe::WoodenBed, 4, &context)?;
    assert_eq!(assessment.baseline_stack_units(), 2);
    assert_eq!(assessment.amount(), Some(2));
    let legacy = InventoryBaselineProjection::new(context.anchor, raw(), &context)?;
    assert!(
        legacy
            .stock_target(
                WorkOrderRecipe::WoodenBed,
                4,
                10,
                self::source().baseline(&legacy, &context)?,
                &context
            )?
            .amount()
            .is_none()
    );
    for assignment in [false, true] {
        let mut request = stock_request(4, 10)?;
        request.quantity_policy = StockQuantityPolicy::AvailableFurniture;
        request.assign_labor = assignment;
        let plan = if assignment {
            request.compile_with_labor_assignment(&assessment, &evidence, &context, None)?
        } else {
            request.compile(&assessment, &evidence, &stock_workers()?, &context, None)?
        };
        assert_eq!(plan.steps.len(), 1 + usize::from(assignment));
        assert!(matches!(
            &plan.steps[usize::from(assignment)].action,
            Action::CreateWorkOrder { amount: 2, .. }
        ));
        let recovered = roundtrip(&plan)?;
        let binding = stock_target_binding::requirement(&recovered)?.expect("scalar binding");
        assert_eq!(binding.objective().quantity_policy(), AVAILABLE);
        assert_eq!(
            binding.objective(),
            assessment.objective().expect("positive deficit")
        );
        assert_eq!(binding.witness(), assessment.witness());
        assert_eq!(binding.assign_labor(), assignment);
    }
    Ok(())
}

#[test]
fn available_portfolio_retains_met_minima_and_disjoint_binding_through_archive_recovery()
-> Result<()> {
    let (citizens, mut context) = stock_fixture()?;
    context.budget.max_actions = 3;
    let evidence = PredicateEvidence::scoped(&citizens.snapshot, stock_policy(&citizens.snapshot))?;
    let projection = projection(&context)?;
    let values = vec![
        assess(&projection, WorkOrderRecipe::WoodenBed, 4, &context)?,
        assess(&projection, WorkOrderRecipe::WoodenTable, 1, &context)?,
    ];
    assert!(values[1].amount().is_none());
    for assignment in [false, true] {
        let request = StockTargetsRequest::parse(
            &json!({
                "kind":"stock_targets", "expected_observation":"11".repeat(32),
                "units":["43","44"], "labor":"CARPENTER", "assign_labor":assignment,
                "quantity_policy":"available_furniture",
                "targets":[
                    {"recipe":"wooden_bed","minimum_stack_units":4,"max_order_amount":10},
                    {"recipe":"wooden_table","minimum_stack_units":1,"max_order_amount":10}
                ], "deadline_tick":300,"poll_interval_ticks":5,"stable_samples":2,
            })
            .to_string(),
        )?;
        let plan = if assignment {
            request.compile_with_labor_assignment(&values, &evidence, &context, None)?
        } else {
            request.compile(&values, &evidence, &stock_workers()?, &context, None)?
        };
        let prefix = if assignment {
            "Inventory targets/4 "
        } else {
            "Inventory targets/3 "
        };
        assert!(plan.summary.starts_with(prefix));
        assert_eq!(plan.steps.len(), 1 + usize::from(assignment));
        let recovered = roundtrip(&plan)?;
        let binding = stock_targets_binding::requirement(&recovered)?.expect("portfolio binding");
        assert_eq!(binding.quantity_policy, AVAILABLE);
        assert_eq!(binding.rows.len(), 2);
        assert_eq!(binding.rows[1].deficit, 0);
        assert_eq!(binding.assign_labor(), assignment);
        let layout = ProductionLayout::from_plan(&recovered)?;
        assert_eq!(layout.inventory_minima().len(), 2);
        assert!(layout.inventory_minima().iter().all(|p| matches!(p,
            Predicate::EntityQuantity { quantity_field: Some(field), .. }
                if field == AVAILABLE.quantity_field())));
        let mut changed = recovered.clone();
        changed.summary = changed.summary.replacen(
            prefix,
            if assignment {
                "Inventory targets/2 "
            } else {
                "Inventory targets/1 "
            },
            1,
        );
        changed.digest = changed.compute_digest();
        changed.id = changed.expected_id();
        assert!(stock_targets_binding::requirement(&changed).is_err());
    }
    Ok(())
}
