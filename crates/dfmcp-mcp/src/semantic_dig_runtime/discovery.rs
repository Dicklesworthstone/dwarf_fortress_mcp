//! Retained-source mining suggestions for the ordinary original-goal workflow.
use super::*;
use dfmcp_adapter::semantic_dig::discovery::{
    DiscoveryRequest, discover_from, required_bytes_from,
};
use dfmcp_adapter::semantic_dig::discovery::{
    RankedDiscoveryRequest, SHORTEST_APPROACH_POLICY, discover_ranked, required_ranked_bytes,
};

/// Stable across ranked pages, but not across source, session, request or policy
/// changes. Fixed-width fields avoid incidental JSON serialization as identity.
fn selection_witness(
    c: &OperationContext,
    seal: Digest32,
    source: Digest32,
    scan: Digest32,
    root: [u32; 3],
    request: RankedDiscoveryRequest,
) -> Digest32 {
    let mut bytes = b"dfmcp-mining-ranked-query/1\0".to_vec();
    bytes.extend_from_slice(SHORTEST_APPROACH_POLICY.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(&c.session_id.get().to_be_bytes());
    bytes.extend_from_slice(seal.as_bytes());
    bytes.extend_from_slice(source.as_bytes());
    bytes.extend_from_slice(scan.as_bytes());
    for coordinate in root {
        bytes.extend_from_slice(&coordinate.to_be_bytes());
    }
    bytes.extend_from_slice(&request.width.to_be_bytes());
    bytes.extend_from_slice(&request.height.to_be_bytes());
    bytes.extend_from_slice(&(request.limit as u64).to_be_bytes());
    bytes.extend_from_slice(&(request.max_origins as u64).to_be_bytes());
    Digest32::of_bytes(&bytes)
}

impl<S: Shell> Runtime<S> {
    /// Complete-source ranking is separate from the legacy origin-page API.
    /// Every page repeats the complete admitted scan; the continuation pins its
    /// full decision witness and never treats a page-local minimum as global.
    pub fn ranked_mine_candidates(
        &mut self,
        seal: Digest32,
        request: RankedDiscoveryRequest,
        approach_from: [u32; 3],
        expected_selection: Option<Digest32>,
        c: &OperationContext,
    ) -> Result<View> {
        request.validate()?;
        if (request.rank_offset > 0) != expected_selection.is_some()
            || expected_selection == Some(Digest32::ZERO)
        {
            return Err(invalid(
                "ranked continuation requires a nonzero selection witness exactly when rank_offset is nonzero",
            ));
        }
        self.check(c, false)?;
        c.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
        if self.mode == Mode::Offline
            || self.source_fenced
            || self.original.is_some()
            || self.archive.is_some()
        {
            return Err(denied(
                "mining discovery requires an active observed source before retaining an original goal",
            ));
        }
        let basis = self
            .basis
            .as_ref()
            .filter(|b| b.seal == seal)
            .ok_or_else(|| {
                invalid("mining discovery requires the exact current observation seal")
            })?;
        if basis.state.anchor() != c.anchor {
            return Err(DfmcpError::new(
                ErrorCode::StaleAnchor,
                "mining discovery basis predates the current authority frontier",
            ));
        }
        let mut work = Work::new(c)?;
        let output = work.reserve(VIEW_BYTES)?;
        let policy = self.shell.discovery_policy(&work.current()?)?;
        let raw = basis.state.observation();
        let map = &raw.spatial().terrain().map;
        let jobs = &raw.spatial().operations().jobs.jobs;
        // Complete-domain and work admission precede source qualification, job
        // collection, route flooding and candidate evaluation.
        let cost = required_ranked_bytes(map, jobs.len(), &policy, request, approach_from)?;
        let local = work.reserve(cost)?;
        basis
            .state
            .evidence(self.shell.spatial_policy(&basis.state, &local)?)?;
        let job_positions: Vec<_> = jobs.iter().map(|job| job.position).collect();
        let page = discover_ranked(
            map,
            &job_positions,
            &policy,
            request,
            approach_from,
            &local,
            || {
                let current = work.narrow(&local)?;
                self.shell.check_environment()?;
                current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
            },
        )?;
        let witness = selection_witness(
            c,
            seal,
            basis.state.source_digest(),
            page.scan_witness,
            approach_from,
            request,
        );
        if expected_selection.is_some_and(|expected| expected != witness) {
            return Err(DfmcpError::new(
                ErrorCode::CursorGap,
                "ranked mining continuation differs from its exact selection; restart at rank_offset zero",
            ));
        }
        let candidates: Vec<_> = page
            .candidates
            .iter()
            .enumerate()
            .map(|(index, region)| {
                let (stance, steps) =
                    page.approaches.get(&region.coordinates()).ok_or_else(|| {
                        DfmcpError::new(
                            ErrorCode::InternalInvariantViolation,
                            "ranked mining candidate lost its observed approach",
                        )
                    })?;
                Ok(
                    json!({"rank":page.rank_offset + index,"target":region.coordinates(),
                    "halo":[region.halo().min.x,region.halo().min.y,region.halo().min.z,
                        region.halo().max.x,region.halo().max.y,region.halo().max.z],
                    "shared_block_writes":[region.write_area().min.x,region.write_area().min.y,
                        region.write_area().min.z,region.write_area().max.x,
                        region.write_area().max.y,region.write_area().max.z],
                    "approach":{"stance":stance,"steps":steps}}),
                )
            })
            .collect::<Result<_>>()?;
        let rejected: std::collections::BTreeMap<_, _> = page
            .rejected
            .iter()
            .map(|(reason, count)| (reason.as_str(), *count))
            .collect();
        let next_query = page.next_rank_offset.map(|rank_offset| json!({
            "mode":"mine_candidates","selection":"shortest_approach",
            "expected_observation":seal.to_hex(),"expected_selection":witness.to_hex(),
            "width":request.width,"height":request.height,"rank_offset":rank_offset,
            "limit":request.limit,"max_origins":request.max_origins,"approach_from":approach_from,
        }));
        let result = json!({
            "kind":"mine_candidates","schema":"dfmcp.mining-candidates/2",
            "seal":seal.to_hex(),"source_digest":basis.state.source_digest().to_hex(),
            "anchor":anchor_json(basis.state.anchor()),"paused":basis.state.snapshot().paused,
            "observed_region":{"origin":map.region.origin,"size":map.region.size},
            "width":request.width,"height":request.height,"rank_offset":page.rank_offset,
            "examined_origins":page.examined,"total_origins":page.total_origins,
            "eligible_targets":page.eligible_targets,"returned":candidates.len(),"candidates":candidates,
            "rejected_origins_by_first_reason":rejected,"work_units":page.work_units,
            "complete":page.next_rank_offset.is_none(),"entire_domain_examined":true,
            "next_query":next_query,"native_calls":0,"game_mutation_dispatched":false,
            "candidate_status":"requires_fresh_native_capture",
            "approach_from":approach_from,
            "approach_policy":"observed_cardinal_floor_stairs_to_side_adjacent_stance/1",
            "selection":{"policy":SHORTEST_APPROACH_POLICY,"rank_order":["steps","z","y","x"],
                "scan_witness":page.scan_witness.to_hex(),"witness":witness.to_hex(),
                "coverage":"complete_observed_origin_domain","page_scope":"eligible_candidate_ranks",
                "minimum_included":page.rank_offset == 0 && page.eligible_targets > 0,
                "native_pathfinding_proven":false,"continuous_stability_proven":false},
            "unestablished":["natural-wall material","aquifers","features","smoothing flags",
                "native designation eligibility","mining reachability","structural safety",
                "current state after the observation"],
            "next_step":"Use a candidate target and this expected_observation in the ordinary kind=mine plan with an explicit deadline; review its separately revalidated paired seal before commit."
        });
        let current = work.narrow(&local)?;
        basis
            .state
            .evidence(self.shell.spatial_policy(&basis.state, &current)?)?;
        let current_policy = self.shell.discovery_policy(&current)?;
        if current_policy.scope != policy.scope || current_policy.protected != policy.protected {
            return Err(denied("mining discovery policy changed before publication"));
        }
        self.shell.check_environment()?;
        let mut view = self.view(&work.narrow(&output)?)?;
        view.observation = Some(result);
        Ok(view)
    }

    pub fn mine_candidates(
        &mut self,
        seal: Digest32,
        request: DiscoveryRequest,
        approach_from: Option<[u32; 3]>,
        c: &OperationContext,
    ) -> Result<View> {
        request.validate()?;
        self.check(c, false)?;
        c.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)?;
        if self.mode == Mode::Offline
            || self.source_fenced
            || self.original.is_some()
            || self.archive.is_some()
        {
            return Err(denied(
                "mining discovery requires an active observed source before retaining an original goal",
            ));
        }
        let basis = self
            .basis
            .as_ref()
            .filter(|b| b.seal == seal)
            .ok_or_else(|| {
                invalid("mining discovery requires the exact current observation seal")
            })?;
        if basis.state.anchor() != c.anchor {
            return Err(DfmcpError::new(
                ErrorCode::StaleAnchor,
                "mining discovery basis predates the current authority frontier",
            ));
        }
        let mut work = Work::new(c)?;
        let output = work.reserve(VIEW_BYTES)?;
        let policy = self.shell.discovery_policy(&work.current()?)?;
        let raw = basis.state.observation();
        let map = &raw.spatial().terrain().map;
        let jobs = &raw.spatial().operations().jobs.jobs;
        let cost = required_bytes_from(map, jobs.len(), &policy, request, approach_from)?;
        let local = work.reserve(cost)?;
        // Re-establish current source authority even though this call does not
        // acquire native data. A stored observation seal cannot grant it.
        basis
            .state
            .evidence(self.shell.spatial_policy(&basis.state, &local)?)?;
        let job_positions: Vec<_> = jobs.iter().map(|job| job.position).collect();
        let page = discover_from(
            map,
            &job_positions,
            &policy,
            request,
            approach_from,
            &local,
            || {
                let current = work.narrow(&local)?;
                self.shell.check_environment()?;
                current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
            },
        )?;
        let candidates: Vec<_> = page
            .candidates
            .iter()
            .map(|region| {
                let mut candidate = json!({"target":region.coordinates(),
                "halo":[region.halo().min.x,region.halo().min.y,region.halo().min.z,
                    region.halo().max.x,region.halo().max.y,region.halo().max.z],
                "shared_block_writes":[region.write_area().min.x,region.write_area().min.y,
                    region.write_area().min.z,region.write_area().max.x,
                    region.write_area().max.y,region.write_area().max.z]});
                if let Some((stance, steps)) = page.approaches.get(&region.coordinates()) {
                    candidate["approach"] = json!({"stance":stance,"steps":steps});
                }
                candidate
            })
            .collect();
        let rejected: std::collections::BTreeMap<_, _> = page
            .rejected
            .iter()
            .map(|(reason, count)| (reason.as_str(), *count))
            .collect();
        let next_query = page.next_offset.map(|offset| {
            let mut query = json!({
                "mode":"mine_candidates","expected_observation":seal.to_hex(),
                "width":request.width,"height":request.height,"offset":offset,
                "limit":request.limit,"max_origins":request.max_origins,
            });
            if let Some(root) = approach_from {
                query["approach_from"] = json!(root);
            }
            query
        });
        let mut result = json!({
            "kind":"mine_candidates","schema":"dfmcp.mining-candidates/1",
            "seal":seal.to_hex(),"source_digest":basis.state.source_digest().to_hex(),
            "anchor":anchor_json(basis.state.anchor()),"paused":basis.state.snapshot().paused,
            "observed_region":{"origin":map.region.origin,"size":map.region.size},
            "width":request.width,"height":request.height,"offset":page.offset,
            "examined_origins":page.examined,"total_origins":page.total_origins,
            "returned":candidates.len(),"candidates":candidates,
            "rejected_origins_by_first_reason":rejected,"work_units":page.work_units,
            "complete":page.next_offset.is_none(),
            "entire_domain_examined":page.offset==0 && page.next_offset.is_none(),
            "next_query":next_query,"native_calls":0,"game_mutation_dispatched":false,
            "candidate_status":"requires_fresh_native_capture",
            "unestablished":["natural-wall material","aquifers","features","smoothing flags",
                "native designation eligibility","mining reachability","structural safety",
                "current state after the observation"],
            "next_step":"Use a candidate target and this expected_observation in the ordinary kind=mine plan with an explicit deadline; review its separately revalidated paired seal before commit."
        });
        if let Some(root) = approach_from {
            result["approach_from"] = json!(root);
            result["approach_policy"] =
                json!("observed_cardinal_floor_stairs_to_side_adjacent_stance/1");
        }
        // Complete source policy is rechecked before publishing a page. No
        // discovery result is cached as a native preparation or current truth.
        let current = work.narrow(&local)?;
        basis
            .state
            .evidence(self.shell.spatial_policy(&basis.state, &current)?)?;
        let mut view = self.view(&work.narrow(&output)?)?;
        view.observation = Some(result);
        Ok(view)
    }
}
