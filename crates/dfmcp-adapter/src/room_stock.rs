//! Exact inventory deficits for a retained original room. Terrain, routes,
//! future output position, native eligibility and room completion remain unknown.
use crate::furniture_allocation::{self as allocation, Kind, Request};
use crate::furniture_supply::FurnitureAvailability;
use crate::live_operations::{self, LiveOperationsObservation};
use crate::operations_analysis::OperationsStateView;
use crate::room_intent::RoomIntent;
use dfmcp_core::{
    Capability, DfmcpError, Digest32, EntityId, ErrorCode, OperationContext, Result, RiskTier,
    StateAnchor,
};
use dfmcp_world::{EntityKind, FactSource, Value, WorldSnapshot};
use std::time::Instant;
// Complete graph admission also covers unselected fields, presence and overlays.
#[allow(clippy::duplicate_mod)]
#[path = "furniture_route_allocation/source.rs"]
mod source;
pub const POLICY: &str = "complete-original-room-furniture-deficits/1";
pub const MAX_WORK: u64 = 1_000_000;
pub const MAX_ORDER_AMOUNT: u32 = 100;
fn exhausted(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}
fn invariant(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}
fn stale() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::StaleAnchor,
        "room stock requires the selected original fortress and observation",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindAssessment {
    pub kind: Kind,
    pub required_slots: u32,
    /// Global native quantity before original exclusions and slot constraints.
    pub available_units: u64,
    pub maximum_assignable: u32,
    pub additional_needed: u32,
    pub target_units: u64,
    pub constrained: bool,
    pub matching_jobs: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockTarget {
    pub kind: Kind,
    pub minimum_stack_units: u64,
    pub max_order_amount: u32,
}
impl StockTarget {
    pub fn recipe(&self) -> &'static str {
        recipe(self.kind)
    }
}
pub const fn recipe(kind: Kind) -> &'static str {
    match kind {
        Kind::Bed => "wooden_bed",
        Kind::Chair => "wooden_chair",
        Kind::Table => "wooden_table",
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    SourceUnpaused,
    ConstrainedDeficit(Kind),
    MatchingProduction(Kind),
    UnknownOutputProduction,
}
impl Blocker {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SourceUnpaused => "source_unpaused",
            Self::ConstrainedDeficit(_) => "constrained_deficit",
            Self::MatchingProduction(_) => "matching_production",
            Self::UnknownOutputProduction => "unknown_output_production",
        }
    }
    pub const fn kind(self) -> Option<Kind> {
        match self {
            Self::ConstrainedDeficit(kind) | Self::MatchingProduction(kind) => Some(kind),
            Self::SourceUnpaused | Self::UnknownOutputProduction => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub anchor: StateAnchor,
    /// Complete enclosing operations/spatial/citizen source.
    pub source_digest: Digest32,
    /// Exact nested source, including its producer-local generation.
    pub inventory_source_digest: Digest32,
    /// Complete census content across producer-local generations; no authority.
    pub inventory_census_digest: Digest32,
    pub room_intent_digest: Digest32,
    pub furniture_request_digest: Digest32,
    pub paused: bool,
    pub rows: Vec<KindAssessment>,
    /// All positive eligible deficits together, or none; grants no authority.
    pub targets: Vec<StockTarget>,
    pub blockers: Vec<Blocker>,
    pub source_records: usize,
    pub source_bytes: u64,
    pub work_units: u64,
    pub maximum_work: u64,
    pub analysis_digest: Digest32,
}
impl Report {
    pub fn status(&self) -> &'static str {
        if !self.blockers.is_empty() {
            "blocked"
        } else if self.targets.is_empty() {
            "available_at_sample"
        } else {
            "stock_proposed"
        }
    }
    pub fn proposal_available(&self) -> bool {
        !self.targets.is_empty()
    }
}
struct Work<'a> {
    context: &'a OperationContext,
    check: &'a mut dyn FnMut() -> Result<()>,
    started: Instant,
    used: u64,
    maximum: u64,
}
impl Work<'_> {
    fn within_allowance(&self) -> Result<()> {
        if self.used > self.maximum
            || self.started.elapsed().as_millis() >= u128::from(self.context.budget.max_wall_millis)
        {
            return Err(exhausted(
                "room stock exhausted its shared work or wall allowance",
            ));
        }
        Ok(())
    }
    fn checkpoint(&mut self) -> Result<()> {
        self.within_allowance()?;
        self.context
            .authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        (self.check)()?;
        self.within_allowance()
    }
    fn charge(&mut self, units: u64) -> Result<()> {
        let previous = self.used;
        self.used = self
            .used
            .checked_add(units)
            .ok_or_else(|| exhausted("room stock work overflow"))?;
        self.within_allowance()?;
        if self.used / 256 != previous / 256 {
            self.checkpoint()?;
        }
        Ok(())
    }
}

/// Admit the entire native Operations/1.3 payload before validation allocations
/// or encoding. The enclosing publisher may use Operations/1.4.
fn inventory_bytes(observed: &LiveOperationsObservation, work: &mut Work<'_>) -> Result<u64> {
    if observed.items.len() > live_operations::MAX_ITEMS
        || observed.buildings.len() > live_operations::MAX_BUILDINGS
        || observed.attachments.len() > live_operations::MAX_ATTACHMENTS
        || observed.jobs.jobs.len() > crate::live_jobs::MAX_JOBS
    {
        return Err(exhausted(
            "room stock exceeds the native Operations/1.3 roster bound",
        ));
    }
    let mut bytes = 32u64 + 31 + observed.jobs.world_folder.len() as u64;
    for job in &observed.jobs.jobs {
        work.charge(1)?;
        bytes = bytes.saturating_add(
            40 + job.type_key.len() as u64
                + job.reaction.len() as u64
                + 4 * u64::from(job.worker_native_id.is_some())
                + 4 * u64::from(job.holder_native_id.is_some()),
        );
    }
    for building in &observed.buildings {
        work.charge(1)?;
        bytes = bytes.saturating_add(38 + building.type_key.len() as u64);
    }
    for item in &observed.items {
        work.charge(1)?;
        bytes = bytes.saturating_add(
            44 + item.type_key.len() as u64
                + 4 * u64::from(item.container_native_id.is_some())
                + 4 * u64::from(item.holder_building_native_id.is_some()),
        );
    }
    bytes = bytes.saturating_add((observed.attachments.len() as u64).saturating_mul(16));
    work.charge(observed.attachments.len() as u64)?;
    if bytes > live_operations::MAX_OPERATIONS_BYTES as u64 {
        return Err(exhausted(
            "room stock exceeds the native Operations/1.3 payload bound",
        ));
    }
    Ok(bytes
        .saturating_add(observed.jobs.df_version.len() as u64)
        .saturating_add(observed.jobs.dfhack_version.len() as u64)
        .saturating_add(128))
}

/// Published spatial provenance binds the complete raw source. Reuse it after
/// graph admission/hash verification instead of re-encoding unrelated terrain.
/// Other sealed views encode the admitted roster or return a cached identity.
fn enclosing_source<S: OperationsStateView + ?Sized>(
    state: &S,
    snapshot: &WorldSnapshot,
) -> Result<Digest32> {
    let root = snapshot
        .graph
        .entities
        .get(&EntityId::new(1))
        .ok_or_else(|| invariant("room stock source lacks its fortress root"))?;
    if root.kind != EntityKind::Fortress || root.generation == 0 || root.revision == 0 {
        return Err(invariant("room stock source fortress identity is invalid"));
    }
    if let Some(profile) = root.fields.get("observation_profile") {
        let expected = match profile.known_value() {
            Some(Value::Text(value)) if value == "spatial/1.6" => "spatial/1.6.capture",
            Some(Value::Text(value)) if value == "spatial/1.8" => "spatial/1.8.capture",
            _ => return Err(invariant("room stock source profile is not established")),
        };
        if profile.observed_at != snapshot.tick
            || profile.source != FactSource::DfhackField(expected.to_owned())
            || profile.source_digest == Digest32::ZERO
        {
            return Err(invariant("room stock source profile provenance is invalid"));
        }
        Ok(profile.source_digest)
    } else {
        state.operations_source_digest()
    }
}

/// Analyze the whole original under one source and current Query allowance.
/// Internal per-kind copies omit delivery dependencies only. Original material,
/// subtype, exclusions, same-level and distance constraints remain in matching.
/// Any constrained deficient kind or competing production blocks all targets.
pub fn assess_with_check<S: OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Report> {
    if maximum_work == 0 || maximum_work > MAX_WORK {
        return Err(exhausted(
            "room stock requires a bounded positive work allowance",
        ));
    }
    let mut work = Work {
        context,
        check,
        started: Instant::now(),
        used: 0,
        maximum: maximum_work,
    };
    work.checkpoint()?;
    let observed = state.operations_observation().ok_or_else(stale)?;
    let snapshot = state.operations_snapshot().ok_or_else(stale)?;
    if context.anchor != snapshot.anchor()
        || observed.jobs.world_folder != room.furniture().folder()
        || i64::from(observed.jobs.site_id) != i64::from(room.furniture().site())
        || observed.jobs.tick() != context.anchor.tick
        || observed.jobs.paused != snapshot.paused
    {
        return Err(stale());
    }
    let source_cost = source::preflight(snapshot, context, &mut work)?;
    let raw_bytes = inventory_bytes(observed, &mut work)?;
    let records = (observed.items.len()
        + observed.buildings.len()
        + observed.attachments.len()
        + observed.jobs.jobs.len()) as u64;
    // Graph hashing, encodings/validation sets, candidate sets, bounded matching
    // scratch and original bytes are admitted before allocation or hashing.
    let scratch = source_cost
        .bytes
        .saturating_mul(2)
        .saturating_add(raw_bytes.saturating_mul(4))
        .saturating_add(records.saturating_mul(384))
        .saturating_add((room.canonical_bytes().len() as u64).saturating_mul(4))
        .saturating_add(65_536);
    if scratch > context.budget.max_bytes {
        return Err(exhausted(
            "room stock exceeds its complete-source and scratch byte allowance",
        ));
    }
    // Prepay bounded synchronous validation/hash phases, keeping one deadline.
    work.charge(source_cost.bytes / 64 + raw_bytes / 16 + records * 96 + 1)?;
    work.checkpoint()?;
    if !snapshot.hash_is_valid() {
        return Err(invariant("room stock source hash is invalid"));
    }
    work.checkpoint()?;
    if observed.jobs.fortress_id()? != context.anchor.fortress_id {
        return Err(stale());
    }
    let source_digest = enclosing_source(state, snapshot)?;
    work.checkpoint()?;
    let inventory_source_digest = observed.source_digest()?;
    work.checkpoint()?;
    let inventory_census_digest = observed.inventory_census_digest()?;
    work.checkpoint()?;
    let availability = FurnitureAvailability::new(observed, &mut || work.charge(1))?;
    let mut candidates = Vec::new();
    for item in &observed.items {
        work.charge(1)?;
        if let Ok(candidate) = availability.classify(item) {
            candidates.push(candidate);
        }
    }
    let request = room.furniture().request();
    let mut rows = Vec::new();
    let mut blockers = Vec::new();
    if !observed.jobs.paused {
        blockers.push(Blocker::SourceUnpaused);
    }
    for kind in [Kind::Bed, Kind::Chair, Kind::Table] {
        work.checkpoint()?;
        let slots: Vec<_> = request
            .slots
            .iter()
            .filter(|slot| slot.kind == kind)
            .map(|slot| {
                let mut copy = slot.clone();
                copy.after.clear();
                copy
            })
            .collect();
        if slots.is_empty() {
            continue;
        }
        let constrained = slots
            .iter()
            .any(|slot| slot.material.is_some() || slot.subtype.is_some());
        let required_slots = slots.len() as u32;
        let mut available = Vec::new();
        for candidate in &candidates {
            work.charge(1)?;
            if candidate.kind == kind {
                available.push(*candidate);
            }
        }
        let available_units = available.len() as u64;
        let part = Request {
            slots,
            excluded_items: request.excluded_items.clone(),
        };
        let matched = allocation::allocate(&part, &available, &mut || work.charge(1))?;
        let maximum_assignable = matched.maximum_assignable as u32;
        let additional_needed = required_slots
            .checked_sub(maximum_assignable)
            .ok_or_else(|| invariant("room stock matching exceeds original demand"))?;
        let mut matching_jobs = 0;
        for job in &observed.jobs.jobs {
            work.charge(1)?;
            let producer = match kind {
                Kind::Bed => "ConstructBed",
                Kind::Chair => "ConstructThrone",
                Kind::Table => "ConstructTable",
            };
            if job.type_key == producer {
                matching_jobs += 1;
            }
        }
        if additional_needed > 0 {
            if constrained {
                blockers.push(Blocker::ConstrainedDeficit(kind));
            }
            if matching_jobs > 0 {
                blockers.push(Blocker::MatchingProduction(kind));
            }
        }
        rows.push(KindAssessment {
            kind,
            required_slots,
            available_units,
            maximum_assignable,
            additional_needed,
            target_units: available_units + u64::from(additional_needed),
            constrained,
            matching_jobs,
        });
    }
    let mut unknown_output = false;
    for job in &observed.jobs.jobs {
        work.charge(1)?;
        unknown_output |= job.type_key == "CustomReaction" || !job.reaction.is_empty();
    }
    if unknown_output && rows.iter().any(|row| row.additional_needed > 0) {
        blockers.push(Blocker::UnknownOutputProduction);
    }
    let targets = if blockers.is_empty() {
        rows.iter()
            .filter(|row| row.additional_needed > 0)
            .map(|row| StockTarget {
                kind: row.kind,
                minimum_stack_units: row.target_units,
                max_order_amount: MAX_ORDER_AMOUNT,
            })
            .collect()
    } else {
        Vec::new()
    };
    work.charge(room.canonical_bytes().len() as u64 / 64 + 64)?;
    work.checkpoint()?;
    let mut report = Report {
        anchor: snapshot.anchor(),
        source_digest,
        inventory_source_digest,
        inventory_census_digest,
        room_intent_digest: room.digest(),
        furniture_request_digest: room.furniture().digest(),
        paused: observed.jobs.paused,
        rows,
        targets,
        blockers,
        source_records: source_cost.records,
        source_bytes: source_cost.bytes + raw_bytes,
        work_units: work.used,
        maximum_work,
        analysis_digest: Digest32::ZERO,
    };
    report.analysis_digest = analysis_digest(&report, room, context);
    work.checkpoint()?;
    Ok(report)
}
fn field(bytes: &mut Vec<u8>, value: &[u8]) {
    bytes.extend_from_slice(&(value.len() as u64).to_be_bytes());
    bytes.extend_from_slice(value);
}
fn analysis_digest(report: &Report, room: &RoomIntent, context: &OperationContext) -> Digest32 {
    let mut bytes = POLICY.as_bytes().to_vec();
    bytes.push(0);
    field(&mut bytes, room.canonical_bytes());
    for digest in [
        report.anchor.state_hash,
        report.source_digest,
        report.inventory_source_digest,
        report.inventory_census_digest,
        report.room_intent_digest,
        report.furniture_request_digest,
    ] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    for value in [
        report.anchor.fortress_id.get(),
        report.anchor.cursor.epoch,
        report.anchor.cursor.sequence,
        report.anchor.tick.0,
        report.maximum_work,
        report.work_units,
        report.source_records as u64,
        report.source_bytes,
        context.budget.max_wall_millis,
        context.budget.max_game_ticks,
        u64::from(context.budget.max_entities),
        context.budget.max_bytes,
        u64::from(context.budget.max_output_tokens),
        u64::from(context.budget.max_actions),
    ] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.push(u8::from(report.paused));
    field(&mut bytes, report.status().as_bytes());
    bytes.push(report.rows.len() as u8);
    for row in &report.rows {
        field(&mut bytes, row.kind.as_str().as_bytes());
        for value in [
            u64::from(row.required_slots),
            row.available_units,
            u64::from(row.maximum_assignable),
            u64::from(row.additional_needed),
            row.target_units,
            u64::from(row.matching_jobs),
        ] {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        bytes.push(u8::from(row.constrained));
    }
    bytes.push(report.targets.len() as u8);
    for target in &report.targets {
        field(&mut bytes, target.recipe().as_bytes());
        bytes.extend_from_slice(&target.minimum_stack_units.to_be_bytes());
        bytes.extend_from_slice(&target.max_order_amount.to_be_bytes());
    }
    bytes.push(report.blockers.len() as u8);
    for blocker in &report.blockers {
        field(&mut bytes, blocker.as_str().as_bytes());
        field(
            &mut bytes,
            blocker.kind().map_or("", Kind::as_str).as_bytes(),
        );
    }
    Digest32::of_bytes(&bytes)
}

#[cfg(test)]
mod tests;
