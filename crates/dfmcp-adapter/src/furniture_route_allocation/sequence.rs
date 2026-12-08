//! Complete fixed-selection sequencing in a monotone captured route model.
//! Beads: df-franken-storage-mvcc-54h.4 / df-dfhack-bridge-plane-c-pic.3/.4.

use super::{
    ItemEvidence, PATH_POLICY, POLICY, ROUTE_POLICY, Report, Request, SUPPLY_POLICY, SourcePin,
    Work, allocation, invariant, map_error,
};
use dfmcp_core::{Digest32, Result};
use dfmcp_world::map_region::{Cell, MapRegion, Region};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const SEQUENCE_POLICY: &str = "preserve-canonical-else-reverse-feasible-sinks/1";
pub const SEQUENCE_MODEL: &str = "captured-route-graph-delete-placed-targets/1";
pub const SEQUENCE_SCOPE: &str = "fixed_selected_items_with_original_dependencies_and_route_limit";
const MAX_PROBES: u32 =
    (allocation::MAX_SLOTS * (allocation::MAX_SLOTS + 1) / 2 + 2 * allocation::MAX_SLOTS) as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryStatus {
    Preserved,
    Reordered,
    Blocked,
}
impl DeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preserved => "preserved",
            Self::Reordered => "reordered",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryBlockage {
    pub remaining_slots: Vec<String>,
    pub infeasible_final_steps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryRoute {
    pub slot: String,
    pub item_id: u32,
    pub source: [u32; 3],
    pub target: [u32; 3],
    pub steps: u32,
    pub blocked_target_count: u32,
    pub blocked_targets_digest: Digest32,
    pub path_witness: Digest32,
    pub touched_region_boundary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliverySequence {
    pub status: DeliveryStatus,
    pub original_order: Vec<String>,
    pub order: Vec<String>,
    pub original_order_first_blocked_slot: Option<String>,
    /// Complete forward replay only; blocked outcomes contain no partial rows.
    pub routes: Vec<DeliveryRoute>,
    pub total_delivery_route_steps: Option<u64>,
    pub blockage: Option<DeliveryBlockage>,
    pub route_probes: u32,
    pub reverse_route_probes: u32,
}

pub(super) struct Graph {
    pub(super) region: Region,
    candidates: Vec<bool>,
    adjacent: Vec<Vec<usize>>,
}
struct Path {
    distance: u32,
    parent: BTreeMap<usize, usize>,
}
#[derive(Default)]
struct Probes {
    all: u32,
    reverse: u32,
}

impl Graph {
    pub(super) fn new(map: &MapRegion, work: &mut Work<'_>) -> Result<Self> {
        let n = map.region.volume().map_err(map_error)?;
        if n != map.cells.len() {
            return Err(invariant("sequence map shape changed"));
        }
        // Admit both fixed-size projections before allocating them. The bounded
        // adjacency is built once, not cloned/revalidated for each sink probe.
        work.charge(2 * n as u64)?;
        let mut candidates = Vec::with_capacity(n);
        let mut adjacent = vec![Vec::new(); n];
        for cell in &map.cells {
            work.charge(1)?;
            if let Cell::Visible(tile) = cell {
                tile.validate().map_err(map_error)?;
            }
            candidates.push(matches!(cell, Cell::Visible(tile) if tile.candidate()));
        }
        for current in 0..n {
            work.charge(1)?;
            if !candidates[current] {
                continue;
            }
            let position = map
                .region
                .position(current)
                .ok_or_else(|| invariant("sequence tile has no coordinate"))?;
            for axis in 0..3 {
                for up in [false, true] {
                    work.charge(1)?;
                    let value = if up {
                        position[axis].checked_add(1)
                    } else {
                        position[axis].checked_sub(1)
                    };
                    let Some(value) = value else {
                        continue;
                    };
                    let mut following = position;
                    following[axis] = value;
                    let Some(next) = map.region.index(following) else {
                        continue;
                    };
                    if !candidates[next] {
                        continue;
                    }
                    if axis == 2 {
                        let (Cell::Visible(a), Cell::Visible(b)) =
                            (map.cells[current], map.cells[next])
                        else {
                            return Err(invariant("sequence candidate tile lost its shape"));
                        };
                        if !(if up {
                            a.shape.up() && b.shape.down()
                        } else {
                            a.shape.down() && b.shape.up()
                        }) {
                            continue;
                        }
                    }
                    adjacent[current].push(next);
                }
            }
            adjacent[current].sort_unstable();
        }
        work.checkpoint()?;
        Ok(Self {
            region: map.region,
            candidates,
            adjacent,
        })
    }

    pub(super) fn is_candidate(&self, index: usize) -> bool {
        self.candidates.get(index) == Some(&true)
    }

    /// One bounded flood for a joint-search choice or matching relaxation.
    /// Unlike fixed-selection path probes, these use the search node/work
    /// ceilings. The returned field is dropped before descending recursively.
    pub(super) fn lengths(
        &self,
        target: usize,
        blocked: &BTreeSet<usize>,
        limit: u32,
        work: &mut Work<'_>,
    ) -> Result<Vec<Option<u32>>> {
        work.checkpoint()?;
        if !self.is_candidate(target) || blocked.contains(&target) {
            return Err(invariant("joint delivery bound has an invalid target"));
        }
        work.charge(self.candidates.len() as u64)?;
        let mut lengths = vec![None; self.candidates.len()];
        lengths[target] = Some(0);
        let mut queue = VecDeque::from([(target, 0u32)]);
        while let Some((current, distance)) = queue.pop_front() {
            work.charge(1)?;
            if distance == limit {
                continue;
            }
            for &next in &self.adjacent[current] {
                work.charge(1)?;
                if blocked.contains(&next) || lengths[next].is_some() {
                    continue;
                }
                let next_distance = distance
                    .checked_add(1)
                    .ok_or_else(|| invariant("joint delivery distance overflow"))?;
                lengths[next] = Some(next_distance);
                queue.push_back((next, next_distance));
            }
        }
        work.checkpoint()?;
        Ok(lengths)
    }

    fn path(
        &self,
        source: usize,
        target: usize,
        blocked: &BTreeSet<usize>,
        limit: u32,
        probes: &mut Probes,
        work: &mut Work<'_>,
    ) -> Result<Option<Path>> {
        work.checkpoint()?;
        work.charge(1)?;
        probes.all = probes
            .all
            .checked_add(1)
            .ok_or_else(|| invariant("delivery probe count overflow"))?;
        if probes.all > MAX_PROBES {
            return Err(invariant("delivery probe ceiling exceeded"));
        }
        if self.candidates.get(source) != Some(&true) || self.candidates.get(target) != Some(&true)
        {
            return Err(invariant(
                "initially allocated delivery endpoint became unestablished",
            ));
        }
        if blocked.contains(&source) || blocked.contains(&target) {
            return Ok(None);
        }
        let mut parent = BTreeMap::from([(target, target)]);
        let mut queue = VecDeque::from([(target, 0u32)]);
        while let Some((current, distance)) = queue.pop_front() {
            work.charge(1)?;
            if current == source {
                return Ok(Some(Path { distance, parent }));
            }
            if distance == limit {
                continue;
            }
            for &next in &self.adjacent[current] {
                work.charge(1)?;
                if blocked.contains(&next) || parent.contains_key(&next) {
                    continue;
                }
                parent.insert(next, current);
                queue.push_back((next, distance + 1));
            }
        }
        Ok(None)
    }
}

struct Endpoint {
    slot: String,
    target: [u32; 3],
    source_index: usize,
    target_index: usize,
    item: ItemEvidence,
}
struct Model {
    graph: Graph,
    endpoints: Vec<Endpoint>,
    dependencies: Vec<Vec<usize>>,
    successors: Vec<Vec<usize>>,
    pin: SourcePin,
    limit: u32,
}

pub(super) fn dependencies(
    request: &Request,
    work: &mut Work<'_>,
) -> Result<Vec<Vec<usize>>> {
    let mut names = BTreeMap::new();
    for (row, slot) in request.slots.iter().enumerate() {
        work.charge(1)?;
        names.insert(slot.name.as_str(), row);
    }
    let mut rows = Vec::with_capacity(request.slots.len());
    for slot in &request.slots {
        work.charge(1)?;
        let mut after = Vec::new();
        for name in &slot.after {
            work.charge(1)?;
            after.push(
                *names
                    .get(name.as_str())
                    .ok_or_else(|| invariant("delivery request lost a dependency"))?,
            );
        }
        rows.push(after);
    }
    Ok(rows)
}

/// Match FurniturePlan::ordered_steps: choose one first-ready lexical step,
/// then reconsider every remaining step, including newly unlocked lower names.
fn canonical_order(dependencies: &[Vec<usize>], work: &mut Work<'_>) -> Result<Vec<usize>> {
    let mut done = BTreeSet::new();
    let mut order = Vec::new();
    while order.len() < dependencies.len() {
        let mut chosen = None;
        for (row, after) in dependencies.iter().enumerate() {
            work.charge(1 + after.len() as u64)?;
            if !done.contains(&row) && after.iter().all(|d| done.contains(d)) {
                chosen = Some(row);
                break;
            }
        }
        let row = chosen.ok_or_else(|| invariant("delivery dependencies contain a cycle"))?;
        order.push(row);
        done.insert(row);
    }
    Ok(order)
}

impl Model {
    fn new(map: &MapRegion, original: &Report, work: &mut Work<'_>) -> Result<Self> {
        let allocation = original
            .allocation
            .as_ref()
            .ok_or_else(|| invariant("delivery sequence lacks an initial allocation"))?;
        if allocation.shortage.is_some()
            || allocation.assignments.len() != original.request.slots.len()
        {
            return Err(invariant("delivery sequence requires every selected item"));
        }
        let graph = Graph::new(map, work)?;
        let mut endpoints = Vec::new();
        for (slot, assignment) in original.request.slots.iter().zip(&allocation.assignments) {
            work.charge(1)?;
            if slot.name != assignment.slot {
                return Err(invariant("delivery selection order changed"));
            }
            let item = original
                .items
                .get(&assignment.item_id)
                .ok_or_else(|| invariant("delivery selection lost canonical item evidence"))?;
            let source_index = graph
                .region
                .index(item.candidate.position)
                .ok_or_else(|| invariant("delivery source escaped the captured map"))?;
            let target_index = graph
                .region
                .index(slot.target)
                .ok_or_else(|| invariant("delivery target escaped the captured map"))?;
            endpoints.push(Endpoint {
                slot: slot.name.clone(),
                target: slot.target,
                source_index,
                target_index,
                item: item.clone(),
            });
        }
        let dependencies = dependencies(&original.request, work)?;
        let mut successors = vec![Vec::new(); endpoints.len()];
        for (row, after) in dependencies.iter().enumerate() {
            for &before in after {
                work.charge(1)?;
                successors[before].push(row);
            }
        }
        Ok(Self {
            graph,
            endpoints,
            dependencies,
            successors,
            pin: SourcePin {
                anchor: original.anchor,
                source_digest: original.source_digest,
                map_digest: original.map_digest,
            },
            limit: original.max_route_steps,
        })
    }

    fn names(&self, order: impl IntoIterator<Item = usize>) -> Vec<String> {
        order
            .into_iter()
            .map(|row| self.endpoints[row].slot.clone())
            .collect()
    }

    fn witness(
        &self,
        row: usize,
        path: Path,
        blocked: &BTreeSet<usize>,
        work: &mut Work<'_>,
    ) -> Result<DeliveryRoute> {
        let endpoint = &self.endpoints[row];
        let mut prefix = b"dfmcp-spatial-furniture-blocked-targets/1\0".to_vec();
        prefix.extend_from_slice(self.pin.map_digest.as_bytes());
        prefix.extend_from_slice(&(blocked.len() as u32).to_be_bytes());
        for &index in blocked {
            work.charge(1)?;
            prefix.extend_from_slice(&(index as u32).to_be_bytes());
        }
        let blocked_targets_digest = Digest32::of_bytes(&prefix);
        let mut bytes = b"dfmcp-spatial-furniture-delivery-route/1\0".to_vec();
        for policy in [
            POLICY,
            SUPPLY_POLICY,
            ROUTE_POLICY,
            PATH_POLICY,
            SEQUENCE_POLICY,
            SEQUENCE_MODEL,
            SEQUENCE_SCOPE,
        ] {
            bytes.extend_from_slice(&(policy.len() as u32).to_be_bytes());
            bytes.extend_from_slice(policy.as_bytes());
        }
        for value in [
            self.pin.anchor.fortress_id.get(),
            self.pin.anchor.cursor.epoch,
            self.pin.anchor.cursor.sequence,
            self.pin.anchor.tick.0,
        ] {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        for digest in [
            self.pin.anchor.state_hash,
            self.pin.source_digest,
            self.pin.map_digest,
            blocked_targets_digest,
        ] {
            bytes.extend_from_slice(digest.as_bytes());
        }
        bytes.extend_from_slice(&(endpoint.slot.len() as u32).to_be_bytes());
        bytes.extend_from_slice(endpoint.slot.as_bytes());
        bytes.extend_from_slice(&endpoint.item.candidate.native_id.to_be_bytes());
        bytes.extend_from_slice(&endpoint.item.handle.entity_id.get().to_be_bytes());
        bytes.extend_from_slice(&endpoint.item.handle.generation.to_be_bytes());
        bytes.extend_from_slice(&endpoint.item.handle.revision.to_be_bytes());
        bytes.extend_from_slice(&self.limit.to_be_bytes());
        bytes.extend_from_slice(&path.distance.to_be_bytes());
        let mut current = endpoint.source_index;
        let mut touched_region_boundary = false;
        for step in 0..=path.distance {
            work.charge(1)?;
            if blocked.contains(&current) || self.graph.candidates.get(current) != Some(&true) {
                return Err(invariant("delivery witness crossed an excluded tile"));
            }
            let coordinate = self
                .graph
                .region
                .position(current)
                .ok_or_else(|| invariant("delivery witness escaped captured coordinates"))?;
            touched_region_boundary |= (0..3).any(|axis| {
                coordinate[axis] == self.graph.region.origin[axis]
                    || coordinate[axis]
                        == self.graph.region.origin[axis] + self.graph.region.size[axis] - 1
            });
            for value in coordinate {
                bytes.extend_from_slice(&value.to_be_bytes());
            }
            if step == path.distance {
                if current != endpoint.target_index {
                    return Err(invariant("delivery witness missed its target"));
                }
            } else {
                let next = *path
                    .parent
                    .get(&current)
                    .ok_or_else(|| invariant("delivery witness ended early"))?;
                if current == endpoint.target_index || !self.graph.adjacent[current].contains(&next)
                {
                    return Err(invariant("delivery witness lost a canonical path edge"));
                }
                current = next;
            }
        }
        work.checkpoint()?;
        let path_witness = Digest32::of_bytes(&bytes);
        work.checkpoint()?;
        Ok(DeliveryRoute {
            slot: endpoint.slot.clone(),
            item_id: endpoint.item.candidate.native_id,
            source: endpoint.item.candidate.position,
            target: endpoint.target,
            steps: path.distance,
            blocked_target_count: blocked.len() as u32,
            blocked_targets_digest,
            path_witness,
            touched_region_boundary,
        })
    }

    /// Independent forward replay never publishes a successful prefix on failure.
    fn replay(
        &self,
        order: &[usize],
        probes: &mut Probes,
        work: &mut Work<'_>,
    ) -> Result<(Vec<DeliveryRoute>, Option<usize>)> {
        if order.len() != self.endpoints.len() {
            return Err(invariant("delivery order omits a selected slot"));
        }
        let mut done = BTreeSet::new();
        let mut blocked = BTreeSet::new();
        let mut routes = Vec::new();
        for &row in order {
            work.charge(1)?;
            if row >= self.endpoints.len()
                || done.contains(&row)
                || self.dependencies[row].iter().any(|d| !done.contains(d))
            {
                return Err(invariant(
                    "delivery order changed the original dependencies",
                ));
            }
            let endpoint = &self.endpoints[row];
            let Some(path) = self.graph.path(
                endpoint.source_index,
                endpoint.target_index,
                &blocked,
                self.limit,
                probes,
                work,
            )?
            else {
                return Ok((Vec::new(), Some(row)));
            };
            routes.push(self.witness(row, path, &blocked, work)?);
            blocked.insert(endpoint.target_index);
            done.insert(row);
        }
        Ok((routes, None))
    }

    /// At most N*(N+1)/2 probes. A feasible dependency sink can move to the end
    /// of any feasible order: all other deliveries only lose target blockers.
    /// No feasible sink therefore proves infeasibility for these fixed items,
    /// dependencies and route limit, not for alternative item assignments.
    fn reverse_order(
        &self,
        probes: &mut Probes,
        work: &mut Work<'_>,
    ) -> Result<(Option<Vec<usize>>, Option<DeliveryBlockage>)> {
        let mut remaining: BTreeSet<_> = (0..self.endpoints.len()).collect();
        let mut suffix = Vec::new();
        while !remaining.is_empty() {
            work.checkpoint()?;
            let mut blocked = BTreeSet::new();
            for &row in &remaining {
                work.charge(1)?;
                blocked.insert(self.endpoints[row].target_index);
            }
            let mut rejected = Vec::new();
            let mut chosen = None;
            for &row in remaining.iter().rev() {
                work.charge(1 + self.successors[row].len() as u64)?;
                if self.successors[row]
                    .iter()
                    .any(|next| remaining.contains(next))
                {
                    continue;
                }
                let endpoint = &self.endpoints[row];
                blocked.remove(&endpoint.target_index);
                probes.reverse += 1;
                let found = self
                    .graph
                    .path(
                        endpoint.source_index,
                        endpoint.target_index,
                        &blocked,
                        self.limit,
                        probes,
                        work,
                    )?
                    .is_some();
                blocked.insert(endpoint.target_index);
                if found {
                    chosen = Some(row);
                    break;
                }
                rejected.push(row);
            }
            if let Some(row) = chosen {
                suffix.push(row);
                remaining.remove(&row);
            } else {
                if rejected.is_empty() {
                    return Err(invariant("acyclic delivery graph has no dependency sink"));
                }
                rejected.sort_unstable();
                return Ok((
                    None,
                    Some(DeliveryBlockage {
                        remaining_slots: self.names(remaining),
                        infeasible_final_steps: self.names(rejected),
                    }),
                ));
            }
        }
        suffix.reverse();
        Ok((Some(suffix), None))
    }
}

pub(super) fn sequence(
    map: &MapRegion,
    original: &Report,
    work: &mut Work<'_>,
) -> Result<(Request, DeliverySequence)> {
    work.checkpoint()?;
    let model = Model::new(map, original, work)?;
    let original_order = canonical_order(&model.dependencies, work)?;
    let mut probes = Probes::default();
    let (mut routes, first_blocked) = model.replay(&original_order, &mut probes, work)?;
    let mut effective = original.request.clone();
    let (status, order, blockage) = if first_blocked.is_none() {
        (DeliveryStatus::Preserved, original_order.clone(), None)
    } else {
        let (order, blockage) = model.reverse_order(&mut probes, work)?;
        if let Some(order) = order {
            for pair in order.windows(2) {
                work.charge(1)?;
                let predecessor = effective.slots[pair[0]].name.clone();
                let after = &mut effective.slots[pair[1]].after;
                if !after.contains(&predecessor) {
                    after.push(predecessor);
                }
            }
            effective = allocation::normalize(&effective, &mut || work.charge(1))?;
            let compiled_dependencies = dependencies(&effective, work)?;
            if canonical_order(&compiled_dependencies, work)? != order {
                return Err(invariant(
                    "strengthened request does not enforce its complete delivery order",
                ));
            }
            let (replayed, failed) = model.replay(&order, &mut probes, work)?;
            if failed.is_some() {
                return Err(invariant("compiled delivery order failed forward replay"));
            }
            routes = replayed;
            (DeliveryStatus::Reordered, order, None)
        } else {
            (DeliveryStatus::Blocked, Vec::new(), blockage)
        }
    };
    let n = model.endpoints.len() as u32;
    if probes.reverse > n * (n + 1) / 2 {
        return Err(invariant(
            "reverse delivery search exceeded its quadratic bound",
        ));
    }
    let total_delivery_route_steps = if status == DeliveryStatus::Blocked {
        None
    } else {
        Some(
            routes
                .iter()
                .try_fold(0u64, |sum, row| sum.checked_add(u64::from(row.steps)))
                .ok_or_else(|| invariant("delivery route sum overflow"))?,
        )
    };
    work.checkpoint()?;
    Ok((
        effective,
        DeliverySequence {
            status,
            original_order: model.names(original_order),
            order: model.names(order),
            original_order_first_blocked_slot: first_blocked
                .map(|row| model.endpoints[row].slot.clone()),
            routes,
            total_delivery_route_steps,
            blockage,
            route_probes: probes.all,
            reverse_route_probes: probes.reverse,
        },
    ))
}

/// Verify a joint-search selection against the original constraints, then
/// enforce only its exact complete order. Initial canonical diagnostics remain
/// distinct from the separately retained baseline item assignment.
pub(super) fn selected(
    map: &MapRegion,
    original: &Report,
    order: &[usize],
    work: &mut Work<'_>,
) -> Result<(Request, DeliverySequence)> {
    work.checkpoint()?;
    let model = Model::new(map, original, work)?;
    let original_order = canonical_order(&model.dependencies, work)?;
    let mut probes = Probes::default();
    let (canonical_routes, first_blocked) = model.replay(&original_order, &mut probes, work)?;
    let preserved = order == original_order.as_slice();
    let routes = if preserved {
        if first_blocked.is_some() {
            return Err(invariant("joint delivery selected a blocked canonical order"));
        }
        canonical_routes
    } else {
        let (routes, failed) = model.replay(order, &mut probes, work)?;
        if failed.is_some() {
            return Err(invariant("joint delivery selection failed forward replay"));
        }
        routes
    };
    let mut effective = original.request.clone();
    if !preserved {
        for pair in order.windows(2) {
            work.charge(1)?;
            let predecessor = effective.slots[pair[0]].name.clone();
            let after = &mut effective.slots[pair[1]].after;
            if !after.contains(&predecessor) {
                after.push(predecessor);
            }
        }
        effective = allocation::normalize(&effective, &mut || work.charge(1))?;
    }
    if canonical_order(&dependencies(&effective, work)?, work)? != order {
        return Err(invariant("joint delivery lowering changed its selected order"));
    }
    let total = routes
        .iter()
        .try_fold(0u64, |sum, row| sum.checked_add(u64::from(row.steps)))
        .ok_or_else(|| invariant("joint delivery route sum overflow"))?;
    work.checkpoint()?;
    Ok((
        effective,
        DeliverySequence {
            status: if preserved {
                DeliveryStatus::Preserved
            } else {
                DeliveryStatus::Reordered
            },
            original_order: model.names(original_order),
            order: model.names(order.iter().copied()),
            original_order_first_blocked_slot: first_blocked
                .map(|row| model.endpoints[row].slot.clone()),
            routes,
            total_delivery_route_steps: Some(total),
            blockage: None,
            route_probes: probes.all,
            reverse_route_probes: 0,
        },
    ))
}

#[cfg(test)]
#[path = "sequence_tests.rs"]
mod tests;
