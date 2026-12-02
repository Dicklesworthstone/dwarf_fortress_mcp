//! Pure native predicate preflight through the actual production dispatcher.
//! Public handles and canonical digest preimages keep their distinct anchors.
use super::*;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_operations::{
    LiveItem, LiveOperationsObservation, LiveOperationsState, item_entity_id,
};
use dfmcp_core::MapCoord;
use dfmcp_world::{FactPresence, FactSource, Value as WorldValue};

fn source() -> Result<LiveOperationsState> {
    let mut state = LiveOperationsState::default();
    state.publish(LiveOperationsObservation {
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
        next_building_id: 100,
        next_item_id: 100,
        buildings: Vec::new(),
        items: [(2, 5, "BED", 5), (3, 5, "BED", 9), (4, 0, "WOOD", 99)]
            .into_iter()
            .map(|(native_id, item_type, type_key, stack_size)| LiveItem {
                native_id,
                item_type,
                type_key: type_key.into(),
                subtype: -1,
                material_type: 420,
                material_index: 0,
                stack_size,
                raw_position: MapCoord::new(1, 2, 3),
                flags: 64,
                container_native_id: None,
                holder_building_native_id: None,
            })
            .collect(),
        attachments: Vec::new(),
    })?;
    Ok(state)
}

fn context(snapshot: &WorldSnapshot) -> OperationContext {
    OperationContext {
        session_id: SessionId::new(7),
        request_id: RequestId::new(1),
        anchor: snapshot.anchor(),
        budget: WorkBudget {
            max_wall_millis: 10_000,
            max_bytes: 512 * MIB,
            max_entities: 8192,
            max_actions: 0,
            max_game_ticks: 0,
            max_output_tokens: MAX_QUERY_TOKENS,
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
    }
}

fn selector() -> Value {
    json!({"op":"field","field":"type_key","comparison":"eq",
        "value":{"type":"text","value":"BED"}})
}

fn quantity() -> Value {
    json!({"kind":"item_quantity","scope":"observed_projection",
        "quantity_unit":"stack_units","predicate":selector()})
}

fn condition(minimum: u64) -> Value {
    json!({"kind":"condition_evaluation","condition":{
        "op":"item_quantity","scope":"observed_projection",
        "quantity_unit":"stack_units","predicate":selector(),
        "comparison":"ge","value":minimum}})
}

fn request(snapshot: &WorldSnapshot, query: Value) -> Value {
    json!({"schema":"dfmcp.query/1","expected_anchor":anchor_json(snapshot.anchor()),
        "query":query})
}

fn inspect(snapshot: &WorldSnapshot, query: Value) -> Result<Value> {
    let input = InspectionRequest::parse(&request(snapshot, query).to_string())?;
    execute_structured(snapshot, &context(snapshot), &input.0)
}

fn check_evidence(result: &Value, snapshot: &WorldSnapshot) {
    assert_eq!(result["anchor"], anchor_json(snapshot.anchor()));
    assert_eq!(
        result["evidence_anchor"],
        structured::anchor_json(snapshot.anchor())
    );
    assert!(result["anchor"].get("game_tick").is_none());
    assert!(result["evidence_anchor"].get("tick").is_none());
    let preimage = if result["kind"] == "condition_evaluation" {
        json!({"domain":"dfmcp-condition-inspection-evidence/1",
            "anchor":result["evidence_anchor"],
            "predicate_digest":result["predicate_digest"],"evaluation":result["evaluation"]})
    } else {
        json!({"domain":"dfmcp-item-quantity/1","anchor":result["evidence_anchor"],
            "quantity":result["quantity"]})
    };
    let expected = Digest32::of_bytes(&serde_json::to_vec(&preimage).expect("evidence encoding"));
    assert_eq!(result["evidence_digest"], expected.to_hex());
    assert_eq!(result["native_captures"], 0);
    assert_eq!(result["watch_registered"], false);
    assert_eq!(result["watch_evaluated"], false);
    assert_eq!(result["coverage"]["absence_proven"], false);
    assert_eq!(result["truncated"], false);
    assert!(result["continuation"].is_null());
    assert!(result.get("_condition_watch_work").is_none());
    assert!(result.get("record").is_none());
}

#[test]
fn stateless_inspection_preserves_public_handles_and_exact_canonical_evidence() -> Result<()> {
    let state = source()?;
    for cursor in [
        ObservationCursor::ORIGIN,
        ObservationCursor {
            epoch: 4,
            sequence: 7,
        },
    ] {
        let mut snapshot = state.snapshot().expect("operations source").clone();
        snapshot.cursor = cursor;
        snapshot.refresh_hash();
        let before = snapshot.canonical_bytes();
        for query in [quantity(), condition(14)] {
            let result = inspect(&snapshot, query.clone())?;
            check_evidence(&result, &snapshot);
            let mut direct = request(&snapshot, query.clone());
            direct["expected_anchor"] = structured::anchor_json(snapshot.anchor());
            let shared = crate::server::semantic_query::evaluate_native_inspection(
                &snapshot,
                &context(&snapshot),
                &direct,
            )?;
            assert_eq!(result["evidence_digest"], shared["evidence_digest"]);
            assert_eq!(result["evaluation"], shared["evaluation"]);
            assert_eq!(result["quantity"], shared["quantity"]);
            assert_eq!(inspect(&snapshot, query)?, result);
            if result["kind"] == "item_quantity" {
                assert_eq!(result["quantity"]["quantity_min"], 14);
                assert_eq!(result["quantity"]["quantity_max"], 14);
                assert_eq!(result["quantity"]["matched_records_min"], 2);
                assert_eq!(result["quantity"]["usable_supply_proven"], false);
                assert_eq!(result["mutation_authority"], false);
            } else {
                assert_eq!(result["evaluation"]["status"], "condition_met");
                assert_eq!(result["evaluation"]["watch_completion_proven"], false);
                assert_eq!(result["evaluation"]["stability_evaluated"], false);
                assert_eq!(result["evaluation"]["deadline_evaluated"], false);
                assert_eq!(result["mutation_dispatched"], false);
            }
        }
        assert_eq!(snapshot.canonical_bytes(), before);
    }
    // Exercise complete intake through the OperationsStateView dispatcher too.
    let snapshot = state.snapshot().expect("operations source");
    for query in [quantity(), condition(14)] {
        let parsed = InspectionRequest::parse(&request(snapshot, query).to_string())?;
        check_evidence(&parsed.execute(&state, &context(snapshot))?, snapshot);
    }
    Ok(())
}

#[test]
fn unknown_membership_and_unknown_quantity_keep_distinct_sound_bounds() -> Result<()> {
    let state = source()?;
    for missing_quantity in [false, true] {
        let mut snapshot = state.snapshot().expect("operations source").clone();
        let field = if missing_quantity {
            "stack_size"
        } else {
            "type_key"
        };
        snapshot
            .graph
            .entities
            .get_mut(&item_entity_id(3))
            .expect("item")
            .fields
            .get_mut(field)
            .expect("native field")
            .presence = Some(FactPresence::Redacted("withheld".into()));
        snapshot.refresh_hash();
        let result = inspect(&snapshot, quantity())?;
        check_evidence(&result, &snapshot);
        let bounds = &result["quantity"];
        assert_eq!(bounds["quantity_min"], 5);
        assert_eq!(bounds["quantity_exact"], false);
        assert_eq!(
            bounds["quantity_max"],
            if missing_quantity {
                Value::Null
            } else {
                json!(14)
            }
        );
        assert_eq!(
            bounds["unestablished_quantity_records"],
            u64::from(missing_quantity)
        );
        assert_eq!(
            bounds["unestablished_membership_records"],
            u64::from(!missing_quantity)
        );
        assert_eq!(
            inspect(&snapshot, condition(5))?["evaluation"]["condition_truth"],
            "true"
        );
        assert_eq!(
            inspect(&snapshot, condition(6))?["evaluation"]["status"],
            "blocked_unknown"
        );
        assert_eq!(
            inspect(&snapshot, condition(15))?["evaluation"]["condition_truth"],
            if missing_quantity { "unknown" } else { "false" }
        );
    }
    Ok(())
}

#[test]
fn native_preflight_does_not_promote_stale_or_untrusted_source_facts() -> Result<()> {
    let state = source()?;
    for cause in 0..4 {
        let mut snapshot = state.snapshot().expect("operations source").clone();
        let fact = snapshot
            .graph
            .entities
            .get_mut(&item_entity_id(3))
            .expect("item")
            .fields
            .get_mut("stack_size")
            .expect("quantity");
        match cause {
            0 => fact.source = FactSource::Replay,
            1 => fact.source_digest = Digest32::ZERO,
            2 => fact.observed_at = GameTick(119),
            _ => fact.presence = Some(FactPresence::Known(WorldValue::U64(999))),
        }
        snapshot.refresh_hash();
        let result = inspect(&snapshot, quantity())?;
        assert_eq!(result["quantity"]["quantity_min"], 5);
        assert!(result["quantity"]["quantity_max"].is_null());
        assert_eq!(result["quantity"]["unestablished_quantity_records"], 1);
        assert_eq!(
            inspect(&snapshot, condition(14))?["evaluation"]["status"],
            "blocked_unknown"
        );
    }
    Ok(())
}

#[test]
fn condition_preflight_keeps_failure_unknown_and_generation_precedence() -> Result<()> {
    let state = source()?;
    let snapshot = state.snapshot().expect("operations source");
    let mut failed = condition(14);
    failed["failure_condition"] = json!({"op":"paused","value":true});
    let result = inspect(snapshot, failed)?;
    assert_eq!(result["evaluation"]["condition_truth"], "true");
    assert_eq!(result["evaluation"]["status"], "failure_condition_met");
    assert_eq!(result["evaluation"]["eligible_success_sample"], false);
    let missing = json!({"op":"field","entity_id":item_entity_id(2).to_string(),
        "generation":1,"field":"native_recipe_requirement","comparison":"eq",
        "value":{"type":"bool","value":true}});
    let result = inspect(
        snapshot,
        json!({"kind":"condition_evaluation",
        "condition":{"op":"not","arg":missing}}),
    )?;
    assert_eq!(result["evaluation"]["status"], "blocked_unknown");
    let result = inspect(
        snapshot,
        json!({"kind":"condition_evaluation",
        "condition":{"op":"any","args":[{"op":"paused","value":true},
            {"op":"field","entity_id":item_entity_id(2).to_string(),"generation":2,
                "field":"stack_size","comparison":"ge","value":{"type":"u64","value":1}}]}}),
    )?;
    assert_eq!(result["evaluation"]["status"], "invalidated_reference");
    assert_eq!(result["evaluation"]["generation_mismatch"], true);
    assert_eq!(result["evaluation"]["eligible_success_sample"], false);
    Ok(())
}

#[test]
fn inspection_rejects_watch_state_and_caller_selected_evidence_policies() -> Result<()> {
    let state = source()?;
    let snapshot = state.snapshot().expect("operations source");
    for query in [quantity(), condition(14)] {
        for field in [
            "key",
            "watch_id",
            "deadline_tick",
            "stable_observations",
            "continuation",
            "evidence_policy",
        ] {
            let mut changed = query.clone();
            changed[field] = json!(1);
            assert!(
                matches!(inspect(snapshot, changed),
                Err(error) if error.code == ErrorCode::InvalidRequest),
                "{field}"
            );
        }
    }
    let laboratory = json!({"kind":"condition_evaluation","condition":{
        "op":"field_sum","scope":"observed_projection","kind":"unit",
        "field":"stack_size","predicate":{"op":"always"},"comparison":"ge","value":1}});
    assert!(matches!(inspect(snapshot, laboratory),
        Err(error) if error.code == ErrorCode::InvalidRequest));
    let watch = json!({"schema":"dfmcp.query/1","query":{"kind":"watch",
        "key":"forbidden","condition":{"op":"paused","value":true},"deadline_tick":200}});
    assert!(InspectionRequest::parse(&watch.to_string()).is_err());
    assert!(
        matches!(crate::server::semantic_query::evaluate_native_inspection(
        snapshot, &context(snapshot), &watch),
        Err(error) if error.code == ErrorCode::InvalidRequest)
    );
    Ok(())
}

#[test]
fn predicate_inspection_preserves_current_authority_and_complete_source_guards() -> Result<()> {
    let state = source()?;
    let snapshot = state.snapshot().expect("operations source");
    let context = context(snapshot);
    for query in [quantity(), condition(14)] {
        let input = request(snapshot, query);
        for (field, value) in [
            ("tick", json!(121)),
            ("sequence", json!(snapshot.cursor.sequence + 1)),
            ("state_hash", json!(Digest32::ZERO.to_hex())),
            ("game_tick", json!(120)),
        ] {
            let mut stale = input.clone();
            stale["expected_anchor"][field] = value;
            assert!(matches!(execute_structured(snapshot, &context, &stale),
                Err(error) if error.code == ErrorCode::StaleAnchor));
        }
        let mut denied = context.clone();
        denied
            .grants
            .retain(|grant| grant.capability != Capability::Query);
        assert!(matches!(execute_structured(snapshot, &denied, &input),
            Err(error) if error.code == ErrorCode::CapabilityDenied));
        let mut expired = context.clone();
        for grant in &mut expired.grants {
            grant.expires_at_tick = Some(GameTick(119));
        }
        assert!(execute_structured(snapshot, &expired, &input).is_err());
        let mut cancelled = context.clone();
        cancelled.cancellation_requested = true;
        assert!(matches!(execute_structured(snapshot, &cancelled, &input),
            Err(error) if error.code == ErrorCode::CancellationRequested));
        let mut insufficient = context.clone();
        insufficient.budget.max_entities = 2;
        assert!(
            matches!(execute_structured(snapshot, &insufficient, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        let mut expired_wall = context.clone();
        expired_wall.budget.max_wall_millis = 0;
        assert!(
            matches!(execute_structured(snapshot, &expired_wall, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        let mut stale_context = context.clone();
        stale_context.anchor.cursor.sequence += 1;
        assert!(
            matches!(execute_structured(snapshot, &stale_context, &input),
            Err(error) if error.code == ErrorCode::StaleAnchor)
        );
        let mut corrupt = snapshot.clone();
        corrupt.paused = false;
        assert!(matches!(execute_structured(&corrupt, &context, &input),
            Err(error) if error.code == ErrorCode::InternalInvariantViolation));
    }
    Ok(())
}

#[test]
fn canonical_evidence_anchor_is_charged_to_the_complete_output_allowance() -> Result<()> {
    let state = source()?;
    let snapshot = state.snapshot().expect("operations source");
    let context = context(snapshot);
    for query in [quantity(), condition(14)] {
        let input = request(snapshot, query);
        let result = execute_structured(snapshot, &context, &input)?;
        let bytes = serde_json::to_vec(&result).expect("complete result").len() as u64;
        let mut limited = context.clone();
        limited.budget.max_bytes = bytes;
        assert_eq!(execute_structured(snapshot, &limited, &input)?, result);
        limited.budget.max_bytes -= 1;
        assert!(matches!(execute_structured(snapshot, &limited, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
        limited = context.clone();
        limited.budget.max_output_tokens = 1;
        assert!(matches!(execute_structured(snapshot, &limited, &input),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    }
    Ok(())
}
