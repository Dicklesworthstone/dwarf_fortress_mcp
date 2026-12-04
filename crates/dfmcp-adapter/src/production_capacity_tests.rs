//! Independent subset/assignment oracle for declared simultaneous-task limits.
use super::*;

fn group(key: &str, capacity: u8, task_mask: u16) -> CapacityGroup {
    CapacityGroup {
        key: key.into(),
        capacity,
        task_mask,
    }
}

fn constrained(
    priorities: &[u32],
    workers: &[u32],
    items: &[u32],
    groups: &[CapacityGroup],
) -> Result<Selection> {
    let task = tasks(priorities);
    let demand = demands(&vec![1; priorities.len()]);
    let owners: Vec<_> = (0..task.len()).collect();
    select_with_capacity(
        &task,
        Model {
            supplies: &supplies(workers),
            demands: &demand,
            owners: &owners,
        },
        Model {
            supplies: &supplies(items),
            demands: &demand,
            owners: &owners,
        },
        groups,
        flow::MAX_WORK,
        Duration::from_secs(60),
    )
}

fn constrained_oracle(
    priorities: &[u32],
    workers: &[u32],
    items: &[u32],
    groups: &[CapacityGroup],
) -> u16 {
    let mut best = (0u64, 0usize, Vec::<usize>::new(), 0u16);
    for mask in 1u16..(1u16 << priorities.len()) {
        if groups
            .iter()
            .any(|group| (mask & group.task_mask).count_ones() > u32::from(group.capacity))
        {
            continue;
        }
        let indices: Vec<_> = (0..priorities.len())
            .filter(|i| mask & (1 << i) != 0)
            .collect();
        let score: u64 = indices.iter().map(|&i| u64::from(priorities[i])).sum();
        let better = score > best.0
            || (score == best.0
                && (indices.len() > best.1 || (indices.len() == best.1 && indices < best.2)));
        let required: Vec<_> = (0..priorities.len())
            .map(|i| u64::from(mask & (1 << i) != 0))
            .collect();
        if better
            && satisfiable(workers, &mut required.clone(), 0)
            && satisfiable(items, &mut required.clone(), 0)
        {
            best = (score, indices.len(), indices, mask);
        }
    }
    best.3
}

#[test]
fn capacity_constraints_compose_with_resource_shortages_and_exact_ties() -> Result<()> {
    let groups = [group("carpenters", 1, 0b011)];
    // t0 is the preferred individual task, but it has no eligible material.
    // t1 and t2 together are feasible, and no task gets partially assigned.
    let selected = constrained(&[4, 3, 2], &[7, 7], &[0b110, 0b110], &groups)?;
    assert_eq!(selected.task_mask, 0b110);
    assert_eq!(selected.priority, 5);
    assert!(!selected.capacity_rejected.is_empty());
    assert!(!selected.rejected.is_empty());
    let mut ranks: Vec<_> = selected
        .rejected
        .iter()
        .map(|r| r.rank)
        .chain(selected.capacity_rejected.iter().map(|r| r.rank))
        .collect();
    ranks.sort();
    assert_eq!(ranks, (0..ranks.len()).collect::<Vec<_>>());
    assert_eq!(
        constrained(&[1, 1, 1], &[7; 3], &[7; 3], &groups)?.task_mask,
        0b101
    );
    Ok(())
}

#[test]
fn overlapping_groups_and_zero_capacity_are_all_hard_constraints() -> Result<()> {
    let groups = [group("a", 1, 0b011), group("b", 1, 0b110)];
    let selected = constrained(&[1, 1, 1], &[7; 3], &[7; 3], &groups)?;
    assert_eq!(selected.task_mask, 0b101);
    for reason in &selected.capacity_rejected {
        let g = &groups[reason.group_index];
        assert_eq!(
            u32::from(reason.required_slots),
            (reason.task_mask & g.task_mask).count_ones()
        );
        assert!(reason.required_slots > g.capacity);
        assert!(groups[..reason.group_index].iter().all(|earlier| {
            (reason.task_mask & earlier.task_mask).count_ones() <= u32::from(earlier.capacity)
        }));
    }
    let none = constrained(&[1, 1, 1], &[7; 3], &[7; 3], &[group("closed", 0, 7)])?;
    assert_eq!(none.task_mask, 0);
    assert_eq!(none.capacity_rejected.len(), 7);
    assert!(none.workers.assignments.is_empty());
    assert!(none.materials.assignments.is_empty());
    Ok(())
}

#[test]
fn exhaustive_capacity_and_resource_models_match_independent_assignment_oracle() -> Result<()> {
    // 4 capacities x 7 membership sets x 64 worker/item graphs = 1,792 cases.
    for capacity in 0..=3 {
        for members in 1..=7 {
            let groups = [group("shared", capacity, members)];
            for workers in 0..8 {
                for items in 0..8 {
                    let worker_supply = [workers, 7];
                    let item_supply = [items, 7];
                    let selected = constrained(&[1, 2, 2], &worker_supply, &item_supply, &groups)?;
                    assert_eq!(
                        selected.task_mask,
                        constrained_oracle(&[1, 2, 2], &worker_supply, &item_supply, &groups),
                        "capacity={capacity}, members={members}, workers={workers}, items={items}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn no_capacity_groups_preserve_the_complete_legacy_selection() -> Result<()> {
    for workers in 0..8 {
        for items in 0..8 {
            assert_eq!(
                run(&[1, 2, 2], &[1; 3], &[workers, 7], &[items, 7])?,
                constrained(&[1, 2, 2], &[workers, 7], &[items, 7], &[])?
            );
        }
    }
    Ok(())
}

#[test]
fn malformed_groups_or_resource_models_cannot_hide_behind_zero_capacity() {
    for groups in [
        vec![group("empty", 0, 0)],
        vec![group("foreign", 1, 4)],
        vec![group("bad key", 1, 3)],
        vec![group("too-large", 9, 3)],
        vec![group("a", 1, 3), group("a", 2, 3)],
        vec![group("z", 1, 3), group("a", 1, 3)],
    ] {
        assert_eq!(
            constrained(&[1, 1], &[3; 2], &[3; 2], &groups),
            Err(AllocationError::InvalidInput)
        );
    }
    let task = tasks(&[1, 1]);
    let demand = demands(&[1, 1]);
    let bad = [Supply {
        id: 1,
        units: 1,
        eligible: 4,
    }];
    let valid_supplies = supplies(&[3]);
    let model = Model {
        supplies: &valid_supplies,
        demands: &demand,
        owners: &[0, 1],
    };
    assert_eq!(
        select_with_capacity(
            &task,
            model,
            Model {
                supplies: &bad,
                ..model
            },
            &[group("closed", 0, 3)],
            flow::MAX_WORK,
            Duration::from_secs(60)
        ),
        Err(AllocationError::InvalidInput)
    );
}

#[test]
fn constraints_share_work_budgets_and_do_not_erase_hard_reserves() -> Result<()> {
    let task = tasks(&[1, 1]);
    let wd = demands(&[1, 1]);
    let md = demands(&[1, 1, 2]);
    let ws = supplies(&[3; 2]);
    let ms = [Supply {
        id: 1,
        units: 1,
        eligible: 7,
    }];
    let selected = select_with_capacity(
        &task,
        Model {
            supplies: &ws,
            demands: &wd,
            owners: &[0, 1],
        },
        Model {
            supplies: &ms,
            demands: &md,
            owners: &[0, 1, RESERVE_OWNER],
        },
        &[group("closed", 0, 3)],
        flow::MAX_WORK,
        Duration::from_secs(60),
    )?;
    assert_eq!(selected.task_mask, 0);
    assert!(selected.materials.shortage.is_some());
    assert!(selected.capacity_rejected.is_empty());
    let resources = supplies(&[3; 2]);
    let model = Model {
        supplies: &resources,
        demands: &wd,
        owners: &[0, 1],
    };
    let baseline = select(&task, model, model, flow::MAX_WORK, Duration::from_secs(60))?;
    assert_eq!(
        select_with_capacity(
            &task,
            model,
            model,
            &[group("room", 2, 3)],
            baseline.work_units,
            Duration::from_secs(60)
        ),
        Err(AllocationError::BudgetExceeded)
    );
    Ok(())
}
