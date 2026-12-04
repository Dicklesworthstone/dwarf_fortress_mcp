//! Explicit operator acceptance of a small development source contract.
//! This is not compatibility-registry admission and cannot be configured by MCP.
use super::{denied, invalid};
use dfmcp_adapter::live_operations::LiveOperationsObservation;
use dfmcp_adapter::live_projection::LiveWorldProjection;
use dfmcp_adapter::semantic_work_orders::goal_projection::{
    ORDER_COUNTER_SOURCE, ORDER_STATUS_SOURCE,
};
use dfmcp_adapter::semantic_work_orders::{
    AVAILABLE_FURNITURE_DERIVATION, InventoryBaselineProjection, InventoryQuantityPolicy,
    ObservedInventoryGoal, RetainedOrderObjective, WorkOrderGoalProjection,
};
use dfmcp_adapter::work_orders::rpc::WorkOrderManifest;
use dfmcp_adapter::{BridgeManifest, LiveObservationCapsule};
use dfmcp_core::{Capability, FortressId, OperationContext, Result, RiskTier, StepId};
use dfmcp_intent::PreparedPlan;
use dfmcp_world::{EntityKind, EvidenceCoverage, EvidencePolicy, EvidenceSource};
use serde::Deserialize;
use serde_json::{Value, json};

pub const ACCEPTANCE_KIND: &str = "operator-development-source-acceptance/1";

/// Exact operator pins are a development trust decision, not a claim that the
/// checked-in compatibility registry supports this tuple. Incarnations belong
/// to four different plugin namespaces and are never compared to one another.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceAcceptance {
    pub kind: String,
    pub world_folder: String,
    pub site_id: u32,
    pub df_version: String,
    pub dfhack_version: String,
    pub citizen_bridge_version: String,
    pub citizen_generation: u64,
    pub work_order_generation: u64,
    pub progress_generation: u64,
    pub operations_generation: u64,
}
impl SourceAcceptance {
    /// A separately authorized presentation policy. It is deliberately not part
    /// of the original-goal policy fingerprint or its durable proof history.
    pub fn items(
        &self,
        projection: &WorkOrderGoalProjection,
        context: &OperationContext,
    ) -> Result<Value> {
        self.goal(projection, context)?;
        let operations = projection.operations();
        let digest = operations.source_digest()?;
        let mut policy = EvidencePolicy::at(projection.anchor());
        policy.paused = true;
        policy
            .entity_kinds
            .insert(EntityKind::Item, EvidenceCoverage::Complete);
        let available = projection.observed_sources();
        for field in [
            "item.id",
            "item.getType",
            "item.type_key",
            "item.getSubtype",
            "item.getMaterial",
            "item.getMaterialIndex",
            "item.getStackSize",
        ] {
            let source = EvidenceSource::Observed {
                field: format!("operations/1.3.{field}"),
                source_digest: digest,
            };
            if !operations.items.is_empty() && !available.contains(&source) {
                return Err(denied("item presentation source field is unavailable"));
            }
            if available.contains(&source) {
                policy.sources.insert(source);
            }
        }
        projection.evidence(policy)?;
        let matches: Vec<_> = operations
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item.type_key.as_str(),
                    "BED" | "DOOR" | "TABLE" | "CHAIR" | "THRONE"
                )
            })
            .collect();
        let entries: Vec<_> = matches.iter().take(16).map(|item| json!({
            "native_item_id":item.native_id, "item_type":item.item_type, "type_key":item.type_key,
            "subtype":item.subtype, "material_type":item.material_type,
            "material_index":item.material_index, "stack_size":item.stack_size
        })).collect();
        Ok(
            json!({"coverage":"complete", "coverage_domain":"operations_item_roster",
            "freshness":"as_of_anchor", "anchor":super::anchor_json(projection.anchor()),
            "source_protocol":"operations/1.3", "source_digest":digest.to_hex(),
            "source_generation":operations.jobs.bridge_generation,
            "world_folder":operations.jobs.world_folder, "site_id":operations.jobs.site_id,
            "df_version":operations.jobs.df_version, "dfhack_version":operations.jobs.dfhack_version,
            "total_items":operations.items.len(), "matching_items":matches.len(),
            "returned":entries.len(), "omitted":matches.len().saturating_sub(entries.len()),
            "items":entries, "eligibility":"not_assessed", "material_classification":"unknown",
            "production_attribution":"unknown"}),
        )
    }
    pub fn validate(&self) -> Result<()> {
        if self.kind != ACCEPTANCE_KIND
            || self.world_folder.is_empty()
            || self.world_folder.len() > 512
            || self.world_folder.chars().any(char::is_control)
            || self.site_id > i32::MAX as u32
            || [
                &self.df_version,
                &self.dfhack_version,
                &self.citizen_bridge_version,
            ]
            .iter()
            .any(|s| s.is_empty() || s.len() > 64 || s.chars().any(char::is_control))
            || [
                self.citizen_generation,
                self.work_order_generation,
                self.progress_generation,
                self.operations_generation,
            ]
            .iter()
            .any(|g| *g == 0 || *g == u64::MAX)
        {
            return Err(invalid(
                "invalid exact operator development source acceptance",
            ));
        }
        Ok(())
    }
    pub fn fortress(&self) -> FortressId {
        dfmcp_adapter::workforce_control::fortress_id(&self.world_folder, self.site_id)
    }
    fn context(&self, context: &OperationContext) -> Result<()> {
        self.validate()?;
        if context.anchor.fortress_id != self.fortress() {
            return Err(denied(
                "development source acceptance belongs to another fortress",
            ));
        }
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        context.authorize(Capability::Observe, RiskTier::ReadOnly, &[], None)
    }
    pub fn citizen_manifest(&self, manifest: &BridgeManifest) -> Result<()> {
        manifest.validate()?;
        if manifest.bridge_generation != self.citizen_generation
            || manifest.bridge_version != self.citizen_bridge_version
            || manifest.df_version != self.df_version
            || manifest.dfhack_version != self.dfhack_version
            || !manifest.world_loaded
            || !manifest.fortress_mode
        {
            return Err(denied(
                "citizen source differs from operator development pins",
            ));
        }
        Ok(())
    }
    pub fn native_manifest(&self, manifest: &WorkOrderManifest) -> Result<()> {
        if manifest.generation != self.work_order_generation
            || manifest.df_version != self.df_version
            || manifest.dfhack_version != self.dfhack_version
        {
            return Err(denied(
                "work-order source differs from operator development pins",
            ));
        }
        Ok(())
    }
    pub fn citizens(
        &self,
        capsule: &LiveObservationCapsule,
        projection: &LiveWorldProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        self.context(context)?;
        capsule.validate()?;
        projection.validate_against(capsule)?;
        self.citizen_manifest(&capsule.bridge)?;
        if capsule.world_folder != self.world_folder
            || capsule.site_id != self.site_id as i32
            || !capsule.paused
            || projection.snapshot.anchor() != context.anchor
            || projection.snapshot.fortress_id != self.fortress()
        {
            return Err(denied(
                "canonical citizen observation differs from exact operator source scope",
            ));
        }
        let mut policy = EvidencePolicy::at(projection.snapshot.anchor());
        policy.paused = true;
        // Positive identity only. No global absence, labor, item, terrain or
        // arbitrary observed field is accepted by this development policy.
        policy
            .entity_kinds
            .insert(EntityKind::Unit, EvidenceCoverage::Observed);
        policy.sources.insert(EvidenceSource::Observed {
            field: "dfmcp_bridge.ReadObservation.citizen.unit_id".into(),
            source_digest: capsule.content_digest,
        });
        Ok(policy)
    }
    /// Independent source qualification for the complete pre-insertion census.
    /// The citizen anchor selects this original plan; the operations incarnation
    /// and native digest retain their own source identity.
    pub(crate) fn baseline(
        &self,
        projection: &InventoryBaselineProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        self.planning_operations(projection.operations(), context)?;
        let operations = projection.operations();
        if projection.original_anchor() != context.anchor {
            return Err(denied(
                "inventory baseline differs from exact original source pins or paused tick",
            ));
        }
        let mut policy = EvidencePolicy::at(projection.snapshot().anchor());
        policy.paused = true;
        policy
            .entity_kinds
            .insert(EntityKind::Item, EvidenceCoverage::Complete);
        let available = projection.observed_sources();
        for field in [
            "operations/1.3.item.type_key",
            "operations/1.3.item.getStackSize",
        ] {
            let source = EvidenceSource::Observed {
                field: field.into(),
                source_digest: projection.source_digest(),
            };
            if !operations.items.is_empty() && !available.contains(&source) {
                return Err(denied("inventory baseline source field is unavailable"));
            }
            if available.contains(&source) {
                policy.sources.insert(source);
            }
        }
        if projection.quantity_policy() == InventoryQuantityPolicy::AvailableFurniture {
            // The issuer has independently checked the complete native capture,
            // paused tick, lineage, software and current authority. Grant only
            // the fixed supply derivation over that exact complete source.
            let source = EvidenceSource::CertifiedDerived {
                derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
                source_digest: projection.source_digest(),
            };
            if !projection.certified_sources().contains(&source) {
                return Err(denied(
                    "available inventory baseline derivation is unavailable",
                ));
            }
            policy.sources.insert(source);
        }
        projection.evidence(policy.clone())?;
        Ok(policy)
    }

    /// Qualify a read-only pre-plan operations capture independently of an
    /// original plan, Created receipt, or mutation grant. This permits bounded
    /// inspection, not a new source policy for mutation predicates.
    pub(crate) fn planning_operations(
        &self,
        operations: &LiveOperationsObservation,
        context: &OperationContext,
    ) -> Result<()> {
        self.context(context)?;
        operations.validate()?;
        if operations.jobs.world_folder != self.world_folder
            || operations.jobs.site_id != self.site_id as i32
            || operations.jobs.df_version != self.df_version
            || operations.jobs.dfhack_version != self.dfhack_version
            || operations.jobs.bridge_generation != self.operations_generation
            || operations.jobs.tick() != context.anchor.tick
            || !operations.jobs.paused
        {
            return Err(denied(
                "planning operations differ from exact source pins or paused citizen tick",
            ));
        }
        Ok(())
    }
    pub fn goal(
        &self,
        projection: &WorkOrderGoalProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        self.context(context)?;
        let operations = projection.operations();
        operations.validate()?;
        let progress = projection.progress_capture();
        let before = projection.progress_before_capture();
        let manifest = projection.progress_manifest();
        let queue = projection.queue_capture();
        if context.anchor.fortress_id != projection.anchor().fortress_id
            || context.anchor.cursor.epoch != projection.anchor().cursor.epoch
            || context.anchor.tick < projection.anchor().tick
            || operations.jobs.world_folder != self.world_folder
            || operations.jobs.site_id != self.site_id as i32
            || operations.jobs.df_version != self.df_version
            || operations.jobs.dfhack_version != self.dfhack_version
            || operations.jobs.bridge_generation != self.operations_generation
            || manifest.generation != self.progress_generation
            || manifest.df_version != self.df_version
            || manifest.dfhack_version != self.dfhack_version
            || before.generation() != self.progress_generation
            || progress.generation() != self.progress_generation
            || queue.generation() != self.work_order_generation
            || queue.world_folder() != self.world_folder
            || queue.site_id() != self.site_id
            || !operations.jobs.paused
            || !progress.paused()
            || !before.paused()
            || !queue.paused()
        {
            return Err(denied(
                "original-goal sources differ from exact operator development pins",
            ));
        }
        let mut policy = EvidencePolicy::at(projection.anchor());
        policy.paused = true;
        policy
            .entity_kinds
            .insert(EntityKind::Fortress, EvidenceCoverage::Observed);
        policy
            .entity_kinds
            .insert(EntityKind::Job, EvidenceCoverage::Complete);
        policy
            .entity_kinds
            .insert(EntityKind::WorkOrder, EvidenceCoverage::Observed);
        policy.sources.insert(EvidenceSource::Observed {
            field: "operations/1.3.job_count".into(),
            source_digest: operations.source_digest()?,
        });
        // The closed projection links this row only to an exact Created receipt.
        // These source names are fixed here; the projection cannot nominate any
        // additional trusted field or claim a complete WorkOrder domain.
        if projection.receipt_linked() {
            for field in [ORDER_COUNTER_SOURCE, ORDER_STATUS_SOURCE] {
                policy.sources.insert(EvidenceSource::Observed {
                    field: field.into(),
                    source_digest: progress.witness(),
                });
            }
        }
        projection.evidence(policy.clone())?;
        Ok(policy)
    }

    /// Select additional proof authority only from the retained original
    /// objective. Legacy order goals preserve their exact policy fingerprint.
    /// Live polling and durable replay must call this same selector.
    pub fn goal_for(
        &self,
        original: &PreparedPlan,
        projection: &WorkOrderGoalProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        let inventory = ObservedInventoryGoal::from_plan(original);
        if inventory
            .as_ref()
            .is_some_and(|objective| objective.quantity_policy() != projection.quantity_policy())
        {
            return Err(denied(
                "original inventory count policy differs from its projection",
            ));
        }
        if let Some(ObservedInventoryGoal::Increase(objective)) = &inventory {
            objective.validate_operations(projection.operations())?;
        }
        self.goal_with_inventory(inventory.is_some(), projection, context)
    }

    /// Qualify only the exact selected original objective. Default retained
    /// order goals keep the existing counter/status policy; only an explicit
    /// inventory objective can add Item authority. Selection never slices or
    /// reseals the retained parent plan.
    pub(crate) fn goal_for_selected(
        &self,
        original: &PreparedPlan,
        step: StepId,
        projection: &WorkOrderGoalProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        let inventory = ObservedInventoryGoal::from_selected_plan(original, step);
        if inventory
            .as_ref()
            .is_some_and(|objective| objective.quantity_policy() != projection.quantity_policy())
        {
            return Err(denied(
                "selected inventory count policy differs from its projection",
            ));
        }
        if let Some(ObservedInventoryGoal::Increase(objective)) = &inventory {
            objective.validate_operations(projection.operations())?;
        }
        if inventory.is_none()
            && RetainedOrderObjective::from_selected_plan(original, step).is_none()
        {
            return Err(denied(
                "selected original step has no supported order-completion or inventory objective",
            ));
        }
        self.goal_with_inventory(inventory.is_some(), projection, context)
    }

    fn goal_with_inventory(
        &self,
        inventory: bool,
        projection: &WorkOrderGoalProjection,
        context: &OperationContext,
    ) -> Result<EvidencePolicy> {
        let mut policy = self.goal(projection, context)?;
        if inventory {
            let operations = projection.operations();
            let digest = operations.source_digest()?;
            let available = projection.observed_sources();
            policy
                .entity_kinds
                .insert(EntityKind::Item, EvidenceCoverage::Complete);
            for field in [
                "operations/1.3.item.type_key",
                "operations/1.3.item.getStackSize",
            ] {
                let source = EvidenceSource::Observed {
                    field: field.into(),
                    source_digest: digest,
                };
                if !operations.items.is_empty() && !available.contains(&source) {
                    return Err(denied("inventory objective source field is unavailable"));
                }
                if available.contains(&source) {
                    policy.sources.insert(source);
                }
            }
            if projection.quantity_policy() == InventoryQuantityPolicy::AvailableFurniture {
                let source = EvidenceSource::CertifiedDerived {
                    derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
                    source_digest: digest,
                };
                if !projection.certified_sources().contains(&source) {
                    return Err(denied("available inventory goal derivation is unavailable"));
                }
                policy.sources.insert(source);
            }
            projection.evidence(policy.clone())?;
        }
        Ok(policy)
    }
}
