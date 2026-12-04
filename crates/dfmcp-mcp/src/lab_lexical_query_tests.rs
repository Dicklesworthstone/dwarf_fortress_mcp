use super::*;

use std::cell::Cell;
use std::collections::BTreeMap;

use dfmcp_core::{
    CapabilityGrant, CapabilityScope, EntityId, FortressId, GameTick, ObservationCursor, RequestId,
    SessionId, WorkBudget,
};
use dfmcp_world::{EntityKind, EntityRecord, WorldGraph};

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

fn fixture(count: u64) -> (WorldSnapshot, OperationContext) {
    let graph = WorldGraph {
        entities: (1..=count)
            .map(|id| {
                let id = EntityId::new(id);
                (
                    id,
                    EntityRecord {
                        id,
                        generation: 1,
                        revision: 1,
                        kind: EntityKind::Unit,
                        label: format!("Needle citizen {id}"),
                        fields: BTreeMap::new(),
                    },
                )
            })
            .collect(),
        ..WorldGraph::default()
    };
    let snapshot = WorldSnapshot::new(
        FortressId::new(1),
        GameTick(10),
        ObservationCursor::ORIGIN,
        true,
        graph,
    );
    let context = OperationContext {
        session_id: SessionId::new(71),
        request_id: RequestId::new(1),
        anchor: snapshot.anchor(),
        budget: WorkBudget {
            max_wall_millis: 60_000,
            max_entities: 512,
            max_bytes: 2 * 1024 * 1024,
            max_output_tokens: 8192,
            ..WorkBudget::default()
        },
        grants: vec![CapabilityGrant {
            capability: Capability::Query,
            max_risk: RiskTier::ReadOnly,
            scope: CapabilityScope {
                fortress_id: Some(snapshot.fortress_id),
                ..CapabilityScope::default()
            },
            expires_at_tick: None,
            remaining_uses: None,
        }],
        cancellation_requested: false,
    };
    (snapshot, context)
}

fn request(limit: usize) -> Result<Request> {
    parse(&json!({"mode":"search","text":"needle","limit":limit}).to_string())?
        .ok_or_else(|| invalid("test request missing"))
}

#[test]
fn fitted_prefixes_reconstruct_exact_ranking_at_a_retained_source() -> TestResult {
    let (snapshot, mut current) = fixture(8);
    let original = snapshot.canonical_bytes();
    current.anchor.tick = GameTick(20);
    let mut selected = request(8)?;
    let mut ids = Vec::new();
    let mut pages = 0;
    loop {
        let result = execute_projected(
            &snapshot,
            &current,
            &selected,
            Instant::now(),
            &|candidate| {
                assert_eq!(
                    candidate["query_budget"]["max_output_tokens"],
                    current.budget.max_output_tokens
                );
                assert_eq!(
                    candidate["current_anchor"],
                    super::super::anchor_json(&current.anchor)
                );
                Ok(candidate["returned"].as_u64().is_some_and(|rows| rows <= 2))
            },
        )?;
        assert_eq!(result["historical"], true);
        assert_eq!(
            result["anchor"],
            super::super::anchor_json(&snapshot.anchor())
        );
        assert_eq!(result["matched"], 8);
        assert_eq!(result["returned"], 2);
        assert_eq!(result["source_work"]["canonical_bytes"], original.len());
        ids.extend(
            result["hits"]
                .as_array()
                .ok_or("hits missing")?
                .iter()
                .map(|hit| hit["entity_id"].clone()),
        );
        pages += 1;
        assert!(pages <= 4, "every published page must progress");
        if result["continuation"].is_null() {
            break;
        }
        selected = parse(&result["continuation"].to_string())?.ok_or("continuation missing")?;
        assert_eq!(
            selected.at.as_deref(),
            Some(snapshot.state_hash.to_hex().as_str())
        );
    }
    assert_eq!(
        ids,
        (1..=8).map(|id| json!(id.to_string())).collect::<Vec<_>>()
    );
    assert_eq!(snapshot.canonical_bytes(), original);
    Ok(())
}

#[test]
fn complete_terminal_and_empty_packets_are_checked_without_a_zero_progress_cursor() -> TestResult {
    let (snapshot, current) = fixture(8);
    let result = execute_projected(
        &snapshot,
        &current,
        &request(8)?,
        Instant::now(),
        &|candidate| Ok(candidate["continuation"].is_null()),
    )?;
    assert_eq!(result["returned"], 8);
    assert!(result["continuation"].is_null());
    let (empty, context) = fixture(0);
    let checks = Cell::new(0);
    let result = execute_projected(
        &empty,
        &context,
        &request(8)?,
        Instant::now(),
        &|candidate| {
            checks.set(checks.get() + 1);
            assert_eq!(candidate["returned"], 0);
            assert!(candidate["continuation"].is_null());
            Ok(true)
        },
    )?;
    assert_eq!(result["hits"], json!([]));
    assert_eq!(checks.get(), 1);
    assert_eq!(
        execute_projected(&empty, &context, &request(8)?, Instant::now(), &|_| Ok(
            false
        ))
        .expect_err("empty envelope still bounded")
        .code,
        ErrorCode::BudgetExceeded
    );
    Ok(())
}

#[test]
fn authority_cancellation_deadline_and_complete_source_precede_output_fitting() -> TestResult {
    let (snapshot, current) = fixture(8);
    for case in 0..5 {
        let mut context = current.clone();
        let mut started = Instant::now();
        let expected = match case {
            0 => {
                context.cancellation_requested = true;
                ErrorCode::CancellationRequested
            }
            1 => {
                context.grants.clear();
                ErrorCode::CapabilityDenied
            }
            2 => {
                context.anchor.tick = GameTick(20);
                context.grants[0].expires_at_tick = Some(GameTick(15));
                ErrorCode::CapabilityDenied
            }
            3 => {
                context.budget.max_entities = 7;
                ErrorCode::BudgetExceeded
            }
            _ => {
                context.budget.max_wall_millis = 1;
                started -= Duration::from_millis(2);
                ErrorCode::BudgetExceeded
            }
        };
        let calls = Cell::new(0);
        let error = execute_projected(&snapshot, &context, &request(1)?, started, &|_| {
            calls.set(calls.get() + 1);
            Ok(true)
        })
        .expect_err("refusal precedes projection");
        assert_eq!(error.code, expected, "case {case}");
        assert_eq!(calls.get(), 0, "case {case}");
    }
    Ok(())
}

#[test]
fn publisher_errors_do_not_retry_smaller_pages_or_publish_partial_results() -> TestResult {
    let (snapshot, current) = fixture(8);
    let calls = Cell::new(0);
    let error = execute_projected(&snapshot, &current, &request(8)?, Instant::now(), &|_| {
        calls.set(calls.get() + 1);
        Err(exhausted("publisher refused"))
    })
    .expect_err("publisher failure is not a size hint");
    assert_eq!(error.message, "publisher refused");
    assert_eq!(calls.get(), 1);
    let error = execute_projected(&snapshot, &current, &request(8)?, Instant::now(), &|_| {
        Ok(false)
    })
    .expect_err("first row cannot fit");
    assert_eq!(error.code, ErrorCode::BudgetExceeded);
    Ok(())
}

#[test]
fn original_search_json_rejects_ambiguous_or_unbounded_selectors() -> TestResult {
    for raw in [
        r#"{"mode":"search","text":"needle","text":"other"}"#,
        r#"{"mode":"search","text":"needle","limit":1,"limit":2}"#,
        r#"{"mode":"search","text":"needle","unknown":true}"#,
        r#"{"mode":"search","text":"needle","limit":0}"#,
        r#"{"mode":"search","text":"needle","at":"bad"}"#,
    ] {
        assert!(parse(raw).is_err(), "{raw}");
    }
    assert!(parse("summary")?.is_none());
    assert!(parse(r#"{"mode":"entities"}"#)?.is_none());
    assert!(parse(r#"{"schema":"dfmcp.query/1","query":{"kind":"entities"}}"#)?.is_none());
    assert!(parse(r#"{"mode":"structured","request":{"schema":"dfmcp.query/1","query":{"kind":"entities"}}}"#)?.is_none());
    assert!(
        parse(&format!(
            "{{\"mode\":\"search\",\"text\":\"{}\"}}",
            "x".repeat(65_537)
        ))
        .is_err()
    );
    Ok(())
}
