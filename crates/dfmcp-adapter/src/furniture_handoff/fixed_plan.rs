//! Retain exact caller-selected items under a complete fresh inventory source.
//! Neither matching nor route evidence is imported through this boundary.

use super::*;
use crate::furniture_allocation;
use crate::furniture_supply::FurnitureAvailability;

fn validate_pair(
    request: &FurnitureRequest,
    plan: &FurniturePlan,
    charge: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<()> {
    // Both public types are already immutable, normalized and structurally
    // bounded. Lexical slot order and sorted exclusions therefore match here.
    charge(1)?;
    require(
        request.request().slots.len() == plan.steps().len(),
        "fixed furniture plan must contain every original request slot",
    )?;
    for (slot, step) in request.request().slots.iter().zip(plan.steps()) {
        charge(1 + slot.after.len() as u64)?;
        require(
            slot.name == step.name
                && build_kind(slot.kind) == step.selection.kind()
                && slot.target == step.selection.target()
                && slot.after == step.after,
            "fixed furniture plan differs from original slot names, kinds, targets or dependencies",
        )?;
        require(
            request
                .request()
                .excluded_items
                .binary_search(&step.selection.item_id())
                .is_err(),
            "fixed furniture plan selects an explicitly excluded item",
        )?;
    }
    Ok(())
}

impl Handoff {
    /// Check the complete exact plan/request correspondence before native I/O.
    /// Both inputs retain their existing normalization and 32-slot bounds.
    /// This checks structure and exclusions, not inventory, route or authority.
    /// A sequenced plan must be paired with its effective dependency request.
    pub fn validate_fixed_plan(request: &FurnitureRequest, plan: &FurniturePlan) -> Result<()> {
        validate_pair(request, plan, &mut |_| Ok(()))
    }

    /// Bind the exact selected IDs to one fresh complete operations/1.4 source.
    /// Every selected item must satisfy the original request and shared supply
    /// policy. This never matches, substitutes items or returns a shortage.
    pub fn from_fixed_plan(
        state: &LiveOperationsState,
        context: &OperationContext,
        endpoint: SocketAddr,
        request: &FurnitureRequest,
        plan: &FurniturePlan,
        maximum_work: u64,
    ) -> Result<Self> {
        Self::from_fixed_plan_with_check(
            state,
            context,
            endpoint,
            request,
            plan,
            maximum_work,
            &mut || Ok(()),
        )
    }

    /// Keep one foreground owner's Query checks, wall deadline and work bound
    /// through correspondence, complete source validation, availability scans
    /// and immutable handoff assembly. A failed check discards the whole result.
    /// The source is this fresh inventory, not a preceding spatial query; no
    /// historical route witness, reservation or dispatch authority is transferred.
    pub fn from_fixed_plan_with_check(
        state: &LiveOperationsState,
        context: &OperationContext,
        endpoint: SocketAddr,
        request: &FurnitureRequest,
        plan: &FurniturePlan,
        maximum_work: u64,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Self> {
        context.budget.validate()?;
        require(
            maximum_work > 0 && maximum_work <= furniture_supply::MAX_WORK,
            "invalid fixed furniture handoff work ceiling",
        )?;
        let mut work = Work {
            context,
            started: Instant::now(),
            maximum: maximum_work,
            used: 0,
            checked_at: 0,
            check,
        };
        work.checkpoint()?;
        validate_pair(request, plan, &mut |units| work.charge(units))?;
        let (observed, capture) = capture_source(state, context, endpoint, request, &mut work)?;
        let snapshot = state
            .snapshot()
            .ok_or_else(|| invalid("fixed furniture source anchor is absent"))?;
        // Admission reserved all bounded source-digest copies before encoding.
        // Classification needs the complete attachment and containment domains,
        // even when the request selects a single item from a large inventory.
        work.checkpoint()?;
        let source_digest = state.source_digest()?;
        work.checkpoint()?;
        let availability = FurnitureAvailability::new(observed, &mut || work.charge(1))?;
        let mut items = Vec::with_capacity(plan.steps().len());
        for (slot, step) in request.request().slots.iter().zip(plan.steps()) {
            work.charge(1)?;
            let id = step.selection.item_id();
            let index = observed
                .items
                .binary_search_by_key(&id, |item| item.native_id)
                .map_err(|_| {
                    invalid("fixed furniture item is absent from the complete inventory")
                })?;
            let native = &observed.items[index];
            let candidate = availability.classify(native).map_err(|reason| {
                invalid(&format!("fixed furniture item is unavailable: {reason}"))
            })?;
            furniture_allocation::validate_candidate(&candidate)?;
            let distance = furniture_allocation::distance(slot, &candidate).ok_or_else(|| {
                invalid("fixed furniture item violates original kind, material, subtype, level or distance constraints")
            })?;
            let entity_id = item_entity_id(id);
            let entity = snapshot.graph.entities.get(&entity_id).ok_or_else(|| {
                invalid("fixed furniture item lacks its original canonical entity")
            })?;
            items.push(SelectedItem {
                slot: slot.name.clone(),
                candidate,
                native_type: u32::try_from(native.item_type)
                    .map_err(|_| invalid("invalid selected native furniture type"))?,
                handle: AnalysisHandle {
                    entity_id,
                    generation: entity.generation,
                    revision: entity.revision,
                },
                distance,
            });
        }
        work.checkpoint()?;
        let source = Source {
            endpoint,
            generation: observed.jobs.bridge_generation,
            df_version: observed.jobs.df_version.clone(),
            dfhack_version: observed.jobs.dfhack_version.clone(),
            anchor: snapshot.anchor(),
            source_digest,
            capture_digest: Digest32::of_bytes(&capture),
            capture_bytes: capture.len() as u32,
            next_job_id: observed.jobs.next_job_id,
            next_building_id: observed.next_building_id,
            next_item_id: observed.next_item_id,
        };
        let handoff = Self::assemble(request.clone(), source, items)?;
        require(
            handoff.plan() == plan,
            "fixed furniture handoff changed the exact selected plan",
        )?;
        work.charge(1)?;
        work.checkpoint()?;
        Ok(handoff)
    }
}
