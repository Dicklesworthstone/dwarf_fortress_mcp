//! Exact selection must survive fresh qualification, durable custody and replay.
use super::*;
use crate::live_jobs::LiveJob;
use crate::live_operations::JobItemAttachment;

fn exact(request: &FurnitureRequest, ids: &[u32]) -> FurniturePlan {
    assert_eq!(request.request().slots.len(), ids.len());
    let plan = FurniturePlan::normalize(
        request
            .request()
            .slots
            .iter()
            .zip(ids)
            .map(|(slot, &id)| FurnitureStep {
                name: slot.name.clone(),
                selection: BuildSelection::new(build_kind(slot.kind), id, slot.target).unwrap(),
                after: slot.after.clone(),
            })
            .collect(),
    )
    .unwrap();
    // Exercise the same public closed plan codec used by the MCP intake.
    assert_eq!(FurniturePlan::decode(plan.canonical_bytes()).unwrap(), plan);
    plan
}

fn fixed(
    state: &LiveOperationsState,
    request: &FurnitureRequest,
    plan: &FurniturePlan,
) -> Result<Handoff> {
    Handoff::from_fixed_plan(
        state,
        &context(state),
        endpoint(),
        request,
        plan,
        furniture_supply::MAX_WORK,
    )
}

fn narrow() -> FurnitureRequest {
    let mut model = request(1).request().clone();
    model.slots[0].material = Some((419, -1));
    model.slots[0].subtype = Some(-1);
    model.slots[0].max_distance = 9;
    FurnitureRequest::new("region1".into(), 2, model).unwrap()
}

#[test]
fn fixed_selection_preserves_nonoptimal_ids_and_existing_canonical_handoff_bytes() {
    let state = published(observation(3));
    let requested = request(1);
    let selected = exact(&requested, &[42]);
    let allocated = Handoff::allocate(
        &state,
        &context(&state),
        endpoint(),
        &requested,
        furniture_supply::MAX_WORK,
    )
    .unwrap()
    .handoff
    .unwrap();
    assert_eq!(allocated.plan().steps()[0].selection.item_id(), 44);
    let handoff = fixed(&state, &requested, &selected).unwrap();
    assert_eq!(handoff.plan(), &selected);
    assert_eq!(handoff.items()[0].candidate.native_id, 42);
    assert_eq!(handoff.items()[0].distance, 9);
    assert_eq!(handoff.request(), &requested);
    assert_eq!(handoff.source(), allocated.source());
    assert_eq!(Handoff::decode(handoff.canonical_bytes()).unwrap(), handoff);
    assert!(handoff.canonical_bytes().starts_with(b"DFMFHA01"));
    assert_ne!(handoff.digest(), allocated.digest());
    let same = fixed(&state, &requested, allocated.plan()).unwrap();
    assert_eq!(same, allocated);
}

#[test]
fn correspondence_is_pure_complete_and_requires_the_effective_dependency_request() {
    let requested = request(2);
    let selected = exact(&requested, &[43, 42]);
    Handoff::validate_fixed_plan(&requested, &selected).unwrap();
    let mut variants = vec![exact(&request(1), &[42]), exact(&request(3), &[42, 43, 44])];
    for field in 0..4 {
        let mut steps = selected.steps().to_vec();
        match field {
            0 => steps[0].name = "different".into(),
            1 => {
                steps[0].selection = BuildSelection::new(BuildKind::Chair, 43, [15, 15, 2]).unwrap()
            }
            2 => steps[0].selection = BuildSelection::new(BuildKind::Bed, 43, [17, 15, 2]).unwrap(),
            _ => steps[0].after.push("s01".into()),
        }
        variants.push(FurniturePlan::normalize(steps).unwrap());
    }
    for plan in variants {
        assert_eq!(
            Handoff::validate_fixed_plan(&requested, &plan)
                .unwrap_err()
                .code,
            ErrorCode::InvalidRequest
        );
    }
    let mut excluded = requested.request().clone();
    excluded.excluded_items = vec![43];
    let excluded = FurnitureRequest::new("region1".into(), 2, excluded).unwrap();
    assert!(Handoff::validate_fixed_plan(&excluded, &selected).is_err());

    let mut effective = requested.request().clone();
    effective.slots[0].after.push("s01".into());
    let effective = FurnitureRequest::new("region1".into(), 2, effective).unwrap();
    let sequenced = exact(&effective, &[43, 42]);
    assert!(Handoff::validate_fixed_plan(&requested, &sequenced).is_err());
    Handoff::validate_fixed_plan(&effective, &sequenced).unwrap();
    let state = published(observation(2));
    let retained = fixed(&state, &effective, &sequenced).unwrap();
    assert_eq!(
        retained
            .plan()
            .ordered_steps()
            .map(|step| step.name.as_str())
            .collect::<Vec<_>>(),
        ["s01", "s00"]
    );
    let mut reordered = effective.request().clone();
    reordered.slots.reverse();
    let reordered = FurnitureRequest::new("region1".into(), 2, reordered).unwrap();
    assert_eq!(fixed(&state, &reordered, &sequenced).unwrap(), retained);
}

#[test]
fn invalid_fixed_item_never_falls_back_to_an_available_alternative() {
    let requested = narrow();
    let selected = exact(&requested, &[42]);
    for field in 0..6 {
        let mut observed = observation(2);
        match field {
            0 => {
                observed.items[0].type_key = "CHAIR".into();
                observed.items[0].item_type = 102;
            }
            1 => observed.items[0].material_type = 420,
            2 => observed.items[0].material_index = 0,
            3 => observed.items[0].subtype = 0,
            4 => observed.items[0].raw_position.z = 3,
            _ => observed.items[0].raw_position.x = 9,
        }
        let state = published(observed);
        let error = fixed(&state, &requested, &selected).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidRequest, "field {field}");
        let alternative = Handoff::allocate(
            &state,
            &context(&state),
            endpoint(),
            &requested,
            furniture_supply::MAX_WORK,
        )
        .unwrap()
        .handoff
        .unwrap();
        assert_eq!(alternative.items()[0].candidate.native_id, 43);
    }
    let state = published(observation(2));
    assert!(fixed(&state, &requested, &exact(&requested, &[99])).is_err());
    // Exact inclusive original distance is accepted, and a permitted nearer
    // current position becomes this handoff's fresh source evidence.
    fixed(&state, &requested, &selected).unwrap();
    let mut observed = observation(2);
    observed.items[0].raw_position.x = 11;
    assert_eq!(
        fixed(&published(observed), &requested, &selected)
            .unwrap()
            .items()[0]
            .distance,
        8
    );
}

#[test]
fn fixed_supply_uses_complete_containment_attachments_and_type_catalog() {
    let requested = request(1);
    let selected = exact(&requested, &[42]);
    for field in 0..8 {
        let mut observed = observation(3);
        match field {
            0 => observed.items[0].flags = 65,
            1 => observed.items[0].stack_size = 2,
            2 => observed.items[0].container_native_id = Some(43),
            3 => observed.items[2].container_native_id = Some(42),
            4 => observed.items[0].material_type = -1,
            5 => observed.items[0].raw_position.x = -1,
            6 => observed.items[2].type_key = "CHAIR".into(),
            _ => observed.items[2].item_type = 102,
        }
        assert!(
            fixed(&published(observed), &requested, &selected).is_err(),
            "field {field}"
        );
    }
    let mut observed = observation(3);
    observed.jobs.jobs.push(LiveJob {
        native_id: 5,
        job_type: 1,
        type_key: "StoreItemInStockpile".into(),
        reaction: String::new(),
        suspended: false,
        repeating: false,
        position: MapCoord::new(10, 11, 2),
        worker_native_id: None,
        holder_native_id: None,
        completion_timer: -1,
        attached_item_count: 1,
        required_item_filter_count: 0,
    });
    observed.attachments.push(JobItemAttachment {
        job_native_id: 5,
        item_native_id: 42,
        role: 0,
        filter_index: -1,
    });
    assert_eq!(observed.items[0].flags, 64);
    assert!(fixed(&published(observed), &requested, &selected).is_err());
}

#[test]
fn fixed_source_handles_and_complete_unselected_inventory_remain_bound() {
    let mut state = published(observation(2));
    let requested = request(1);
    let selected = exact(&requested, &[42]);
    let original = fixed(&state, &requested, &selected).unwrap();
    let mut changed = observation(2);
    changed.items[1].raw_position.x += 1;
    state.publish(changed).unwrap();
    let later = fixed(&state, &requested, &selected).unwrap();
    assert_eq!(original.items()[0].candidate, later.items()[0].candidate);
    assert_ne!(
        original.source().capture_digest,
        later.source().capture_digest
    );
    assert_ne!(
        original.source().source_digest,
        later.source().source_digest
    );
    assert_ne!(original.digest(), later.digest());
    let mut absent = observation(2);
    absent.jobs.year_tick += 1;
    absent.items.remove(0);
    state.publish(absent).unwrap();
    let mut returned = observation(2);
    returned.jobs.year_tick += 2;
    state.publish(returned).unwrap();
    let reused = fixed(&state, &requested, &selected).unwrap();
    assert!(reused.items()[0].handle.generation > original.items()[0].handle.generation);
    assert_eq!(reused.source().anchor, state.snapshot().unwrap().anchor());
    assert_eq!(
        reused.source().source_digest,
        state.source_digest().unwrap()
    );
    assert_eq!(Handoff::decode(reused.canonical_bytes()).unwrap(), reused);
}

#[test]
fn fixed_import_keeps_whole_source_admission_authority_and_exact_work_limits() {
    let state = published(observation(1));
    let requested = request(1);
    let selected = exact(&requested, &[42]);
    let base = context(&state);
    let mut variants = Vec::new();
    let mut value = base.clone();
    value.grants.clear();
    variants.push(value);
    let mut value = base.clone();
    value.cancellation_requested = true;
    variants.push(value);
    let mut value = base.clone();
    value.anchor.tick = GameTick(0);
    variants.push(value);
    let mut value = base.clone();
    value.budget.max_entities = 1;
    variants.push(value);
    let mut value = base.clone();
    value.budget.max_bytes = ALLOCATION_BYTE_RESERVE - 1;
    variants.push(value);
    let mut value = base.clone();
    value.grants[0].expires_at_tick = Some(GameTick(base.anchor.tick.get() - 1));
    variants.push(value);
    for value in variants {
        assert!(
            Handoff::from_fixed_plan(
                &state,
                &value,
                endpoint(),
                &requested,
                &selected,
                furniture_supply::MAX_WORK
            )
            .is_err()
        );
    }
    let mut exact_bytes = base.clone();
    exact_bytes.budget.max_bytes = ALLOCATION_BYTE_RESERVE;
    let expected = Handoff::from_fixed_plan(
        &state,
        &exact_bytes,
        endpoint(),
        &requested,
        &selected,
        furniture_supply::MAX_WORK,
    )
    .unwrap();
    let first = (1..64)
        .find(|&limit| {
            Handoff::from_fixed_plan(&state, &base, endpoint(), &requested, &selected, limit)
                .is_ok()
        })
        .unwrap();
    assert_eq!(
        Handoff::from_fixed_plan(&state, &base, endpoint(), &requested, &selected, first).unwrap(),
        expected
    );
    assert_eq!(
        Handoff::from_fixed_plan(&state, &base, endpoint(), &requested, &selected, first - 1)
            .unwrap_err()
            .code,
        ErrorCode::BudgetExceeded
    );
    for limit in [0, furniture_supply::MAX_WORK + 1] {
        assert!(
            Handoff::from_fixed_plan(&state, &base, endpoint(), &requested, &selected, limit)
                .is_err()
        );
    }
    let wide = published(observation(512));
    assert_eq!(
        Handoff::from_fixed_plan(
            &wide,
            &context(&wide),
            endpoint(),
            &requested,
            &selected,
            64
        )
        .unwrap_err()
        .code,
        ErrorCode::BudgetExceeded
    );
    let mut narrow_context = context(&wide);
    narrow_context.budget.max_entities = 2;
    assert!(
        Handoff::from_fixed_plan(
            &wide,
            &narrow_context,
            endpoint(),
            &requested,
            &selected,
            furniture_supply::MAX_WORK
        )
        .is_err()
    );
    let mut legacy = LiveOperationsState::default();
    legacy.publish(observation(1)).unwrap();
    assert!(fixed(&legacy, &requested, &selected).is_err());
    let foreign = FurnitureRequest::new("region2".into(), 2, requested.request().clone()).unwrap();
    assert!(fixed(&state, &foreign, &selected).is_err());
    for remote in [
        SocketAddr::from(([192, 0, 2, 1], 5000)),
        SocketAddr::from(([127, 0, 0, 1], 0)),
    ] {
        assert!(
            Handoff::from_fixed_plan(
                &state,
                &base,
                remote,
                &requested,
                &selected,
                furniture_supply::MAX_WORK
            )
            .is_err()
        );
    }
}

#[test]
fn every_fixed_handoff_checkpoint_can_refuse_without_partial_results() {
    let state = published(observation(512));
    let requested = request(2);
    let selected = exact(&requested, &[43, 42]);
    let context = context(&state);
    let mut calls = 0usize;
    let expected = Handoff::from_fixed_plan_with_check(
        &state,
        &context,
        endpoint(),
        &requested,
        &selected,
        furniture_supply::MAX_WORK,
        &mut || {
            calls += 1;
            Ok(())
        },
    )
    .unwrap();
    assert!(calls > 8);
    for code in [
        ErrorCode::CancellationRequested,
        ErrorCode::CapabilityDenied,
        ErrorCode::BudgetExceeded,
    ] {
        for stop in 1..=calls {
            let mut visited = 0;
            let outcome = Handoff::from_fixed_plan_with_check(
                &state,
                &context,
                endpoint(),
                &requested,
                &selected,
                furniture_supply::MAX_WORK,
                &mut || {
                    visited += 1;
                    if visited == stop {
                        Err(DfmcpError::new(code, "foreground owner refused"))
                    } else {
                        Ok(())
                    }
                },
            );
            assert_eq!(outcome.unwrap_err().code, code);
            assert_eq!(visited, stop);
        }
    }
    assert_eq!(fixed(&state, &requested, &selected).unwrap(), expected);
}

#[test]
fn all_32_fixed_slots_preserve_reversed_choices_and_complete_dependency_chain() {
    let mut model = request(32).request().clone();
    for row in 0..31 {
        model.slots[row].after.push(format!("s{:02}", row + 1));
    }
    let requested = FurnitureRequest::new("region1".into(), 2, model).unwrap();
    let ids: Vec<_> = (42..74).rev().collect();
    let selected = exact(&requested, &ids);
    let state = published(observation(32));
    let handoff = fixed(&state, &requested, &selected).unwrap();
    assert_eq!(handoff.plan(), &selected);
    assert_eq!(
        handoff
            .items()
            .iter()
            .map(|item| item.candidate.native_id)
            .collect::<Vec<_>>(),
        ids
    );
    assert_eq!(handoff.plan().ordered_steps().next().unwrap().name, "s31");
    assert_eq!(Handoff::decode(handoff.canonical_bytes()).unwrap(), handoff);
    assert!(handoff.canonical_bytes().len() <= MAX_HANDOFF_BYTES);
}

#[cfg(target_os = "linux")]
#[test]
fn fixed_handoff_private_batch_restart_and_every_placement_guard_retain_original_intent()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    use crate::build_placement::journal::private_file::open_private_build;
    use crate::furniture_batch::store::open_private_batch;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Directory(std::path::PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let path = std::env::temp_dir().join(format!(
        "dfmcp-fixed-handoff-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path)?;
    let directory = Directory(path);
    fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o700))?;
    let state = published(observation(1));
    let requested = narrow();
    let selected = exact(&requested, &[42]);
    let handoff = fixed(&state, &requested, &selected)?;
    let mut context = context(&state);
    for capability in [Capability::Observe, Capability::Construct] {
        let mut grant = context.grants[1].clone();
        grant.capability = capability;
        context.grants.push(grant);
    }
    let build_path = directory.0.join("original-build.journal");
    let batch_path = directory.0.join("batch.journal");
    let source = binding();
    let mut child = open_private_build(
        &build_path,
        &context,
        BuildMode::Control,
        Some(source.clone()),
    )?;
    let definition = BatchDefinition::from_handoff(
        handoff.clone(),
        source.clone(),
        child.inventory(&context)?.journal_id,
    )?;
    let mut parent = open_private_batch(
        &batch_path,
        &context,
        BuildMode::Control,
        Some(definition.clone()),
    )?;
    parent.verify(&context)?;
    assert!(definition.canonical_bytes().starts_with(b"DFMFBD02"));
    drop(parent);
    drop(child);
    let original_batch = fs::read(&batch_path)?;
    let original_child = fs::read(&build_path)?;
    context
        .grants
        .retain(|grant| grant.capability == Capability::Query);
    let mut parent = open_private_batch(&batch_path, &context, BuildMode::Offline, None)?;
    let mut child = open_private_build(&build_path, &context, BuildMode::Offline, Some(source))?;
    parent.verify(&context)?;
    assert_eq!(parent.definition(), &definition);
    assert_eq!(parent.definition().handoff(), Some(&handoff));
    let view = child.inventory(&context)?;
    let step = &definition.plan().steps()[0];
    let key = definition.key(step);
    definition.validate_next(&view, false, &key, step.selection, Some(&capture()))?;
    for altered in [
        changed_capture(237, 420),
        changed_capture(233, 0),
        changed_capture(216, 9),
        changed_capture(52, 89),
    ] {
        assert!(
            definition
                .validate_next(&view, false, &key, step.selection, Some(&altered))
                .is_err()
        );
    }
    assert!(parent.stop(&context).is_err());
    drop(parent);
    drop(child);
    assert_eq!(fs::read(&batch_path)?, original_batch);
    assert_eq!(fs::read(&build_path)?, original_child);
    assert_eq!(
        fs::metadata(&batch_path)?.permissions().mode() & 0o7777,
        0o600
    );
    let mut corrupt = original_batch.clone();
    corrupt.push(0);
    fs::write(&batch_path, &corrupt)?;
    assert!(open_private_batch(&batch_path, &context, BuildMode::Offline, None).is_err());
    assert_eq!(fs::read(&batch_path)?, corrupt);
    Ok(())
}
