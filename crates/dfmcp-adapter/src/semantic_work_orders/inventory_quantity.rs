//! Closed inventory quantity policies. Availability is a host derivation over
//! a complete validated Operations capture, never a new native field or grant.
use std::collections::BTreeSet;

use dfmcp_core::{Digest32, ErrorCode, Result};
use dfmcp_intent::PreparedPlan;
use dfmcp_world::{EntityKind, EvidenceSource, Fact, FactSource, Predicate, Value, WorldGraph};

use crate::furniture_supply::FurnitureAvailability;
use crate::live_operations::{LiveOperationsObservation, item_entity_id};

use super::error;

pub const AVAILABLE_FURNITURE_QUANTITY_FIELD: &str = "available_ground_furniture_units_v1";
pub const AVAILABLE_FURNITURE_DERIVATION: &str = crate::furniture_supply::SUPPLY_POLICY;

/// Explicit original count semantics. The default retains every legacy stack
/// count and identity; availability is the allocator's conservative 0/1 policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum InventoryQuantityPolicy {
    #[default]
    AllObservedTypeStackUnits,
    AvailableFurniture,
}

impl InventoryQuantityPolicy {
    pub const fn quantity_field(self) -> &'static str {
        match self {
            Self::AllObservedTypeStackUnits => "stack_size",
            Self::AvailableFurniture => AVAILABLE_FURNITURE_QUANTITY_FIELD,
        }
    }

    pub fn from_quantity_field(field: &str) -> Option<Self> {
        match field {
            "stack_size" => Some(Self::AllObservedTypeStackUnits),
            AVAILABLE_FURNITURE_QUANTITY_FIELD => Some(Self::AvailableFurniture),
            _ => None,
        }
    }

    pub fn supports_item_type(self, item_type: &str) -> bool {
        match self {
            Self::AllObservedTypeStackUnits => {
                matches!(item_type, "BED" | "CHAIR" | "DOOR" | "TABLE")
            }
            Self::AvailableFurniture => matches!(item_type, "BED" | "CHAIR" | "TABLE"),
        }
    }

    /// Recognize one policy from the complete original terminal, including
    /// minimum requirements which needed no order. This is source selection,
    /// not validation of the complete original or a grant of current evidence.
    pub fn from_plan(plan: &PreparedPlan) -> Result<Self> {
        if plan.steps.len() > 256 {
            return Err(error(
                ErrorCode::BudgetExceeded,
                "inventory policy original is oversized",
            ));
        }
        let mut selected = None;
        let mut remaining = 8192;
        visit(&plan.terminal_condition, &mut selected, 0, &mut remaining)?;
        for step in &plan.steps {
            if step.postconditions.len() > remaining {
                return Err(error(
                    ErrorCode::BudgetExceeded,
                    "inventory policy original is oversized",
                ));
            }
            for predicate in &step.postconditions {
                visit(predicate, &mut selected, 0, &mut remaining)?;
            }
        }
        Ok(selected.unwrap_or_default())
    }
}

fn visit(
    predicate: &Predicate,
    selected: &mut Option<InventoryQuantityPolicy>,
    depth: usize,
    remaining: &mut usize,
) -> Result<()> {
    if depth > 64 || *remaining == 0 {
        return Err(error(
            ErrorCode::BudgetExceeded,
            "inventory policy predicates exceed bounds",
        ));
    }
    *remaining -= 1;
    match predicate {
        Predicate::EntityQuantity {
            kind: EntityKind::Item,
            filter_field,
            filter_value: Value::Text(item_type),
            quantity_field: Some(field),
            ..
        }
        | Predicate::EntityQuantityIncrease {
            kind: EntityKind::Item,
            filter_field,
            filter_value: Value::Text(item_type),
            quantity_field: Some(field),
            ..
        } if filter_field == "type_key" => {
            if let Some(policy) = InventoryQuantityPolicy::from_quantity_field(field) {
                if !policy.supports_item_type(item_type) {
                    if policy == InventoryQuantityPolicy::AvailableFurniture {
                        return Err(error(
                            ErrorCode::AdapterRejected,
                            "available furniture goals support BED, CHAIR and TABLE only",
                        ));
                    }
                    return Ok(());
                }
                if selected.is_some_and(|previous| previous != policy) {
                    return Err(error(
                        ErrorCode::AdapterRejected,
                        "one original cannot mix furniture quantity policies",
                    ));
                }
                *selected = Some(policy);
            }
        }
        Predicate::All(children) | Predicate::Any(children) => {
            if children.len() > *remaining {
                return Err(error(
                    ErrorCode::BudgetExceeded,
                    "inventory policy predicates exceed bounds",
                ));
            }
            for child in children {
                visit(child, selected, depth + 1, remaining)?;
            }
        }
        Predicate::Not(inner) => visit(inner, selected, depth + 1, remaining)?,
        _ => {}
    }
    Ok(())
}

/// Add one known 0/1 quantity for every Item, retaining original identities,
/// generations, revisions and all existing facts. The complete source digest
/// covers flags, holders, container links, materials and job attachments.
/// The enclosing source owner validates and bounds capture/graph before entry.
pub(super) fn project_available(
    operations: &LiveOperationsObservation,
    graph: &mut WorldGraph,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    check()?;
    let digest = operations.source_digest()?;
    let mut work = 0_u64;
    let mut charge = || {
        work += 1;
        if work.is_multiple_of(256) {
            check()?;
        }
        Ok(())
    };
    let availability = FurnitureAvailability::new(operations, &mut charge)?;
    for item in &operations.items {
        charge()?;
        let entity = graph
            .entities
            .get_mut(&item_entity_id(item.native_id))
            .ok_or_else(|| {
                error(
                    ErrorCode::InternalInvariantViolation,
                    "availability projection lost an original Item entity",
                )
            })?;
        if entity.kind != EntityKind::Item
            || entity
                .fields
                .contains_key(AVAILABLE_FURNITURE_QUANTITY_FIELD)
        {
            return Err(error(
                ErrorCode::InternalInvariantViolation,
                "availability projection has a conflicting Item derivation",
            ));
        }
        entity.fields.insert(
            AVAILABLE_FURNITURE_QUANTITY_FIELD.into(),
            Fact::known(
                Value::U64(u64::from(availability.classify(item).is_ok())),
                operations.jobs.tick(),
                FactSource::Derived(AVAILABLE_FURNITURE_DERIVATION.into()),
                digest,
            ),
        );
    }
    check()
}

pub(super) fn certified_sources(
    policy: InventoryQuantityPolicy,
    source_digest: Digest32,
) -> BTreeSet<EvidenceSource> {
    match policy {
        InventoryQuantityPolicy::AllObservedTypeStackUnits => BTreeSet::new(),
        InventoryQuantityPolicy::AvailableFurniture => {
            BTreeSet::from([EvidenceSource::CertifiedDerived {
                derivation: AVAILABLE_FURNITURE_DERIVATION.into(),
                source_digest,
            }])
        }
    }
}

#[cfg(test)]
#[path = "available_furniture_tests.rs"]
mod tests;
