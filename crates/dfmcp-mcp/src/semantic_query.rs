//! Typed query dispatch over the exact session-owned canonical projection.
//! Stateful foreground reads publish only after the complete Agent Turn fits.

#[path = "semantic_query_core.rs"]
mod core_query;
#[path = "dependency_schedule_query.rs"]
pub(super) mod dependency_schedule_query;
#[path = "dominance_query.rs"]
pub(super) mod dominance_query;
#[path = "event_query.rs"]
mod event_query;
#[cfg(test)]
#[path = "query_history_tests.rs"]
mod history_tests;
#[path = "max_flow_query.rs"]
pub(super) mod max_flow_query;
#[path = "min_cost_flow_query.rs"]
pub(super) mod min_cost_flow_query;
#[path = "operational_query.rs"]
mod operational_query;
#[path = "query_history.rs"]
mod query_history;
#[path = "query_watch.rs"]
mod query_watch;
#[path = "ranked_entity_query.rs"]
mod ranked_entity_query;
#[path = "related_entity_query.rs"]
mod related_entity_query;
#[path = "spatial_furniture_allocation.rs"]
mod room_delivery;
#[path = "spatial_entity_query.rs"]
mod spatial_entity_query;
#[path = "weighted_route_query.rs"]
pub(super) mod weighted_route_query;

use dfmcp_core::{
    Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier, StateAnchor,
};
use dfmcp_world::WorldSnapshot;
use serde_json::{Value, json};

/// Keep anchor serialization independent of the server embedding this module.
pub(crate) fn anchor_json(anchor: StateAnchor) -> Value {
    core_query::anchor_json(anchor)
}

/// Evaluate the unchanged complete room's delivery handoff against this exact
/// source. The enclosing room coordinator owns the shared deadline and reserves
/// its response independently of the original source-admission allowance.
#[allow(clippy::too_many_arguments)]
pub(super) fn room_delivery_with_check<S>(
    state: &S,
    context: &OperationContext,
    room_request: &str,
    maximum_work: u64,
    max_route_steps: u32,
    maximum_output_bytes: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Value>
where
    S: dfmcp_adapter::live_spatial::SpatialStateView
        + dfmcp_adapter::operations_analysis::OperationsStateView
        + ?Sized,
{
    room_delivery::room_delivery_with_check(
        state,
        context,
        room_request,
        maximum_work,
        max_route_steps,
        maximum_output_bytes,
        check,
    )
}

/// Pure native predicate inspection for hosts that own their source and work
/// publication. This narrow entry point cannot register or sample a watch,
/// acquire a baseline, publish custody, or select laboratory evidence policy.
pub(crate) fn evaluate_native_inspection(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
) -> Result<Value> {
    match input["query"]["kind"].as_str() {
        Some("item_quantity") => query_watch::quantity_query(snapshot, context, input),
        Some("condition_evaluation") => query_watch::condition_query(snapshot, context, input),
        _ => Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "native predicate inspection requires item_quantity or condition_evaluation",
        )),
    }
}

/// Bound untrusted retained-read input before cloning or deserializing it.
pub(super) fn validate_retained_input(input: &Value) -> Result<()> {
    core_query::validate_input(input)
}

/// Reuse the entity-query grammar before an archive owner replays any source.
pub(super) fn validate_entities_selection(selection: &Value) -> Result<()> {
    core_query::validate_entities_selection(selection)
}

/// Laboratory ownership chooses the evidence policy, never a caller argument.
/// Publication accepts the complete candidate before any watch state changes.
pub(super) fn execute_laboratory_watch_with_publisher<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::laboratory::execute(snapshot, context, input, publish)
}

/// Pure metadata for a native observation candidate. No watch sampling,
/// baseline acquisition, journal publication or retained-state change occurs.
pub(super) fn retained_native_query_work(context: &OperationContext) -> Result<Value> {
    let watches = query_watch::retained_native_work(context)?;
    let baselines = query_history::retained_work(context)?;
    Ok(json!({"watches": watches, "baselines": baselines}))
}

/// Stateless preflight uses exactly the laboratory watch predicate evaluator.
pub(super) fn evaluate_laboratory_condition(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
) -> Result<Value> {
    query_watch::laboratory::condition_query(snapshot, context, input)
}

/// Bounded metadata only; neither method scans or samples the source world.
pub(super) fn laboratory_watch_work(context: &OperationContext) -> Result<Value> {
    query_watch::laboratory::retained_work(context)
}

pub(super) fn laboratory_watch_record(context: &OperationContext, handle: &str) -> Result<Value> {
    query_watch::laboratory::selected_record(context, handle)
}

pub(super) fn laboratory_watch_records(
    context: &OperationContext,
    handles: &[String],
) -> Result<Vec<Value>> {
    query_watch::laboratory::selected_records(context, handles)
}

pub(super) fn execute_laboratory_watch_set_with_publisher<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    handles: &[String],
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::laboratory::execute_detailed_batch(snapshot, context, handles, publish)
}

pub(super) fn laboratory_baseline_work(context: &OperationContext) -> Result<Value> {
    query_history::retained_work(context)
}

pub(crate) fn extend_watch_count_schema(schema: Value) -> Result<Value> {
    min_cost_flow_query::extend_schema(max_flow_query::extend_schema(
        weighted_route_query::extend_schema(dependency_schedule_query::extend_schema(
            dominance_query::extend_schema(query_watch::extend_count_schema(schema)?)?,
        )?)?,
    )?)
}

/// Ownership of a durable watch registry belongs to the enclosing session.
/// Dropping it releases only process-local ownership, never durable intent.
pub(crate) type WatchJournalGuard = query_watch::WatchJournalGuard;

/// Request-owned sampled replay; this type has no retained watch-store ownership.
pub(crate) type HistoricalWatchReplay = query_watch::HistoricalWatchReplay;

/// The laboratory owner resolves every retained version and admits the complete
/// interval before constructing this request-local monitor. Client input never
/// chooses its evidence policy, and no retained watch handle is created.
pub(super) fn laboratory_condition_replay(
    definition: &Value,
    first: StateAnchor,
    records: u64,
    binding: Digest32,
    context: &OperationContext,
) -> Result<HistoricalWatchReplay> {
    HistoricalWatchReplay::laboratory(definition, first, records, binding, context)
}

/// The runtime must exclusively own the resolved session across this call.
/// This release-only path returns no world facts, does not evaluate predicates,
/// and never changes journal bytes. Render failure leaves both registries intact.
pub(crate) fn release_session_resources<F>(
    session: dfmcp_core::SessionId,
    discard_process_local: bool,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_history::release_session(session, discard_process_local, publish)
}

/// Install all missing definitions together. Existing keys replay unchanged;
/// this never observes the game or independently publishes a partial set.
pub(crate) fn register_watch_set<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::batch::registration::execute(snapshot, context, input, publish)
}

/// Private, single-use preparation: selections cannot be replaced by an MCP
/// handle after a runtime has acquired the one optional observation.
pub(crate) type PreparedWatchBatch = query_watch::batch::Prepared;
pub(crate) fn prepare_watch_batch<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    preview: F,
) -> Result<PreparedWatchBatch>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::batch::prepare(snapshot, context, input, preview)
}
pub(crate) fn complete_watch_batch<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    prepared: PreparedWatchBatch,
    observation_acquired: bool,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::batch::complete(snapshot, context, prepared, observation_acquired, publish)
}

/// The spatial/1.8 caller supplies exact verified archive anchors after syncing
/// its fresh bootstrap capture. No MCP argument can select a journal or profile.
pub(crate) fn attach_watch_journal<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    path: &std::path::Path,
    archive: Digest32,
    observations: &[StateAnchor],
    value: Value,
    publish: F,
) -> Result<(String, WatchJournalGuard)>
where
    F: FnOnce(Value) -> Result<String>,
{
    query_watch::attach_journal(
        snapshot,
        context,
        path,
        archive,
        observations,
        value,
        publish,
    )
}

/// The caller verifies archive custody and exact record identities. Historical
/// anchors do not replace current authority, and this never creates local work.
pub(super) fn compare_endpoints(
    before: &WorldSnapshot,
    after: &WorldSnapshot,
    context: &OperationContext,
    selection: &Value,
    binding: Digest32,
    limit: Option<u32>,
    continuation: Option<&str>,
) -> Result<Value> {
    query_history::compare_endpoints(
        before,
        after,
        context,
        selection,
        binding,
        limit,
        continuation,
    )
}

/// Preserve the negotiated source allowance while reserving the caller's
/// enclosing response separately from the selected endpoint comparison.
#[allow(clippy::too_many_arguments)]
pub(super) fn compare_endpoints_with_output_budget(
    before: &WorldSnapshot,
    after: &WorldSnapshot,
    context: &OperationContext,
    selection: &Value,
    binding: Digest32,
    limit: Option<u32>,
    continuation: Option<&str>,
    output_bytes: u64,
) -> Result<Value> {
    query_history::compare_endpoints_with_output_budget(
        before,
        after,
        context,
        selection,
        binding,
        limit,
        continuation,
        output_bytes,
    )
}

pub fn execute(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
) -> Result<Value> {
    match input
        .get("query")
        .and_then(|query| query.get("kind"))
        .and_then(Value::as_str)
    {
        Some("aggregate" | "search") => operational_query::execute(snapshot, context, input),
        Some("events") => event_query::execute(snapshot, context, input),
        Some("spatial_entities") => spatial_entity_query::execute(snapshot, context, input),
        Some("related_entities") => related_entity_query::execute(snapshot, context, input),
        Some("ranked_entities") => ranked_entity_query::execute(snapshot, context, input),
        Some("item_quantity" | "condition_evaluation") => {
            evaluate_native_inspection(snapshot, context, input)
        }
        Some("dominators") => dominance_query::execute(snapshot, context, input),
        Some("schedule") => dependency_schedule_query::execute(snapshot, context, input),
        Some("weighted_routes") => weighted_route_query::execute(snapshot, context, input),
        Some("max_flow") => max_flow_query::execute(snapshot, context, input),
        Some("min_cost_flow") => min_cost_flow_query::execute(snapshot, context, input),
        _ => core_query::execute(snapshot, context, input),
    }
}

/// The enclosing runtime owns and verifies the retained snapshot and keeps its
/// current session context unchanged. No retained record can revive grants,
/// extend the request deadline, create local work, or acquire native data.
/// Source allowance and rendered output reservation are independent.
pub(super) fn execute_retained_with_output_budget(
    snapshot: &WorldSnapshot,
    current: &OperationContext,
    input: &Value,
    output_bytes: u64,
    started: std::time::Instant,
) -> Result<Value> {
    match input
        .get("query")
        .and_then(|query| query.get("kind"))
        .and_then(Value::as_str)
    {
        Some("aggregate" | "search") => operational_query::execute_retained_with_output_budget(
            snapshot,
            current,
            input,
            output_bytes,
            started,
        ),
        Some("entities" | "inspect" | "traverse" | "dependencies") => {
            core_query::execute_retained_with_output_budget(
                snapshot,
                current,
                input,
                output_bytes,
                started,
            )
        }
        _ => Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "retained queries accept only stateless entities, inspect, traverse, dependencies, aggregate or search",
        )),
    }
}

pub(super) fn execute_events_with_page_budget(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    max_output_bytes: u64,
    fits: &dyn Fn(&Value) -> Result<bool>,
    started: std::time::Instant,
) -> Result<Value> {
    event_query::execute_with_page_budget_started(
        snapshot,
        context,
        input,
        max_output_bytes,
        fits,
        started,
    )
}

/// Validate an await handle and its pre-refresh anchor without sampling a watch.
/// The bounded metadata query retains the same session/authority checks as polling.
pub fn prepare_await(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
) -> Result<bool> {
    let invalid = || {
        DfmcpError::new(
            ErrorCode::InvalidRequest,
            "invalid await_watch envelope or handle",
        )
    };
    let object = input.as_object().ok_or_else(invalid)?;
    if object.len() > 3
        || object
            .keys()
            .any(|key| !matches!(key.as_str(), "schema" | "expected_anchor" | "query"))
        || input["schema"] != "dfmcp.query/1"
    {
        return Err(invalid());
    }
    let request = input["query"].as_object().ok_or_else(invalid)?;
    if request.len() != 2 || input["query"]["kind"] != "await_watch" {
        return Err(invalid());
    }
    let handle = input["query"]["watch"].as_str().ok_or_else(invalid)?;
    let hash = handle.strip_prefix("watch:").ok_or_else(invalid)?;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid());
    }
    if input
        .get("expected_anchor")
        .filter(|value| !value.is_null())
        .is_some_and(|value| value != &core_query::anchor_json(context.anchor))
    {
        return Err(DfmcpError::new(
            ErrorCode::StaleAnchor,
            "await_watch expected_anchor differs from the pre-refresh anchor",
        ));
    }
    let mut needs_observation = false;
    query_watch::execute(
        snapshot,
        context,
        &json!({"schema":"dfmcp.query/1","query":{"kind":"watches"}}),
        |metadata| {
            let record = metadata["records"]
                .as_array()
                .and_then(|records| {
                    records
                        .iter()
                        .find(|record| record["watch"].as_str() == Some(handle))
                })
                .ok_or_else(invalid)?;
            needs_observation = !record["terminal"].as_bool().ok_or_else(invalid)?;
            Ok(String::new())
        },
    )?;
    Ok(needs_observation)
}

/// Reserve active-work bytes before allowing a stateless result to fill the page.
pub fn result_context(context: &OperationContext) -> Result<OperationContext> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    let mut reserved = 0u64;
    query_watch::with_active_work(context, json!({}), |metadata| {
        reserved = u64::try_from(metadata.to_string().len())
            .map_err(|_| {
                DfmcpError::new(
                    ErrorCode::BudgetExceeded,
                    "watch projection byte count cannot be represented",
                )
            })?
            .saturating_add(32);
        Ok(String::new())
    })?;
    let mut narrowed = context.clone();
    narrowed.budget.max_bytes = context
        .budget
        .max_bytes
        .min(u64::from(context.budget.max_output_tokens).saturating_mul(4))
        .checked_sub(reserved)
        .filter(|bytes| *bytes > 0)
        .ok_or_else(|| {
            DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "active watches leave no room for query results",
            )
        })?;
    Ok(narrowed)
}

pub fn publish_with_active_work<F>(
    context: &OperationContext,
    value: Value,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    query_watch::with_active_work(context, value, publish)
}

/// The laboratory owner reserves the complete Agent Turn and retained work
/// separately, then narrows only the output-token allowance. Preserve source
/// byte and record budgets during the baseline engine's complete acquisition.
/// This entry point shares the existing baseline store and publication commit
/// boundary; it accepts only the four foreground baseline lifecycle operations.
pub(super) fn execute_laboratory_baseline_with_publisher<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    match input
        .get("query")
        .and_then(|query| query.get("kind"))
        .and_then(Value::as_str)
    {
        Some("capture" | "changes" | "baselines" | "release_baseline") => {
            query_history::execute(snapshot, context, input, publish)
        }
        _ => Err(DfmcpError::new(
            ErrorCode::InvalidRequest,
            "laboratory baseline publication requires a foreground baseline lifecycle query",
        )),
    }
}

/// No watch/baseline mutation is visible before the full response is accepted.
#[cfg(test)]
pub fn execute_with_publisher<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    execute_with_publisher_budget(snapshot, context, input, context.budget.max_bytes, publish)
}

/// The enclosing live runtime reserves its complete Agent Turn in output_bytes.
/// Keep the original source allowance for stateless source-admitting executors;
/// presentation reservations cannot redefine how much world they may inspect.
/// Stateful lifecycle operations retain their existing atomic output context.
pub fn execute_with_publisher_budget<F>(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    input: &Value,
    output_bytes: u64,
    publish: F,
) -> Result<String>
where
    F: FnOnce(Value) -> Result<String>,
{
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    if output_bytes == 0 {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "query presentation leaves no output byte allowance",
        ));
    }
    let mut output_context = context.clone();
    output_context.budget.max_bytes = context.budget.max_bytes.min(output_bytes);
    match input
        .get("query")
        .and_then(|query| query.get("kind"))
        .and_then(Value::as_str)
    {
        Some("watch" | "poll_watch" | "watches" | "cancel_watch" | "release_watch") => {
            query_watch::execute(snapshot, &output_context, input, publish)
        }
        Some(
            kind @ ("entities" | "inspect" | "traverse" | "dependencies" | "spatial_entities"
            | "related_entities" | "ranked_entities"),
        ) => {
            let narrowed = result_context(&output_context)?;
            let execute_page = match kind {
                "entities" | "inspect" | "traverse" | "dependencies" => {
                    core_query::execute_with_output_budget
                }
                "spatial_entities" => spatial_entity_query::execute_with_output_budget,
                "related_entities" => related_entity_query::execute_with_output_budget,
                _ => ranked_entity_query::execute_with_output_budget,
            };
            let value = execute_page(snapshot, context, input, narrowed.budget.max_bytes)?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("aggregate" | "search") => {
            let narrowed = result_context(&output_context)?;
            let value = operational_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("dominators") => {
            let narrowed = result_context(&output_context)?;
            let value = dominance_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("schedule") => {
            let narrowed = result_context(&output_context)?;
            let value = dependency_schedule_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("weighted_routes") => {
            let narrowed = result_context(&output_context)?;
            let value = weighted_route_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("max_flow") => {
            let narrowed = result_context(&output_context)?;
            let value = max_flow_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("min_cost_flow") => {
            let narrowed = result_context(&output_context)?;
            let value = min_cost_flow_query::execute_with_output_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("events") => {
            let narrowed = result_context(&output_context)?;
            let value = event_query::execute_with_page_budget(
                snapshot,
                context,
                input,
                narrowed.budget.max_bytes,
                &|_| Ok(true),
            )?;
            publish_with_active_work(&output_context, value, publish)
        }
        Some("capture" | "changes" | "baselines" | "release_baseline") => {
            let narrowed = result_context(&output_context)?;
            query_history::execute(snapshot, &narrowed, input, |value| {
                publish_with_active_work(&output_context, value, publish)
            })
        }
        _ => {
            let narrowed = result_context(&output_context)?;
            publish_with_active_work(
                &output_context,
                execute(snapshot, &narrowed, input)?,
                publish,
            )
        }
    }
}

#[cfg(test)]
#[path = "semantic_query_publication_tests.rs"]
mod publication_tests;
