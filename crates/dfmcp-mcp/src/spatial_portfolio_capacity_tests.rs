//! Declared capacity constraints through the actual current/history/archive owner.
use super::*;

fn constrained_request() -> Value {
    let mut query = request();
    query["capacity_groups"] = json!([{"key":"carpenters", "capacity":1, "tasks":["b","c"]}]);
    query
}

#[test]
fn capacity_limits_change_the_joint_optimum_with_assumed_evidence_and_no_mutation() -> Result<()> {
    let _serial = crate::test_serial();
    let files = Files::new()?;
    let session = register(&files, vec![])?;
    retain_watch(&session)?;
    let watched = ok(ask(&session, json!({"kind":"watches"}))?);
    let journal = fs::read(&files.observations).map_err(io_error)?;
    let watches = fs::read(&files.watches).map_err(io_error)?;
    let original = ok(ask(&session, request())?);
    let out = ok(ask(&session, constrained_request())?);
    assert_eq!(original["selected_task_keys"], json!(["b", "c"]));
    assert_eq!(out["selected_task_keys"], json!(["a"]));
    assert_eq!(out["capacity_constraints"]["epistemic_state"], "assumed");
    assert_eq!(out["capacity_constraints"]["native_capacity_proven"], false);
    assert_eq!(out["capacity_constraints"]["groups"][0]["used_slots"], 0);
    assert_eq!(
        out["capacity_constraints"]["groups"][0]["remaining_slots"],
        1
    );
    let rows = out["rows"]
        .as_array()
        .ok_or_else(|| error(ErrorCode::InvalidRequest, "rows absent"))?;
    let cuts: Vec<_> = rows
        .iter()
        .filter(|r| r["row_kind"] == "rejected_combination")
        .collect();
    assert_eq!(cuts.len(), 4);
    assert_eq!(cuts[0]["task_mask"], 7);
    assert_eq!(cuts[0]["domain"], "declared_capacity");
    assert_eq!(cuts[0]["selected_group_task_keys"], json!(["b", "c"]));
    assert_eq!(cuts[0]["excess_slots"], 1);
    assert_eq!(cuts[1]["domain"], "workers");
    assert_eq!(cuts[3]["task_mask"], 6);
    assert_eq!(out["optimization"]["higher_ranked_sets_rejected"], 4);
    assert_eq!(
        ok(ask(&session, json!({"kind":"watches"}))?)["records"],
        watched["records"]
    );
    assert_eq!(fs::read(&files.observations).map_err(io_error)?, journal);
    assert_eq!(fs::read(&files.watches).map_err(io_error)?, watches);
    assert_eq!(session.calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[test]
fn capacity_pages_bind_all_constraints_and_preserve_normalized_legacy_defaults() -> Result<()> {
    let _serial = crate::test_serial();
    let files = Files::new()?;
    let session = register(&files, vec![])?;
    let original = ok(ask(&session, request())?);
    for value in [Value::Null, json!([])] {
        let mut query = request();
        query["capacity_groups"] = value;
        let empty = ok(ask(&session, query)?);
        for key in ["model_digest", "portfolio_policy", "optimization", "rows"] {
            assert_eq!(empty[key], original[key]);
        }
        assert!(empty.get("capacity_constraints").is_none());
    }
    let mut query = constrained_request();
    query["limit"] = json!(1);
    let first = ok(ask(&session, query.clone())?);
    assert!(first["continuation"].is_string());
    query["continuation"] = first["continuation"].clone();
    query["capacity_groups"][0]["tasks"] = json!(["c", "b"]);
    let next = ok(ask(&session, query.clone())?);
    assert_eq!(first["model_digest"], next["model_digest"]);
    assert_eq!(
        first["optimization"]["exclusion_evidence_digest"],
        next["optimization"]["exclusion_evidence_digest"]
    );
    for case in 0..3 {
        let mut changed = query.clone();
        match case {
            0 => changed["capacity_groups"][0]["capacity"] = json!(2),
            1 => changed["capacity_groups"][0]["key"] = json!("another-workshop"),
            _ => changed["capacity_groups"][0]["tasks"] = json!(["a", "b"]),
        }
        assert_eq!(ask(&session, changed)?["error"]["code"], "stale_anchor");
    }
    let mut zero = constrained_request();
    zero["capacity_groups"] = json!([{"key":"closed", "capacity":0, "tasks":["a","b","c"]}]);
    let out = ok(ask(&session, zero)?);
    assert_eq!(out["selected_tasks"], 0);
    assert_eq!(out["selected_set_model_feasible"], true);
    assert_eq!(out["assigned_stack_units"], 0);
    Ok(())
}

#[test]
fn constrained_historical_and_offline_queries_keep_exact_source_and_current_watches() -> Result<()>
{
    let _serial = crate::test_serial();
    let files = Files::new()?;
    let session = register(&files, vec![fixture::observation(4, 2, 0, false)?])?;
    retain_watch(&session)?;
    let entry = ok(ask(&session, json!({"kind":"history","limit":1}))?)["rows"][0].clone();
    let prior = ok(ask(&session, constrained_request())?);
    ok(decode(&fortress_observe(session.handle()))?);
    let current = ok(ask(&session, constrained_request())?);
    assert_eq!(current["selected_tasks"], 0);
    let watch_bytes = fs::read(&files.watches).map_err(io_error)?;
    let old = ok(ask(&session, historical(&entry, constrained_request()))?);
    assert_eq!(old["selected_task_keys"], prior["selected_task_keys"]);
    assert_eq!(old["capacity_constraints"], prior["capacity_constraints"]);
    assert_eq!(old["anchor"], entry["anchor"]);
    assert_eq!(old["historical"], true);
    assert_eq!(
        ok(ask(&session, constrained_request())?)["anchor"],
        current["anchor"]
    );
    assert_eq!(fs::read(&files.watches).map_err(io_error)?, watch_bytes);
    let (limits, budget) = {
        let handle = resolve(session.handle())?;
        let mut s = lock(&handle)?;
        s.source.fence();
        (s.limits, s.budget)
    };
    drop(session);
    let bytes = fs::read(&files.observations).map_err(io_error)?;
    let archived = archive::open(
        next_id()?,
        Slot::reserve()?,
        &files.observations,
        limits,
        budget,
        &[Capability::Query],
    )?;
    let id = archived.id;
    lock(&SESSIONS)?.insert(id, Arc::new(Mutex::new(archived)));
    let reopened = Registered {
        id,
        calls: Arc::new(AtomicUsize::new(0)),
    };
    let replayed = ok(ask(&reopened, historical(&entry, constrained_request()))?);
    assert_eq!(replayed["selected_task_keys"], prior["selected_task_keys"]);
    assert_eq!(
        replayed["capacity_constraints"],
        prior["capacity_constraints"]
    );
    assert_eq!(replayed["current_freshness_proven"], false);
    assert_eq!(replayed["native_captures"], 0);
    assert_eq!(fs::read(&files.observations).map_err(io_error)?, bytes);
    Ok(())
}

#[test]
fn invalid_groups_output_pressure_and_lost_authority_refuse_without_custody_changes() -> Result<()>
{
    let _serial = crate::test_serial();
    let files = Files::new()?;
    let session = register(&files, vec![])?;
    let bytes = fs::read(&files.observations).map_err(io_error)?;
    for case in 0..9 {
        let mut query = constrained_request();
        match case {
            0 => query["capacity_groups"][0]["tasks"] = json!(["b", "b"]),
            1 => query["capacity_groups"][0]["tasks"] = json!(["B"]),
            2 => query["capacity_groups"][0]["tasks"] = json!([]),
            3 => query["capacity_groups"][0]["capacity"] = json!(9),
            4 => query["capacity_groups"][0]["unknown"] = json!(true),
            5 => query["capacity_groups"] = json!(vec![query["capacity_groups"][0].clone(); 9]),
            6 => {
                query["capacity_groups"] =
                    json!([query["capacity_groups"][0], query["capacity_groups"][0]])
            }
            7 => query["capacity_groups"][0]["tasks"] = json!(vec!["b"; 9]),
            _ => query["max_work"] = json!(1),
        }
        assert_eq!(ask(&session, query)?["ok"], false, "case {case}");
    }
    {
        let handle = resolve(session.handle())?;
        lock(&handle)?.budget.max_output_tokens = 1;
    }
    assert_eq!(
        ask(&session, constrained_request())?["error"]["code"],
        "budget_exceeded"
    );
    {
        let handle = resolve(session.handle())?;
        let mut s = lock(&handle)?;
        s.budget.max_output_tokens = 65536;
        s.grants.clear();
    }
    assert_eq!(
        ask(&session, constrained_request())?["error"]["code"],
        "capability_denied"
    );
    assert_eq!(fs::read(&files.observations).map_err(io_error)?, bytes);
    assert_eq!(session.calls.load(Ordering::SeqCst), 0);
    Ok(())
}
