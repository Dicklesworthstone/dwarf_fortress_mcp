use super::*;
use dfmcp_adapter::semantic_furniture::discovery::{
    DiscoveryPolicy, RankedDiscoveryRequest, RouteRequest,
};
use dfmcp_core::MapCuboid;

fn ranked_request() -> RankedDiscoveryRequest {
    RankedDiscoveryRequest {
        kind: BuildKind::Bed,
        item: None,
        target: None,
        rank_offset: 0,
        limit: 2,
        max_pairs: 256,
        route: RouteRequest {
            max_steps: 100,
            max_work: 100_000,
        },
    }
}

fn replace_observation(
    host: &Host,
    operations: &LiveOperationsObservation,
    terrain: &dfmcp_adapter::live_map::LiveMapObservation,
) -> Result<()> {
    let original = host.evidence.borrow().observation.clone();
    let mut spatial = b"DFMS1600".to_vec();
    for part in [
        operations.encode_profile(OperationsProfile::PagedV1_4)?,
        terrain.encode_payload()?,
    ] {
        spatial.extend_from_slice(&(part.len() as u32).to_be_bytes());
        spatial.extend_from_slice(&part);
    }
    let original_bytes = original.encode_payload()?;
    let base_length = u32::from_be_bytes(
        original_bytes[8..12]
            .try_into()
            .map_err(|_| invalid("fixture spatial extent"))?,
    ) as usize;
    let mut payload = b"DFMS1800".to_vec();
    payload.extend_from_slice(&(spatial.len() as u32).to_be_bytes());
    payload.extend_from_slice(&spatial);
    payload.extend_from_slice(&original_bytes[12 + base_length..]);
    host.evidence.borrow_mut().observation = LiveSpatialCitizenObservation::decode_payload(
        &payload,
        terrain.bridge_generation,
        terrain.df_version.clone(),
        terrain.dfhack_version.clone(),
    )?;
    Ok(())
}

/// A later item at a late target has zero delivery distance. Pair-order's first
/// candidate is farther away, so returning the old first page cannot pass.
fn ranked_host() -> Result<Host> {
    let host = host_with_observed_floor()?;
    let raw = host.evidence.borrow().observation.clone();
    let mut operations = raw.spatial().operations().clone();
    let map = &raw.spatial().terrain().map;
    let mut item = operations.items[0].clone();
    item.native_id += 1;
    item.raw_position = MapCoord::new(
        (map.region.origin[0] + map.region.size[0] - 2) as i32,
        (map.region.origin[1] + map.region.size[1] - 2) as i32,
        map.region.origin[2] as i32,
    );
    operations.next_item_id = item.native_id + 1;
    operations.items.push(item);
    replace_observation(&host, &operations, raw.spatial().terrain())?;
    Ok(host)
}

fn ranked_page(
    runtime: &mut Runtime<Host>,
    seal: Digest32,
    request: RankedDiscoveryRequest,
    expected: Option<Digest32>,
) -> Result<Value> {
    let c = runtime.context(false)?;
    runtime
        .ranked_furniture_candidates(seal, request, expected, &c)?
        .observation
        .ok_or_else(|| invalid("ranked discovery page absent"))
}
fn pin(page: &Value) -> Result<Digest32> {
    page["selection"]["witness"]
        .as_str()
        .ok_or_else(|| invalid("query selection pin absent"))
        .and_then(digest)
}
fn calls(host: &Host) -> [usize; 5] {
    let native = host.native.borrow();
    let evidence = host.evidence.borrow();
    [
        native.connections,
        native.prepares,
        native.commits,
        evidence.opened,
        evidence.reads,
    ]
}
fn durable(host: &Host) -> [Vec<u8>; 4] {
    [
        host.native_disk.durable(),
        host.associations.durable(),
        host.archive.durable(),
        host.history.durable(),
    ]
}

#[test]
fn ranked_pages_choose_the_global_shortest_pair_and_preserve_complete_effect_free_coverage()
-> Result<()> {
    let host = ranked_host()?;
    let raw = host.evidence.borrow().observation.clone();
    let map = &raw.spatial().terrain().map;
    // Independent oracle for an entirely clear floor: every interior target is
    // eligible and Manhattan distance is the exact shortest route length.
    let mut expected = Vec::new();
    for y in map.region.origin[1] + 1..map.region.origin[1] + map.region.size[1] - 1 {
        for x in map.region.origin[0] + 1..map.region.origin[0] + map.region.size[0] - 1 {
            for item in &raw.spatial().operations().items {
                let distance =
                    x.abs_diff(item.raw_position.x as u32) + y.abs_diff(item.raw_position.y as u32);
                expected.push((
                    distance as u64,
                    map.region.origin[2] as u64,
                    y as u64,
                    x as u64,
                    item_entity_id(item.native_id).get().to_string(),
                ));
            }
        }
    }
    expected.sort();
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let before = durable(&host);
    let native_calls = calls(&host);
    let mut requested = ranked_request();
    let mut witness = None;
    let mut rows = Vec::new();
    loop {
        let page = ranked_page(&mut runtime, seal, requested, witness)?;
        let selected = pin(&page)?;
        assert!(witness.is_none_or(|old| old == selected));
        witness = Some(selected);
        assert_eq!(page["schema"], "dfmcp.furniture-candidates/2");
        assert_eq!(page["entire_pair_domain_examined"], true);
        assert_eq!(page["examined_pairs"], expected.len());
        assert_eq!(page["eligible_pairs"], expected.len());
        assert_eq!(page["total_pairs"], expected.len());
        assert_eq!(
            page["selection"]["minimum_included"],
            requested.rank_offset == 0
        );
        assert_eq!(page["selection"]["native_pathfinding_proven"], false);
        assert_eq!(page["native_calls"], 0);
        assert_eq!(page["items_reserved"], false);
        for (index, row) in page["candidates"]
            .as_array()
            .ok_or_else(|| invalid("candidate rows"))?
            .iter()
            .enumerate()
        {
            assert_eq!(row["rank"], requested.rank_offset + index);
            rows.push((
                row["route"]["steps"]
                    .as_u64()
                    .ok_or_else(|| invalid("route distance"))?,
                row["target"][2]
                    .as_u64()
                    .ok_or_else(|| invalid("target z"))?,
                row["target"][1]
                    .as_u64()
                    .ok_or_else(|| invalid("target y"))?,
                row["target"][0]
                    .as_u64()
                    .ok_or_else(|| invalid("target x"))?,
                row["item"]
                    .as_str()
                    .ok_or_else(|| invalid("canonical item"))?
                    .to_owned(),
            ));
            assert_eq!(row["plan_selection"]["expected_observation"], seal.to_hex());
        }
        let next = &page["next_query"];
        if next.is_null() {
            assert_eq!(page["complete"], true);
            break;
        }
        assert_eq!(page["complete"], false);
        assert_eq!(next["expected_selection"], selected.to_hex());
        assert_eq!(next["selection"], "shortest_delivery");
        assert_eq!(
            next["route"],
            json!({"max_steps":requested.route.max_steps,"max_work":requested.route.max_work})
        );
        assert_eq!(next["max_pairs"], requested.max_pairs);
        assert_eq!(next["limit"], requested.limit);
        assert!(next.get("offset").is_none());
        requested.rank_offset = next["rank_offset"]
            .as_u64()
            .ok_or_else(|| invalid("next rank"))? as usize;
    }
    assert_eq!(rows, expected);
    assert_eq!(rows[0].0, 0);
    let c = runtime.context(false)?;
    let legacy = runtime
        .furniture_candidates(seal, request(), &c)?
        .observation
        .ok_or_else(|| invalid("legacy page"))?;
    assert_ne!(legacy["candidates"][0]["item"], rows[0].4);
    assert_eq!(durable(&host), before);
    assert_eq!(calls(&host), native_calls);
    assert!(runtime.original.is_none());
    assert!(runtime.review.is_none());
    Ok(())
}

#[test]
fn ranked_selection_remains_an_ordinary_freshly_reviewed_original_plan() -> Result<()> {
    let host = host_with_observed_floor()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let target = host.native.borrow().capture.selection().target();
    let item = item_entity_id(host.native.borrow().capture.selection().item_id());
    let request = RankedDiscoveryRequest {
        target: Some(target),
        item: Some(item),
        ..ranked_request()
    };
    let before = calls(&host);
    let page = ranked_page(&mut runtime, seal, request, None)?;
    assert_eq!(page["returned"], 1);
    assert_eq!(page["selected_target"], json!(target));
    assert_eq!(page["selected_item"], item.get().to_string());
    assert_eq!(calls(&host), before);
    let mut plan = page["candidates"][0]["plan_selection"].clone();
    plan["deadline_tick"] = json!(runtime.authority.tick.get() + 1000);
    let c = runtime.context(false)?;
    assert!(
        runtime
            .plan(Request::parse(&plan.to_string())?, &c)?
            .prepared_in_opening
    );
    assert_eq!(host.native.borrow().commits, 0);
    commit(&mut runtime)?;
    assert_eq!(host.native.borrow().commits, 1);
    assert!(ranked_page(&mut runtime, seal, request, None).is_err());
    Ok(())
}

#[test]
fn ranked_continuations_pin_session_source_operator_policy_filters_and_page_limits() -> Result<()> {
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let first = ranked_page(&mut runtime, seal, ranked_request(), None)?;
    let witness = pin(&first)?;
    let resume = RankedDiscoveryRequest {
        rank_offset: 1,
        ..ranked_request()
    };
    let item = item_entity_id(host.native.borrow().capture.selection().item_id());
    let target = host.native.borrow().capture.selection().target();
    for changed in [
        RankedDiscoveryRequest { limit: 1, ..resume },
        RankedDiscoveryRequest {
            max_pairs: 512,
            ..resume
        },
        RankedDiscoveryRequest {
            route: RouteRequest {
                max_steps: 101,
                ..resume.route
            },
            ..resume
        },
        RankedDiscoveryRequest {
            route: RouteRequest {
                max_work: 200_000,
                ..resume.route
            },
            ..resume
        },
        RankedDiscoveryRequest {
            item: Some(item),
            ..resume
        },
        RankedDiscoveryRequest {
            target: Some(target),
            ..resume
        },
    ] {
        assert!(
            matches!(ranked_page(&mut runtime, seal, changed, Some(witness)), Err(e) if e.code == ErrorCode::CursorGap)
        );
    }
    let c = runtime.context(false)?;
    let mut policy = host.discovery_policy(&c)?;
    let outside = MapCoord::new(63, 63, 7);
    policy.protected.push(MapCuboid::new(outside, outside)?);
    *host.discovery_override.borrow_mut() = Some(policy);
    let changed = ranked_page(&mut runtime, seal, ranked_request(), None)?;
    assert_eq!(changed["candidates"], first["candidates"]);
    assert_ne!(pin(&changed)?, witness);
    assert!(
        matches!(ranked_page(&mut runtime, seal, resume, Some(witness)), Err(e) if e.code == ErrorCode::CursorGap)
    );
    *host.discovery_override.borrow_mut() = None;
    let mut other = Runtime::from_shell(
        ranked_host()?,
        Mode::Control,
        SessionId::new(772),
        runtime.budget(),
    )?;
    let other_seal = observe(&mut other)?;
    assert_eq!(other_seal, seal);
    assert!(
        matches!(ranked_page(&mut other, other_seal, resume, Some(witness)), Err(e) if e.code == ErrorCode::CursorGap)
    );
    let new = observe(&mut runtime)?;
    assert_ne!(new, seal);
    assert!(ranked_page(&mut runtime, seal, resume, Some(witness)).is_err());
    assert!(
        matches!(ranked_page(&mut runtime, new, resume, Some(witness)), Err(e) if e.code == ErrorCode::CursorGap)
    );
    Ok(())
}

#[test]
fn ranked_discovery_refuses_incomplete_domains_and_expired_or_missing_read_authority() -> Result<()>
{
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let before = durable(&host);
    let native_calls = calls(&host);
    for gate in 0..8 {
        let mut c = runtime.context(gate == 4)?;
        match gate {
            0 => host.evidence.borrow_mut().permitted = false,
            1 => host.policy.set(false),
            2 => c.budget.max_bytes = VIEW_BYTES + LOCAL_BYTES,
            3 => c
                .grants
                .retain(|grant| grant.capability != Capability::Observe),
            5 => c.anchor.tick = GameTick(c.anchor.tick.get() + 1),
            6 => c
                .grants
                .retain(|grant| grant.capability != Capability::Query),
            7 => {
                let raw = host.evidence.borrow().observation.clone();
                let operations = raw.spatial().operations();
                c.budget.max_entities = (1
                    + raw.spatial().terrain().map.cells.len()
                    + operations.items.len()
                    + operations.jobs.jobs.len()
                    + operations.buildings.len()) as u32;
            }
            _ => {}
        }
        assert!(
            runtime
                .ranked_furniture_candidates(seal, ranked_request(), None, &c)
                .is_err(),
            "gate {gate}"
        );
        host.evidence.borrow_mut().permitted = true;
        host.policy.set(true);
    }
    assert!(
        matches!(ranked_page(&mut runtime, seal, RankedDiscoveryRequest { max_pairs: 1, ..ranked_request() }, None), Err(e) if e.code == ErrorCode::BudgetExceeded)
    );
    assert!(
        matches!(ranked_page(&mut runtime, seal, RankedDiscoveryRequest { route: RouteRequest { max_work: 1, ..ranked_request().route }, ..ranked_request() }, None), Err(e) if e.code == ErrorCode::BudgetExceeded)
    );
    assert!(
        ranked_page(
            &mut runtime,
            seal,
            RankedDiscoveryRequest {
                rank_offset: 1,
                ..ranked_request()
            },
            None
        )
        .is_err()
    );
    assert!(ranked_page(&mut runtime, seal, ranked_request(), Some(Digest32::ZERO)).is_err());
    assert!(
        ranked_page(
            &mut runtime,
            seal,
            ranked_request(),
            Some(Digest32::of_bytes(b"unrequested pin"))
        )
        .is_err()
    );
    host.enabled.set(false);
    assert!(
        ranked_page(&mut runtime, seal, ranked_request(), None).is_ok(),
        "discovery requires read authority only"
    );
    let empty = ranked_page(
        &mut runtime,
        seal,
        RankedDiscoveryRequest {
            kind: BuildKind::Chair,
            ..ranked_request()
        },
        None,
    )?;
    assert_eq!(empty["eligible_pairs"], 0);
    assert_eq!(empty["complete"], true);
    assert_eq!(empty["selection"]["minimum_included"], false);
    assert!(empty["next_query"].is_null());
    runtime.source_fenced = true;
    assert!(ranked_page(&mut runtime, seal, ranked_request(), None).is_err());
    assert_eq!(durable(&host), before);
    assert_eq!(calls(&host), native_calls);
    Ok(())
}

#[test]
fn ranked_publication_rechecks_the_complete_host_policy_and_every_control_checkpoint() -> Result<()>
{
    let host = ranked_host()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let before = durable(&host);
    let native_calls = calls(&host);
    let c = runtime.context(false)?;
    let mut changed: DiscoveryPolicy = host.discovery_policy(&c)?;
    let far = MapCoord::new(63, 63, 7);
    changed.protected.push(MapCuboid::new(far, far)?);
    *host.discovery_late_override.borrow_mut() = Some(changed);
    assert!(
        matches!(ranked_page(&mut runtime, seal, ranked_request(), None), Err(e) if e.code == ErrorCode::CapabilityDenied)
    );
    *host.discovery_override.borrow_mut() = None;
    host.environment_calls.set(0);
    ranked_page(&mut runtime, seal, ranked_request(), None)?;
    let checkpoints = host.environment_calls.get();
    assert!(checkpoints > 2);
    for at in 1..=checkpoints {
        host.environment_calls.set(0);
        host.environment_fail_at.set(Some(at));
        assert!(
            matches!(ranked_page(&mut runtime, seal, ranked_request(), None), Err(e) if e.code == ErrorCode::CancellationRequested),
            "checkpoint {at}"
        );
        assert_eq!(runtime.basis.as_ref().map(|basis| basis.seal), Some(seal));
        assert!(runtime.original.is_none());
    }
    host.environment_fail_at.set(None);
    assert_eq!(durable(&host), before);
    assert_eq!(calls(&host), native_calls);
    Ok(())
}
