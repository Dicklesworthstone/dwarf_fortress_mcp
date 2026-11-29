//! Combat must use the same current defense identities as civilian inspection.

use std::collections::BTreeMap;

use dfmcp_core::{
    DfmcpError, Digest32, EntityId, ErrorCode, FortressId, GameTick, ObservationCursor, Result,
};
use dfmcp_intent::effects;
use dfmcp_world::{
    EntityKind, EntityRecord, Fact, FactSource, Value, WorldGraph, WorldSnapshot,
    laboratory_civilian_census,
};

const FIRST: EntityId = EntityId::new(11);
const SECOND: EntityId = EntityId::new(12);
const BURROW: EntityId = EntityId::new(21);
const SQUAD: EntityId = EntityId::new(31);
const HOSTILE: EntityId = EntityId::new(99);

fn fact(value: Value) -> Fact {
    Fact::known(
        value,
        GameTick(1_000),
        FactSource::Derived("dfmcp.lab-scenario/1".to_owned()),
        Digest32::ZERO,
    )
}

fn world() -> WorldSnapshot {
    let mut graph = WorldGraph::default();
    for (id, kind) in [
        (FIRST, EntityKind::Unit),
        (SECOND, EntityKind::Unit),
        (BURROW, EntityKind::Burrow),
        (SQUAD, EntityKind::Squad),
        (HOSTILE, EntityKind::Creature),
    ] {
        let fields = if kind == EntityKind::Unit {
            BTreeMap::from([
                ("alive".to_owned(), fact(Value::Bool(true))),
                (effects::SQUAD_FIELD.to_owned(), fact(Value::Null)),
            ])
        } else if kind == EntityKind::Creature {
            BTreeMap::from([
                (effects::HOSTILE_FIELD.to_owned(), fact(Value::Bool(true))),
                (effects::HEALTH_FIELD.to_owned(), fact(Value::U64(100))),
                (effects::ARRIVES_AT_FIELD.to_owned(), fact(Value::U64(1_000))),
                (
                    effects::THREAT_STATUS_FIELD.to_owned(),
                    fact(Value::Text(effects::THREAT_APPROACHING.to_owned())),
                ),
                (effects::COMBAT_ROUNDS_FIELD.to_owned(), fact(Value::U64(0))),
            ])
        } else {
            BTreeMap::new()
        };
        graph.entities.insert(
            id,
            EntityRecord {
                id,
                generation: 1,
                revision: 1,
                label: kind.as_str().to_owned(),
                kind,
                fields,
            },
        );
    }
    WorldSnapshot::new(
        FortressId::new(7),
        GameTick(1_000),
        ObservationCursor::ORIGIN,
        false,
        graph,
    )
}

fn record(snapshot: &mut WorldSnapshot, id: EntityId) -> Result<&mut EntityRecord> {
    snapshot.graph.entities.get_mut(&id).ok_or_else(|| {
        DfmcpError::new(ErrorCode::InternalInvariantViolation, "test entity is missing")
    })
}

fn set(snapshot: &mut WorldSnapshot, id: EntityId, name: &str, value: Value) -> Result<()> {
    record(snapshot, id)?
        .fields
        .insert(name.to_owned(), fact(value));
    snapshot.refresh_hash();
    Ok(())
}

fn advance(snapshot: &mut WorldSnapshot, ticks: u64) -> Result<()> {
    snapshot.tick = GameTick(snapshot.tick.0 + ticks);
    effects::advance_effects(snapshot, ticks)?;
    snapshot.refresh_hash();
    Ok(())
}

fn assert_refused_before_combat(mut snapshot: WorldSnapshot) {
    let before = snapshot.graph.clone();
    let result = advance(&mut snapshot, 300);
    assert_eq!(
        result.err().map(|error| error.code),
        Some(ErrorCode::PreconditionsFailed),
    );
    assert_eq!(
        snapshot.graph, before,
        "refusal must precede arrival, damage and deaths",
    );
}

#[derive(Clone, Copy)]
enum InvalidReference {
    Missing,
    WrongKind,
    ZeroGeneration,
    LookupMismatch,
}

fn corrupt(snapshot: &mut WorldSnapshot, id: EntityId, case: InvalidReference) -> Result<()> {
    match case {
        InvalidReference::Missing => {
            snapshot.graph.entities.remove(&id);
        }
        InvalidReference::WrongKind => {
            record(snapshot, id)?.kind = EntityKind::Stockpile;
        }
        InvalidReference::ZeroGeneration => {
            record(snapshot, id)?.generation = 0;
        }
        InvalidReference::LookupMismatch => {
            record(snapshot, id)?.id = EntityId::new(id.get() + 1);
        }
    }
    snapshot.refresh_hash();
    Ok(())
}

#[test]
fn unresolved_squad_identity_cannot_create_a_defender() -> Result<()> {
    for case in [
        InvalidReference::Missing,
        InvalidReference::WrongKind,
        InvalidReference::ZeroGeneration,
        InvalidReference::LookupMismatch,
    ] {
        let mut snapshot = world();
        set(&mut snapshot, FIRST, effects::SQUAD_FIELD, Value::Entity(SQUAD))?;
        corrupt(&mut snapshot, SQUAD, case)?;
        assert!(match laboratory_civilian_census(&snapshot, BURROW) {
            Ok(census) => !census.complete_civilian_roster,
            Err(_) => true,
        });
        assert_refused_before_combat(snapshot);
    }
    let mut nil = world();
    set(&mut nil, FIRST, effects::SQUAD_FIELD, Value::Entity(EntityId::NIL))?;
    assert_refused_before_combat(nil);
    Ok(())
}

#[test]
fn unresolved_burrow_identity_cannot_make_a_civilian_invulnerable() -> Result<()> {
    for case in [
        InvalidReference::Missing,
        InvalidReference::WrongKind,
        InvalidReference::ZeroGeneration,
        InvalidReference::LookupMismatch,
    ] {
        let mut snapshot = world();
        set(&mut snapshot, SECOND, "burrow.21", Value::Bool(true))?;
        corrupt(&mut snapshot, BURROW, case)?;
        assert_refused_before_combat(snapshot);
    }
    Ok(())
}

#[test]
fn malformed_true_burrow_keys_cannot_supply_physical_protection() -> Result<()> {
    for field in [
        "burrow.",
        "burrow.0",
        "burrow.+21",
        "burrow.021",
        "burrow.refuge",
        "burrow.18446744073709551616",
    ] {
        let mut snapshot = world();
        set(&mut snapshot, SECOND, field, Value::Bool(true))?;
        assert_refused_before_combat(snapshot);
    }
    Ok(())
}

#[test]
fn valid_defense_generations_and_aliases_preserve_inspection_and_combat() -> Result<()> {
    let mut original = world();
    record(&mut original, SQUAD)?.generation = 7;
    record(&mut original, BURROW)?.generation = 4;
    set(&mut original, FIRST, effects::SQUAD_FIELD, Value::Entity(SQUAD))?;
    set(&mut original, SECOND, "burrow.21", Value::Bool(true))?;
    let mut aliases = original.clone();
    record(&mut aliases, SQUAD)?.kind = EntityKind::Other("squad".to_owned());
    record(&mut aliases, BURROW)?.kind = EntityKind::Other("burrow".to_owned());
    aliases.refresh_hash();
    assert_eq!(original.anchor(), aliases.anchor());
    assert_eq!(
        laboratory_civilian_census(&original, BURROW)?,
        laboratory_civilian_census(&aliases, BURROW)?,
    );
    advance(&mut original, 300)?;
    advance(&mut aliases, 300)?;
    assert_eq!(original.anchor(), aliases.anchor());
    assert_eq!(
        original.graph.entities[&HOSTILE].fields[effects::HEALTH_FIELD].known_value(),
        Some(&Value::U64(70)),
    );
    assert_eq!(
        original.graph.entities[&SECOND].fields["alive"].known_value(),
        Some(&Value::Bool(true)),
    );
    Ok(())
}

#[test]
fn verified_burrow_protection_and_combat_remain_partition_invariant() -> Result<()> {
    let mut whole = world();
    set(&mut whole, SECOND, "burrow.21", Value::Bool(true))?;
    let mut split = whole.clone();
    advance(&mut whole, 300)?;
    for ticks in [23, 77, 51, 49, 100] {
        advance(&mut split, ticks)?;
    }
    for id in [FIRST, SECOND, HOSTILE] {
        for (field, value) in &whole.graph.entities[&id].fields {
            assert_eq!(
                value.known_value(),
                split.graph.entities[&id].fields[field].known_value(),
                "{id:?} {field}",
            );
        }
    }
    assert_eq!(
        whole.graph.entities[&FIRST].fields["alive"].known_value(),
        Some(&Value::Bool(false)),
    );
    assert_eq!(
        whole.graph.entities[&SECOND].fields["alive"].known_value(),
        Some(&Value::Bool(true)),
    );
    Ok(())
}

#[test]
fn absent_squad_and_false_dangling_memberships_retain_the_civilian_default() -> Result<()> {
    let mut snapshot = world();
    record(&mut snapshot, FIRST)?.fields.remove(effects::SQUAD_FIELD);
    set(&mut snapshot, SECOND, "burrow.12345", Value::Bool(false))?;
    assert!(laboratory_civilian_census(&snapshot, BURROW)?.complete_civilian_roster);
    advance(&mut snapshot, 300)?;
    assert_eq!(
        snapshot.graph.entities[&HOSTILE].fields[effects::HEALTH_FIELD].known_value(),
        Some(&Value::U64(100)),
    );
    assert_eq!(
        snapshot.graph.entities[&SECOND].fields["alive"].known_value(),
        Some(&Value::Bool(false)),
    );
    Ok(())
}

#[test]
fn dead_units_do_not_grant_or_require_defense_memberships() -> Result<()> {
    let mut snapshot = world();
    set(&mut snapshot, FIRST, "alive", Value::Bool(false))?;
    set(
        &mut snapshot,
        FIRST,
        effects::SQUAD_FIELD,
        Value::Entity(EntityId::NIL),
    )?;
    set(&mut snapshot, FIRST, "burrow.invalid", Value::Bool(true))?;
    assert!(laboratory_civilian_census(&snapshot, BURROW)?.complete_civilian_roster);
    advance(&mut snapshot, 300)?;
    assert_eq!(
        snapshot.graph.entities[&HOSTILE].fields[effects::HEALTH_FIELD].known_value(),
        Some(&Value::U64(100)),
    );
    assert_eq!(
        snapshot.graph.entities[&SECOND].fields["alive"].known_value(),
        Some(&Value::Bool(false)),
    );
    Ok(())
}
