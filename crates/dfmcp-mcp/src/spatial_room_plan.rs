//! One read-only preparation decision for an unchanged complete original room.
//! Native owners still acquire, review and execute their own selected subgoal.
use super::{anchor_json, budget, invalid, room_excavation, room_stock};
use crate::{room_construction_request, room_recipe_request};
use dfmcp_adapter::furniture_route_allocation::MAX_ROUTE_STEPS;
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_spatial::SpatialStateView;
use dfmcp_adapter::operations_analysis::OperationsStateView;
use dfmcp_adapter::room_preparation::{self, Stage};
use dfmcp_core::{Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Request {
    Original {
        room_request: String,
        #[serde(default, deserialize_with = "room_stock::production")]
        production: Option<room_stock::Production>,
        max_work: Option<u64>,
        max_route_steps: Option<u32>,
    },
    Recipe {
        world_folder: String,
        site: u32,
        room_layout: room_recipe_request::Input,
        #[serde(default)]
        excluded_items: Vec<u32>,
        #[serde(default, deserialize_with = "room_stock::production")]
        production: Option<room_stock::Production>,
        max_work: Option<u64>,
        max_route_steps: Option<u32>,
    },
}

impl Request {
    fn limits(&self) -> (u64, u32) {
        match self {
            Self::Original {
                max_work,
                max_route_steps,
                ..
            }
            | Self::Recipe {
                max_work,
                max_route_steps,
                ..
            } => (
                max_work.unwrap_or(room_preparation::MAX_WORK),
                max_route_steps.unwrap_or(MAX_ROUTE_STEPS),
            ),
        }
    }
}

fn invariant(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}

fn handoff(owner: &str, tool: &str, arguments: Value) -> Value {
    json!({"owner":owner,"tool":tool,"arguments":arguments,
        "requires_separate_review":true,"mutation_authority_granted":false})
}

pub(super) fn execute<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    request: Request,
    maximum_output_bytes: u64,
) -> Result<Value> {
    let started = Instant::now();
    let mut check = || {
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if started.elapsed().as_millis() >= u128::from(context.budget.max_wall_millis) {
            return Err(budget("room plan exhausted its original wall allowance"));
        }
        Ok(())
    };
    check()?;
    let (maximum_work, max_route_steps) = request.limits();
    if !(1..=room_preparation::MAX_WORK).contains(&maximum_work) {
        return Err(budget("room plan max_work must be 1..1000000"));
    }
    if max_route_steps > MAX_ROUTE_STEPS {
        return Err(invalid("room plan max_route_steps exceeds the route bound"));
    }
    let (room, compilation_work, recipe, production) = match request {
        Request::Original {
            room_request,
            production,
            ..
        } => (
            room_construction_request::parse(&room_request)?,
            0,
            None,
            production,
        ),
        Request::Recipe {
            world_folder,
            site,
            room_layout,
            excluded_items,
            production,
            ..
        } => {
            let compiled = room_layout.compile(
                &world_folder,
                site,
                excluded_items,
                maximum_work,
                &mut check,
            )?;
            (
                compiled.room,
                compiled.work_units,
                Some(compiled.evidence),
                production,
            )
        }
    };
    // Explicit selections must be valid even when this source chooses an
    // earlier stage; they cannot silently become weaker fallback choices.
    if let Some(production) = &production {
        production.validate(context)?;
    }
    check()?;
    let remaining = maximum_work
        .checked_sub(compilation_work)
        .filter(|n| *n > 0)
        .ok_or_else(|| budget("room compilation exhausted the shared work allowance"))?;
    let admitted = room_excavation::bind_source(
        state,
        context,
        &room,
        remaining,
        &mut check,
        LiveMapObservation::source_digest,
    )?;
    let prepared = room_preparation::prepare_with_check(
        state,
        context,
        &room,
        admitted.map_digest,
        admitted.assessment_allowance,
        &mut check,
    )?;
    let mut total_work = compilation_work
        .checked_add(admitted.work_units)
        .and_then(|n| n.checked_add(prepared.work_units))
        .filter(|n| *n <= maximum_work)
        .ok_or_else(|| budget("room preparation exhausted the shared work allowance"))?;
    let original = room_construction_request::request(&room)?;
    let original_string = original.to_string();
    let mut blockers = prepared.blockers.iter().map(|row| json!({
        "reason":row.reason,"position":row.position,"building_native_id":row.building_native_id
    })).collect::<Vec<_>>();
    let mut status = "blocked";
    let mut selected = None;
    let mut stock = None;
    let mut delivery = None;
    let mut delivery_work = 0;
    check()?;
    match prepared.stage {
        Stage::ExistingPlacementRequiresOriginalOwner | Stage::Blocked => {}
        Stage::Excavation => {
            let layout = prepared
                .excavation
                .layout
                .as_ref()
                .ok_or_else(|| invariant("selected excavation lacks its complete residual"))?;
            match room_construction_request::excavation_request(&original, layout) {
                Ok(request) => {
                    selected = Some(handoff(
                        "dig_control",
                        "fortress.plan",
                        json!({
                            "blueprint":request.to_string()
                        }),
                    ));
                    status = "actionable";
                }
                Err(error) if error.code == ErrorCode::BudgetExceeded => {
                    blockers.push(
                        json!({"reason":"complete_original_and_residual_exceed_dig_export_capacity",
                        "original_reduced":false}),
                    );
                }
                Err(error) => return Err(error),
            }
        }
        Stage::Production | Stage::Delivery => {
            let report = prepared
                .stock
                .as_ref()
                .ok_or_else(|| invariant("room stage lacks its complete stock assessment"))?;
            let rendered = room_stock::render(
                &room,
                report,
                production.as_ref(),
                0,
                report.maximum_work,
                None,
            )?;
            if prepared.stage == Stage::Production {
                if rendered["production_request_available"] == true {
                    selected = Some(handoff(
                        "combined_production",
                        "fortress.plan",
                        json!({
                            "request":rendered["production_request"].to_string()
                        }),
                    ));
                    status = "actionable";
                } else if rendered["production_status"] == "worker_selection_required" {
                    status = "worker_selection_required";
                }
            }
            stock = Some(rendered);
            if prepared.stage == Stage::Delivery {
                let remaining = maximum_work
                    .checked_sub(total_work)
                    .filter(|n| *n > 0)
                    .ok_or_else(|| budget("no shared work remains for complete room delivery"))?;
                // The existing delivery path owns exact item selection, route
                // sequencing, native pair validation and original dependencies.
                // Every internal checkpoint also consumes this original deadline.
                let routed = super::super::semantic_query::room_delivery_with_check(
                    state,
                    context,
                    &original_string,
                    remaining,
                    max_route_steps,
                    maximum_output_bytes,
                    &mut check,
                )?;
                delivery_work = routed["work_units"]
                    .as_u64()
                    .ok_or_else(|| invariant("room delivery omitted shared work accounting"))?;
                total_work = total_work
                    .checked_add(delivery_work)
                    .filter(|n| *n <= maximum_work)
                    .ok_or_else(|| budget("complete room delivery exceeded shared work"))?;
                if routed["room_preflight"]["handoff_available"] == true {
                    let returned =
                        room_construction_request::parse(&routed["room_request"].to_string())?;
                    if returned != room || routed["plan"].is_null() {
                        return Err(invariant(
                            "room delivery changed its original or lost its plan",
                        ));
                    }
                    selected = Some(handoff(
                        "build_placement",
                        "fortress.open_session",
                        json!({
                            "furniture_plan":routed["plan"].to_string(),"room_request":original_string
                        }),
                    ));
                    status = "actionable";
                }
                delivery = Some(routed);
            }
        }
    }
    // Blocked stock still carries its complete diagnostics, but never an action.
    if stock.is_none()
        && let Some(report) = prepared.stock.as_ref()
    {
        stock = Some(room_stock::render(
            &room,
            report,
            None,
            0,
            report.maximum_work,
            None,
        )?);
    }
    check()?;
    let excavation = &prepared.excavation;
    let access = excavation.access.as_ref().map(|access| {
        json!({
            "entrance":access.entrance,"status":access.status,"all_reachable":access.established(),
            "work_units":access.work_units,"native_pathfinding_proven":false
        })
    });
    let mut out = json!({
        "schema":"dfmcp.query.result/1","kind":"room_plan",
        "assessment_schema":"dfmcp.room-preparation/1","policy":room_preparation::POLICY,
        "anchor":anchor_json(context.anchor),"source_digest":admitted.composite_digest.to_string(),
        "map_digest":admitted.map_digest.to_string(),"stage":prepared.stage.as_str(),"status":status,
        "room_intent_digest":room.digest().to_string(),
        "furniture_request_digest":room.furniture().digest().to_string(),"room_request":original,
        "blockers":blockers,"handoff_available":selected.is_some(),"handoff":selected,
        "excavation":{
            "status":excavation.status.as_str(),"assessment_digest":excavation.digest().to_string(),
            "terrain_matched":excavation.terrain.terrain_met(),"unknown":excavation.terrain.unknown(),
            "terrain_deficit_count":excavation.terrain.deficit_count(),
            "residual_target_count":excavation.residual_targets.len(),"access":access,
            "blocker_count":excavation.blocker_count,"blocker_counts":excavation.blocker_counts,
            "blockers":excavation.blockers.iter().map(|row|json!({
                "domain":row.domain,"reason":row.reason,"position":row.position
            })).collect::<Vec<_>>(),"work_units":excavation.work_units
        },
        "stock":stock,"delivery":delivery,
        "compilation_work_units":compilation_work,"source_work_units":admitted.work_units,
        "preparation_work_units":prepared.work_units,"delivery_work_units":delivery_work,
        "work_units":total_work,"maximum_work":maximum_work,"max_route_steps":max_route_steps
    });
    out["native_captures"] = json!(0);
    for flag in [
        "mutation_authority_granted",
        "native_eligibility_proven",
        "reservation_created",
        "room_completion_proven",
        "automatic_stage_execution",
    ] {
        out[flag] = json!(false);
    }
    out["interpretation"] = json!(
        "One complete original and current source select one preparation stage. Only the handoff names the next separately reviewed native action. Existing or pending placement requires its retained original owner and receipt-backed monitor; this query never infers completion or orders replacement stock for occupied original targets. After any source change, observe again and continue with the unchanged room_request."
    );
    if let Some(recipe) = recipe {
        out["room_layout"] = recipe;
    }
    let mut bytes = b"dfmcp-room-plan-query/1\0".to_vec();
    bytes.extend_from_slice(out.to_string().as_bytes());
    out["analysis_digest"] = json!(Digest32::of_bytes(&bytes).to_string());
    let maximum = context
        .budget
        .max_bytes
        .min(maximum_output_bytes)
        .min(u64::from(context.budget.max_output_tokens) * 4);
    if out.to_string().len() as u64 > maximum {
        return Err(budget(
            "complete original room plan and handoff exceed response allowance",
        ));
    }
    check()?;
    Ok(out)
}

#[cfg(test)]
#[path = "spatial_room_plan_tests.rs"]
mod tests;
