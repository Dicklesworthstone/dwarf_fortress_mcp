#![forbid(unsafe_code)]

//! Whole-layout distinct-item assignment using one captured terrain route model.
//! Same-level Manhattan limits remain hard eligibility filters; shortest observed
//! candidate-route steps are the global cost. Neither a route nor an exact-item
//! proposal establishes native pathfinding, placement, future access or custody.
//! Beads: df-dfhack-bridge-plane-c-pic.3 / df-dfhack-bridge-plane-c-pic.4.

use crate::furniture_allocation::{self as allocation, Allocation, Candidate, Request};
use crate::furniture_supply::{FurnitureAvailability, ItemEvidence, SUPPLY_POLICY};
use crate::live_map::map_error;
use crate::live_operations::item_entity_id;
use crate::live_spatial::SpatialStateView;
use crate::operations_analysis::{AnalysisHandle, OperationsStateView};
use dfmcp_core::{
    Capability, DfmcpError, Digest32, ErrorCode, OperationContext, Result, RiskTier, StateAnchor,
};
use dfmcp_world::map_reachability::{MapCheckError, Reachability};
use dfmcp_world::map_region::{Cell, MAX_ROUTE_WORK, MapRegion};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

mod optimal;
mod sequence;
mod source;
mod supply;

pub use dfmcp_world::map_region::ROUTE_POLICY;
pub use optimal::{
    DeliveryOptimization, MAX_SEARCH_NODES, OPTIMIZATION_POLICY, OPTIMIZATION_SCOPE,
    OptimizationOptions, OptimizedReport, plan_optimized, plan_optimized_with_check,
};
pub use sequence::{
    DeliveryBlockage, DeliveryRoute, DeliverySequence, DeliveryStatus, SEQUENCE_MODEL,
    SEQUENCE_POLICY, SEQUENCE_SCOPE,
};
pub use supply::{
    SUPPLY_GROWTH_POLICY, SupplyBlocker, SupplyOptions, SupplyQuantity, SupplyReport, SupplyTarget,
    inventory_content_digest, plan_supply, plan_supply_with_check,
};

pub const POLICY: &str = "dfmcp.route-furniture-allocation/1";
pub const PATH_POLICY: &str = "target-rooted-bfs-stable-tile-index/1";
pub const MAX_ROUTE_STEPS: u32 = 16_383;
pub const MAX_WORK: u64 = crate::furniture_supply::MAX_WORK;
const MAX_ATTACHMENTS: usize = 65_536;

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}
fn exhausted(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}
fn invariant(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}
fn map_check_error(error: MapCheckError<DfmcpError>) -> DfmcpError {
    match error {
        MapCheckError::Map(error) => map_error(error),
        MapCheckError::Control(error) => error,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub max_route_steps: u32,
    pub maximum_work: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetIssue {
    pub slot: String,
    pub target: [u32; 3],
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteEvidence {
    pub item_id: u32,
    pub source: [u32; 3],
    pub target: [u32; 3],
    pub steps: u32,
    /// Commits the complete canonical item-to-target candidate path, not a
    /// truncated example. The path is not an instruction to a native unit.
    pub path_witness: Digest32,
    /// Whether the selected path itself touches a captured-region face.
    pub touched_region_boundary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub anchor: StateAnchor,
    /// Full enclosing spatial/citizen source, including unselected items.
    pub source_digest: Digest32,
    /// The complete embedded map/1.5 source, not merely selected route cells.
    pub map_digest: Digest32,
    pub request: Request,
    pub max_route_steps: u32,
    /// None means a target was unestablished, never a certified zero supply.
    /// Within this report, assignment distance and total_distance are route
    /// steps. The request's max_distance still means same-level Manhattan.
    pub allocation: Option<Allocation>,
    pub unestablished_targets: Vec<TargetIssue>,
    /// Only selected items or the complete Hall shortage's candidate neighbors.
    pub items: BTreeMap<u32, ItemEvidence>,
    pub routes: BTreeMap<String, RouteEvidence>,
    /// One disjoint supply-policy reason per observed item. Route compatibility
    /// is slot-dependent and is reported separately in compatible_counts.
    pub item_counts: BTreeMap<&'static str, u64>,
    pub observed_items: usize,
    pub candidate_count: usize,
    pub source_records: usize,
    pub source_bytes: u64,
    pub work_units: u64,
}

/// Initial allocation evidence and a separately modeled complete delivery order.
/// A blocked sequence retains diagnostic selections, never an executable plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequencedReport {
    pub original: Report,
    pub effective_request: Request,
    /// Absent when the initial allocation was short or a target unestablished.
    pub delivery_sequence: Option<DeliverySequence>,
    /// Cumulative admission, allocation, sequencing and witness work.
    pub work_units: u64,
}

struct Work<'a> {
    started: Instant,
    wall_millis: u64,
    used: u64,
    maximum: u64,
    check: &'a mut dyn FnMut() -> Result<()>,
}
impl<'a> Work<'a> {
    fn new(
        maximum: u64,
        wall_millis: u64,
        check: &'a mut dyn FnMut() -> Result<()>,
    ) -> Result<Self> {
        if maximum == 0 || maximum > MAX_WORK || wall_millis == 0 {
            return Err(exhausted("invalid furniture route work allowance"));
        }
        let mut work = Self {
            started: Instant::now(),
            wall_millis,
            used: 0,
            maximum,
            check,
        };
        work.checkpoint()?;
        Ok(work)
    }
    fn within_allowance(&self) -> Result<()> {
        if self.used > self.maximum
            || self.started.elapsed().as_millis() >= u128::from(self.wall_millis)
        {
            return Err(exhausted(
                "furniture route allocation exhausted its shared allowance",
            ));
        }
        Ok(())
    }
    fn checkpoint(&mut self) -> Result<()> {
        self.within_allowance()?;
        (self.check)()?;
        self.within_allowance()
    }
    fn charge(&mut self, units: u64) -> Result<()> {
        let previous = self.used / 256;
        self.used = self
            .used
            .checked_add(units)
            .ok_or_else(|| exhausted("furniture route work overflow"))?;
        self.within_allowance()?;
        if self.used / 256 != previous {
            self.checkpoint()?;
        }
        Ok(())
    }
}

fn field(map: &MapRegion, target: [u32; 3], work: &mut Work<'_>) -> Result<Reachability> {
    work.checkpoint()?;
    let remaining = work.maximum.saturating_sub(work.used).min(MAX_ROUTE_WORK);
    if remaining == 0 {
        return Err(exhausted("no furniture route work remains"));
    }
    let field = Reachability::compute_checked(map, &[target], remaining, || work.checkpoint())
        .map_err(map_check_error)?;
    work.charge(field.work_units)?;
    Ok(field)
}

/// Keep one flood and at most N*N matching edges, never a slots-by-inventory
/// distance matrix or a path per candidate. Full counts are retained before
/// top-N reduction, so a shortage remains a complete-model Hall witness.
fn allocate_model(
    map: &MapRegion,
    request: &Request,
    candidates: &[Candidate],
    max_route_steps: u32,
    work: &mut Work<'_>,
) -> Result<Allocation> {
    let n = request.slots.len();
    let mut counts = vec![0u32; n];
    let mut best = vec![BTreeSet::new(); n];
    for (row, slot) in request.slots.iter().enumerate() {
        let routes = field(map, slot.target, work)?;
        for candidate in candidates {
            work.charge(1)?;
            if allocation::distance(slot, candidate).is_none() {
                continue;
            }
            let Some(steps) = routes.distance_to(candidate.position) else {
                continue;
            };
            if steps > max_route_steps {
                continue;
            }
            counts[row] = counts[row]
                .checked_add(1)
                .ok_or_else(|| invariant("furniture route compatibility count overflow"))?;
            best[row].insert((steps, candidate.native_id));
            if best[row].len() > n {
                let _ = best[row].pop_last();
            }
        }
    }
    allocation::finish(request, counts, best, &mut || work.charge(1))
}

#[derive(Clone, Copy)]
struct SourcePin {
    anchor: StateAnchor,
    source_digest: Digest32,
    map_digest: Digest32,
}

fn selected_routes(
    map: &MapRegion,
    request: &Request,
    allocation: &Allocation,
    items: &BTreeMap<u32, ItemEvidence>,
    pin: SourcePin,
    work: &mut Work<'_>,
) -> Result<BTreeMap<String, RouteEvidence>> {
    let mut routes = BTreeMap::new();
    for (slot, assignment) in request.slots.iter().zip(&allocation.assignments) {
        work.charge(1)?;
        if assignment.slot != slot.name {
            return Err(invariant(
                "furniture route assignment lost normalized slot order",
            ));
        }
        let item = items
            .get(&assignment.item_id)
            .ok_or_else(|| invariant("furniture route item evidence missing"))?;
        let field = field(map, slot.target, work)?;
        if field.distance_to(item.candidate.position) != Some(assignment.distance) {
            return Err(invariant("selected furniture route cost changed"));
        }
        // Pay for the entire extraction before copying it. Encoding below also
        // charges/checks every coordinate; at most one bounded path is retained.
        work.charge(u64::from(assignment.distance) + 1)?;
        let mut path = field
            .path_to_checked(item.candidate.position, || work.checkpoint())
            .map_err(map_check_error)?
            .ok_or_else(|| invariant("selected furniture route disappeared"))?;
        path.reverse();
        if path.len() != assignment.distance as usize + 1
            || path.first() != Some(&item.candidate.position)
            || path.last() != Some(&slot.target)
        {
            return Err(invariant(
                "selected furniture route has invalid endpoints or length",
            ));
        }
        let mut bytes = b"dfmcp-spatial-furniture-route-witness/1\0".to_vec();
        for policy in [POLICY, SUPPLY_POLICY, ROUTE_POLICY, PATH_POLICY] {
            bytes.extend_from_slice(&(policy.len() as u32).to_be_bytes());
            bytes.extend_from_slice(policy.as_bytes());
        }
        for value in [
            pin.anchor.fortress_id.get(),
            pin.anchor.cursor.epoch,
            pin.anchor.cursor.sequence,
            pin.anchor.tick.0,
        ] {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        for digest in [pin.anchor.state_hash, pin.source_digest, pin.map_digest] {
            bytes.extend_from_slice(digest.as_bytes());
        }
        bytes.extend_from_slice(&item.handle.entity_id.get().to_be_bytes());
        bytes.extend_from_slice(&item.handle.generation.to_be_bytes());
        bytes.extend_from_slice(&item.handle.revision.to_be_bytes());
        bytes.extend_from_slice(&assignment.item_id.to_be_bytes());
        bytes.extend_from_slice(&assignment.distance.to_be_bytes());
        let mut touched_region_boundary = false;
        for coordinate in &path {
            work.charge(1)?;
            touched_region_boundary |= (0..3).any(|axis| {
                coordinate[axis] == map.region.origin[axis]
                    || coordinate[axis] == map.region.origin[axis] + map.region.size[axis] - 1
            });
            for value in coordinate {
                bytes.extend_from_slice(&value.to_be_bytes());
            }
        }
        work.checkpoint()?;
        let path_witness = Digest32::of_bytes(&bytes);
        work.checkpoint()?;
        routes.insert(
            slot.name.clone(),
            RouteEvidence {
                item_id: assignment.item_id,
                source: item.candidate.position,
                target: slot.target,
                steps: assignment.distance,
                path_witness,
                touched_region_boundary,
            },
        );
    }
    Ok(routes)
}

pub fn plan<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
) -> Result<Report> {
    plan_with_check(
        state,
        context,
        folder,
        site,
        requested,
        options,
        &mut || Ok(()),
    )
}

/// Read one privately published coherent source under Query authority. The
/// sealed operations view retains enclosing generations and source custody.
/// Callbacks may only restrict authority and are checked before source work,
/// throughout bounded scans/floods/matching, and before any complete result.
/// Bounded source hashing is synchronous, with checks on both sides. The
/// shared wall deadline never renews between targets or path witnesses.
pub fn plan_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Report> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    let mut work = Work::new(options.maximum_work, context.budget.max_wall_millis, check)?;
    plan_with_work(state, context, folder, site, requested, options, &mut work)
}

/// Preserve the initial selected items and find a complete dependency-respecting
/// delivery order after conservatively deleting every earlier placement target.
/// This opt-in model grants no placement or future native routing authority.
pub fn plan_sequenced<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
) -> Result<SequencedReport> {
    plan_sequenced_with_check(
        state,
        context,
        folder,
        site,
        requested,
        options,
        &mut || Ok(()),
    )
}

/// One owner check, work allowance and nonrenewing deadline spans initial source
/// admission, allocation, complete delivery search and forward path witnesses.
pub fn plan_sequenced_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<SequencedReport> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    let mut work = Work::new(options.maximum_work, context.budget.max_wall_millis, check)?;
    let original = plan_with_work(state, context, folder, site, requested, options, &mut work)?;
    let (effective_request, delivery_sequence) = if original
        .allocation
        .as_ref()
        .is_some_and(|a| a.shortage.is_none())
    {
        let map = &state
            .spatial_observation()
            .ok_or_else(|| invariant("sequenced furniture source disappeared"))?
            .terrain()
            .map;
        let (effective, sequence) = sequence::sequence(map, &original, &mut work)?;
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        work.charge(1)?;
        work.checkpoint()?;
        (effective, Some(sequence))
    } else {
        // Keep the original unknown/shortage outcome and accounting. No
        // order can be certified without a complete initial assignment.
        (original.request.clone(), None)
    };
    Ok(SequencedReport {
        original,
        effective_request,
        delivery_sequence,
        work_units: work.used,
    })
}

fn plan_with_work<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    work: &mut Work<'_>,
) -> Result<Report> {
    plan_with_candidates(state, context, folder, site, requested, options, work)
        .map(|(report, _)| report)
}

/// Retain the complete qualified candidates internally for opt-in joint search.
/// Existing callers discard this vector without changing any admission, work or
/// result bytes. Published reports still contain only selected/shortage evidence.
fn plan_with_candidates<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    work: &mut Work<'_>,
) -> Result<(Report, Vec<Candidate>)> {
    if options.max_route_steps > MAX_ROUTE_STEPS {
        return Err(invalid(
            "furniture route step bound exceeds the captured map ceiling",
        ));
    }
    if folder.is_empty() || folder.len() > 512 || folder.contains('\0') || site > i32::MAX as u32 {
        return Err(invalid("invalid requested furniture fortress identity"));
    }
    let spatial = state.spatial_observation().ok_or_else(|| {
        invalid("furniture route allocation requires a published spatial capture")
    })?;
    let observation = spatial.operations();
    let terrain = spatial.terrain();
    let map = &terrain.map;
    let snapshot = state
        .operations_snapshot()
        .ok_or_else(|| invariant("furniture route canonical projection is absent"))?;
    if context.anchor != snapshot.anchor() {
        return Err(DfmcpError::new(
            ErrorCode::StaleAnchor,
            "furniture route allocation names another observation",
        ));
    }
    if observation.jobs.world_folder != folder
        || i64::from(observation.jobs.site_id) != i64::from(site)
    {
        return Err(DfmcpError::new(
            ErrorCode::StaleAnchor,
            "furniture route request belongs to another fortress",
        ));
    }
    if observation.items.len() > allocation::MAX_CANDIDATES
        || observation.attachments.len() > MAX_ATTACHMENTS
        || map.cells.len() != map.region.volume().map_err(map_error)?
    {
        return Err(exhausted(
            "furniture route allocation exceeds its complete source bound",
        ));
    }
    // All records and backing fact values count, even for a one-slot request.
    // This uses the source allowance; hosts reserve output bytes separately.
    let source_cost = source::preflight(snapshot, context, work)?;
    // Privately published source codecs additionally enforce raw byte ceilings.
    work.charge(
        (observation.items.len() + observation.attachments.len() + map.cells.len()) as u64,
    )?;
    work.checkpoint()?;
    if !snapshot.hash_is_valid() {
        return Err(invariant("furniture route source hash is invalid"));
    }
    let source_digest = state.operations_source_digest()?;
    let map_digest = terrain.source_digest()?;
    work.checkpoint()?;
    let request = allocation::normalize(requested, &mut || work.charge(1))?;
    let mut excluded = BTreeSet::new();
    for &id in &request.excluded_items {
        work.charge(1)?;
        excluded.insert(id);
    }
    let availability = FurnitureAvailability::new(observation, &mut || work.charge(1))?;
    let mut candidates = Vec::new();
    let mut item_counts = BTreeMap::new();
    for item in &observation.items {
        work.charge(1)?;
        let candidate = match availability.classify(item) {
            Ok(candidate) if !excluded.contains(&item.native_id) => candidate,
            Ok(_) => {
                *item_counts.entry("explicitly_excluded_item").or_insert(0) += 1;
                continue;
            }
            Err(reason) => {
                *item_counts.entry(reason).or_insert(0) += 1;
                continue;
            }
        };
        allocation::validate_candidate(&candidate)?;
        candidates.push(candidate);
        *item_counts.entry("candidate_furniture").or_insert(0) += 1;
    }
    let mut unestablished_targets = Vec::new();
    for slot in &request.slots {
        work.charge(1)?;
        let reason = match map.region.index(slot.target).and_then(|i| map.cells.get(i)) {
            None => Some("outside_observed_region"),
            Some(Cell::Hidden) => Some("hidden_target"),
            Some(Cell::Unallocated) => Some("unallocated_target"),
            Some(Cell::Visible(tile)) if !tile.candidate() => Some("excluded_route_tile"),
            Some(Cell::Visible(_)) => None,
        };
        if let Some(reason) = reason {
            unestablished_targets.push(TargetIssue {
                slot: slot.name.clone(),
                target: slot.target,
                reason,
            });
        }
    }
    work.checkpoint()?;
    let allocation = if unestablished_targets.is_empty() {
        Some(allocate_model(
            map,
            &request,
            &candidates,
            options.max_route_steps,
            work,
        )?)
    } else {
        None
    };
    let mut named = BTreeSet::new();
    if let Some(result) = &allocation {
        for assignment in &result.assignments {
            work.charge(1)?;
            named.insert(assignment.item_id);
        }
        if let Some(shortage) = &result.shortage {
            for &id in &shortage.candidate_items {
                work.charge(1)?;
                named.insert(id);
            }
        }
    }
    let mut items = BTreeMap::new();
    for candidate in &candidates {
        work.charge(1)?;
        if !named.contains(&candidate.native_id) {
            continue;
        }
        let id = item_entity_id(candidate.native_id);
        let entity = snapshot
            .graph
            .entities
            .get(&id)
            .ok_or_else(|| invariant("routed furniture lost its canonical entity"))?;
        items.insert(
            candidate.native_id,
            ItemEvidence {
                candidate: *candidate,
                handle: AnalysisHandle {
                    entity_id: id,
                    generation: entity.generation,
                    revision: entity.revision,
                },
            },
        );
    }
    if items.len() != named.len() {
        return Err(invariant(
            "furniture route allocation lost original item evidence",
        ));
    }
    let pin = SourcePin {
        anchor: snapshot.anchor(),
        source_digest,
        map_digest,
    };
    let routes = if let Some(result) = &allocation {
        selected_routes(map, &request, result, &items, pin, work)?
    } else {
        BTreeMap::new()
    };
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    work.charge(1)?;
    work.checkpoint()?;
    Ok((
        Report {
            anchor: pin.anchor,
            source_digest,
            map_digest,
            request,
            max_route_steps: options.max_route_steps,
            allocation,
            unestablished_targets,
            items,
            routes,
            item_counts,
            observed_items: observation.items.len(),
            candidate_count: candidates.len(),
            source_records: source_cost.records,
            source_bytes: source_cost.bytes,
            work_units: work.used,
        },
        candidates,
    ))
}

#[cfg(test)]
#[path = "furniture_route_allocation_tests.rs"]
mod tests;
