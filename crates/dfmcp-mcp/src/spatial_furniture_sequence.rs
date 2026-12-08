//! Opt-in delivery sequencing presentation. Initial matching evidence remains
//! diagnostic when no order can deliver those fixed items. Only a complete
//! witnessed sequence can produce an effective executable furniture artifact.
use super::*;

const MAX_SEQUENCE_BYTES: usize = 65_536;

pub(super) fn complete_plan(
    request: &furniture::Request,
    allocation: &furniture::Allocation,
) -> Result<Value> {
    if allocation.shortage.is_some() || request.slots.len() != allocation.assignments.len() {
        return Err(invariant(
            "delivery sequence lost its complete original assignment",
        ));
    }
    let steps = request
        .slots
        .iter()
        .zip(&allocation.assignments)
        .map(|(slot, assignment)| {
            if slot.name != assignment.slot {
                return Err(invariant(
                    "delivery sequence changed the original slot identity",
                ));
            }
            Ok(
                json!({"name":slot.name,"kind":slot.kind.as_str(),"item":assignment.item_id,
            "target":slot.target,"after":slot.after}),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"schema":"dfmcp.furniture-plan/1","steps":steps}))
}

fn route_json(value: &route::DeliveryRoute) -> Value {
    json!({"slot":value.slot,"item":value.item_id,"source":value.source,"target":value.target,
        "route_steps":value.steps,"blocked_target_count":value.blocked_target_count,
        "blocked_targets_digest":value.blocked_targets_digest.to_string(),
        "path_witness":value.path_witness.to_string(),
        "touched_region_boundary":value.touched_region_boundary})
}

/// Unlike each request/plan artifact, the complete sequence also contains all
/// prefix-route witnesses. Admit it as one bounded object before hashing; no
/// truncated certificate is ever used to name a complete delivery decision.
pub(super) fn witness(value: &Value) -> Result<Digest32> {
    let mut bytes = Vec::new();
    canonical(value, &mut bytes)?;
    if bytes.len() > MAX_SEQUENCE_BYTES {
        return Err(budget(
            "complete furniture delivery sequence exceeds 64 KiB",
        ));
    }
    let mut preimage = b"dfmcp-furniture-delivery-sequence/1\0".to_vec();
    preimage.extend_from_slice(&bytes);
    Ok(Digest32::of_bytes(&preimage))
}

pub(super) fn apply(
    payload: &mut Value,
    report: &route::SequencedReport,
    world_folder: &str,
    site: u32,
) -> Result<()> {
    let original_request = payload["request"].clone();
    let original_request_digest = payload["request_digest"].clone();
    let original_plan_digest = payload["plan_digest"].clone();
    let initial_analysis_digest = payload["analysis_digest"].clone();
    let initial_status = payload["status"].clone();
    let effective_request = request_json(&report.effective_request, world_folder, site);
    let effective_request_digest =
        artifact_digest(&effective_request, b"dfmcp-furniture-request/1\0")?;
    let status = report
        .delivery_sequence
        .as_ref()
        .map_or("not_attempted", |value| value.status.as_str());
    let mut sequence = json!({"schema":"dfmcp.furniture-delivery-sequence/1",
        "policy":route::SEQUENCE_POLICY,"model":route::SEQUENCE_MODEL,"scope":route::SEQUENCE_SCOPE,
        "status":status,"original_request":original_request,
        "original_request_digest":original_request_digest,"original_plan_digest":original_plan_digest,
        "effective_request_digest":effective_request_digest.to_string()});
    sequence["initial_allocation_work_units"] = json!(report.original.work_units);
    sequence["work_units"] = json!(report.work_units);
    for field in ["selected_items_preserved", "original_constraints_preserved"] {
        sequence[field] = json!(true);
    }
    for field in [
        "candidate_model_sequence_proven",
        "native_pathfinding_proven",
        "future_routes_guaranteed",
        "alternative_item_assignments_searched",
    ] {
        sequence[field] = json!(false);
    }
    match &report.delivery_sequence {
        None => {
            if report.effective_request != report.original.request
                || report
                    .original
                    .allocation
                    .as_ref()
                    .is_some_and(|value| value.shortage.is_none())
            {
                return Err(invariant(
                    "delivery sequencing omitted a complete initial assignment",
                ));
            }
            sequence["not_attempted_reason"] = initial_status;
            sequence["original_order"] = json!([]);
            sequence["order"] = json!([]);
            sequence["routes"] = json!([]);
            sequence["original_order_first_blocked_slot"] = Value::Null;
            sequence["total_delivery_route_steps"] = Value::Null;
            sequence["blockage"] = Value::Null;
            sequence["route_probes"] = json!(0);
            sequence["reverse_route_probes"] = json!(0);
        }
        Some(value) => {
            let allocation = report
                .original
                .allocation
                .as_ref()
                .filter(|value| value.shortage.is_none())
                .ok_or_else(|| invariant("delivery sequence has no complete initial assignment"))?;
            sequence["original_order"] = json!(value.original_order);
            sequence["order"] = json!(value.order);
            sequence["routes"] = json!(value.routes.iter().map(route_json).collect::<Vec<_>>());
            sequence["original_order_first_blocked_slot"] =
                json!(value.original_order_first_blocked_slot);
            sequence["total_delivery_route_steps"] = json!(value.total_delivery_route_steps);
            sequence["blockage"] = value.blockage.as_ref().map_or(Value::Null, |blocked| {
                json!({"remaining_slots":blocked.remaining_slots,
                    "infeasible_final_steps":blocked.infeasible_final_steps})
            });
            sequence["route_probes"] = json!(value.route_probes);
            sequence["reverse_route_probes"] = json!(value.reverse_route_probes);
            match value.status {
                route::DeliveryStatus::Blocked => {
                    if report.effective_request != report.original.request
                        || !value.order.is_empty()
                        || !value.routes.is_empty()
                        || value.total_delivery_route_steps.is_some()
                        || value.blockage.is_none()
                    {
                        return Err(invariant(
                            "blocked delivery sequence exposes a partial certificate",
                        ));
                    }
                    payload["status"] = json!("delivery_order_blocked");
                    payload["plan"] = Value::Null;
                    payload["plan_digest"] = Value::Null;
                }
                route::DeliveryStatus::Preserved | route::DeliveryStatus::Reordered => {
                    if value.order.len() != report.original.request.slots.len()
                        || value.routes.len() != value.order.len()
                        || value.total_delivery_route_steps.is_none()
                        || value.blockage.is_some()
                    {
                        return Err(invariant("successful delivery sequence is incomplete"));
                    }
                    if value.status == route::DeliveryStatus::Preserved
                        && report.effective_request != report.original.request
                    {
                        return Err(invariant(
                            "preserved delivery order changed original constraints",
                        ));
                    }
                    let plan = complete_plan(&report.effective_request, allocation)?;
                    let plan_digest = artifact_digest(&plan, b"dfmcp-furniture-plan/1\0")?;
                    if value.status == route::DeliveryStatus::Preserved
                        && (payload["plan"] != plan
                            || payload["plan_digest"] != plan_digest.to_string())
                    {
                        return Err(invariant(
                            "preserved delivery order changed the exact plan artifact",
                        ));
                    }
                    payload["plan"] = plan;
                    payload["plan_digest"] = json!(plan_digest.to_string());
                    sequence["candidate_model_sequence_proven"] = json!(true);
                }
            }
        }
    }
    let sequence_witness = witness(&sequence)?;
    sequence["witness_digest"] = json!(sequence_witness.to_string());
    let identity = json!({"initial_analysis_digest":initial_analysis_digest,
        "sequence_deliveries":true,"original_request_digest":original_request_digest,
        "effective_request_digest":effective_request_digest.to_string(),
        "original_plan_digest":original_plan_digest,"effective_plan_digest":payload["plan_digest"],
        "sequence_policy":route::SEQUENCE_POLICY,"sequence_model":route::SEQUENCE_MODEL,
        "sequence_scope":route::SEQUENCE_SCOPE,"sequence_status":status,"order":sequence["order"],
        "sequence_witness":sequence_witness.to_string(),"max_route_steps":report.original.max_route_steps,
        "maximum_work":payload["maximum_work"],"work_units":report.work_units});
    let analysis = artifact_digest(&identity, b"dfmcp-furniture-route-sequenced-analysis/1\0")?;
    payload["analysis_digest"] = json!(analysis.to_string());
    payload["sequence_deliveries"] = json!(true);
    payload["request"] = effective_request;
    payload["request_digest"] = json!(effective_request_digest.to_string());
    payload["delivery_sequence"] = sequence;
    payload["work_units"] = json!(report.work_units);
    payload["model_feasibility_scope"] = json!("initial_observed_candidate_graph");
    payload["interpretation"] = json!(
        "The initial fixed-item assignment minimizes total routes in the captured graph. Opt-in sequencing checks those same items after conservatively removing every earlier placement target; it preserves all original constraints and can strengthen dependencies. A blocked sequence is not an inventory shortage or proof that another assignment cannot work. Only a complete modeled delivery order returns an executable plan. Delivered-route totals are not optimized, future native routes are not guaranteed, and each placement still requires fresh review."
    );
    Ok(())
}
