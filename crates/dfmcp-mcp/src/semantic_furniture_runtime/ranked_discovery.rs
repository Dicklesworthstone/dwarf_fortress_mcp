//! Complete retained-source delivery rankings for the ordinary furniture plan.
use super::*;
use dfmcp_adapter::semantic_furniture::discovery::{
    PATH_POLICY, ROUTE_POLICY, RankedDiscoveryRequest, SHORTEST_DELIVERY_POLICY, discover_ranked,
    required_ranked_bytes,
};

/// The adapter's complete decision witness pins source, scope and filters. The
/// query additionally pins session, observation and all requested page/work
/// limits. A continuation may change only its rank, never its interpretation.
fn selection_witness(
    c: &OperationContext,
    seal: Digest32,
    source: Digest32,
    scan: Digest32,
    request: RankedDiscoveryRequest,
) -> Digest32 {
    let mut bytes = b"dfmcp-furniture-ranked-query/1\0".to_vec();
    bytes.extend_from_slice(SHORTEST_DELIVERY_POLICY.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(&c.session_id.get().to_be_bytes());
    bytes.extend_from_slice(seal.as_bytes());
    bytes.extend_from_slice(source.as_bytes());
    bytes.extend_from_slice(scan.as_bytes());
    bytes.extend_from_slice(&(request.limit as u64).to_be_bytes());
    bytes.extend_from_slice(&(request.max_pairs as u64).to_be_bytes());
    bytes.extend_from_slice(&request.route.max_steps.to_be_bytes());
    bytes.extend_from_slice(&request.route.max_work.to_be_bytes());
    Digest32::of_bytes(&bytes)
}

impl<S: Shell> Runtime<S> {
    /// Each page repeats the complete admitted pair scan. A small page never
    /// upgrades a local best choice to a global shortest-delivery claim.
    pub fn ranked_furniture_candidates(
        &mut self,
        seal: Digest32,
        request: RankedDiscoveryRequest,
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
        // Source qualification and hashing include citizens as well as routing
        // inputs. A caller can narrow its allowance after observation, so the
        // native acquisition's complete census must be admitted again here.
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
            .checked_add(required_ranked_bytes(map, observed, &policy, request)?)
            .ok_or_else(|| exhausted("ranked furniture discovery reservation overflow"))?;
        let local = work.reserve(cost)?;
        PredicateEvidence::scoped(snapshot, self.shell.spatial_policy(&basis.state, &local)?)?;
        let page = discover_ranked(map, observed, &policy, request, &local, || {
            let current = work.narrow(&local)?;
            self.shell.check_environment()?;
            current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
        })?;
        let source_digest = raw.source_digest()?;
        let witness = selection_witness(c, seal, source_digest, page.selection_witness, request);
        if expected_selection.is_some_and(|expected| expected != witness) {
            return Err(DfmcpError::new(
                ErrorCode::CursorGap,
                "ranked furniture continuation differs from its exact selection; restart at rank_offset zero",
            ));
        }
        let candidates: Vec<_> = page
            .candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| {
                let selection = candidate.selection;
                let item = item_entity_id(selection.item_id()).get().to_string();
                let [x, y, z] = selection.target();
                let route = candidate.route.as_ref().ok_or_else(|| {
                    DfmcpError::new(
                        ErrorCode::InternalInvariantViolation,
                        "ranked furniture candidate lost its observed delivery route",
                    )
                })?;
                Ok(json!({
                    "rank":page.rank_offset + index,
                    "item":item,"kind":selection.kind().as_str(),"target":selection.target(),
                    "item_position":candidate.position,
                    "material_type":candidate.material_type,"material_index":candidate.material_index,
                    "halo":[x-1,y-1,z,x+1,y+1,z],
                    "route":{"steps":route.steps,"path_witness":route.path_witness.to_hex()},
                    "plan_selection":{"expected_observation":seal.to_hex(),
                        "kind":selection.kind().as_str(),"item":item,"target":selection.target()}
                }))
            })
            .collect::<Result<_>>()?;
        let next_query = page.next_rank_offset.map(|rank_offset| {
            let mut next = json!({"mode":"furniture_candidates","selection":"shortest_delivery",
                "expected_observation":seal.to_hex(),"expected_selection":witness.to_hex(),
                "kind":request.kind.as_str(),"rank_offset":rank_offset,
                "limit":request.limit,"max_pairs":request.max_pairs,
                "route":{"max_steps":request.route.max_steps,"max_work":request.route.max_work}});
            if let Some(item) = request.item {
                next["item"] = json!(item.get().to_string());
            }
            if let Some(target) = request.target {
                next["target"] = json!(target);
            }
            next
        });
        // Separate sections keep each closed object below the default macro
        // recursion limit while preserving one complete bounded response.
        let source = json!({
            "kind":"furniture_candidates","schema":"dfmcp.furniture-candidates/2",
            "seal":seal.to_hex(),"source_digest":source_digest.to_hex(),
            "anchor":anchor_json(snapshot.anchor()),"paused":snapshot.paused,
            "observed_region":{"origin":map.region.origin,"size":map.region.size},
            "furniture_kind":request.kind.as_str(),
            "ordering":"route_steps_then_target_z_y_x_then_eligible_native_item_id",
            "selection":{"policy":SHORTEST_DELIVERY_POLICY,
                "rank_order":["steps","z","y","x","item_id"],
                "scan_witness":page.selection_witness.to_hex(),"witness":witness.to_hex(),
                "coverage":"complete_observed_pair_domain","page_scope":"eligible_candidate_ranks",
                "minimum_included":page.rank_offset == 0 && page.eligible_pairs > 0,
                "native_pathfinding_proven":false,"continuous_stability_proven":false}
        });
        let coverage = json!({
            "rank_offset":page.rank_offset,"examined_pairs":page.examined,"total_pairs":page.total_pairs,
            "eligible_pairs":page.eligible_pairs,"total_targets":page.total_targets,
            "observed_items":page.observed_items,"considered_items":page.considered_items,
            "eligible_observed_items":page.eligible_items,"returned":candidates.len(),"candidates":candidates,
            "rejected_items_by_first_reason":page.rejected_items,
            "rejected_pairs_by_first_reason":page.rejected_pairs,"work_units":page.work_units,
            "complete":page.next_rank_offset.is_none(),"entire_pair_domain_examined":true,
            "next_query":next_query
        });
        let statements = json!({
            "native_calls":0,"game_mutation_dispatched":false,
            "candidate_status":"requires_fresh_native_capture","items_reserved":false,
            "unestablished":["native item wear, flags and references not in spatial/1.8",
                "native placement eligibility and support","native hauling routes and worker availability",
                "structural safety","current state and route preservation after the observation"],
            "interpretation":"Candidates rank complete observed item/target pairs by modeled delivery distance within this retained observation and operator scope. Rejected pairs and an empty complete domain do not establish global absence or in-game inaccessibility.",
            "next_step":"Add an explicit future deadline_tick to a candidate plan_selection and pass it to the ordinary fortress.plan; review its fresh native paired seal before commit."
        });
        let mut result = Value::Object(serde_json::Map::new());
        for section in [source, coverage, statements] {
            let Value::Object(fields) = section else {
                return Err(invalid(
                    "ranked furniture discovery page section is not an object",
                ));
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
        let routes = &page.routes;
        let coverage = json!({"tiles":routes.tiles,"visible_tiles":routes.visible_tiles,
            "hidden_tiles":routes.hidden_tiles,"unallocated_tiles":routes.unallocated_tiles,
            "modeled_tiles":routes.modeled_tiles,"excluded_visible_tiles":routes.excluded_visible_tiles});
        result["route_model"] = json!({"policy":ROUTE_POLICY,"path_policy":PATH_POLICY,
            "map_digest":routes.map_digest.to_hex(),"operations_source_digest":routes.operations_source_digest.to_hex(),
            "policy_digest":routes.policy_digest.to_hex(),
            "max_steps":routes.max_steps,"max_work":routes.max_work,"work_units":routes.work_units,
            "coverage":coverage,"path_output":"complete_path_digest_and_step_count",
            "interpretation":"Each candidate has a complete modeled item-to-target route within this retained map and operator scope. Missing routes describe only this bounded projection; they do not prove in-game inaccessibility. Native hauling, workers and future route preservation remain unestablished."});
        // All work completes under the same independently issued scope. Source
        // or operator-policy revocation before publication withdraws the page.
        let current = work.narrow(&local)?;
        PredicateEvidence::scoped(snapshot, self.shell.spatial_policy(&basis.state, &current)?)?;
        let current_policy = self.shell.discovery_policy(&current)?;
        if current_policy.scope != policy.scope || current_policy.protected != policy.protected {
            return Err(denied(
                "furniture discovery policy changed before publication",
            ));
        }
        self.shell.check_environment()?;
        let mut view = self.view(&work.narrow(&output)?)?;
        view.observation = Some(result);
        Ok(view)
    }
}
