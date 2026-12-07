use super::*;
use dfmcp_adapter::semantic_furniture::discovery::DiscoveryRequest;
use dfmcp_world::map_region::{Cell as MapCell, MapRegion, Region, Shape, Tile};

#[path = "discovery_ranked_tests.rs"]
mod ranked_tests;

fn request() -> DiscoveryRequest {
    DiscoveryRequest {
        kind: BuildKind::Bed,
        item: None,
        target: None,
        route: None,
        offset: 0,
        limit: 16,
        max_pairs: 256,
    }
}

/// Expand the existing independently encoded spatial fixture to include the
/// native target halo and the original ground item; preserve source and IDs.
fn host_with_observed_floor() -> Result<Host> {
    let host = Host::new()?;
    let original = host.evidence.borrow().observation.clone();
    let capture = host.native.borrow().capture.clone();
    let target = capture.selection().target();
    let BuildItem::Visible(item) = capture.item() else {
        return Err(invalid("fixture item"));
    };
    let p = item.position();
    let origin = [
        target[0].saturating_sub(1).min(p[0]),
        target[1].saturating_sub(1).min(p[1]),
        target[2].min(p[2]),
    ];
    let last = [
        (target[0] + 2).min(capture.dimensions()[0] - 1).max(p[0]),
        (target[1] + 1).max(p[1]),
        target[2].max(p[2]),
    ];
    let region = Region {
        origin,
        size: std::array::from_fn(|axis| last[axis] - origin[axis] + 1),
    };
    let tile = Tile {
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
    };
    let mut terrain = original.spatial().terrain().clone();
    terrain.map = MapRegion {
        region,
        cells: vec![
            MapCell::Visible(tile);
            region.volume().map_err(|_| invalid("fixture region"))?
        ],
    };
    let operations = original
        .spatial()
        .operations()
        .encode_profile(OperationsProfile::PagedV1_4)?;
    let terrain_bytes = terrain.encode_payload()?;
    let mut spatial = b"DFMS1600".to_vec();
    for part in [&operations, &terrain_bytes] {
        spatial.extend_from_slice(&(part.len() as u32).to_be_bytes());
        spatial.extend_from_slice(part);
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
        terrain.df_version,
        terrain.dfhack_version,
    )?;
    Ok(host)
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

fn change_retained_temperature(host: &Host) -> Result<()> {
    let original = host.evidence.borrow().observation.clone();
    let mut terrain = original.spatial().terrain().clone();
    let Some(MapCell::Visible(tile)) = terrain.map.cells.first_mut() else {
        return Err(invalid("fixture visible tile"));
    };
    assert_eq!(tile.temperature_1, 10015);
    tile.temperature_1 = 10016;
    replace_observation(host, original.spatial().operations(), &terrain)
}

fn observe(runtime: &mut Runtime<Host>) -> Result<Digest32> {
    let c = runtime.context(false)?;
    runtime.observe(&c)?;
    runtime
        .basis
        .as_ref()
        .map(|basis| basis.seal)
        .ok_or_else(|| invalid("fixture basis"))
}

#[test]
fn candidate_selection_feeds_the_existing_plan_and_never_prepares_during_discovery() -> Result<()> {
    let host = host_with_observed_floor()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let target = host.native.borrow().capture.selection().target();
    let requested = DiscoveryRequest {
        target: Some(target),
        ..request()
    };
    let before = (
        host.native_disk.durable(),
        host.associations.durable(),
        host.archive.durable(),
        host.history.durable(),
    );
    let calls = (
        host.native.borrow().connections,
        host.native.borrow().prepares,
        host.native.borrow().commits,
        host.evidence.borrow().opened,
        host.evidence.borrow().reads,
    );
    let c = runtime.context(false)?;
    let result = runtime
        .furniture_candidates(seal, requested, &c)?
        .observation
        .ok_or_else(|| invalid("discovery page absent"))?;
    assert_eq!(result["returned"], 1);
    assert_eq!(result["native_calls"], 0);
    assert_eq!(result["game_mutation_dispatched"], false);
    assert_eq!(result["candidate_status"], "requires_fresh_native_capture");
    assert_eq!(result["candidates"][0]["target"], json!(target));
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
            host.native.borrow().prepares,
            host.native.borrow().commits,
            host.evidence.borrow().opened,
            host.evidence.borrow().reads
        )
    );
    assert!(runtime.original.is_none());
    assert!(runtime.review.is_none());
    let mut plan = result["candidates"][0]["plan_selection"].clone();
    plan["deadline_tick"] = json!(c.anchor.tick.get() + 1000);
    let c = runtime.context(false)?;
    let planned = runtime.plan(Request::parse(&plan.to_string())?, &c)?;
    assert!(planned.prepared_in_opening);
    assert_eq!(host.native.borrow().commits, 0);
    commit(&mut runtime)?;
    assert_eq!(host.native.borrow().commits, 1);
    let c = runtime.context(false)?;
    assert!(runtime.furniture_candidates(seal, requested, &c).is_err());
    Ok(())
}

#[test]
fn discovery_rechecks_source_authority_budget_and_exact_anchor() -> Result<()> {
    let host = host_with_observed_floor()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let seal = observe(&mut runtime)?;
    let original = host.native_disk.durable();
    for gate in 0..7 {
        let mut c = runtime.context(gate == 4)?;
        match gate {
            0 => host.evidence.borrow_mut().permitted = false,
            1 => host.policy.set(false),
            2 => c.budget.max_bytes = VIEW_BYTES + LOCAL_BYTES,
            3 => c
                .grants
                .retain(|grant| grant.capability != Capability::Observe),
            5 => c.anchor.tick = GameTick(c.anchor.tick.get() + 1),
            6 => {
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
            runtime.furniture_candidates(seal, request(), &c).is_err(),
            "gate {gate}"
        );
        assert_eq!(runtime.basis.as_ref().map(|b| b.seal), Some(seal));
        assert!(runtime.original.is_none());
        host.evidence.borrow_mut().permitted = true;
        host.policy.set(true);
    }
    host.enabled.set(false);
    let c = runtime.context(false)?;
    assert!(
        runtime
            .furniture_candidates(seal, request(), &c)?
            .observation
            .is_some(),
        "retained-source discovery does not need placement authority"
    );
    assert_eq!(host.native_disk.durable(), original);
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}

#[test]
fn pages_preserve_filters_and_old_or_fenced_observations_are_refused() -> Result<()> {
    let host = host_with_observed_floor()?;
    let mut runtime = host.runtime(Mode::Control)?;
    let old = observe(&mut runtime)?;
    let heartbeat = observe(&mut runtime)?;
    assert_eq!(old, heartbeat);
    let c = runtime.context(false)?;
    assert!(runtime.furniture_candidates(old, request(), &c).is_ok());
    change_retained_temperature(&host)?;
    let new = observe(&mut runtime)?;
    assert_ne!(old, new);
    let c = runtime.context(false)?;
    assert!(runtime.furniture_candidates(old, request(), &c).is_err());
    let item = item_entity_id(host.native.borrow().capture.selection().item_id());
    let requested = DiscoveryRequest {
        item: Some(item),
        limit: 1,
        max_pairs: 1,
        ..request()
    };
    let c = runtime.context(false)?;
    let result = runtime
        .furniture_candidates(new, requested, &c)?
        .observation
        .ok_or_else(|| invalid("discovery page"))?;
    let next = result["next_query"]
        .as_object()
        .ok_or_else(|| invalid("missing next query"))?;
    assert_eq!(next["expected_observation"], new.to_hex());
    assert_eq!(next["item"], item.get().to_string());
    assert_eq!(next["kind"], "bed");
    assert_eq!(next["limit"], 1);
    assert_eq!(next["max_pairs"], 1);
    assert_eq!(next["offset"], result["examined_pairs"]);
    runtime.authority.tick = GameTick(runtime.authority.tick.get() + 1);
    let c = runtime.context(false)?;
    assert!(matches!(runtime.furniture_candidates(new, request(), &c),
        Err(cause) if cause.code == ErrorCode::StaleAnchor));
    runtime.source_fenced = true;
    let c = runtime.context(false)?;
    assert!(runtime.furniture_candidates(new, request(), &c).is_err());
    assert_eq!(host.native.borrow().commits, 0);
    Ok(())
}
