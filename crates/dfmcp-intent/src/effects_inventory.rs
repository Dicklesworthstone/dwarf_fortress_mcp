//! Immutable inventory ownership for material-backed carpentry and furniture.
//! The default ledger chooses a new owner only at dispatch. Retained work never
//! selects another owner from a later census, including after an ABA replacement.

use super::*;

pub const INVENTORY_LEDGER_FIELD: &str = "inventory_ledger";
pub const INVENTORY_LEDGER_GENERATION_FIELD: &str = "inventory_ledger_generation";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LedgerBinding {
    pub(super) id: EntityId,
    generation: u32,
}

impl LedgerBinding {
    /// Preserve the ordinary lowest-ID selection for new work, while requiring
    /// an actual canonical identity before recording its immutable ownership.
    pub(super) fn capture(snapshot: &WorldSnapshot) -> Result<Self> {
        Self::capture_optional(snapshot)?
            .ok_or_else(|| precondition("inventory stock ledger is not established"))
    }

    fn capture_optional(snapshot: &WorldSnapshot) -> Result<Option<Self>> {
        if snapshot.graph.entities.len() > MAX_EFFECT_ADVANCE_PRODUCTION_ENTITIES {
            return Err(advance_budget_error(
                "inventory custody exceeds the bounded canonical entity domain",
            ));
        }
        let Some((id, record)) = snapshot
            .graph
            .entities
            .iter()
            .find(|(_, record)| record.kind.as_str() == STOCK_LEDGER_KIND)
        else {
            return Ok(None);
        };
        let binding = Self {
            id: *id,
            generation: record.generation,
        };
        binding.ledger(snapshot)?;
        Ok(Some(binding))
    }

    /// Both absent fields describe unbound historical state. A partial,
    /// unavailable or malformed pair is never equivalent to that absence.
    pub(super) fn read(record: &EntityRecord, tick: GameTick) -> Result<Option<Self>> {
        if !record.fields.contains_key(INVENTORY_LEDGER_FIELD)
            && !record
                .fields
                .contains_key(INVENTORY_LEDGER_GENERATION_FIELD)
        {
            return Ok(None);
        }
        let Some(Value::Entity(id)) = field_value(record, INVENTORY_LEDGER_FIELD, tick) else {
            return Err(precondition(
                "inventory custody has no qualified ledger identity",
            ));
        };
        let generation = u32::try_from(field_u64(record, INVENTORY_LEDGER_GENERATION_FIELD, tick)?)
            .ok()
            .filter(|generation| *generation != 0)
            .ok_or_else(|| precondition("inventory custody has no positive ledger generation"))?;
        if *id == EntityId::NIL {
            return Err(precondition("inventory custody cannot name a nil ledger"));
        }
        Ok(Some(Self {
            id: *id,
            generation,
        }))
    }

    pub(super) fn fields(self) -> [(String, Value); 2] {
        [
            (INVENTORY_LEDGER_FIELD.to_owned(), Value::Entity(self.id)),
            (
                INVENTORY_LEDGER_GENERATION_FIELD.to_owned(),
                Value::U64(u64::from(self.generation)),
            ),
        ]
    }

    /// A direct bounded lookup, deliberately independent of the current default
    /// ledger. A new unrelated ledger cannot steal or invalidate this custody.
    pub(super) fn ledger(self, snapshot: &WorldSnapshot) -> Result<&EntityRecord> {
        let record =
            snapshot.graph.entities.get(&self.id).ok_or_else(|| {
                precondition("original inventory stock ledger is no longer observed")
            })?;
        if self.id == EntityId::NIL
            || record.id != self.id
            || self.generation == 0
            || record.generation != self.generation
            || record.kind.as_str() != STOCK_LEDGER_KIND
        {
            return Err(precondition(
                "inventory requires its original stock-ledger identity and generation",
            ));
        }
        Ok(record)
    }
}

const FOOD_OUTPUT_BOUND: &str = "food_output_inventory_bound";

/// In ordinary laboratory worlds a food order either credits a selected stock
/// ledger or counts down without inventory. Freeze that choice at dispatch.
pub(super) fn food_output_fields(snapshot: &WorldSnapshot) -> Result<Vec<(String, Value)>> {
    let binding = LedgerBinding::capture_optional(snapshot)?;
    let mut fields = vec![(FOOD_OUTPUT_BOUND.to_owned(), Value::Bool(binding.is_some()))];
    if let Some(binding) = binding {
        fields.extend(binding.fields());
    }
    Ok(fields)
}

/// Resolve conditions and output together at timeline admission. No timeline
/// event can replace an inventory or change an original order's binding.
pub(super) fn order_inventory(
    snapshot: &WorldSnapshot,
    order: &EntityRecord,
    job: &str,
    default: Option<EntityId>,
) -> Result<Option<EntityId>> {
    let binding = LedgerBinding::read(order, snapshot.tick)?;
    if order.fields.contains_key(FOOD_OUTPUT_BOUND) {
        if provisions::recipe(job).is_none()
            || order.fields.contains_key(WORK_ORDER_PRODUCTION_MODEL_FIELD)
        {
            return Err(precondition(
                "ordinary food inventory receipt is on an incompatible work order",
            ));
        }
        return match (field_value(order, FOOD_OUTPUT_BOUND, snapshot.tick), binding) {
            (Some(Value::Bool(true)), Some(owner)) => Ok(Some(owner.ledger(snapshot)?.id)),
            (Some(Value::Bool(false)), None) => Ok(None),
            _ => Err(precondition("ordinary food order lost its original inventory accounting mode")),
        };
    }
    if let Some(owner) = binding {
        if carpentry::recipe(job).is_none() {
            return Err(precondition("inventory custody is not on a supported order"));
        }
        return Ok(Some(owner.ledger(snapshot)?.id));
    }
    // Unbound historical food orders follow their original default-ledger
    // rules. Material-backed carpentry separately blocks missing custody.
    Ok(default)
}
