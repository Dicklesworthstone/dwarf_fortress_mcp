//! Original access is one condition of the durable room, never a planning-only hint.
use super::*;

fn block_entrance(definition: &Definition, sample: &mut Sample) -> Result<()> {
    let entrance = definition.room().entrance().ok_or_else(corrupt)?;
    change_map(sample, |map| {
        let index = map.map.region.index(entrance).ok_or_else(corrupt)?;
        let Cell::Visible(mut tile) = map.map.cells[index] else {
            return Err(corrupt());
        };
        tile.unit_occupancy = 1;
        map.map.cells[index] = Cell::Visible(tile);
        Ok(())
    })
}

#[test]
fn finished_furniture_and_terrain_cannot_satisfy_a_blocked_original_entrance() -> Result<()> {
    for count in [2, 32] {
        let (definition, context) = access_fixture(count, true)?;
        let sample = evidence(&definition, fixtures::TICK)?;
        let first = step(&Progress::new(&definition), &definition, &sample, &context)?;
        assert_eq!(definition.policy(), ACCESS_POLICY);
        assert_eq!(first.streak, 1);
        let access = first.access.as_ref().ok_or_else(corrupt)?;
        assert!(access.established());
        assert_eq!(access.approaches.len(), count);
        assert!(
            access
                .approaches
                .windows(2)
                .all(|rows| rows[0].slot < rows[1].slot)
        );
        assert!(
            access
                .approaches
                .iter()
                .all(|row| row.position.is_some() && row.steps.is_some())
        );

        let mut blocked = evidence(&definition, fixtures::TICK + 10)?;
        block_entrance(&definition, &mut blocked)?;
        let lost = step(&first, &definition, &blocked, &context)?;
        assert!(lost.terrain.condition_met());
        assert_eq!(lost.condition_met_count(), count);
        assert_eq!(
            lost.access.as_ref().map(|value| value.status),
            Some("entrance_excluded")
        );
        assert_eq!(
            (lost.phase, lost.reason, lost.streak),
            ("active", "room_access_unestablished", 0)
        );
        assert_eq!((lost.first_tick, lost.counted_tick), (None, None));

        let resumed = step(
            &lost,
            &definition,
            &evidence(&definition, fixtures::TICK + 20)?,
            &context,
        )?;
        assert_eq!(resumed.streak, 1);
        let complete = step(
            &resumed,
            &definition,
            &evidence(&definition, fixtures::TICK + 30)?,
            &context,
        )?;
        assert_eq!(
            (complete.phase, complete.reason),
            (
                "satisfied",
                "joint_original_room_and_access_sampled_condition"
            )
        );
        assert!(complete.begin_read().is_err());
    }
    Ok(())
}

#[test]
fn legacy_room_does_not_acquire_an_unrequested_access_goal() -> Result<()> {
    let (definition, context) = access_fixture(2, false)?;
    assert_eq!(definition.policy(), POLICY);
    let target = definition.goal().records()[0]
        .plan()
        .before()
        .selection()
        .target();
    let entrance = [target[0] - 1, target[1], target[2]];
    let mut state = Progress::new(&definition);
    for tick in [fixtures::TICK, fixtures::TICK + 10] {
        let mut sample = evidence(&definition, tick)?;
        change_map(&mut sample, |map| {
            let index = map.map.region.index(entrance).ok_or_else(corrupt)?;
            let Cell::Visible(mut tile) = map.map.cells[index] else {
                return Err(corrupt());
            };
            tile.unit_occupancy = 1;
            map.map.cells[index] = Cell::Visible(tile);
            Ok(())
        })?;
        state = step(&state, &definition, &sample, &context)?;
        assert!(state.access.is_none());
    }
    assert_eq!(
        (state.phase, state.reason),
        ("satisfied", "joint_original_room_sampled_condition")
    );
    Ok(())
}

#[test]
fn every_approach_must_be_reachable_without_crossing_completed_targets() -> Result<()> {
    let (definition, context) = access_fixture(2, true)?;
    let target = definition.room().furniture().request().slots[1].target;
    let mut sample = evidence(&definition, fixtures::TICK)?;
    change_map(&mut sample, |map| {
        for (axis, delta) in [(0, -1), (0, 1), (1, -1), (1, 1)] {
            let mut position = target;
            position[axis] = position[axis]
                .checked_add_signed(delta)
                .ok_or_else(corrupt)?;
            let Some(index) = map.map.region.index(position) else {
                continue;
            };
            if let Cell::Visible(tile) = &mut map.map.cells[index] {
                tile.walkable_region = 0;
            }
        }
        Ok(())
    })?;
    let progress = step(&Progress::new(&definition), &definition, &sample, &context)?;
    assert!(progress.terrain.condition_met());
    assert_eq!(progress.condition_met_count(), 2);
    let access = progress.access.as_ref().ok_or_else(corrupt)?;
    assert_eq!(access.status, "disconnected");
    assert_eq!(access.approaches.len(), 2);
    assert_eq!(
        (access.approaches[1].position, access.approaches[1].steps),
        (None, None)
    );
    assert_eq!(
        (progress.streak, progress.reason),
        (0, "room_access_unestablished")
    );
    Ok(())
}

#[test]
fn unknown_changed_source_and_cancelled_work_cannot_prove_access() -> Result<()> {
    let (definition, context) = access_fixture(2, true)?;
    let entrance = definition.room().entrance().ok_or_else(corrupt)?;
    let sample = evidence(&definition, fixtures::TICK)?;
    let first = step(&Progress::new(&definition), &definition, &sample, &context)?;
    let mut hidden = evidence(&definition, fixtures::TICK + 10)?;
    change_map(&mut hidden, |map| {
        let index = map.map.region.index(entrance).ok_or_else(corrupt)?;
        map.map.cells[index] = Cell::Hidden;
        Ok(())
    })?;
    let lost = step(&first, &definition, &hidden, &context)?;
    assert_eq!((lost.reason, lost.streak), ("room_terrain_unknown", 0));
    assert_eq!(
        lost.access.as_ref().map(|value| value.status),
        Some("terrain_not_matched")
    );
    let mut changed = evidence(&definition, fixtures::TICK + 10)?;
    changed.before.generation += 1;
    changed.after.generation += 1;
    let invalidated = step(&first, &definition, &changed, &context)?;
    assert_eq!(
        (invalidated.phase, invalidated.reason),
        ("invalidated", "room_native_source_changed")
    );
    let mut cancelled = context.clone();
    cancelled.cancellation_requested = true;
    assert!(matches!(
        step(&first, &definition, &sample, &cancelled),
        Err(error) if error.code == ErrorCode::CancellationRequested
    ));
    let mut used = construction::MAX_WORK - 1;
    assert!(matches!(
        advance_with_counter(&first.begin_read()?, &definition, &sample, &context, &mut used),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    Ok(())
}

#[test]
fn access_search_debits_the_same_semantic_work_counter_as_furnishings() -> Result<()> {
    let (definition, context) = access_fixture(32, true)?;
    let sample = evidence(&definition, fixtures::TICK)?;
    let state = Progress::new(&definition).begin_read()?;
    let mut consumed = 0;
    let assessed = advance_with_counter(&state, &definition, &sample, &context, &mut consumed)?;
    let access_work = assessed.access.as_ref().ok_or_else(corrupt)?.work_units;
    assert!(access_work > 0 && consumed > access_work);
    let mut exact = construction::MAX_WORK - consumed;
    assert_eq!(
        advance_with_counter(&state, &definition, &sample, &context, &mut exact)?,
        assessed
    );
    assert_eq!(exact, construction::MAX_WORK);
    let mut short = construction::MAX_WORK - consumed + 1;
    assert!(matches!(
        advance_with_counter(&state, &definition, &sample, &context, &mut short),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    Ok(())
}

#[test]
fn readiness_rechecks_original_access_without_awarding_completion_credit() -> Result<()> {
    let (definition, mut context) = access_fixture(2, true)?;
    let mut observe = context.grants[0].clone();
    observe.capability = Capability::Observe;
    context.grants.push(observe);
    let sample = evidence(&definition, fixtures::TICK)?;
    let candidate = step(&Progress::new(&definition), &definition, &sample, &context)?;
    let mut blocked = evidence(&definition, fixtures::TICK + 10)?;
    block_entrance(&definition, &mut blocked)?;
    let readiness = readiness::advance(&candidate.begin_read()?, &definition, &blocked, &context)?;
    assert_eq!((readiness.observations, readiness.streak), (2, 0));
    let ready = clock::capture_readiness(
        &definition,
        candidate.source.as_ref().ok_or_else(corrupt)?,
        &candidate,
        &blocked,
        &context,
    )?;
    assert!(ready.withdraws_stability());
    assert!(
        ready
            .terrain()
            .is_some_and(TerrainAssessment::condition_met)
    );
    assert_eq!(
        ready.access().map(|value| value.status),
        Some("entrance_excluded")
    );
    assert_eq!(ready.complete_count(), 2);
    let restored = readiness::advance(
        &readiness.begin_read()?,
        &definition,
        &evidence(&definition, fixtures::TICK + 20)?,
        &context,
    )?;
    assert_eq!(restored.streak, 0);
    assert!(
        restored
            .access
            .as_ref()
            .is_some_and(RoomAccess::established)
    );
    assert!(!restored.terminal());
    Ok(())
}

#[test]
fn original_entrance_and_blocked_access_survive_durable_replay_without_substitution() -> Result<()>
{
    let (definition, context) = access_fixture(2, true)?;
    let disk = Memory::default();
    let mut monitor = opened(&definition, &context, disk.clone())?;
    let initial = monitor.recovery();
    publish(
        &mut monitor,
        &context,
        &evidence(&definition, fixtures::TICK)?,
    )?;
    let mut blocked = evidence(&definition, fixtures::TICK + 10)?;
    block_entrance(&definition, &mut blocked)?;
    monitor.begin_read(&context, &mut admit, &mut guard)?;
    monitor.publish_readiness(&context, &blocked, &mut admit, &mut guard)?;
    let acknowledged = monitor.recovery();
    let original_access = monitor.progress().access.clone();
    drop(monitor);

    let mut reopened = MonitorStore::open(disk.clone(), &context, BuildMode::Recover, None, false)?;
    reopened.verify_recovery(&context, initial)?;
    reopened.verify_recovery(&context, acknowledged)?;
    assert_eq!(
        reopened.definition().room().entrance(),
        definition.room().entrance()
    );
    assert_eq!(reopened.definition().id(), definition.id());
    assert_eq!(
        reopened.definition().goal().timing(),
        definition.goal().timing()
    );
    assert_eq!(reopened.progress().access, original_access);
    assert_eq!(
        (reopened.progress().observations, reopened.progress().streak),
        (2, 0)
    );
    assert!(!reopened.read_owned());
    let (legacy, _) = access_fixture(2, false)?;
    assert!(MonitorStore::open(disk, &context, BuildMode::Recover, Some(legacy), false).is_err());
    publish(
        &mut reopened,
        &context,
        &evidence(&definition, fixtures::TICK + 20)?,
    )?;
    assert_eq!(reopened.progress().streak, 1);
    publish(
        &mut reopened,
        &context,
        &evidence(&definition, fixtures::TICK + 30)?,
    )?;
    assert_eq!(reopened.progress().phase, "satisfied");
    Ok(())
}
