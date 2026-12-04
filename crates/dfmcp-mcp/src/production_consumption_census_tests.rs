//! Production predictions must use the same finite population and inventory
//! identities that the reference timeline will actually advance.

use super::super::production_consumption::ConsumptionModel;
use super::*;
use dfmcp_world::EdgeRecord;

fn reserve_request(resources: bool) -> Result<ProductionRequest> {
    let mut raw = json!({
        "template":"production",
        "quotas":[{"item":"DRINK","minimum":39}],
        "reserve_until_tick":1201,
    });
    if resources {
        raw["acquire_resources"] = json!({"assign_labor":false});
    }
    ProductionRequest::parse_current(&raw.to_string())
}

fn alias_consumer(snapshot: &mut WorldSnapshot) -> Result<()> {
    snapshot
        .graph
        .entities
        .get_mut(&EntityId::new(starter::FIRST_DWARF + 6))
        .ok_or_else(|| invalid("census fixture consumer missing"))?
        .kind = EntityKind::Other(EntityKind::Unit.as_str().to_owned());
    snapshot.refresh_hash();
    Ok(())
}

fn duplicate_ledger(snapshot: &mut WorldSnapshot, id: EntityId) -> Result<()> {
    let mut other = snapshot
        .graph
        .entities
        .get(&starter::STOCK_LEDGER)
        .ok_or_else(|| invalid("census fixture ledger missing"))?
        .clone();
    other.id = id;
    other.fields.insert(
        effects::METABOLISM_TICKS_FIELD.to_owned(),
        lab_fact(Value::U64(0)),
    );
    snapshot.graph.entities.insert(id, other);
    snapshot.refresh_hash();
    Ok(())
}

fn assert_refused<T>(result: Result<T>) -> Result<()> {
    let error = result
        .err()
        .ok_or_else(|| invalid("incomplete production census was accepted"))?;
    assert_eq!(error.code, ErrorCode::PreconditionsFailed, "{error}");
    Ok(())
}

#[test]
fn same_hash_consumer_alias_cannot_reduce_ordinary_quota_or_reserve_demand() -> Result<()> {
    let canonical = world_at(1100)?;
    let ordinary = request(json!([{"item":"DRINK","minimum":59}]))?;
    let reserve = reserve_request(false)?;
    for original in [&ordinary, &reserve] {
        let compiled = original.compile(&canonical)?;
        assert_eq!(
            compiled.analysis["consumption"]["observed_living_population"],
            7
        );
    }
    // Six consumers would lower DRINK59's target from 66 to 65, reducing the
    // order by a full batch even though the world anchor still names seven.
    let mut aliased = canonical.clone();
    alias_consumer(&mut aliased)?;
    assert_eq!(aliased.canonical_bytes(), canonical.canonical_bytes());
    assert_eq!(aliased.anchor(), canonical.anchor());
    let before = aliased.clone();
    assert_refused(ConsumptionModel::capture(&aliased))?;
    assert_refused(ordinary.compile(&aliased))?;
    assert_refused(reserve.compile(&aliased))?;
    assert_eq!(aliased, before);
    Ok(())
}

#[test]
fn duplicate_stock_ledgers_never_choose_an_incidental_inventory_or_metabolism_clock() -> Result<()>
{
    let canonical = world_at(1100)?;
    let ordinary = request(json!([{"item":"DRINK","minimum":59}]))?;
    let reserve = reserve_request(false)?;
    for identity in [EntityId::new(10), EntityId::new(95_399)] {
        let mut snapshot = canonical.clone();
        duplicate_ledger(&mut snapshot, identity)?;
        let before = snapshot.clone();
        assert_refused(ConsumptionModel::capture(&snapshot))?;
        assert_refused(ordinary.compile(&snapshot))?;
        assert_refused(reserve.compile(&snapshot))?;
        assert_refused(ordinary.semantic_goal_truth(&snapshot))?;
        assert_refused(ProductionGoalLedger::capture(&snapshot))?;
        assert_eq!(snapshot, before);
    }
    Ok(())
}

#[test]
fn nonpositive_population_and_inventory_incarnations_cannot_support_planning() -> Result<()> {
    let canonical = world_at(1100)?;
    let ordinary = request(json!([{"item":"DRINK","minimum":59}]))?;
    for id in [
        EntityId::new(starter::FIRST_DWARF + 6),
        starter::STOCK_LEDGER,
    ] {
        for nil_identity in [false, true] {
            let mut snapshot = canonical.clone();
            let mut entity = snapshot
                .graph
                .entities
                .remove(&id)
                .ok_or_else(|| invalid("census fixture entity missing"))?;
            if nil_identity {
                entity.id = EntityId::NIL;
            } else {
                entity.generation = 0;
            }
            snapshot.graph.entities.insert(entity.id, entity);
            snapshot.refresh_hash();
            let before = snapshot.clone();
            assert_refused(ConsumptionModel::capture(&snapshot))?;
            assert_refused(ordinary.compile(&snapshot))?;
            assert_refused(reserve_request(false)?.compile(&snapshot))?;
            assert_eq!(snapshot, before);
        }
    }
    Ok(())
}

#[test]
fn complete_source_census_refuses_lookup_aliases_and_other_physical_kind_aliases() -> Result<()> {
    let canonical = world_at(1100)?;
    let mut source = canonical.clone();
    let consumer = EntityId::new(starter::FIRST_DWARF + 6);
    let entity = source
        .graph
        .entities
        .remove(&consumer)
        .ok_or_else(|| invalid("census fixture consumer missing"))?;
    source.graph.entities.insert(EntityId::new(95_398), entity);
    source.refresh_hash();
    assert_refused(ConsumptionModel::capture(&source))?;

    for kind in [
        EntityKind::Building,
        EntityKind::WorkOrder,
        EntityKind::Creature,
    ] {
        let mut source = canonical.clone();
        let id = EntityId::new(95_397);
        source.graph.entities.insert(
            id,
            record(
                id,
                EntityKind::Other(kind.as_str().to_owned()),
                "aliased physical record",
                vec![],
            ),
        );
        source.refresh_hash();
        assert_refused(ConsumptionModel::capture(&source))?;
    }
    for (key, identity) in [(1, 2), (0, 0)] {
        let mut source = canonical.clone();
        source.graph.edges.insert(
            EdgeId::new(key),
            EdgeRecord {
                id: EdgeId::new(identity),
                revision: 1,
                kind: EdgeKind::MemberOf,
                from: consumer,
                to: starter::MILITIA_SQUAD,
                fields: BTreeMap::new(),
            },
        );
        source.refresh_hash();
        assert_refused(ConsumptionModel::capture(&source))?;
    }
    Ok(())
}

#[test]
fn resource_compilers_and_reserve_continuation_share_the_same_qualified_census() -> Result<()> {
    let canonical =
        scenario_snapshot("starter_fortress_resources", FortressId::new(95_396), false)?;
    let ordinary_reserve = reserve_request(false)?;
    let staged_reserve = reserve_request(true)?;
    let staged = ProductionRequest::parse_current(
        &json!({
            "template":"production", "quotas":[{"item":"BED","minimum":22}],
            "acquire_resources":{"assign_labor":false},
        })
        .to_string(),
    )?;
    assert_eq!(
        staged.compile(&canonical)?.analysis["resource_workflow"]["stage"],
        "acquire_resources"
    );
    assert!(ordinary_reserve.consumption_reserve_work_required(&canonical)?);
    assert!(staged_reserve.resource_reserve_work_required(&canonical)?);
    for mutation in 0..3 {
        let mut snapshot = canonical.clone();
        match mutation {
            0 => alias_consumer(&mut snapshot)?,
            1 => duplicate_ledger(&mut snapshot, EntityId::new(95_395))?,
            _ => {
                snapshot
                    .graph
                    .entities
                    .get_mut(&EntityId::new(starter::FIRST_DWARF + 6))
                    .ok_or_else(|| invalid("census fixture consumer missing"))?
                    .generation = 0;
                snapshot.refresh_hash();
            }
        }
        let before = snapshot.clone();
        assert_refused(staged.compile(&snapshot))?;
        assert_refused(staged_reserve.compile(&snapshot))?;
        assert_refused(ordinary_reserve.compile(&snapshot))?;
        assert_refused(ordinary_reserve.consumption_reserve_work_required(&snapshot))?;
        assert_refused(staged_reserve.resource_reserve_work_required(&snapshot))?;
        assert_eq!(snapshot, before);
    }
    Ok(())
}

#[test]
fn valid_later_generations_keep_exact_source_replay_and_known_consumer_counts() -> Result<()> {
    let mut source = world_at(1100)?;
    for id in [
        EntityId::new(starter::FIRST_DWARF + 6),
        starter::STOCK_LEDGER,
    ] {
        source
            .graph
            .entities
            .get_mut(&id)
            .ok_or_else(|| invalid("census fixture entity missing"))?
            .generation = 2;
    }
    source.refresh_hash();
    let before = source.clone();
    let model = ConsumptionModel::capture(&source)?;
    assert_eq!(model.allowance("DRINK", 101)?, 7);
    assert_eq!(model.allowance("FOOD", 101)?, 0);
    for original in [
        request(json!([{"item":"DRINK","minimum":59}]))?,
        reserve_request(false)?,
    ] {
        let canonical = original.canonical_json();
        let compiled = original.compile(&source)?;
        let recompiled = ProductionRequest::parse(&canonical)?.compile(&source)?;
        assert_eq!(compiled.actions, recompiled.actions);
        assert_eq!(compiled.analysis, recompiled.analysis);
        assert_eq!(compiled.terminal, recompiled.terminal);
        assert_eq!(
            seal(&source, &compiled, 95_394)?,
            seal(&source, &recompiled, 95_394)?
        );
        assert_eq!(original.canonical_json(), canonical);
    }
    assert_eq!(source, before);
    write(
        &mut source,
        EntityId::new(starter::FIRST_DWARF + 6),
        "alive",
        Value::Bool(false),
    )?;
    assert_eq!(
        ConsumptionModel::capture(&source)?.allowance("DRINK", 101)?,
        6
    );
    Ok(())
}

#[test]
fn instant_stock_truth_does_not_acquire_unrelated_population_requirements() -> Result<()> {
    let mut source = world_at(1100)?;
    let original = request(json!([{"item":"DRINK","minimum":40}]))?;
    source
        .graph
        .entities
        .get_mut(&EntityId::new(starter::FIRST_DWARF + 6))
        .ok_or_else(|| invalid("census fixture consumer missing"))?
        .fields
        .remove("alive");
    source.refresh_hash();
    assert_eq!(original.semantic_goal_truth(&source)?, PredicateTruth::True);
    ProductionGoalLedger::capture(&source)?;
    assert_refused(ConsumptionModel::capture(&source))?;
    Ok(())
}

#[test]
fn production_census_bounds_the_complete_source_before_scanning_it() -> Result<()> {
    let mut source = world_at(1100)?;
    source.graph.edges.clear();
    for number in 1..=65_537 {
        let id = EdgeId::new(number);
        source.graph.edges.insert(
            id,
            EdgeRecord {
                id,
                revision: 1,
                kind: EdgeKind::MemberOf,
                from: EntityId::new(starter::FIRST_DWARF),
                to: starter::MILITIA_SQUAD,
                fields: BTreeMap::new(),
            },
        );
    }
    // Deliberately do not hash this oversized source. The structural bound
    // must reject it before canonical evidence or a population scan is needed.
    let error = ConsumptionModel::capture(&source)
        .err()
        .ok_or_else(|| invalid("oversized production census was accepted"))?;
    assert_eq!(error.code, ErrorCode::BudgetExceeded);
    Ok(())
}
