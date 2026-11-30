use super::*;
use dfmcp_adapter::semantic_dig::discovery::DiscoveryRequest;

fn request() -> DiscoveryRequest {
    DiscoveryRequest {
        width: 2,
        height: 2,
        offset: 0,
        limit: 16,
        max_origins: 256,
    }
}

fn observe(runtime: &mut Runtime<Host>) -> Result<Digest32> {
    let c = runtime.context(false)?;
    runtime.observe(&c)?;
    runtime
        .basis
        .as_ref()
        .map(|b| b.seal)
        .ok_or_else(|| invalid("basis missing"))
}

#[test]
fn discovered_rectangle_feeds_the_real_original_plan_without_discovery_effects() -> Result<()> {
    let host = Host::new()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let before = (
        host.native_disk.durable(),
        host.associations.durable(),
        host.archive.durable(),
        host.history.durable(),
    );
    let calls = (
        host.native.borrow().connections,
        host.native.borrow().commits,
        host.evidence_opens.get(),
    );
    let c = runtime.context(false)?;
    // An unusable staging coordinate must refuse without touching native
    // custody or consuming the observation used for ordinary discovery below.
    assert!(runtime.mine_candidates(seal, request(), Some([32767, 32767, 32767]), &c).is_err());
    let c = runtime.context(false)?;
    let discovered = runtime.mine_candidates(seal, request(), None, &c)?;
    let observation = discovered
        .observation
        .ok_or_else(|| invalid("discovery absent"))?;
    assert_eq!(observation["returned"], 1);
    assert_eq!(observation["entire_domain_examined"], true);
    assert_eq!(observation["native_calls"], 0);
    assert_eq!(observation["game_mutation_dispatched"], false);
    assert_eq!(
        observation["candidate_status"],
        "requires_fresh_native_capture"
    );
    assert_eq!(
        observation["candidates"][0]["target"],
        json!(host.native.borrow().capture.region().coordinates())
    );
    assert_eq!(
        before,
        (
            host.native_disk.durable(),
            host.associations.durable(),
            host.archive.durable(),
            host.history.durable()
        )
    );
    assert_eq!(
        calls,
        (
            host.native.borrow().connections,
            host.native.borrow().commits,
            host.evidence_opens.get()
        )
    );
    assert!(runtime.original.is_none());
    assert!(runtime.review.is_none());

    let target: [u32; 5] = serde_json::from_value(observation["candidates"][0]["target"].clone())
        .map_err(|_| invalid("discovered target has wrong shape"))?;
    let c = runtime.context(false)?;
    let planned = runtime.plan(
        Request {
            expected_observation: seal.to_hex(),
            kind: "mine".into(),
            target,
            deadline_tick: c.anchor.tick.get() + 1000,
            poll_interval_ticks: 5,
            stable_samples: 2,
        },
        &c,
    )?;
    assert!(planned.prepared_in_opening);
    assert_eq!(host.native.borrow().commits, 0);
    commit(&mut runtime)?;
    assert_eq!(host.native.borrow().commits, 1);
    // Discovery is never a way to replace a prepared or dispatched original.
    let c = runtime.context(false)?;
    assert!(runtime.mine_candidates(seal, request(), None, &c).is_err());
    Ok(())
}

#[test]
fn discovery_rechecks_source_policy_and_budget_without_consuming_the_basis() -> Result<()> {
    let host = Host::new()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let before = host.native_disk.durable();
    let c = runtime.context(false)?;
    assert!(
        runtime
            .mine_candidates(Digest32::of_bytes(b"foreign basis"), request(), None, &c)
            .is_err()
    );
    for gate in [0, 1, 2, 3, 4] {
        let mut c = runtime.context(gate == 4)?;
        match gate {
            0 => host.evidence.borrow_mut().permitted = false,
            1 => host.policy.set(false),
            2 => c.budget.max_bytes = VIEW_BYTES,
            3 => c.grants.retain(|g| g.capability != Capability::Observe),
            _ => {}
        }
        assert!(runtime.mine_candidates(seal, request(), None, &c).is_err());
        assert_eq!(runtime.basis.as_ref().map(|b| b.seal), Some(seal));
        assert!(runtime.original.is_none());
        host.evidence.borrow_mut().permitted = true;
        host.policy.set(true);
    }
    host.enabled.set(false);
    let c = runtime.context(false)?;
    assert!(
        runtime
            .mine_candidates(seal, request(), None, &c)?
            .observation
            .is_some(),
        "read-only discovery must not require designation authority"
    );
    assert_eq!(host.native_disk.durable(), before);
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}

#[test]
fn refreshing_or_fencing_the_source_invalidates_previous_candidate_pages() -> Result<()> {
    let host = Host::new()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let old = observe(&mut runtime)?;
    let new = observe(&mut runtime)?;
    assert_ne!(old, new);
    let c = runtime.context(false)?;
    assert!(runtime.mine_candidates(old, request(), None, &c).is_err());
    runtime.source_fenced = true;
    let c = runtime.context(false)?;
    assert!(runtime.mine_candidates(new, request(), None, &c).is_err());
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}
