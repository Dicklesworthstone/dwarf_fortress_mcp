//! Admit every backing record before source hashing or a narrow route request.
//! The source byte allowance is independent of the host's later output reserve.

use super::{Work, exhausted, invariant};
use dfmcp_core::{EntityId, OperationContext, Result};
use dfmcp_world::{Fact, FactPresence, FactSource, Value, WorldSnapshot};
use std::collections::BTreeMap;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_RECORDS: usize = 100_000;

pub(super) struct Cost {
    pub(super) records: usize,
    pub(super) bytes: u64,
}

struct Budget<'w, 'a> {
    bytes: u64,
    maximum_bytes: u64,
    work: &'w mut Work<'a>,
}
impl Budget<'_, '_> {
    fn charge(&mut self, bytes: u64, units: u64) -> Result<()> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > self.maximum_bytes {
            return Err(exhausted(
                "furniture routes exceed the complete-source byte allowance",
            ));
        }
        self.work.charge(units)
    }

    fn value(&mut self, root: &Value) -> Result<()> {
        let mut pending = vec![(root, 0usize)];
        while let Some((value, depth)) = pending.pop() {
            if depth > 64 {
                return Err(exhausted("furniture route source value nesting exceeds 64"));
            }
            self.charge(32, 1)?;
            let children = match value {
                Value::List(values) => values.len(),
                Value::Object(values) => values.len(),
                _ => 0,
            };
            // Admit the entire next frontier before allocating it, including
            // unselected fields and compatibility presence representations.
            let frontier = pending.len().saturating_add(children) as u64;
            if self.work.used.saturating_add(frontier) > self.work.maximum
                || self.bytes.saturating_add(frontier.saturating_mul(32)) > self.maximum_bytes
            {
                return Err(exhausted(
                    "furniture route source value frontier exceeds its allowance",
                ));
            }
            match value {
                Value::Text(text) => self.charge(text.len() as u64, 0)?,
                Value::Bytes(bytes) => self.charge(bytes.len() as u64, 0)?,
                Value::List(values) => {
                    for value in values {
                        self.charge(0, 1)?;
                        pending.push((value, depth + 1));
                    }
                }
                Value::Object(values) => {
                    for (name, value) in values {
                        self.charge(name.len() as u64, 1)?;
                        pending.push((value, depth + 1));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn facts(&mut self, facts: &BTreeMap<String, Fact>) -> Result<()> {
        for (name, fact) in facts {
            self.charge(256u64.saturating_add(name.len() as u64), 1)?;
            match &fact.source {
                FactSource::DfhackField(text)
                | FactSource::Derived(text)
                | FactSource::AgentAssertion(text) => self.charge(text.len() as u64, 0)?,
                FactSource::Replay => {}
            }
            self.value(&fact.value)?;
            match &fact.presence {
                Some(FactPresence::Known(value)) => self.value(value)?,
                Some(
                    FactPresence::Unknown(text)
                    | FactPresence::Unsupported(text)
                    | FactPresence::Omitted(text)
                    | FactPresence::Redacted(text),
                ) => {
                    self.charge(text.len() as u64, 0)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn values(&mut self, values: &BTreeMap<String, Value>) -> Result<()> {
        for (name, value) in values {
            self.charge(32u64.saturating_add(name.len() as u64), 1)?;
            self.value(value)?;
        }
        Ok(())
    }
}

pub(super) fn preflight(
    snapshot: &WorldSnapshot,
    context: &OperationContext,
    work: &mut Work<'_>,
) -> Result<Cost> {
    let records = snapshot
        .graph
        .entities
        .len()
        .saturating_add(snapshot.graph.edges.len())
        .saturating_add(snapshot.graph.chunks.len())
        .saturating_add(snapshot.graph.events.len());
    if records > (context.budget.max_entities as usize).min(MAX_RECORDS) {
        return Err(exhausted(
            "furniture routes exceed the complete-source record allowance",
        ));
    }
    let mut budget = Budget {
        bytes: 0,
        maximum_bytes: context.budget.max_bytes.min(MAX_BYTES),
        work,
    };
    budget.work.checkpoint()?;
    budget.charge(256, 1)?;
    for (id, entity) in &snapshot.graph.entities {
        if *id == EntityId::NIL || *id != entity.id {
            return Err(invariant(
                "furniture route source entity identity is inconsistent",
            ));
        }
        budget.charge(
            128u64
                .saturating_add(entity.label.len() as u64)
                .saturating_add(entity.kind.as_str().len() as u64),
            1,
        )?;
        budget.facts(&entity.fields)?;
    }
    for edge in snapshot.graph.edges.values() {
        budget.charge(128u64.saturating_add(edge.kind.as_str().len() as u64), 1)?;
        budget.facts(&edge.fields)?;
    }
    for chunk in snapshot.graph.chunks.values() {
        budget.charge(
            128u64.saturating_add((chunk.terrain_runs.len() as u64).saturating_mul(16)),
            chunk.terrain_runs.len() as u64 + 1,
        )?;
        for values in chunk.sparse_overlays.values() {
            budget.charge(32, 1)?;
            budget.values(values)?;
        }
    }
    for event in snapshot.graph.events.values() {
        budget.charge(
            128u64
                .saturating_add(event.summary.len() as u64)
                .saturating_add(event.kind.as_str().len() as u64),
            1,
        )?;
        budget.values(&event.fields)?;
    }
    budget.work.checkpoint()?;
    Ok(Cost {
        records,
        bytes: budget.bytes,
    })
}
