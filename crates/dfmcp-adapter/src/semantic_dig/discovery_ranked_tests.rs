//! Independent proof framing and request-control boundaries for ranked discovery.
use super::*;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, FortressId, GameTick, ObservationCursor, RequestId,
    SessionId, StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::{Region, Tile};

fn context() -> OperationContext {
    OperationContext {
        session_id: SessionId::new(1),
        request_id: RequestId::new(2),
        anchor: StateAnchor {
            fortress_id: FortressId::new(3),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(100),
            state_hash: Digest32::of_bytes(b"ranked discovery source"),
        },
        budget: WorkBudget {
            max_bytes: 1024 * 1024 * 1024,
            max_entities: 32768,
            max_actions: 1,
            max_wall_millis: 60000,
            max_output_tokens: 32768,
            max_game_ticks: 0,
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                max_risk: RiskTier::ReadOnly,
                scope: CapabilityScope::default(),
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    }
}

fn fixture() -> Result<(MapRegion, DiscoveryPolicy, RankedDiscoveryRequest, [u32; 3])> {
    let region = Region {
        origin: [0; 3],
        size: [4, 3, 3],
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
    let mut map = MapRegion {
        region,
        cells: vec![Cell::Visible(tile); region.volume().map_err(|_| invalid("fixture map"))?],
    };
    let index = region
        .index([2, 1, 1])
        .ok_or_else(|| invalid("fixture target"))?;
    map.cells[index] = Cell::Visible(Tile {
        shape: Shape::Wall,
        walkable_region: 0,
        ..tile
    });
    let policy = DiscoveryPolicy {
        scope: MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(31, 31, 3))?,
        protected: Vec::new(),
    };
    let request = RankedDiscoveryRequest {
        width: 1,
        height: 1,
        rank_offset: 0,
        limit: 1,
        max_origins: 2,
    };
    Ok((map, policy, request, [1, 1, 1]))
}

fn run(
    map: &MapRegion,
    policy: &DiscoveryPolicy,
    request: RankedDiscoveryRequest,
    root: [u32; 3],
) -> Result<RankedDiscoveryPage> {
    discover_ranked(map, &[], policy, request, root, &context(), || Ok(()))
}

#[test]
fn complete_scan_witness_reconstructs_from_independent_fixed_records() -> Result<()> {
    let (map, policy, request, root) = fixture()?;
    let page = run(&map, &policy, request, root)?;
    assert_eq!(
        page.candidates
            .iter()
            .map(|r| r.coordinates())
            .collect::<Vec<_>>(),
        vec![[2, 1, 1, 1, 1]]
    );
    assert_eq!(
        page.rejected,
        BTreeMap::from([(DiscoveryBlocker::NotWall, 1)])
    );
    assert_eq!(
        (page.examined, page.total_origins, page.eligible_targets),
        (2, 2, 1)
    );
    // Construct the protocol independently, without calling any production
    // seed/outcome helper. The two fixture origins are explicitly known.
    let mut seed = b"dfmcp.mining-ranked-scan/1\0".to_vec();
    seed.extend_from_slice(b"observed_shortest_approach_steps_z_y_x/1\0");
    for value in [0u32, 0, 0, 4, 3, 3, 1, 1, 1, 1, 1] {
        seed.extend_from_slice(&value.to_be_bytes());
    }
    for value in [0i32, 0, 0, 31, 31, 3] {
        seed.extend_from_slice(&value.to_be_bytes());
    }
    seed.extend_from_slice(&0u32.to_be_bytes());
    let mut digest = Digest32::of_bytes(&seed);
    for (index, target, code, stance) in [
        (0u32, [1u32, 1, 1, 1, 1], 6u8, [0u32; 3]),
        (1u32, [2u32, 1, 1, 1, 1], 0u8, [1u32, 1, 1]),
    ] {
        let mut record = digest.as_bytes().to_vec();
        record.extend_from_slice(&index.to_be_bytes());
        for coordinate in target {
            record.extend_from_slice(&coordinate.to_be_bytes());
        }
        record.push(code);
        record.extend_from_slice(&0u32.to_be_bytes());
        for coordinate in stance {
            record.extend_from_slice(&coordinate.to_be_bytes());
        }
        assert_eq!(record.len(), 73);
        digest = Digest32::of_bytes(&record);
    }
    let mut complete = b"dfmcp.mining-ranked-complete/1\0".to_vec();
    complete.extend_from_slice(digest.as_bytes());
    complete.extend_from_slice(&2u32.to_be_bytes());
    complete.extend_from_slice(&1u32.to_be_bytes());
    assert_eq!(page.scan_witness, Digest32::of_bytes(&complete));
    for request in [
        RankedDiscoveryRequest {
            limit: 32,
            ..request
        },
        RankedDiscoveryRequest {
            rank_offset: 1,
            ..request
        },
        RankedDiscoveryRequest {
            max_origins: 4096,
            ..request
        },
    ] {
        assert_eq!(
            run(&map, &policy, request, root)?.scan_witness,
            page.scan_witness
        );
    }
    Ok(())
}

#[test]
fn scope_and_protected_policy_are_bound_even_when_they_do_not_change_candidates() -> Result<()> {
    let (map, policy, request, root) = fixture()?;
    let baseline = run(&map, &policy, request, root)?;
    let mut larger = policy.clone();
    larger.scope.max.x = 47;
    let enlarged = run(&map, &larger, request, root)?;
    assert_eq!(enlarged.candidates, baseline.candidates);
    assert_eq!(enlarged.approaches, baseline.approaches);
    assert_ne!(enlarged.scan_witness, baseline.scan_witness);
    let mut protected = policy;
    for point in [MapCoord::new(28, 28, 3), MapCoord::new(29, 29, 3)] {
        protected.protected.push(MapCuboid::new(point, point)?);
    }
    let a = run(&map, &protected, request, root)?;
    assert_eq!(a.candidates, baseline.candidates);
    assert_eq!(a.approaches, baseline.approaches);
    assert_ne!(a.scan_witness, baseline.scan_witness);
    protected.protected.reverse();
    let b = run(&map, &protected, request, root)?;
    assert_eq!(a, b);
    Ok(())
}

#[test]
fn complete_work_is_reserved_before_callbacks_and_uses_actual_domain_size() -> Result<()> {
    let (map, policy, request, root) = fixture()?;
    let cost = required_ranked_bytes(&map, 0, &policy, request, root)?;
    assert_eq!(
        cost,
        required_ranked_bytes(
            &map,
            0,
            &policy,
            RankedDiscoveryRequest {
                max_origins: 4096,
                ..request
            },
            root
        )?
    );
    let mut c = context();
    c.budget.max_bytes = cost;
    let admitted = discover_ranked(&map, &[], &policy, request, root, &c, || Ok(()))?;
    assert!(admitted.work_units <= cost / 128);
    for failure in 0..3 {
        let mut c = context();
        let mut requested = request;
        match failure {
            0 => c.budget.max_bytes = cost - 1,
            1 => requested.max_origins = 1,
            _ => c.budget.max_entities = map.cells.len() as u32 - 1,
        }
        let mut checks = 0;
        let result = discover_ranked(&map, &[], &policy, requested, root, &c, || {
            checks += 1;
            Ok(())
        });
        assert_eq!(
            result
                .err()
                .ok_or_else(|| invalid("expected admission refusal"))?
                .code,
            ErrorCode::BudgetExceeded
        );
        assert_eq!(checks, 0, "incomplete admission must precede source work");
    }
    Ok(())
}

#[test]
fn every_control_checkpoint_preserves_its_error_and_never_publishes_a_prefix() -> Result<()> {
    let (map, policy, request, root) = fixture()?;
    let original = map.clone();
    let mut total = 0;
    let complete = discover_ranked(&map, &[], &policy, request, root, &context(), || {
        total += 1;
        Ok(())
    })?;
    assert_eq!(
        complete.approaches.get(&[2, 1, 1, 1, 1]),
        Some(&([1, 1, 1], 0))
    );
    assert!(total >= 8);
    for stop in 1..=total {
        let code = match stop % 3 {
            0 => ErrorCode::CapabilityDenied,
            1 => ErrorCode::CancellationRequested,
            _ => ErrorCode::BudgetExceeded,
        };
        let mut calls = 0;
        let result = discover_ranked(&map, &[], &policy, request, root, &context(), || {
            calls += 1;
            if calls == stop {
                Err(DfmcpError::new(code, "ranked caller control failure"))
            } else {
                Ok(())
            }
        });
        let error = result
            .err()
            .ok_or_else(|| invalid("interrupted result was published"))?;
        assert_eq!(error.code, code);
        assert_eq!(error.message, "ranked caller control failure");
        assert_eq!(calls, stop);
        assert_eq!(map, original);
    }
    Ok(())
}
