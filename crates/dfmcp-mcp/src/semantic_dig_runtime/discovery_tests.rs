use super::*;
use dfmcp_adapter::dig_designation::{DigPhase, DigTile};
use dfmcp_adapter::semantic_dig::discovery::{
    DiscoveryPolicy, DiscoveryRequest, RankedDiscoveryRequest,
};
use dfmcp_core::{MapCoord, MapCuboid};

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
    assert!(
        runtime
            .mine_candidates(seal, request(), Some([32767, 32767, 32767]), &c)
            .is_err()
    );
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

fn ranked_request() -> RankedDiscoveryRequest {
    RankedDiscoveryRequest {
        width: 1,
        height: 1,
        rank_offset: 0,
        limit: 2,
        max_origins: 256,
    }
}

// The legacy native golden is entirely wall. Ranked discovery needs a real
// observed staging floor, and planning must see the exact same floor halo in
// both the Map evidence and the fresh native Dig capture.
fn ranked_host() -> Result<Host> {
    let host = Host::new()?;
    let capture = host.native.borrow().capture.clone();
    let mut raw = capture.canonical_bytes().to_vec();
    let cell_bytes: usize = capture
        .tiles()
        .map(|(_, tile)| {
            if matches!(tile, DigTile::Visible(_)) {
                32
            } else {
                1
            }
        })
        .sum();
    let mut offset = raw
        .len()
        .checked_sub(cell_bytes)
        .ok_or_else(|| invalid("fixture capture extent"))?;
    let [x, y, z, width, height] = capture.region().coordinates();
    for ([px, py, pz], tile) in capture.tiles() {
        if matches!(tile, DigTile::Visible(_)) {
            if pz != z || !(x..x + width).contains(&px) || !(y..y + height).contains(&py) {
                raw[offset + 1..offset + 5].copy_from_slice(&43u32.to_be_bytes());
                raw[offset + 31] &= !1;
            }
            offset += 32;
        } else {
            offset += 1;
        }
    }
    let routed = DigObservation::decode(&raw)?;
    host.evidence.borrow_mut().observation =
        fixtures::spatial_observation(&routed, fixtures::SPATIAL_GENERATION)?;
    host.native.borrow_mut().capture = routed;
    Ok(host)
}

#[test]
fn generalized_native_fixture_preserves_every_original_golden_effect_byte() -> Result<()> {
    let original = DigPlan::new("dig-001", false, fixtures::capture()?)?;
    for (name, phase) in [
        ("prepared", DigPhase::Prepared),
        ("designated", DigPhase::Designated),
        ("cancelled", DigPhase::Refused),
    ] {
        assert_eq!(
            fixtures::native_record(&original, phase)?.canonical_bytes(),
            fixtures::golden(name)?,
            "{name} native golden changed"
        );
    }
    Ok(())
}

fn staging(host: &Host) -> [u32; 3] {
    let [x, y, z, _, _] = host.native.borrow().capture.region().coordinates();
    [x - 1, y, z]
}

fn observation(view: View) -> Result<Value> {
    view.observation
        .ok_or_else(|| invalid("ranked discovery absent"))
}

fn ranked_page(
    runtime: &mut Runtime<Host>,
    seal: Digest32,
    request: RankedDiscoveryRequest,
    root: [u32; 3],
    expected: Option<Digest32>,
) -> Result<Value> {
    let c = runtime.context(false)?;
    observation(runtime.ranked_mine_candidates(seal, request, root, expected, &c)?)
}

fn selection(value: &Value) -> Result<Digest32> {
    digest(
        value["selection"]["witness"]
            .as_str()
            .ok_or_else(|| invalid("selection witness absent"))?,
    )
}

#[test]
fn ranked_pages_compare_every_origin_and_preserve_exact_selection_without_native_calls()
-> Result<()> {
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let root = staging(&host);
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
    let first = ranked_page(&mut runtime, seal, ranked_request(), root, None)?;
    assert_eq!(first["schema"], "dfmcp.mining-candidates/2");
    assert_eq!(first["examined_origins"], 4);
    assert_eq!(first["eligible_targets"], 4);
    assert_eq!(first["entire_domain_examined"], true);
    assert_eq!(first["complete"], false);
    assert_eq!(first["selection"]["minimum_included"], true);
    assert_eq!(first["candidates"][0]["approach"]["steps"], 0);
    assert_eq!(first["candidates"][1]["approach"]["steps"], 1);
    assert_eq!(first["next_query"]["rank_offset"], 2);
    assert_eq!(first["next_query"]["selection"], "shortest_approach");
    assert_eq!(
        first["next_query"]["expected_selection"],
        first["selection"]["witness"]
    );
    assert!(first["next_query"].get("offset").is_none());
    let pin = selection(&first)?;
    let second = ranked_page(
        &mut runtime,
        seal,
        RankedDiscoveryRequest {
            rank_offset: 2,
            ..ranked_request()
        },
        root,
        Some(pin),
    )?;
    assert_eq!(second["examined_origins"], 4);
    assert_eq!(second["entire_domain_examined"], true);
    assert_eq!(second["complete"], true);
    assert_eq!(second["selection"]["minimum_included"], false);
    assert_eq!(selection(&second)?, pin);
    assert_eq!(
        second["selection"]["scan_witness"],
        first["selection"]["scan_witness"]
    );
    assert_eq!(second["candidates"][0]["rank"], 2);
    assert_eq!(second["candidates"][0]["approach"]["steps"], 3);
    assert_eq!(second["candidates"][1]["approach"]["steps"], 4);
    assert!(second["next_query"].is_null());
    let terminal = ranked_page(
        &mut runtime,
        seal,
        RankedDiscoveryRequest {
            rank_offset: 4,
            ..ranked_request()
        },
        root,
        Some(pin),
    )?;
    assert_eq!(terminal["returned"], 0);
    assert_eq!(terminal["eligible_targets"], 4);
    assert_eq!(terminal["selection"]["minimum_included"], false);
    assert!(
        ranked_page(
            &mut runtime,
            seal,
            RankedDiscoveryRequest {
                rank_offset: 5,
                ..ranked_request()
            },
            root,
            Some(pin)
        )
        .is_err()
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
    Ok(())
}

#[test]
fn ranked_continuations_bind_source_session_geometry_bounds_root_and_operator_policy() -> Result<()>
{
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let root = staging(&host);
    let first = ranked_page(&mut runtime, seal, ranked_request(), root, None)?;
    let pin = selection(&first)?;
    let resume = RankedDiscoveryRequest {
        rank_offset: 1,
        ..ranked_request()
    };
    for changed in [
        RankedDiscoveryRequest { width: 2, ..resume },
        RankedDiscoveryRequest {
            height: 2,
            ..resume
        },
        RankedDiscoveryRequest { limit: 1, ..resume },
        RankedDiscoveryRequest {
            max_origins: 512,
            ..resume
        },
    ] {
        let error = ranked_page(&mut runtime, seal, changed, root, Some(pin)).unwrap_err();
        assert_eq!(error.code, ErrorCode::CursorGap);
    }
    let error = ranked_page(
        &mut runtime,
        seal,
        resume,
        [root[0], root[1] + 1, root[2]],
        Some(pin),
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::CursorGap);

    // A protected point outside this observation cannot affect its candidates,
    // but changes the independent operator policy and must invalidate the pin.
    let far = MapCoord::new(63, 63, 7);
    *host.discovery_override.borrow_mut() = Some(DiscoveryPolicy {
        scope: host.binding.scope(),
        protected: vec![MapCuboid::new(far, far)?],
    });
    let changed_policy = ranked_page(&mut runtime, seal, ranked_request(), root, None)?;
    assert_eq!(changed_policy["candidates"], first["candidates"]);
    assert_eq!(
        changed_policy["eligible_targets"],
        first["eligible_targets"]
    );
    assert_ne!(selection(&changed_policy)?, pin);
    assert_eq!(
        ranked_page(&mut runtime, seal, resume, root, Some(pin))
            .unwrap_err()
            .code,
        ErrorCode::CursorGap
    );
    *host.discovery_override.borrow_mut() = None;

    let other_host = ranked_host()?;
    let mut other = Runtime::from_shell(
        other_host,
        Mode::Control,
        SessionId::new(772),
        runtime.budget(),
    )?;
    let other_seal = observe(&mut other)?;
    assert_eq!(other_seal, seal);
    assert_eq!(
        ranked_page(&mut other, other_seal, resume, root, Some(pin))
            .unwrap_err()
            .code,
        ErrorCode::CursorGap
    );
    // Raw source fields remain bound even when they do not affect eligibility
    // or shortest distances. This temperature change is still below the hazard
    // threshold and is outside every selected target's footprint.
    let previous = host.evidence.borrow().observation.clone();
    let mut terrain = previous.spatial().terrain().clone();
    let first_cell = terrain
        .map
        .cells
        .first_mut()
        .ok_or_else(|| invalid("fixture map empty"))?;
    if let MapCell::Visible(tile) = first_cell {
        tile.temperature_1 += 1;
    } else {
        return Err(invalid("fixture first cell must be visible"));
    }
    host.evidence.borrow_mut().observation =
        fixtures::compose(previous.spatial().operations(), &terrain)?;
    let fresh = observe(&mut runtime)?;
    assert_ne!(fresh, seal);
    let changed_source = ranked_page(&mut runtime, fresh, ranked_request(), root, None)?;
    assert_eq!(changed_source["candidates"], first["candidates"]);
    assert_eq!(
        changed_source["selection"]["scan_witness"],
        first["selection"]["scan_witness"]
    );
    assert_ne!(changed_source["source_digest"], first["source_digest"]);
    assert_ne!(selection(&changed_source)?, pin);
    assert_eq!(
        ranked_page(&mut runtime, fresh, resume, root, Some(pin))
            .unwrap_err()
            .code,
        ErrorCode::CursorGap
    );
    assert!(ranked_page(&mut runtime, seal, resume, root, Some(pin)).is_err());
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}

#[test]
fn ranked_query_refuses_partial_domains_and_current_authority_failures_without_losing_basis()
-> Result<()> {
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let root = staging(&host);
    let before = host.native_disk.durable();
    for gate in 0..8 {
        let mut c = runtime.context(gate == 7)?;
        let mut request = ranked_request();
        match gate {
            0 => request.max_origins = 3,
            1 => c.budget.max_bytes = VIEW_BYTES,
            2 => c.budget.max_entities = 1,
            3 => c
                .grants
                .retain(|grant| grant.capability != Capability::Observe),
            4 => c
                .grants
                .retain(|grant| grant.capability != Capability::Query),
            5 => host.policy.set(false),
            6 => host.evidence.borrow_mut().permitted = false,
            _ => {}
        }
        assert!(
            runtime
                .ranked_mine_candidates(seal, request, root, None, &c)
                .is_err(),
            "gate {gate}"
        );
        assert_eq!(runtime.basis.as_ref().map(|basis| basis.seal), Some(seal));
        assert!(runtime.original.is_none());
        host.policy.set(true);
        host.evidence.borrow_mut().permitted = true;
    }
    for (offset, expected) in [
        (0, Some(Digest32::of_bytes(b"unexpected"))),
        (1, None),
        (1, Some(Digest32::ZERO)),
    ] {
        assert!(
            ranked_page(
                &mut runtime,
                seal,
                RankedDiscoveryRequest {
                    rank_offset: offset,
                    ..ranked_request()
                },
                root,
                expected
            )
            .is_err()
        );
    }
    host.enabled.set(false);
    assert_eq!(
        ranked_page(&mut runtime, seal, ranked_request(), root, None)?["eligible_targets"],
        4
    );
    assert_eq!(host.native_disk.durable(), before);
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}

#[test]
fn globally_ranked_target_still_requires_the_ordinary_fresh_mine_plan_and_confirmation()
-> Result<()> {
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let page = ranked_page(
        &mut runtime,
        seal,
        RankedDiscoveryRequest {
            width: 2,
            height: 2,
            ..ranked_request()
        },
        staging(&host),
        None,
    )?;
    assert_eq!(page["eligible_targets"], 1);
    assert_eq!(page["candidate_status"], "requires_fresh_native_capture");
    assert_eq!(page["native_calls"], 0);
    assert_eq!(page["game_mutation_dispatched"], false);
    let target = serde_json::from_value(page["candidates"][0]["target"].clone())
        .map_err(|_| invalid("ranked target shape"))?;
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
    assert!(ranked_page(&mut runtime, seal, ranked_request(), staging(&host), None).is_err());
    Ok(())
}

#[test]
fn complete_ranked_empty_result_does_not_claim_a_minimum() -> Result<()> {
    let host = ranked_host()?;
    let previous = host.evidence.borrow().observation.clone();
    let mut terrain = previous.spatial().terrain().clone();
    for cell in &mut terrain.map.cells {
        if let MapCell::Visible(tile) = cell {
            tile.shape = Shape::Floor;
        }
    }
    host.evidence.borrow_mut().observation =
        fixtures::compose(previous.spatial().operations(), &terrain)?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let page = ranked_page(&mut runtime, seal, ranked_request(), staging(&host), None)?;
    assert_eq!(page["eligible_targets"], 0);
    assert_eq!(page["returned"], 0);
    assert_eq!(page["examined_origins"], 4);
    assert_eq!(page["entire_domain_examined"], true);
    assert_eq!(page["complete"], true);
    assert_eq!(page["selection"]["minimum_included"], false);
    assert!(page["next_query"].is_null());
    assert_eq!(host.native.borrow().connections, 0);
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}
