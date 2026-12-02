//! Actual combined Runtime and native TCP doubles, without an MCP transport.
//! The existing Python peer owns the documented native wire protocols. These
//! tests exercise production source acquisition, custody, inspection and plans;
//! they establish neither live-game evidence nor production admission.
use super::super::*;
use dfmcp_adapter::semantic_work_orders::ObservedInventoryIncreaseObjective;
use dfmcp_core::ErrorCode;
use std::path::Path;
use std::process::Command;

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;
const CHILD: &str = "COMBINED_RUNTIME_PREFLIGHT_TEST_CASE";

/// Reuse the native peer's environment in an isolated process, as the native
/// factory tests do, without modifying the test runner's global environment.
fn native_fixture(case: &str, test: &str) -> std::result::Result<bool, Box<dyn std::error::Error>> {
    if let Ok(selected) = std::env::var(CHILD) {
        assert_eq!(selected, case);
        return Ok(true);
    }
    let full_name = format!("{}::{test}", module_path!());
    let (_, name) = full_name.split_once("::").ok_or("runtime test name")?;
    let driver = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/stdio/combined_production_runtime_peer.py");
    let output = Command::new("python3")
        .arg(driver)
        .arg(std::env::current_exe()?)
        .args([name, case])
        .output()?;
    assert!(
        output.status.success(),
        "runtime native case {case}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains(&format!("combined-runtime-preflight:{case}:checked"))
    );
    Ok(false)
}

fn runtime() -> Result<Runtime> {
    Runtime::open(
        Config::from_environment(|| Ok(()))?,
        Mode::Control,
        SessionId::new(27_001),
        WorkBudget {
            max_wall_millis: 60_000,
            max_bytes: 8 * 1024 * MIB,
            max_entities: 8192,
            max_actions: 5,
            max_output_tokens: MAX_OUTPUT_TOKENS,
            max_game_ticks: 0,
        },
    )
}

fn native_calls() -> std::result::Result<Vec<Value>, Box<dyn std::error::Error>> {
    let raw = std::fs::read_to_string(std::env::var("COMBINED_RUNTIME_NATIVE_LOG")?)?;
    raw.lines()
        .map(|line| serde_json::from_str(line).map_err(Into::into))
        .collect()
}

fn operations_reads(calls: &[Value]) -> usize {
    calls
        .iter()
        .filter(|call| {
            call["plugin"] == "dfmcp_operations_v1_3" && call["method"] == "ReadObservation"
        })
        .count()
}

fn no_native_effects(calls: &[Value]) {
    assert!(
        calls
            .iter()
            .all(|call| call["method"].as_str().is_some_and(|method| ![
                "Prepare", "Commit", "Cancel"
            ]
            .iter()
            .any(|prefix| method.starts_with(prefix)))),
        "preflight and original planning must not prepare or dispatch native effects"
    );
}

fn observe(runtime: &mut Runtime) -> Result<Value> {
    let context = runtime.context(false)?;
    Ok(runtime
        .observe(
            ObserveRequest::parse(r#"{"include_operations":true}"#)?,
            &context,
        )?
        .value)
}

fn inspect(runtime: &mut Runtime, source: &Value, query: Value) -> Result<Value> {
    let request = InspectionRequest::parse(
        &json!({"schema":"dfmcp.query/1",
        "expected_anchor":source["anchor"],"query":query})
        .to_string(),
    )?;
    let context = runtime.context(false)?;
    Ok(runtime.inspect_production(request, None, &context)?.value)
}

fn items() -> Value {
    json!({"kind":"entities","kinds":["item"],"fields":["type_key","stack_size"],"limit":1})
}

// Deliberately caller-declared transformations of the captured BED stock. The
// report must never certify these hypothetical recipes as native DF recipes.
fn declared_chain() -> Value {
    json!({"kind":"production_chain","quantity_unit":"stack_units",
        "resources":[{"key":"raw","item_types":["BED"]},
            {"key":"product","item_types":["DOOR"]}],
        "quotas":[{"resource":"raw","minimum_stock":4},
            {"resource":"product","minimum_stock":4}],
        "recipes":[{"output":"product","output_batch_size":1,
            "inputs":[{"resource":"raw","units":1}],"job_token":"DeclaredTransformation",
            "workshop":{"kind":"workshop","type_key":"DeclaredWorkshop"}}],"limit":1})
}

fn declared_comparison() -> Value {
    let mut query = declared_chain();
    query["kind"] = json!("production_chain_compare");
    let mut efficient = query["recipes"].clone();
    efficient[0]["output_batch_size"] = json!(2);
    query["candidates"] = json!([
        {"key":"demanding","recipes":query["recipes"]},
        {"key":"efficient","recipes":efficient}]);
    query
        .as_object_mut()
        .expect("query object")
        .remove("recipes");
    query
}

#[test]
fn native_preflight_inspection_is_read_only_and_growth_plan_acquires_its_own_baseline() -> TestResult
{
    const CASE: &str = "growth";
    if !native_fixture(
        CASE,
        "native_preflight_inspection_is_read_only_and_growth_plan_acquires_its_own_baseline",
    )? {
        return Ok(());
    }
    let mut runtime = runtime()?;
    let observed = observe(&mut runtime)?;
    let source = &observed["production_inspection_source"];
    assert_eq!(source["observation_phase"], "before_plan");
    assert_eq!(source["parent_anchor"], observed["anchor"]);
    assert_ne!(
        source["anchor"]["state_hash"],
        observed["anchor"]["state_hash"]
    );
    assert_eq!(source["anchor"]["tick"], observed["anchor"]["tick"]);
    assert!(source["order_step_id"].is_null());
    assert!(observed["original_plan"].is_null());
    assert_eq!(source["mutation_authority"], false);
    for kind in [
        "production_chain",
        "production_chain_compare",
        "condition_evaluation",
        "item_quantity",
    ] {
        assert!(
            source["query_kinds"]
                .as_array()
                .ok_or("query kinds")?
                .contains(&json!(kind))
        );
    }
    let before_query = native_calls()?;
    assert_eq!(operations_reads(&before_query), 1);

    // The peer has already changed its live inventory to eleven. Query must
    // keep reading the retained seven-unit source without contacting it.
    let report = inspect(&mut runtime, source, items())?;
    assert_eq!(report["production_inspection_source"], *source);
    let inspection = &report["production_inspection"];
    assert_eq!(inspection["anchor"], source["anchor"]);
    assert_eq!(
        inspection["rows"][0]["fields"]["stack_size"]["value"]["value"],
        7
    );
    assert_eq!(inspection["mutation_authority"], false);
    assert_eq!(inspection["commit_compatible"], false);
    let predicate = json!({"op":"field","field":"type_key","comparison":"eq",
        "value":{"type":"text","value":"BED"}});
    for query in [
        json!({"kind":"item_quantity","scope":"observed_projection",
            "quantity_unit":"stack_units","predicate":predicate}),
        json!({"kind":"condition_evaluation","condition":{
            "op":"item_quantity","scope":"observed_projection",
            "quantity_unit":"stack_units","predicate":predicate,
            "comparison":"ge","value":7}}),
    ] {
        let inspected = inspect(&mut runtime, source, query)?;
        let evidence = &inspected["production_inspection"];
        assert_eq!(evidence["anchor"], source["anchor"]);
        assert_eq!(
            evidence["evidence_anchor"]["game_tick"],
            source["anchor"]["tick"]
        );
        assert_eq!(
            evidence["evidence_anchor"]["state_hash"],
            source["anchor"]["state_hash"]
        );
        assert_eq!(evidence["source_digest"], source["source_digest"]);
        assert_eq!(evidence["inspection_scope"], "preplan_captured_operations");
        assert_eq!(evidence["native_captures"], 0);
        assert_eq!(evidence["watch_registered"], false);
        assert_eq!(evidence["watch_evaluated"], false);
        assert_eq!(evidence["mutation_authority"], false);
        assert_eq!(evidence["commit_compatible"], false);
        assert_eq!(evidence["original_goal_evidence"], false);
        assert!(inspected["original_plan"].is_null());
        if evidence["kind"] == "item_quantity" {
            assert_eq!(evidence["quantity"]["quantity_min"], 7);
            assert_eq!(evidence["quantity"]["quantity_max"], 7);
        } else {
            assert_eq!(evidence["evaluation"]["status"], "condition_met");
            assert_eq!(evidence["evaluation"]["watch_completion_proven"], false);
        }
    }
    let diagnosis = inspect(
        &mut runtime,
        source,
        json!({"kind":"production_diagnosis","limit":1}),
    )?;
    assert_eq!(
        diagnosis["production_inspection"]["anchor"],
        source["anchor"]
    );
    // The fixture has observed BED stock, but its stack of seven is not a
    // placeable singleton. Keep that distinction through the public Query.
    let furniture = inspect(
        &mut runtime,
        source,
        json!({"kind":"furniture_allocation",
        "slots":[{"name":"bed","kind":"bed","target":[2,2,3]}]}),
    )?;
    let allocation = &furniture["production_inspection"];
    assert_eq!(allocation["status"], "shortage");
    assert_eq!(allocation["source_digest"], source["source_digest"]);
    assert_eq!(allocation["original_goal_evidence"], false);
    assert!(allocation["plan"].is_null());
    let first_chain = inspect(&mut runtime, source, declared_chain())?;
    let chain = &first_chain["production_inspection"];
    assert_eq!(chain["anchor"], source["anchor"]);
    assert_eq!(chain["source_digest"], source["source_digest"]);
    assert_eq!(chain["inspection_scope"], "preplan_captured_operations");
    assert_eq!(chain["model_feasible"], false);
    assert_eq!(chain["summary"]["shortage_resources"], 1);
    assert_eq!(chain["native_recipe_verified"], false);
    assert!(chain["continuation"].is_string());
    let mut next_chain = declared_chain();
    next_chain["continuation"] = chain["continuation"].clone();
    next_chain["limit"] = json!(128);
    let second_chain = inspect(&mut runtime, source, next_chain)?;
    assert_eq!(
        second_chain["production_inspection"]["analysis_digest"],
        chain["analysis_digest"]
    );
    let comparison = inspect(&mut runtime, source, declared_comparison())?;
    let compared = &comparison["production_inspection"];
    assert_eq!(
        compared["summary"]["feasible_candidates"],
        json!(["efficient"])
    );
    assert_eq!(
        compared["summary"]["deficit_frontier"],
        json!(["efficient"])
    );
    assert_eq!(compared["source_digest"], source["source_digest"]);
    for result in [chain, compared] {
        for flag in [
            "plan_created",
            "reservation_created",
            "commit_compatible",
            "mutation_dispatched",
            "native_recipe_verified",
            "completion_proven",
            "original_goal_evidence",
        ] {
            assert_eq!(result[flag], false, "{flag}: {result}");
        }
    }
    assert_eq!(native_calls()?, before_query, "Query made a native request");

    let request = Request::parse(&json!({
        "expected_observation":observed["observation"]["seal"],
        "units":["43"],"labor":"MINE","enabled":true,
        "recipe":"wooden_bed","amount":2,"deadline_tick":300,
        "poll_interval_ticks":5,"stable_samples":1,
        "objective":{"kind":"observed_inventory_increase","item_type":"BED","increase_stack_units":2}
    }).to_string())?;
    let context = runtime.context(false)?;
    let planned = runtime.plan(request, &context)?.value;
    assert!(!planned["original_plan"].is_null());
    assert!(planned["production_inspection_source"].is_null());
    assert!(planned["review"].is_null());
    assert_eq!(planned["original_goal_proven"], false);
    let original = runtime.original.as_ref().ok_or("original plan")?;
    let increase = original
        .steps
        .iter()
        .find_map(|step| ObservedInventoryIncreaseObjective::from_selected_plan(original, step.id))
        .ok_or("sealed inventory increase")?;
    assert_eq!(increase.baseline_stack_units(), 11);
    assert_eq!(increase.increase_stack_units(), 2);
    assert_eq!(increase.target_stack_units(), 13);
    assert_eq!(increase.baseline_anchor(), original.anchor);
    assert_ne!(
        increase.baseline_source_digest().to_hex(),
        source["source_digest"]
            .as_str()
            .ok_or("preflight source digest")?
    );
    let after_plan = native_calls()?;
    assert_eq!(
        operations_reads(&after_plan),
        2,
        "growth planning must acquire exactly one independent baseline"
    );
    no_native_effects(&after_plan);
    assert!(inspect(&mut runtime, source, items()).is_err());
    assert_eq!(native_calls()?, after_plan);
    println!("combined-runtime-preflight:{CASE}:checked");
    Ok(())
}

#[test]
fn native_preflight_refresh_and_default_observe_withdraw_stale_sources() -> TestResult {
    const CASE: &str = "refresh";
    if !native_fixture(
        CASE,
        "native_preflight_refresh_and_default_observe_withdraw_stale_sources",
    )? {
        return Ok(());
    }
    let mut runtime = runtime()?;
    let first = observe(&mut runtime)?;
    let first_source = &first["production_inspection_source"];
    let first_chain = inspect(&mut runtime, first_source, declared_chain())?;
    let continuation = first_chain["production_inspection"]["continuation"].clone();
    assert!(continuation.is_string());
    let second = observe(&mut runtime)?;
    let second_source = &second["production_inspection_source"];
    assert_ne!(first_source["anchor"], second_source["anchor"]);
    assert_ne!(
        first_source["source_digest"],
        second_source["source_digest"]
    );
    let current = inspect(&mut runtime, second_source, items())?;
    assert_eq!(
        current["production_inspection"]["rows"][0]["fields"]["stack_size"]["value"]["value"],
        11
    );
    let before_refusal = native_calls()?;
    let mut stale_chain = declared_chain();
    stale_chain["continuation"] = continuation;
    assert!(matches!(inspect(&mut runtime, second_source, stale_chain),
        Err(cause) if cause.code == ErrorCode::StaleAnchor));
    // A failed query withdraws current visibility without erasing the source
    // publisher's identity history; only another Observe restores visibility.
    assert!(inspect(&mut runtime, second_source, items()).is_err());
    assert_eq!(native_calls()?, before_refusal);

    let refreshed = observe(&mut runtime)?;
    let before_anchor_refusal = native_calls()?;
    assert!(matches!(inspect(&mut runtime, first_source, items()),
        Err(cause) if cause.code == ErrorCode::StaleAnchor));
    assert!(
        inspect(
            &mut runtime,
            &refreshed["production_inspection_source"],
            items()
        )
        .is_err()
    );
    assert_eq!(native_calls()?, before_anchor_refusal);

    let fresh = observe(&mut runtime)?;
    assert_eq!(
        fresh["production_inspection_source"]["observation_phase"],
        "before_plan"
    );
    let before_default = native_calls()?;
    let context = runtime.context(false)?;
    let ordinary = runtime.observe(ObserveRequest::default(), &context)?.value;
    assert!(ordinary["production_inspection_source"].is_null());
    let after_default = native_calls()?;
    assert_eq!(
        operations_reads(&after_default),
        operations_reads(&before_default),
        "default Observe must not capture operations"
    );
    assert!(
        inspect(
            &mut runtime,
            &fresh["production_inspection_source"],
            items()
        )
        .is_err()
    );
    assert_eq!(native_calls()?, after_default);
    assert!(runtime.original.is_none());
    no_native_effects(&after_default);
    println!("combined-runtime-preflight:{CASE}:checked");
    Ok(())
}
