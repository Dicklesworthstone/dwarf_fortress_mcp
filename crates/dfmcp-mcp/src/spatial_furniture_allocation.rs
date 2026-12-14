//! Complete furniture allocation over one published spatial observation. Routes
//! are evidence in a bounded conservative model, never native hauling or effect
//! authority. The operations-only geometric query remains a separate contract.
use super::anchor_json;
use dfmcp_adapter::furniture_supply;
use dfmcp_adapter::live_spatial::SpatialStateView;
use dfmcp_adapter::operations_analysis::OperationsStateView;
use dfmcp_adapter::{furniture_allocation as furniture, furniture_route_allocation as route};
use dfmcp_core::{Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

#[path = "spatial_room_layout.rs"]
mod layout;
#[path = "spatial_furniture_optimal.rs"]
mod optimal;
#[path = "spatial_furniture_original.rs"]
mod original;
#[path = "spatial_furniture_room.rs"]
mod room;
#[path = "spatial_furniture_sequence.rs"]
mod sequence;
#[path = "spatial_room_site.rs"]
mod site;

const OBJECTIVE: &str = "total_modeled_route_steps_then_lexical_slot_item_ids";
const MAX_ARTIFACT_BYTES: usize = 16_384;

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}
fn budget(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}
fn invariant(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: String,
    expected_anchor: Option<Value>,
    query: Query,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Query {
    FurnitureRouteAllocation {
        world_folder: String,
        site: u32,
        slots: Option<Vec<Slot>>,
        #[serde(default)]
        excluded_items: Vec<u32>,
        max_route_steps: Option<u32>,
        maximum_work: Option<u64>,
        #[serde(default)]
        sequence_deliveries: bool,
        #[serde(default)]
        minimize_delivery_cost: bool,
        #[serde(default)]
        require_optimal_delivery: bool,
        delivery_search_nodes: Option<u32>,
        room_terrain: Option<room::Input>,
        room_entrance: Option<[u32; 3]>,
        room_layout: Option<layout::Input>,
        room_request: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Bed,
    Chair,
    Table,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    name: String,
    kind: Kind,
    target: [u32; 3],
    #[serde(default)]
    after: Vec<String>,
    material: Option<[i32; 2]>,
    subtype: Option<i32>,
    #[serde(default = "max_distance")]
    max_distance: u32,
}

fn max_distance() -> u32 {
    furniture::MAX_DISTANCE
}
impl From<Slot> for furniture::Slot {
    fn from(slot: Slot) -> Self {
        Self {
            name: slot.name,
            kind: match slot.kind {
                Kind::Bed => furniture::Kind::Bed,
                Kind::Chair => furniture::Kind::Chair,
                Kind::Table => furniture::Kind::Table,
            },
            target: slot.target,
            after: slot.after,
            material: slot.material.map(|[kind, index]| (kind, index)),
            subtype: slot.subtype,
            max_distance: slot.max_distance,
        }
    }
}

pub(super) fn handles(input: &Value) -> bool {
    input
        .get("query")
        .and_then(|query| query.get("kind"))
        .and_then(Value::as_str)
        == Some("furniture_route_allocation")
}

fn validate_shape(input: &Value) -> Result<()> {
    let mut pending = vec![(input, 0usize)];
    let mut nodes = 0usize;
    let mut bytes = 0usize;
    while let Some((value, depth)) = pending.pop() {
        nodes += 1;
        bytes = bytes.saturating_add(16);
        if nodes > 8_192 || depth > 12 {
            return Err(budget("route furniture input exceeds shape bounds"));
        }
        match value {
            Value::String(text) => bytes = bytes.saturating_add(text.len()),
            Value::Array(values) => {
                if nodes
                    .saturating_add(pending.len())
                    .saturating_add(values.len())
                    > 8_192
                {
                    return Err(budget("route furniture input array is too wide"));
                }
                pending.extend(values.iter().map(|value| (value, depth + 1)));
            }
            Value::Object(values) => {
                if nodes
                    .saturating_add(pending.len())
                    .saturating_add(values.len())
                    > 8_192
                {
                    return Err(budget("route furniture input object is too wide"));
                }
                for (key, value) in values {
                    bytes = bytes.saturating_add(key.len());
                    pending.push((value, depth + 1));
                }
            }
            _ => {}
        }
        if bytes > 131_072 {
            return Err(budget("route furniture input exceeds 128 KiB"));
        }
    }
    Ok(())
}

/// Match the established furniture-request/1 and furniture-plan/1 ASCII JSON
/// codecs, including lower-case UTF-16 escapes for non-ASCII fortress names.
fn canonical(value: &Value, out: &mut Vec<u8>) -> Result<()> {
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(number) if number.is_i64() || number.is_u64() => {
            out.extend_from_slice(number.to_string().as_bytes());
        }
        Value::Number(_) => return Err(invariant("furniture artifacts require integers")),
        Value::String(text) => {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.push(b'"');
            for character in text.chars() {
                match character {
                    '"' => out.extend_from_slice(b"\\\""),
                    '\\' => out.extend_from_slice(b"\\\\"),
                    '\u{8}' => out.extend_from_slice(b"\\b"),
                    '\u{c}' => out.extend_from_slice(b"\\f"),
                    '\n' => out.extend_from_slice(b"\\n"),
                    '\r' => out.extend_from_slice(b"\\r"),
                    '\t' => out.extend_from_slice(b"\\t"),
                    ' '..='~' => out.push(character as u8),
                    _ => {
                        let mut units = [0u16; 2];
                        for unit in character.encode_utf16(&mut units) {
                            out.extend_from_slice(b"\\u");
                            for shift in [12, 8, 4, 0] {
                                out.push(HEX[usize::from((*unit >> shift) & 15)]);
                            }
                        }
                    }
                }
            }
            out.push(b'"');
        }
        Value::Array(values) => {
            out.push(b'[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 {
                    out.push(b',');
                }
                canonical(value, out)?;
            }
            out.push(b']');
        }
        Value::Object(values) => {
            out.push(b'{');
            let mut entries = values.iter().collect::<Vec<_>>();
            entries.sort_by_key(|(key, _)| *key);
            for (index, (key, value)) in entries.into_iter().enumerate() {
                if index != 0 {
                    out.push(b',');
                }
                canonical(&Value::String(key.clone()), out)?;
                out.push(b':');
                canonical(value, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

fn artifact_digest(value: &Value, domain: &[u8]) -> Result<Digest32> {
    let mut canonical_bytes = Vec::new();
    canonical(value, &mut canonical_bytes)?;
    if canonical_bytes.len() > MAX_ARTIFACT_BYTES {
        return Err(budget(
            "complete normalized furniture artifact exceeds 16 KiB",
        ));
    }
    let mut bytes = domain.to_vec();
    bytes.extend_from_slice(&canonical_bytes);
    Ok(Digest32::of_bytes(&bytes))
}

fn item_json(evidence: &furniture_supply::ItemEvidence) -> Value {
    let item = &evidence.candidate;
    let handle = evidence.handle;
    json!({"item":item.native_id,"kind":item.kind.as_str(),"position":item.position,
        "material":[item.material_type,item.material_index],"subtype":item.subtype,
        "item_handle":{"entity_id":handle.entity_id.to_string(),
            "generation":handle.generation,"revision":handle.revision}})
}

fn request_json(request: &furniture::Request, world_folder: &str, site: u32) -> Value {
    json!({"schema":"dfmcp.furniture-request/1","world_folder":world_folder,
        "site":site,"excluded_items":request.excluded_items,
        "slots":request.slots.iter().map(|slot| json!({
            "name":slot.name,"kind":slot.kind.as_str(),"target":slot.target,"after":slot.after,
            "material":slot.material.map(|(kind,index)|[kind,index]),"subtype":slot.subtype,
            "max_distance":slot.max_distance
        })).collect::<Vec<_>>()})
}

fn check(context: &OperationContext, started: Instant) -> Result<()> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    if started.elapsed().as_millis() >= u128::from(context.budget.max_wall_millis) {
        return Err(budget(
            "route furniture query exhausted its wall-time allowance",
        ));
    }
    Ok(())
}

pub(super) fn execute<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    input: &Value,
) -> Result<Value> {
    execute_with_output_budget(state, context, input, context.budget.max_bytes)
}

/// Admission reads the complete source under its original negotiated allowance.
/// Presentation has a separate, smaller allowance after Agent Turn/watch reserves.
pub(super) fn execute_with_output_budget<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    input: &Value,
    maximum_output_bytes: u64,
) -> Result<Value> {
    let started = Instant::now();
    check(context, started)?;
    validate_shape(input)?;
    if input["query"]["room_layout"].get("origin_grid").is_some() {
        return site::execute(state, context, input, maximum_output_bytes, started);
    }
    execute_single(state, context, input, maximum_output_bytes)
}

fn execute_single<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    input: &Value,
    maximum_output_bytes: u64,
) -> Result<Value> {
    execute_single_with_check(state, context, input, maximum_output_bytes, &mut || Ok(()))
}

/// Keep the retained original's complete request and dependency graph while a
/// parent room query supplies its remaining work and publication allowances.
/// The parent checkpoint covers parsing, route search and complete export; it
/// grants no additional query or native placement authority.
#[allow(clippy::too_many_arguments)]
pub(super) fn room_delivery_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room_request: &str,
    maximum_work: u64,
    max_route_steps: u32,
    maximum_output_bytes: u64,
    parent_check: &mut dyn FnMut() -> Result<()>,
) -> Result<Value> {
    let started = Instant::now();
    let mut checkpoint = || {
        check(context, started)?;
        parent_check()
    };
    checkpoint()?;
    let original = crate::room_construction_request::parse(room_request)?;
    let input = json!({
        "schema":"dfmcp.query/1",
        "query":{
            "kind":"furniture_route_allocation",
            "world_folder":original.furniture().folder(),
            "site":original.furniture().site(),
            "room_request":room_request,
            "maximum_work":maximum_work,
            "max_route_steps":max_route_steps,
            "sequence_deliveries":true
        }
    });
    execute_single_with_check(
        state,
        context,
        &input,
        maximum_output_bytes,
        &mut checkpoint,
    )
}

fn execute_single_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    input: &Value,
    maximum_output_bytes: u64,
    parent_check: &mut dyn FnMut() -> Result<()>,
) -> Result<Value> {
    let started = Instant::now();
    let mut checkpoint = || {
        check(context, started)?;
        parent_check()
    };
    checkpoint()?;
    validate_shape(input)?;
    let envelope: Envelope = serde_json::from_value(input.clone())
        .map_err(|_| invalid("invalid closed route furniture query"))?;
    if envelope.schema != "dfmcp.query/1" {
        return Err(invalid("unsupported route furniture query schema"));
    }
    if envelope
        .expected_anchor
        .is_some_and(|anchor| anchor != anchor_json(context.anchor))
    {
        return Err(DfmcpError::new(
            ErrorCode::StaleAnchor,
            "route furniture expected anchor differs from current observation",
        ));
    }
    let Query::FurnitureRouteAllocation {
        world_folder,
        site,
        slots,
        excluded_items,
        max_route_steps,
        maximum_work,
        sequence_deliveries,
        minimize_delivery_cost,
        require_optimal_delivery,
        delivery_search_nodes,
        room_terrain,
        room_entrance,
        room_layout,
        room_request,
    } = envelope.query;
    let raw_query = &input["query"];
    let original = original::Original::parse(
        room_request,
        raw_query,
        &world_folder,
        site,
        sequence_deliveries,
    )?;
    if let Some(raw) = raw_query.get("room_layout") {
        if !raw.is_object()
            || !raw["template"].is_object()
            || room_layout.is_none()
            || !sequence_deliveries
            || ["slots", "room_terrain", "room_entrance"]
                .iter()
                .any(|name| raw_query.get(*name).is_some())
        {
            return Err(invalid(
                "room_layout requires sequencing and replaces slots, room_terrain and room_entrance",
            ));
        }
    } else if slots.is_none() && original.is_none() {
        return Err(invalid(
            "route furniture requires slots or a complete room_layout",
        ));
    }
    if let Some(raw) = input["query"].get("room_terrain")
        && (!raw.is_object() || !raw["region"].is_object())
    {
        return Err(invalid("room_terrain and its region must be objects"));
    }
    if input["query"].get("room_entrance").is_some()
        && (room_entrance.is_none() || room_terrain.is_none())
    {
        return Err(invalid(
            "room_entrance requires coordinates and room_terrain",
        ));
    }
    let mut terrain = room_terrain
        .map(|value| value.normalize(room_entrance))
        .transpose()?;
    let explicit_search_nodes = input["query"].get("delivery_search_nodes").is_some();
    if (minimize_delivery_cost && !sequence_deliveries)
        || (require_optimal_delivery && !minimize_delivery_cost)
        || (explicit_search_nodes && (!minimize_delivery_cost || delivery_search_nodes.is_none()))
    {
        return Err(invalid(
            "delivery optimization requires sequencing; its search and proof options require optimization",
        ));
    }
    let search_nodes = delivery_search_nodes.map_or(route::MAX_SEARCH_NODES, |value| value);
    if search_nodes == 0 || search_nodes > route::MAX_SEARCH_NODES {
        return Err(invalid("delivery search nodes must be in 1..4096"));
    }
    let maximum_work = maximum_work.unwrap_or(route::MAX_WORK);
    if maximum_work == 0 || maximum_work > route::MAX_WORK {
        return Err(budget("invalid complete room and delivery work allowance"));
    }
    let mut layout_evidence = None;
    let mut layout_work = 0;
    let requested = if let Some(input) = room_layout {
        let compiled = input.compile(
            &world_folder,
            site,
            excluded_items,
            maximum_work,
            &mut checkpoint,
        )?;
        terrain = Some(compiled.terrain);
        layout_work = compiled.work_units;
        layout_evidence = Some(compiled.evidence);
        compiled.request
    } else if let Some(original) = &original {
        terrain = Some(original.layout());
        original.request().clone()
    } else {
        furniture::Request {
            slots: slots
                .ok_or_else(|| invalid("route furniture slots are missing"))?
                .into_iter()
                .map(Into::into)
                .collect(),
            excluded_items,
        }
    };
    let options = route::Options {
        max_route_steps: max_route_steps.unwrap_or(route::MAX_ROUTE_STEPS),
        maximum_work: maximum_work
            .checked_sub(layout_work)
            .filter(|remaining| *remaining > 0)
            .ok_or_else(|| budget("no work remains after complete room layout compilation"))?,
    };
    checkpoint()?;
    let elapsed = started.elapsed().as_millis();
    if elapsed >= u128::from(context.budget.max_wall_millis) {
        return Err(budget(
            "route furniture intake exhausted its wall-time allowance",
        ));
    }
    let mut remaining = context.clone();
    remaining.budget.max_wall_millis -= elapsed as u64;
    let optimized = if minimize_delivery_cost {
        Some(route::plan_optimized_with_check(
            state,
            &remaining,
            &world_folder,
            site,
            &requested,
            options,
            route::OptimizationOptions {
                max_search_nodes: search_nodes,
                require_optimal: require_optimal_delivery,
            },
            &mut checkpoint,
        )?)
    } else {
        None
    };
    let sequenced = if sequence_deliveries && optimized.is_none() {
        Some(route::plan_sequenced_with_check(
            state,
            &remaining,
            &world_folder,
            site,
            &requested,
            options,
            &mut checkpoint,
        )?)
    } else {
        None
    };
    let selected_sequence = optimized
        .as_ref()
        .map(|report| {
            report
                .selected
                .as_ref()
                .map_or(&report.initial, |value| value)
        })
        .or(sequenced.as_ref());
    let plain_report;
    let report = if let Some(sequenced) = selected_sequence {
        &sequenced.original
    } else {
        plain_report = route::plan_with_check(
            state,
            &remaining,
            &world_folder,
            site,
            &requested,
            options,
            &mut checkpoint,
        )?;
        &plain_report
    };
    if report.anchor != context.anchor {
        return Err(invariant(
            "route furniture report lost the enclosing anchor",
        ));
    }
    let request = request_json(&report.request, &world_folder, site);
    let request_digest = artifact_digest(&request, b"dfmcp-furniture-request/1\0")?;
    let operations = state
        .operations_observation()
        .ok_or_else(|| invariant("route furniture operations source is missing"))?;
    let spatial = state
        .spatial_observation()
        .ok_or_else(|| invariant("route furniture spatial source is missing"))?;
    let region = spatial.terrain().map.region;
    let identity = json!({"policy":route::POLICY,"session_id":context.session_id.to_string(),
        "anchor":anchor_json(report.anchor),"source_digest":report.source_digest.to_string(),
        "map_digest":report.map_digest.to_string(),"request_digest":request_digest.to_string(),
        "supply_policy":furniture_supply::SUPPLY_POLICY,"route_policy":route::ROUTE_POLICY,
        "path_policy":route::PATH_POLICY,"objective":OBJECTIVE,
        "max_route_steps":report.max_route_steps,"maximum_work":maximum_work});
    let analysis_digest = artifact_digest(&identity, b"dfmcp-furniture-route-analysis/1\0")?;
    let complete = report.allocation.is_some();
    let mut payload = json!({
        "schema":"dfmcp.query.result/1","kind":"furniture_route_allocation",
        "allocation_schema":route::POLICY,"anchor":anchor_json(report.anchor),
        "source_digest":report.source_digest.to_string(),"map_digest":report.map_digest.to_string(),
        "analysis_digest":analysis_digest.to_string(),"request":request,
        "request_digest":request_digest.to_string(),
        "source":{"world_folder":operations.jobs.world_folder,"site":operations.jobs.site_id,
            "bridge_generation":operations.jobs.bridge_generation,"df_version":operations.jobs.df_version,
            "dfhack_version":operations.jobs.dfhack_version}
    });
    payload["supply_policy"] = json!(furniture_supply::SUPPLY_POLICY);
    payload["route_policy"] = json!(route::ROUTE_POLICY);
    payload["path_policy"] = json!(route::PATH_POLICY);
    payload["objective"] = json!(OBJECTIVE);
    payload["same_level_endpoints_only"] = json!(true);
    payload["max_route_steps"] = json!(report.max_route_steps);
    payload["maximum_work"] = json!(maximum_work);
    payload["summary"] = json!({"observed_items":report.observed_items,
        "candidate_items":report.candidate_count,"maximum_assignable":null,
        "item_counts_by_primary_policy_reason":report.item_counts});
    payload["work_units"] = json!(report.work_units);
    payload["source_records"] = json!(report.source_records);
    payload["source_bytes"] = json!(report.source_bytes);
    payload["unestablished_targets"] = json!(
        report
            .unestablished_targets
            .iter()
            .map(|issue| json!({"slot":issue.slot,"target":issue.target,"reason":issue.reason}))
            .collect::<Vec<_>>()
    );
    payload["assignments"] = json!([]);
    for field in [
        "model_feasible",
        "total_route_steps",
        "compatible_counts",
        "plan",
        "plan_digest",
        "shortage",
        "continuation",
    ] {
        payload[field] = Value::Null;
    }
    for field in [
        "truncated",
        "mutation_authority",
        "reservation_created",
        "commit_compatible",
        "items_reserved",
        "placement_eligibility_proven",
        "native_pathfinding_proven",
        "future_routes_preserved",
        "game_effect_performed",
        "production_admitted",
    ] {
        payload[field] = json!(false);
    }
    payload["coverage"] = json!({"domain":"observed_operations_and_bounded_spatial_route_projection",
        "inventory":"complete_observed_operations_inventory",
        "observed_map_region":{"origin":region.origin,"size":region.size},
        "candidate_graph_complete":complete,"all_targets_established":complete,
        "paths_outside_region":"not_considered","current_placement_eligibility":"unknown",
        "native_hauling_feasibility":"unknown","intermediate_history_proven":false});
    payload["unknown"] = json!([
        "uncaptured_terrain",
        "native_hauling_route",
        "current_placement_eligibility",
        "quality_and_wear",
        "unobserved_native_item_flags",
        "labor_eligibility",
        "continued_item_availability",
        "successful_construction"
    ]);
    payload["interpretation"] = json!(
        "The complete assignment is optimal only within this capture's conservative supply and bounded observed-route model. Route witnesses do not establish native hauling or placement. The furniture-plan artifact requires fresh exact placement review, retains no route constraints, reserves no items and grants no mutation authority. A shortage applies only to this observed candidate graph."
    );
    match &report.allocation {
        None => {
            if report.unestablished_targets.is_empty() || !report.routes.is_empty() {
                return Err(invariant(
                    "unestablished route targets have inconsistent evidence",
                ));
            }
            payload["status"] = json!("target_unestablished");
        }
        Some(allocation) => {
            if !report.unestablished_targets.is_empty() {
                return Err(invariant(
                    "complete route allocation has unestablished targets",
                ));
            }
            payload["model_feasible"] = json!(allocation.shortage.is_none());
            payload["summary"]["maximum_assignable"] = json!(allocation.maximum_assignable);
            payload["compatible_counts"] = json!(
                allocation
                    .compatible_counts
                    .iter()
                    .map(|(slot, count)| json!({"slot":slot,"count":count}))
                    .collect::<Vec<_>>()
            );
            payload["total_route_steps"] = json!(allocation.total_distance);
            if let Some(shortage) = &allocation.shortage {
                if !allocation.assignments.is_empty() || !report.routes.is_empty() {
                    return Err(invariant(
                        "route furniture shortage includes a partial assignment",
                    ));
                }
                let candidates = shortage
                    .candidate_items
                    .iter()
                    .map(|id| {
                        report.items.get(id).map(item_json).ok_or_else(|| {
                            invariant("route furniture shortage evidence is missing")
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                payload["status"] = json!("shortage");
                payload["shortage"] = json!({"slots":shortage.slots,
                    "candidate_items":shortage.candidate_items,"candidate_evidence":candidates,
                    "missing":shortage.missing,
                    "scope":"complete_observed_candidate_graph_under_supply_route_and_request_limits"});
            } else {
                if allocation.assignments.len() != report.request.slots.len()
                    || report.routes.len() != report.request.slots.len()
                {
                    return Err(invariant(
                        "complete route furniture allocation lost a requested slot",
                    ));
                }
                let mut steps = Vec::new();
                let mut assignments = Vec::new();
                for (slot, assignment) in report.request.slots.iter().zip(&allocation.assignments) {
                    let evidence = report
                        .items
                        .get(&assignment.item_id)
                        .ok_or_else(|| invariant("route furniture item evidence is missing"))?;
                    let route = report
                        .routes
                        .get(&slot.name)
                        .ok_or_else(|| invariant("route furniture witness is missing"))?;
                    if slot.name != assignment.slot
                        || route.item_id != assignment.item_id
                        || route.source != evidence.candidate.position
                        || route.target != slot.target
                        || route.steps != assignment.distance
                    {
                        return Err(invariant("route furniture assignment and witness disagree"));
                    }
                    steps.push(json!({"name":slot.name,"kind":slot.kind.as_str(),
                        "item":assignment.item_id,"target":slot.target,"after":slot.after}));
                    let mut row = item_json(evidence);
                    row["slot"] = json!(slot.name);
                    row["route_steps"] = json!(route.steps);
                    row["route"] = json!({"source":route.source,"target":route.target,
                        "steps":route.steps,"path_witness":route.path_witness.to_string(),
                        "touched_region_boundary":route.touched_region_boundary});
                    assignments.push(row);
                }
                let plan = json!({"schema":"dfmcp.furniture-plan/1","steps":steps});
                let digest = artifact_digest(&plan, b"dfmcp-furniture-plan/1\0")?;
                payload["status"] = json!("allocated");
                payload["plan"] = plan;
                payload["plan_digest"] = json!(digest.to_string());
                payload["assignments"] = json!(assignments);
            }
        }
    }
    if let Some(sequenced) = selected_sequence {
        sequence::apply(&mut payload, sequenced, &world_folder, site)?;
    }
    if let Some(optimized) = &optimized {
        optimal::apply(
            &mut payload,
            optimized,
            &world_folder,
            site,
            search_nodes,
            require_optimal_delivery,
        )?;
    }
    let preserved_original = original
        .map(|original| original.preserve(&mut payload))
        .transpose()?;
    if let Some(terrain) = terrain {
        let used = payload["work_units"]
            .as_u64()
            .ok_or_else(|| invariant("route furniture work accounting is absent"))?;
        payload["work_units"] = json!(
            used.checked_add(layout_work)
                .ok_or_else(|| budget("complete room work accounting overflow"))?
        );
        room::apply(
            &mut payload,
            state,
            context,
            terrain,
            report.map_digest,
            maximum_work,
            &mut checkpoint,
        )?;
    }
    if let Some(evidence) = layout_evidence {
        layout::apply(&mut payload, evidence)?;
    }
    if let Some(original) = preserved_original {
        original.apply(&mut payload)?;
    }
    let maximum_bytes = maximum_output_bytes
        .min(context.budget.max_bytes)
        .min(u64::from(context.budget.max_output_tokens).saturating_mul(4));
    let encoded = serde_json::to_vec(&payload)
        .map_err(|_| invariant("route furniture result cannot be encoded"))?;
    if encoded.len() as u64 > maximum_bytes {
        return Err(budget(
            "complete route furniture result cannot fit after required Agent Turn; increase the output budget",
        ));
    }
    checkpoint()?;
    Ok(payload)
}

pub(super) fn extend_schema(mut base: Value) -> Result<Value> {
    if !base["$defs"]["operations_furniture_slot"].is_object() {
        return Err(invariant(
            "route furniture schema requires the common furniture slot definition",
        ));
    }
    let query: Value = serde_json::from_str(include_str!(
        "../../../schemas/mcp_spatial_furniture_allocation_v1.json"
    ))
    .map_err(|_| invariant("embedded route furniture query schema is invalid"))?;
    let variants = base["$defs"]["query"]["oneOf"]
        .as_array_mut()
        .ok_or_else(|| invariant("route furniture query variants are missing"))?;
    if variants
        .iter()
        .any(|value| value["properties"]["kind"]["const"] == "furniture_route_allocation")
    {
        return Err(invariant("route furniture query schema collision"));
    }
    variants.push(query);
    Ok(base)
}

#[cfg(test)]
#[path = "spatial_furniture_allocation_tests.rs"]
mod tests;
