//! Request-owned lexical evaluation and complete-turn prefix publication.
//! Current authority remains separate from the immutable selected source.

use std::time::{Duration, Instant};

use dfmcp_core::{Capability, DfmcpError, ErrorCode, OperationContext, Result, RiskTier};
use dfmcp_world::WorldSnapshot;
use dfmcp_world::search::{SearchCorpus, evaluate_snapshot_search};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::lab_world::{LexicalCorpus, MAX_QUERY_JSON_BYTES, search_page_json};

const MAX_SEARCH_WORK: u64 = 4_000_000;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Search,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    mode: Mode,
    text: String,
    corpus: Option<LexicalCorpus>,
    limit: Option<usize>,
    continuation: Option<String>,
    pub(super) at: Option<String>,
}

fn invalid(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn exhausted(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}

pub(super) fn parse(raw: &str) -> Result<Option<Request>> {
    if !raw.trim_start().starts_with('{') {
        return Ok(None);
    }
    // Other laboratory wrappers can be larger than the legacy search grammar,
    // but no selector may require an unbounded JSON walk before dispatch.
    if raw.len() > 65_536 {
        return Err(exhausted("query exceeds its request byte bound"));
    }
    #[derive(Deserialize)]
    struct Selector {
        mode: Option<String>,
    }
    let selector: Selector = serde_json::from_str(raw)
        .map_err(|error| invalid(format!("query requires one unambiguous mode: {error}")))?;
    if selector.mode.as_deref() != Some("search") {
        return Ok(None);
    }
    if raw.len() > MAX_QUERY_JSON_BYTES {
        return Err(exhausted("lexical query exceeds its request byte bound"));
    }
    // Decode the original bytes: duplicate source, corpus, text or cursor
    // selectors must not disappear through an intermediate JSON Value.
    let request: Request = serde_json::from_str(raw)
        .map_err(|error| invalid(format!("invalid laboratory lexical query: {error}")))?;
    let Mode::Search = request.mode;
    if request.text.trim().is_empty()
        || request.text.len() > 128
        || !(1..=100).contains(&request.limit.unwrap_or(10))
    {
        return Err(invalid(
            "search needs non-empty text of at most 128 bytes and a limit of 1..=100",
        ));
    }
    if let Some(hash) = &request.at
        && (hash.len() != 64
            || !hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    {
        return Err(invalid("at must be a 64-digit lowercase state hash"));
    }
    Ok(Some(request))
}

pub(super) fn orientation(snapshot: &WorldSnapshot, current: &OperationContext) -> Value {
    json!({"ok":true, "mode":"search", "session_id":current.session_id.to_string(),
        "anchor":super::anchor_json(&snapshot.anchor()), "game_tick":snapshot.tick.0,
        "current_anchor":super::anchor_json(&current.anchor),
        "historical":snapshot.anchor() != current.anchor})
}

fn check(current: &OperationContext, started: Instant) -> Result<()> {
    if current.cancellation_requested {
        return Err(DfmcpError::new(
            ErrorCode::CancellationRequested,
            "lexical query was cancelled",
        ));
    }
    if started.elapsed() >= Duration::from_millis(current.budget.max_wall_millis) {
        return Err(exhausted(
            "lexical query exceeded its original wall-time allowance",
        ));
    }
    Ok(())
}

pub(super) fn execute_projected(
    snapshot: &WorldSnapshot,
    current: &OperationContext,
    request: &Request,
    started: Instant,
    fits: &dyn Fn(&Value) -> Result<bool>,
) -> Result<Value> {
    current.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    check(current, started)?;
    let mut source_context = current.clone();
    let spent = started.elapsed().as_nanos().div_ceil(1_000_000);
    source_context.budget.max_wall_millis = current
        .budget
        .max_wall_millis
        .checked_sub(u64::try_from(spent).unwrap_or(u64::MAX))
        .filter(|remaining| *remaining > 0)
        .ok_or_else(|| exhausted("lexical source admission exhausted its wall allowance"))?;
    let source_work = super::query_budget::admit_sources(&[snapshot], &source_context)?;
    check(current, started)?;
    let limit = request.limit.unwrap_or(10);
    let corpus = request
        .corpus
        .as_ref()
        .map_or(SearchCorpus::All, LexicalCorpus::selection);
    let mut work = 0_u64;
    let evaluated = evaluate_snapshot_search(
        snapshot,
        current.session_id,
        &request.text,
        limit,
        request.continuation.as_deref(),
        corpus,
        &mut || {
            work = work.saturating_add(1);
            if work > MAX_SEARCH_WORK {
                return Err(exhausted(
                    "lexical query exceeded its indexing and ranking work allowance",
                ));
            }
            check(current, started)
        },
    )?;
    // Try complete prefixes from largest to smallest. The terminal page is
    // checked first because dropping its cursor can make it smaller than a
    // nonterminal prefix. No candidate changes the evaluation or source.
    for width in (1..=evaluated.len().max(1)).rev() {
        check(current, started)?;
        let page = evaluated.page(width)?;
        let mut result = search_page_json(
            snapshot,
            &request.text,
            limit,
            request.corpus.as_ref(),
            &page,
        );
        let orientation = orientation(snapshot, current);
        for (key, value) in orientation.as_object().into_iter().flatten() {
            result[key] = value.clone();
        }
        result["source_work"] = source_work.clone();
        let wrapped = super::query_budget::response_payload(Ok(result.clone()), current, false);
        if fits(&wrapped)? {
            current.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
            check(current, started)?;
            return Ok(result);
        }
    }
    Err(exhausted(
        "the first lexical hit and complete Agent Turn do not fit the response allowance",
    ))
}

#[cfg(test)]
#[path = "lab_lexical_query_tests.rs"]
mod tests;
