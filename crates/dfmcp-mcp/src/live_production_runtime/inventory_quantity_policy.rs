//! Closed public count semantics for immutable native stock goals.
//! Omitted/default policy preserves the exact existing request and parent JSON.
use crate::semantic_workforce_runtime::invalid;
use dfmcp_adapter::semantic_work_orders::InventoryQuantityPolicy;
use dfmcp_core::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StockQuantityPolicy {
    #[default]
    AllObservedTypeStackUnits,
    AvailableFurniture,
}

impl StockQuantityPolicy {
    pub(crate) const fn is_default(&self) -> bool {
        matches!(self, Self::AllObservedTypeStackUnits)
    }
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::AllObservedTypeStackUnits => "all_observed_type_stack_units",
            Self::AvailableFurniture => "available_furniture",
        }
    }
    pub(crate) const fn policy(self) -> InventoryQuantityPolicy {
        match self {
            Self::AllObservedTypeStackUnits => InventoryQuantityPolicy::AllObservedTypeStackUnits,
            Self::AvailableFurniture => InventoryQuantityPolicy::AvailableFurniture,
        }
    }
    pub(crate) fn validate_recipe(self, recipe: &str) -> Result<()> {
        super::request::recipe(recipe)?;
        if self == Self::AvailableFurniture && recipe == "wooden_door" {
            return Err(invalid(
                "available_furniture stock targets support wooden_bed, wooden_chair and wooden_table",
            ));
        }
        Ok(())
    }
}

impl From<InventoryQuantityPolicy> for StockQuantityPolicy {
    fn from(value: InventoryQuantityPolicy) -> Self {
        match value {
            InventoryQuantityPolicy::AllObservedTypeStackUnits => Self::AllObservedTypeStackUnits,
            InventoryQuantityPolicy::AvailableFurniture => Self::AvailableFurniture,
        }
    }
}
