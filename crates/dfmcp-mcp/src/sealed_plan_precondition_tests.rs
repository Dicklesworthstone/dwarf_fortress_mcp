//! Complete guards retain their literal meaning across both proof generations.

use super::*;

fn guarded(compact_predicates: bool) -> TestResult<(PreparedPlan, Value)> {
    let original = plan()?;
    let literal = WorldValue::Object(
        [
            (
                "$ref".to_owned(),
                WorldValue::Text("/predicates/99999".to_owned()),
            ),
            (
                "guard".to_owned(),
                WorldValue::Text("complete original model guard ".repeat(24)),
            ),
            (
                "indices".to_owned(),
                WorldValue::List(vec![WorldValue::U64(0), WorldValue::U64(1)]),
            ),
        ]
        .into(),
    );
    let guard = Predicate::All(vec![
        Predicate::FieldCompare {
            entity_id: EntityId::new(99),
            field: "model".to_owned(),
            op: CompareOp::Eq,
            value: literal,
        },
        Predicate::Not(Box::new(Predicate::Paused(false))),
    ])
    .normalized();
    let mut steps = original.steps.clone();
    for step in &mut steps {
        step.preconditions = vec![guard.clone(), Predicate::Paused(true)];
        step.preconditions.sort_by_key(Predicate::canonical_bytes);
    }
    let plan = PreparedPlan::builder(
        IntentId::new(14),
        original.anchor,
        "complete guarded room",
        original.terminal_condition,
    )
    .steps(steps)
    .max_risk(RiskTier::Guarded)
    .required_capabilities([Capability::Construct, Capability::Checkpoint].into())
    .requires_checkpoint(true)
    .expires_at_tick(GameTick(5_000))
    .build();
    plan.validate_structure()?;
    let mut review = payload(&plan);
    review["opaque"] = json!({"preconditions":[0],"$ref":"/preconditions/0"});
    apply(&mut review, &plan)?;
    if compact_predicates {
        assert!(compact(&mut review)?);
    }
    Ok((plan, review))
}

#[test]
fn guards_round_trip_both_predicate_generations_and_keep_the_exact_seal() -> TestResult {
    for compact_predicates in [false, true] {
        let (plan, mut review) = guarded(compact_predicates)?;
        let original = review.clone();
        let archive = plan_archive::encode(&plan, plan_archive::ArchiveLimits::default())?;
        assert!(compact_preconditions(&mut review)?);
        assert!(review.to_string().len() < original.to_string().len());
        validate(&review)?;
        assert_eq!(preconditions::readable(&review)?, original);
        assert_eq!(
            json!(expanded_steps(&review)?),
            crate::lab_world::plan_steps_json(&plan)
        );
        assert_eq!(review["predicate_encoding"], original["predicate_encoding"]);
        assert_eq!(review["room"], original["room"]);
        assert_eq!(review["opaque"], original["opaque"]);
        assert_eq!(review["steps"][0]["preconditions"], json!([0, 1]));
        assert_eq!(review["steps"][1]["preconditions"], json!([0, 1]));
        assert_eq!(
            plan_archive::encode(&plan, plan_archive::ArchiveLimits::default())?,
            archive
        );
        let mut again = original;
        assert!(compact_preconditions(&mut again)?);
        assert_eq!(again, review);
    }
    Ok(())
}

#[test]
fn guard_sharing_preserves_absent_empty_and_unrelated_step_fields() -> TestResult {
    let (_, mut review) = guarded(true)?;
    let mut empty = review["steps"][0].clone();
    empty["preconditions"] = json!([]);
    empty["conditions"] = json!([{"literal":"/preconditions/0"}]);
    let mut absent = empty.clone();
    absent
        .as_object_mut()
        .ok_or("step")?
        .remove("preconditions");
    absent["source_generation"] = json!(9);
    let steps = review["steps"].as_array_mut().ok_or("steps")?;
    steps.push(empty);
    steps.push(absent);
    let original = review.clone();
    assert!(compact_preconditions(&mut review)?);
    assert_eq!(preconditions::readable(&review)?, original);
    assert_eq!(review["steps"][2]["preconditions"], json!([]));
    assert!(review["steps"][3].get("preconditions").is_none());
    Ok(())
}

#[test]
fn guard_codec_rejects_crossed_metadata_indices_and_recursive_tables() -> TestResult {
    let (_, mut review) = guarded(true)?;
    assert!(compact_preconditions(&mut review)?);
    for (pointer, value) in [
        ("/precondition_encoding/schema", json!("unknown")),
        ("/precondition_encoding/complete", json!(false)),
        ("/precondition_encoding/plan_digest", json!("a".repeat(64))),
        (
            "/precondition_encoding/values_pointer",
            json!("/predicates"),
        ),
        ("/precondition_encoding/reference", json!("all_integers")),
        ("/steps/0/preconditions", json!([-1])),
        ("/steps/0/preconditions", json!(["0"])),
        ("/steps/0/preconditions", json!([0.5])),
        ("/steps/0/preconditions", json!([2])),
        ("/steps/0/preconditions", json!([1, 0])),
        ("/steps/0/preconditions", Value::Null),
        ("/preconditions/0", json!({"$ref":"/preconditions/0"})),
        (
            "/preconditions/0",
            json!({"all":[{"$ref":"/predicates/0"}]}),
        ),
    ] {
        let mut changed = review.clone();
        *changed.pointer_mut(pointer).ok_or("mutation path")? = value;
        assert!(validate(&changed).is_err(), "{pointer}");
        assert!(expanded_steps(&changed).is_err(), "{pointer}");
    }
    for duplicate in [false, true] {
        let mut changed = review.clone();
        let extra = if duplicate {
            changed["preconditions"][0].clone()
        } else {
            json!(true)
        };
        changed["preconditions"]
            .as_array_mut()
            .ok_or("table")?
            .push(extra);
        assert!(validate(&changed).is_err());
    }
    Ok(())
}

#[test]
fn guards_share_the_existing_aggregate_node_and_byte_ceiling_before_expansion() -> TestResult {
    let (_, mut review) = guarded(true)?;
    assert!(compact_preconditions(&mut review)?);
    let mut nodes = review.clone();
    nodes["preconditions"] = json!([true]);
    nodes["steps"][0]["preconditions"] = json!(vec![0; MAX_NODES - 1]);
    nodes["steps"][1]["preconditions"] = json!([]);
    // Guards alone fit; adding the unchanged terminal and action proof does not.
    assert!(matches!(validate(&nodes), Err(error) if error.code == ErrorCode::BudgetExceeded));
    assert!(
        matches!(expanded_steps(&nodes), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    let mut bytes = review;
    bytes["preconditions"] = json!([{"field":{"entity_id":"99","field":"literal",
        "op":"eq","value":"x".repeat(70_000)}}]);
    bytes["steps"][0]["preconditions"] = json!(vec![0; 64]);
    bytes["steps"][1]["preconditions"] = json!([]);
    assert!(bytes.to_string().len() < MAX_EXPANDED_BYTES);
    assert!(matches!(validate(&bytes), Err(error) if error.code == ErrorCode::BudgetExceeded));
    assert!(
        matches!(expanded_steps(&bytes), Err(error) if error.code == ErrorCode::BudgetExceeded)
    );
    Ok(())
}

#[test]
fn legacy_literal_guards_are_bounded_and_non_saving_conversion_is_inert() -> TestResult {
    for compact_predicates in [false, true] {
        let (_, mut review) = guarded(compact_predicates)?;
        review["steps"][0]["preconditions"] = json!(vec![true; MAX_NODES - 1]);
        review["steps"][1]["preconditions"] = json!([]);
        let original = review.clone();
        assert!(
            matches!(compact_preconditions(&mut review), Err(error) if error.code == ErrorCode::BudgetExceeded)
        );
        assert_eq!(review, original);
    }
    let plan = plan()?;
    let mut review = payload(&plan);
    apply(&mut review, &plan)?;
    let original = review.clone();
    assert!(!compact_preconditions(&mut review)?);
    assert_eq!(review, original);
    review["steps"][0]["preconditions"] = json!([true]);
    let original = review.clone();
    assert!(!compact_preconditions(&mut review)?);
    assert_eq!(review, original);
    Ok(())
}
