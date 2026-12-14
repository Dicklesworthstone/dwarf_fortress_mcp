use super::*;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_operations::{LiveOperationsObservation, OperationsProfile};
use dfmcp_adapter::live_spatial::citizens::{
    LiveSpatialCitizenObservation, LiveSpatialCitizenState,
};
use dfmcp_adapter::live_spatial::{LiveSpatialObservation, LiveSpatialState};
use dfmcp_core::{CapabilityGrant, CapabilityScope, RequestId, SessionId, WorkBudget};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use std::cell::Cell as Counter;

fn source() -> Result<LiveSpatialObservation> {
    let operations = LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 7,
            df_version: "df".into(),
            dfhack_version: "dfhack".into(),
            year: 105,
            year_tick: 3,
            paused: true,
            site_id: 2,
            world_folder: "region1".into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 100,
        next_item_id: 100,
        buildings: Vec::new(),
        items: Vec::new(),
        attachments: Vec::new(),
    };
    let floor = Tile {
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
    let mut wall = floor;
    wall.shape = Shape::Wall;
    wall.walkable_region = 0;
    let region = Region {
        origin: [1, 1, 1],
        size: [3, 3, 3],
    };
    let mut cells = vec![Cell::Visible(floor); 27];
    cells[region
        .index([2, 2, 2])
        .ok_or_else(|| invalid("fixture position"))?] = Cell::Visible(wall);
    let map = LiveMapObservation {
        bridge_generation: 7,
        df_version: "df".into(),
        dfhack_version: "dfhack".into(),
        year: 105,
        year_tick: 3,
        paused: true,
        site_id: 2,
        world_folder: "region1".into(),
        map_dimensions: [128, 128, 16],
        map: MapRegion { region, cells },
    };
    let mut bytes = b"DFMS1600".to_vec();
    for part in [
        operations.encode_profile(OperationsProfile::PagedV1_4)?,
        map.encode_payload()?,
    ] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&part);
    }
    LiveSpatialObservation::decode_payload(&bytes, 7, "df".into(), "dfhack".into())
}
fn states() -> Result<(LiveSpatialState, LiveSpatialCitizenState)> {
    let observed = source()?;
    let mut plain = LiveSpatialState::default();
    plain.publish(observed.clone())?;
    let mut citizens = b"DFMC1800".to_vec();
    citizens.extend_from_slice(&0u32.to_be_bytes());
    let mut bytes = b"DFMS1800".to_vec();
    for part in [observed.encode_payload()?, citizens] {
        bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&part);
    }
    let mut inclusive = LiveSpatialCitizenState::default();
    inclusive.publish(LiveSpatialCitizenObservation::decode_payload(
        &bytes,
        7,
        "df".into(),
        "dfhack".into(),
    )?)?;
    Ok((plain, inclusive))
}
fn context<S: SpatialStateView>(state: &S) -> Result<OperationContext> {
    Ok(OperationContext {
        session_id: SessionId::new(3),
        request_id: RequestId::new(1),
        anchor: state
            .snapshot()
            .ok_or_else(|| invalid("fixture snapshot"))?
            .anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_entities: 100_000,
            max_bytes: 16 * 1024 * 1024,
            max_output_tokens: 16_384,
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
    })
}
fn room_request() -> Value {
    json!({"schema":"dfmcp.room-construction-request/2","entrance":[3,2,2],
        "terrain":{"region":{"origin":[2,2,2],"size":[2,1,1]},"floors":[[2,2,2],[3,2,2]],"walls":[]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":2,
            "slots":[{"name":"bed","kind":"bed","target":[2,2,2],"material":null,"subtype":null,"max_distance":100,"after":[]}],"excluded_items":[]}})
}
fn query_input() -> Value {
    json!({"schema":"dfmcp.query/1","query":{"kind":"room_excavation","room_request":room_request().to_string()}})
}

#[test]
fn published_source_is_exact_full_composite_digest_for_both_spatial_profiles() -> Result<()> {
    fn parity<S: SpatialStateView + OperationsStateView>(state: &S) -> Result<Digest32> {
        let c = context(state)?;
        let room = room_construction_request::parse(&room_request().to_string())?;
        let calls = Counter::new(0);
        let admitted = bind_source(state, &c, &room, MAX_WORK, &mut || Ok(()), |map| {
            calls.set(calls.get() + 1);
            map.source_digest()
        })?;
        assert_eq!(calls.get(), 1);
        // Execute the real full encoder/hash independently to establish exact
        // parity, including the enclosing spatial/1.8 domain and citizen frame.
        assert_eq!(admitted.composite_digest, state.source_digest()?);
        assert_ne!(admitted.composite_digest, admitted.map_digest);
        assert_eq!(admitted.work_units, SOURCE_LOOKUP_WORK + 27);
        let result = super::super::execute(state, &c, &query_input())?;
        assert_eq!(
            result["source_digest"],
            admitted.composite_digest.to_string()
        );
        assert_eq!(
            result["source"]["map_digest"],
            admitted.map_digest.to_string()
        );
        assert_eq!(result["status"], "excavation_proposed");
        Ok(admitted.composite_digest)
    }
    let (plain, inclusive) = states()?;
    assert_ne!(parity(&plain)?, parity(&inclusive)?);
    Ok(())
}

#[test]
fn insufficient_source_or_minimum_assessment_allowance_prevents_the_real_map_hash() -> Result<()> {
    let (state, _) = states()?;
    let original = context(&state)?;
    let room = room_construction_request::parse(&room_request().to_string())?;
    let source_work = SOURCE_LOOKUP_WORK + 27;
    for (maximum_work, maximum_bytes, maximum_entities) in [
        (1, original.budget.max_bytes, original.budget.max_entities),
        (
            source_work + 1,
            original.budget.max_bytes,
            original.budget.max_entities,
        ),
        (MAX_WORK, 1, original.budget.max_entities),
        (MAX_WORK, 27 * 80 + 4096 - 1, original.budget.max_entities),
        (MAX_WORK, original.budget.max_bytes, 26),
    ] {
        let mut c = original.clone();
        c.budget.max_bytes = maximum_bytes;
        c.budget.max_entities = maximum_entities;
        let calls = Counter::new(0);
        let error = bind_source(&state, &c, &room, maximum_work, &mut || Ok(()), |map| {
            calls.set(calls.get() + 1);
            map.source_digest()
        })
        .unwrap_err();
        assert_eq!(error.code, ErrorCode::BudgetExceeded);
        assert_eq!(calls.get(), 0, "real map hash ran before admission");
    }
    Ok(())
}

#[test]
fn source_checks_keep_the_selected_anchor_and_cancellation_boundary_before_hashing() -> Result<()> {
    let (state, _) = states()?;
    let c = context(&state)?;
    let room = room_construction_request::parse(&room_request().to_string())?;
    let calls = Counter::new(0);
    let mut stale = c.clone();
    stale.anchor.cursor.sequence += 1;
    let error = bind_source(&state, &stale, &room, MAX_WORK, &mut || Ok(()), |map| {
        calls.set(calls.get() + 1);
        map.source_digest()
    })
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::StaleAnchor);
    assert_eq!(calls.get(), 0);
    for cancel_at in 1..=3 {
        let checks = Counter::new(0);
        let hashes = Counter::new(0);
        let error = bind_source(
            &state,
            &c,
            &room,
            MAX_WORK,
            &mut || {
                checks.set(checks.get() + 1);
                if checks.get() == cancel_at {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "injected source cancellation",
                    ))
                } else {
                    Ok(())
                }
            },
            |map| {
                hashes.set(hashes.get() + 1);
                map.source_digest()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, ErrorCode::CancellationRequested);
        assert_eq!(hashes.get(), usize::from(cancel_at == 3));
    }
    Ok(())
}

#[test]
fn source_and_assessment_work_share_one_exact_query_ceiling() -> Result<()> {
    let (state, _) = states()?;
    let c = context(&state)?;
    let mut input = query_input();
    let result = super::super::execute(&state, &c, &input)?;
    let source = result["source_work_units"]
        .as_u64()
        .ok_or_else(|| invalid("source work missing"))?;
    let assessment = result["assessment_work_units"]
        .as_u64()
        .ok_or_else(|| invalid("assessment work missing"))?;
    let total = result["work_units"]
        .as_u64()
        .ok_or_else(|| invalid("total work missing"))?;
    assert_eq!(total, source + assessment);
    assert_eq!(result["source_work_policy"], SOURCE_WORK_POLICY);
    assert!(total <= MAX_WORK);
    input["query"]["max_work"] = json!(total);
    let exact = super::super::execute(&state, &c, &input)?;
    assert_eq!(exact["work_units"], total);
    assert_eq!(exact["analysis_digest"], result["analysis_digest"]);
    input["query"]["max_work"] = json!(total - 1);
    assert!(
        matches!(super::super::execute(&state, &c, &input), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}
