//! Bounded site selection for complete room recipes on one immutable capture.
//! Every attempt uses the ordinary full recipe/delivery/preflight path. A search
//! never turns a failed call into a site diagnosis or publishes a partial room.

use super::{artifact_digest, budget, check, execute_single, invalid, invariant};
use dfmcp_adapter::furniture_route_allocation as route;
use dfmcp_adapter::live_spatial::SpatialStateView;
use dfmcp_adapter::operations_analysis::OperationsStateView;
use dfmcp_core::{OperationContext, Result};
use serde_json::{Value, json};
use std::time::Instant;

const POLICY: &str = "first-established-complete-room-x-fastest/1";
const MAX_SITES: u32 = 16;

pub(super) fn execute<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    input: &Value,
    maximum_output_bytes: u64,
    started: Instant,
) -> Result<Value> {
    check(context, started)?;
    let layout = &input["query"]["room_layout"];
    let origin: [u32; 3] = serde_json::from_value(layout["origin"].clone())
        .map_err(|_| invalid("room site search requires a three-coordinate origin"))?;
    let grid: [u32; 2] = serde_json::from_value(layout["origin_grid"].clone())
        .map_err(|_| invalid("origin_grid requires two positive integer extents"))?;
    let count = grid[0]
        .checked_mul(grid[1])
        .filter(|n| *n > 0 && *n <= MAX_SITES)
        .ok_or_else(|| invalid("room origin_grid must contain 1..16 candidates"))?;
    if origin.iter().any(|v| *v > 32_767)
        || origin[0]
            .checked_add(grid[0] - 1)
            .is_none_or(|v| v > 32_767)
        || origin[1]
            .checked_add(grid[1] - 1)
            .is_none_or(|v| v > 32_767)
    {
        return Err(invalid(
            "room site origin domain exceeds native coordinates",
        ));
    }
    let maximum_work = match input["query"].get("maximum_work") {
        None | Some(Value::Null) => route::MAX_WORK,
        Some(value) => value
            .as_u64()
            .ok_or_else(|| invalid("invalid room site work allowance"))?,
    };
    if maximum_work == 0 || maximum_work > route::MAX_WORK {
        return Err(budget("invalid complete site-search work allowance"));
    }
    // Prepay bounded domain enumeration and retain one total allowance. Every
    // compiler/source/matching/flood charge from every attempt is added to it.
    let mut used = u64::from(count) + 1;
    let mut trial = input.clone();
    trial["query"]["room_layout"]
        .as_object_mut()
        .ok_or_else(|| invalid("room_layout must be an object"))?
        .remove("origin_grid");
    let mut attempts = Vec::new();
    let mut result = None;
    let mut selected = None;
    for ordinal in 0..count {
        check(context, started)?;
        let remaining = maximum_work
            .checked_sub(used)
            .filter(|n| *n > 0)
            .ok_or_else(|| budget("room site search exhausted its shared work allowance"))?;
        let at = [
            origin[0] + ordinal % grid[0],
            origin[1] + ordinal / grid[0],
            origin[2],
        ];
        trial["query"]["room_layout"]["origin"] = json!(at);
        trial["query"]["maximum_work"] = json!(remaining);
        let elapsed = started.elapsed().as_millis();
        if elapsed >= u128::from(context.budget.max_wall_millis) {
            return Err(budget(
                "room site search exhausted its shared wall allowance",
            ));
        }
        let mut current = context.clone();
        current.budget.max_wall_millis -= elapsed as u64;
        let candidate = execute_single(state, &current, &trial, maximum_output_bytes)?;
        if ordinal == 0 {
            require_domain_in_world(state, &candidate, grid)?;
        }
        let work = candidate["work_units"]
            .as_u64()
            .ok_or_else(|| invariant("room site candidate lost work accounting"))?;
        used = used
            .checked_add(work)
            .filter(|n| *n <= maximum_work)
            .ok_or_else(|| budget("room site search exceeded its shared work allowance"))?;
        let available = candidate["room_preflight"]["handoff_available"] == true;
        if available != (!candidate["plan"].is_null() && !candidate["room_request"].is_null()) {
            return Err(invariant(
                "room site candidate has inconsistent complete handoff",
            ));
        }
        attempts.push(json!({"origin":at,"status":candidate["status"],
            "analysis_digest":candidate["analysis_digest"],"work_units":work,
            "room_intent_digest":candidate["room_preflight"]["room_intent_digest"],
            "terrain_status":candidate["room_preflight"]["status"],
            "handoff_available":available}));
        result = Some(candidate);
        if available {
            selected = Some(at);
            break;
        }
    }
    let mut result = result.ok_or_else(|| invariant("room site search evaluated no candidate"))?;
    let search = json!({
        "policy":POLICY,"origin":origin,"origin_grid":grid,
        "candidate_count":count,"candidates_tested":attempts.len(),
        "entire_domain_evaluated":attempts.len() == count as usize,
        "selected_origin":selected,
        "status":if selected.is_some() { "selected" } else { "unestablished" },
        "selection_rule":"first_complete_handoff_in_x_fastest_origin_order",
        "maximum_work":maximum_work,"work_units":used,
        "attempts":attempts,"native_site_impossibility_proven":false,
        "selected_site_frozen_in_handoff":selected.is_some(),
        "recovery_reruns_search":false
    });
    let identity =
        json!({"search":search,"last_candidate_analysis_digest":result["analysis_digest"]});
    let digest = artifact_digest(&identity, b"dfmcp-room-site-analysis/1\0")?;
    result["site_interpretation"] = json!(
        "The selected origin is the first complete handoff established in x-fastest order. Delivery optimization applies only within each evaluated site; no cross-site cost optimum is claimed. The exact selected geometry and items are frozen in the handoff."
    );
    if selected.is_none() {
        result["status"] = json!("room_site_unestablished");
        result["site_interpretation"] = json!(
            "No complete handoff was established in the finite origin domain under the requested delivery mode. Candidate outcomes remain distinct; this does not prove native site infeasibility. Top-level layout and delivery diagnostics describe the last evaluated origin."
        );
    }
    result["site_search"] = search;
    result["analysis_digest"] = json!(digest.to_string());
    result["maximum_work"] = json!(maximum_work);
    result["work_units"] = json!(used);
    let maximum = maximum_output_bytes
        .min(context.budget.max_bytes)
        .min(u64::from(context.budget.max_output_tokens).saturating_mul(4));
    let encoded = serde_json::to_vec(&result)
        .map_err(|_| invariant("room site search result cannot be encoded"))?;
    if encoded.len() as u64 > maximum {
        return Err(budget(
            "complete room site search cannot fit its output allowance",
        ));
    }
    check(context, started)?;
    Ok(result)
}

fn require_domain_in_world<S: SpatialStateView + ?Sized>(
    state: &S,
    candidate: &Value,
    grid: [u32; 2],
) -> Result<()> {
    // The first complete ordinary query has admitted the same immutable source.
    // Require the whole declared translated hull to fit real world dimensions,
    // even if an early candidate could otherwise succeed. Missing observation
    // coverage inside those dimensions remains an explicit candidate unknown.
    let region = &candidate["room_layout"]["region"];
    let low: [u32; 3] = serde_json::from_value(region["origin"].clone())
        .map_err(|_| invariant("room site candidate lost its geometry origin"))?;
    let size: [u32; 3] = serde_json::from_value(region["size"].clone())
        .map_err(|_| invariant("room site candidate lost its geometry size"))?;
    let dimensions = state
        .spatial_observation()
        .ok_or_else(|| invariant("room site source disappeared"))?
        .terrain()
        .map_dimensions;
    for axis in 0..3 {
        let offset = if axis < 2 { grid[axis] - 1 } else { 0 };
        if low[axis]
            .checked_add(size[axis])
            .and_then(|v| v.checked_add(offset))
            .is_none_or(|end| end > dimensions[axis] || end > 32_768)
        {
            return Err(invalid(
                "complete room site origin domain exceeds world dimensions",
            ));
        }
    }
    Ok(())
}
