use super::*;
use dfmcp_adapter::workshop_construction::{
    WorkshopNativeSummary, WorkshopPlan, WorkshopPreparation, WorkshopProgress, WorkshopRecord,
    journal::WorkshopDispatch,
};
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, GameTick, ObservationCursor, OperationContext,
    RequestId, RiskTier, SessionId, StateAnchor, WorkBudget,
};
use std::collections::VecDeque;

#[path = "site_approach_tests.rs"]
mod approach_tests;

fn configured() -> Value {
    json!({"schema":SCHEMA, "directory":"/tmp/dfmcp-workshop-site-search",
        "endpoint":"127.0.0.1:5000", "initialize":true, "acknowledged":null,
        "world_folder":"region1", "site_id":1, "df_version":"test-df",
        "dfhack_version":"test-dfhack", "generation":7, "map_dimensions":[64,64,8],
        "item_id":42, "center":[15,15,2], "center_extent":[2,1,1],
        "scope":[0,0,0,63,63,7], "protected":[], "authority_expires_tick":1000000,
        "lease_ticks":1200, "checkpoint":"disposable-fortress-no-checkpoint"})
}
fn capture(center: [u32; 3], eligible: bool) -> Result<WorkshopCapture> {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../tests/native/workshop/vectors.json"
    ))
    .map_err(|_| invalid("invalid native fixture"))?;
    let raw = vectors["capture"].as_str().ok_or_else(exhausted)?;
    let mut bytes = raw
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).map_err(|_| exhausted())?, 16)
                .map_err(|_| exhausted())
        })
        .collect::<Result<Vec<_>>>()?;
    for (axis, value) in center.iter().enumerate() {
        bytes[82 + axis * 4..86 + axis * 4].copy_from_slice(&value.to_be_bytes());
    }
    // The native fixture's free-footprint bit is source evidence, not a mock
    // implementation of the selection algorithm.
    bytes[74] = u8::from(eligible);
    WorkshopCapture::decode(&bytes)
}
fn changed(capture: &WorkshopCapture, offset: usize, bytes: &[u8]) -> Result<WorkshopCapture> {
    let mut raw = capture.canonical_bytes().to_vec();
    raw[offset..offset + bytes.len()].copy_from_slice(bytes);
    WorkshopCapture::decode(&raw)
}
fn work() -> Result<Work> {
    let sample = capture([15, 15, 2], true)?;
    Work::new(
        &OperationContext {
            session_id: SessionId::new(1),
            request_id: RequestId::new(2),
            anchor: StateAnchor {
                fortress_id: sample.fortress_id(),
                cursor: ObservationCursor::ORIGIN,
                tick: GameTick(0),
                state_hash: sample.witness(),
            },
            budget: WorkBudget {
                max_wall_millis: 60000,
                max_bytes: 128 * 1024 * 1024,
                max_entities: 128,
                ..WorkBudget::CONSERVATIVE_DEFAULT
            },
            grants: [Capability::Query, Capability::Observe]
                .into_iter()
                .map(|capability| CapabilityGrant {
                    capability,
                    scope: CapabilityScope {
                        fortress_id: Some(sample.fortress_id()),
                        ..CapabilityScope::default()
                    },
                    max_risk: RiskTier::ReadOnly,
                    expires_at_tick: Some(GameTick(1000000)),
                    remaining_uses: None,
                })
                .collect(),
            cancellation_requested: false,
        },
        4 * 1024 * 1024,
    )
}

struct Source {
    manifest: WorkshopManifest,
    summary: WorkshopNativeSummary,
    captures: VecDeque<WorkshopCapture>,
    reads: Vec<WorkshopSelection>,
    allowances: Vec<(u64, u64)>,
    change_manifest_at: Option<usize>,
    change_summary_at: Option<usize>,
    other_calls: usize,
    events: Option<std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>>,
    observe_error: Option<dfmcp_core::DfmcpError>,
}
impl Source {
    fn new(captures: Vec<WorkshopCapture>) -> Result<Self> {
        let sample = capture([15, 15, 2], true)?;
        Ok(Self {
            manifest: WorkshopManifest {
                endpoint: "127.0.0.1:5000".parse().map_err(|_| exhausted())?,
                fortress: sample.fortress().clone(),
                generation: sample.generation(),
                df_version: "test-df".to_owned(),
                dfhack_version: "test-dfhack".to_owned(),
            },
            summary: WorkshopNativeSummary::new(false, 0)?,
            captures: captures.into(),
            reads: Vec::new(),
            allowances: Vec::new(),
            change_manifest_at: None,
            change_summary_at: None,
            other_calls: 0,
            events: None,
            observe_error: None,
        })
    }
    fn unexpected<T>(&mut self) -> Result<T> {
        self.other_calls += 1;
        Err(error(
            ErrorCode::InternalInvariantViolation,
            "site search called a non-read native operation",
        ))
    }
}
impl WorkshopSource for Source {
    fn manifest(&self) -> &WorkshopManifest {
        &self.manifest
    }
    fn native_summary(&self) -> WorkshopNativeSummary {
        self.summary
    }
    fn fence(&mut self) {
        if let Some(events) = &self.events {
            events.borrow_mut().push("fence");
        }
    }
    fn observe(
        &mut self,
        selection: WorkshopSelection,
        c: &OperationContext,
        timeout: Duration,
    ) -> Result<WorkshopCapture> {
        c.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
        assert_eq!(timeout.as_millis(), u128::from(c.budget.max_wall_millis));
        self.reads.push(selection);
        if let Some(events) = &self.events {
            events.borrow_mut().push("workshop");
        }
        self.allowances
            .push((c.budget.max_bytes, c.budget.max_wall_millis));
        if self.change_manifest_at == Some(self.reads.len()) {
            self.manifest.dfhack_version.push_str("-changed");
        }
        if self.change_summary_at == Some(self.reads.len()) {
            self.summary = WorkshopNativeSummary::new(false, 1)?;
        }
        if let Some(cause) = self.observe_error.take() {
            return Err(cause);
        }
        self.captures
            .pop_front()
            .ok_or_else(|| invalid("unexpected extra native read"))
    }
    fn prepare(
        &mut self,
        _: &WorkshopPlan,
        _: &OperationContext,
        _: Duration,
    ) -> Result<WorkshopPreparation> {
        self.unexpected()
    }
    fn commit(
        &mut self,
        _: WorkshopDispatch<'_>,
        _: &OperationContext,
        _: Duration,
    ) -> Result<WorkshopRecord> {
        self.unexpected()
    }
    fn query(
        &mut self,
        _: &WorkshopPlan,
        _: &OperationContext,
        _: Duration,
    ) -> Result<Option<WorkshopRecord>> {
        self.unexpected()
    }
    fn cancel(
        &mut self,
        _: &WorkshopPlan,
        _: &OperationContext,
        _: Duration,
    ) -> Result<WorkshopRecord> {
        self.unexpected()
    }
    fn progress(
        &mut self,
        _: u32,
        _: u32,
        _: &OperationContext,
        _: Duration,
    ) -> Result<WorkshopProgress> {
        self.unexpected()
    }
}
fn search(config: &Config, source: &mut Source, work: &mut Work) -> Result<Outcome> {
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let allowance = domain.allowance(work)?;
    work.reserve(allowance)?;
    scan(
        config,
        domain,
        config.input.item_id.ok_or_else(exhausted)?,
        source,
        work,
        allowance - CONNECT_BYTES,
        &mut |_, _| Ok(()),
    )
}

#[test]
fn site_search_configuration_closes_domain_material_and_legacy_policy() -> Result<()> {
    let value = configured();
    let config = Config::parse(&value.to_string())?;
    assert!(config.selection_allowed(WorkshopSelection::new(42, [16, 15, 2])?));
    assert!(!config.selection_allowed(WorkshopSelection::new(42, [17, 15, 2])?));
    assert!(!config.selection_allowed(WorkshopSelection::new(43, [15, 15, 2])?));
    for (field, bad) in [
        ("center_extent", json!([0, 1, 1])),
        ("center_extent", json!([65, 1, 1])),
        ("center_extent", json!([u32::MAX, 2, 1])),
        ("center_extent", Value::Null),
        ("center", json!([62, 15, 2])),
        ("scope", json!([15, 15, 2, 16, 16, 2])),
        ("item_id", Value::Null),
        ("tree_material_source", json!({})),
        ("native_command", json!("build")),
    ] {
        let mut changed = value.clone();
        changed[field] = bad;
        assert!(Config::parse(&changed.to_string()).is_err(), "{field}");
    }
    let mut legacy = value.clone();
    legacy["schema"] = json!("dfmcp.workshop-mcp-development/1");
    assert!(Config::parse(&legacy.to_string()).is_err());
    legacy["center_extent"] = Value::Null;
    assert!(Config::parse(&legacy.to_string()).is_err());
    legacy
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("center_extent");
    assert!(Config::parse(&legacy.to_string())?.site_search.is_none());
    Ok(())
}

#[test]
fn site_search_skips_ineligible_center_confirms_winner_and_preserves_exact_plan() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    let winner = capture([16, 15, 2], true)?;
    let mut source = Source::new(vec![
        capture([15, 15, 2], false)?,
        winner.clone(),
        winner.clone(),
    ])?;
    let mut work = work()?;
    let before = work.bytes;
    let found = search(&config, &mut source, &mut work)?;
    assert_eq!(found.selected, Some(winner.clone()));
    assert_eq!(
        source.reads.iter().map(|s| s.center()).collect::<Vec<_>>(),
        vec![[15, 15, 2], [16, 15, 2], [16, 15, 2]]
    );
    assert_eq!(source.other_calls, 0);
    assert_eq!(found.report["status"], "site_found");
    assert_eq!(
        found.report["rejected_center_counts"]["footprint_not_free"],
        1
    );
    assert_eq!(found.report["native_capture_reads"], 3);
    assert_eq!(found.report["game_mutation_dispatched"], false);
    assert_eq!(before - work.bytes, 4 * CONNECT_BYTES);
    for pair in source.allowances.windows(2) {
        assert_eq!(pair[0].0 - pair[1].0, CONNECT_BYTES);
        assert!(pair[1].1 <= pair[0].1);
    }
    let original = WorkshopPlan::new("discovered-site", winner.clone())?;
    assert_eq!(original.before().selection(), winner.selection());
    config.capture(original.before())?;
    Ok(())
}

#[test]
fn site_search_complete_negative_is_bounded_and_does_not_offer_a_plan() -> Result<()> {
    let mut value = configured();
    value["center_extent"] = json!([8, 8, 1]);
    let config = Config::parse(&value.to_string())?;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let mut source = Source::new(
        domain
            .centers()
            .map(|c| capture(c, false))
            .collect::<Result<Vec<_>>>()?,
    )?;
    let found = search(&config, &mut source, &mut work()?)?;
    assert!(found.selected.is_none());
    assert_eq!(found.report["complete_negative"], true);
    assert_eq!(found.report["centers_checked"], 64);
    assert_eq!(found.report["native_capture_reads"], 64);
    assert_eq!(source.reads.first().map(|s| s.center()), Some([15, 15, 2]));
    assert_eq!(source.reads.last().map(|s| s.center()), Some([22, 22, 2]));
    assert_eq!(source.other_calls, 0);
    Ok(())
}

#[test]
fn site_search_rejects_source_clock_allocator_sequence_and_manifest_drift() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    let blocked = capture([15, 15, 2], false)?;
    let next = capture([16, 15, 2], true)?;
    for (offset, bytes) in [
        (8, 8u64.to_be_bytes().to_vec()),
        (16, 1u64.to_be_bytes().to_vec()),
        (24, 12346u64.to_be_bytes().to_vec()),
        (32, 2u32.to_be_bytes().to_vec()),
        (36, 65u32.to_be_bytes().to_vec()),
        (48, 71u32.to_be_bytes().to_vec()),
        (52, 91u32.to_be_bytes().to_vec()),
        (56, 1u32.to_be_bytes().to_vec()),
    ] {
        let mut source = Source::new(vec![blocked.clone(), changed(&next, offset, &bytes)?])?;
        let mut work = work()?;
        assert!(
            search(&config, &mut source, &mut work).is_err(),
            "offset={offset}"
        );
        if offset == 24 {
            assert_eq!(work.context.anchor.tick.get(), 12346);
        }
        assert_eq!(source.other_calls, 0);
    }
    for manifest in [true, false] {
        let mut source = Source::new(vec![blocked.clone(), next.clone()])?;
        if manifest {
            source.change_manifest_at = Some(2);
        } else {
            source.change_summary_at = Some(2);
        }
        assert!(search(&config, &mut source, &mut work()?).is_err());
    }
    Ok(())
}

#[test]
fn site_search_refuses_changed_confirmation_and_never_advances_to_another_site() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    let first = capture([15, 15, 2], true)?;
    let mut source = Source::new(vec![
        first,
        capture([15, 15, 2], false)?,
        capture([16, 15, 2], true)?,
    ])?;
    assert!(search(&config, &mut source, &mut work()?).is_err());
    assert_eq!(source.reads.len(), 2);
    assert_eq!(source.captures.len(), 1);
    assert_eq!(source.other_calls, 0);
    Ok(())
}

#[test]
fn site_search_respects_protected_material_and_host_worker_scope() -> Result<()> {
    // x=14 protects only the first footprint; the second center is selectable.
    let mut value = configured();
    value["protected"] = json!([[14, 14, 2, 14, 16, 2]]);
    let config = Config::parse(&value.to_string())?;
    let winner = capture([16, 15, 2], true)?;
    let mut source = Source::new(vec![capture([15, 15, 2], true)?, winner.clone(), winner])?;
    let found = search(&config, &mut source, &mut work()?)?;
    assert_eq!(found.report["selected_center"], json!([16, 15, 2]));
    assert_eq!(
        found.report["rejected_center_counts"]["footprint_intersects_protected_region"],
        1
    );
    for (field, setting, blocker) in [
        (
            "protected",
            json!([[10, 11, 2, 10, 11, 2]]),
            "material_intersects_protected_region",
        ),
        (
            "scope",
            json!([10, 10, 2, 18, 18, 2]),
            "no_observed_eligible_carpenter_in_host_scope",
        ),
        (
            "scope",
            json!([14, 14, 2, 30, 30, 2]),
            "material_outside_host_scope",
        ),
    ] {
        let mut value = configured();
        value[field] = setting;
        let config = Config::parse(&value.to_string())?;
        let mut source = Source::new(vec![
            capture([15, 15, 2], true)?,
            capture([16, 15, 2], true)?,
        ])?;
        let result = search(&config, &mut source, &mut work()?)?;
        assert!(result.selected.is_none(), "{blocker}");
        assert_eq!(result.report["rejected_center_counts"][blocker], 2);
    }
    Ok(())
}

#[test]
fn site_search_requires_complete_budget_before_read_and_retains_source_floor() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    for case in 0..4 {
        let mut work = work()?;
        match case {
            0 => work.bytes = 4 * CONNECT_BYTES - 1,
            1 => work.context.budget.max_entities = 1,
            2 => work.start -= Duration::from_secs(61),
            _ => work.advance_authorization_tick(12346),
        }
        let mut source = Source::new(vec![capture([15, 15, 2], true)?])?;
        assert!(search(&config, &mut source, &mut work).is_err());
        assert_eq!(source.reads.len(), if case == 3 { 1 } else { 0 });
        if case == 3 {
            assert_eq!(work.context.anchor.tick.get(), 12346);
        }
        assert_eq!(source.other_calls, 0);
    }
    Ok(())
}

#[test]
fn site_search_native_pending_or_full_retention_is_not_a_build_offer() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    for summary in [
        WorkshopNativeSummary::new(true, 1)?,
        WorkshopNativeSummary::new(false, 64)?,
    ] {
        let mut source = Source::new(vec![
            capture([15, 15, 2], true)?,
            capture([16, 15, 2], true)?,
        ])?;
        source.summary = summary;
        let result = search(&config, &mut source, &mut work()?)?;
        assert!(result.selected.is_none());
        assert_eq!(
            result.report["rejected_center_counts"]["native_preparation_unavailable"],
            2
        );
        assert_eq!(source.other_calls, 0);
    }
    Ok(())
}

#[test]
fn site_search_joins_each_negative_candidate_and_confirmation_within_prepaid_read_budget()
-> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    // Any material/source refusal, including one on the second blocked site,
    // aborts the search instead of publishing a complete negative result.
    for fail_at in [Some(1), Some(2), Some(3), None] {
        let positive = fail_at != Some(2);
        let winner = capture([16, 15, 2], positive)?;
        let mut source = Source::new(vec![capture([15, 15, 2], false)?, winner.clone(), winner])?;
        let mut work = work()?;
        let before = work.bytes;
        let allowance = domain.allowance(&work)?;
        work.reserve(allowance)?;
        let mut joined = Vec::new();
        let result = scan(
            &config,
            domain,
            42,
            &mut source,
            &mut work,
            allowance - CONNECT_BYTES,
            &mut |capture, current| {
                assert_eq!(current.budget.max_bytes, 16 * 1024);
                joined.push(capture.selection().center());
                if fail_at == Some(joined.len()) {
                    return Err(error(
                        ErrorCode::StaleAnchor,
                        "joined donor material changed",
                    ));
                }
                Ok(())
            },
        );
        assert_eq!(before - work.bytes, 4 * CONNECT_BYTES);
        assert_eq!(source.other_calls, 0);
        assert_eq!(work.context.anchor.tick.get(), 12345);
        assert_eq!(joined.len(), fail_at.unwrap_or(3));
        assert_eq!(joined.len(), source.reads.len());
        if fail_at.is_some() {
            assert!(result.is_err());
        } else {
            assert_eq!(result?.report["native_capture_reads"], 3);
            assert_eq!(joined, vec![[15, 15, 2], [16, 15, 2], [16, 15, 2]]);
        }
    }
    Ok(())
}

fn pair_configured() -> Result<Value> {
    let mut value = configured();
    value["schema"] = json!(TREE_PAIR_SCHEMA);
    value
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("item_id");
    value["tree_material_source"] = json!({
        "directory":"/tmp/dfmcp-workshop-pair-tree-donor",
        "endpoint":"127.0.0.1:5001","generation":7,
        "root":[10,10,2],"scope":[0,0,0,63,63,7],"read_scope":[0,0,0,63,63,7],
        "acknowledged":{"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":4}
    });
    Ok(value)
}

fn pair_work() -> Result<Work> {
    let mut context = work()?.context;
    context.budget.max_bytes = 256 * 1024 * 1024;
    Work::new(&context, 4 * 1024 * 1024)
}

fn material_capture(item: u32, center: [u32; 3], eligible: bool) -> Result<WorkshopCapture> {
    changed(&capture(center, eligible)?, 78, &item.to_be_bytes())
}

fn unreachable_material(item: u32, center: [u32; 3]) -> Result<WorkshopCapture> {
    let mut raw = material_capture(item, center, true)?
        .canonical_bytes()
        .to_vec();
    // The visible item's reachable predicate precedes the fixture's one-byte
    // worker count and complete 23-byte worker record.
    let reachable = raw.len() - 25;
    raw[reachable] = 0;
    WorkshopCapture::decode(&raw)
}

fn unknown_capture(center: [u32; 3], case: usize) -> Result<WorkshopCapture> {
    let mut raw = capture(center, true)?.canonical_bytes().to_vec();
    match case {
        0 | 1 => {
            // Replace one visible footprint tile with missing/hidden evidence.
            raw.splice(94..111, [case as u8]);
        }
        2 | 3 => {
            let end = raw.len() - 24;
            raw.splice(247..end, [(case - 2) as u8]);
        }
        _ => {
            // A clipped census is canonical only with zero exported workers.
            raw[76] = 0;
            raw.truncate(raw.len() - 24);
            raw.push(0);
        }
    }
    WorkshopCapture::decode(&raw)
}

fn search_many(
    config: &Config,
    items: &[u32],
    source: &mut Source,
    work: &mut Work,
) -> Result<Outcome> {
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let allowance = domain.pair_allowance(items, work)?;
    let connect = work.reserve(allowance)?;
    connect.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
    scan_many(
        config,
        domain,
        items,
        source,
        work,
        allowance - CONNECT_BYTES,
        &mut |_, _| Ok(()),
    )
}

#[test]
fn joint_site_search_uses_later_log_at_first_center_and_confirms_exact_pair() -> Result<()> {
    let config = Config::parse(&pair_configured()?.to_string())?;
    assert!(config.has_joint_material_search());
    let winner = material_capture(43, [15, 15, 2], true)?;
    let mut source = Source::new(vec![
        unreachable_material(42, [15, 15, 2])?,
        winner.clone(),
        winner.clone(),
        material_capture(42, [16, 15, 2], true)?,
    ])?;
    let mut work = pair_work()?;
    let before = work.bytes;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let allowance = domain.pair_allowance(&[42, 43], &work)?;
    work.reserve(allowance)?;
    let mut joined = Vec::new();
    let found = scan_many(
        &config,
        domain,
        &[42, 43],
        &mut source,
        &mut work,
        allowance - CONNECT_BYTES,
        &mut |capture, current| {
            assert_eq!(current.budget.max_bytes, 16 * 1024);
            joined.push(capture.selection());
            Ok(())
        },
    )?;
    assert_eq!(found.anchor.selection().item_id(), 42);
    assert_eq!(found.selected, Some(winner.clone()));
    assert_eq!(
        source.reads,
        vec![
            WorkshopSelection::new(42, [15, 15, 2])?,
            WorkshopSelection::new(43, [15, 15, 2])?,
            WorkshopSelection::new(43, [15, 15, 2])?,
        ]
    );
    assert_eq!(joined, source.reads);
    assert_eq!(source.captures.len(), 1);
    assert_eq!(source.other_calls, 0);
    assert_eq!(before - work.bytes, 6 * CONNECT_BYTES);
    assert_eq!(
        found.report["schema"],
        "dfmcp.workshop-material-site-search/1"
    );
    assert_eq!(found.report["order"], "z_then_y_then_x_then_item_id");
    assert_eq!(found.report["ordered_item_ids"], json!([42, 43]));
    assert_eq!(found.report["total_materials"], 2);
    assert_eq!(found.report["total_pairs"], 4);
    assert_eq!(found.report["pairs_checked"], 2);
    assert_eq!(found.report["centers_checked"], 1);
    assert_eq!(found.report["native_capture_reads"], 3);
    assert_eq!(found.report["selected_item_id"], 43);
    assert_eq!(found.report["complete_pair_coverage"], false);
    assert_eq!(found.report["complete_negative"], false);
    assert_eq!(
        found.report["rejected_pair_counts"]["material_unavailable"],
        1
    );
    assert_eq!(found.report["game_mutation_dispatched"], false);
    for pair in source.allowances.windows(2) {
        assert_eq!(pair[0].0 - pair[1].0, CONNECT_BYTES);
        assert!(pair[1].1 <= pair[0].1);
    }
    let original = WorkshopPlan::new("joint-selected-log-43", winner.clone())?;
    config.capture(original.before())?;
    assert_eq!(original.before().selection(), winner.selection());
    Ok(())
}

#[test]
fn joint_site_search_covers_complete_128_pair_domain_without_truncation() -> Result<()> {
    let mut value = pair_configured()?;
    value["center_extent"] = json!([8, 8, 1]);
    let config = Config::parse(&value.to_string())?;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let expected = domain
        .centers()
        .flat_map(|center| [42, 43].map(|item| WorkshopSelection::new(item, center)))
        .collect::<Result<Vec<_>>>()?;
    let captures = expected
        .iter()
        .map(|selection| material_capture(selection.item_id(), selection.center(), false))
        .collect::<Result<Vec<_>>>()?;
    let mut source = Source::new(captures)?;
    let mut work = pair_work()?;
    let before = work.bytes;
    let found = search_many(&config, &[42, 43], &mut source, &mut work)?;
    assert!(found.selected.is_none());
    assert_eq!(source.reads, expected);
    assert_eq!(source.other_calls, 0);
    assert!(source.captures.is_empty());
    assert_eq!(before - work.bytes, 130 * CONNECT_BYTES);
    assert_eq!(found.report["total_centers"], 64);
    assert_eq!(found.report["centers_checked"], 64);
    assert_eq!(found.report["total_pairs"], 128);
    assert_eq!(found.report["pairs_checked"], 128);
    assert_eq!(found.report["native_capture_reads"], 128);
    assert_eq!(found.report["complete_pair_coverage"], true);
    assert_eq!(found.report["complete_negative"], true);
    assert_eq!(found.report["unknown_eligibility_pairs"], 0);
    assert_eq!(found.report["selected_item_id"], Value::Null);
    Ok(())
}

#[test]
fn site_search_unknown_readiness_never_becomes_complete_negative() -> Result<()> {
    for joint in [false, true] {
        let value = if joint {
            pair_configured()?
        } else {
            configured()
        };
        let config = Config::parse(&value.to_string())?;
        for case in 0..5 {
            let mut captures = vec![unknown_capture([15, 15, 2], case)?];
            if joint {
                captures.push(material_capture(43, [15, 15, 2], false)?);
            }
            captures.push(capture([16, 15, 2], false)?);
            if joint {
                captures.push(material_capture(43, [16, 15, 2], false)?);
            }
            let mut source = Source::new(captures)?;
            let found = if joint {
                search_many(&config, &[42, 43], &mut source, &mut pair_work()?)?
            } else {
                search(&config, &mut source, &mut work()?)?
            };
            assert!(found.selected.is_none(), "joint={joint} case={case}");
            assert_eq!(found.report["complete_pair_coverage"], true);
            assert_eq!(found.report["complete_negative"], false);
            assert_eq!(found.report["examined_eligibility_complete"], false);
            assert_eq!(found.report["unknown_eligibility_pairs"], 1);
            assert_eq!(
                found.report["incomplete_footprint_pairs"],
                u32::from(case < 2)
            );
            assert_eq!(
                found.report["unobserved_material_pairs"],
                u32::from((2..4).contains(&case))
            );
            assert_eq!(
                found.report["incomplete_worker_census_pairs"],
                u32::from(case == 4)
            );
            assert_eq!(source.reads.len(), if joint { 4 } else { 2 });
            assert_eq!(source.other_calls, 0);
        }
    }
    Ok(())
}

#[test]
fn joint_site_search_rejects_invalid_inventory_and_oversized_domain_before_contact() -> Result<()> {
    let config = Config::parse(&pair_configured()?.to_string())?;
    for items in [
        vec![],
        vec![43, 42],
        vec![42, 42],
        vec![u32::MAX],
        (0..65).collect::<Vec<_>>(),
    ] {
        let mut source = Source::new(vec![])?;
        let mut work = pair_work()?;
        let before = work.bytes;
        assert!(search_many(&config, &items, &mut source, &mut work).is_err());
        assert_eq!(work.bytes, before);
        assert!(source.reads.is_empty());
        assert_eq!(source.other_calls, 0);
        // The production entry point must also fail before reserving or opening
        // any Workshop connection, even outside an owned network runtime.
        assert!(
            config
                .discover_site_for_materials(
                    &items,
                    &mut work,
                    WorkshopMode::Control,
                    &mut |_, _| Ok(()),
                )
                .is_err()
        );
        assert_eq!(work.bytes, before);
    }
    let mut value = pair_configured()?;
    value["center_extent"] = json!([8, 8, 1]);
    let config = Config::parse(&value.to_string())?;
    let mut source = Source::new(vec![])?;
    let mut work = pair_work()?;
    let before = work.bytes;
    assert!(search_many(&config, &[41, 42, 43], &mut source, &mut work).is_err());
    assert_eq!(work.bytes, before);
    assert!(source.reads.is_empty());
    assert_eq!(source.other_calls, 0);
    assert!(
        config
            .discover_site_for_materials(
                &[41, 42, 43],
                &mut work,
                WorkshopMode::Control,
                &mut |_, _| Ok(()),
            )
            .is_err()
    );
    assert_eq!(work.bytes, before);
    Ok(())
}

#[test]
fn joint_site_search_requires_full_budget_current_authority_and_control_mode() -> Result<()> {
    let config = Config::parse(&pair_configured()?.to_string())?;
    for case in 0..5 {
        let mut work = pair_work()?;
        match case {
            0 => work.bytes = 6 * CONNECT_BYTES - 1,
            1 => work.context.budget.max_entities = 3,
            2 => work.start -= Duration::from_secs(61),
            3 => work.context.cancellation_requested = true,
            _ => {
                work.context.grants.clear();
            }
        }
        let mut source = Source::new(vec![])?;
        assert!(search_many(&config, &[42, 43], &mut source, &mut work).is_err());
        assert!(source.reads.is_empty());
        assert_eq!(source.other_calls, 0);
    }
    for mode in [WorkshopMode::Recover, WorkshopMode::Offline] {
        let mut work = pair_work()?;
        let before = work.bytes;
        assert!(
            config
                .discover_site_for_materials(&[42, 43], &mut work, mode, &mut |_, _| Ok(()),)
                .is_err()
        );
        assert_eq!(work.bytes, before);
    }
    let mut recovery = config.clone();
    recovery.input.initialize = false;
    let mut work = pair_work()?;
    let before = work.bytes;
    assert!(
        recovery
            .discover_site_for_materials(
                &[42, 43],
                &mut work,
                WorkshopMode::Control,
                &mut |_, _| Ok(()),
            )
            .is_err()
    );
    assert_eq!(work.bytes, before);
    let legacy = Config::parse(&configured().to_string())?;
    assert!(
        legacy
            .discover_site_for_materials(
                &[42, 43],
                &mut work,
                WorkshopMode::Control,
                &mut |_, _| Ok(()),
            )
            .is_err()
    );
    assert_eq!(work.bytes, before);
    Ok(())
}

#[test]
fn joint_site_search_refuses_drift_without_trying_replacement_material_or_center() -> Result<()> {
    let config = Config::parse(&pair_configured()?.to_string())?;
    let winner = material_capture(43, [15, 15, 2], true)?;
    for confirmation in [false, true] {
        let drifted = if confirmation {
            unreachable_material(43, [15, 15, 2])?
        } else {
            changed(&winner, 24, &12346u64.to_be_bytes())?
        };
        let mut captures = vec![unreachable_material(42, [15, 15, 2])?];
        if confirmation {
            captures.push(winner.clone());
        }
        captures.push(drifted);
        captures.push(material_capture(42, [16, 15, 2], true)?);
        let mut source = Source::new(captures)?;
        let mut work = pair_work()?;
        assert!(search_many(&config, &[42, 43], &mut source, &mut work).is_err());
        assert_eq!(source.reads.len(), if confirmation { 3 } else { 2 });
        assert_eq!(source.captures.len(), 1);
        assert_eq!(source.other_calls, 0);
        assert_eq!(
            work.context.anchor.tick.get(),
            if confirmation { 12345 } else { 12346 }
        );
    }
    Ok(())
}

#[test]
fn joint_policy_explicit_material_search_never_expands_to_another_log() -> Result<()> {
    let config = Config::parse(&pair_configured()?.to_string())?;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let mut source = Source::new(vec![
        unreachable_material(42, [15, 15, 2])?,
        unreachable_material(42, [16, 15, 2])?,
    ])?;
    let mut work = pair_work()?;
    let allowance = domain.allowance(&work)?;
    work.reserve(allowance)?;
    let found = scan(
        &config,
        domain,
        42,
        &mut source,
        &mut work,
        allowance - CONNECT_BYTES,
        &mut |_, _| Ok(()),
    )?;
    assert!(found.selected.is_none());
    assert_eq!(found.report["ordered_item_ids"], json!([42]));
    assert_eq!(found.report["total_pairs"], 2);
    assert_eq!(found.report["complete_negative"], true);
    assert!(
        source
            .reads
            .iter()
            .all(|selection| selection.item_id() == 42)
    );
    assert_eq!(source.other_calls, 0);
    Ok(())
}

#[test]
fn site_search_reauthorizes_at_decoded_tick_before_join_or_confirmation() -> Result<()> {
    for joint in [false, true] {
        let config = Config::parse(
            &(if joint {
                pair_configured()?
            } else {
                configured()
            })
            .to_string(),
        )?;
        let mut work = pair_work()?;
        for grant in &mut work.context.grants {
            grant.expires_at_tick = Some(GameTick(12344));
        }
        let winner = capture([15, 15, 2], true)?;
        let mut source = Source::new(vec![winner.clone(), winner])?;
        let result = if joint {
            search_many(&config, &[42, 43], &mut source, &mut work)
        } else {
            search(&config, &mut source, &mut work)
        };
        assert!(result.is_err());
        assert_eq!(source.reads.len(), 1);
        assert_eq!(source.captures.len(), 1);
        assert_eq!(source.other_calls, 0);
        assert_eq!(work.context.anchor.tick.get(), 12345);
    }
    Ok(())
}
