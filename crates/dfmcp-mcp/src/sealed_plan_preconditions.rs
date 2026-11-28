//! Lossless sharing of complete literal step preconditions in one review.
//!
//! Only the declared step-precondition slots contain indices. Table values are
//! complete predicate trees, never reference graphs; all leaf data is literal.

use super::{MAX_EXPANDED_BYTES, MAX_NODES, MAX_STEPS, Shape, bounded, invalid};
use dfmcp_core::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = "dfmcp.plan-precondition-references/1";

pub(super) fn is_encoded(payload: &Value) -> bool {
    payload.get("precondition_encoding").is_some()
}

fn metadata(payload: &Value) -> Value {
    json!({
        "schema":SCHEMA, "scope":"same_response",
        "plan_digest":payload["plan_digest"], "values_pointer":"/preconditions",
        "reference":"zero_based_index_in_step_preconditions_only",
        "values":"complete_literal_predicate_trees",
        "order":"first_occurrence_in_step_order", "complete":true,
    })
}

fn steps(payload: &Value) -> Result<&[Value]> {
    let steps = payload["steps"]
        .as_array()
        .filter(|steps| steps.len() <= MAX_STEPS)
        .ok_or_else(|| invalid("precondition sharing requires complete bounded steps"))?;
    if payload["steps"].to_string().len() > MAX_EXPANDED_BYTES {
        return Err(bounded());
    }
    Ok(steps)
}

fn index(value: &Value, count: usize) -> Result<usize> {
    value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value < count)
        .ok_or_else(|| invalid("precondition index is noncanonical or outside its table"))
}

/// Validate all guards, their exact first-use order and the combined expansion
/// allowance before cloning any referenced root into its step.
pub(super) fn validate(payload: &Value) -> Result<()> {
    if payload["precondition_encoding"] != metadata(payload) {
        return Err(invalid(
            "precondition encoding metadata is incomplete or mismatched",
        ));
    }
    let table = payload["preconditions"]
        .as_array()
        .filter(|table| !table.is_empty() && table.len() <= MAX_NODES)
        .ok_or_else(|| invalid("precondition sharing requires a nonempty bounded table"))?;
    if payload["preconditions"].to_string().len() > MAX_EXPANDED_BYTES {
        return Err(bounded());
    }
    let mut work = 0usize;
    let mut distinct = BTreeSet::new();
    let mut shapes = Vec::with_capacity(table.len());
    for guard in table {
        // No table row can refer to another row or to the predicate DAG.
        // validate_node descends only Boolean predicates, never leaf values.
        let shape = super::validate_node(guard, 0, &[], 0, &mut work)?;
        if !distinct.insert(guard.to_string()) {
            return Err(invalid(
                "precondition table contains a duplicate literal root",
            ));
        }
        shapes.push(shape);
    }
    let mut total = Shape {
        nodes: 0,
        depth: 0,
        bytes: 0,
    };
    let mut next = 0usize;
    for step in steps(payload)? {
        let Some(guards) = step.get("preconditions") else {
            continue;
        };
        let guards = guards
            .as_array()
            .filter(|guards| guards.len() <= MAX_NODES)
            .ok_or_else(|| invalid("encoded step preconditions require a complete index array"))?;
        for guard in guards {
            let index = index(guard, table.len())?;
            if index > next {
                return Err(invalid(
                    "precondition table is not in canonical first-use order",
                ));
            }
            if index == next {
                next += 1;
            }
            let shape = shapes[index];
            total.nodes = total.nodes.checked_add(shape.nodes).ok_or_else(bounded)?;
            total.bytes = total.bytes.checked_add(shape.bytes).ok_or_else(bounded)?;
            total.depth = total.depth.max(shape.depth);
            if total.nodes > MAX_NODES || total.bytes > MAX_EXPANDED_BYTES {
                return Err(bounded());
            }
        }
    }
    if next != table.len() {
        return Err(invalid("precondition table contains an unreferenced root"));
    }
    super::validate_precondition_shape(payload, total)
}

/// Build separately and compare the exact inverse, including unknown fields,
/// missing optional preconditions and explicit empty lists, before publication.
pub(super) fn apply(payload: &mut Value) -> Result<bool> {
    if payload.get("precondition_encoding").is_some() || payload.get("preconditions").is_some() {
        return Err(invalid(
            "precondition sharing would replace an existing response field",
        ));
    }
    super::validate(payload)?;
    let source_steps = steps(payload)?;
    let mut table = Vec::new();
    let mut indices = BTreeMap::new();
    let mut replacements = Vec::with_capacity(source_steps.len());
    for step in source_steps {
        let Some(guards) = step.get("preconditions") else {
            replacements.push(None);
            continue;
        };
        let guards = guards.as_array().ok_or_else(|| {
            invalid("original step preconditions require a complete literal array")
        })?;
        let mut references = Vec::with_capacity(guards.len());
        for guard in guards {
            let key = guard.to_string();
            let index = match indices.get(&key) {
                Some(index) => *index,
                None => {
                    let index = table.len();
                    indices.insert(key, index);
                    table.push(guard.clone());
                    index
                }
            };
            references.push(json!(index));
        }
        replacements.push(Some(Value::Array(references)));
    }
    if table.is_empty() {
        return Ok(false);
    }
    let mut proposed = payload.clone();
    for (step, replacement) in proposed["steps"]
        .as_array_mut()
        .ok_or_else(|| invalid("precondition sharing lost its steps"))?
        .iter_mut()
        .zip(replacements)
    {
        if let Some(replacement) = replacement {
            step["preconditions"] = replacement;
        }
    }
    proposed["preconditions"] = Value::Array(table);
    proposed["precondition_encoding"] = metadata(&proposed);
    if readable(&proposed)? != *payload {
        return Err(invalid(
            "precondition sharing changed its complete readable projection",
        ));
    }
    if proposed.to_string().len() >= payload.to_string().len() {
        return Ok(false);
    }
    *payload = proposed;
    Ok(true)
}

pub(super) fn readable(payload: &Value) -> Result<Value> {
    validate(payload)?;
    let table = payload["preconditions"]
        .as_array()
        .ok_or_else(|| invalid("validated precondition table is missing"))?;
    let mut restored = payload.clone();
    for step in restored["steps"]
        .as_array_mut()
        .ok_or_else(|| invalid("validated precondition steps are missing"))?
    {
        if let Some(guards) = step.get_mut("preconditions") {
            for guard in guards
                .as_array_mut()
                .ok_or_else(|| invalid("validated precondition list is missing"))?
            {
                *guard = table[index(guard, table.len())?].clone();
            }
        }
    }
    let object = restored
        .as_object_mut()
        .ok_or_else(|| invalid("validated precondition response is missing"))?;
    object.remove("precondition_encoding");
    object.remove("preconditions");
    Ok(restored)
}
