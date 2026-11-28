use super::*;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, FortressId, GameTick, ObservationCursor, RequestId,
    WorkBudget,
};
use dfmcp_intent::{Action, DigMode};
use dfmcp_world::terrain::uniform_chunk;
use dfmcp_world::{ChunkCoord, PredicateEvidence, PredicateTruth, TerrainRun, WorldGraph};

fn world() -> WorldSnapshot {
    let coord = ChunkCoord { x: 0, y: 0, z: 10 };
    let mut graph = WorldGraph::default();
    graph
        .chunks
        .insert(coord, uniform_chunk(coord, tile_codes::SOLID_WALL));
    WorldSnapshot::new(
        FortressId::new(978),
        GameTick(10),
        ObservationCursor {
            epoch: 1,
            sequence: 1,
        },
        false,
        graph,
    )
}

fn context(snapshot: &WorldSnapshot) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(978_001),
        request_id: RequestId::new(1),
        anchor: snapshot.anchor(),
        budget: WorkBudget {
            max_entities: 10_000,
            max_bytes: 1024 * 1024,
            max_output_tokens: 65_536,
            max_wall_millis: 60_000,
            max_game_ticks: 1000,
            ..WorkBudget::default()
        },
        grants: vec![CapabilityGrant {
            capability: Capability::Query,
            scope: CapabilityScope {
                fortress_id: Some(snapshot.fortress_id),
                ..CapabilityScope::default()
            },
            max_risk: RiskTier::ReadOnly,
            expires_at_tick: None,
            remaining_uses: None,
        }],
        cancellation_requested: false,
    }
}

fn selected(max_x: i32, comparison: Comparison, value: u64) -> Value {
    json!({"op":"laboratory_terrain_count",
        "areas":[{"min":[0,0,10],"max":[max_x,0,10]}],
        "tile":"floor","comparison":comparison,"value":value})
}

fn inspect(snapshot: &WorldSnapshot, condition: Value) -> Result<Value> {
    laboratory::condition_query(
        snapshot,
        &context(snapshot),
        &json!({"schema":"dfmcp.query/1","query":{
            "kind":"condition_evaluation","condition":condition}}),
    )
}

fn decode(raw: &str) -> Result<Value> {
    serde_json::from_str(raw).map_err(|_| invalid("fixture JSON"))
}

fn typed(condition: Value) -> Result<Condition> {
    serde_json::from_value(condition).map_err(|_| invalid("fixture condition"))
}

fn compare_count(actual: u64, comparison: Comparison, threshold: u64) -> bool {
    match comparison {
        Comparison::Eq => actual == threshold,
        Comparison::Ne => actual != threshold,
        Comparison::Lt => actual < threshold,
        Comparison::Le => actual <= threshold,
        Comparison::Gt => actual > threshold,
        Comparison::Ge => actual >= threshold,
    }
}

#[test]
fn exact_counts_preserve_signed_coordinates_and_complete_source_identity() -> Result<()> {
    let mut snapshot = world();
    let coordinates = [
        [-1, -1, -1],
        [i32::MIN, 0, 0],
        [i32::MAX, 0, 0],
        [0, 0, i32::MAX],
    ];
    for at in coordinates {
        let slot = tile_slot(MapCoord::new(at[0], at[1], at[2]));
        snapshot
            .graph
            .chunks
            .insert(slot.chunk, uniform_chunk(slot.chunk, tile_codes::FLOOR));
    }
    snapshot.refresh_hash();
    let original = snapshot.clone();
    let condition = json!({"op":"laboratory_terrain_count",
        "areas":coordinates.map(|at| json!({"min":at,"max":at})),
        "tile":"floor","comparison":"eq","value":4});
    let result = inspect(&snapshot, condition.clone())?;
    assert_eq!(result["evaluation"]["condition_truth"], "true");
    let fact = &result["evaluation"]["facts"][0];
    assert_eq!(fact["requested_tiles"], 4);
    assert_eq!(fact["matched_min"], 4);
    assert_eq!(fact["matched_max"], 4);
    assert_eq!(fact["count_exact"], true);
    assert_eq!(fact["matching_examples"].as_array().map(Vec::len), Some(2));
    assert_eq!(fact["examples_complete"], false);
    assert_eq!(fact["source_policy"], "laboratory_reference/1");
    assert_eq!(fact["scope"], "requested_laboratory_terrain");
    assert_eq!(fact["native_terrain_proven"], false);
    assert_eq!(fact["game_action_completion_proven"], false);
    assert_eq!(inspect(&snapshot, condition)?, result);
    assert_eq!(snapshot, original);
    Ok(())
}

#[test]
fn all_small_unknown_terrain_masks_match_independent_completion_and_region_oracles() -> Result<()> {
    // Every four-cell combination of floor, known wall and unobserved terrain.
    // Enumerate all possible missing-cell completions for each comparison.
    for encoded in 0..81u32 {
        let mut snapshot = world();
        let mut digits = encoded;
        let mut matched = 0u64;
        let mut unknown = 0u64;
        for x in 0..4 {
            let code = match digits % 3 {
                0 => {
                    matched += 1;
                    tile_codes::FLOOR
                }
                1 => tile_codes::SOLID_WALL,
                _ => {
                    unknown += 1;
                    tile_codes::UNKNOWN
                }
            };
            digits /= 3;
            snapshot.set_tile_code(MapCoord::new(x, 0, 10), code)?;
        }
        snapshot.refresh_hash();
        let region = dfmcp_world::Predicate::RegionTerrain {
            area: MapCuboid::new(MapCoord::new(0, 0, 10), MapCoord::new(3, 0, 10))?,
            tile_code: tile_codes::FLOOR,
        };
        let expected_region = match PredicateEvidence::laboratory(&snapshot)?.evaluate(&region)? {
            PredicateTruth::True => Truth::True,
            PredicateTruth::False => Truth::False,
            PredicateTruth::Unknown => Truth::Unknown,
        };
        for comparison in [
            Comparison::Eq,
            Comparison::Ne,
            Comparison::Lt,
            Comparison::Le,
            Comparison::Gt,
            Comparison::Ge,
        ] {
            for threshold in 0..=5 {
                let all = (matched..=matched + unknown)
                    .all(|count| compare_count(count, comparison, threshold));
                let none = (matched..=matched + unknown)
                    .all(|count| !compare_count(count, comparison, threshold));
                let expected = if all {
                    Truth::True
                } else if none {
                    Truth::False
                } else {
                    Truth::Unknown
                };
                let mut probe = Probe {
                    source_policy: SourcePolicy::LaboratoryReference,
                    ..Probe::default()
                };
                let actual =
                    probe.evaluate(&typed(selected(3, comparison, threshold))?, &snapshot)?;
                assert_eq!(
                    actual, expected,
                    "mask {encoded}, {comparison:?}, {threshold}"
                );
                assert_eq!(probe.facts[0]["matched_min"], matched);
                assert_eq!(probe.facts[0]["matched_max"], matched + unknown);
                if comparison == Comparison::Eq && threshold == 4 {
                    assert_eq!(
                        actual, expected_region,
                        "RegionTerrain parity for {encoded}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn missing_and_malformed_chunks_remain_unknown_even_under_negation() -> Result<()> {
    let coord = ChunkCoord { x: 0, y: 0, z: 10 };
    for variant in 0..7 {
        let mut snapshot = world();
        if variant == 0 {
            snapshot.graph.chunks.clear();
        } else {
            let chunk = snapshot
                .graph
                .chunks
                .get_mut(&coord)
                .ok_or_else(|| invalid("fixture chunk"))?;
            match variant {
                1 => chunk.width = 15,
                2 => chunk.height = 0,
                3 => chunk.terrain_runs.clear(),
                4 => {
                    chunk.terrain_runs = vec![
                        TerrainRun {
                            tile_code: tile_codes::FLOOR,
                            length: 0
                        };
                        256
                    ]
                }
                5 => {
                    chunk.terrain_runs = vec![
                        TerrainRun {
                            tile_code: tile_codes::FLOOR,
                            length: 1
                        };
                        257
                    ]
                }
                _ => {
                    chunk.terrain_runs = vec![
                        TerrainRun {
                            tile_code: tile_codes::FLOOR,
                            length: u32::MAX,
                        },
                        TerrainRun {
                            tile_code: tile_codes::FLOOR,
                            length: u32::MAX,
                        },
                    ]
                }
            }
        }
        snapshot.refresh_hash();
        for selected in [
            selected(0, Comparison::Eq, 1),
            selected(0, Comparison::Ne, 1),
            json!({"op":"not","arg":selected(0, Comparison::Eq, 1)}),
        ] {
            let result = inspect(&snapshot, selected)?;
            assert_eq!(
                result["evaluation"]["condition_truth"], "unknown",
                "variant {variant}"
            );
            assert_eq!(result["evaluation"]["eligible_success_sample"], false);
            assert_eq!(result["evaluation"]["facts"][0]["matched_min"], 0);
            assert_eq!(result["evaluation"]["facts"][0]["matched_max"], 1);
        }
    }
    let mut snapshot = world();
    snapshot.set_tile_code(MapCoord::new(1, 0, 10), tile_codes::UNKNOWN)?;
    snapshot.refresh_hash();
    // A known different tile rules out all-floor completion even beside Unknown.
    assert_eq!(
        inspect(&snapshot, selected(1, Comparison::Eq, 2))?["evaluation"]["condition_truth"],
        "false"
    );
    assert_eq!(
        inspect(&snapshot, selected(1, Comparison::Ne, 2))?["evaluation"]["condition_truth"],
        "true"
    );
    assert_eq!(
        inspect(&snapshot, selected(1, Comparison::Eq, 0))?["evaluation"]["condition_truth"],
        "unknown"
    );
    Ok(())
}

#[test]
fn masks_are_disjoint_bounded_and_shared_across_success_and_failure() -> Result<()> {
    let area = |min, max| Area { min, max };
    assert_eq!(validate(&[area([0, 0, 0], [127, 127, 0])])?, MAX_TILES);
    assert!(validate(&[area([0, 0, 0], [128, 127, 0])]).is_err());
    assert!(validate(&[area([i32::MIN; 3], [i32::MAX; 3])]).is_err());
    assert!(validate(&[area([1, 0, 0], [0, 0, 0])]).is_err());
    assert!(validate(&[]).is_err());
    let units: Vec<_> = (0..64).map(|x| area([x, 0, 0], [x, 0, 0])).collect();
    assert_eq!(validate(&units)?, 64);
    assert!(validate(&vec![area([0, 0, 0], [0, 0, 0]); 65]).is_err());
    assert!(
        matches!(validate(&[area([0,0,0], [1,1,0]), area([1,1,0], [2,2,0])]),
        Err(error) if error.code == ErrorCode::InvalidRequest)
    );
    let snapshot = world();
    let condition = selected(8192, Comparison::Ge, 1);
    let input = json!({"schema":"dfmcp.query/1","query":{
        "kind":"condition_evaluation","condition":condition,"failure_condition":condition}});
    assert!(
        matches!(laboratory::condition_query(&snapshot,&context(&snapshot),&input),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut success = selected(0, Comparison::Ge, 1);
    success["areas"] = json!(
        (0..33)
            .map(|x| json!({"min":[x,0,10],"max":[x,0,10]}))
            .collect::<Vec<_>>()
    );
    let mut failure = success.clone();
    failure["areas"]
        .as_array_mut()
        .ok_or_else(|| invalid("fixture areas"))?
        .pop();
    let input = json!({"schema":"dfmcp.query/1","query":{
        "kind":"condition_evaluation","condition":success,"failure_condition":failure}});
    assert!(
        matches!(laboratory::condition_query(&snapshot,&context(&snapshot),&input),
        Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn canonical_lookup_hash_authority_and_work_bounds_precede_terrain_truth() -> Result<()> {
    let snapshot = world();
    let mut aliased = snapshot.clone();
    let chunk = aliased
        .graph
        .chunks
        .values_mut()
        .next()
        .ok_or_else(|| invalid("fixture chunk"))?;
    chunk.coord.x = 1;
    aliased.refresh_hash();
    assert!(inspect(&aliased, selected(0, Comparison::Eq, 0)).is_err());
    let mut corrupted = snapshot.clone();
    corrupted.state_hash = Digest32::ZERO;
    assert!(inspect(&corrupted, selected(0, Comparison::Eq, 0)).is_err());
    let input = json!({"schema":"dfmcp.query/1","query":{
        "kind":"condition_evaluation","condition":selected(0, Comparison::Eq, 0)}});
    for variant in 0..4 {
        let mut ctx = context(&snapshot);
        match variant {
            0 => ctx.grants.clear(),
            1 => ctx.cancellation_requested = true,
            2 => ctx.budget.max_wall_millis = 0,
            _ => ctx.budget.max_output_tokens = 1,
        }
        assert!(laboratory::condition_query(&snapshot, &ctx, &input).is_err());
    }
    for missing in [false, true] {
        let mut source = snapshot.clone();
        if missing {
            source.graph.chunks.clear();
            source.refresh_hash();
        }
        let mut probe = Probe {
            source_policy: SourcePolicy::LaboratoryReference,
            ..Probe::default()
        };
        let mut budget = EvaluationBudget::new(60_000);
        budget.used = MAX_EVALUATION_WORK - 1;
        assert!(
            matches!(probe.evaluate_bounded(&typed(selected(0,Comparison::Eq,0))?,
            &source,&mut budget), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        assert!(probe.facts.is_empty());
    }
    // One known cell charges its complete three run scans as well as its node/cell.
    let mut probe = Probe {
        source_policy: SourcePolicy::LaboratoryReference,
        ..Probe::default()
    };
    let mut budget = EvaluationBudget::new(60_000);
    budget.used = MAX_EVALUATION_WORK - 4;
    assert!(
        matches!(probe.evaluate_bounded(&typed(selected(0,Comparison::Eq,0))?,
        &snapshot,&mut budget), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    assert!(probe.facts.is_empty());
    Ok(())
}

#[test]
fn native_preflight_watch_and_replay_refuse_lab_terrain_in_every_boolean_position() -> Result<()> {
    let snapshot = world();
    let condition = selected(0, Comparison::Eq, 0);
    let true_branch = json!({"op":"tick_at_least","value":0});
    for nested in [
        condition.clone(),
        json!({"op":"not","arg":condition}),
        json!({"op":"all","args":[true_branch.clone(),condition.clone()]}),
        json!({"op":"any","args":[true_branch.clone(),condition]}),
    ] {
        for failure_position in [false, true] {
            let mut query = json!({"kind":"condition_evaluation","condition":nested});
            if failure_position {
                query["failure_condition"] = query["condition"].clone();
                query["condition"] = true_branch.clone();
            }
            assert!(
                matches!(super::super::super::condition_query(&snapshot,&context(&snapshot),
                &json!({"schema":"dfmcp.query/1","query":query})),
                Err(error) if error.code == ErrorCode::InvalidRequest)
            );
            let mut definition = query.clone();
            definition
                .as_object_mut()
                .ok_or_else(|| invalid("fixture query"))?
                .remove("kind");
            definition["deadline_tick"] = json!(100);
            assert!(
                matches!(HistoricalWatchReplay::new(&definition,snapshot.anchor(),1,1,
                Digest32::of_bytes(b"terrain-native-refusal"),&context(&snapshot)),
                Err(error) if error.code == ErrorCode::InvalidRequest)
            );
            query["kind"] = json!("watch");
            query["key"] = json!("terrain-native-refusal");
            query["deadline_tick"] = json!(100);
            let store = Mutex::new(Store::default());
            assert!(
                matches!(super::super::super::execute_in(&store,&snapshot,&context(&snapshot),
                &json!({"schema":"dfmcp.query/1","query":query}),|value| Ok(value.to_string())),
                Err(error) if error.code == ErrorCode::InvalidRequest)
            );
            assert!(lock(&store)?.entries.is_empty());
        }
    }
    assert!(
        matches!(Probe::default().evaluate(&typed(selected(0,Comparison::Eq,0))?,&snapshot),
        Err(error) if error.code == ErrorCode::InvalidRequest)
    );
    Ok(())
}

fn bump_cursor(snapshot: &mut WorldSnapshot) -> Result<()> {
    snapshot.cursor = snapshot
        .cursor
        .checked_next()
        .ok_or_else(|| bounded("fixture cursor"))?;
    snapshot.refresh_hash();
    Ok(())
}

fn poll(store: &Mutex<Store>, snapshot: &WorldSnapshot, request: Value) -> Result<Value> {
    decode(&super::super::super::execute_in_policy(
        store,
        snapshot,
        &context(snapshot),
        &json!({"schema":"dfmcp.query/1","query":request}),
        SourcePolicy::LaboratoryReference,
        |value| Ok(value.to_string()),
    )?)
}

#[test]
fn real_excavation_drives_stable_watch_completion_and_the_same_historical_replay() -> Result<()> {
    let mut snapshot = world();
    let original = snapshot.clone();
    let condition = selected(1, Comparison::Eq, 2);
    let definition = json!({"condition":condition,"deadline_tick":110,
        "poll_interval_ticks":5,"stable_observations":2});
    assert_eq!(
        inspect(&snapshot, condition.clone())?["evaluation"]["condition_truth"],
        "false"
    );
    let store = Mutex::new(Store::default());
    let mut request = definition.clone();
    request["kind"] = json!("watch");
    request["key"] = json!("excavation-mask");
    let registered = poll(&store, &snapshot, request)?;
    let handle = registered["record"]["watch"]
        .as_str()
        .ok_or_else(|| invalid("fixture watch"))?
        .to_owned();
    assert_eq!(registered["record"]["status"], "waiting");
    assert_eq!(snapshot, original);
    let mut history = vec![snapshot.clone()];
    let action = Action::DesignateDig {
        area: MapCuboid::new(MapCoord::new(0, 0, 10), MapCoord::new(1, 0, 10))?,
        mode: DigMode::Mine,
    };
    dfmcp_intent::effects::apply_effect(&mut snapshot, &action, "terrain-watch-real-dig")?;
    bump_cursor(&mut snapshot)?;
    history.push(snapshot.clone());
    let mut result = poll(
        &store,
        &snapshot,
        json!({"kind":"poll_watch","watch":handle}),
    )?;
    assert_eq!(result["record"]["status"], "waiting");
    let mut observed_partial = false;
    for _ in 0..20 {
        let mut shadow = snapshot.clone();
        shadow.tick = shadow
            .tick
            .checked_add(5)
            .ok_or_else(|| bounded("fixture tick"))?;
        dfmcp_intent::effects::advance_effects(&mut shadow, 5)?;
        bump_cursor(&mut shadow)?;
        snapshot = shadow;
        history.push(snapshot.clone());
        result = poll(
            &store,
            &snapshot,
            json!({"kind":"poll_watch","watch":handle}),
        )?;
        observed_partial |= result["record"]["evaluation"]["facts"][0]["matched_min"] == 1;
        if result["record"]["terminal"] == true {
            break;
        }
    }
    assert!(
        observed_partial,
        "real mining should expose a one-tile intermediate frontier"
    );
    assert_eq!(result["record"]["status"], "satisfied", "{result}");
    assert_eq!(result["record"]["stable_observations"], 2);
    assert_eq!(result["record"]["definition"]["condition"], condition);
    assert_eq!(result["record"]["evaluation"]["facts"][0]["matched_min"], 2);
    let frozen = snapshot.clone();
    let repeated = poll(
        &store,
        &snapshot,
        json!({"kind":"poll_watch","watch":handle}),
    )?;
    assert_eq!(repeated["record"], result["record"]);
    assert_eq!(
        inspect(&snapshot, condition.clone())?["evaluation"]["condition_truth"],
        "true"
    );
    assert_eq!(
        inspect(&original, condition)?["evaluation"]["condition_truth"],
        "false"
    );
    assert_eq!(snapshot, frozen);
    let mut replay = HistoricalWatchReplay::laboratory(
        &definition,
        original.anchor(),
        history.len() as u64,
        Digest32::of_bytes(b"real-excavation-history"),
        &context(&snapshot),
    )?;
    for (index, sample) in history.iter().enumerate() {
        replay.advance(index as u64 + 1, sample, &context(&snapshot))?;
    }
    let replayed = replay.finish(true, &context(&snapshot))?;
    assert_eq!(replayed["status"], "satisfied");
    assert_eq!(replayed["stable_observations"], 2);
    assert_eq!(replayed["evaluation"]["facts"][0]["matched_min"], 2);
    assert_eq!(replayed["watch_registered"], false);
    assert_eq!(snapshot, frozen);
    Ok(())
}

#[test]
fn terrain_poll_publication_failure_is_atomic_and_restore_invalidates_the_original_mask()
-> Result<()> {
    let mut snapshot = world();
    let store = Mutex::new(Store::default());
    let anchor_before = snapshot.anchor();
    let registered = poll(
        &store,
        &snapshot,
        json!({"kind":"watch","key":"terrain-atomic",
        "condition":selected(0,Comparison::Eq,1),"deadline_tick":100,"stable_observations":2}),
    )?;
    let handle = registered["record"]["watch"]
        .as_str()
        .ok_or_else(|| invalid("fixture watch"))?
        .to_owned();
    snapshot.set_tile_code(MapCoord::new(0, 0, 10), tile_codes::FLOOR)?;
    snapshot.tick = GameTick(11);
    bump_cursor(&mut snapshot)?;
    let request = json!({"schema":"dfmcp.query/1","query":{"kind":"poll_watch","watch":handle}});
    let refused = super::super::super::execute_in_policy(
        &store,
        &snapshot,
        &context(&snapshot),
        &request,
        SourcePolicy::LaboratoryReference,
        |_| Err(bounded("test publication refusal")),
    );
    assert!(matches!(refused,Err(error) if error.code == ErrorCode::BudgetExceeded));
    let retained = lock(&store)?
        .entries
        .values()
        .next()
        .ok_or_else(|| invalid("fixture watch"))?
        .detail(anchor_before);
    assert_eq!(retained, registered["record"]);
    let accepted = poll(
        &store,
        &snapshot,
        json!({"kind":"poll_watch","watch":handle}),
    )?;
    assert_eq!(accepted["record"]["status"], "candidate");
    snapshot.cursor.epoch += 1;
    snapshot.cursor.sequence = 0;
    snapshot.refresh_hash();
    let restored = poll(
        &store,
        &snapshot,
        json!({"kind":"poll_watch","watch":handle}),
    )?;
    assert_eq!(restored["record"]["status"], "invalidated");
    assert_eq!(restored["record"]["stable_observations"], 0);
    Ok(())
}
