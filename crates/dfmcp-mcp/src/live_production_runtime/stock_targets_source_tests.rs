//! Initial stock sizing must consume the exact inspected native census when
//! requested. The real Runtime, TCP clients and private original stores remain
//! in use; the peer changes source bytes without inventing assessment values.
use super::*;

fn control(case: &str) -> TestResult {
    let mut runtime = open(Mode::Control)?;
    let context = runtime.context(false)?;
    let observed = runtime
        .observe(
            ObserveRequest::parse(r#"{"include_production":true}"#)?,
            &context,
        )?
        .value;
    let inspected = digest(&observed["production_inspection_source"]["source_digest"])?;
    let mut raw = serde_json::to_value(request(&runtime, &observed, case)?)?;
    if matches!(case, "source_guard_match" | "source_guard_omitted") {
        // The peer's BED stack has two units but is not singleton furniture.
        // This proves that the source guard composes with available supply,
        // rather than substituting the advisory stack total as a baseline.
        raw["quantity_policy"] = json!("available_furniture");
        raw["targets"] = json!([{"recipe":"wooden_bed","minimum_stack_units":4}]);
    }
    if case != "source_guard_omitted" {
        raw["expected_inventory_source_digest"] = json!(
            if matches!(case, "source_guard_stale" | "source_guard_already_stale") {
                Digest32::of_bytes(b"another complete native Operations census")
            } else {
                inspected
            }
            .to_hex()
        );
    }
    if case == "source_guard_stale" {
        // Sizing would independently exceed this cap. The exact-source
        // precondition must refuse before any target deficit is assessed.
        raw["targets"][0]["max_order_amount"] = json!(1);
    }
    let original = StockTargetsRequest::parse(&raw.to_string())?;
    let before = custody_bytes()?;
    if matches!(case, "source_guard_drift" | "source_guard_omitted") {
        stage("guard_before_plan")?;
    }
    if case == "source_guard_already" {
        runtime.opening_orders = false;
    }
    let context = runtime.context(false)?;
    let planned = runtime.plan_stock_targets(original.clone(), &context);
    if matches!(
        case,
        "source_guard_stale" | "source_guard_drift" | "source_guard_already_stale"
    ) {
        let failure = planned.err().ok_or("changed inspected census was accepted")?;
        assert_eq!(failure.code, dfmcp_core::ErrorCode::StaleAnchor);
        assert!(failure.message.contains("planning inventory changed"));
        assert!(runtime.original.is_none());
        assert!(runtime.frontier.is_none());
        assert!(runtime.stock_targets_no_work.is_none());
        assert!(runtime.stock_targets.is_none());
        assert!(!runtime.config.path("original.plan").exists());
        assert_eq!(custody_bytes()?, before);
        let retained = inspect(&mut runtime)?;
        assert!(retained["original_plan"].is_null());
        assert!(retained["no_work_stock_goal"].is_null());
        assert!(retained["review"].is_null());
        assert_eq!(retained["original_goal_proven"], false);
        return output(&retained);
    }
    let planned = planned?.value;
    let planned_source = digest(&planned["stock_targets"]["source_digest"])?;
    if case == "source_guard_omitted" {
        assert_ne!(planned_source, inspected);
    } else {
        assert_eq!(planned_source, inspected);
    }
    if case == "source_guard_already" {
        assert_eq!(planned["stock_targets"]["status"], "already_satisfied");
        assert!(runtime.original.is_none());
        assert_eq!(custody_bytes()?, before);
        assert_eq!(
            runtime
                .stock_targets_no_work
                .as_ref()
                .ok_or("guarded no-work watch absent")?
                .request,
            original
        );
        // Repeated Plan, later changed-source samples, stability, cancellation
        // and replacement keep their ordinary existing no-work behavior.
        return no_work_watch(&mut runtime, &planned);
    }
    if case == "source_guard_continue" {
        assert_eq!(planned["stock_targets"]["status"], "already_satisfied");
        assert_eq!(custody_bytes()?, before);
        let witness = planned["no_work_stock_goal"]["goal_witness"].clone();
        stage("continue_fresh")?;
        let context = runtime.context(false)?;
        let continued = runtime
            .continue_stock_goal(continuation_request(&witness)?, &context)?
            .value;
        assert_ne!(digest(&continued["stock_targets"]["source_digest"])?, inspected);
        assert_eq!(
            continued["stock_goal_continuation"]["original_watch_witness"],
            witness
        );
        assert_eq!(continued["stock_targets"]["targets"][0]["baseline_stack_units"], 2);
        assert_eq!(continued["stock_targets"]["targets"][0]["amount"], 4);
        assert_eq!(continued["stock_targets"]["targets"][0]["target_stack_units"], 6);
        assert_eq!(continued["stock_targets"]["targets"][1]["target_stack_units"], 3);
        assert!(runtime.stock_targets_no_work.is_none());
        let plan = runtime.original.as_ref().ok_or("continued guarded original absent")?;
        for step in &plan.steps {
            let obligation = step.obligation.as_ref().ok_or("original obligation absent")?;
            assert_eq!(obligation.deadline_tick.get(), original.deadline_tick);
            assert_eq!(obligation.poll_interval_ticks, original.poll_interval_ticks);
            assert_eq!(obligation.stable_for_observations, original.stable_samples);
        }
        let original_digest = plan.digest;
        let prepared = prepare(&mut runtime, original_digest)?;
        let committed = commit(&mut runtime, &prepared)?;
        assert_same(&committed, &continued);
        assert_eq!(committed["frontier"]["all_applied"], true);
        return output(&committed);
    }
    assert_eq!(planned["stock_targets"]["inventory_semantics"], "available_furniture");
    assert_eq!(planned["stock_targets"]["targets"][0]["baseline_stack_units"], 0);
    assert_eq!(planned["stock_targets"]["targets"][0]["amount"], 4);
    assert_eq!(planned["original_plan"]["steps"][0]["action"]["amount"], 4);
    assert!(planned["review"].is_null());
    let original_digest = digest(&planned["original_plan"]["plan_digest"])?;
    let prepared = prepare(&mut runtime, original_digest)?;
    let committed = commit(&mut runtime, &prepared)?;
    assert_same(&committed, &planned);
    assert_eq!(committed["frontier"]["all_applied"], true);
    assert_eq!(committed["original_goal_proven"], false);
    output(&committed)
}

fn offline() -> TestResult {
    let retained: Value = serde_json::from_str(&std::fs::read_to_string(std::env::var(INPUT)?)?)?;
    let mut runtime = open(Mode::Offline)?;
    let reopened = inspect(&mut runtime)?;
    assert_same(&reopened, &retained);
    assert_eq!(reopened["stock_goal_continuation"], retained["stock_goal_continuation"]);
    assert!(reopened["review"].is_null());
    assert!(reopened["no_work_stock_goal"].is_null());
    assert_eq!(reopened["original_goal_proven"], false);
    output(&reopened)
}

#[test]
fn stock_targets_initial_source_guard_runtime_cases() -> TestResult {
    if let Ok(phase) = std::env::var(PHASE) {
        let case = std::env::var(CASE)?;
        match phase.as_str() {
            "control" => control(&case)?,
            "guard_offline" => offline()?,
            _ => return Err("unknown stock-target source guard fixture phase".into()),
        }
        println!("combined-stock-target-runtime:{phase}:{case}:checked");
        return Ok(());
    }
    let full = format!("{}::stock_targets_initial_source_guard_runtime_cases", module_path!());
    let (_, name) = full.split_once("::").ok_or("stock-target source test name")?;
    let driver = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/stdio/combined_stock_targets_runtime_peer.py");
    let result = Command::new("python3")
        .arg("-B")
        .arg(driver)
        .arg(std::env::current_exe()?)
        .args([name, "source_guard"])
        .output()?;
    assert!(
        result.status.success(),
        "stock-target source guard Runtime campaign: {}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8_lossy(&result.stdout)
            .contains("combined-stock-targets-campaign:source_guard:checked")
    );
    Ok(())
}
