//! One original labor -> finite-order plan, owned by one development session.
//! Native effect and durable frontier decisions remain in their existing owners.
use crate::{semantic_work_order_runtime as orders, semantic_workforce_runtime as workforce};
use dfmcp_adapter::LiveObservationCapsule;
use dfmcp_adapter::build_placement::journal::BuildMode;
use dfmcp_adapter::live_dispatch::durable::{self, Coordinator, Phase};
use dfmcp_adapter::live_production::{
    self, Executor, ExistingLaborProjection, ExistingLaborRequirement, ProductionLayout,
    SelectedParentGoalProgress, SelectedWorkOrderGoalMonitor, WorkforceFactory,
};
use dfmcp_adapter::live_projection::{LiveWorldProjection, project_live_capsule};
use dfmcp_adapter::live_routing::LiveRoutingEvidence;
use dfmcp_adapter::plan_archive::{create_private_plan_archive, open_private_plan_archive};
use dfmcp_adapter::semantic_work_orders::SemanticWorkOrderSession;
use dfmcp_adapter::semantic_workforce::SemanticWorkforceSession;
use dfmcp_adapter::workforce_control::WorkforceCapture;
use dfmcp_adapter::workforce_control::journal::WorkforceBinding;
use dfmcp_adapter::workforce_control::rpc::WorkforceSource;
use dfmcp_core::{
    Capability, CapabilityGrant, CapabilityScope, Digest32, GameTick, ObservationCursor,
    OperationContext, RequestId, Result, RiskTier, SessionId, StateAnchor, WorkBudget,
};
use dfmcp_intent::plan_archive::PlanArchiveSeal;
use dfmcp_intent::{Action, PreparedPlan};
use dfmcp_world::{EvidencePolicy, PredicateEvidence};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

mod choices;
mod clock;
pub(crate) mod clock_guidance;
mod config;
mod custody;
mod existing_labor_portfolio_request;
mod existing_labor_request;
mod goals;
mod input_binding;
mod input_config;
mod input_supply;
#[cfg(test)]
#[path = "live_production_runtime/input_supply_tests.rs"]
mod input_supply_tests;
mod inspection;
mod inventory_clock;
mod manager_config;
mod manager_prerequisite;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "live_production_runtime/manager_prerequisite_tests.rs"]
mod manager_prerequisite_tests;
mod planning_inspection;
mod portfolio;
mod portfolio_request;
mod prerequisite_binding;
mod project;
mod project_goal;
mod project_stock_clock;
pub(crate) mod project_stock_watch;
pub(crate) use project_stock_clock::StockWatchClockBasis;
pub(crate) mod inventory_quantity_policy;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "live_production_runtime/project_publication_runtime_tests.rs"]
mod project_publication_runtime_tests;
mod request;
mod review;
mod stock_goal_continuation;
mod stock_target;
mod stock_target_binding;
mod stock_target_request;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "live_production_runtime/stock_target_tests.rs"]
mod stock_target_tests;
mod stock_target_watch;
mod stock_targets;
mod stock_targets_binding;
mod stock_targets_request;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "live_production_runtime/stock_targets_tests.rs"]
mod stock_targets_tests;
mod stock_targets_watch;
mod workshop_binding;
mod workshop_config;
mod workshop_parent;
mod workshop_prerequisite;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "live_production_runtime/workshop_prerequisite_tests.rs"]
mod workshop_prerequisite_tests;
pub(crate) use choices::ObserveRequest;
use clock::ProductionClock;
pub(crate) use config::{Config, ProjectProductionIntent};
use custody::{GuardedEvidence, SharedCustody};
pub(crate) use existing_labor_portfolio_request::ExistingLaborPortfolioRequest;
pub(crate) use existing_labor_request::ExistingLaborRequest;
use input_supply::{PlanInputs, SharedInputSupply};
pub(crate) use inspection::InspectionRequest;
use inspection::InspectionSource;
use inventory_clock::ProductionInventoryClock;
use manager_prerequisite::SharedManager;
use orders::Shell as OrderShell;
use orders::inventory_baseline::{self, InventoryBaselines};
use planning_inspection::PlanningInspection;
use portfolio::PortfolioState;
pub(crate) use portfolio_request::PortfolioRequest;
use prerequisite_binding::Origins;
pub(crate) use project::ProjectStockGoal;
pub(crate) use request::Request;
use stock_goal_continuation::StockGoalContinuation;
pub(crate) use stock_goal_continuation::StockGoalContinuationRequest;
use stock_target::{SharedStockTarget, StockTargetNoWork};
pub(crate) use stock_target_request::StockTargetRequest;
use stock_targets::SharedStockTargets;
pub(crate) use stock_targets_request::StockTargetsRequest;
use stock_targets_watch::StockTargetsNoWork;
pub(crate) use workforce::Mode;
use workforce::Shell as WorkforceShell;
use workforce::{denied, digest, exhausted, invalid};
use workshop_prerequisite::SharedWorkshop;

pub(crate) const MAX_BYTES: u64 = 32 * 1024 * 1024 * 1024;
pub(crate) const MAX_WALL_MILLIS: u64 = 60_000;
pub(crate) const MAX_OUTPUT_TOKENS: u32 = 32_768;
const MIB: u64 = 1024 * 1024;
const MAX_FRONTIER_BYTES: u64 = 2 * 1024 * MIB;
const WORKSHOP_CUSTODY_READ_BYTES: u64 = 768 * MIB;
const WORKSHOP_CUSTODY_DISPATCH_BYTES: u64 = 2 * 1024 * MIB;
// Ten read checks or thirteen dispatch checks can retain both independent
// prerequisites. Dispatch also repeats each fresh prerequisite at six edges.
const MANAGER_CUSTODY_READ_BYTES: u64 = 1152 * MIB;
const MANAGER_CUSTODY_DISPATCH_BYTES: u64 = 2304 * MIB;
type W = workforce::native::NativeShell;
type O = orders::native::NativeShell;
type File = dfmcp_adapter::build_placement::journal::private_file::PrivateBuildFile;
type Labor =
    SemanticWorkforceSession<<W as WorkforceShell>::Journal, <W as WorkforceShell>::Association>;
type Order = SemanticWorkOrderSession<
    <O as OrderShell>::Journal,
    <O as OrderShell>::Association,
    <O as OrderShell>::Native,
>;
struct Factory {
    shell: W,
    custody: SharedCustody,
    original_anchor: StateAnchor,
}
impl WorkforceFactory for Factory {
    type Source = <W as WorkforceShell>::Native;
    fn connect(
        &mut self,
        binding: &WorkforceBinding,
        c: &OperationContext,
    ) -> Result<Self::Source> {
        self.shell.check_environment()?;
        self.shell.native(binding, c)
    }
    fn existing_labor_policy(
        &mut self,
        projection: &ExistingLaborProjection,
        c: &OperationContext,
    ) -> Result<EvidencePolicy> {
        self.shell.check_environment()?;
        if projection.original_anchor() != self.original_anchor {
            return Err(denied(
                "existing labor policy belongs to another original plan anchor",
            ));
        }
        // At preparation the independent workforce projection has the original
        // cursor and its own hash. It is not a replacement canonical world.
        // Verify immutable private custody at its original anchor and current
        // authority tick, while the policy remains scoped to the real projection.
        let mut custody_context = c.clone();
        if c.anchor.cursor == self.original_anchor.cursor {
            custody_context.anchor = self.original_anchor;
            custody_context.anchor.tick = c.anchor.tick.max(self.original_anchor.tick);
        }
        self.custody.verify(&custody_context)?;
        self.shell.acceptance().existing_labor(projection, c)
    }
}
type Execution = Executor<
    <W as WorkforceShell>::Journal,
    <W as WorkforceShell>::Association,
    <O as OrderShell>::Journal,
    <O as OrderShell>::Association,
    <O as OrderShell>::Native,
    GuardedEvidence<workforce::native::NativeEvidence>,
    Factory,
>;

struct Work {
    context: OperationContext,
    until: Instant,
    bytes: u64,
}

#[cfg(test)]
#[path = "live_production_runtime/budget_tests.rs"]
mod budget_tests;
impl Work {
    fn new(c: &OperationContext) -> Result<Self> {
        c.budget.validate()?;
        Ok(Self {
            context: c.clone(),
            bytes: c.budget.max_bytes,
            until: Instant::now()
                .checked_add(Duration::from_millis(c.budget.max_wall_millis))
                .ok_or_else(|| exhausted("combined deadline overflow"))?,
        })
    }
    fn current(&self) -> Result<OperationContext> {
        let left = self
            .until
            .checked_duration_since(Instant::now())
            .filter(|v| v.as_millis() > 0)
            .ok_or_else(|| exhausted("combined operation deadline expired"))?;
        let mut c = self.context.clone();
        c.budget.max_wall_millis =
            u64::try_from(left.as_millis()).map_err(|_| exhausted("combined deadline overflow"))?;
        c.budget.max_bytes = self.bytes;
        Ok(c)
    }
    fn take(&mut self, amount: u64) -> Result<OperationContext> {
        let mut c = self.current()?;
        self.bytes = self
            .bytes
            .checked_sub(amount)
            .ok_or_else(|| exhausted("combined byte-work exhausted"))?;
        c.budget.max_bytes = amount;
        Ok(c)
    }
    fn rest(&mut self, ceiling: u64) -> Result<OperationContext> {
        self.take(self.bytes.min(ceiling))
    }
    fn narrow(&self, reserved: &OperationContext) -> Result<OperationContext> {
        let mut current = reserved.clone();
        current.anchor = self.context.anchor;
        current.budget.max_wall_millis = current
            .budget
            .max_wall_millis
            .min(self.current()?.budget.max_wall_millis);
        Ok(current)
    }
}

struct Basis {
    capsule: LiveObservationCapsule,
    projection: LiveWorldProjection,
    seal: Digest32,
    choices: Option<Value>,
    existing_labor_capture: Option<WorkforceCapture>,
}

pub(crate) struct Runtime {
    config: Config,
    mode: Mode,
    session: SessionId,
    request: u128,
    budget: WorkBudget,
    anchor: StateAnchor,
    observation_tick_floor: GameTick,
    planning_inspection: PlanningInspection,
    opening_labor: bool,
    opening_orders: bool,
    opening_clock: bool,
    clock: Option<ProductionClock>,
    clock_invalidates_goal: bool,
    clock_review: Option<Digest32>,
    opening_inventory_clock: bool,
    inventory_clock: Option<ProductionInventoryClock>,
    inventory_clock_invalidates_goal: bool,
    inventory_clock_review: Option<Digest32>,
    parts: Option<(Labor, Order)>,
    execution: Option<Execution>,
    frontier: Option<Coordinator<File>>,
    custody: Option<SharedCustody>,
    workshop: Option<SharedWorkshop>,
    manager: Option<SharedManager>,
    input_supply: Option<SharedInputSupply>,
    stock_target: Option<SharedStockTarget>,
    stock_target_no_work: Option<StockTargetNoWork>,
    stock_targets: Option<SharedStockTargets>,
    stock_targets_no_work: Option<StockTargetsNoWork>,
    retained_project_stock_watch: Option<project_stock_watch::Checkpoint>,
    original: Option<PreparedPlan>,
    layout: Option<ProductionLayout>,
    seal: Option<PlanArchiveSeal>,
    identity_digest: Option<Digest32>,
    basis: Option<Basis>,
    workforce_journal: Digest32,
    order_journal: Digest32,
    initialization_failed: bool,
    parent_frontier_uncertain: bool,
    fenced: bool,
    goal_monitor: Option<SelectedWorkOrderGoalMonitor<File>>,
    goal_history_present: bool,
    goal_current_withdrawn: bool,
    parent_goal: Option<SelectedParentGoalProgress>,
    inspection_source: Option<InspectionSource>,
    portfolio: Option<PortfolioState>,
    portfolio_sample: Option<live_production::SelectedParentGoalResult>,
}

pub(crate) struct View {
    value: Value,
}
impl View {
    pub(crate) fn to_json(&self) -> Value {
        self.value.clone()
    }
}

fn build_mode(mode: Mode) -> BuildMode {
    match mode {
        Mode::Control => BuildMode::Control,
        Mode::Reconcile => BuildMode::Recover,
        Mode::Offline => BuildMode::Offline,
    }
}
fn order_mode(mode: Mode) -> orders::Mode {
    match mode {
        Mode::Control => orders::Mode::Control,
        Mode::Reconcile => orders::Mode::Reconcile,
        Mode::Offline => orders::Mode::Offline,
    }
}
fn host_plan(plan: &PreparedPlan) -> Result<ProductionLayout> {
    ProductionLayout::from_plan(plan)
}
fn observation_seal(
    capsule: &LiveObservationCapsule,
    projection: &LiveWorldProjection,
) -> Digest32 {
    let mut bytes = b"dfmcp-combined-production-observation/1\0".to_vec();
    bytes.extend_from_slice(capsule.content_digest.as_bytes());
    bytes.extend_from_slice(projection.snapshot.state_hash.as_bytes());
    bytes.extend_from_slice(&projection.snapshot.cursor.epoch.to_be_bytes());
    bytes.extend_from_slice(&projection.snapshot.cursor.sequence.to_be_bytes());
    Digest32::of_bytes(&bytes)
}
pub(crate) fn anchor_json(a: StateAnchor) -> Value {
    json!({"fortress_id":a.fortress_id.get().to_string(),"epoch":a.cursor.epoch,
        "sequence":a.cursor.sequence,"tick":a.tick.get(),"state_hash":a.state_hash.to_hex()})
}
fn frontier_json(v: &durable::View) -> Value {
    json!({"journal_id":v.recovery.journal_id.to_hex(),"head":v.recovery.head.to_hex(),
        "authority_tick_floor":v.high_tick,"all_applied":v.all_applied(),
        "needs_reconciliation":v.needs_reconciliation(),"next_ready":v.next_ready.map(|s|s.get()),
        "review":v.review.as_ref().map(|r|json!({"step_id":r.step.get(),"family":r.family.protocol(),
            "paired_seal":r.seal.to_hex(),"preparation_digest":r.preparation.digest.to_hex()})),
        "entries":v.entries.iter().map(|e|json!({"step_id":e.step.get(),"family":e.family.protocol(),
            "idempotency_key":e.idempotency_key,"depends_on":e.depends_on.iter().map(|s|s.get()).collect::<Vec<_>>(),
            "phase":e.phase.as_str(),"dispatch_attempted":e.dispatch_attempted,
            "preparation_digest":e.preparation.map(|p|p.digest.to_hex()),
            "receipt_digest":e.receipt.map(|r|r.digest.to_hex())})).collect::<Vec<_>>()})
}
fn plan_json(plan: &PreparedPlan) -> Value {
    json!({"plan_digest":plan.digest.to_hex(),"intent_id":plan.intent_id.to_string(),
        "anchor":anchor_json(plan.anchor),"summary":plan.summary,"expires_at_tick":plan.expires_at_tick.get(),
        "terminal":crate::lab_world::predicate_json(&plan.terminal_condition),
        "steps":plan.steps.iter().map(|s|{
            let action = match &s.action {
                Action::SetLabor {units,labor,enabled} => json!({"kind":"set_labor","units":units.iter().map(|u|u.get().to_string()).collect::<Vec<_>>(),"labor":labor,"enabled":enabled}),
                Action::CreateWorkOrder {name,job_token,amount,..} => json!({"kind":"create_work_order","name":name,"job_token":job_token,"amount":amount}),
                _ => json!({"kind":"unsupported"}),
            };
            json!({"step_id":s.id.get(),"key":s.idempotency_key,"action":action,
                "depends_on":s.depends_on.iter().map(|d|d.get()).collect::<Vec<_>>(),
                "preconditions":s.preconditions.iter().map(crate::lab_world::predicate_json).collect::<Vec<_>>(),
                "postconditions":s.postconditions.iter().map(crate::lab_world::predicate_json).collect::<Vec<_>>(),
                "obligation":s.obligation.as_ref().map(|o|json!({"deadline_tick":o.deadline_tick.get(),"poll_interval_ticks":o.poll_interval_ticks,"stable_samples":o.stable_for_observations}))})
        }).collect::<Vec<_>>()})
}

impl Runtime {
    pub(crate) fn open(
        config: Config,
        mode: Mode,
        session: SessionId,
        budget: WorkBudget,
    ) -> Result<Self> {
        Self::open_reserved(config, mode, session, budget, budget, 0)
    }
    fn open_reserved(
        config: Config,
        mode: Mode,
        session: SessionId,
        budget: WorkBudget,
        opening_budget: WorkBudget,
        authority_tick_floor: u64,
    ) -> Result<Self> {
        config.current()?;
        budget.validate()?;
        if session == SessionId::NIL
            || budget.max_bytes > MAX_BYTES
            || budget.max_wall_millis > MAX_WALL_MILLIS
            || !(1..=5).contains(&budget.max_actions)
            || budget.max_entities < 4096
            || budget.max_output_tokens > MAX_OUTPUT_TOKENS
            || budget.max_game_ticks > 1200
            || (config.clock.is_none()
                && config.inventory_clock.is_none()
                && budget.max_game_ticks != 0)
        {
            return Err(exhausted(
                "combined runtime requires one to five actions, 4096 entities and at most 1200 independently configured clock ticks",
            ));
        }
        let opening_labor = mode == Mode::Control && config.workforce.labor_enabled();
        let opening_orders = mode == Mode::Control && config.orders.production_enabled();
        let opening_clock = mode == Mode::Control && config.orders.clock_enabled();
        let opening_inventory_clock =
            mode == Mode::Control && config.orders.inventory_clock_enabled();
        if config.initialize && (!opening_labor || !opening_orders) {
            return Err(denied(
                "initializing both native custodians requires both explicit family authorities",
            ));
        }
        let anchor = config.recovery.map(|r| r.anchor).unwrap_or(StateAnchor {
            fortress_id: config.workforce.acceptance().fortress(),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(0),
            state_hash: Digest32::ZERO,
        });
        let observation_tick_floor = GameTick(
            config
                .recovery
                .map_or(anchor.tick.get(), |r| {
                    anchor.tick.get().max(r.frontier.authority_tick_floor)
                })
                .max(authority_tick_floor)
                .max(
                    config
                        .project_recovery
                        .map_or(0, |r| r.observation_tick_floor),
                ),
        );
        let mut out = Self {
            config,
            mode,
            session,
            request: 1,
            budget,
            anchor,
            observation_tick_floor,
            planning_inspection: PlanningInspection::default(),
            opening_labor,
            opening_orders,
            opening_clock,
            clock: None,
            clock_invalidates_goal: false,
            clock_review: None,
            opening_inventory_clock,
            inventory_clock: None,
            inventory_clock_invalidates_goal: false,
            inventory_clock_review: None,
            parts: None,
            execution: None,
            frontier: None,
            custody: None,
            workshop: None,
            manager: None,
            input_supply: None,
            stock_target: None,
            stock_target_no_work: None,
            stock_targets: None,
            stock_targets_no_work: None,
            retained_project_stock_watch: None,
            original: None,
            layout: None,
            seal: None,
            identity_digest: None,
            basis: None,
            workforce_journal: Digest32::ZERO,
            order_journal: Digest32::ZERO,
            initialization_failed: false,
            parent_frontier_uncertain: false,
            fenced: false,
            goal_monitor: None,
            goal_history_present: false,
            goal_current_withdrawn: false,
            parent_goal: None,
            inspection_source: None,
            portfolio: None,
            portfolio_sample: None,
        };
        let mut c = out.context(false)?;
        c.budget = opening_budget;
        let mut authorization = c.clone();
        authorization.anchor.tick = authorization.anchor.tick.max(out.authority_tick_floor());
        authorization.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        let mut work = Work::new(&c)?;
        let clock_output = work.take(8 * MIB)?;
        let inventory_clock_output = work.take(8 * MIB)?;
        // Import the acknowledged original Offline. No Workshop credential or
        // connection is needed until a real planning/dispatch qualification.
        out.workshop = out
            .config
            .workshop_prerequisite
            .clone()
            .map(|config| {
                SharedWorkshop::open(
                    config,
                    out.config.read_guard(),
                    &work.take(workshop_prerequisite::OPEN_BYTES)?,
                )
            })
            .transpose()?;
        out.manager = out
            .config
            .manager_prerequisite
            .clone()
            .map(|config| {
                SharedManager::open(
                    config,
                    out.config.read_guard(),
                    &work.take(manager_prerequisite::OPEN_BYTES)?,
                )
            })
            .transpose()?;
        if let Some(handoff) = &out.config.project_manager_handoff {
            out.manager
                .as_ref()
                .ok_or_else(|| denied("project Manager handoff lost its original donor"))?
                .verify_project_handoff(handoff, &work.take(MIB)?)?;
        }
        out.input_supply = out
            .config
            .input_supply
            .map(|config| SharedInputSupply::new(config, out.config.orders.clone()))
            .transpose()?;
        if let Some(recovery) = out.config.project_recovery
            && let Some(witness) = recovery.manager_origin
            && out
                .manager
                .as_ref()
                .ok_or_else(|| denied("project Manager donor is absent"))?
                .witness()?
                != witness
        {
            return Err(denied(
                "project Manager donor changed its retained original witness",
            ));
        }
        if let Some(checkpoint) = out.config.input_supply_checkpoint {
            out.input_supply
                .as_ref()
                .ok_or_else(|| denied("input supply checkpoint lost its policy"))?
                .restore_checkpoint(checkpoint, &work.take(MIB)?)?;
        }
        if let Some(checkpoint) = out.config.workshop_prerequisite_checkpoint {
            let workshop = out
                .workshop
                .as_ref()
                .ok_or_else(|| denied("workshop checkpoint lost its original donor"))?;
            if checkpoint.origin_witness != workshop.witness()? {
                return Err(denied("workshop checkpoint names another original donor"));
            }
            workshop.restore_floor(
                checkpoint.floor.tick,
                checkpoint.floor.generation,
                checkpoint.floor.next_building_id,
                checkpoint.floor.fenced,
                &work.take(MIB)?,
            )?;
        }
        if let Some(checkpoint) = out.config.manager_prerequisite_checkpoint {
            let manager = out
                .manager
                .as_ref()
                .ok_or_else(|| denied("manager checkpoint lost its original donor"))?;
            if checkpoint.origin_witness != manager.witness()? {
                return Err(denied("manager checkpoint names another original donor"));
            }
            manager.restore_floor(checkpoint.floor.into(), &work.take(MIB)?)?;
        }
        out.observation_tick_floor = out.authority_tick_floor();
        if out.config.recovery.is_none() {
            workshop_prerequisite::require_absent(
                &out.config.path(workshop_prerequisite::FILE_NAME),
                &work.take(MIB)?,
            )?;
            manager_prerequisite::require_absent(
                &out.config.path(manager_prerequisite::FILE_NAME),
                &work.take(MIB)?,
            )?;
        }
        let (w, wa, wid) = out
            .config
            .workforce
            .open_control(mode, &work.take(512 * MIB)?)?;
        let labor = SemanticWorkforceSession::new(w, wa, &work.take(256 * MIB)?)?;
        let (o, oa, oid) = out
            .config
            .orders
            .open_control(order_mode(mode), &work.take(128 * MIB)?)?;
        let order = SemanticWorkOrderSession::new(o, oa, &work.take(64 * MIB)?)?;
        if let Some(recovery) = out.config.project_recovery
            && (wid != recovery.workforce_journal || oid != recovery.order_journal)
        {
            return Err(denied(
                "project child journals differ from parent-retained custody",
            ));
        }
        out.workforce_journal = wid;
        out.order_journal = oid;
        out.parts = Some((labor, order));
        // Even an omitted clock configuration must prove the fixed child clock
        // path absent; an existing journal cannot be hidden by dropping pins.
        out.clock = out
            .config
            .orders
            .open_clock(order_mode(mode), &work.take(128 * MIB)?)?
            .map(ProductionClock::new);
        out.inventory_clock = out
            .config
            .orders
            .open_inventory_clock(order_mode(mode), &work.take(128 * MIB)?)?
            .map(ProductionInventoryClock::new);
        if let Some(recovery) = out.config.project_recovery {
            match (&mut out.clock, recovery.clock) {
                (Some(clock), Some(pin)) => {
                    clock.verify_project_recovery(pin, &work.take(8 * MIB)?)?;
                }
                (None, None) => {}
                _ => return Err(denied("project recovery changed order-clock custody")),
            }
            match (&mut out.inventory_clock, recovery.inventory_clock) {
                (Some(clock), Some(pin)) => {
                    let context = work.take(8 * MIB)?;
                    let native = out.config.orders.inventory_clock_context(&context, false)?;
                    clock.verify_project_recovery(pin, &context, &native)?;
                }
                (None, None) => {}
                _ => return Err(denied("project recovery changed inventory-clock custody")),
            }
        }
        if let Some(recovery) = out.config.recovery {
            let mut archive = open_private_plan_archive(
                &out.config.path("original.plan"),
                recovery.seal,
                live_production::archive_limits(),
                &work.take(4 * MIB)?,
            )?;
            let original = archive.recover(&work.take(4 * MIB)?)?;
            let layout = host_plan(&original)?;
            if original.anchor != recovery.anchor {
                return Err(denied(
                    "combined original anchor differs from external recovery",
                ));
            }
            let origins = prerequisite_binding::requirements(&original)?;
            match (
                origins.workshop,
                &out.workshop,
                recovery.workshop_prerequisite_digest,
                recovery.workshop_prerequisite_floor,
            ) {
                (Some(witness), Some(workshop), Some(seal), Some(floor))
                    if witness == workshop.witness()? =>
                {
                    workshop.restore_floor(
                        floor.tick,
                        floor.generation,
                        floor.next_building_id,
                        floor.fenced,
                        &work.take(MIB)?,
                    )?;
                    workshop.reopen(
                        &out.config.path(workshop_prerequisite::FILE_NAME),
                        &original,
                        seal,
                        &work.take(64 * MIB)?,
                    )?;
                }
                (None, None, None, None) => workshop_prerequisite::require_absent(
                    &out.config.path(workshop_prerequisite::FILE_NAME),
                    &work.take(MIB)?,
                )?,
                _ => {
                    return Err(denied(
                        "recovery must retain the original plan's exact workshop prerequisite",
                    ));
                }
            }
            match (
                origins.manager,
                &out.manager,
                recovery.manager_prerequisite_digest,
                recovery.manager_prerequisite_floor,
            ) {
                (Some(witness), Some(manager), Some(seal), Some(floor))
                    if witness == manager.witness()? =>
                {
                    manager.restore_floor(floor.into(), &work.take(MIB)?)?;
                    manager.reopen(
                        &out.config.path(manager_prerequisite::FILE_NAME),
                        &original,
                        seal,
                        &work.take(64 * MIB)?,
                    )?;
                }
                (None, None, None, None) => manager_prerequisite::require_absent(
                    &out.config.path(manager_prerequisite::FILE_NAME),
                    &work.take(MIB)?,
                )?,
                _ => {
                    return Err(denied(
                        "recovery must retain the original plan's exact manager prerequisite",
                    ));
                }
            }
            match (
                origins.input_supply,
                &out.input_supply,
                recovery.input_supply_digest,
                recovery.input_supply_floor,
            ) {
                (Some(_), Some(input), Some(digest), Some(floor)) => {
                    input.reopen(&original, digest, floor, &work.take(MIB)?)?
                }
                (None, None, None, None) => {}
                _ => {
                    return Err(denied(
                        "recovery must retain the original input supply policy and complete source floors",
                    ));
                }
            }
            let mut identity = workforce::identity::open_private_capsule(
                &out.config.path("original.citizens"),
                recovery.identity_digest,
                &work.take(32 * MIB)?,
            )?;
            let capsule = identity.recover(&work.take(32 * MIB)?)?;
            let projection = project_live_capsule(
                &capsule,
                original.anchor.fortress_id,
                original.anchor.cursor,
            )?;
            if projection.snapshot.anchor() != original.anchor {
                return Err(denied(
                    "combined original identity differs from archived plan",
                ));
            }
            out.basis = Some(Basis {
                seal: observation_seal(&capsule, &projection),
                capsule,
                projection,
                choices: None,
                existing_labor_capture: None,
            });
            out.seal = Some(recovery.seal);
            out.identity_digest = Some(recovery.identity_digest);
            out.stock_target = SharedStockTarget::from_original(
                &original,
                out.config.orders.clone(),
                out.authority_tick_floor(),
            )?;
            out.stock_targets = SharedStockTargets::from_original(
                &original,
                out.config.orders.clone(),
                out.authority_tick_floor(),
            )?;
            out.custody = Some(SharedCustody::new_with_input_supply(
                archive,
                identity,
                original.clone(),
                out.workshop.clone(),
                out.manager.clone(),
                out.stock_target.clone(),
                out.stock_targets.clone(),
                out.input_supply.clone(),
            ));
            out.original = Some(original.clone());
            out.layout = Some(layout);
            out.frontier = Some(durable::open_private_coordinator(
                &out.config.path("execution.journal"),
                &work.take(16 * MIB)?,
                build_mode(mode),
                Some(original),
                recovery.frontier,
                false,
            )?);
            out.create_executor(&mut work)?;
            if let Some(entries) = recovery.portfolio {
                out.initialize_portfolio(Some(entries), None, None, &mut work)?;
            } else {
                if out
                    .layout
                    .as_ref()
                    .is_some_and(|layout| layout.order_steps().len() > 1)
                    || out.stock_targets.is_some()
                {
                    return Err(denied(
                        "portfolio recovery must retain every original goal and clock slot",
                    ));
                }
                out.config.orders.require_absent_portfolio_clocks(2)?;
            }
            out.restore_clock_target(&mut work)?;
            out.restore_inventory_clock_target(&mut work)?;
            if recovery.goal_history_present && out.portfolio.is_none() {
                out.goal_history_present = true;
                out.start_goal_monitor(false, &mut work)?;
                out.raise_goal_floor();
            }
        } else {
            out.config.orders.require_absent_portfolio_clocks(2)?;
            let (labor, order) = out
                .parts
                .as_mut()
                .ok_or_else(|| invalid("combined native owners absent"))?;
            if !labor.inventory(&work.take(144 * MIB)?)?.records.is_empty()
                || !order.inventory(&work.take(16 * MIB)?)?.is_empty()
            {
                return Err(denied(
                    "existing native work requires the exact combined original recovery",
                ));
            }
        }
        out.restore_project_stock_watch(&mut work)?;
        out.refresh_clock_view(&work.narrow(&clock_output)?)?;
        out.refresh_inventory_clock_view(&work.narrow(&inventory_clock_output)?)?;
        out.clock_invalidates_goal = out.clock.as_ref().is_some_and(ProductionClock::has_runs);
        out.inventory_clock_invalidates_goal = out
            .inventory_clock
            .as_ref()
            .is_some_and(ProductionInventoryClock::has_runs);
        out.config.current()?;
        work.current()?;
        Ok(out)
    }
    pub(crate) fn session_id(&self) -> SessionId {
        self.session
    }
    pub(crate) fn mode(&self) -> Mode {
        self.mode
    }
    pub(crate) fn budget(&self) -> WorkBudget {
        self.budget
    }
    pub(crate) fn anchor(&self) -> StateAnchor {
        self.anchor
    }
    /// Native effects are unreachable until both original execution owners exist.
    /// This says nothing about whether an effect has actually been dispatched.
    pub(crate) fn has_native_execution(&self) -> bool {
        self.execution.is_some() && self.frontier.is_some()
    }
    fn labor_enabled(&self) -> bool {
        self.opening_labor && self.config.workforce.labor_enabled()
    }
    fn orders_enabled(&self) -> bool {
        self.opening_orders && self.config.orders.production_enabled()
    }
    fn grants(&self) -> Vec<CapabilityGrant> {
        let mut capabilities = vec![Capability::Query, Capability::Observe];
        if self.labor_enabled()
            || self.orders_enabled()
            || (self.opening_clock && self.config.orders.clock_enabled())
            || (self.opening_inventory_clock && self.config.orders.inventory_clock_enabled())
        {
            capabilities.push(Capability::Plan);
        }
        if self.labor_enabled() {
            capabilities.push(Capability::ConfigureLabor);
        }
        if self.orders_enabled() {
            capabilities.push(Capability::ConfigureProduction);
        }
        if (self.opening_clock && self.config.orders.clock_enabled())
            || (self.opening_inventory_clock && self.config.orders.inventory_clock_enabled())
        {
            capabilities.push(Capability::ControlClock);
        }
        capabilities
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                scope: CapabilityScope {
                    fortress_id: Some(self.anchor.fortress_id),
                    ..CapabilityScope::default()
                },
                max_risk: RiskTier::Guarded,
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect()
    }
    pub(crate) fn context(&mut self, cancelled: bool) -> Result<OperationContext> {
        self.config.current()?;
        self.observation_tick_floor = self.authority_tick_floor();
        self.request = self
            .request
            .checked_add(1)
            .ok_or_else(|| exhausted("combined request IDs exhausted"))?;
        Ok(OperationContext {
            session_id: self.session,
            request_id: RequestId::new(self.request),
            anchor: self.anchor,
            budget: self.budget,
            grants: self.grants(),
            cancellation_requested: cancelled,
        })
    }
    fn authority_tick_floor(&self) -> GameTick {
        self.observation_tick_floor
            .max(
                self.stock_target_no_work
                    .as_ref()
                    .map_or(GameTick(0), |goal| goal.monitor.high_tick()),
            )
            .max(
                self.stock_targets_no_work
                    .as_ref()
                    .map_or(GameTick(0), |goal| goal.monitor.high_tick()),
            )
            .max(
                self.input_supply
                    .as_ref()
                    .map_or(GameTick(0), SharedInputSupply::high_tick),
            )
            .max(GameTick(
                self.workshop.as_ref().map_or(0, SharedWorkshop::high_tick),
            ))
            .max(GameTick(
                self.manager.as_ref().map_or(0, SharedManager::high_tick),
            ))
            .max(
                self.stock_target
                    .as_ref()
                    .map_or(GameTick(0), SharedStockTarget::high_tick),
            )
            .max(
                self.stock_targets
                    .as_ref()
                    .map_or(GameTick(0), SharedStockTargets::high_tick),
            )
    }
    fn check(&self, c: &OperationContext, control: bool) -> Result<()> {
        self.config.current()?;
        if c.session_id != self.session
            || c.anchor != self.anchor
            || c.grants != self.grants()
            || c.budget.max_bytes > self.budget.max_bytes
            || c.budget.max_wall_millis > self.budget.max_wall_millis
            || c.budget.max_entities > self.budget.max_entities
            || c.budget.max_actions > self.budget.max_actions
            || c.budget.max_output_tokens > self.budget.max_output_tokens
            || c.budget.max_game_ticks > self.budget.max_game_ticks
        {
            return Err(denied(
                "combined operation differs from retained scope or widens its budget",
            ));
        }
        let mut authority = c.clone();
        authority.anchor.tick = authority.anchor.tick.max(self.authority_tick_floor());
        authority.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if control {
            if self.mode != Mode::Control || self.initialization_failed || self.fenced {
                return Err(denied(
                    "combined control is unavailable; retain exact recovery custody",
                ));
            }
            authority.authorize(Capability::Plan, RiskTier::Guarded, &[], None)?;
        }
        Ok(())
    }
    fn arm(&self, work: &mut Work) -> Result<()> {
        // Parent sampling makes ten custody checks (100 MiB each with both
        // donors). It does not acquire fresh prerequisite readiness. Receipt
        // reconciliation and history opening reserve their smaller exact count.
        let ceiling = if self.manager.is_some() {
            MANAGER_CUSTODY_READ_BYTES
        } else if self.workshop.is_some() {
            WORKSHOP_CUSTODY_READ_BYTES
        } else {
            512 * MIB
        };
        self.arm_with_ceiling(work, ceiling)
    }
    fn arm_custody_verifications(&self, work: &mut Work, checks: u64) -> Result<()> {
        let Some(custody) = &self.custody else {
            return Ok(());
        };
        let ceiling = custody
            .verification_bytes()?
            .checked_mul(checks)
            .ok_or_else(|| exhausted("custody verification allowance overflow"))?;
        self.arm_with_ceiling(work, ceiling)
    }
    fn arm_dispatch(&self, work: &mut Work) -> Result<()> {
        let prerequisites = if self.manager.is_some() {
            MANAGER_CUSTODY_DISPATCH_BYTES
        } else {
            WORKSHOP_CUSTODY_DISPATCH_BYTES
        };
        let mut ceiling = if self.stock_targets.is_some() {
            prerequisites + 6 * stock_targets::CHECK_BYTES
        } else if self.stock_target.is_some() {
            // Existing-labor dispatch can revalidate after both independent
            // workforce reads. Prepay six complete inventory acquisitions in
            // addition to the ordinary parent and optional Workshop custody.
            prerequisites + 6 * stock_target::CHECK_BYTES
        } else if self.workshop.is_some() || self.manager.is_some() {
            prerequisites
        } else {
            512 * MIB
        };
        if self.input_supply.is_some() {
            ceiling += 6 * if self.stock_target.is_some() || self.stock_targets.is_some() {
                input_supply::GUARD_BYTES
            } else {
                input_supply::CHECK_BYTES
            };
            // Four stock leaves, both independent donors and the input check
            // require 3786 MiB of prepaid custody. All three earlier receipts,
            // the native frontier and final output still fit the public 8 GiB
            // budget, but halving the remainder would underfund this guard.
            // Reserve its exact bounded cost before any dispatch work begins.
            if let Some(custody) = &self.custody {
                let mut reserved = work.take(ceiling)?;
                reserved.anchor.tick = reserved.anchor.tick.max(self.authority_tick_floor());
                custody.arm(&reserved)?;
            }
            return Ok(());
        }
        self.arm_with_ceiling(work, ceiling)
    }
    fn arm_with_ceiling(&self, work: &mut Work, ceiling: u64) -> Result<()> {
        if let Some(custody) = &self.custody {
            let allowance = (work.bytes / 2).min(ceiling);
            let mut reserved = work.take(allowance)?;
            // This is an authorization-time floor for immutable private reads,
            // not a new canonical snapshot or a native effect context.
            reserved.anchor.tick = reserved.anchor.tick.max(self.authority_tick_floor());
            custody.arm(&reserved)?;
        }
        Ok(())
    }
    fn create_executor(&mut self, work: &mut Work) -> Result<()> {
        let result = self.create_executor_inner(work);
        if result.is_err() {
            self.abandon_preparation();
        }
        result
    }
    fn create_executor_inner(&mut self, work: &mut Work) -> Result<()> {
        let original = self
            .original
            .clone()
            .ok_or_else(|| invalid("combined original absent"))?;
        let custody = self
            .custody
            .as_ref()
            .ok_or_else(|| invalid("combined parent custody absent"))?
            .clone();
        self.arm(work)?;
        let evidence = if self.mode == Mode::Offline {
            None
        } else {
            let capsule = self
                .basis
                .as_ref()
                .ok_or_else(|| invalid("combined identity absent"))?
                .capsule
                .clone();
            Some(GuardedEvidence::new(
                self.config
                    .workforce
                    .evidence(capsule, &work.take(32 * MIB)?)?,
                custody.clone(),
            ))
        };
        let factory = Factory {
            shell: self.config.workforce.clone(),
            custody: custody.clone(),
            original_anchor: original.anchor,
        };
        let (mut w, mut o) = self
            .parts
            .take()
            .ok_or_else(|| invalid("combined native owners already consumed"))?;
        let labor_keys = w
            .inventory(&work.take(144 * MIB)?)?
            .records
            .iter()
            .map(|r| r.plan().key().to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        let order_keys = o
            .inventory(&work.take(16 * MIB)?)?
            .iter()
            .map(|r| r.plan().key().to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        let publication_pending = self
            .config
            .project_recovery
            .is_some_and(|pin| pin.publication_pending);
        if publication_pending && (!labor_keys.is_empty() || !order_keys.is_empty()) {
            return Err(denied(
                "unacknowledged project publication cannot adopt native effect records",
            ));
        }
        if let Some(frontier) = &mut self.frontier {
            let retained = frontier.inspect(&work.take(8 * MIB)?)?;
            if publication_pending {
                let expected = self
                    .config
                    .recovery
                    .ok_or_else(|| denied("project publication lost its original frontier pin"))?;
                if retained.recovery.journal_id != expected.frontier.journal_id
                    || retained.recovery.head != expected.frontier.head
                    || retained.entries.iter().any(|entry| {
                        entry.phase != Phase::Pending
                            || entry.preparation.is_some()
                            || entry.receipt.is_some()
                            || entry.dispatch_attempted
                    })
                {
                    return Err(denied(
                        "unacknowledged project publication must retain its untouched initial execution frontier",
                    ));
                }
            }
            self.parent_frontier_uncertain = retained.needs_reconciliation();
            for entry in retained.entries {
                if entry.preparation.is_some()
                    || entry.receipt.is_some()
                    || entry.dispatch_attempted
                {
                    let found = match entry.family {
                        dfmcp_adapter::live_routing::LiveFamily::WorkforceV1_17 => {
                            labor_keys.contains(&entry.idempotency_key)
                        }
                        dfmcp_adapter::live_routing::LiveFamily::WorkOrdersV1_10 => {
                            order_keys.contains(&entry.idempotency_key)
                        }
                        _ => false,
                    };
                    if !found {
                        return Err(denied(
                            "combined frontier lost its original native effect custody",
                        ));
                    }
                }
            }
        }
        let result = Executor::new(original, w, o, evidence, factory, &work.take(768 * MIB)?);
        custody.disarm()?;
        self.execution = Some(result?);
        Ok(())
    }
    pub(crate) fn abandon_preparation(&mut self) {
        self.planning_inspection.withdraw();
        if let Some(goal) = &mut self.stock_target_no_work {
            goal.monitor.invalidate_current_sample();
        }
        if let Some(goal) = &mut self.stock_targets_no_work {
            goal.monitor.invalidate_current_sample();
        }
        if let Some(input) = &self.input_supply {
            input.withdraw();
        }
        if let Some(target) = &self.stock_target {
            target.withdraw();
        }
        if let Some(targets) = &self.stock_targets {
            targets.withdraw();
        }
        if let Some(workshop) = &self.workshop
            && workshop.withdraw().is_err()
        {
            self.fenced = true;
        }
        if let Some(manager) = &self.manager
            && manager.withdraw().is_err()
        {
            self.fenced = true;
        }
        self.invalidate_portfolio_samples();
        self.clock_review = None;
        self.inventory_clock_review = None;
        self.parent_goal = None;
        if let Some(basis) = &mut self.basis {
            basis.choices = None;
            basis.existing_labor_capture = None;
        }
        if let Some(execution) = &mut self.execution {
            execution.abandon_preparation();
        }
        if let Some(frontier) = &mut self.frontier {
            frontier.abandon_review();
        }
        if let Some(goal) = &mut self.goal_monitor
            && goal.invalidate_current_sample().is_err()
        {
            self.fenced = true;
        }
        if let Some(custody) = &self.custody
            && custody.disarm().is_err()
        {
            self.fenced = true;
        }
    }
    fn recovery_json(&self) -> Value {
        match (
            self.original.as_ref(),
            self.seal,
            self.identity_digest,
            self.frontier.as_ref(),
        ) {
            (Some(p), Some(seal), Some(identity), Some(frontier)) => {
                let r = frontier.recovery();
                let floor = r
                    .authority_tick_floor
                    .max(self.authority_tick_floor().get())
                    .max(self.execution.as_ref().map_or(0, Execution::high_tick));
                let mut value = json!({"plan_digest":seal.plan_digest.to_hex(),"object_digest":seal.object_digest.to_hex(),
                    "anchor":anchor_json(p.anchor),"identity_digest":identity.to_hex(),
                    "goal_history_present":self.goal_history_present,
                    "clock_journal_id":self.clock.as_ref().and_then(ProductionClock::journal_id).map(|id|id.to_hex()),
                    "inventory_clock_journal_id":self.inventory_clock.as_ref().and_then(ProductionInventoryClock::journal_id).map(|id|id.to_hex()),
                    "frontier":{"journal_id":r.journal_id.to_hex(),"head":r.head.to_hex(),"authority_tick_floor":floor}});
                if let Some(portfolio) = self.portfolio_recovery() {
                    value["goal_history_present"] = portfolio[0]["goal_history_present"].clone();
                    value["clock_journal_id"] = portfolio[0]["clock_journal_id"].clone();
                    value["inventory_clock_journal_id"] =
                        portfolio[0]["inventory_clock_journal_id"].clone();
                    value["portfolio"] = portfolio;
                }
                if let Some(workshop) = &self.workshop {
                    value["workshop_prerequisite_digest"] =
                        json!(workshop.seal().map(|seal| seal.to_hex()));
                    value["workshop_prerequisite_floor"] = workshop.recovery_floor();
                }
                if let Some(input) = &self.input_supply {
                    value["input_supply_digest"] = json!(input.seal().map(|seal| seal.to_hex()));
                    value["input_supply_floor"] = input.recovery_floor();
                }
                if let Some(manager) = &self.manager {
                    value["manager_prerequisite_digest"] =
                        json!(manager.seal().map(|seal| seal.to_hex()));
                    value["manager_prerequisite_floor"] = manager.recovery_floor();
                }
                value
            }
            _ => Value::Null,
        }
    }
    pub(crate) fn opening_recovery_reference(&self) -> Value {
        let selected_goal = self.selected_goal_json();
        json!({"mode":self.mode.as_str(),"anchor":anchor_json(self.anchor),"recovery":self.recovery_json(),
            "workshop_prerequisite":self.workshop.as_ref().map(SharedWorkshop::status),
            "manager_prerequisite":self.manager.as_ref().map(SharedManager::status),
            "input_supply":self.input_supply.as_ref().map(SharedInputSupply::status),
            "stock_target":self.stock_target_json(),
            "no_work_stock_goal":self.no_work_recovery_json(),
            "stock_goal_continuation":self.stock_continuation_json(),
            "stock_targets":self.stock_targets_json(),
            "portfolio":self.portfolio_json(),
            "selected_parent_goal":null,
            "production_inspection_source":null,"production_inspection":null,
            "observation_tick_floor":self.authority_tick_floor().get(),
            "original_plan":self.original.as_ref().map(plan_json),"runtime_admitted":false,
            "selected_inventory_goal":if matches!(selected_goal["kind"].as_str(), Some("observed_inventory_minimum" | "observed_inventory_increase")) {Some(&selected_goal)}else{None},
            "selected_order_goal":if selected_goal["kind"] == "retained_order_completion" {Some(&selected_goal)}else{None},
            "clock":self.clock_json(),"clock_control_enabled":self.clock_control_enabled(),
            "clock_invalidates_goal":self.clock_invalidates_goal,
            "inventory_clock":self.inventory_clock_json(),
            "inventory_clock_control_enabled":self.inventory_clock_control_enabled(),
            "inventory_clock_invalidates_goal":self.inventory_clock_invalidates_goal,
            "current_parent_goal":null,
            "parent_goal_observation_fenced":self.parent_goal_observation_fenced(),
            "current_state_proven":false,"original_goal_proven":false,"automatic_redispatch":false})
    }
    fn view(&mut self, work: &mut Work) -> Result<View> {
        let result = self.view_inner(work);
        if result.is_err() {
            self.abandon_preparation();
        }
        result
    }
    fn view_inner(&mut self, work: &mut Work) -> Result<View> {
        self.config.current()?;
        self.arm(work)?;
        if let Some(custody) = &self.custody {
            custody.verify(&work.current()?)?;
        } else {
            if let Some(workshop) = &self.workshop {
                workshop.verify(&work.take(workshop_prerequisite::LOCAL_BYTES)?)?;
            }
            if let Some(manager) = &self.manager {
                manager.verify(&work.take(manager_prerequisite::LOCAL_BYTES)?)?;
            }
        }
        let frontier = if let Some(frontier) = &mut self.frontier {
            Some(frontier.inspect(&work.take(8 * MIB)?)?)
        } else {
            None
        };
        self.parent_frontier_uncertain = frontier
            .as_ref()
            .is_some_and(durable::View::needs_reconciliation);
        if let Some((w, o)) = &mut self.parts
            && (!w.inventory(&work.take(144 * MIB)?)?.records.is_empty()
                || !o.inventory(&work.take(16 * MIB)?)?.is_empty())
        {
            return Err(denied(
                "unattached native records require exact original recovery",
            ));
        }
        self.bind_created_clock_target(
            frontier
                .as_ref()
                .is_some_and(|frontier| frontier.all_applied() && !frontier.needs_reconciliation()),
        )?;
        self.bind_created_inventory_clock_target(
            frontier
                .as_ref()
                .is_some_and(|frontier| frontier.all_applied() && !frontier.needs_reconciliation()),
        )?;
        if self.clock.is_some() {
            self.refresh_clock_view(&work.take(8 * MIB)?)?;
        }
        if self.inventory_clock.is_some() {
            self.refresh_inventory_clock_view(&work.take(8 * MIB)?)?;
        }
        self.config.current()?;
        work.current()?;
        let review = match frontier.as_ref().and_then(|v| v.review.as_ref()) {
            Some(current) => {
                let evidence = self
                    .execution
                    .as_ref()
                    .and_then(Execution::latest_step_evidence)
                    .ok_or_else(|| denied("current frontier review has no native effect review"))?;
                let mut value = review::project(evidence)?;
                if value["step_id"] != json!(current.step.get())
                    || value["family"] != json!(current.family.protocol())
                    || value["preparation_digest"] != json!(current.preparation.digest.to_hex())
                    || value["original_plan_digest"]
                        != json!(
                            self.original
                                .as_ref()
                                .ok_or_else(|| invalid("native review lost its original plan"))?
                                .digest
                                .to_hex()
                        )
                {
                    return Err(denied("current frontier and native effect reviews differ"));
                }
                value["paired_seal"] = json!(current.seal.to_hex());
                value["frontier_head"] = json!(current.head.to_hex());
                value["confirmation_required"] = json!(true);
                value
            }
            None => Value::Null,
        };
        let clock_guidance = self.clock_guidance_json(frontier.as_ref(), &work.context);
        let frontier = frontier.as_ref().map(frontier_json);
        let observation=self.basis.as_ref()
            .filter(|basis| basis.projection.snapshot.anchor() == self.anchor && !self.clock_withholds_goal())
            .map(|b|json!({"seal":b.seal.to_hex(),"source_digest":b.capsule.content_digest.to_hex(),
            "paused":true,"citizens":b.projection.snapshot.graph.entities.iter().filter(|(_,r)|r.kind==dfmcp_world::EntityKind::Unit).map(|(id,_)|json!({"entity_id":id.get().to_string()})).collect::<Vec<_>>(),
            "workforce_choices":if self.original.is_none(){b.choices.as_ref()}else{None} }));
        let selected_goal = self.selected_goal_json();
        let value = json!({"ok":true,"mode":self.mode.as_str(),"anchor":anchor_json(self.anchor),
            "workshop_prerequisite":self.workshop.as_ref().map(SharedWorkshop::status),
            "manager_prerequisite":self.manager.as_ref().map(SharedManager::status),
            "input_supply":self.input_supply.as_ref().map(SharedInputSupply::status),
            "stock_target":self.stock_target_json(),
            "no_work_stock_goal":self.no_work_goal_json(),
            "stock_goal_continuation":self.stock_continuation_json(),
            "stock_targets":self.stock_targets_json(),
            "portfolio":self.portfolio_json(),
            "selected_parent_goal":if self.portfolio.is_some(){self.selected_parent_goal_json()}else{Value::Null},
            "runtime_admitted":false,"observation":observation,"original_plan":self.original.as_ref().map(plan_json),
            "observation_tick_floor":self.authority_tick_floor().get(),
            "frontier":frontier,"review":review,
            "selected_inventory_goal":if matches!(selected_goal["kind"].as_str(), Some("observed_inventory_minimum" | "observed_inventory_increase")) {Some(&selected_goal)}else{None},
            "selected_order_goal":if selected_goal["kind"] == "retained_order_completion" {Some(&selected_goal)}else{None},
            "clock":self.clock_json(),"clock_control_enabled":self.clock_control_enabled(),
            "clock_invalidates_goal":self.clock_invalidates_goal,
            "inventory_clock":self.inventory_clock_json(),
            "inventory_clock_control_enabled":self.inventory_clock_control_enabled(),
            "inventory_clock_invalidates_goal":self.inventory_clock_invalidates_goal,
            "clock_guidance":clock_guidance,
            "current_parent_goal":self.parent_goal_json(),
            "production_inspection_source":self.inspection_source_json(),
            "parent_goal_observation_fenced":self.parent_goal_observation_fenced(),
            "recovery":self.recovery_json(),"labor_control_enabled":self.labor_enabled(),"production_control_enabled":self.orders_enabled(),
            "native_custody":{"workforce_journal_id":self.workforce_journal.to_hex(),"order_journal_id":self.order_journal.to_hex()},
            "current_state_proven":false,"original_goal_proven":self.parent_goal_proven() || self.no_work_goal_proven(),"clock_advanced":self.clock_advancement_json(),
            "clock_advance_evidence_scope":"historical_native_receipts",
            "automatic_redispatch":false,"custody_initialization_may_be_partial":self.initialization_failed,
            "coverage_omissions":self.goal_coverage_omissions()});
        if let Some(custody) = &self.custody {
            custody.disarm()?;
        }
        Ok(View { value })
    }
    pub(crate) fn inspect(&mut self, c: &OperationContext) -> Result<View> {
        self.check(c, false)?;
        let result = self.view(&mut Work::new(c)?);
        if result.is_err() {
            self.abandon_preparation();
        }
        result
    }
    pub(crate) fn observe(
        &mut self,
        request: ObserveRequest,
        c: &OperationContext,
    ) -> Result<View> {
        self.check(c, false)?;
        if self.has_active_stock_watch()
            || (self.config.project_binding.is_some()
                && (self.stock_target_no_work.is_some() || self.stock_targets_no_work.is_some()))
        {
            if request != ObserveRequest::default() {
                return Err(invalid(
                    "a retained no-work stock goal accepts only default observation",
                ));
            }
            return self.wait_stock_target(c);
        }
        self.planning_inspection.withdraw();
        self.stock_target_no_work = None;
        self.stock_targets_no_work = None;
        if self.mode == Mode::Offline {
            return Err(denied(
                "offline combined recovery cannot acquire live observations",
            ));
        }
        if self.original.is_some() {
            if request != ObserveRequest::default() {
                return Err(invalid(
                    "workforce selection and paging are available only before original planning",
                ));
            }
            return self.inspect(c);
        }
        self.basis = None;
        let mut work = Work::new(c)?;
        let basis = self.acquire_planning_basis(&request, &mut work)?;
        self.anchor = basis.projection.snapshot.anchor();
        self.basis = Some(basis);
        self.view(&mut work)
    }

    /// Shared fresh source acquisition for initial planning and an explicit
    /// continuation. Acquiring a new basis never removes a retained stock watch.
    fn acquire_planning_basis(
        &mut self,
        request: &ObserveRequest,
        work: &mut Work,
    ) -> Result<Basis> {
        let c = work.current()?;
        // Reserve the complete optional capture before contacting either source.
        let operations_budget = request
            .include_production()
            .then(|| work.take(planning_inspection::CAPTURE_BYTES))
            .transpose()?;
        let cursor = self.next_stock_watch_cursor(self.planning_inspection.next_cursor(&c)?)?;
        inventory_baseline::authorize_observe(&c, self.observation_tick_floor)?;
        let capsule = self.config.workforce.acquire(&work.take(16 * MIB)?)?;
        let projection = project_live_capsule(&capsule, self.anchor.fortress_id, cursor)?;
        if projection.snapshot.tick < self.anchor.tick.max(self.observation_tick_floor) {
            return Err(denied("combined observation regressed"));
        }
        work.context.anchor = projection.snapshot.anchor();
        self.config
            .workforce
            .acceptance()
            .citizens(&capsule, &projection, &work.take(MIB)?)?;
        self.config
            .orders
            .acceptance()
            .citizens(&capsule, &projection, &work.take(MIB)?)?;
        // Consumed, authorized clocks remain a floor even if the optional native
        // attachment cannot be published. Failed observations cannot roll back.
        self.observation_tick_floor = projection.snapshot.tick;
        let (selection, _) = choices::select(
            &capsule,
            &projection,
            self.config.workforce.acceptance(),
            request,
            &work.take(2 * MIB)?,
        )?;
        let seal = observation_seal(&capsule, &projection);
        let (choices, existing_labor_capture) = if selection.is_empty() {
            (
                choices::empty(projection.snapshot.anchor(), seal, request)?,
                None,
            )
        } else {
            let binding = self
                .parts
                .as_mut()
                .ok_or_else(|| invalid("original native owners unavailable"))?
                .0
                .inventory(&work.take(144 * MIB)?)?
                .binding;
            let mut native = self
                .config
                .workforce
                .native(&binding, &work.take(32 * MIB)?)?;
            let ids = selection
                .iter()
                .map(|unit| unit.native_id)
                .collect::<Vec<_>>();
            let capture = native.observe(&ids, &work.take(32 * MIB)?)?;
            let scope = self.config.workforce.acceptance();
            if capture.generation() == scope.workforce_generation
                && capture.folder() == scope.world_folder
                && capture.site() == scope.site_id
            {
                self.observation_tick_floor =
                    self.observation_tick_floor.max(GameTick(capture.tick()));
            }
            let choices = choices::project(
                &capsule,
                &projection,
                scope,
                &capture,
                request,
                &work.take(4 * MIB)?,
            )?;
            (choices, Some(capture))
        };
        if let Some(reserved) = operations_budget.as_ref() {
            self.capture_planning_inspection(&mut Work::new(&work.narrow(reserved)?)?)?;
        }
        self.config.current()?;
        work.current()?;
        Ok(Basis {
            seal,
            capsule,
            projection,
            choices: Some(choices),
            existing_labor_capture,
        })
    }
    pub(crate) fn plan(&mut self, request: Request, c: &OperationContext) -> Result<View> {
        request.validate()?;
        let objectives: Vec<_> = request.objective.iter().collect();
        self.plan_compiled(
            request.observation()?,
            false,
            &objectives,
            PlanInputs::requested([(request.recipe.as_str(), request.amount)])?,
            c,
            |evidence, baselines, current, origin| {
                request.compile_with_prerequisites(evidence, baselines, current, origin)
            },
        )
    }
    pub(crate) fn plan_portfolio(
        &mut self,
        request: PortfolioRequest,
        c: &OperationContext,
    ) -> Result<View> {
        request.validate()?;
        let objectives: Vec<_> = request
            .orders
            .iter()
            .filter_map(|order| order.objective.as_ref())
            .collect();
        self.plan_compiled(
            request.observation()?,
            true,
            &objectives,
            PlanInputs::requested(
                request
                    .orders
                    .iter()
                    .map(|order| (order.recipe.as_str(), order.amount)),
            )?,
            c,
            |evidence, baselines, current, origin| {
                request.compile_with_prerequisites(evidence, baselines, current, origin)
            },
        )
    }
    pub(crate) fn plan_existing_labor(
        &mut self,
        request: ExistingLaborRequest,
        c: &OperationContext,
    ) -> Result<View> {
        request.validate()?;
        let objectives: Vec<_> = request.objective.iter().collect();
        self.plan_existing_workers(
            request.observation()?,
            (request.unit_ids()?, request.labor.clone()),
            false,
            &objectives,
            PlanInputs::requested([(request.recipe.as_str(), request.amount)])?,
            c,
            |evidence, requirement, baselines, current, origin| {
                request.compile_with_prerequisites(
                    evidence,
                    requirement,
                    baselines,
                    current,
                    origin,
                )
            },
        )
    }
    pub(crate) fn plan_existing_labor_portfolio(
        &mut self,
        request: ExistingLaborPortfolioRequest,
        c: &OperationContext,
    ) -> Result<View> {
        request.validate()?;
        let objectives: Vec<_> = request
            .orders
            .iter()
            .filter_map(|order| order.objective.as_ref())
            .collect();
        self.plan_existing_workers(
            request.observation()?,
            (request.unit_ids()?, request.labor.clone()),
            true,
            &objectives,
            PlanInputs::requested(
                request
                    .orders
                    .iter()
                    .map(|order| (order.recipe.as_str(), order.amount)),
            )?,
            c,
            |evidence, requirement, baselines, current, origin| {
                request.compile_with_prerequisites(
                    evidence,
                    requirement,
                    baselines,
                    current,
                    origin,
                )
            },
        )
    }
    fn plan_existing_workers(
        &mut self,
        observation: Digest32,
        selection: (Vec<dfmcp_core::EntityId>, String),
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &ExistingLaborRequirement,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        self.plan_existing_workers_recorded(
            observation,
            selection,
            portfolio,
            objectives,
            inputs,
            c,
            None,
            compile,
        )
    }
    fn plan_existing_workers_recorded(
        &mut self,
        observation: Digest32,
        selection: (Vec<dfmcp_core::EntityId>, String),
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        publication: Option<project::ProjectPublication<'_>>,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &ExistingLaborRequirement,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        self.plan_existing_workers_from_watch(
            observation,
            selection,
            portfolio,
            objectives,
            inputs,
            c,
            publication,
            None,
            compile,
        )
    }

    fn plan_existing_workers_from_watch(
        &mut self,
        observation: Digest32,
        selection: (Vec<dfmcp_core::EntityId>, String),
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        publication: Option<project::ProjectPublication<'_>>,
        continuation: Option<StockGoalContinuation>,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &ExistingLaborRequirement,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        let (selected, labor) = selection;
        let basis = self
            .basis
            .as_ref()
            .ok_or_else(|| invalid("observe existing labor before production planning"))?;
        let capsule = basis.capsule.clone();
        let projection = basis.projection.clone();
        let capture = basis.existing_labor_capture.clone().ok_or_else(|| {
            denied("existing-labor planning requires a fresh selected workforce capture")
        })?;
        let scope = self.config.workforce.acceptance().clone();
        self.plan_compiled_from_watch(
            observation,
            portfolio,
            objectives,
            inputs,
            c,
            publication,
            continuation,
            |evidence, baselines, current, origin| {
                let identity =
                    LiveRoutingEvidence::citizens_v1(evidence.clone(), &projection, &capsule)?;
                let units = identity.resolve_units(&selected)?;
                let historical =
                    units
                        .iter()
                        .map(|unit| {
                            let native = capture
                        .citizens()
                        .iter()
                        .find(|native| native.id() == unit.native_id)
                        .ok_or_else(|| {
                            denied("selected citizen was not in the exact workforce observation")
                        })?;
                            Ok((unit.canonical_id, native.historical_id()))
                        })
                        .collect::<Result<Vec<_>>>()?;
                let requirement = ExistingLaborRequirement::new(labor, historical)?;
                let plan = compile(evidence, &requirement, baselines, current, origin)?;
                let observed =
                    ExistingLaborProjection::new(&plan, &identity, capture, current.anchor.cursor)?;
                if observed.anchor().tick != current.anchor.tick {
                    return Err(denied(
                        "existing labor does not share the original paused observation tick",
                    ));
                }
                let policy = scope.existing_labor(&observed, current)?;
                if !observed
                    .evidence(policy)?
                    .establishes(&requirement.predicate())?
                {
                    return Err(denied(
                        "selected existing labor and citizen eligibility are not known true",
                    ));
                }
                Ok(plan)
            },
        )
    }
    fn plan_compiled(
        &mut self,
        observation: Digest32,
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        self.plan_compiled_recorded(observation, portfolio, objectives, inputs, c, None, compile)
    }
    fn plan_compiled_recorded(
        &mut self,
        observation: Digest32,
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        publication: Option<project::ProjectPublication<'_>>,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        self.plan_compiled_from_watch(
            observation,
            portfolio,
            objectives,
            inputs,
            c,
            publication,
            None,
            compile,
        )
    }

    fn plan_compiled_from_watch(
        &mut self,
        observation: Digest32,
        portfolio: bool,
        objectives: &[&orders::request::Objective],
        inputs: PlanInputs,
        c: &OperationContext,
        publication: Option<project::ProjectPublication<'_>>,
        continuation: Option<StockGoalContinuation>,
        compile: impl FnOnce(
            &PredicateEvidence<'_>,
            &InventoryBaselines,
            &OperationContext,
            Origins,
        ) -> Result<PreparedPlan>,
    ) -> Result<View> {
        self.check(c, true)?;
        if let Some(continuation) = continuation {
            continuation.verify(self, c)?;
        } else {
            self.require_no_active_stock_watch()?;
        }
        self.planning_inspection.withdraw();
        if self.original.is_some() {
            return Err(invalid(
                "retain original combined plan; prepare its next step without recompiling",
            ));
        }
        if c.anchor.tick < self.observation_tick_floor {
            return Err(denied(
                "reobserve the canonical source before any original planning",
            ));
        }
        let basis = self
            .basis
            .as_ref()
            .ok_or_else(|| invalid("observe the canonical roster before combined planning"))?;
        if observation != basis.seal {
            return Err(denied("combined request names another observation seal"));
        }
        let mut work = Work::new(c)?;
        let policy = self.config.workforce.acceptance().citizens(
            &basis.capsule,
            &basis.projection,
            &work.take(MIB)?,
        )?;
        let evidence = PredicateEvidence::scoped(&basis.projection.snapshot, policy)?;
        let baselines = if inventory_baseline::needed(objectives) {
            inventory_baseline::acquire(
                &self.config.orders,
                objectives,
                &mut self.observation_tick_floor,
                &work.take(inventory_baseline::BASELINE_BYTES)?,
            )?
        } else {
            InventoryBaselines::default()
        };
        let workshop = if let Some(workshop) = &self.workshop {
            workshop.qualify(&work.take(workshop_prerequisite::CHECK_BYTES)?)?;
            Some(workshop.witness()?)
        } else {
            None
        };
        let manager = if let Some(manager) = &self.manager {
            manager.qualify(&work.take(manager_prerequisite::CHECK_BYTES)?)?;
            Some(manager.witness()?)
        } else {
            None
        };
        let input_supply = if let Some(input) = &self.input_supply {
            Some(if inputs.captured {
                input.prepared(&inputs.orders, &work.take(MIB)?)?
            } else {
                input.prepare(&inputs.orders, None, &work.take(input_supply::CHECK_BYTES)?)?
            })
        } else {
            None
        };
        let origins = Origins {
            workshop,
            manager,
            input_supply,
            stock_watch: continuation.map(StockGoalContinuation::witness),
        };
        let plan = compile(&evidence, &baselines, &work.take(8 * MIB)?, origins)?;
        if prerequisite_binding::requirements(&plan)? != origins {
            return Err(denied(
                "compiled plan lost an exact original dispatch prerequisite",
            ));
        }
        let stock_target = SharedStockTarget::from_original(
            &plan,
            self.config.orders.clone(),
            self.authority_tick_floor(),
        )?;
        let stock_targets = SharedStockTargets::from_original(
            &plan,
            self.config.orders.clone(),
            self.authority_tick_floor(),
        )?;
        let layout = host_plan(&plan)?;
        let expected = layout.archive_seal();
        // Ordinary and staged combined hosts retain the same first-publication
        // boundary without borrowing a resource-project ACK. This witness is
        // local to the compiling request and is never rebuilt by recovery.
        let ordinary_clocks = if portfolio && publication.is_none() {
            self.prepare_portfolio_clock_publication(&plan, &layout, &work.current()?)?
        } else {
            None
        };
        // Header identity includes the exact compiling session and request.
        // Derive it once before the parent ACK and reuse it for publication.
        let recovery = durable::initial_recovery(&plan, &work.take(2 * MIB)?)?;
        let publication_intent = if let Some(publication) = publication {
            let intent = self.project_production_intent(
                publication.goal,
                &plan,
                expected,
                basis.capsule.content_digest,
                recovery,
                origins,
                &work.take(4 * MIB)?,
            )?;
            (publication.acknowledge)(&intent, &work.current()?)?;
            self.config.current()?;
            work.current()?;
            Some(intent)
        } else {
            None
        };
        // From this point failures preserve partial publication and forbid another
        // plan in this owner. No native prepare/commit has been reached.
        self.initialization_failed = true;
        let archive = create_private_plan_archive(
            &self.config.path("original.plan"),
            &plan,
            live_production::archive_limits(),
            &work.take(4 * MIB)?,
        )?;
        if archive.seal() != expected {
            return Err(denied("combined archive differs from original seal"));
        }
        let identity = workforce::identity::create_private_capsule(
            &self.config.path("original.citizens"),
            &basis.capsule,
            &work.take(32 * MIB)?,
        )?;
        let identity_digest = identity.seal();
        if let Some(workshop) = &self.workshop {
            workshop.bind(
                &self.config.path(workshop_prerequisite::FILE_NAME),
                &plan,
                &work.take(64 * MIB)?,
            )?;
        }
        if let Some(manager) = &self.manager {
            manager.bind(
                &self.config.path(manager_prerequisite::FILE_NAME),
                &plan,
                &work.take(64 * MIB)?,
            )?;
        }
        self.seal = Some(expected);
        self.identity_digest = Some(identity_digest);
        self.original = Some(plan.clone());
        // The complete effect-bearing original now owns the immutable prior
        // watch witness. Earlier refusals retained the original monitor.
        self.retained_project_stock_watch = self.project_stock_watch_checkpoint();
        self.stock_target_no_work = None;
        self.stock_targets_no_work = None;
        self.layout = Some(layout);
        self.stock_target = stock_target;
        self.stock_targets = stock_targets;
        // Until the original archive and identity are retained, a failed local
        // publication must continue emitting the source-policy checkpoint.
        if let Some(input) = &self.input_supply {
            input.bind(&plan, &work.take(MIB)?)?;
        }
        self.custody = Some(SharedCustody::new_with_input_supply(
            archive,
            identity,
            plan.clone(),
            self.workshop.clone(),
            self.manager.clone(),
            self.stock_target.clone(),
            self.stock_targets.clone(),
            self.input_supply.clone(),
        ));
        self.frontier = Some(durable::open_private_coordinator(
            &self.config.path("execution.journal"),
            &work.take(16 * MIB)?,
            BuildMode::Control,
            Some(plan),
            recovery,
            true,
        )?);
        if portfolio && publication_intent.is_some() {
            // The descriptor retains every original order slot, including a
            // one-order portfolio with other already-met minima. Initialize
            // these exact project slots before comparing the actual
            // publication with the parent's acknowledged complete original.
            self.initialize_portfolio(None, publication_intent.as_ref(), None, &mut work)?;
        }
        if let Some(intent) = &publication_intent {
            intent.validate_pending_checkpoint(&self.project_recovery_reference())?;
        }
        self.create_executor(&mut work)?;
        if let Some(basis) = &mut self.basis {
            basis.choices = None;
            basis.existing_labor_capture = None;
        }
        if portfolio && self.portfolio.is_none() {
            self.initialize_portfolio(None, None, ordinary_clocks.as_ref(), &mut work)?;
        }
        self.initialization_failed = false;
        self.view(&mut Work::new(&work.current()?)?)
    }
    pub(crate) fn prepare_next(
        &mut self,
        expected: Digest32,
        c: &OperationContext,
    ) -> Result<View> {
        self.check(c, true)?;
        if self.original.as_ref().map(|p| p.digest) != Some(expected) {
            return Err(denied("next step must name the exact original plan"));
        }
        self.delegate(c, true, true, |frontier, execution, c| {
            frontier.prepare_next(execution, c).map(|_| ())
        })
    }
    pub(crate) fn review_prepared(
        &mut self,
        expected: Digest32,
        c: &OperationContext,
    ) -> Result<View> {
        self.check(c, true)?;
        if self.original.as_ref().map(|p| p.digest) != Some(expected) {
            return Err(denied("fresh review must name the exact original plan"));
        }
        self.delegate(c, false, true, |frontier, execution, c| {
            frontier.review_prepared(execution, c).map(|_| ())
        })
    }
    pub(crate) fn commit(
        &mut self,
        seal: Digest32,
        confirmed: bool,
        c: &OperationContext,
    ) -> Result<View> {
        self.check(c, true)?;
        self.delegate(c, false, true, |frontier, execution, c| {
            frontier.commit(seal, confirmed, execution, c).map(|_| ())
        })
    }
    pub(crate) fn wait(&mut self, c: &OperationContext) -> Result<View> {
        if self.stock_target_no_work.is_some() || self.stock_targets_no_work.is_some() {
            self.wait_stock_target(c)
        } else if self.portfolio.is_some() {
            self.wait_portfolio(c)
        } else {
            self.wait_with_goal(c)
        }
    }
    pub(crate) fn cancel(&mut self, c: &OperationContext) -> Result<View> {
        if self.stock_target_no_work.is_some() || self.stock_targets_no_work.is_some() {
            return self.cancel_stock_target(c);
        }
        self.check(c, true)?;
        self.delegate(c, false, false, |frontier, execution, c| {
            let step = frontier
                .inspect(c)?
                .entries
                .iter()
                .find(|entry| entry.phase == Phase::Prepared)
                .map(|entry| entry.step)
                .ok_or_else(|| {
                    invalid("no retained prepared step to cancel; reconcile uncertain work")
                })?;
            frontier.cancel_prepared(step, execution, c).map(|_| ())
        })
    }
    fn delegate(
        &mut self,
        c: &OperationContext,
        prime_labor: bool,
        insertion_guard: bool,
        action: impl FnOnce(&mut Coordinator<File>, &mut Execution, &OperationContext) -> Result<()>,
    ) -> Result<View> {
        let result = self.delegate_inner(c, prime_labor, insertion_guard, action);
        if result.is_err() {
            self.abandon_preparation();
        }
        result
    }
    fn delegate_inner(
        &mut self,
        c: &OperationContext,
        prime_labor: bool,
        insertion_guard: bool,
        action: impl FnOnce(&mut Coordinator<File>, &mut Execution, &OperationContext) -> Result<()>,
    ) -> Result<View> {
        let mut work = Work::new(c)?;
        let output = work.take(256 * MIB)?;
        self.arm_dispatch(&mut work)?;
        if let Some(custody) = &self.custody {
            custody.verify(&work.current()?)?;
        }
        if insertion_guard {
            self.arm_stock_targets_prefix(&mut work)?;
        }
        let frontier = self
            .frontier
            .as_mut()
            .ok_or_else(|| invalid("no original combined execution"))?;
        let execution = self
            .execution
            .as_mut()
            .ok_or_else(|| invalid("combined executor is unavailable"))?;
        // The labor owner resolves canonical unit IDs before its first native
        // capture. Its current-operation route must therefore be primed through
        // a fresh authorized citizen read, never by reviving a prior generation.
        if prime_labor
            && self
                .original
                .as_ref()
                .and_then(|p| p.steps.first())
                .is_some_and(|step| matches!(step.action, Action::SetLabor { .. }))
            && frontier.inspect(&work.take(8 * MIB)?)?.next_ready == Some(dfmcp_core::StepId::ZERO)
        {
            execution.refresh_original_evidence(&work.take(32 * MIB)?, |evidence, current| {
                evidence.prime(current)
            })?;
        }
        let result = action(frontier, execution, &work.rest(MAX_FRONTIER_BYTES)?);
        if let Some(custody) = &self.custody {
            custody.disarm()?;
        }
        if let Err(cause) = result {
            self.abandon_preparation();
            return Err(cause);
        }
        self.config.current()?;
        let mut output = output;
        output.budget.max_wall_millis = output
            .budget
            .max_wall_millis
            .min(work.current()?.budget.max_wall_millis);
        self.view(&mut Work::new(&output)?)
    }
}
