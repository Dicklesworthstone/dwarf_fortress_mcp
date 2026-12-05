//! Complete-domain shortest delivery choices. Ranking is over observed routes,
//! never native hauling, worker availability, reservations or placement authority.
use super::*;
use dfmcp_core::Digest32;
use std::collections::BinaryHeap;

pub const SHORTEST_DELIVERY_POLICY: &str = "observed_shortest_delivery_steps_z_y_x_item/1";
// Covers bounded heap comparisons, retained keys and complete decision hashing.
// The shared logical-work multiplier is deliberately conservative.
const RANKED_PAIR_WORK: u64 = 256;
const RANKED_FIXED_WORK: u64 = 512;

/// A page in a complete delivery ranking, distinct from the legacy pair offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankedDiscoveryRequest {
    pub kind: BuildKind,
    pub item: Option<EntityId>,
    pub target: Option<[u32; 3]>,
    pub rank_offset: usize,
    pub limit: usize,
    /// The complete eligible-item/target domain must fit this bound.
    pub max_pairs: usize,
    /// One shared allowance for complete projection, floods and path witnesses.
    pub route: RouteRequest,
}
impl RankedDiscoveryRequest {
    pub fn validate(self) -> Result<()> {
        self.pair_request().validate()?;
        if self.rank_offset > MAX_PAIRS_PER_PAGE {
            return Err(invalid(
                "furniture rank offset exceeds the complete scan bound",
            ));
        }
        Ok(())
    }

    fn pair_request(self) -> DiscoveryRequest {
        DiscoveryRequest {
            kind: self.kind,
            item: self.item,
            target: self.target,
            offset: 0,
            limit: self.limit,
            max_pairs: self.max_pairs,
            route: Some(self.route),
        }
    }
}

/// Every page has inspected the entire eligible-item/target domain. A final page
/// is not a new source observation or a global absence/hauling proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedDiscoveryPage {
    pub candidates: Vec<DiscoveryCandidate>,
    pub rejected_items: BTreeMap<&'static str, usize>,
    pub rejected_pairs: BTreeMap<&'static str, usize>,
    pub observed_items: usize,
    pub considered_items: usize,
    pub eligible_items: usize,
    pub total_targets: usize,
    pub total_pairs: usize,
    pub rank_offset: usize,
    pub examined: usize,
    pub eligible_pairs: usize,
    pub next_rank_offset: Option<usize>,
    pub work_units: u64,
    pub routes: RouteCoverage,
    /// Binds complete source/policy/filter identity and every ordered pair
    /// outcome, independent of rank offset, page size and work allowance.
    pub selection_witness: Digest32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RankedCandidate {
    // The first five entries uniquely identify a pair in this validated source.
    rank: [u32; 5],
    item_index: usize,
    path_witness: Digest32,
}

/// Prepay complete input qualification, the declared maximum pair domain, one
/// shared route-work allowance and bounded heap/witness work. The exact pair
/// count is admitted after the fully prepaid item census and before routing.
pub fn required_ranked_bytes(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    policy: &DiscoveryPolicy,
    request: RankedDiscoveryRequest,
) -> Result<u64> {
    request.validate()?;
    let base = required_bytes(map, observed, policy, request.pair_request())?;
    Ok(base
        + (request.max_pairs as u64 * RANKED_PAIR_WORK
            + request.limit as u64 * 64
            + RANKED_FIXED_WORK)
            * 128)
}

fn target_domain(map: &MapRegion, target: Option<[u32; 3]>) -> Result<(usize, usize, usize)> {
    let [sx, sy, sz] = map.region.size;
    let nx = sx.saturating_sub(2) as usize;
    let ny = sy.saturating_sub(2) as usize;
    let count = if let Some(target) = target {
        let [ox, oy, _] = map.region.origin;
        if map.region.index(target).is_none()
            || target[0] <= ox
            || target[1] <= oy
            || target[0] >= ox + sx - 1
            || target[1] >= oy + sy - 1
        {
            return Err(invalid(
                "selected target requires a complete retained same-level halo",
            ));
        }
        1
    } else {
        nx * ny * sz as usize
    };
    Ok((nx, ny, count))
}

/// Find the requested slice of the complete `(steps,z,y,x,item_id)` ranking.
/// One target-rooted checked flood serves each contiguous item range; the heap
/// holds at most offset+limit keys (and never more than 4096). A late failure
/// discards the whole result even after finding a zero-step candidate.
pub fn discover_ranked(
    map: &MapRegion,
    observed: &LiveOperationsObservation,
    policy: &DiscoveryPolicy,
    request: RankedDiscoveryRequest,
    context: &OperationContext,
    mut checkpoint: impl FnMut() -> Result<()>,
) -> Result<RankedDiscoveryPage> {
    context.budget.validate()?;
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
    let mut work = Work {
        context,
        deadline: Instant::now()
            .checked_add(Duration::from_millis(context.budget.max_wall_millis))
            .ok_or_else(exhausted)?,
        check: &mut checkpoint,
        units: 0,
    };
    let bytes = required_ranked_bytes(map, observed, policy, request)?;
    let entities = map.cells.len()
        + observed.items.len()
        + observed.jobs.jobs.len()
        + observed.buildings.len()
        + 1;
    if context.budget.max_bytes < bytes || entities > context.budget.max_entities as usize {
        return Err(exhausted());
    }
    let (nx, ny, total_targets) = target_domain(map, request.target)?;
    work.checkpoint()?;
    // Same complete map validation as the ordinary scanner, with caller control
    // throughout the largest retained map before source indexing starts.
    for (index, cell) in map.cells.iter().enumerate() {
        if index.is_multiple_of(128) {
            work.checkpoint()?;
        }
        if let Cell::Visible(tile) = cell {
            tile.validate()
                .map_err(|_| invalid("invalid retained furniture terrain"))?;
        }
    }
    observed.validate_profile(OperationsProfile::PagedV1_4)?;
    if !observed.jobs.paused {
        return Err(invalid("furniture discovery requires a paused source"));
    }
    work.charge(entities as u64 + observed.attachments.len() as u64)?;
    work.checkpoint()?;
    let mut unavailable = BTreeSet::new();
    for attachment in &observed.attachments {
        work.charge(1)?;
        unavailable.insert(attachment.item_native_id);
    }
    for item in &observed.items {
        work.charge(1)?;
        if let Some(container) = item.container_native_id {
            unavailable.insert(container);
        }
    }
    let mut jobs = BTreeSet::new();
    for job in &observed.jobs.jobs {
        work.charge(1)?;
        jobs.insert(job.position);
    }
    let mut eligible = Vec::new();
    let mut rejected_items = BTreeMap::new();
    let mut considered_items = 0;
    for item in &observed.items {
        work.charge(1)?;
        if request
            .item
            .is_some_and(|id| item_entity_id(item.native_id) != id)
        {
            continue;
        }
        considered_items += 1;
        if let Some(reason) =
            item_blocker(map, item, request.kind, &unavailable, policy, &mut work)?
        {
            *rejected_items.entry(reason).or_default() += 1;
        } else {
            eligible.push(item);
        }
    }
    if request.item.is_some() && considered_items == 0 {
        return Err(invalid(
            "selected canonical item is absent from this exact observation",
        ));
    }
    let total_pairs = total_targets
        .checked_mul(eligible.len())
        .ok_or_else(exhausted)?;
    if total_pairs > request.max_pairs {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "shortest furniture selection requires the complete pair domain within max_pairs",
        ));
    }
    if request.rank_offset > total_pairs {
        return Err(invalid(
            "furniture rank offset exceeds the complete pair domain",
        ));
    }
    work.checkpoint()?;
    let mut routes = routes::Model::new(map, observed, policy, &jobs, request.route, &mut work)?;
    // The route coverage's source/policy identities are immutable even while its
    // shared work allowance and one cached target flood advance.
    let mut selection_witness = selection_seed(
        routes.identity(),
        request,
        total_targets,
        total_pairs,
        considered_items,
        eligible.len(),
        &rejected_items,
    );
    work.charge(RANKED_FIXED_WORK)?;
    let keep = request
        .rank_offset
        .saturating_add(request.limit)
        .min(total_pairs);
    let mut best = BinaryHeap::<RankedCandidate>::with_capacity(keep);
    let mut rejected_pairs = BTreeMap::new();
    let mut eligible_pairs = 0usize;
    for index in 0..total_pairs {
        work.checkpoint()?;
        let origin = index / eligible.len();
        let item_index = index % eligible.len();
        let item = eligible[item_index];
        let [ox, oy, oz] = map.region.origin;
        let target = match request.target {
            Some(target) => target,
            None => [
                ox + 1 + (origin % nx) as u32,
                oy + 1 + ((origin / nx) % ny) as u32,
                oz + (origin / (nx * ny)) as u32,
            ],
        };
        let mut blocker = target_blocker(map, target, &jobs, policy, &mut work)?;
        let mut route = None;
        if blocker.is_none() {
            match routes.select(item, target, &mut work)? {
                routes::Selection::Candidate(selected) => route = Some(selected),
                routes::Selection::Rejected(reason) => blocker = Some(reason),
            }
        }
        selection_witness = pair_witness(
            selection_witness,
            index,
            item.native_id,
            target,
            blocker,
            route.as_ref(),
        )?;
        work.charge(RANKED_PAIR_WORK)?;
        if let Some(reason) = blocker {
            *rejected_pairs.entry(reason).or_default() += 1;
        } else if let Some(route) = route {
            eligible_pairs += 1;
            let [x, y, z] = target;
            let candidate = RankedCandidate {
                rank: [route.steps, z, y, x, item.native_id],
                item_index,
                path_witness: route.path_witness,
            };
            if best.len() < keep {
                best.push(candidate);
            } else if best.peek().is_some_and(|worst| candidate < *worst) {
                best.pop();
                best.push(candidate);
            }
        }
    }
    work.checkpoint()?;
    if request.rank_offset > eligible_pairs {
        return Err(invalid(
            "furniture rank offset exceeds the complete eligible ranking",
        ));
    }
    let count = request.limit.min(eligible_pairs - request.rank_offset);
    let mut selected = Vec::with_capacity(count);
    for _ in 0..count {
        work.checkpoint()?;
        selected.push(
            best.pop()
                .ok_or_else(|| invalid("incomplete ranked furniture prefix"))?,
        );
        work.charge(64)?;
    }
    selected.reverse();
    let mut candidates = Vec::with_capacity(count);
    for candidate in selected {
        let [steps, z, y, x, _] = candidate.rank;
        let item = eligible[candidate.item_index];
        candidates.push(DiscoveryCandidate {
            selection: BuildSelection::new(request.kind, item.native_id, [x, y, z])?,
            position: [
                item.raw_position.x as u32,
                item.raw_position.y as u32,
                item.raw_position.z as u32,
            ],
            material_type: item.material_type,
            material_index: item.material_index,
            route: Some(CandidateRoute {
                steps,
                path_witness: candidate.path_witness,
            }),
        });
    }
    let mut completed = b"dfmcp.furniture-ranked-complete/1\0".to_vec();
    completed.extend_from_slice(selection_witness.as_bytes());
    completed.extend_from_slice(&(total_pairs as u32).to_be_bytes());
    completed.extend_from_slice(&(eligible_pairs as u32).to_be_bytes());
    selection_witness = Digest32::of_bytes(&completed);
    work.checkpoint()?;
    let next = request.rank_offset + count;
    Ok(RankedDiscoveryPage {
        candidates,
        rejected_items,
        rejected_pairs,
        observed_items: observed.items.len(),
        considered_items,
        eligible_items: eligible.len(),
        total_targets,
        total_pairs,
        rank_offset: request.rank_offset,
        examined: total_pairs,
        eligible_pairs,
        next_rank_offset: (next < eligible_pairs).then_some(next),
        work_units: work.units,
        routes: routes.coverage(),
        selection_witness,
    })
}

fn selection_seed(
    coverage: &RouteCoverage,
    request: RankedDiscoveryRequest,
    total_targets: usize,
    total_pairs: usize,
    considered_items: usize,
    eligible_items: usize,
    rejected_items: &BTreeMap<&'static str, usize>,
) -> Digest32 {
    let mut bytes = b"dfmcp.furniture-ranked-selection/1\0".to_vec();
    bytes.extend_from_slice(SHORTEST_DELIVERY_POLICY.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(coverage.map_digest.as_bytes());
    bytes.extend_from_slice(coverage.operations_source_digest.as_bytes());
    bytes.extend_from_slice(coverage.policy_digest.as_bytes());
    bytes.push(request.kind as u8);
    match request.item {
        Some(item) => {
            bytes.push(1);
            bytes.extend_from_slice(&item.get().to_be_bytes());
        }
        None => bytes.push(0),
    }
    match request.target {
        Some(target) => {
            bytes.push(1);
            for value in target {
                bytes.extend_from_slice(&value.to_be_bytes());
            }
        }
        None => bytes.push(0),
    }
    for count in [total_targets, total_pairs, considered_items, eligible_items] {
        bytes.extend_from_slice(&(count as u32).to_be_bytes());
    }
    bytes.extend_from_slice(&(rejected_items.len() as u32).to_be_bytes());
    for (reason, count) in rejected_items {
        bytes.extend_from_slice(&(reason.len() as u32).to_be_bytes());
        bytes.extend_from_slice(reason.as_bytes());
        bytes.extend_from_slice(&(*count as u32).to_be_bytes());
    }
    Digest32::of_bytes(&bytes)
}

fn pair_witness(
    previous: Digest32,
    index: usize,
    item: u32,
    target: [u32; 3],
    blocker: Option<&'static str>,
    route: Option<&CandidateRoute>,
) -> Result<Digest32> {
    let mut bytes = b"dfmcp.furniture-ranked-pair/1\0".to_vec();
    bytes.extend_from_slice(previous.as_bytes());
    bytes.extend_from_slice(&(index as u32).to_be_bytes());
    bytes.extend_from_slice(&item_entity_id(item).get().to_be_bytes());
    for value in target {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    match (blocker, route) {
        (Some(reason), None) => {
            bytes.push(0);
            bytes.extend_from_slice(&(reason.len() as u32).to_be_bytes());
            bytes.extend_from_slice(reason.as_bytes());
        }
        (None, Some(route)) => {
            bytes.push(1);
            bytes.extend_from_slice(&route.steps.to_be_bytes());
            bytes.extend_from_slice(route.path_witness.as_bytes());
        }
        _ => return Err(invalid("inconsistent complete furniture pair decision")),
    }
    Ok(Digest32::of_bytes(&bytes))
}
