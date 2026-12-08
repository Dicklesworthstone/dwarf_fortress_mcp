//! Complete-delivery cost optimization over one admitted captured route model.
//! Initial matching is a lower bound, not a complete-delivery objective.
//! Beads: df-franken-storage-mvcc-54h.4 / df-dfhack-bridge-plane-c-pic.3/.4.

use super::{
    Allocation, Candidate, ItemEvidence, Options, Report, Request, SequencedReport, SourcePin,
    Work, allocation, field, invalid, invariant, plan_with_candidates, selected_routes, sequence,
};
use crate::live_operations::item_entity_id;
use crate::live_spatial::SpatialStateView;
use crate::operations_analysis::{AnalysisHandle, OperationsStateView};
use dfmcp_core::{
    Capability, Digest32, OperationContext, Result, RiskTier,
};
use dfmcp_world::map_region::MapRegion;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_SEARCH_NODES: u32 = 4_096;
pub const OPTIMIZATION_POLICY: &str =
    "minimum-complete-delivery-cost-bounded-reverse-assignment/1";
pub const OPTIMIZATION_SCOPE: &str =
    "all_supplied_items_original_dependencies_captured_target_removal_model";
const TRACE_DOMAIN: &[u8] = b"dfmcp-optimal-delivery-search/1\0";
// One node, lower-bound and incoming-choice record per admitted node, plus
// one refused child and the domain. No full search tree or route field survives.
const MAX_TRACE_BYTES: usize = MAX_SEARCH_NODES as usize * 32 + 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptimizationOptions {
    pub max_search_nodes: u32,
    pub require_optimal: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryOptimization {
    pub max_search_nodes: u32,
    pub require_optimal: bool,
    pub visited_nodes: u32,
    pub bound_prunes: u32,
    pub matching_prunes: u32,
    pub complete_candidates: u32,
    pub improvements: u32,
    pub sink_probes: u32,
    pub search_complete: bool,
    pub node_limit_reached: bool,
    pub trace_digest: Digest32,
    pub cost_optimality_proven: bool,
    pub proof_basis: &'static str,
    pub best_complete_cost: Option<u64>,
    pub cost_lower_bound: u64,
    pub absolute_cost_gap: Option<u64>,
    pub initial_complete_cost: Option<u64>,
    pub infeasibility_proven_in_supplied_model: bool,
    pub selected_items_preserved: bool,
}

/// The baseline stays diagnostic and immutable. Only selected may be exported
/// as a complete proposal; strict-unproven and infeasible outcomes contain none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptimizedReport {
    pub initial: SequencedReport,
    pub selected: Option<SequencedReport>,
    /// Absent for an initial inventory shortage or unestablished target.
    pub optimization: Option<DeliveryOptimization>,
    pub work_units: u64,
}

#[derive(Clone)]
struct Selection {
    order: Vec<usize>,
    items: Vec<u32>,
    cost: u64,
}

#[derive(Default)]
struct Counters {
    visited_nodes: u32,
    bound_prunes: u32,
    matching_prunes: u32,
    complete_candidates: u32,
    improvements: u32,
    sink_probes: u32,
}

fn bump(counter: &mut u32) -> Result<()> {
    *counter = counter
        .checked_add(1)
        .ok_or_else(|| invariant("joint delivery counter overflow"))?;
    Ok(())
}

fn bit(row: usize) -> u64 {
    1u64 << row
}

struct Search<'a> {
    request: &'a Request,
    candidates: &'a [Candidate],
    graph: &'a sequence::Graph,
    targets: Vec<usize>,
    successors: Vec<u64>,
    relaxed: Vec<Vec<(u32, u32)>>,
    route_limit: u32,
    node_limit: u32,
    best: Option<Selection>,
    global_lower: u64,
    counters: Counters,
    trace: Vec<u8>,
    cutoff: bool,
}

impl Search<'_> {
    fn record(&mut self, bytes: &[u8], work: &mut Work<'_>) -> Result<()> {
        let length = self
            .trace
            .len()
            .checked_add(bytes.len())
            .ok_or_else(|| invariant("joint delivery trace size overflow"))?;
        if length > MAX_TRACE_BYTES {
            return Err(invariant("joint delivery trace exceeds its node bound"));
        }
        work.charge(bytes.len() as u64)?;
        self.trace.extend_from_slice(bytes);
        Ok(())
    }

    /// Distinct-item matching with mandatory predecessors removed is a lower
    /// bound for every total order. The static top-N rows retain enough unused
    /// candidates after any K suffix selections: N-K are still sufficient.
    fn lower_bound(
        &self,
        remaining: u64,
        used: &BTreeSet<u32>,
        work: &mut Work<'_>,
    ) -> Result<Option<u64>> {
        let count = remaining.count_ones() as usize;
        let mut slots = Vec::with_capacity(count);
        let mut counts = Vec::with_capacity(count);
        let mut best = Vec::with_capacity(count);
        for (row, slot) in self.request.slots.iter().enumerate() {
            work.charge(1)?;
            if remaining & bit(row) == 0 {
                continue;
            }
            work.charge(1 + slot.after.len() as u64)?;
            slots.push(slot.clone());
            let mut choices = BTreeSet::new();
            for &(distance, identity) in &self.relaxed[row] {
                work.charge(1)?;
                if !used.contains(&identity) {
                    choices.insert((distance, identity));
                    if choices.len() == count {
                        break;
                    }
                }
            }
            counts.push(choices.len() as u32);
            best.push(choices);
        }
        // This is a matching row projection, not a residual executable request.
        // Dependencies can still name nonremaining slots; finish does not lower
        // them and receives exact row-aligned metadata only.
        let request = Request {
            slots,
            excluded_items: Vec::new(),
        };
        let bound = allocation::finish(&request, counts, best, &mut || work.charge(1))?;
        if bound.shortage.is_some() {
            Ok(None)
        } else {
            bound
                .total_distance
                .map(Some)
                .ok_or_else(|| invariant("complete delivery matching bound has no cost"))
        }
    }

    /// Retain R cheapest choices only AFTER routing with the actual reverse
    /// prefix and removing used suffix items. Other R-1 slots can consume at
    /// most R-1 items, so an omitted item cannot improve the numeric optimum.
    fn choices(
        &self,
        row: usize,
        remaining: u64,
        used: &BTreeSet<u32>,
        work: &mut Work<'_>,
    ) -> Result<Vec<(u32, u32)>> {
        let mut blocked = BTreeSet::new();
        for (other, target) in self.targets.iter().enumerate() {
            work.charge(1)?;
            if other != row && remaining & bit(other) != 0 {
                blocked.insert(*target);
            }
        }
        let lengths =
            self.graph
                .lengths(self.targets[row], &blocked, self.route_limit, work)?;
        let limit = remaining.count_ones() as usize;
        let mut best = BTreeSet::new();
        for candidate in self.candidates {
            work.charge(1)?;
            if used.contains(&candidate.native_id)
                || allocation::distance(&self.request.slots[row], candidate).is_none()
            {
                continue;
            }
            let Some(index) = self.graph.region.index(candidate.position) else {
                continue;
            };
            let Some(distance) = lengths[index] else {
                continue;
            };
            best.insert((distance, candidate.native_id));
            if best.len() > limit {
                let _ = best.pop_last();
            }
        }
        // The map-sized field above is released before recursive exploration.
        Ok(best.into_iter().collect())
    }

    fn visit(
        &mut self,
        remaining: u64,
        used: &mut BTreeSet<u32>,
        suffix: &mut Vec<usize>,
        assigned: &mut [Option<u32>],
        cost: u64,
        work: &mut Work<'_>,
    ) -> Result<()> {
        work.checkpoint()?;
        work.charge(1)?;
        if self.counters.visited_nodes == self.node_limit {
            self.cutoff = true;
            return Ok(());
        }
        bump(&mut self.counters.visited_nodes)?;
        let mut node = [0u8; 13];
        node[0] = b'N';
        node[1..5].copy_from_slice(&(remaining as u32).to_be_bytes());
        node[5..].copy_from_slice(&cost.to_be_bytes());
        self.record(&node, work)?;
        if remaining == 0 {
            bump(&mut self.counters.complete_candidates)?;
            if self.best.as_ref().is_none_or(|best| cost < best.cost) {
                work.charge(2 * assigned.len() as u64)?;
                let items = assigned
                    .iter()
                    .copied()
                    .map(|item| {
                        item.ok_or_else(|| invariant("complete joint selection omits an item"))
                    })
                    .collect::<Result<Vec<_>>>()?;
                self.best = Some(Selection {
                    order: suffix.iter().rev().copied().collect(),
                    items,
                    cost,
                });
                bump(&mut self.counters.improvements)?;
            }
            return Ok(());
        }
        let Some(bound) = self.lower_bound(remaining, used, work)? else {
            bump(&mut self.counters.matching_prunes)?;
            return Ok(());
        };
        let lower = cost
            .checked_add(bound)
            .ok_or_else(|| invariant("joint delivery matching bound overflow"))?;
        if suffix.is_empty() {
            self.global_lower = self.global_lower.max(lower);
        }
        let mut evidence = [0u8; 9];
        evidence[0] = b'L';
        evidence[1..].copy_from_slice(&lower.to_be_bytes());
        self.record(&evidence, work)?;
        if self.best.as_ref().is_some_and(|best| lower >= best.cost) {
            bump(&mut self.counters.bound_prunes)?;
            return Ok(());
        }
        for row in (0..self.request.slots.len()).rev() {
            work.charge(1)?;
            if remaining & bit(row) == 0 || self.successors[row] & remaining != 0 {
                continue;
            }
            bump(&mut self.counters.sink_probes)?;
            let choices = self.choices(row, remaining, used, work)?;
            for (distance, identity) in choices {
                work.charge(1)?;
                let next_cost = cost
                    .checked_add(u64::from(distance))
                    .ok_or_else(|| invariant("joint delivery cost overflow"))?;
                if self
                    .best
                    .as_ref()
                    .is_some_and(|best| next_cost >= best.cost)
                {
                    bump(&mut self.counters.bound_prunes)?;
                    continue;
                }
                let mut choice = [0u8; 9];
                choice[0] = b'C';
                choice[1..5].copy_from_slice(&(row as u32).to_be_bytes());
                choice[5..].copy_from_slice(&identity.to_be_bytes());
                self.record(&choice, work)?;
                if !used.insert(identity) || assigned[row].replace(identity).is_some() {
                    return Err(invariant("joint delivery reused an item or slot"));
                }
                suffix.push(row);
                self.visit(
                    remaining & !bit(row),
                    used,
                    suffix,
                    assigned,
                    next_cost,
                    work,
                )?;
                let _ = suffix.pop();
                used.remove(&identity);
                assigned[row] = None;
                if self.cutoff
                    || self
                        .best
                        .as_ref()
                        .is_some_and(|best| best.cost == self.global_lower)
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

/// The bound blocks transitive mandatory predecessors, never arbitrary future
/// suffix targets. It stores at most N*N edges and one bounded flood at a time.
fn relaxed_rows(
    request: &Request,
    candidates: &[Candidate],
    graph: &sequence::Graph,
    targets: &[usize],
    dependencies: &[Vec<usize>],
    limit: u32,
    work: &mut Work<'_>,
) -> Result<Vec<Vec<(u32, u32)>>> {
    let n = request.slots.len();
    let mut relaxed = Vec::with_capacity(n);
    for (row, slot) in request.slots.iter().enumerate() {
        work.charge(1 + dependencies[row].len() as u64)?;
        let mut pending = dependencies[row].clone();
        let mut ancestors = 0u64;
        let mut blocked = BTreeSet::new();
        while let Some(before) = pending.pop() {
            work.charge(1)?;
            if ancestors & bit(before) == 0 {
                ancestors |= bit(before);
                blocked.insert(targets[before]);
                work.charge(dependencies[before].len() as u64)?;
                pending.extend(dependencies[before].iter().copied());
            }
        }
        let lengths = graph.lengths(targets[row], &blocked, limit, work)?;
        let mut best = BTreeSet::new();
        for candidate in candidates {
            work.charge(1)?;
            if allocation::distance(slot, candidate).is_none() {
                continue;
            }
            let Some(index) = graph.region.index(candidate.position) else {
                continue;
            };
            let Some(distance) = lengths[index] else {
                continue;
            };
            best.insert((distance, candidate.native_id));
            if best.len() > n {
                let _ = best.pop_last();
            }
        }
        relaxed.push(best.into_iter().collect());
    }
    Ok(relaxed)
}

fn initial_selection(initial: &SequencedReport, work: &mut Work<'_>) -> Result<Option<Selection>> {
    let Some(sequence) = &initial.delivery_sequence else {
        return Err(invariant("joint optimization has no baseline sequence"));
    };
    let Some(cost) = sequence.total_delivery_route_steps else {
        return Ok(None);
    };
    let allocation = initial
        .original
        .allocation
        .as_ref()
        .ok_or_else(|| invariant("joint optimization has no baseline allocation"))?;
    let names = initial
        .original
        .request
        .slots
        .iter()
        .enumerate()
        .map(|(row, slot)| (slot.name.as_str(), row))
        .collect::<BTreeMap<_, _>>();
    work.charge((names.len() + allocation.assignments.len() + sequence.order.len()) as u64)?;
    let order = sequence
        .order
        .iter()
        .map(|name| {
            names
                .get(name.as_str())
                .copied()
                .ok_or_else(|| invariant("baseline delivery order lost its slot"))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(Selection {
        order,
        items: allocation.assignments.iter().map(|row| row.item_id).collect(),
        cost,
    }))
}

fn selected_report<S: OperationsStateView + ?Sized>(
    state: &S,
    map: &MapRegion,
    original: &Report,
    candidates: &[Candidate],
    selection: &Selection,
    work: &mut Work<'_>,
) -> Result<SequencedReport> {
    let snapshot = state
        .operations_snapshot()
        .ok_or_else(|| invariant("optimized furniture canonical source disappeared"))?;
    if snapshot.anchor() != original.anchor
        || selection.items.len() != original.request.slots.len()
    {
        return Err(invariant("optimized furniture selection changed its source or shape"));
    }
    let mut named = BTreeSet::new();
    for &identity in &selection.items {
        work.charge(1)?;
        if !named.insert(identity) {
            return Err(invariant("optimized furniture selection repeats an item"));
        }
    }
    let mut items = BTreeMap::new();
    for candidate in candidates {
        work.charge(1)?;
        if !named.contains(&candidate.native_id) {
            continue;
        }
        let entity_id = item_entity_id(candidate.native_id);
        let entity = snapshot
            .graph
            .entities
            .get(&entity_id)
            .ok_or_else(|| invariant("optimized furniture lost its canonical entity"))?;
        items.insert(
            candidate.native_id,
            ItemEvidence {
                candidate: *candidate,
                handle: AnalysisHandle {
                    entity_id,
                    generation: entity.generation,
                    revision: entity.revision,
                },
            },
        );
    }
    if items.len() != named.len() {
        return Err(invariant("optimized furniture omitted selected source evidence"));
    }
    let mut assignments = Vec::with_capacity(selection.items.len());
    let mut total = 0u64;
    for (slot, identity) in original.request.slots.iter().zip(&selection.items) {
        work.charge(1)?;
        let item = items
            .get(identity)
            .ok_or_else(|| invariant("optimized furniture item is absent"))?;
        if original.request.excluded_items.binary_search(identity).is_ok()
            || allocation::distance(slot, &item.candidate).is_none()
        {
            return Err(invariant("optimized furniture changed an original item constraint"));
        }
        let distance = field(map, slot.target, work)?
            .distance_to(item.candidate.position)
            .filter(|distance| *distance <= original.max_route_steps)
            .ok_or_else(|| invariant("optimized furniture lost its initial route"))?;
        total = total
            .checked_add(u64::from(distance))
            .ok_or_else(|| invariant("optimized initial route total overflow"))?;
        assignments.push(allocation::Assignment {
            slot: slot.name.clone(),
            item_id: *identity,
            distance,
        });
    }
    let baseline = original
        .allocation
        .as_ref()
        .ok_or_else(|| invariant("optimized furniture lost its baseline allocation"))?;
    let allocation = Allocation {
        assignments,
        compatible_counts: baseline.compatible_counts.clone(),
        maximum_assignable: original.request.slots.len(),
        shortage: None,
        total_distance: Some(total),
    };
    let pin = SourcePin {
        anchor: original.anchor,
        source_digest: original.source_digest,
        map_digest: original.map_digest,
    };
    let routes = selected_routes(map, &original.request, &allocation, &items, pin, work)?;
    work.charge(
        (original.request.slots.len() + original.item_counts.len()
            + baseline.compatible_counts.len()) as u64,
    )?;
    let mut report = original.clone();
    report.allocation = Some(allocation);
    report.items = items;
    report.routes = routes;
    report.work_units = work.used;
    let (effective_request, sequence) = sequence::selected(map, &report, &selection.order, work)?;
    if sequence.total_delivery_route_steps != Some(selection.cost) {
        return Err(invariant("optimized delivery cost failed independent forward replay"));
    }
    Ok(SequencedReport {
        original: report,
        effective_request,
        delivery_sequence: Some(sequence),
        work_units: work.used,
    })
}

/// Charge every variable-size part of the already verified baseline before
/// cloning it. This does not traverse the source or rebuild any route field.
fn charge_baseline_clone(initial: &SequencedReport, work: &mut Work<'_>) -> Result<()> {
    work.charge(1)?;
    for request in [&initial.original.request, &initial.effective_request] {
        work.charge(1 + request.excluded_items.len() as u64)?;
        for slot in &request.slots {
            work.charge(1 + slot.name.len() as u64 + slot.after.len() as u64)?;
            for dependency in &slot.after {
                work.charge(dependency.len() as u64)?;
            }
        }
    }
    work.charge(
        (initial.original.items.len() + initial.original.item_counts.len()) as u64,
    )?;
    for name in initial.original.routes.keys() {
        work.charge(1 + name.len() as u64)?;
    }
    for target in &initial.original.unestablished_targets {
        work.charge(1 + target.slot.len() as u64)?;
    }
    if let Some(allocation) = &initial.original.allocation {
        for assignment in &allocation.assignments {
            work.charge(1 + assignment.slot.len() as u64)?;
        }
        for (name, _) in &allocation.compatible_counts {
            work.charge(1 + name.len() as u64)?;
        }
        if let Some(shortage) = &allocation.shortage {
            work.charge(shortage.candidate_items.len() as u64)?;
            for name in &shortage.slots {
                work.charge(1 + name.len() as u64)?;
            }
        }
    }
    if let Some(sequence) = &initial.delivery_sequence {
        for name in sequence.original_order.iter().chain(&sequence.order) {
            work.charge(1 + name.len() as u64)?;
        }
        if let Some(name) = &sequence.original_order_first_blocked_slot {
            work.charge(1 + name.len() as u64)?;
        }
        for route in &sequence.routes {
            work.charge(1 + route.slot.len() as u64)?;
        }
        if let Some(blockage) = &sequence.blockage {
            for name in blockage
                .remaining_slots
                .iter()
                .chain(&blockage.infeasible_final_steps)
            {
                work.charge(1 + name.len() as u64)?;
            }
        }
    }
    work.checkpoint()
}

pub fn plan_optimized<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    optimization: OptimizationOptions,
) -> Result<OptimizedReport> {
    plan_optimized_with_check(
        state,
        context,
        folder,
        site,
        requested,
        options,
        optimization,
        &mut || Ok(()),
    )
}

/// Optimize only new proposals. One original owner, work allowance and
/// nonrenewing deadline cover source admission, baseline, search and replay.
/// A node cap may preserve a complete incumbent; work/authority failure never
/// does. This grants no item reservation, native hauling or placement authority.
#[allow(
    clippy::too_many_arguments,
    reason = "keep route limits, optimizer limits and owner callback explicit at this additive API"
)]
pub fn plan_optimized_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: Options,
    optimization: OptimizationOptions,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<OptimizedReport> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    if optimization.max_search_nodes == 0 || optimization.max_search_nodes > MAX_SEARCH_NODES {
        return Err(invalid("joint delivery search nodes must be in 1..=4096"));
    }
    let mut work = Work::new(options.maximum_work, context.budget.max_wall_millis, check)?;
    let (original, candidates) =
        plan_with_candidates(state, context, folder, site, requested, options, &mut work)?;
    let (effective_request, delivery_sequence) = if original
        .allocation
        .as_ref()
        .is_some_and(|allocation| allocation.shortage.is_none())
    {
        let map = &state
            .spatial_observation()
            .ok_or_else(|| invariant("optimized furniture source disappeared"))?
            .terrain()
            .map;
        let (effective, sequence) = sequence::sequence(map, &original, &mut work)?;
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        work.charge(1)?;
        work.checkpoint()?;
        (effective, Some(sequence))
    } else {
        (original.request.clone(), None)
    };
    let initial = SequencedReport {
        original,
        effective_request,
        delivery_sequence,
        work_units: work.used,
    };
    if initial.delivery_sequence.is_none() {
        return Ok(OptimizedReport {
            initial,
            selected: None,
            optimization: None,
            work_units: work.used,
        });
    }
    let original = &initial.original;
    let allocation = original
        .allocation
        .as_ref()
        .ok_or_else(|| invariant("joint optimization lost its original allocation"))?;
    let global_lower = allocation
        .total_distance
        .ok_or_else(|| invariant("joint optimization lost its initial matching cost"))?;
    let incumbent = initial_selection(&initial, &mut work)?;
    let initial_complete_cost = incumbent.as_ref().map(|selection| selection.cost);
    if initial_complete_cost == Some(global_lower) {
        // The baseline already independently proved every complete delivery.
        // Equality with its exact initial matching lower bound proves numeric
        // optimality. Reuse that proof without rescanning inventory or routes.
        charge_baseline_clone(&initial, &mut work)?;
        let mut selected = initial.clone();
        work.charge(TRACE_DOMAIN.len() as u64)?;
        let trace_digest = Digest32::of_bytes(TRACE_DOMAIN);
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        work.charge(1)?;
        work.checkpoint()?;
        selected.work_units = work.used;
        return Ok(OptimizedReport {
            initial,
            selected: Some(selected),
            optimization: Some(DeliveryOptimization {
                max_search_nodes: optimization.max_search_nodes,
                require_optimal: optimization.require_optimal,
                visited_nodes: 0,
                bound_prunes: 0,
                matching_prunes: 0,
                complete_candidates: 0,
                improvements: 0,
                sink_probes: 0,
                search_complete: true,
                node_limit_reached: false,
                trace_digest,
                cost_optimality_proven: true,
                proof_basis: "matching_lower_bound_attained",
                best_complete_cost: initial_complete_cost,
                cost_lower_bound: global_lower,
                absolute_cost_gap: Some(0),
                initial_complete_cost,
                infeasibility_proven_in_supplied_model: false,
                selected_items_preserved: true,
            }),
            work_units: work.used,
        });
    }
    let initial_items: Vec<_> = allocation.assignments.iter().map(|row| row.item_id).collect();
    let map = &state
        .spatial_observation()
        .ok_or_else(|| invariant("optimized furniture source disappeared"))?
        .terrain()
        .map;
    let graph = sequence::Graph::new(map, &mut work)?;
    let mut eligible = Vec::new();
    for candidate in &candidates {
        work.charge(1)?;
        if graph
            .region
            .index(candidate.position)
            .is_some_and(|index| graph.is_candidate(index))
            && original
                .request
                .excluded_items
                .binary_search(&candidate.native_id)
                .is_err()
        {
            eligible.push(*candidate);
        }
    }
    work.charge(eligible.len() as u64)?;
    eligible.sort_by_key(|candidate| candidate.native_id);
    let dependencies = sequence::dependencies(&original.request, &mut work)?;
    let mut targets = Vec::with_capacity(dependencies.len());
    let mut successors = vec![0u64; dependencies.len()];
    for (row, slot) in original.request.slots.iter().enumerate() {
        work.charge(1)?;
        targets.push(
            graph
                .region
                .index(slot.target)
                .filter(|index| graph.is_candidate(*index))
                .ok_or_else(|| invariant("optimized delivery target became unestablished"))?,
        );
        for &before in &dependencies[row] {
            work.charge(1)?;
            successors[before] |= bit(row);
        }
    }
    let relaxed = relaxed_rows(
        &original.request,
        &eligible,
        &graph,
        &targets,
        &dependencies,
        original.max_route_steps,
        &mut work,
    )?;
    let mut search = Search {
        request: &original.request,
        candidates: &eligible,
        graph: &graph,
        targets,
        successors,
        relaxed,
        route_limit: original.max_route_steps,
        node_limit: optimization.max_search_nodes,
        best: incumbent,
        global_lower,
        counters: Counters::default(),
        trace: TRACE_DOMAIN.to_vec(),
        cutoff: false,
    };
    let n = original.request.slots.len();
    search.visit(
        (1u64 << n) - 1,
        &mut BTreeSet::new(),
        &mut Vec::with_capacity(n),
        &mut vec![None; n],
        0,
        &mut work,
    )?;
    let best_cost = search.best.as_ref().map(|selection| selection.cost);
    if best_cost.is_some_and(|cost| cost < search.global_lower) {
        return Err(invariant("joint delivery lower bound exceeds a complete incumbent"));
    }
    let bound_attained = best_cost == Some(search.global_lower);
    let search_complete = !search.cutoff || bound_attained;
    let proven = best_cost.is_some() && search_complete;
    let lower = if proven {
        best_cost.ok_or_else(|| invariant("proved delivery optimum has no cost"))?
    } else {
        search.global_lower
    };
    let gap = best_cost
        .map(|cost| {
            cost.checked_sub(lower)
                .ok_or_else(|| invariant("joint delivery optimality gap is negative"))
        })
        .transpose()?;
    work.checkpoint()?;
    let trace_digest = Digest32::of_bytes(&search.trace);
    work.checkpoint()?;
    let export = search.best.is_some() && (proven || !optimization.require_optimal);
    let mut selected = if export {
        Some(selected_report(
            state,
            map,
            original,
            &candidates,
            search
                .best
                .as_ref()
                .ok_or_else(|| invariant("exportable joint delivery has no selection"))?,
            &mut work,
        )?)
    } else {
        None
    };
    let selected_items_preserved = export
        && search
            .best
            .as_ref()
            .is_some_and(|selection| selection.items == initial_items);
    let proof = DeliveryOptimization {
        max_search_nodes: optimization.max_search_nodes,
        require_optimal: optimization.require_optimal,
        visited_nodes: search.counters.visited_nodes,
        bound_prunes: search.counters.bound_prunes,
        matching_prunes: search.counters.matching_prunes,
        complete_candidates: search.counters.complete_candidates,
        improvements: search.counters.improvements,
        sink_probes: search.counters.sink_probes,
        search_complete,
        node_limit_reached: search.cutoff,
        trace_digest,
        cost_optimality_proven: proven,
        proof_basis: if proven && bound_attained {
            "matching_lower_bound_attained"
        } else if proven {
            "branch_and_bound_complete"
        } else if best_cost.is_none() && search_complete {
            "infeasibility_by_complete_search"
        } else {
            "incomplete_search"
        },
        best_complete_cost: best_cost,
        cost_lower_bound: lower,
        absolute_cost_gap: gap,
        initial_complete_cost,
        infeasibility_proven_in_supplied_model: best_cost.is_none() && search_complete,
        selected_items_preserved,
    };
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    work.charge(1)?;
    work.checkpoint()?;
    if let Some(report) = &mut selected {
        report.work_units = work.used;
    }
    Ok(OptimizedReport {
        initial,
        selected,
        optimization: Some(proof),
        work_units: work.used,
    })
}

#[cfg(test)]
#[path = "optimal_tests.rs"]
mod tests;
