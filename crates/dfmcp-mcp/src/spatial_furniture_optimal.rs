//! Joint item/order optimization presentation. Only a complete independently
//! replayed selection may become a plan, and strict callers require cost proof.
//! Beads: df-franken-storage-mvcc-54h.4 / df-dfhack-bridge-plane-c-pic.3/.4.
use super::*;

const OBJECTIVE: &str = "minimum_total_delivery_route_steps_in_target_removal_model";

fn initial_plan_digest(report: &route::OptimizedReport) -> Result<Value> {
    match &report.initial.original.allocation {
        Some(allocation) if allocation.shortage.is_none() => {
            let plan = sequence::complete_plan(&report.initial.original.request, allocation)?;
            Ok(json!(
                artifact_digest(&plan, b"dfmcp-furniture-plan/1\0")?.to_string()
            ))
        }
        _ => Ok(Value::Null),
    }
}

fn check_export(
    report: &route::OptimizedReport,
    options: route::OptimizationOptions,
) -> Result<()> {
    let Some(proof) = &report.optimization else {
        if report.selected.is_some()
            || report.initial.original.allocation.as_ref().is_some_and(|a| a.shortage.is_none())
        {
            return Err(invariant("delivery optimization omitted its complete search outcome"));
        }
        return Ok(());
    };
    let expected_export = proof.best_complete_cost.is_some()
        && (proof.cost_optimality_proven || !options.require_optimal);
    if proof.max_search_nodes != options.max_search_nodes
        || proof.require_optimal != options.require_optimal
        || report.selected.is_some() != expected_export
        || (proof.cost_optimality_proven && proof.best_complete_cost.is_none())
        || proof.absolute_cost_gap
            != proof.best_complete_cost.and_then(|cost| cost.checked_sub(proof.cost_lower_bound))
        || proof.best_complete_cost.is_some_and(|cost| cost < proof.cost_lower_bound)
        || (proof.cost_optimality_proven && proof.absolute_cost_gap != Some(0))
        || (proof.infeasibility_proven_in_supplied_model
            && (!proof.search_complete || proof.best_complete_cost.is_some()))
    {
        return Err(invariant("delivery optimization has inconsistent export or cost evidence"));
    }
    if let Some(selected) = &report.selected {
        let original = &report.initial.original;
        if selected.original.request != original.request
            || selected.original.anchor != original.anchor
            || selected.original.source_digest != original.source_digest
            || selected.original.map_digest != original.map_digest
            || selected.original.max_route_steps != original.max_route_steps
            || selected.delivery_sequence.as_ref().is_none_or(|value| {
                value.status == route::DeliveryStatus::Blocked
                    || value.total_delivery_route_steps != proof.best_complete_cost
            })
        {
            return Err(invariant("optimized delivery selection lost original source or cost custody"));
        }
    }
    Ok(())
}

pub(super) fn apply(
    payload: &mut Value,
    report: &route::OptimizedReport,
    world_folder: &str,
    site: u32,
    max_search_nodes: u32,
    require_optimal: bool,
) -> Result<()> {
    check_export(
        report,
        route::OptimizationOptions {
            max_search_nodes,
            require_optimal,
        },
    )?;
    let preceding_analysis = payload["analysis_digest"].clone();
    let original_request = request_json(&report.initial.original.request, world_folder, site);
    let original_request_digest =
        artifact_digest(&original_request, b"dfmcp-furniture-request/1\0")?;
    let original_plan_digest = initial_plan_digest(report)?;
    let initial_total = report.initial.original.allocation.as_ref().and_then(|value| value.total_distance);
    let initial_sequence_status = report
        .initial
        .delivery_sequence
        .as_ref()
        .map_or("not_attempted", |value| value.status.as_str());
    let mut evidence = json!({
        "schema":"dfmcp.furniture-delivery-optimization/1",
        "policy":route::OPTIMIZATION_POLICY,
        "model":route::SEQUENCE_MODEL,
        "scope":route::OPTIMIZATION_SCOPE,
        "objective":OBJECTIVE,
        "max_search_nodes":max_search_nodes,
        "require_optimal":require_optimal,
        "initial_total_route_steps":initial_total,
        "initial_sequence_status":initial_sequence_status,
        "initial_plan_digest":original_plan_digest,
        "initial_request_digest":original_request_digest.to_string(),
        "work_units":report.work_units,
        "retained_reviews_modified":false,
        "native_hauling_time_minimized":false
    });
    match &report.optimization {
        None => {
            evidence["status"] = json!("not_attempted");
            evidence["not_attempted_reason"] = payload["status"].clone();
            evidence["proof_basis"] = json!("not_attempted");
            evidence["cost_optimality_proven"] = json!(false);
            evidence["infeasibility_proven_in_supplied_model"] = json!(false);
            for name in [
                "best_complete_cost",
                "cost_lower_bound",
                "absolute_cost_gap",
                "initial_complete_cost",
                "trace_digest",
                "search_complete",
            ] {
                evidence[name] = Value::Null;
            }
            evidence["node_limit_reached"] = json!(false);
            for name in [
                "visited_nodes",
                "bound_prunes",
                "matching_prunes",
                "complete_candidates",
                "improvements",
                "sink_probes",
            ] {
                evidence[name] = json!(0);
            }
        }
        Some(proof) => {
            let export = report.selected.is_some();
            let status = if proof.cost_optimality_proven {
                "optimized"
            } else if export {
                "feasible_unproven"
            } else if proof.infeasibility_proven_in_supplied_model {
                "blocked"
            } else {
                "search_incomplete"
            };
            evidence["status"] = json!(status);
            evidence["proof_basis"] = json!(proof.proof_basis);
            evidence["best_complete_cost"] = json!(proof.best_complete_cost);
            evidence["cost_lower_bound"] = json!(proof.cost_lower_bound);
            evidence["absolute_cost_gap"] = json!(proof.absolute_cost_gap);
            evidence["initial_complete_cost"] = json!(proof.initial_complete_cost);
            evidence["cost_optimality_proven"] = json!(proof.cost_optimality_proven);
            evidence["infeasibility_proven_in_supplied_model"] =
                json!(proof.infeasibility_proven_in_supplied_model);
            evidence["search_complete"] = json!(proof.search_complete);
            evidence["node_limit_reached"] = json!(proof.node_limit_reached);
            evidence["trace_digest"] = json!(proof.trace_digest.to_string());
            evidence["visited_nodes"] = json!(proof.visited_nodes);
            evidence["bound_prunes"] = json!(proof.bound_prunes);
            evidence["matching_prunes"] = json!(proof.matching_prunes);
            evidence["complete_candidates"] = json!(proof.complete_candidates);
            evidence["improvements"] = json!(proof.improvements);
            evidence["sink_probes"] = json!(proof.sink_probes);
            let delivery = &mut payload["delivery_sequence"];
            delivery["policy"] = json!(route::OPTIMIZATION_POLICY);
            delivery["route_witness_policy"] = json!(route::SEQUENCE_POLICY);
            delivery["status"] = json!(status);
            delivery["scope"] = json!(route::OPTIMIZATION_SCOPE);
            delivery["original_request"] = original_request.clone();
            delivery["original_request_digest"] = json!(original_request_digest.to_string());
            delivery["original_plan_digest"] = original_plan_digest.clone();
            delivery["initial_allocation_work_units"] = json!(report.initial.original.work_units);
            delivery["work_units"] = json!(report.work_units);
            delivery["selected_items_preserved"] = json!(export && proof.selected_items_preserved);
            delivery["alternative_item_assignments_searched"] = json!(proof.visited_nodes > 0);
            delivery["candidate_model_sequence_proven"] = json!(export);
            delivery["blockage"] = Value::Null;
            if let Some(initial) = &report.initial.delivery_sequence {
                delivery["original_order"] = json!(initial.original_order);
                delivery["original_order_first_blocked_slot"] =
                    json!(initial.original_order_first_blocked_slot);
            }
            if !export {
                // In particular, strict mode cannot leak the baseline feasible
                // incumbent through the shared sequenced presenter.
                delivery["order"] = json!([]);
                delivery["routes"] = json!([]);
                delivery["total_delivery_route_steps"] = Value::Null;
                delivery["route_probes"] = json!(0);
                delivery["reverse_route_probes"] = json!(0);
                delivery["effective_request_digest"] = json!(original_request_digest.to_string());
                payload["request"] = original_request.clone();
                payload["request_digest"] = json!(original_request_digest.to_string());
                payload["plan"] = Value::Null;
                payload["plan_digest"] = Value::Null;
                payload["assignments"] = json!([]);
                payload["total_route_steps"] = Value::Null;
                payload["status"] = json!(if proof.infeasibility_proven_in_supplied_model {
                    "delivery_assignment_blocked"
                } else {
                    "delivery_optimization_incomplete"
                });
            } else {
                payload["status"] = json!("allocated");
            }
        }
    }
    let delivery = &mut payload["delivery_sequence"];
    delivery
        .as_object_mut()
        .ok_or_else(|| invariant("optimized delivery sequence is absent"))?
        .remove("witness_digest");
    let sequence_witness = sequence::witness(delivery)?;
    delivery["witness_digest"] = json!(sequence_witness.to_string());
    let evidence_witness = artifact_digest(
        &evidence,
        b"dfmcp-furniture-delivery-optimization/1\0",
    )?;
    evidence["witness_digest"] = json!(evidence_witness.to_string());
    let identity = json!({
        "preceding_analysis_digest":preceding_analysis,
        "optimization_policy":route::OPTIMIZATION_POLICY,
        "optimization_scope":route::OPTIMIZATION_SCOPE,
        "objective":OBJECTIVE,
        "original_request_digest":original_request_digest.to_string(),
        "original_plan_digest":original_plan_digest,
        "effective_request_digest":payload["request_digest"],
        "effective_plan_digest":payload["plan_digest"],
        "status":payload["status"],
        "delivery_sequence_witness":sequence_witness.to_string(),
        "optimization_witness":evidence_witness.to_string(),
        "maximum_work":payload["maximum_work"],
        "max_search_nodes":max_search_nodes,
        "require_optimal":require_optimal,
        "work_units":report.work_units
    });
    payload["analysis_digest"] = json!(
        artifact_digest(&identity, b"dfmcp-furniture-route-optimized-analysis/1\0")?.to_string()
    );
    payload["minimize_delivery_cost"] = json!(true);
    payload["selection_policy"] = json!(route::OPTIMIZATION_POLICY);
    payload["objective"] = json!(OBJECTIVE);
    payload["work_units"] = json!(report.work_units);
    payload["delivery_optimization"] = evidence;
    payload["interpretation"] = json!(
        "Joint item and dependency-respecting order search minimizes summed shortest delivery routes after earlier target removal within the captured model. Initial route costs and complete-delivery costs are distinct. Inspect cost_optimality_proven, the lower bound and gap; a node-limited feasible plan need not be optimal. Strict mode exports no plan without cost proof. Only complete forward-verified selections are exported with their effective request. The result reserves no items, does not minimize native hauling time, and each placement still requires fresh exact review."
    );
    Ok(())
}
