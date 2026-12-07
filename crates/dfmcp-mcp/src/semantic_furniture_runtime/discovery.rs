//! Read-only furniture choices from the exact retained canonical observation.
use super::*;
use dfmcp_adapter::semantic_furniture::discovery::{
    DiscoveryRequest, PATH_POLICY, ROUTE_POLICY, discover, required_bytes,
};

impl<S: Shell> Runtime<S> {
    pub fn furniture_candidates(
        &mut self,
        seal: Digest32,
        request: DiscoveryRequest,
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
                "furniture discovery requires an active observed source before retaining an original goal",
            ));
        }
        let basis = self
            .basis
            .as_ref()
            .filter(|b| b.seal == seal)
            .ok_or_else(|| {
                invalid("furniture discovery requires the exact current observation seal")
            })?;
        let snapshot = basis
            .state
            .snapshot()
            .ok_or_else(|| invalid("canonical furniture discovery snapshot is absent"))?;
        if snapshot.anchor() != c.anchor {
            return Err(DfmcpError::new(
                ErrorCode::StaleAnchor,
                "furniture discovery basis predates the current authority frontier",
            ));
        }
        if !snapshot.paused {
            return Err(invalid("furniture discovery requires a paused observation"));
        }
        let raw = basis
            .state
            .observation_full()
            .ok_or_else(|| invalid("typed furniture discovery source is absent"))?;
        let map = &raw.spatial().terrain().map;
        let observed = raw.spatial().operations();
        // Qualified spatial evidence includes the citizen roster. The caller
        // may narrow its allowance after acquisition, so admit all source
        // entities before policy validation or complete-source hashing.
        let entities = 2usize
            .saturating_add(map.cells.len())
            .saturating_add(observed.items.len())
            .saturating_add(observed.jobs.jobs.len())
            .saturating_add(observed.buildings.len())
            .saturating_add(raw.citizens().len());
        if entities > c.budget.max_entities as usize {
            return Err(exhausted(
                "complete furniture source exceeds the current entity allowance",
            ));
        }
        let mut work = Work::new(c)?;
        let output = work.reserve(VIEW_BYTES)?;
        let policy = self.shell.discovery_policy(&work.current()?)?;
        let cost = LOCAL_BYTES
            .checked_add(required_bytes(map, observed, &policy, request)?)
            .ok_or_else(|| exhausted("furniture discovery reservation overflow"))?;
        let local = work.reserve(cost)?;
        PredicateEvidence::scoped(snapshot, self.shell.spatial_policy(&basis.state, &local)?)?;
        let page = discover(map, observed, &policy, request, &local, || {
            let current = work.narrow(&local)?;
            self.shell.check_environment()?;
            current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
        })?;
        let candidates: Vec<_> = page.candidates.iter().map(|candidate| {
            let selection = candidate.selection;
            let item = item_entity_id(selection.item_id()).get().to_string();
            let [x, y, z] = selection.target();
            let mut value = json!({
                "item":item,"kind":selection.kind().as_str(),"target":selection.target(),
                "item_position":candidate.position,
                "material_type":candidate.material_type,"material_index":candidate.material_index,
                "halo":[x-1,y-1,z,x+1,y+1,z],
                "plan_selection":{"expected_observation":seal.to_hex(),
                    "kind":selection.kind().as_str(),"item":item,"target":selection.target()}
            });
            if let Some(route) = &candidate.route {
                value["route"] = json!({"steps":route.steps,
                    "path_witness":route.path_witness.to_hex()});
            }
            value
        }).collect();
        let next_query = page.next_offset.map(|offset| {
            let mut next = json!({"mode":"furniture_candidates",
                "expected_observation":seal.to_hex(),"kind":request.kind.as_str(),
                "offset":offset,"limit":request.limit,"max_pairs":request.max_pairs});
            if let Some(item) = request.item {
                next["item"] = json!(item.get().to_string());
            }
            if let Some(target) = request.target {
                next["target"] = json!(target);
            }
            if let Some(route) = request.route {
                next["route"] = json!({"max_steps":route.max_steps,"max_work":route.max_work});
            }
            next
        });
        // Keep each closed object below the crate's default macro recursion
        // limit. Flattening preserves the public page fields and output bound.
        let source = json!({
            "kind":"furniture_candidates","schema":"dfmcp.furniture-candidates/1",
            "seal":seal.to_hex(),"source_digest":raw.source_digest()?.to_hex(),
            "anchor":anchor_json(snapshot.anchor()),"paused":snapshot.paused,
            "observed_region":{"origin":map.region.origin,"size":map.region.size},
            "furniture_kind":request.kind.as_str(),
            "ordering":"target_z_y_x_then_eligible_native_item_id"
        });
        let coverage = json!({
            "offset":page.offset,"examined_pairs":page.examined,"total_pairs":page.total_pairs,
            "total_targets":page.total_targets,"observed_items":page.observed_items,
            "considered_items":page.considered_items,"eligible_observed_items":page.eligible_items,
            "returned":candidates.len(),"candidates":candidates,
            "rejected_items_by_first_reason":page.rejected_items,
            "rejected_pairs_by_first_reason":page.rejected_pairs,"work_units":page.work_units,
            "complete":page.next_offset.is_none(),
            "entire_pair_domain_examined":page.offset==0 && page.next_offset.is_none(),
            "next_query":next_query
        });
        let statements = json!({
            "native_calls":0,"game_mutation_dispatched":false,
            "candidate_status":"requires_fresh_native_capture","items_reserved":false,
            "unestablished":["native item wear, flags and references not in spatial/1.8",
                "native placement eligibility and support","hauling routes and worker availability",
                "structural safety","current state after the observation"],
            "interpretation":"Candidates are conservative choices within this retained observation and operator scope. Empty pages and rejected pairs do not establish global absence or in-game inaccessibility.",
            "next_step":"Add an explicit future deadline_tick to a candidate plan_selection and pass it to the ordinary fortress.plan; review its fresh native paired seal before commit."
        });
        let mut result = Value::Object(serde_json::Map::new());
        for section in [source, coverage, statements] {
            let Value::Object(fields) = section else {
                return Err(invalid("furniture discovery page section is not an object"));
            };
            for (key, value) in fields {
                result[key] = value;
            }
        }
        if let Some(item) = request.item {
            result["selected_item"] = json!(item.get().to_string());
        }
        if let Some(target) = request.target {
            result["selected_target"] = json!(target);
        }
        if let Some(routes) = &page.routes {
            let coverage = json!({"tiles":routes.tiles,"visible_tiles":routes.visible_tiles,
                "hidden_tiles":routes.hidden_tiles,"unallocated_tiles":routes.unallocated_tiles,
                "modeled_tiles":routes.modeled_tiles,"excluded_visible_tiles":routes.excluded_visible_tiles});
            result["unestablished"] = json!([
                "native item wear, flags and references not in spatial/1.8",
                "native placement eligibility and support",
                "native hauling routes and worker availability",
                "structural safety",
                "current state and route preservation after the observation"
            ]);
            result["route_model"] = json!({"policy":ROUTE_POLICY,"path_policy":PATH_POLICY,
                "map_digest":routes.map_digest.to_hex(),"operations_source_digest":routes.operations_source_digest.to_hex(),
                "policy_digest":routes.policy_digest.to_hex(),
                "max_steps":routes.max_steps,"max_work":routes.max_work,"work_units":routes.work_units,
                "coverage":coverage,"path_output":"complete_path_digest_and_step_count",
                "interpretation":"Each candidate has a complete modeled item-to-target route within this retained map and operator scope. Missing routes describe only this bounded projection; they do not prove in-game inaccessibility. Native hauling, workers and future route preservation remain unestablished."});
        }
        // Stored seals never grant ongoing authority, and a page is never a
        // native preparation. Recheck the complete source before publication.
        let current = work.narrow(&local)?;
        PredicateEvidence::scoped(snapshot, self.shell.spatial_policy(&basis.state, &current)?)?;
        let mut view = self.view(&work.narrow(&output)?)?;
        view.observation = Some(result);
        Ok(view)
    }
}
