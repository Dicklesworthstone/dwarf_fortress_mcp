use super::*;
use portfolio::{PortfolioConstraints, TaskCapacityGroup};
use std::collections::BTreeMap;

fn group(key: &str, capacity: u8, tasks: &[&str]) -> TaskCapacityGroup {
    TaskCapacityGroup {
        key: key.into(),
        capacity,
        tasks: tasks.iter().map(|key| (*key).into()).collect(),
    }
}

#[test]
fn declared_workshop_group_changes_the_complete_selected_set_without_effects() -> Result<()> {
    let (state, context) = setup(2, 2, false)?;
    let original = state.snapshot().expect("snapshot").clone();
    let tasks = [task("a", 3, 2, 2), task("b", 2, 1, 1), task("c", 2, 1, 1)];
    let legacy = portfolio::plan(&state, &context, [0, 0, 5], &tasks, 10_000_000)?;
    let constraints = [group("carpenters", 1, &["b", "c"])];
    let selected = portfolio::plan_with_constraints(
        &state,
        &context,
        [0, 0, 5],
        &tasks,
        &[],
        PortfolioConstraints {
            task_sites: &BTreeMap::new(),
            capacity_groups: &constraints,
        },
        10_000_000,
    )?;
    assert_eq!(legacy.selection.task_mask, 6);
    assert_eq!(selected.selection.task_mask, 1);
    assert_eq!(selected.selection.workers.allocated_units, 2);
    assert_eq!(selected.selection.materials.allocated_units, 2);
    assert_eq!(selected.capacity_groups, constraints);
    assert!(
        selected
            .selection
            .capacity_rejected
            .iter()
            .any(|r| r.task_mask == 6)
    );
    assert_eq!(state.snapshot(), Some(&original));
    Ok(())
}

#[test]
fn equivalent_capacity_membership_order_and_empty_constraints_preserve_models() -> Result<()> {
    let (state, c) = setup(3, 3, false)?;
    let tasks = [task("a", 1, 1, 1), task("b", 1, 1, 1), task("c", 1, 1, 1)];
    let sites = BTreeMap::from([("c".into(), [2, 0, 5])]);
    let constraints = [group("a", 1, &["a", "b"]), group("b", 1, &["b", "c"])];
    let run = |tasks: &[ProductionTask], groups: &[TaskCapacityGroup]| {
        portfolio::plan_with_constraints(
            &state,
            &c,
            [0, 0, 5],
            tasks,
            &[],
            PortfolioConstraints {
                task_sites: &sites,
                capacity_groups: groups,
            },
            10_000_000,
        )
    };
    let first = run(&tasks, &constraints)?;
    let mut reversed_tasks = tasks.to_vec();
    reversed_tasks.reverse();
    let mut reversed_groups = constraints.to_vec();
    reversed_groups.reverse();
    for group in &mut reversed_groups {
        group.tasks.reverse();
    }
    assert_eq!(first, run(&reversed_tasks, &reversed_groups)?);
    assert_eq!(first.selection.task_mask, 5);
    assert_eq!(
        run(&tasks, &[])?,
        portfolio::plan_at_sites(&state, &c, [0, 0, 5], &tasks, &[], &sites, 10_000_000)?
    );
    Ok(())
}

#[test]
fn malformed_capacity_groups_refuse_before_resource_selection() -> Result<()> {
    let (state, c) = setup(1, 0, false)?;
    let tasks = [task("a", 1, 1, 1), task("b", 1, 1, 1)];
    for groups in [
        vec![group("x", 1, &["unknown"])],
        vec![group("x", 1, &["A"])],
        vec![group("x", 1, &["a", "a"])],
        vec![group("x", 1, &[])],
        vec![group("x", 9, &["a"])],
        vec![group("x", 1, &["a"]); 9],
        vec![group("x", 1, &["a"]), group("x", 2, &["b"])],
        vec![group("bad/key", 1, &["a"])],
        vec![group("x", 1, &["a"; 9])],
    ] {
        assert!(
            portfolio::plan_with_constraints(
                &state,
                &c,
                [0, 0, 5],
                &tasks,
                &[],
                PortfolioConstraints {
                    task_sites: &BTreeMap::new(),
                    capacity_groups: &groups
                },
                10_000_000
            )
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn group_limits_combine_with_distinct_reserves_and_current_query_authority() -> Result<()> {
    let (state, c) = setup(2, 2, false)?;
    let tasks = [task("a", 1, 1, 1), task("b", 2, 1, 1)];
    let groups = [group("workshop", 1, &["a", "b"])];
    let mut reserve = tasks[0].materials[0].clone();
    reserve.key = "buffer".into();
    let constraints = PortfolioConstraints {
        task_sites: &BTreeMap::new(),
        capacity_groups: &groups,
    };
    let selected = portfolio::plan_with_constraints(
        &state,
        &c,
        [0, 0, 5],
        &tasks,
        &[reserve.clone()],
        constraints,
        10_000_000,
    )?;
    assert_eq!(selected.selection.task_mask, 2);
    assert_eq!(selected.selection.materials.allocated_units, 2);
    reserve.units = 3;
    let failed = portfolio::plan_with_constraints(
        &state,
        &c,
        [0, 0, 5],
        &tasks,
        &[reserve],
        constraints,
        10_000_000,
    )?;
    assert_eq!(failed.selection.task_mask, 0);
    assert!(failed.selection.materials.shortage.is_some());
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(
        matches!(portfolio::plan_with_constraints(&state, &denied, [0, 0, 5], &tasks, &[], constraints, 10_000_000),
        Err(error) if error.code == ErrorCode::CapabilityDenied)
    );
    Ok(())
}
