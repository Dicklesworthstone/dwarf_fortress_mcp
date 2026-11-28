//! Complete publication preserves shared proof, current anchors and goal truth.

mod shared_predicates {
    //! Complete publication of shared plan proof remains an atomic read contract.

    use super::super::*;
    use dfmcp_core::WorkBudget;

    fn projection() -> TemporalResponseProjection {
        let mut active_work = crate::agent_turn::empty_active_work();
        active_work["actions"] = json!([{"action_id":"previous-harvest", "state":"Verified",
            "work_state":{"state":"quiescent", "quiescent":true}}]);
        active_work["carried_obligations"] =
            json!([{"action_id":"recovered-step", "state":"indeterminate"}]);
        TemporalResponseProjection {
            session_id: "801".to_owned(),
            request_id: "12".to_owned(),
            anchor: json!({"fortress_id":"19", "epoch":1, "sequence":3,
                "game_tick":101, "state_hash":"b".repeat(64)}),
            paused: false,
            budget: WorkBudget {
                max_bytes: 65_536,
                max_output_tokens: 16_384,
                ..WorkBudget::default()
            },
            active_work,
            objectives: json!([{"plan_digest":"old-plan", "status":"achieved",
                "predicate_truth":"true", "semantic_output_goal":{"predicate_truth":"false"},
                "resource_reserve":{"status":"work_required", "epistemic":"predicted"},
                "physical_quiescent":true, "needs_replan":true}]),
        }
    }

    fn payload(view: &TemporalResponseProjection) -> Value {
        let digest = "a".repeat(64);
        json!({
            "ok":true, "kind":"resource_production_continuation",
            "schema":"dfmcp.resource-production/2", "version":2,
            "plan_digest":digest, "session_id":view.session_id, "anchor":view.anchor,
            "terminal_condition":{"$ref":"/predicates/0"},
            "steps":[{"step":0, "kind":"create_work_order", "capability":"configure_production",
                "risk":"reversible", "depends_on":[], "compensable":false,
                "postconditions":[{"$ref":"/predicates/1"}],
                "obligation":{"terminal":{"$ref":"/predicates/1"}, "deadline_tick":501,
                    "poll_interval_ticks":10, "stable_observations":2}}],
            "predicates":[
                {"field":{"entity_id":"9000", "field":"stock.item.BED", "op":"ge", "value":22}},
                {"field":{"entity_id":"9001", "field":"amount_remaining", "op":"eq", "value":0}}
            ],
            "predicate_encoding":{"schema":"dfmcp.plan-predicate-references/1", "scope":"same_response",
                "plan_digest":digest, "values_pointer":"/predicates", "complete":true,
                "projection":"readable_predicate_json", "exact_typed_contract":"retained_plan_archive",
                "order":"terminal_then_steps_postconditions_then_obligation_children_first"},
            "production":{"resource_workflow":{"schema":"dfmcp.production-resource-workflow/2",
                "stage":"production", "original_request":{"template":"production",
                    "quotas":[{"item":"BED", "minimum":22}], "reserve_until_tick":6001}},
                "continuation":{"parent_plan_digest":"parent", "root_plan_digest":"root",
                    "reserve_until_tick":6001, "requires_explicit_commit":true}},
            "forecast":{"epistemic_state":"predicted", "predicted_complete":true,
                "reserve_forecast":{"predicted_goal_truth":"true", "continuous_maintenance_proven":false}},
            "source_work":{"records":20, "canonical_bytes":4096},
            "max_risk":"reversible", "requires_checkpoint":false,
            "next_step":{"tool":"fortress.commit", "arguments":{
                "session_id":view.session_id, "plan_digest":digest}}
        })
    }

    fn pending(input: &Value) -> Value {
        json!({"plan_digest":input["plan_digest"], "state":"prepared", "anchor":input["anchor"],
            "step_count":1, "steps_reference":{"scope":"same_response", "json_pointer":"/steps",
                "plan_digest":input["plan_digest"], "complete":true},
            "minimum_safe_next_step":input["next_step"]})
    }

    fn query_work() -> Value {
        json!({"query_baselines":[{"baseline":"qb1:retained"}],
            "query_watches":[], "condition_watches":[]})
    }

    #[test]
    fn shared_review_publishes_all_proofs_current_work_and_goal_distinctions() -> Result<()> {
        let view = projection();
        let input = payload(&view);
        let output = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let result: Value = serde_json::from_str(&output).map_err(|_| invariant("test packet"))?;
        for field in [
            "steps",
            "predicates",
            "predicate_encoding",
            "terminal_condition",
            "production",
            "forecast",
        ] {
            assert_eq!(result[field], input[field], "complete {field}");
        }
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"],
            view.objectives
        );
        for field in ["actions", "carried_obligations"] {
            assert_eq!(
                result["agent_turn"]["active_work"][field],
                view.active_work[field]
            );
        }
        assert_eq!(
            result["agent_turn"]["active_work"]["query_baselines"],
            query_work()["query_baselines"]
        );
        let reference = &result["agent_turn"]["active_work"]["pending_plans"][0]["steps_reference"];
        assert_eq!(reference["complete"], true);
        assert_eq!(
            reference["predicate_encoding_pointer"],
            "/predicate_encoding"
        );
        assert_eq!(result["publication"], "complete_before_pending_plan_change");
        assert_eq!(result["game_effect"], "none");
        Ok(())
    }

    #[test]
    fn compact_review_preserves_complete_proof_current_work_and_exact_budget_boundary() -> Result<()>
    {
        let mut view = projection();
        let mut input = payload(&view);
        input["steps"][0]["postconditions"] = json!(vec![json!({"$ref":"/predicates/1"}); 64]);
        let original_steps = crate::sealed_plan_review::expanded_steps(&input)?;
        view.budget.max_bytes = 9_999;
        let full = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let v1: Value = serde_json::from_str(&full).map_err(|_| invariant("test packet"))?;
        assert_eq!(
            v1["predicate_encoding"]["schema"],
            "dfmcp.plan-predicate-references/1"
        );
        view.budget.max_bytes = (full.len() - 1) as u64;
        let shrunk = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let result: Value = serde_json::from_str(&shrunk).map_err(|_| invariant("test packet"))?;
        assert_eq!(
            result["predicate_encoding"]["schema"],
            "dfmcp.plan-predicate-references/2"
        );
        assert_eq!(
            crate::sealed_plan_review::expanded_steps(&result)?,
            original_steps
        );
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"],
            v1["agent_turn"]["briefing"]["objectives"]
        );
        assert_eq!(
            result["agent_turn"]["active_work"],
            v1["agent_turn"]["active_work"]
        );
        for field in [
            "production",
            "forecast",
            "anchor",
            "current_anchor",
            "anchor_encoding",
        ] {
            assert_eq!(result[field], v1[field], "{field}");
        }
        assert!(shrunk.len() < full.len());
        view.budget.max_bytes = shrunk.len() as u64;
        assert_eq!(
            finish(&view, input.clone(), query_work(), Some(pending(&input)))?.len(),
            shrunk.len()
        );
        view.budget.max_bytes -= 1;
        assert!(
            matches!(finish(&view, input.clone(), query_work(), Some(pending(&input))),
                Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        assert_eq!(
            crate::sealed_plan_review::expanded_steps(&input)?,
            original_steps
        );
        Ok(())
    }

    #[test]
    fn guard_sharing_publishes_complete_work_at_the_exact_byte_boundary() -> Result<()> {
        let mut view = projection();
        let mut input = payload(&view);
        // Repeated literal model/source data dominates this complete review.
        // Reference-shaped leaf data must retain its original meaning.
        let guard = json!({"field":{"entity_id":"9000", "field":"workforce.model",
            "op":"eq", "value":{"$ref":"/predicates/99999", "model":"m".repeat(512)}}});
        input["steps"][0]["preconditions"] = json!(vec![guard; 64]);
        input["steps"][0]["postconditions"] = json!(vec![json!({"$ref":"/predicates/1"}); 64]);
        let original = input.clone();
        let original_steps = crate::sealed_plan_review::expanded_steps(&input)?;
        let full = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let full_packet: Value =
            serde_json::from_str(&full).map_err(|_| invariant("test packet"))?;
        assert!(full_packet.get("precondition_encoding").is_none());

        view.budget.max_bytes = 9_999;
        let shared = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let result: Value = serde_json::from_str(&shared).map_err(|_| invariant("test packet"))?;
        assert!((1_001..9_999).contains(&shared.len()));
        assert!(shared.len() < full.len());
        assert_eq!(
            result["precondition_encoding"]["schema"],
            "dfmcp.plan-precondition-references/1"
        );
        assert_eq!(result["precondition_encoding"]["complete"], true);
        assert_eq!(result["steps"][0]["preconditions"], json!(vec![0; 64]));
        assert_eq!(
            crate::sealed_plan_review::expanded_steps(&result)?,
            original_steps
        );
        let mut expected_work = full_packet["agent_turn"]["active_work"].clone();
        expected_work["pending_plans"][0]["steps_reference"]["precondition_encoding_pointer"] =
            json!("/precondition_encoding");
        assert_eq!(result["agent_turn"]["active_work"], expected_work);
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"],
            full_packet["agent_turn"]["briefing"]["objectives"]
        );
        for field in [
            "plan_digest",
            "production",
            "forecast",
            "anchor",
            "current_anchor",
            "anchor_encoding",
            "next_step",
        ] {
            assert_eq!(result[field], full_packet[field], "complete {field}");
        }
        assert!(
            result["agent_turn"]["briefing"]
                .get("objective_projection")
                .is_none()
        );
        assert_eq!(result["publication"], "complete_before_pending_plan_change");

        // All ceilings here have four digits, so serializing the admitted
        // allowance preserves packet length at the exact boundary.
        view.budget.max_bytes = shared.len() as u64;
        let exact = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        assert_eq!(exact.len(), shared.len());
        view.budget.max_bytes -= 1;
        assert!(
            matches!(finish(&view, input.clone(), query_work(), Some(pending(&input))),
                Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        assert_eq!(input, original, "publication changed source custody");

        // A caller supplying an already valid shared review receives the same
        // explicit decoder discovery even when no further fallback is needed.
        let mut encoded = input.clone();
        assert!(crate::sealed_plan_review::compact_preconditions(
            &mut encoded
        )?);
        view.budget.max_bytes = 65_536;
        let republished = finish(
            &view,
            encoded.clone(),
            query_work(),
            Some(pending(&encoded)),
        )?;
        let result: Value =
            serde_json::from_str(&republished).map_err(|_| invariant("test packet"))?;
        assert_eq!(
            result["agent_turn"]["active_work"]["pending_plans"][0]["steps_reference"]["precondition_encoding_pointer"],
            "/precondition_encoding"
        );
        assert_eq!(
            crate::sealed_plan_review::expanded_steps(&result)?,
            original_steps
        );
        Ok(())
    }

    #[test]
    fn existing_guard_encodings_keep_historical_fallback_available() -> Result<()> {
        for compact_predicates in [false, true] {
            let mut view = projection();
            view.objectives[0]["plan_digest"] = json!("d".repeat(64));
            view.objectives[0]["original_source"] = json!({"retained":"x".repeat(16_384)});
            let mut input = payload(&view);
            input["steps"][0]["preconditions"] = json!(vec![
                json!({"field":{"entity_id":"9000", "field":"source.model",
                    "op":"eq", "value":"m".repeat(512)}});
                8
            ]);
            input["steps"][0]["postconditions"] =
                json!(vec![json!({"$ref":"/predicates/1"}); 64]);
            let original_steps = crate::sealed_plan_review::expanded_steps(&input)?;
            if compact_predicates {
                assert!(crate::sealed_plan_review::compact(&mut input)?);
            }
            assert!(crate::sealed_plan_review::compact_preconditions(&mut input)?);
            let full = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
            let full: Value =
                serde_json::from_str(&full).map_err(|_| invariant("test packet"))?;
            assert_eq!(
                full["agent_turn"]["briefing"]["objectives"][0]["original_source"],
                view.objectives[0]["original_source"]
            );

            view.budget.max_bytes = 16_384;
            let output = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
            assert!(output.len() <= 16_384);
            let result: Value =
                serde_json::from_str(&output).map_err(|_| invariant("test packet"))?;
            for field in ["predicate_encoding", "precondition_encoding", "preconditions"] {
                assert_eq!(result[field], input[field], "retained {field}");
            }
            assert_eq!(
                crate::sealed_plan_review::expanded_steps(&result)?,
                original_steps
            );
            assert_eq!(
                result["agent_turn"]["active_work"],
                full["agent_turn"]["active_work"]
            );
            let objective = &result["agent_turn"]["briefing"]["objectives"][0];
            assert!(objective.get("original_source").is_none());
            assert_eq!(
                objective["details"],
                format!("df://session/801/goal-{}", "d".repeat(64))
            );
            for field in [
                "status",
                "predicate_truth",
                "semantic_output_goal",
                "resource_reserve",
                "physical_quiescent",
                "needs_replan",
            ] {
                assert_eq!(objective[field], view.objectives[0][field], "current {field}");
            }
        }
        Ok(())
    }

    #[test]
    fn unsupported_review_envelopes_refuse_precondition_encoding_fields() -> Result<()> {
        let view = projection();
        for (field, value) in [
            ("precondition_encoding", json!({"schema":"unknown"})),
            ("preconditions", json!([true])),
        ] {
            let mut input = payload(&view);
            input["kind"] = json!("select_candidate");
            input["schema"] = json!("dfmcp.plan-selection/1");
            input["version"] = json!(1);
            let object = input.as_object_mut().ok_or_else(|| invariant("test object"))?;
            object.remove("predicate_encoding");
            object.remove("predicates");
            object.insert(field.to_owned(), value);
            assert!(
                matches!(finish(&view, input.clone(), query_work(), Some(pending(&input))),
                    Err(error) if error.code == ErrorCode::InternalInvariantViolation),
                "unsupported {field}"
            );
        }
        Ok(())
    }

    #[test]
    fn ordinary_reserve_continuation_shares_complete_review_without_resource_acquisition()
    -> Result<()> {
        let view = projection();
        let mut input = payload(&view);
        input["kind"] = json!("production_reserve_continuation");
        input["schema"] = json!("dfmcp.production-reserve/1");
        input["version"] = json!(1);
        input["production"]
            .as_object_mut()
            .ok_or_else(|| invariant("test production"))?
            .remove("resource_workflow");
        input["production"]["consumption"] = json!({"reserve_until_tick":6001});
        let result: Value = serde_json::from_str(&finish(
            &view,
            input.clone(),
            query_work(),
            Some(pending(&input)),
        )?)
        .map_err(|_| invariant("test packet"))?;
        assert_eq!(result["publication"], "complete_before_pending_plan_change");
        assert_eq!(result["production"], input["production"]);
        assert_eq!(
            crate::sealed_plan_review::expanded_steps(&result)?,
            crate::sealed_plan_review::expanded_steps(&input)?
        );
        assert_eq!(
            result["agent_turn"]["active_work"]["pending_plans"][0]["steps_reference"]["predicate_encoding_pointer"],
            "/predicate_encoding"
        );
        let mut malformed = input.clone();
        malformed["version"] = json!(2);
        assert!(finish(&view, malformed, query_work(), Some(pending(&input))).is_err());
        Ok(())
    }

    #[test]
    fn publication_rejects_incomplete_or_misbound_shared_proof_before_budgeting() {
        let view = projection();
        for case in 0..7 {
            let mut input = payload(&view);
            match case {
                0 => input["predicates"] = json!([]),
                1 => input["steps"][0]["postconditions"][0] = json!({"$ref":"/predicates/7"}),
                2 => input["predicate_encoding"]["plan_digest"] = json!("c".repeat(64)),
                3 => input["predicate_encoding"]["complete"] = json!(false),
                4 => input["schema"] = json!("dfmcp.resource-production/1"),
                5 => input["version"] = json!(1),
                _ => input["predicates"][0] = json!({"not":{"$ref":"/predicates/0"}}),
            }
            assert!(
                finish(&view, input.clone(), query_work(), Some(pending(&input))).is_err(),
                "case {case} published a partial or mismatched proof"
            );
        }
    }

    #[test]
    fn the_complete_shared_proof_is_refused_instead_of_shortened_at_its_byte_boundary() -> Result<()>
    {
        let mut view = projection();
        let input = payload(&view);
        // All measured byte ceilings have four digits, so the admitted budget
        // fields retain their width at the exact publication boundary.
        view.budget.max_bytes = 9_999;
        let full = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        assert!((1_001..9_999).contains(&full.len()));
        view.budget.max_bytes = full.len() as u64;
        let exact = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        assert_eq!(exact.len(), full.len());
        view.budget.max_bytes -= 1;
        let refusal = finish(&view, input.clone(), query_work(), Some(pending(&input)));
        assert!(matches!(refusal, Err(error) if error.code == ErrorCode::BudgetExceeded));
        assert_eq!(
            input,
            payload(&projection()),
            "rendering changed input custody"
        );
        Ok(())
    }

    #[test]
    fn shared_review_keeps_one_complete_current_anchor_and_reconstructible_work() -> Result<()> {
        let mut view = projection();
        view.active_work["actions"][0]["work_state"]["observed_anchor"] = view.anchor.clone();
        view.objectives[0]["observed_anchor"] = view.anchor.clone();
        view.objectives[0]["semantic_output_goal"]["observed_anchor"] = view.anchor.clone();
        let historical = json!({"fortress_id":"19", "epoch":1, "sequence":0,
            "game_tick":1, "state_hash":"c".repeat(64)});
        view.objectives[0]["sealed_anchor"] = historical.clone();
        let input = payload(&view);
        let output = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
        let result: Value = serde_json::from_str(&output).map_err(|_| invariant("test packet"))?;
        assert_eq!(result["current_anchor"], view.anchor);
        assert_eq!(result["agent_turn"]["anchor"], view.anchor);
        assert_eq!(
            result["anchor_encoding"]["schema"],
            "dfmcp.current-anchor-references/1"
        );
        assert_eq!(result["anchor_encoding"]["complete"], true);
        assert_eq!(result["anchor_encoding"]["reference_count"], 4);
        for pointer in [
            "/agent_turn/active_work/pending_plans/0/anchor",
            "/agent_turn/active_work/actions/0/work_state/observed_anchor",
            "/agent_turn/briefing/objectives/0/observed_anchor",
            "/agent_turn/briefing/objectives/0/semantic_output_goal/observed_anchor",
        ] {
            let reference = result
                .pointer(pointer)
                .ok_or_else(|| invariant("missing shared anchor"))?;
            assert_eq!(reference, &json!({"$ref":"/current_anchor"}));
            assert_eq!(
                result.pointer(reference["$ref"].as_str().unwrap_or_default()),
                Some(&view.anchor)
            );
        }
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"][0]["sealed_anchor"],
            historical
        );
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"][0]["semantic_output_goal"]["predicate_truth"],
            "false"
        );
        assert_eq!(
            result["agent_turn"]["active_work"]["carried_obligations"],
            view.active_work["carried_obligations"]
        );
        let mut supplied = input.clone();
        supplied["anchor_encoding"] = result["anchor_encoding"].clone();
        assert!(finish(&view, supplied, query_work(), Some(pending(&input))).is_err());
        Ok(())
    }

    #[test]
    fn shared_anchor_counts_remain_exact_when_historical_goal_artifacts_move_to_details()
    -> Result<()> {
        for literal_field in ["original_source", "terminal_condition"] {
            let mut view = projection();
            view.budget.max_output_tokens = 4_096;
            view.objectives[0]["plan_digest"] = json!("d".repeat(64));
            view.objectives[0]["original_source"] = json!({"retained": "x".repeat(16_384)});
            view.objectives[0]["terminal_condition"] = json!({"retained": "y".repeat(16_384)});
            // These two artifacts are opaque data. A reference-shaped value here
            // must never be charged as a declared current-anchor reference.
            view.objectives[0][literal_field] = json!({"$ref": "/current_anchor"});
            for field in [
                "sealed_anchor",
                "first_satisfied_anchor",
                "recorded_first_satisfied_anchor",
                "observed_anchor",
            ] {
                view.objectives[0][field] = view.anchor.clone();
            }
            view.objectives[0]["semantic_output_goal"]["observed_anchor"] = view.anchor.clone();
            view.active_work["actions"][0]["work_state"]["observed_anchor"] = view.anchor.clone();
            let input = payload(&view);
            let output = finish(&view, input.clone(), query_work(), Some(pending(&input)))?;
            assert!(output.len() <= 4 * 4_096);
            let result: Value =
                serde_json::from_str(&output).map_err(|_| invariant("test packet"))?;
            for field in [
                "steps",
                "predicates",
                "predicate_encoding",
                "terminal_condition",
                "production",
                "forecast",
            ] {
                assert_eq!(result[field], input[field], "complete {field}");
            }
            assert_eq!(result["anchor_encoding"]["reference_count"], 4);
            assert_eq!(result["anchor_encoding"]["complete"], true);
            for pointer in [
                "/agent_turn/active_work/pending_plans/0/anchor",
                "/agent_turn/active_work/actions/0/work_state/observed_anchor",
                "/agent_turn/briefing/objectives/0/observed_anchor",
                "/agent_turn/briefing/objectives/0/semantic_output_goal/observed_anchor",
            ] {
                assert_eq!(
                    result.pointer(pointer),
                    Some(&json!({"$ref": "/current_anchor"})),
                    "retained anchor {pointer}"
                );
            }
            assert_eq!(result["current_anchor"], view.anchor);
            let briefing = &result["agent_turn"]["briefing"];
            let goal = &briefing["objectives"][0];
            for field in [
                "plan_digest",
                "status",
                "predicate_truth",
                "resource_reserve",
                "physical_quiescent",
                "needs_replan",
            ] {
                assert_eq!(goal[field], view.objectives[0][field], "goal {field}");
            }
            assert_eq!(goal["semantic_output_goal"]["predicate_truth"], "false");
            assert_eq!(
                goal["details"],
                format!("df://session/801/goal-{}", "d".repeat(64))
            );
            for field in [
                "original_source",
                "terminal_condition",
                "sealed_anchor",
                "first_satisfied_anchor",
                "recorded_first_satisfied_anchor",
            ] {
                assert!(goal.get(field).is_none(), "archived {field} stayed inline");
            }
            assert_eq!(
                briefing["objective_projection"]["complete_record_membership"],
                true
            );
            assert_eq!(
                briefing["objective_projection"]["complete_goal_evidence"],
                false
            );
        }
        Ok(())
    }
}

mod objective_briefing {
    //! Complete proposal publication must not grow with archived proof detail.

    use super::super::*;
    use crate::agent_turn::empty_active_work;
    use dfmcp_core::WorkBudget;

    fn projection(tokens: u32) -> TemporalResponseProjection {
        let anchor = json!({"fortress_id":"7", "epoch":1, "sequence":3,
            "game_tick":101, "state_hash":"a".repeat(64)});
        let mut active_work = empty_active_work();
        active_work["actions"] = json!([{"action_id":"original-harvest", "state":"Verified",
            "work_state":{"physical_quiescent":true}}]);
        active_work["indeterminate_effects"] =
            json!([{"action_id":"other-action", "state":"unknown"}]);
        active_work["carried_obligations"] =
            json!([{"plan_digest":"retained", "proof":"retained_not_reobserved"}]);
        let goal = json!({
            "plan_digest":"b".repeat(64), "summary":"retain original supplies through winter",
            "original_source":{"kind":"production", "request":{"unmodified":"x".repeat(8_192)}},
            "terminal_condition":{"original":"y".repeat(8_192)},
            "sealed_anchor":anchor, "first_satisfied_anchor":anchor,
            "recorded_first_satisfied_anchor":anchor, "observed_anchor":anchor,
            "status":"satisfied", "predicate_truth":"true", "historical_achievement":"verified",
            "semantic_output_goal":{"predicate_truth":"true", "observed_anchor":anchor,
                "historical_action_proof_rewritten":false},
            "resource_reserve":{"status":"work_required", "epistemic":"predicted",
                "reserve_until_tick":12_001, "continuous_maintenance_proven":false},
            "physical_quiescent":true, "needs_replan":true, "pursuit_active":false,
            "continuation_request":{"tool":"fortress.plan", "arguments":{"session_id":"71",
                "blueprint":"original continuation request"}},
            "blind_retry_allowed":false, "future_safety_field":{"must_survive":true},
        });
        TemporalResponseProjection {
            session_id: "71".to_owned(),
            request_id: "13".to_owned(),
            anchor,
            paused: false,
            budget: WorkBudget {
                max_bytes: 1_048_576,
                max_output_tokens: tokens,
                ..WorkBudget::default()
            },
            active_work,
            objectives: json!([goal]),
        }
    }

    fn candidate(view: &TemporalResponseProjection) -> (Value, Value, Value) {
        let digest = "c".repeat(64);
        let payload = json!({
            "ok":true, "kind":"resource_production_continuation", "session_id":view.session_id,
            "anchor":view.anchor, "plan_digest":digest, "max_risk":"guarded",
            "steps":[{"step":1, "kind":"create_work_order", "postconditions":[
                {"kind":"original_order_proof", "original_quantity":22}],
                "obligation":{"deadline_tick":3_000, "stable_observations":2}}],
            "production":{"resource_workflow":{"stage":"production", "original_request":{
                "quotas":[{"item":"BED", "minimum":22}], "reserve_until_tick":6_001}},
                "continuation":{"parent_plan_digest":"b".repeat(64), "root_plan_digest":"b".repeat(64),
                    "source_schema":"dfmcp.production-continuation/5"}},
            "forecast":{"epistemic_state":"predicted", "available":false, "reason":"model unavailable"},
            "source_work":{"records":21, "bytes":1_024},
            "next_step":{"tool":"fortress.commit", "arguments":{"session_id":view.session_id, "plan_digest":digest}},
        });
        let pending = json!({"plan_digest":digest, "state":"prepared", "step_count":1,
            "steps_reference":{"scope":"same_response", "json_pointer":"/steps",
                "plan_digest":digest, "complete":true}});
        let queries = json!({
            "query_baselines":[{"baseline":"retained-baseline"}],
            "query_watches":[{"watch":"pending-watch", "status":"active"}],
            "condition_watches":[{"watch":"unknown-condition", "truth":"unknown"}],
        });
        (payload, pending, queries)
    }

    fn decoded(raw: &str) -> Result<Value> {
        serde_json::from_str(raw).map_err(|_| invariant("invalid test JSON"))
    }

    #[test]
    fn compact_prior_goals_keep_current_truth_complete_candidate_and_every_active_record()
    -> Result<()> {
        let view = projection(4_096);
        let (payload, pending, queries) = candidate(&view);
        let raw = finish(
            &view,
            payload.clone(),
            queries.clone(),
            Some(pending.clone()),
        )?;
        assert!(raw.len() <= 4 * 4_096);
        let result = decoded(&raw)?;
        for field in [
            "steps",
            "production",
            "forecast",
            "source_work",
            "next_step",
        ] {
            assert_eq!(result[field], payload[field], "candidate {field} changed");
        }
        let work = &result["agent_turn"]["active_work"];
        for (field, value) in view
            .active_work
            .as_object()
            .ok_or_else(|| invariant("work"))?
        {
            if field != "pending_plans" {
                assert_eq!(work[field], *value, "current {field} changed");
            }
        }
        assert_eq!(work["pending_plans"], json!([pending]));
        for field in ["query_baselines", "query_watches", "condition_watches"] {
            assert_eq!(work[field], queries[field]);
        }
        let summary = &result["agent_turn"]["briefing"]["objectives"][0];
        for field in [
            "plan_digest",
            "summary",
            "status",
            "predicate_truth",
            "historical_achievement",
            "resource_reserve",
            "physical_quiescent",
            "needs_replan",
            "pursuit_active",
            "continuation_request",
            "blind_retry_allowed",
            "future_safety_field",
        ] {
            assert_eq!(
                summary[field], view.objectives[0][field],
                "goal {field} changed"
            );
        }
        assert_eq!(summary["semantic_output_goal"]["predicate_truth"], "true");
        assert_eq!(summary["observed_anchor_reference"], "/anchor");
        assert_eq!(
            summary["semantic_output_goal"]["observed_anchor_reference"],
            "/anchor"
        );
        assert_eq!(result.pointer("/anchor"), Some(&view.anchor));
        let projection = &result["agent_turn"]["briefing"]["objective_projection"];
        assert_eq!(projection["records"], 1);
        assert_eq!(projection["complete_record_membership"], true);
        assert_eq!(projection["complete_goal_evidence"], false);
        assert_eq!(projection["details_field"], "details");
        assert_eq!(
            summary["details"],
            format!("df://session/71/goal-{}", "b".repeat(64))
        );
        assert_eq!(result["agent_turn"]["continuity"]["status"], "partial");
        assert_eq!(
            result["agent_turn"]["uncertainty"][0]["epistemic_state"],
            "predicted"
        );
        assert_eq!(
            raw,
            finish(&view, payload, queries, Some(candidate(&view).1))?
        );
        Ok(())
    }

    #[test]
    fn compact_goal_projection_never_relabels_missing_unknown_or_historical_anchors() -> Result<()>
    {
        let mut view = projection(4_096);
        let mut historical = view.anchor.clone();
        historical["sequence"] = json!(1);
        historical["game_tick"] = json!(1);
        view.objectives[0]["observed_anchor"] = historical.clone();
        view.objectives[0]["semantic_output_goal"] = json!({"predicate_truth":"unknown",
            "observed_anchor":null, "error":{"code":"preconditions_failed", "message":"unqualified stock"}});
        view.objectives[0]["semantic_room_goal"] =
            json!({"truth":"unknown", "error":"missing source"});
        view.objectives[0]["continuation_refused"] = json!({"code":"capability_denied"});
        let (payload, pending, queries) = candidate(&view);
        let output = decoded(&finish(&view, payload, queries, Some(pending))?)?;
        let goal = &output["agent_turn"]["briefing"]["objectives"][0];
        assert_eq!(goal["observed_anchor"], historical);
        assert!(goal.get("observed_anchor_reference").is_none());
        for field in [
            "semantic_output_goal",
            "semantic_room_goal",
            "continuation_refused",
        ] {
            assert_eq!(goal[field], view.objectives[0][field]);
        }
        Ok(())
    }

    #[test]
    fn fitting_proposals_keep_the_complete_original_briefing() -> Result<()> {
        let view = projection(16_384);
        let (payload, pending, queries) = candidate(&view);
        let result = decoded(&finish(&view, payload, queries, Some(pending))?)?;
        assert_eq!(
            result["agent_turn"]["briefing"]["objectives"],
            view.objectives
        );
        assert!(
            result["agent_turn"]["briefing"]
                .get("objective_projection")
                .is_none()
        );
        Ok(())
    }

    #[test]
    fn candidate_proof_and_active_work_overflow_still_refuse_without_partial_success() {
        for source in ["steps", "active_work", "bytes", "tokens"] {
            let mut view = projection(4_096);
            let (mut payload, pending, queries) = candidate(&view);
            match source {
                "steps" => payload["steps"][0]["required_proof"] = json!("x".repeat(16_384)),
                "active_work" => {
                    view.active_work["indeterminate_effects"] =
                        json!([{"evidence":"x".repeat(16_384)}])
                }
                "bytes" => view.budget.max_bytes = 2_048,
                _ => view.budget.max_output_tokens = 512,
            }
            assert!(
                matches!(finish(&view, payload, queries, Some(pending)),
                Err(error) if error.code == ErrorCode::BudgetExceeded),
                "{source} was clipped"
            );
        }
    }

    #[test]
    fn historical_anchor_projection_refuses_missing_or_inconsistent_reference_counts() {
        for count in [Value::Null, json!(0), json!(-1), json!(1.5), json!("1")] {
            let mut payload = json!({
                "session_id": "71",
                "anchor": {"source": "current"},
                "anchor_encoding": {"reference_count": count},
                "agent_turn": {
                    "briefing": {"objectives": [{
                        "plan_digest": "b".repeat(64),
                        "sealed_anchor": {"$ref": "/current_anchor"}
                    }]},
                    "coverage": {"partial_domains": []}
                }
            });
            assert!(matches!(compact_objective_briefing(&mut payload),
                    Err(error) if error.code == ErrorCode::InternalInvariantViolation));
        }
    }
}

mod owned_project {
    use super::super::*;
    use dfmcp_core::WorkBudget;

    fn projection() -> TemporalResponseProjection {
        let mut active_work = crate::agent_turn::empty_active_work();
        active_work["pending_plans"] = json!([{"plan_digest":"prior-review"}]);
        active_work["actions"] = json!([{"action_id":"peer-action", "state":"Prepared"}]);
        active_work["carried_obligations"] =
            json!([{"plan_digest":"recovered-peer", "state":"dispatched"}]);
        TemporalResponseProjection {
            session_id: "903".to_owned(),
            request_id: "17".to_owned(),
            anchor: json!({"fortress_id":"19", "epoch":1, "sequence":3,
                "game_tick":101, "state_hash":"b".repeat(64)}),
            paused: false,
            budget: WorkBudget {
                max_bytes: 65_536,
                max_output_tokens: 16_384,
                ..WorkBudget::default()
            },
            active_work,
            objectives: json!([]),
        }
    }

    fn payload(view: &TemporalResponseProjection) -> Value {
        json!({
            "ok":true, "kind":"compare_candidates",
            "schema":"dfmcp.plan-comparison/4", "version":4,
            "forecast_scope":"complete_project", "progression_scope":"owned_session",
            "anchor":view.anchor, "session_id":view.session_id,
            "selection_scope":"current_reviewed_stage_only",
            "automatic_continuation":false, "effect_evidence":false,
            "owned_work":{"live_originals":["peer"], "recovered_originals":[]},
            "candidates":[{"key":"project", "prediction":{
                "stages":[{"stage":"acquire_resources"}, {"stage":"production"}],
                "competing_work":{"live_originals":["peer"]},
                "predicted_complete":true,
                "project_action_count":3}}],
            "source_work":{"records":32, "canonical_bytes":4096},
            "forecast_work":{"actual_game_ticks_advanced":0},
        })
    }

    fn query_work() -> Value {
        json!({"query_baselines":[], "query_watches":[], "condition_watches":[]})
    }

    #[test]
    fn complete_owned_project_publication_keeps_stages_and_declares_exact_model_scope() -> Result<()>
    {
        let view = projection();
        let input = payload(&view);
        let output = finish(&view, input.clone(), query_work(), None)?;
        let result: Value =
            serde_json::from_str(&output).map_err(|_| invariant("invalid project test packet"))?;
        for field in [
            "candidates",
            "owned_work",
            "forecast_scope",
            "progression_scope",
            "source_work",
            "forecast_work",
        ] {
            assert_eq!(result[field], input[field]);
        }
        for field in ["pending_plans", "actions", "carried_obligations"] {
            assert_eq!(
                result["agent_turn"]["active_work"][field], view.active_work[field],
                "complete {field}",
            );
        }
        assert_eq!(
            result["agent_turn"]["briefing"]["forecast_scope"],
            "complete_project"
        );
        assert_eq!(
            result["agent_turn"]["briefing"]["forecast_future_stages"],
            "candidate_only_discarded_copies"
        );
        assert_eq!(result["automatic_continuation"], false);
        assert_eq!(result["effect_evidence"], false);
        assert_eq!(result["agent_turn"]["recommendations"], json!([]));
        let limits = result["agent_turn"]["uncertainty"][0]["consequence"]
            .as_str()
            .ok_or_else(|| invariant("missing project uncertainty"))?;
        assert!(limits.contains("Other originals' future stages"));
        assert!(limits.contains("current executable candidate stage"));
        Ok(())
    }

    #[test]
    fn publication_refuses_crossed_owned_project_generations_and_scopes() {
        let view = projection();
        for (field, value) in [
            ("schema", json!("dfmcp.plan-comparison/3")),
            ("schema", json!("dfmcp.plan-comparison/1")),
            ("schema", json!("unknown")),
            ("kind", json!("select_candidate")),
            ("version", json!(3)),
            ("version", json!(5)),
            ("forecast_scope", json!("current_stage")),
            ("forecast_scope", Value::Null),
            ("progression_scope", json!("candidate_only")),
            ("progression_scope", Value::Null),
        ] {
            let mut input = payload(&view);
            input[field] = value;
            assert!(matches!(
                finish(&view, input, query_work(), None),
                Err(error) if error.code == ErrorCode::InternalInvariantViolation
            ));
        }
    }

    #[test]
    fn later_stage_evidence_overflow_is_refused_without_clipping_complete_predictions() {
        let mut view = projection();
        view.budget.max_output_tokens = 4_096;
        let mut input = payload(&view);
        input["candidates"][0]["prediction"]["stages"][1]["required_evidence"] =
            json!("x".repeat(16_384));
        let original = input.clone();
        assert!(matches!(
            finish(&view, input.clone(), query_work(), None),
            Err(error) if error.code == ErrorCode::BudgetExceeded
        ));
        assert_eq!(input, original);
        assert_eq!(
            view.active_work["pending_plans"][0]["plan_digest"],
            "prior-review"
        );
    }

    fn portfolio_peer(digest: &str) -> Value {
        json!({
            "requested_plan_digest":digest, "actual_plan_digest":digest,
            "root_plan_digest":digest, "project_source_digest":"d".repeat(64),
            "predicted_goal_truth":"true", "predicted_complete":true,
            "predicted_project_actions_complete":true,
            "reserve_until_tick":501, "reserve_frontier_truth":"true",
            "steps":[{"action_id":"retained-peer-action", "state":"verified",
                "physical_quiescent":true}],
            "retained_stages":[{"stage":"acquire_resources", "plan_digest":digest,
                "predicted_actions_complete":true, "predicted_physical_quiescent":true}],
            "future_stages":[{"stage":"production", "from_tick":151,
                "plan_digest":"e".repeat(64), "predicted_complete":true,
                "steps":[{"step":0, "kind":"create_work_order",
                    "obligation":{"terminal":{"field":{"entity_id":"9000",
                        "field":"stock.item.BED", "op":"ge", "value":24}},
                        "deadline_tick":501, "poll_interval_ticks":10,
                        "stable_observations":2}}]}],
        })
    }

    fn portfolio_payload(view: &TemporalResponseProjection) -> Value {
        let mut input = payload(view);
        input["schema"] = json!("dfmcp.plan-comparison/5");
        input["version"] = json!(5);
        input["competing_plan_digests"] = json!(["a".repeat(64), "b".repeat(64)]);
        input["owned_work"] = json!({
            "live_originals":["a".repeat(64)],
            "recovered_originals":["b".repeat(64)],
        });
        let prediction = json!({
            "stages":[
                {"stage":"acquire_resources", "from_tick":101,
                    "predicted_actions_complete":true},
                {"stage":"production", "from_tick":151,
                    "predicted_actions_complete":true},
            ],
            "predicted_complete":true, "project_action_count":3,
            "peer_projects":[portfolio_peer(&"a".repeat(64)), portfolio_peer(&"b".repeat(64))],
            "selected_peer_projects":{
                "scope":"selected_committed_complete_projects",
                "requested_plan_digests":["a".repeat(64), "b".repeat(64)],
                "actual_plan_digests":["a".repeat(64), "b".repeat(64)],
                "selected_and_competing_action_steps":2,
                "fixed_custody_records":12, "fixed_custody_bytes":2048,
                "dispatch_handles_restored":false,
            },
            "predicted_portfolio_complete":true, "portfolio_evidence_complete":true,
            "portfolio_goal_truth":"true", "portfolio_completion_tick":501,
            "portfolio_action_count":5, "max_risk":"guarded",
            "requires_checkpoint":true,
            "required_capabilities":["designate", "configure_production", "checkpoint"],
        });
        input["candidates"] = json!([
            {"key":"project-alpha", "prediction":prediction,
                "selection_scope":"current_reviewed_stage_only"},
            {"key":"project-beta", "prediction":prediction,
                "selection_scope":"current_reviewed_stage_only"},
        ]);
        input
    }

    fn portfolio_query_work() -> Value {
        json!({
            "query_baselines":[{"baseline":"qb1:portfolio"}],
            "query_watches":[{"query_watch":"qw1:portfolio"}],
            "condition_watches":[{"condition_watch":"cw1:portfolio"}],
        })
    }

    #[test]
    fn complete_portfolio_publication_retains_every_candidate_peer_stage_and_current_catalog()
    -> Result<()> {
        let view = projection();
        let input = portfolio_payload(&view);
        let original = input.clone();
        let queries = portfolio_query_work();
        let output = finish(&view, input.clone(), queries.clone(), None)?;
        let result: Value =
            serde_json::from_str(&output).map_err(|_| invariant("invalid portfolio packet"))?;
        for field in [
            "schema",
            "version",
            "forecast_scope",
            "progression_scope",
            "competing_plan_digests",
            "owned_work",
            "candidates",
            "source_work",
            "forecast_work",
        ] {
            assert_eq!(result[field], input[field], "complete {field}");
        }
        assert_eq!(
            result["candidates"][1]["prediction"]["peer_projects"][1]["future_stages"],
            input["candidates"][1]["prediction"]["peer_projects"][1]["future_stages"]
        );
        for (field, value) in view
            .active_work
            .as_object()
            .ok_or_else(|| invariant("missing current work"))?
        {
            if !matches!(
                field.as_str(),
                "query_baselines" | "query_watches" | "condition_watches"
            ) {
                assert_eq!(
                    result["agent_turn"]["active_work"][field], *value,
                    "{field}"
                );
            }
        }
        for field in ["query_baselines", "query_watches", "condition_watches"] {
            assert_eq!(result["agent_turn"]["active_work"][field], queries[field]);
        }
        let briefing = &result["agent_turn"]["briefing"];
        assert_eq!(briefing["forecast_scope"], "complete_project");
        assert_eq!(briefing["forecast_progression_scope"], "owned_session");
        assert_eq!(
            briefing["forecast_recovered_observation"],
            "discarded_copies_only"
        );
        assert_eq!(
            briefing["forecast_future_stages"],
            "candidate_and_selected_peer_projects_discarded_copies"
        );
        assert_eq!(
            briefing["forecast_recommendation_scope"],
            "complete_selected_portfolio"
        );
        assert_eq!(
            briefing["forecast_competing_plan_digests"],
            input["competing_plan_digests"]
        );
        assert_eq!(briefing["canonical_time_advanced"], 0);
        assert_eq!(briefing["candidate_predictions_grant_authority"], false);
        assert_eq!(result["selection_scope"], "current_reviewed_stage_only");
        assert_eq!(result["automatic_continuation"], false);
        assert_eq!(result["effect_evidence"], false);
        assert_eq!(result["game_effect"], "none");
        assert_eq!(result["forecast_work"]["actual_game_ticks_advanced"], 0);
        assert_eq!(result["agent_turn"]["recommendations"], json!([]));
        assert_eq!(
            result["agent_turn"]["uncertainty"][0]["epistemic_state"],
            "predicted"
        );
        let limits = result["agent_turn"]["uncertainty"][0]["consequence"]
            .as_str()
            .ok_or_else(|| invariant("missing portfolio uncertainty"))?;
        assert!(limits.contains("Unselected originals"));
        assert!(limits.contains("current candidate stage"));
        assert!(limits.contains("separate review and Commit"));
        assert_eq!(result["publication"], "complete_before_pending_plan_change");
        assert_eq!(
            input, original,
            "publication changed caller-owned prediction"
        );
        Ok(())
    }

    #[test]
    fn portfolio_publication_refuses_crossed_generations_scopes_and_missing_peer_selection() {
        let view = projection();
        for (field, value) in [
            ("schema", json!("dfmcp.plan-comparison/1")),
            ("schema", json!("dfmcp.plan-comparison/2")),
            ("schema", json!("dfmcp.plan-comparison/3")),
            ("schema", json!("dfmcp.plan-comparison/4")),
            ("schema", json!("unknown")),
            ("schema", Value::Null),
            ("version", json!(1)),
            ("version", json!(2)),
            ("version", json!(3)),
            ("version", json!(4)),
            ("version", json!(6)),
            ("version", Value::Null),
            ("kind", json!("select_candidate")),
            ("forecast_scope", json!("current_stage")),
            ("forecast_scope", Value::Null),
            ("progression_scope", json!("candidate_only")),
            ("progression_scope", Value::Null),
        ] {
            let mut input = portfolio_payload(&view);
            input[field] = value;
            assert!(
                matches!(
                    finish(&view, input, portfolio_query_work(), None),
                    Err(error) if error.code == ErrorCode::InternalInvariantViolation
                ),
                "crossed {field} was published"
            );
        }
        let mut input = portfolio_payload(&view);
        input
            .as_object_mut()
            .expect("portfolio object")
            .remove("competing_plan_digests");
        assert!(matches!(
            finish(&view, input, portfolio_query_work(), None),
            Err(error) if error.code == ErrorCode::InternalInvariantViolation
        ));
    }

    #[test]
    fn portfolio_publication_refuses_noncanonical_duplicate_or_unbounded_selected_peers() {
        let view = projection();
        for peers in [
            Value::Null,
            json!([]),
            json!("a".repeat(64)),
            json!(["a".repeat(64), "a".repeat(64)]),
            json!(["A".repeat(64)]),
            json!(["a".repeat(63)]),
            json!([format!("{}\n", "a".repeat(64))]),
            json!(["g".repeat(64)]),
            json!([null]),
            json!([17]),
            json!(
                (1..=8)
                    .map(|index| format!("{index:064x}"))
                    .collect::<Vec<_>>()
            ),
        ] {
            let mut input = portfolio_payload(&view);
            input["competing_plan_digests"] = peers;
            assert!(matches!(
                finish(&view, input, portfolio_query_work(), None),
                Err(error) if error.code == ErrorCode::InternalInvariantViolation
            ));
        }
    }

    #[test]
    fn peer_selection_cannot_be_published_under_older_comparison_or_selection_envelopes()
    -> Result<()> {
        let view = projection();
        for version in 1..=4 {
            let mut baseline = payload(&view);
            baseline["schema"] = json!(format!("dfmcp.plan-comparison/{version}"));
            baseline["version"] = json!(version);
            let object = baseline
                .as_object_mut()
                .ok_or_else(|| invariant("legacy object"))?;
            match version {
                1 => {
                    object.remove("forecast_scope");
                    object.remove("progression_scope");
                }
                2 => {
                    object.remove("progression_scope");
                }
                3 => {
                    object.insert("forecast_scope".to_owned(), json!("current_stage"));
                }
                _ => {}
            }
            finish(&view, baseline.clone(), query_work(), None)?;
            for peers in [Value::Null, json!([]), json!(["a".repeat(64)])] {
                let mut input = baseline.clone();
                input["competing_plan_digests"] = peers;
                assert!(
                    matches!(
                        finish(&view, input, query_work(), None),
                        Err(error) if error.code == ErrorCode::InternalInvariantViolation
                    ),
                    "older version {version} accepted peer selection"
                );
            }
        }
        let selected = json!({
            "ok":true, "kind":"select_candidate",
            "schema":"dfmcp.plan-comparison/1", "version":1,
            "anchor":view.anchor, "session_id":view.session_id,
            "plan_digest":"c".repeat(64), "max_risk":"read_only",
            "source_work":{"records":1, "canonical_bytes":100},
            "next_step":{"tool":"fortress.commit", "arguments":{
                "session_id":view.session_id, "plan_digest":"c".repeat(64)}},
        });
        let pending = json!({"plan_digest":"c".repeat(64), "state":"prepared",
            "anchor":view.anchor});
        finish(&view, selected.clone(), query_work(), Some(pending.clone()))?;
        for peers in [Value::Null, json!([]), json!(["a".repeat(64)])] {
            let mut input = selected.clone();
            input["competing_plan_digests"] = peers;
            assert!(
                matches!(
                    finish(&view, input, query_work(), Some(pending.clone())),
                    Err(error) if error.code == ErrorCode::InternalInvariantViolation
                ),
                "selection accepted peer continuation authority"
            );
        }
        Ok(())
    }

    #[test]
    fn complete_later_peer_obligation_evidence_overflow_refuses_without_clipping() -> Result<()> {
        let mut view = projection();
        view.budget.max_output_tokens = 4_096;
        let baseline = portfolio_payload(&view);
        finish(&view, baseline.clone(), portfolio_query_work(), None)?;
        for peer in 0..2 {
            let mut input = baseline.clone();
            let terminal = input["candidates"][1]["prediction"]["peer_projects"][peer]
                ["future_stages"][0]["steps"][0]["obligation"]["terminal"].clone();
            input["candidates"][1]["prediction"]["peer_projects"][peer]["future_stages"][0]["steps"]
                [0]["obligation"]["terminal"] = json!({"all":vec![terminal; 512]});
            let original = input.clone();
            let work = view.active_work.clone();
            assert!(
                matches!(
                    finish(&view, input.clone(), portfolio_query_work(), None),
                    Err(error) if error.code == ErrorCode::BudgetExceeded
                ),
                "later peer {peer} obligation was clipped"
            );
            assert_eq!(input, original);
            assert_eq!(view.active_work, work);
            assert_eq!(
                view.active_work["pending_plans"][0]["plan_digest"],
                "prior-review"
            );
        }
        Ok(())
    }
}
