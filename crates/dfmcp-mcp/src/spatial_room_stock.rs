//! Turn a complete original room's missing furniture into a separately reviewed
//! finite stock request. This query creates no native owner, reservation or effect.
use super::{anchor_json, budget, invalid};
use crate::{room_construction_request, room_recipe_request, semantic_workforce_runtime};
use dfmcp_adapter::operations_analysis::OperationsStateView;
use dfmcp_adapter::room_intent::RoomIntent;
use dfmcp_adapter::room_stock;
use dfmcp_core::{Capability, Digest32, OperationContext, Result, RiskTier};
use dfmcp_intent::effects::MAX_DEFAULT_OBLIGATION_TICKS;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Request {
    Original {
        room_request: String,
        #[serde(default, deserialize_with = "production")]
        production: Option<Production>,
        max_work: Option<u64>,
    },
    Recipe {
        world_folder: String,
        site: u32,
        room_layout: room_recipe_request::Input,
        #[serde(default)]
        excluded_items: Vec<u32>,
        #[serde(default, deserialize_with = "production")]
        production: Option<Production>,
        max_work: Option<u64>,
    },
}

impl Request {
    fn maximum_work(&self) -> u64 {
        match self {
            Self::Original { max_work, .. } | Self::Recipe { max_work, .. } => {
                max_work.unwrap_or(room_stock::MAX_WORK)
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Production {
    expected_observation: String,
    units: Vec<String>,
    #[serde(default)]
    assign_labor: bool,
    deadline_tick: u64,
    #[serde(default = "interval")]
    poll_interval_ticks: u64,
    #[serde(default = "samples")]
    stable_samples: u32,
    #[serde(default = "maximum")]
    max_order_amount: u32,
}

fn interval() -> u64 {
    10
}
fn samples() -> u32 {
    1
}
fn maximum() -> u32 {
    100
}
pub(super) fn production<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> std::result::Result<Option<Production>, D::Error> {
    // An explicit null cannot silently discard the caller's selected review.
    Production::deserialize(decoder).map(Some)
}

impl Production {
    pub(super) fn validate(&self, context: &OperationContext) -> Result<()> {
        // Use the same closed native worker selection and timing grammar. This
        // validates the selection's shape; only native Plan can establish its
        // exact citizen observation, eligibility and current labor state.
        semantic_workforce_runtime::Request {
            expected_observation: self.expected_observation.clone(),
            units: self.units.clone(),
            labor: "CARPENTER".into(),
            enabled: self.assign_labor,
            deadline_tick: self.deadline_tick,
            poll_interval_ticks: self.poll_interval_ticks,
            stable_samples: self.stable_samples,
        }
        .validate()?;
        let span = self
            .deadline_tick
            .checked_sub(context.anchor.tick.get())
            .filter(|span| *span > 0 && *span <= MAX_DEFAULT_OBLIGATION_TICKS)
            .ok_or_else(|| {
                invalid("room production deadline must be future and within one game year")
            })?;
        if !(1..=100).contains(&self.max_order_amount)
            || self
                .poll_interval_ticks
                .checked_mul(u64::from(self.stable_samples))
                .is_none_or(|required| required > span)
        {
            return Err(invalid(
                "room production limit or complete stability horizon is invalid",
            ));
        }
        Ok(())
    }

    fn request(&self, targets: &[room_stock::StockTarget], census: Digest32) -> Result<Value> {
        let request = json!({
            "kind":"stock_targets",
            "expected_observation":self.expected_observation,
            "expected_inventory_census_digest":census.to_string(),
            "units":self.units,"labor":"CARPENTER","assign_labor":self.assign_labor,
            "quantity_policy":"available_furniture",
            "targets":targets.iter().map(|target| json!({
                "recipe":room_stock::recipe(target.kind),
                "minimum_stack_units":target.minimum_stack_units,
                "max_order_amount":self.max_order_amount
            })).collect::<Vec<_>>(),
            "deadline_tick":self.deadline_tick,
            "poll_interval_ticks":self.poll_interval_ticks,
            "stable_samples":self.stable_samples
        });
        // Never export a template that the actual production consumer rejects.
        // Parsing grants no baseline, native eligibility or mutation authority.
        let parsed =
            crate::live_production_runtime::StockTargetsRequest::parse(&request.to_string())?;
        serde_json::to_value(parsed)
            .map_err(|_| invalid("room production request serialization failed"))
    }
}

pub(super) fn execute<S: OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    request: Request,
    maximum_output_bytes: u64,
) -> Result<Value> {
    let started = Instant::now();
    let mut check = || {
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if started.elapsed().as_millis() >= u128::from(context.budget.max_wall_millis) {
            return Err(budget(
                "room stock query exhausted its original wall allowance",
            ));
        }
        Ok(())
    };
    check()?;
    let maximum_work = request.maximum_work();
    if !(1..=room_stock::MAX_WORK).contains(&maximum_work) {
        return Err(budget("room stock max_work must be 1..1000000"));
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
    if let Some(production) = &production {
        production.validate(context)?;
    }
    check()?;
    let remaining_work = maximum_work
        .checked_sub(compilation_work)
        .ok_or_else(|| budget("room recipe compilation exhausted the shared work allowance"))?;
    let report = room_stock::assess_with_check(state, context, &room, remaining_work, &mut check)?;
    let out = render(
        &room,
        &report,
        production.as_ref(),
        compilation_work,
        maximum_work,
        recipe,
    )?;
    let maximum = context
        .budget
        .max_bytes
        .min(maximum_output_bytes)
        .min(u64::from(context.budget.max_output_tokens) * 4);
    if out.to_string().len() as u64 > maximum {
        return Err(budget(
            "complete room stock result and original exceed response allowance",
        ));
    }
    check()?;
    Ok(out)
}

/// Render an already checked stock assessment without renewing its source scan,
/// matching work or native authority. The coordinator uses this same handoff.
pub(super) fn render(
    room: &RoomIntent,
    report: &room_stock::Report,
    production: Option<&Production>,
    compilation_work: u64,
    maximum_work: u64,
    recipe: Option<Value>,
) -> Result<Value> {
    let original = room_construction_request::request(room)?;
    let work_units = report
        .work_units
        .checked_add(compilation_work)
        .filter(|work| *work <= maximum_work)
        .ok_or_else(|| budget("complete room stock work exceeds the shared allowance"))?;
    let cap = production.map_or(100, |production| production.max_order_amount);
    let limited = report.rows.iter().any(|row| row.additional_needed > cap);
    let targets_available = report.proposal_available() && !limited;
    let production_request = match production {
        Some(production) if targets_available => {
            Some(production.request(&report.targets, report.inventory_census_digest)?)
        }
        _ => None,
    };
    let mut blockers: Vec<Value> = report
        .blockers
        .iter()
        .map(|blocker| {
            json!({
                "reason":blocker.as_str(),"kind":blocker.kind().map(|kind| kind.as_str())
            })
        })
        .collect();
    if limited {
        for row in &report.rows {
            if row.additional_needed > cap {
                blockers.push(json!({"reason":"finite_order_limit_exceeded",
                    "kind":row.kind.as_str(),"additional_needed":row.additional_needed,
                    "max_order_amount":cap}));
            }
        }
    }
    let shortage = report.rows.iter().any(|row| row.additional_needed > 0);
    let status = if limited { "blocked" } else { report.status() };
    let production_status = if !shortage {
        "not_needed"
    } else if !targets_available {
        "blocked"
    } else if production_request.is_some() {
        "ready_for_separate_review"
    } else {
        "worker_selection_required"
    };
    let mut out = json!({
        "schema":"dfmcp.query.result/1","kind":"room_stock",
        "assessment_schema":"dfmcp.room-stock-assessment/1",
        "policy":room_stock::POLICY,"anchor":anchor_json(report.anchor),
        "source_digest":report.source_digest.to_string(),
        "inventory_source_digest":report.inventory_source_digest.to_string(),
        "inventory_source_domain":"complete_native_operations/1.3_plugin_local",
        "inventory_census_digest":report.inventory_census_digest.to_string(),
        "inventory_census_domain":"dfmcp-operations-census-1.3",
        "room_intent_digest":report.room_intent_digest.to_string(),
        "furniture_request_digest":report.furniture_request_digest.to_string(),
        "assessment_digest":report.analysis_digest.to_string(),
        "status":status,"production_status":production_status,"paused":report.paused,
        "quantity_policy":"available_furniture",
        "supply_policy":dfmcp_adapter::furniture_supply::SUPPLY_POLICY,
        "rows":report.rows.iter().map(|row| json!({
            "kind":row.kind.as_str(),"recipe":room_stock::recipe(row.kind),
            "required_slots":row.required_slots,"available_units":row.available_units,
            "maximum_assignable":row.maximum_assignable,"additional_needed":row.additional_needed,
            "minimum_stack_units":row.target_units,"constrained":row.constrained,
            "matching_jobs":row.matching_jobs
        })).collect::<Vec<_>>(),
        "blockers":blockers,
        "production_targets_available":targets_available,
        "production_targets":if targets_available {
            report.targets.iter().map(|target| json!({
                "recipe":room_stock::recipe(target.kind),"minimum_stack_units":target.minimum_stack_units,
                "max_order_amount":cap
            })).collect::<Vec<_>>()
        } else { Vec::new() },
        "production_request_available":production_request.is_some(),
        "production_request":production_request,
        "production_tool":"fortress.plan","production_argument":"request",
        "room_request":original,
        "source_records":report.source_records,"source_bytes":report.source_bytes,
        "work_units":work_units,"maximum_work":maximum_work
    });
    // Keep the structured payload below the crate's ordinary macro recursion
    // limit. These metadata fields retain the same values and canonical bytes.
    out["native_captures"] = json!(0);
    for flag in [
        "mutation_authority_granted",
        "native_eligibility_proven",
        "worker_selection_verified",
        "production_attribution_proven",
        "terrain_checked",
        "routes_checked",
        "future_output_compatibility_proven",
        "reservation_created",
        "room_completion_proven",
    ] {
        out[flag] = json!(false);
    }
    out["interpretation"] = json!(
        "Each type uses distinct matching under the original item, material, subtype, same-level distance and exclusion constraints. The finite target is the complete available-furniture baseline plus the missing pieces. Production is a separate stock subgoal; its completion does not prove this room. Native Plan must reacquire the exact inventory census, preserve its independent source identity and verify selected workers, workshop, inputs and the native order queue. After production or other source changes, observe again and route every furnishing for the unchanged room_request before separately reviewed placement and whole-room completion."
    );
    if let Some(recipe) = recipe {
        out["room_layout"] = recipe;
        out["compilation_work_units"] = json!(compilation_work);
        out["assessment_work_units"] = json!(report.work_units);
    }
    // The assessment identity covers stock reasoning. The query identity also
    // binds explicit worker/timing choices, the cap and complete handoff bytes.
    let mut bytes = b"dfmcp-room-stock-query/1\0".to_vec();
    bytes.extend_from_slice(out.to_string().as_bytes());
    out["analysis_digest"] = json!(Digest32::of_bytes(&bytes).to_string());
    Ok(out)
}

#[cfg(test)]
#[path = "spatial_room_stock_tests.rs"]
mod tests;
