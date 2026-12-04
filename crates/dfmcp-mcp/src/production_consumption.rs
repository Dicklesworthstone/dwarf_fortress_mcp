//! Fixed consumption-aware quota compiler for the reference laboratory.
//!
//! The source records the compiler generation. Historical requests without it
//! retain their exact stock-only program. New candidates reserve enough output
//! for known population consumption through their complete sealed horizon,
//! then recompute service and dependency time until that reserve is stable.
//! These are bounded predictions, never observed stock or completion evidence.

use super::*;

const MAX_CONSUMPTION_ROUNDS: u32 = 64;

pub(super) struct ConsumptionModel {
    living: u64,
    metabolism_ticks: u64,
}

fn unavailable(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::PreconditionsFailed, message)
}

fn exhausted(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}

/// All production consumers inspect the same bounded source universe, including
/// goal custody and remaining-reserve discovery. Check cardinalities before
/// canonical hashing or complete-domain scans can consume work.
pub(super) fn inspect_bound(snapshot: &WorldSnapshot) -> Result<()> {
    if snapshot.graph.entities.len() > MAX_PRODUCTION_SETUP_ENTITIES
        || snapshot.graph.edges.len() > MAX_PRODUCTION_SETUP_ENTITIES
        || snapshot.graph.chunks.len() > MAX_PRODUCTION_SETUP_ENTITIES
        || snapshot.graph.events.len() > MAX_PRODUCTION_SETUP_ENTITIES
    {
        return Err(exhausted(
            "production planning exceeds its bounded complete-source inspection",
        ));
    }
    Ok(())
}

/// Qualify the inventory identity and the complete physical population domain
/// before choosing any stock or consumption clock. Canonical v1 bytes encode
/// record IDs and kind names, not lookup keys or the named-kind discriminant;
/// a hash alone therefore cannot prevent one consumer from disappearing or
/// another inventory from becoming the first ledger in iteration order.
///
/// This shares the reference timeline's structural admission. It intentionally
/// does not demand `alive` or metabolism facts: current output truth needs only
/// qualified output fields, while consumption predictions additionally require
/// the complete population and metabolism values in `ConsumptionModel`.
pub(super) fn qualified_stock_ledger(snapshot: &WorldSnapshot) -> Result<&EntityRecord> {
    inspect_bound(snapshot)?;
    let mut ledger = None;
    for (id, record) in &snapshot.graph.entities {
        if *id != record.id || *id == EntityId::NIL || record.generation == 0 {
            return Err(unavailable(
                "production source requires matching nonzero entity identities and positive generations",
            ));
        }
        if let EntityKind::Other(kind) = &record.kind {
            if matches!(
                kind.as_str(),
                "unit" | "building" | "work_order" | "creature"
            ) {
                return Err(unavailable(format!(
                    "production population and stock require canonical physical entity kinds; entity {} aliases {kind:?}",
                    record.id.get(),
                )));
            }
            if kind == effects::STOCK_LEDGER_KIND && ledger.replace(record).is_some() {
                return Err(unavailable(
                    "production source requires one unambiguous original stock ledger",
                ));
            }
        }
    }
    for (id, record) in &snapshot.graph.edges {
        if *id != record.id || id.get() == 0 {
            return Err(unavailable(
                "production source requires matching nonzero edge identities",
            ));
        }
    }
    ledger.ok_or_else(|| {
        unavailable("production source requires its original qualified stock ledger")
    })
}

impl ConsumptionModel {
    pub(super) fn capture(snapshot: &WorldSnapshot) -> Result<Self> {
        let ledger = qualified_stock_ledger(snapshot)?;
        let mut living = 0u64;
        for unit in snapshot.graph.entities.values() {
            if unit.kind != EntityKind::Unit {
                continue;
            }
            match production_fact(unit, "alive", snapshot.tick) {
                Some(Value::Bool(true)) => living += 1,
                Some(Value::Bool(false)) => {}
                _ => {
                    return Err(unavailable(format!(
                        "consumption planning requires source-qualified alive status for unit {}; an unknown population cannot establish reserve demand",
                        unit.id.get(),
                    )));
                }
            }
        }
        let Some(Value::U64(metabolism_ticks)) =
            production_fact(ledger, effects::METABOLISM_TICKS_FIELD, snapshot.tick)
        else {
            return Err(unavailable(
                "consumption planning requires source-qualified metabolism_ticks; world tick alone does not establish the next drink or meal boundary",
            ));
        };
        Ok(Self {
            living,
            metabolism_ticks: *metabolism_ticks,
        })
    }

    pub(super) fn allowance(&self, item: &str, horizon: u64) -> Result<u64> {
        if is_carpentry_output(item) || matches!(item, "WOOD" | "PLANT") {
            return Ok(0);
        }
        let interval = match item {
            "DRINK" => effects::DRINK_INTERVAL_TICKS,
            "FOOD" => effects::FOOD_INTERVAL_TICKS,
            _ => {
                return Err(invalid(
                    "consumption planning escaped its registered recipes",
                ));
            }
        };
        let after = self.metabolism_ticks.checked_add(horizon).ok_or_else(|| {
            exhausted("consumption planning would overflow the observed metabolism clock")
        })?;
        // Reference effects settle same-tick production before metabolism.
        // Counting that boundary conservatively reserves its entire demand.
        let rounds = after / interval - self.metabolism_ticks / interval;
        rounds.checked_mul(self.living).ok_or_else(|| {
            exhausted("consumption planning would overflow the bounded population demand")
        })
    }
}

pub(super) fn compile(
    request: &ProductionRequest,
    snapshot: &WorldSnapshot,
) -> Result<ProductionCompilation> {
    inspect_bound(snapshot)?;
    let mut targets = request.quotas.clone();
    // This first candidate preserves the ordinary "nothing to produce" result
    // when every original quota is already met. There is no implicit perpetual
    // maintenance objective, background work or newly invented horizon.
    let mut candidate = request.compile_targets(snapshot, &targets, true)?;
    let model = ConsumptionModel::capture(snapshot)?;
    for round in 1..=MAX_CONSUMPTION_ROUNDS {
        let horizon = candidate.workload.horizon_ticks(&candidate.actions)?;
        let mut next = targets.clone();
        for (item, minimum) in &request.quotas {
            let target = model
                .allowance(item, horizon)?
                .checked_add(u64::from(*minimum))
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| {
                    exhausted("consumption reserve exceeds the compiler's exact u32 quantity bound")
                })?;
            // Retain an earlier conservative target if adding a second job
            // changes the selected staffing/dependency program. Never cycle
            // between programs or silently reduce an already budgeted reserve.
            let previous = next
                .get_mut(item)
                .ok_or_else(|| invalid("consumption planning lost an original quota"))?;
            *previous = (*previous).max(target);
        }
        if next == targets {
            candidate.consumption_horizon = Some(horizon);
            annotate(
                request,
                snapshot,
                &model,
                &targets,
                horizon,
                round,
                &mut candidate,
            )?;
            return Ok(candidate);
        }
        targets = next;
        if round < MAX_CONSUMPTION_ROUNDS {
            candidate = request.compile_targets(snapshot, &targets, true)?;
        }
    }
    Err(exhausted(
        "consumption-aware planning did not establish a stable reserve within 64 bounded rounds; this conservative model cannot establish this plan, not that every possible production strategy is infeasible",
    ))
}

/// Budget an explicitly requested reserve without turning it into an action
/// deadline or a promise of continuous maintenance. The original stock minima
/// remain the terminal goal; the extra stock is a predicted planning quantity.
/// This is a distinct compiler so historical source keeps its exact program.
pub(super) fn compile_reserve(
    request: &ProductionRequest,
    snapshot: &WorldSnapshot,
) -> Result<ProductionCompilation> {
    let requested_tick = request
        .reserve_until_tick
        .ok_or_else(|| invalid("reserve planning requires reserve_until_tick"))?;
    let reserve_ticks = requested_tick
        .checked_sub(snapshot.tick.0)
        .filter(|ticks| *ticks > 0)
        .ok_or_else(|| {
            invalid("reserve_until_tick must be strictly after the current source game tick; an expired original horizon cannot be extended by replay")
        })?;
    if reserve_ticks > effects::MAX_DEFAULT_OBLIGATION_TICKS {
        return Err(exhausted(
            "reserve_until_tick exceeds the bounded one-game-year planning horizon",
        ));
    }
    let model = ConsumptionModel::capture(snapshot)?;
    // Seed demand with the explicit horizon BEFORE lowering. Otherwise the
    // historical no-work refusal would hide consumption that will exhaust a
    // currently satisfied quota later in the requested interval.
    let mut targets = reserve_targets(request, &model, reserve_ticks, &request.quotas)?;
    let mut candidate = request.compile_targets(snapshot, &targets, true)?;
    for round in 1..=MAX_CONSUMPTION_ROUNDS {
        let work_ticks = candidate.workload.horizon_ticks(&candidate.actions)?;
        let horizon = work_ticks.max(reserve_ticks);
        let next = reserve_targets(request, &model, horizon, &targets)?;
        if next == targets {
            // Only the actual program's default service/dependency horizon is
            // sealed into obligations. A far-future reserve must not let an
            // otherwise stalled short action remain active for an extra year.
            candidate.consumption_horizon = Some(work_ticks);
            // Earlier reserve requests with a false original goal already
            // produced valid plans. Keep those exact bytes; only an already
            // established original goal needs this new typed admission rule.
            if dfmcp_world::PredicateEvidence::laboratory(snapshot)?
                .establishes(&candidate.terminal)?
            {
                candidate.satisfied_goal_reserve_until = Some(GameTick(requested_tick));
            }
            annotate(
                request,
                snapshot,
                &model,
                &targets,
                horizon,
                round,
                &mut candidate,
            )?;
            let work_end = snapshot
                .tick
                .checked_add(work_ticks)
                .ok_or_else(|| exhausted("production work horizon overflows the game clock"))?;
            let report = &mut candidate.analysis["consumption"];
            report["planner"] = json!("consumption_reserve_v1");
            report["method"] = json!("monotone_reserve_through_work_and_explicit_horizon");
            report["reserve_until_tick"] = json!(requested_tick);
            report["reserve_horizon_ticks"] = json!(reserve_ticks);
            report["work_completion_horizon_ticks"] = json!(work_ticks);
            report["work_completion_horizon_tick"] = json!(work_end.0);
            report["requested_tick_is_action_deadline"] = json!(false);
            report["continuous_maintenance_proven"] = json!(false);
            report["reserve_stock_is_planning_target"] = json!(true);
            return Ok(candidate);
        }
        targets = next;
        if round < MAX_CONSUMPTION_ROUNDS {
            candidate = request.compile_targets(snapshot, &targets, true)?;
        }
    }
    Err(exhausted(
        "explicit consumption reserve did not converge within 64 bounded rounds; this conservative model cannot establish this plan, not that every possible production strategy is infeasible",
    ))
}

pub(super) fn reserve_targets(
    request: &ProductionRequest,
    model: &ConsumptionModel,
    horizon: u64,
    previous: &BTreeMap<String, u32>,
) -> Result<BTreeMap<String, u32>> {
    let mut targets = previous.clone();
    for (item, minimum) in &request.quotas {
        let target = model
            .allowance(item, horizon)?
            .checked_add(u64::from(*minimum))
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| {
                exhausted("explicit consumption reserve exceeds the exact u32 quantity bound")
            })?;
        let previous = targets
            .get_mut(item)
            .ok_or_else(|| invalid("reserve planning lost an original quota"))?;
        *previous = (*previous).max(target);
    }
    Ok(targets)
}

pub(super) fn annotate(
    request: &ProductionRequest,
    snapshot: &WorldSnapshot,
    model: &ConsumptionModel,
    targets: &BTreeMap<String, u32>,
    horizon: u64,
    rounds: u32,
    candidate: &mut ProductionCompilation,
) -> Result<()> {
    let rows = candidate.analysis["requirements"]
        .as_array_mut()
        .ok_or_else(|| invalid("consumption planning lost its resource report"))?;
    for row in rows {
        let item = row["item"]
            .as_str()
            .ok_or_else(|| invalid("consumption planning lost its resource identity"))?
            .to_owned();
        let minimum = match request.quotas.get(&item) {
            Some(minimum) => *minimum,
            None if matches!(item.as_str(), "WOOD" | "PLANT") => 0,
            None => {
                return Err(invalid(
                    "consumption report contains an unrequested resource",
                ));
            }
        };
        let target = match targets.get(&item) {
            Some(target) => *target,
            None if matches!(item.as_str(), "WOOD" | "PLANT") => 0,
            None => return Err(invalid("consumption report lost its planning stock target")),
        };
        row["minimum_stock"] = json!(minimum);
        row["planning_stock_target"] = json!(target);
        row["consumption_allowance"] = json!(target - minimum);
        row["predicted_consumption_through_horizon"] = json!(model.allowance(&item, horizon)?);
        if item == "PLANT" {
            row["role"] = json!("raw_recipe_input");
            row["input_budget_includes_output_reserves"] = json!(true);
        }
    }
    let end = snapshot
        .tick
        .checked_add(horizon)
        .ok_or_else(|| exhausted("consumption planning would overflow the game-tick horizon"))?;
    candidate.analysis["consumption"] = json!({
        "epistemic_state": "predicted",
        "planner": "consumption_aware_v1",
        "method": "monotone_reserve_through_complete_sealed_obligation_horizon",
        "source_state_hash": snapshot.state_hash.to_hex(),
        "source_tick": snapshot.tick.0,
        "observed_living_population": model.living,
        "observed_metabolism_ticks": model.metabolism_ticks,
        "drink_interval_ticks": effects::DRINK_INTERVAL_TICKS,
        "food_interval_ticks": effects::FOOD_INTERVAL_TICKS,
        "planning_horizon_ticks": horizon,
        "planning_horizon_tick": end.0,
        "fixed_point_rounds": rounds,
        "maximum_rounds": MAX_CONSUMPTION_ROUNDS,
        "future_output_counted_as_stock": false,
        "original_terminal_quotas_preserved": true,
        "completion_guaranteed": false,
        "assumptions": "reference recipe yields and observed population/capacity; queued service and prerequisite deadlines are included; current workers/workshops remain available, foreground observations release dependencies and verify work by their sealed deadlines, and no new competing work or population arrives; scheduled changes and interference can invalidate this prediction",
    });
    Ok(())
}
