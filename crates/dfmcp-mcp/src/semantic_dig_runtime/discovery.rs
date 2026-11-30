//! Retained-source mining suggestions for the ordinary original-goal workflow.
use super::*;
use dfmcp_adapter::semantic_dig::discovery::{DiscoveryRequest, discover_from, required_bytes_from};

impl<S: Shell> Runtime<S> {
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
        let page = discover_from(map, &job_positions, &policy, request, approach_from, &local, || {
            let current = work.narrow(&local)?;
            self.shell.check_environment()?;
            current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
        })?;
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
            result["approach_policy"] = json!("observed_cardinal_floor_stairs_to_side_adjacent_stance/1");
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
