//! Exercise the actual spatial/1.8 query path with an injected coherent source.
use super::super::*;
use super::chain::tests::{fixture, query};
use std::collections::VecDeque;

struct Script {
    values: VecDeque<LiveSpatialCitizenObservation>,
    calls: Arc<AtomicUsize>,
    fenced: bool,
}
impl Source for Script {
    fn read(&mut self, _: Duration) -> Result<LiveSpatialCitizenObservation> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.values
            .pop_front()
            .ok_or_else(|| error(ErrorCode::AdapterUnavailable, "chain fixture exhausted"))
    }
    fn poisoned(&self) -> bool {
        self.fenced
    }
    fn fence(&mut self) {
        self.fenced = true;
    }
    fn pages(&self) -> u32 {
        1
    }
}
struct Registered {
    id: SessionId,
    calls: Arc<AtomicUsize>,
}
impl Registered {
    fn handle(&self) -> Option<String> {
        Some(self.id.to_string())
    }
}
impl Drop for Registered {
    fn drop(&mut self) {
        let _ = fortress_cancel(self.handle(), Some("session".into()), Some(true));
    }
}
fn register(tokens: u32) -> Result<Registered> {
    let first = fixture::observation(3, 2, 7, false)?;
    let limits = CitizenSpatialLimits {
        spatial: SpatialLimits {
            operations: PagedOperationsLimits::default(),
            region: first.spatial().terrain().map.region,
        },
        citizens: 4096,
    };
    let mut state = LiveSpatialCitizenState::default();
    state.publish(first)?;
    let anchor = state
        .snapshot()
        .ok_or_else(|| error(ErrorCode::InvalidRequest, "chain snapshot absent"))?
        .anchor();
    let id = next_id()?;
    let calls = Arc::new(AtomicUsize::new(0));
    let session = Session {
        id,
        state,
        limits,
        journal: None,
        _watch_journal: None,
        request: 0,
        _slot: Slot::reserve()?,
        source: Box::new(Script {
            values: VecDeque::from([fixture::observation(4, 2, 8, false)?]),
            calls: calls.clone(),
            fenced: false,
        }),
        budget: WorkBudget {
            max_entities: limits.entity_limit(),
            max_bytes: 1024 * 1024,
            max_output_tokens: tokens,
            max_wall_millis: 60_000,
            ..WorkBudget::default()
        },
        grants: [Capability::Query, Capability::Observe, Capability::Doctor]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                scope: CapabilityScope {
                    fortress_id: Some(anchor.fortress_id),
                    ..CapabilityScope::default()
                },
                max_risk: RiskTier::ReadOnly,
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
    };
    lock(&SESSIONS)?.insert(id, Arc::new(Mutex::new(session)));
    Ok(Registered { id, calls })
}
fn decode(raw: &str) -> Result<Value> {
    serde_json::from_str(raw).map_err(|_| error(ErrorCode::InvalidRequest, "chain response JSON"))
}
fn ask(s: &Registered, query: Value) -> Result<Value> {
    decode(&fortress_query(s.handle(), None, Some(query)))
}
fn envelope(query: Value) -> Value {
    json!({"schema":"dfmcp.query/1","query":query})
}

#[test]
fn live_chain_query_exposes_dependencies_and_deficits_without_game_reads_or_writes() -> Result<()> {
    let _serial = crate::test_serial();
    let s = register(65_536)?;
    let out = ask(&s, query())?;
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["model_feasible"], false);
    assert_eq!(out["summary"]["modeled_steps"], 2);
    assert_eq!(out["summary"]["shortage_resources"], 1);
    assert_eq!(out["agent_turn"]["briefing"]["bridge_protocol"], "1.8");
    let schema = crate::live_spatial_citizens_server::schema_paging::test_decode_schema(
        &fortress_query(s.handle(), Some("schema".into()), None),
    )?;
    assert_eq!(schema["ok"], true, "{schema}");
    assert!(
        schema["query_schema"]["$defs"]["query"]["oneOf"]
            .as_array()
            .ok_or_else(|| error(ErrorCode::InvalidRequest, "chain schema"))?
            .iter()
            .any(|v| v["properties"]["kind"]["const"] == "production_chain")
    );
    assert_eq!(s.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        decode(&fortress_commit(s.handle()))?["error"]["code"],
        "capability_denied"
    );
    Ok(())
}

#[test]
fn paginated_chain_keeps_current_watch_evidence_and_complete_summary() -> Result<()> {
    let _serial = crate::test_serial();
    let s = register(4096)?;
    let watch = ask(
        &s,
        envelope(json!({"kind":"watch","key":"chain-review",
        "condition":{"op":"paused","value":true},"deadline_tick":105u64*403200+100,"stable_observations":2})),
    )?;
    assert_eq!(watch["ok"], true, "{watch}");
    let before = ask(&s, envelope(json!({"kind":"watches"})))?;
    let mut q = query();
    q["query"]["limit"] = json!(1);
    let first = ask(&s, q.clone())?;
    assert_eq!(first["ok"], true, "{first}");
    let mut rows = Vec::new();
    for _ in 0..8 {
        let raw = fortress_query(s.handle(), None, Some(q.clone()));
        assert!(raw.len() <= 16_384);
        let page = decode(&raw)?;
        assert_eq!(page["ok"], true, "{raw}");
        assert_eq!(page["summary"], first["summary"]);
        assert_eq!(page["model_digest"], first["model_digest"]);
        assert_eq!(
            page["agent_turn"]["active_work"]["obligations"][0]["stable_observations"],
            1
        );
        rows.extend(
            page["rows"]
                .as_array()
                .ok_or_else(|| error(ErrorCode::InvalidRequest, "chain rows"))?
                .iter()
                .cloned(),
        );
        if page["continuation"].is_null() {
            break;
        }
        q["query"]["continuation"] = page["continuation"].clone();
        q["query"]["limit"] = json!(2);
    }
    assert_eq!(rows.len(), 8);
    assert_eq!(s.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        ask(&s, envelope(json!({"kind":"watches"})))?["records"],
        before["records"]
    );
    assert_eq!(decode(&fortress_observe(s.handle()))?["ok"], true);
    q["query"]["continuation"] = first["continuation"].clone();
    assert_eq!(ask(&s, q)?["error"]["code"], "stale_anchor");
    let current = ask(&s, query())?;
    assert_eq!(current["ok"], true, "{current}");
    assert_eq!(current["model_feasible"], true);
    assert_eq!(current["observed_quotas_met"], false);
    Ok(())
}

#[test]
fn fenced_or_unauthorized_sources_cannot_be_used_for_chain_planning() -> Result<()> {
    let _serial = crate::test_serial();
    let s = register(4096)?;
    {
        let handle = resolve(s.handle())?;
        lock(&handle)?.source.fence();
    }
    assert_eq!(ask(&s, query())?["error"]["code"], "adapter_unavailable");
    {
        let handle = resolve(s.handle())?;
        lock(&handle)?.grants.clear();
    }
    assert_eq!(ask(&s, query())?["error"]["code"], "capability_denied");
    assert_eq!(s.calls.load(Ordering::SeqCst), 0);
    Ok(())
}

#[path = "production_chain_compare_runtime_tests.rs"]
mod comparisons;


// These scenarios traverse the public query handler and the real private
// observation journal. Changed stock must be read from the selected record,
// while authority and active watches always belong to the current session.
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

static NEXT_CHAIN_HISTORY: AtomicUsize = AtomicUsize::new(0);

fn history_io(_: std::io::Error) -> DfmcpError {
    error(ErrorCode::CorruptLedger, "production history fixture I/O")
}

struct HistoryFiles {
    directory: PathBuf,
    path: PathBuf,
}

impl HistoryFiles {
    fn new() -> Result<Self> {
        let directory = std::env::temp_dir()
            .canonicalize()
            .map_err(history_io)?
            .join(format!(
                "dfmcp-chain-history-{}-{}",
                std::process::id(),
                NEXT_CHAIN_HISTORY.fetch_add(1, Ordering::Relaxed)
            ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .map_err(history_io)?;
        Ok(Self {
            path: directory.join("observations.bin"),
            directory,
        })
    }

    fn attach(&self, registered: &Registered) -> Result<()> {
        let handle = resolve(registered.handle())?;
        let mut session = lock(&handle)?;
        let context = session.context()?;
        history::attach(
            &mut session,
            &self.path,
            dfmcp_adapter::operations_journal::TailRecovery::Refuse,
            &context,
        )
    }

    fn reopen(&self, limits: CitizenSpatialLimits, budget: WorkBudget) -> Result<Registered> {
        let id = next_id()?;
        let session = archive::open(
            id,
            Slot::reserve()?,
            &self.path,
            limits,
            budget,
            &archive::requested_capabilities(None)?,
        )?;
        assert!(session.source.archive_only());
        assert_eq!(session.source.pages(), 0);
        lock(&SESSIONS)?.insert(id, Arc::new(Mutex::new(session)));
        Ok(Registered {
            id,
            calls: Arc::new(AtomicUsize::new(0)),
        })
    }

    fn bytes(&self) -> Result<Vec<u8>> {
        fs::read(&self.path).map_err(history_io)
    }
}

impl Drop for HistoryFiles {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_dir(&self.directory);
    }
}

fn historical_chain(entry: &Value, input: Value) -> Value {
    envelope(json!({
        "kind": "historical_query",
        "record": entry["record"],
        "record_digest": entry["record_digest"],
        "query": input["query"],
    }))
}

fn history_entries(registered: &Registered) -> Result<Vec<Value>> {
    let result = ask(registered, envelope(json!({"kind":"history","limit":8})))?;
    assert_eq!(result["ok"], true, "{result}");
    result["rows"]
        .as_array()
        .cloned()
        .ok_or_else(|| error(ErrorCode::InvalidRequest, "production history rows absent"))
}

fn assert_historical_model(out: &Value, entry: &Value) {
    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["historical"], true);
    assert_eq!(out["anchor"], entry["anchor"]);
    assert_eq!(out["agent_turn"]["anchor"], entry["anchor"]);
    assert_eq!(out["journal_record"], *entry);
    assert_eq!(out["native_captures"], 0);
    assert_eq!(out["agent_turn"]["continuity"]["status"], "partial");
    assert_eq!(
        out["agent_turn"]["coverage"]["current_freshness_proven"],
        false
    );
    for field in [
        "plan_created",
        "reservation_created",
        "commit_compatible",
        "mutation_dispatched",
        "native_recipe_verified",
        "completion_proven",
    ] {
        assert_eq!(out[field], false, "{field}: {out}");
    }
}

#[test]
fn historical_chains_keep_original_stock_while_live_source_and_watches_advance() -> Result<()> {
    let _serial = crate::test_serial();
    let files = HistoryFiles::new()?;
    let s = register(65_536)?;
    files.attach(&s)?;
    let entry = history_entries(&s)?[0].clone();
    let original_chain = ask(&s, query())?;
    let original_comparison = ask(&s, comparisons::comparison())?;
    let watch = ask(
        &s,
        envelope(json!({
            "kind":"watch","key":"historical-chain",
            "condition":{"op":"paused","value":true},
            "deadline_tick":105u64 * 403200 + 100,
            "stable_observations":3,
        })),
    )?;
    assert_eq!(watch["ok"], true, "{watch}");
    assert_eq!(decode(&fortress_observe(s.handle()))?["ok"], true);
    let current_chain = ask(&s, query())?;
    assert_eq!(current_chain["model_feasible"], true);
    let watches = ask(&s, envelope(json!({"kind":"watches"})))?;
    let bytes = files.bytes()?;

    for (input, original) in [
        (query(), original_chain),
        (comparisons::comparison(), original_comparison),
    ] {
        let old = ask(&s, historical_chain(&entry, input))?;
        assert_historical_model(&old, &entry);
        assert_eq!(old["source_digest"], original["source_digest"]);
        assert_eq!(old["analysis_digest"], original["analysis_digest"]);
        assert_eq!(old["rows"], original["rows"]);
        assert_eq!(old["summary"], original["summary"]);
        assert_eq!(old["current_live_anchor"], current_chain["anchor"]);
        assert_eq!(
            old["agent_turn"]["active_work"]["obligations"][0]["stable_observations"],
            watches["agent_turn"]["active_work"]["obligations"][0]["stable_observations"]
        );
    }
    let old = ask(&s, historical_chain(&entry, query()))?;
    assert_eq!(old["model_feasible"], false);
    assert_eq!(s.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        ask(&s, envelope(json!({"kind":"watches"})))?["records"],
        watches["records"]
    );
    assert_eq!(files.bytes()?, bytes);
    assert_eq!(ask(&s, query())?["anchor"], current_chain["anchor"]);

    {
        let handle = resolve(s.handle())?;
        lock(&handle)?.source.fence();
    }
    for input in [query(), comparisons::comparison()] {
        assert_eq!(
            ask(&s, input.clone())?["error"]["code"],
            "adapter_unavailable"
        );
        assert_historical_model(&ask(&s, historical_chain(&entry, input))?, &entry);
    }
    assert_eq!(s.calls.load(Ordering::SeqCst), 1);
    assert_eq!(files.bytes()?, bytes);
    Ok(())
}

#[test]
fn historical_chain_pages_bind_selected_source_model_and_current_session() -> Result<()> {
    let _serial = crate::test_serial();
    let files = HistoryFiles::new()?;
    let s = register(65_536)?;
    files.attach(&s)?;
    assert_eq!(decode(&fortress_observe(s.handle()))?["ok"], true);
    let entries = history_entries(&s)?;
    assert_eq!(entries.len(), 2);
    let bytes = files.bytes()?;
    let mut retained_page = None;
    for mut input in [query(), comparisons::comparison()] {
        input["query"]["limit"] = json!(1);
        let first = ask(&s, historical_chain(&entries[0], input.clone()))?;
        assert_historical_model(&first, &entries[0]);
        assert!(first["continuation"].is_string());
        input["query"]["continuation"] = first["continuation"].clone();
        input["query"]["limit"] = json!(128);
        let next = ask(&s, historical_chain(&entries[0], input.clone()))?;
        assert_historical_model(&next, &entries[0]);
        assert_eq!(next["analysis_digest"], first["analysis_digest"]);
        assert_eq!(next["summary"], first["summary"]);
        assert_eq!(
            ask(&s, historical_chain(&entries[1], input.clone()))?["error"]["code"],
            "stale_anchor"
        );
        assert_eq!(ask(&s, input.clone())?["error"]["code"], "stale_anchor");
        let mut changed = input.clone();
        if changed["query"]["kind"] == "production_chain" {
            changed["query"]["recipes"][1]["job_token"] = json!("ChangedModel");
        } else {
            changed["query"]["candidates"][1]["recipes"][0]["job_token"] =
                json!("ChangedModel");
        }
        assert_eq!(
            ask(&s, historical_chain(&entries[0], changed))?["error"]["code"],
            "stale_anchor"
        );
        let repeated = ask(&s, historical_chain(&entries[0], input.clone()))?;
        assert_eq!(repeated["rows"], next["rows"]);
        assert_eq!(repeated["analysis_digest"], next["analysis_digest"]);
        retained_page = Some(historical_chain(&entries[0], input));
    }
    assert_eq!(s.calls.load(Ordering::SeqCst), 1);
    assert_eq!(files.bytes()?, bytes);
    let (limits, budget) = {
        let handle = resolve(s.handle())?;
        let session = lock(&handle)?;
        (session.limits, session.budget)
    };
    drop(s);
    let archive = files.reopen(limits, budget)?;
    assert_eq!(
        ask(
            &archive,
            retained_page.ok_or_else(|| error(ErrorCode::InvalidRequest, "history page absent"))?
        )?["error"]["code"],
        "stale_anchor"
    );
    assert_eq!(files.bytes()?, bytes);
    Ok(())
}

#[test]
fn archive_reopen_runs_both_chain_queries_on_latest_or_exact_older_capture() -> Result<()> {
    let _serial = crate::test_serial();
    let files = HistoryFiles::new()?;
    let live = register(65_536)?;
    files.attach(&live)?;
    assert_eq!(decode(&fortress_observe(live.handle()))?["ok"], true);
    let entries = history_entries(&live)?;
    let (limits, budget) = {
        let handle = resolve(live.handle())?;
        let session = lock(&handle)?;
        (session.limits, session.budget)
    };
    drop(live);
    let bytes = files.bytes()?;
    let archive = files.reopen(limits, budget)?;
    let current = ask(&archive, query())?;
    assert_eq!(current["model_feasible"], true);
    for input in [query(), comparisons::comparison()] {
        let latest = ask(&archive, input.clone())?;
        assert_historical_model(&latest, &entries[1]);
        let old = ask(&archive, historical_chain(&entries[0], input))?;
        assert_historical_model(&old, &entries[0]);
        for result in [&old, &latest] {
            assert_eq!(result["archive_only"], true);
            assert_eq!(result["live"], false);
            assert_eq!(result["bridge_connection_present"], false);
            assert_eq!(result["current_freshness_proven"], false);
            assert_eq!(
                result["agent_turn"]["briefing"]["watch_evidence_loaded"],
                false
            );
        }
        assert_ne!(old["analysis_digest"], latest["analysis_digest"]);
        assert_ne!(old["source_digest"], latest["source_digest"]);
    }
    assert_eq!(
        ask(&archive, historical_chain(&entries[0], query()))?["model_feasible"],
        false
    );
    assert_eq!(
        ask(&archive, historical_chain(&entries[0], comparisons::comparison()))?["summary"]
            ["feasible_candidates"],
        json!(["efficient"])
    );
    assert_eq!(
        ask(&archive, comparisons::comparison())?["summary"]["feasible_candidates"],
        json!(["demanding", "efficient"])
    );
    assert_eq!(
        ask(&archive, envelope(json!({"kind":"watch"})))?["error"]["code"],
        "capability_denied"
    );
    assert_eq!(
        decode(&fortress_commit(archive.handle()))?["error"]["code"],
        "capability_denied"
    );
    assert_eq!(files.bytes()?, bytes);
    Ok(())
}

#[test]
fn historical_chains_cannot_revive_expired_authority_or_bypass_model_budgets() -> Result<()> {
    let _serial = crate::test_serial();
    let files = HistoryFiles::new()?;
    let s = register(65_536)?;
    files.attach(&s)?;
    assert_eq!(decode(&fortress_observe(s.handle()))?["ok"], true);
    let entries = history_entries(&s)?;
    let bytes = files.bytes()?;
    let old_tick = entries[0]["anchor"]["game_tick"]
        .as_u64()
        .ok_or_else(|| error(ErrorCode::InvalidRequest, "history tick absent"))?;
    for input in [query(), comparisons::comparison()] {
        let mut invalid = historical_chain(&entries[0], input.clone());
        invalid["expected_anchor"] = entries[0]["anchor"].clone();
        assert_eq!(ask(&s, invalid)?["error"]["code"], "stale_anchor");
        let mut limited = input.clone();
        limited["query"]["max_work"] = json!(1);
        let denied = ask(&s, historical_chain(&entries[0], limited))?;
        assert_eq!(denied["error"]["code"], "budget_exceeded");
        assert!(denied.get("rows").is_none());
        assert!(denied.get("analysis_digest").is_none());
        let mut invalid = input;
        invalid["query"]["commit"] = json!(true);
        assert_eq!(
            ask(&s, historical_chain(&entries[0], invalid))?["error"]["code"],
            "invalid_request"
        );
    }
    {
        let handle = resolve(s.handle())?;
        let mut session = lock(&handle)?;
        for grant in &mut session.grants {
            if grant.capability == Capability::Query {
                grant.expires_at_tick = Some(dfmcp_core::GameTick(old_tick));
            }
        }
    }
    for input in [query(), comparisons::comparison()] {
        assert_eq!(
            ask(&s, historical_chain(&entries[0], input))?["error"]["code"],
            "capability_denied"
        );
    }
    {
        let handle = resolve(s.handle())?;
        let mut session = lock(&handle)?;
        for grant in &mut session.grants {
            if grant.capability == Capability::Query {
                grant.expires_at_tick = None;
                grant.remaining_uses = Some(0);
            }
        }
    }
    for input in [query(), comparisons::comparison()] {
        assert_eq!(
            ask(&s, historical_chain(&entries[0], input))?["error"]["code"],
            "capability_denied"
        );
    }
    assert_eq!(s.calls.load(Ordering::SeqCst), 1);
    assert_eq!(files.bytes()?, bytes);
    Ok(())
}
