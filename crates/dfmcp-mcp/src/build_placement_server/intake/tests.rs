use super::*;
use dfmcp_adapter::furniture_supply::MAX_WORK;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_operations::{LiveItem, LiveOperationsObservation, OperationsProfile};
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, DfmcpError, ErrorCode, MapCoord, RequestId,
    RiskTier, SessionId, WorkBudget,
};

fn source(items: Vec<LiveItem>) -> Result<LiveOperationsState> {
    let mut state = LiveOperationsState::with_profile(OperationsProfile::PagedV1_4);
    state.publish(LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 987,
            df_version: "test-df".into(),
            dfhack_version: "test-dfhack".into(),
            year: 2,
            year_tick: 100,
            paused: true,
            site_id: 2,
            world_folder: "test-fort".into(),
            next_job_id: 200,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: 100,
        buildings: Vec::new(),
        attachments: Vec::new(),
        items,
    })?;
    Ok(state)
}

fn item(id: u32, x: i32) -> LiveItem {
    LiveItem {
        native_id: id,
        item_type: 101,
        type_key: "BED".into(),
        subtype: -1,
        material_type: 419,
        material_index: -1,
        stack_size: 1,
        raw_position: MapCoord::new(x, 10, 2),
        flags: 64,
        container_native_id: None,
        holder_building_native_id: None,
    }
}

fn context(state: &LiveOperationsState) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(81),
        request_id: RequestId::new(1),
        anchor: state.snapshot().unwrap().anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_bytes: 64 * 1024 * 1024,
            max_entities: 1024,
            ..WorkBudget::CONSERVATIVE_DEFAULT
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

fn request() -> Result<FurnitureRequest> {
    FurnitureRequest::decode(br#"{"schema":"dfmcp.furniture-request/1","world_folder":"test-fort","site":2,"slots":[{"name":"bed","kind":"bed","target":[10,10,2],"material":[419,-1],"subtype":-1,"max_distance":20}]}"#)
}

fn plan(item: u32) -> Result<FurniturePlan> {
    FurniturePlan::decode(format!("{{\"schema\":\"dfmcp.furniture-plan/1\",\"steps\":[{{\"name\":\"bed\",\"kind\":\"bed\",\"item\":{item},\"target\":[10,10,2]}}]}}").as_bytes())
}

fn endpoint() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 5000))
}

fn complete(outcome: Outcome) -> Handoff {
    match outcome {
        Outcome::Complete(handoff) => *handoff,
        Outcome::Shortage(_) => panic!("expected complete retained intent"),
    }
}

#[test]
fn fixed_intake_preserves_a_valid_nonoptimal_item_and_legacy_request_still_allocates() -> Result<()>
{
    let state = source(vec![item(42, 10), item(43, 20)])?;
    let c = context(&state);
    let request = request()?;
    let fixed = plan(43)?;
    let retained = complete(select(
        &state,
        &c,
        endpoint(),
        &request,
        Some(&fixed),
        MAX_WORK,
        &mut || Ok(()),
    )?);
    assert_eq!(retained.plan().canonical_bytes(), fixed.canonical_bytes());
    assert_eq!(retained.request(), &request);
    assert_eq!(retained.items()[0].candidate.native_id, 43);
    assert_eq!(retained.items()[0].distance, 10);
    assert_eq!(Handoff::decode(retained.canonical_bytes())?, retained);

    let allocated = complete(select(
        &state,
        &c,
        endpoint(),
        &request,
        None,
        MAX_WORK,
        &mut || Ok(()),
    )?);
    assert_eq!(allocated.plan().steps()[0].selection.item_id(), 42);
    let legacy = Handoff::allocate(&state, &c, endpoint(), &request, MAX_WORK)?
        .handoff
        .unwrap();
    assert_eq!(allocated.canonical_bytes(), legacy.canonical_bytes());
    Ok(())
}

#[test]
fn fixed_intake_keeps_effective_dependencies_and_complete_plan_identity() -> Result<()> {
    let state = source(vec![item(42, 10), item(43, 20)])?;
    let request = FurnitureRequest::decode(br#"{"schema":"dfmcp.furniture-request/1","world_folder":"test-fort","site":2,"slots":[{"name":"a","kind":"bed","target":[11,10,2],"after":["b"]},{"name":"b","kind":"bed","target":[12,10,2]}]}"#)?;
    let plan = FurniturePlan::decode(br#"{"schema":"dfmcp.furniture-plan/1","steps":[{"name":"a","kind":"bed","item":43,"target":[11,10,2],"after":["b"]},{"name":"b","kind":"bed","item":42,"target":[12,10,2]}]}"#)?;
    let retained = complete(select(
        &state,
        &context(&state),
        endpoint(),
        &request,
        Some(&plan),
        MAX_WORK,
        &mut || Ok(()),
    )?);
    assert_eq!(retained.plan().digest(), plan.digest());
    assert_eq!(retained.plan().canonical_bytes(), plan.canonical_bytes());
    assert_eq!(retained.request().digest(), request.digest());
    assert_eq!(
        retained
            .plan()
            .ordered_steps()
            .map(|step| step.name.as_str())
            .collect::<Vec<_>>(),
        vec!["b", "a"]
    );
    Ok(())
}

#[test]
fn unavailable_fixed_items_refuse_without_substitution_or_global_shortage() -> Result<()> {
    let request = request()?;
    let fixed = plan(43)?;
    let mut material = item(43, 20);
    material.material_index = 8;
    let mut attached = item(43, 20);
    attached.flags = 65;
    for supplied in [
        vec![item(42, 10)],
        vec![item(42, 10), material],
        vec![item(42, 10), attached],
        vec![item(42, 10), item(43, 31)],
    ] {
        let state = source(supplied)?;
        let c = context(&state);
        let alternative = complete(select(
            &state,
            &c,
            endpoint(),
            &request,
            None,
            MAX_WORK,
            &mut || Ok(()),
        )?);
        assert_eq!(alternative.plan().steps()[0].selection.item_id(), 42);
        assert!(
            select(
                &state,
                &c,
                endpoint(),
                &request,
                Some(&fixed),
                MAX_WORK,
                &mut || Ok(())
            )
            .is_err()
        );
    }
    let empty = source(Vec::new())?;
    let c = context(&empty);
    let Outcome::Shortage(actual) = select(
        &empty,
        &c,
        endpoint(),
        &request,
        None,
        MAX_WORK,
        &mut || Ok(()),
    )?
    else {
        panic!("empty request-only inventory must retain its complete shortage");
    };
    let expected = Handoff::allocate(&empty, &c, endpoint(), &request, MAX_WORK)?;
    assert_eq!(*actual, expected);
    assert!(actual.handoff.is_none());
    assert!(
        select(
            &empty,
            &c,
            endpoint(),
            &request,
            Some(&fixed),
            MAX_WORK,
            &mut || Ok(())
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn both_intakes_keep_the_callers_shared_work_and_live_owner_check() -> Result<()> {
    let state = source(vec![item(42, 10), item(43, 20)])?;
    let c = context(&state);
    let request = request()?;
    let plan = plan(43)?;
    let before = state.snapshot().cloned();
    for fixed in [None, Some(&plan)] {
        assert!(
            matches!(select(&state, &c, endpoint(), &request, fixed, 1, &mut || Ok(())), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        let mut checks = 0;
        let stopped = select(
            &state,
            &c,
            endpoint(),
            &request,
            fixed,
            MAX_WORK,
            &mut || {
                checks += 1;
                if checks == 3 {
                    Err(DfmcpError::new(
                        ErrorCode::CapabilityDenied,
                        "intake owner revoked",
                    ))
                } else {
                    Ok(())
                }
            },
        );
        assert!(matches!(stopped, Err(error) if error.code == ErrorCode::CapabilityDenied));
        assert_eq!(checks, 3);
        assert_eq!(state.snapshot(), before.as_ref());
    }
    Ok(())
}
