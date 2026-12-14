//! Original-room custody through the real native dig handler and journal path.
//! Designation receipts never establish completed terrain, furniture or access.
use super::*;
use dfmcp_adapter::room_intent::RoomIntent;

fn room_request(access: bool) -> Result<Value> {
    let mut floors = sparse()?.targets().to_vec();
    // These original floors are already outside the residual mining selection.
    // Retaining them matters when the complete room is reviewed after digging.
    floors.extend([[2, 3, 2], [11, 2, 2]]);
    let mut value = json!({"schema":"dfmcp.room-construction-request/1",
    "terrain":{"region":{"origin":[1,1,2],"size":[11,5,1]},
        "floors":floors,"walls":[[1,1,2],[1,2,2],[1,4,2]]},
    "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1",
        "site":1,"excluded_items":[71,99],"slots":[
            {"name":"bed","kind":"bed","target":[2,2,2],
                "material":[419,-1],"subtype":-1,"max_distance":7,"after":[]},
            {"name":"chair","kind":"chair","target":[3,4,2],
                "material":[0,2],"subtype":3,"max_distance":0,"after":["table"]},
            {"name":"table","kind":"table","target":[2,4,2],
                "material":[419,6],"subtype":-1,"max_distance":9,"after":["bed"]}
        ]}});
    if access {
        value["schema"] = json!("dfmcp.room-construction-request/2");
        value["entrance"] = json!([3, 2, 2]);
    }
    Ok(value)
}

fn wrapper(layout: &Layout, room: &str) -> Result<String> {
    let blueprint = std::str::from_utf8(layout.canonical_bytes()).map_err(|_| exhausted())?;
    Ok(json!({"schema":"dfmcp.room-excavation-request/1",
        "room_request":room,"blueprint":blueprint})
    .to_string())
}

fn publish(h: &mut Harness, room: &Value) -> Result<Value> {
    let input = wrapper(&h.layout, &room.to_string())?;
    h.run("fortress.plan", plan_action(None, None, None, Some(input)))
}

fn retained(h: &Harness, value: &Value, room: &RoomIntent) -> Result<()> {
    assert_eq!(h.definition()?.room(), Some(room));
    let summary = &value["result"]["blueprint"]["room"];
    assert_eq!(summary["room_intent_digest"], room.digest().to_string());
    assert_eq!(
        summary["furniture_request_digest"],
        room.furniture().digest().to_string()
    );
    assert_eq!(summary["entrance"], json!(room.entrance()));
    assert_eq!(summary["required_floors"], room.terrain().floors().len());
    assert_eq!(summary["required_walls"], room.terrain().walls().len());
    assert_eq!(
        summary["furnishings"],
        room.furniture().request().slots.len()
    );
    assert_eq!(summary["complete_original_room_intent_retained"], true);
    assert_eq!(summary["room_completion_proven"], false);
    assert_eq!(
        summary["fresh_full_room_review_required_before_furnishing"],
        true
    );
    Ok(())
}

fn positions(value: &Value) -> Result<BTreeSet<[u32; 3]>> {
    let values: Vec<[u32; 3]> = serde_json::from_value(value.clone()).map_err(|_| exhausted())?;
    Ok(values.into_iter().collect())
}

fn full_export(h: &mut Harness, input: &Value, room: &RoomIntent) -> Result<()> {
    let calls = h.game.borrow().calls.len();
    let blueprint_id = h.definition()?.id().to_string();
    let result = h.run(
        "fortress.query",
        Ok(Action::Query(Query::BlueprintLayout { blueprint_id })),
    )?;
    success(&result);
    assert_eq!(result["result"]["native_calls"], 0);
    assert_eq!(h.game.borrow().calls.len(), calls);
    let exported = &result["result"]["room_request"];
    assert_eq!(exported["schema"], input["schema"]);
    assert_eq!(exported["entrance"], input["entrance"]);
    assert_eq!(exported["furniture"], input["furniture"]);
    assert_eq!(exported["terrain"]["region"], input["terrain"]["region"]);
    assert_eq!(
        positions(&exported["terrain"]["floors"])?,
        positions(&input["terrain"]["floors"])?
    );
    assert_eq!(
        positions(&exported["terrain"]["walls"])?,
        positions(&input["terrain"]["walls"])?
    );
    assert_eq!(
        crate::room_construction_request::parse(&exported.to_string())?,
        *room
    );
    assert_eq!(
        result["result"]["room_intent_digest"],
        room.digest().to_string()
    );
    assert_eq!(result["result"]["room_completion_proven"], false);
    assert_eq!(
        result["result"]["fresh_full_room_review_required_before_furnishing"],
        true
    );
    assert_eq!(
        batch::parse(&result["result"]["definition"].to_string())?,
        h.layout
    );
    Ok(())
}

#[test]
fn room_blueprint_complete_original_survives_designation_offline_and_full_export() -> Result<()> {
    for access in [false, true] {
        let input = room_request(access)?;
        let room = crate::room_construction_request::parse(&input.to_string())?;
        let mut h = Harness::new(sparse()?, DigCheckpointPolicy::DisposableFortress)?;
        assert!(room.terrain().floors().len() > h.layout.targets().len());
        let published = publish(&mut h, &input)?;
        success(&published);
        retained(&h, &published, &room)?;
        assert_eq!(published["result"]["native_preparation_performed"], false);
        assert_eq!(h.game.borrow().count(DigStage::Prepare), 0);
        assert_eq!(h.game.borrow().count(DigStage::Commit), 0);
        full_export(&mut h, &input, &room)?;
        let id = h.definition()?.id();
        let parent_bytes = h.runtime.parent.snapshot_bytes();
        for index in 0..h.layout.regions().len() {
            let (plan, seal, prepared) = h.prepare(index)?;
            retained(&h, &prepared, &room)?;
            let committed = h.commit(&plan, seal)?;
            success(&committed);
            retained(&h, &committed, &room)?;
            assert_eq!(h.definition()?.id(), id);
            assert_eq!(h.runtime.parent.snapshot_bytes(), parent_bytes);
        }
        let complete = h.query(0, 8)?;
        success(&complete);
        retained(&h, &complete, &room)?;
        assert_eq!(complete["result"]["blueprint"]["status"], "all_designated");
        assert_eq!(
            complete["result"]["blueprint"]["excavation_completion_proven"],
            false
        );
        assert_eq!(
            h.game.borrow().targets,
            h.layout.targets().iter().copied().collect()
        );
        assert!(!h.game.borrow().targets.contains(&[2, 3, 2]));
        assert!(!h.game.borrow().targets.contains(&[1, 2, 2]));

        let native_bytes = h.runtime.native.snapshot_bytes();
        let calls = h.game.borrow().calls.len();
        let syncs = (
            *h.runtime.native.syncs.borrow(),
            *h.runtime.parent.syncs.borrow(),
        );
        h.reopen(DigMode::Offline)?;
        let recovered = h.query(0, 8)?;
        success(&recovered);
        retained(&h, &recovered, &room)?;
        full_export(&mut h, &input, &room)?;
        assert_eq!(h.game.borrow().calls.len(), calls);
        assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
        assert_eq!(h.runtime.parent.snapshot_bytes(), parent_bytes);
        assert_eq!(
            (
                *h.runtime.native.syncs.borrow(),
                *h.runtime.parent.syncs.borrow()
            ),
            syncs
        );
    }
    Ok(())
}

#[test]
fn room_blueprint_child_identity_binds_original_room_and_legacy_domain() -> Result<()> {
    let layout = sparse()?;
    let mut legacy = Harness::new(layout.clone(), DigCheckpointPolicy::DisposableFortress)?;
    success(&legacy.publish()?);
    let mut ids = BTreeSet::from([legacy.definition()?.id().to_string()]);
    let mut keys = BTreeSet::new();
    for index in 0..layout.regions().len() {
        assert!(keys.insert(legacy.definition()?.key(index)?));
    }

    let original = room_request(true)?;
    let mut entrance = original.clone();
    entrance["entrance"] = json!([4, 2, 2]);
    let mut material = original.clone();
    material["furniture"]["slots"][0]["material"] = json!([419, 3]);
    let mut exclusions = original.clone();
    exclusions["furniture"]["excluded_items"] = json!([71, 98]);
    let mut walls = original.clone();
    walls["terrain"]["walls"] = json!([[1, 1, 2], [1, 2, 2]]);
    let mut distance = original.clone();
    distance["furniture"]["slots"][0]["max_distance"] = json!(8);
    let mut dependencies = original.clone();
    dependencies["furniture"]["slots"][1]["after"] = json!(["bed"]);
    for input in [
        room_request(false)?,
        original,
        entrance,
        material,
        exclusions,
        walls,
        distance,
        dependencies,
    ] {
        let mut h = Harness::new(layout.clone(), DigCheckpointPolicy::DisposableFortress)?;
        success(&publish(&mut h, &input)?);
        assert_eq!(h.definition()?.layout(), &layout);
        assert!(ids.insert(h.definition()?.id().to_string()));
        for index in 0..layout.regions().len() {
            assert!(keys.insert(h.definition()?.key(index)?));
        }
        assert_eq!(h.game.borrow().count(DigStage::Prepare), 0);
        assert_eq!(h.game.borrow().count(DigStage::Commit), 0);
    }
    assert_eq!(ids.len(), 9);
    assert_eq!(keys.len(), 9 * layout.regions().len());
    Ok(())
}

#[test]
fn room_blueprint_rejects_removal_or_replacement_before_more_native_contact() -> Result<()> {
    let input = room_request(true)?;
    let room = crate::room_construction_request::parse(&input.to_string())?;
    let mut h = Harness::new(sparse()?, DigCheckpointPolicy::DisposableFortress)?;
    success(&publish(&mut h, &input)?);
    let id = h.definition()?.id();
    let native_bytes = h.runtime.native.snapshot_bytes();
    let parent_bytes = h.runtime.parent.snapshot_bytes();
    let calls = h.game.borrow().calls.len();
    let factories = h.game.borrow().factories;
    let removed = h.publish()?;
    assert_eq!(removed["result"]["error"]["code"], "conflict");
    retained(&h, &removed, &room)?;

    let mut without_walls = input.clone();
    without_walls["terrain"]["walls"] = json!([]);
    let mut without_other_floor = input.clone();
    without_other_floor["terrain"]["floors"]
        .as_array_mut()
        .ok_or_else(exhausted)?
        .retain(|position| *position != json!([2, 3, 2]));
    let mut other_entrance = input.clone();
    other_entrance["entrance"] = json!([4, 2, 2]);
    let mut weakened_furniture = input.clone();
    weakened_furniture["furniture"]["slots"][1]["max_distance"] = json!(99);
    for changed in [
        room_request(false)?,
        without_walls,
        without_other_floor,
        other_entrance,
        weakened_furniture,
    ] {
        let denied = publish(&mut h, &changed)?;
        assert_eq!(denied["result"]["error"]["code"], "conflict");
        retained(&h, &denied, &room)?;
        assert_eq!(h.definition()?.id(), id);
    }
    let replay = publish(&mut h, &input)?;
    success(&replay);
    retained(&h, &replay, &room)?;
    assert_eq!(replay["result"]["replayed_locally"], true);
    assert_eq!(replay["result"]["native_calls"], 0);
    assert_eq!(h.game.borrow().calls.len(), calls);
    assert_eq!(h.game.borrow().factories, factories);
    assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
    assert_eq!(h.runtime.parent.snapshot_bytes(), parent_bytes);
    Ok(())
}

#[test]
fn room_blueprint_closed_inputs_and_nonfloor_targets_refuse_before_contact() -> Result<()> {
    let layout = sparse()?;
    let input = room_request(true)?;
    let raw = input.to_string();
    let valid = wrapper(&layout, &raw)?;
    let mut cases = vec![
        valid.replacen('{', "{\"unknown\":0,", 1),
        valid.replace("dfmcp.room-excavation-request/1", "dfmcp.room-excavation-request/2"),
        valid.replace("\"schema\":\"dfmcp.room-excavation-request/1\"",
            "\"schema\":\"dfmcp.room-excavation-request/1\",\"schema\":\"dfmcp.room-excavation-request/1\""),
        json!({"schema":"dfmcp.room-excavation-request/1","room_request":input,
            "blueprint":std::str::from_utf8(layout.canonical_bytes()).map_err(|_| exhausted())?}).to_string(),
        wrapper(&layout, &raw.replace("\"kind\":\"bed\"", "\"kind\":\"bed\",\"kind\":\"chair\""))?,
        wrapper(&layout, &raw.replace("\"site\":1", "\"site\":1.0"))?,
        wrapper(&layout, &raw.replace("\"kind\":\"bed\"", "\"kind\":\"bed\",\"max_vertical_distance\":0"))?,
    ];
    let mut null_entrance = input.clone();
    null_entrance["entrance"] = Value::Null;
    let mut absent_entrance = input.clone();
    absent_entrance
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("entrance");
    let mut legacy_with_entrance = input.clone();
    legacy_with_entrance["schema"] = json!("dfmcp.room-construction-request/1");
    let mut missing_selected_floor = input.clone();
    missing_selected_floor["terrain"]["floors"]
        .as_array_mut()
        .ok_or_else(exhausted)?
        .retain(|position| *position != json!([10, 2, 2]));
    let mut selected_wall = missing_selected_floor.clone();
    selected_wall["terrain"]["walls"]
        .as_array_mut()
        .ok_or_else(exhausted)?
        .push(json!([10, 2, 2]));
    for room in [
        null_entrance,
        absent_entrance,
        legacy_with_entrance,
        missing_selected_floor,
        selected_wall,
    ] {
        cases.push(wrapper(&layout, &room.to_string())?);
    }
    for origin in [[1, 2, 2], [4, 3, 2], [20, 2, 2]] {
        let wrong = Layout::new(vec![BlueprintPart {
            origin,
            size: [1, 1, 1],
        }])?;
        cases.push(wrapper(&wrong, &raw)?);
    }
    let mut h = Harness::new(layout, DigCheckpointPolicy::DisposableFortress)?;
    let native_bytes = h.runtime.native.snapshot_bytes();
    for case in cases {
        let refused = h.run("fortress.plan", plan_action(None, None, None, Some(case)))?;
        assert_eq!(refused["result"]["ok"], false, "{refused}");
        assert_eq!(h.game.borrow().factories, 0);
        assert!(h.game.borrow().calls.is_empty());
        assert!(h.runtime.parent.snapshot_bytes().is_empty());
        assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
    }
    Ok(())
}

#[test]
fn room_blueprint_reserves_complete_export_before_native_contact() -> Result<()> {
    let layout = Layout::new(vec![BlueprintPart {
        origin: [2, 2, 2],
        size: [32, 16, 1],
    }])?;
    let names: Vec<_> = (0..32)
        .map(|i| format!("s{i:02}{}", "x".repeat(40)))
        .collect();
    let slots: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            json!({
                "name":name,"kind":"bed","target":[2+i as u32,2,2],
                "material":[419,-1],"subtype":-1,"max_distance":99,
                "after":if i == 0 { Vec::<String>::new() } else { vec![names[i-1].clone()] }
            })
        })
        .collect();
    let input = json!({"schema":"dfmcp.room-construction-request/2","entrance":[2,3,2],
        "terrain":{"region":{"origin":[1,1,2],"size":[34,18,1]},
            "floors":layout.targets(),"walls":[[1,1,2]]},
        "furniture":{"schema":"dfmcp.furniture-request/1","world_folder":"region1","site":1,
            "slots":slots,"excluded_items":(1_000_000..1_000_800).collect::<Vec<_>>()}});
    // Both nested contracts are valid. Refusal must be for the complete public
    // export reserve, not a truncated or weakened room or malformed furniture.
    let room = crate::room_construction_request::parse(&input.to_string())?;
    layout.validate_room(&room)?;
    assert!(room.furniture().canonical_bytes().len() <= 16 * 1024);
    assert!(
        crate::room_construction_request::request(&room)?
            .to_string()
            .len()
            + layout.canonical_bytes().len()
            + 16 * 1024
            > OUTPUT_BYTES as usize
    );
    let mut h = Harness::new(layout, DigCheckpointPolicy::DisposableFortress)?;
    let native_bytes = h.runtime.native.snapshot_bytes();
    let refused = publish(&mut h, &input)?;
    assert_eq!(refused["result"]["error"]["code"], "budget_exceeded");
    assert_eq!(h.game.borrow().factories, 0);
    assert!(h.game.borrow().calls.is_empty());
    assert!(h.runtime.parent.snapshot_bytes().is_empty());
    assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
    Ok(())
}

#[test]
fn room_blueprint_offline_reopen_retains_original_without_preparation_permission() -> Result<()> {
    let input = room_request(true)?;
    let room = crate::room_construction_request::parse(&input.to_string())?;
    let mut h = Harness::new(sparse()?, DigCheckpointPolicy::DisposableFortress)?;
    success(&publish(&mut h, &input)?);
    let (plan, seal, prepared) = h.prepare(0)?;
    retained(&h, &prepared, &room)?;
    let native_bytes = h.runtime.native.snapshot_bytes();
    let parent_bytes = h.runtime.parent.snapshot_bytes();
    let calls = h.game.borrow().calls.len();
    let syncs = (
        *h.runtime.native.syncs.borrow(),
        *h.runtime.parent.syncs.borrow(),
    );
    h.reopen(DigMode::Offline)?;
    full_export(&mut h, &input, &room)?;
    assert_eq!(h.commit(&plan, seal)?["result"]["ok"], false);
    assert_eq!(
        h.run(
            "fortress.wait",
            Ok(Action::Wait(plan.key().into(), plan.digest()))
        )?["result"]["ok"],
        false
    );
    assert_eq!(h.game.borrow().calls.len(), calls);
    assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
    assert_eq!(h.runtime.parent.snapshot_bytes(), parent_bytes);
    assert_eq!(
        (
            *h.runtime.native.syncs.borrow(),
            *h.runtime.parent.syncs.borrow()
        ),
        syncs
    );
    h.reopen(DigMode::Control)?;
    assert_eq!(h.game.borrow().calls.len(), calls + 1);
    assert_eq!(h.commit(&plan, seal)?["result"]["ok"], false);
    assert_eq!(h.game.borrow().calls.len(), calls + 1);
    let cancelled = h.run(
        "fortress.cancel",
        Ok(Action::Cancel(plan.key().into(), plan.digest())),
    )?;
    success(&cancelled);
    retained(&h, &cancelled, &room)?;
    assert_eq!(
        cancelled["result"]["blueprint"]["status"],
        "halted_cancelled"
    );
    assert_eq!(h.game.borrow().count(DigStage::Prepare), 1);
    assert_eq!(h.game.borrow().count(DigStage::Commit), 0);
    Ok(())
}

#[test]
fn room_blueprint_lost_reply_recovers_only_original_child_and_preserves_room() -> Result<()> {
    let input = room_request(true)?;
    let room = crate::room_construction_request::parse(&input.to_string())?;
    let mut h = Harness::new(sparse()?, DigCheckpointPolicy::DisposableFortress)?;
    success(&publish(&mut h, &input)?);
    let (plan, seal, _) = h.prepare(0)?;
    h.game.borrow_mut().reply = Reply::Lost;
    let lost = h.commit(&plan, seal)?;
    assert_eq!(lost["result"]["ok"], false);
    assert_eq!(lost["result"]["effect_may_have_occurred"], true);
    retained(&h, &lost, &room)?;
    let calls = h.game.borrow().calls.len();
    h.reopen(DigMode::Recover)?;
    assert_eq!(h.game.borrow().calls.len(), calls);
    assert_eq!(h.commit(&plan, seal)?["result"]["ok"], false);
    assert_eq!(h.game.borrow().calls.len(), calls);
    let recovered = h.run(
        "fortress.wait",
        Ok(Action::Wait(plan.key().into(), plan.digest())),
    )?;
    success(&recovered);
    retained(&h, &recovered, &room)?;
    assert_eq!(
        recovered["result"]["effect"]["native"]["phase"],
        "designated"
    );
    assert_eq!(recovered["result"]["blueprint"]["next"]["index"], 1);
    assert_eq!(h.game.borrow().count(DigStage::Commit), 1);
    assert_eq!(h.game.borrow().count(DigStage::Query), 1);
    full_export(&mut h, &input, &room)?;
    h.reopen(DigMode::Control)?;
    h.game.borrow_mut().reply = Reply::Designated;
    let (next, next_seal, _) = h.prepare(1)?;
    let committed = h.commit(&next, next_seal)?;
    success(&committed);
    retained(&h, &committed, &room)?;
    assert_ne!(next.key(), plan.key());
    assert_eq!(h.game.borrow().count(DigStage::Prepare), 2);
    assert_eq!(h.game.borrow().count(DigStage::Commit), 2);
    Ok(())
}

#[test]
fn room_blueprint_stop_is_durable_without_losing_original_or_native_recovery() -> Result<()> {
    let input = room_request(true)?;
    let room = crate::room_construction_request::parse(&input.to_string())?;
    let mut h = Harness::new(sparse()?, DigCheckpointPolicy::DisposableFortress)?;
    success(&publish(&mut h, &input)?);
    let (plan, seal, _) = h.prepare(0)?;
    let id = h.definition()?.id();
    let native_bytes = h.runtime.native.snapshot_bytes();
    let parent_head = h.state.blueprint.as_ref().ok_or_else(exhausted)?.head();
    let grants = h.c.grants.clone();
    h.c.grants.retain(|g| g.capability == Capability::Query);
    let stopped = h.run("fortress.cancel", Ok(Action::StopBlueprint(id)))?;
    success(&stopped);
    retained(&h, &stopped, &room)?;
    assert_eq!(stopped["result"]["native_effect_cancelled"], false);
    assert_eq!(h.runtime.native.snapshot_bytes(), native_bytes);
    assert_ne!(
        h.state.blueprint.as_ref().ok_or_else(exhausted)?.head(),
        parent_head
    );
    let recovery = stopped["result"]["blueprint"]["recovery"].clone();
    full_export(&mut h, &input, &room)?;
    h.c.grants = grants;
    assert_eq!(h.commit(&plan, seal)?["result"]["ok"], false);
    let prepared = h.run(
        "fortress.wait",
        Ok(Action::Wait(plan.key().into(), plan.digest())),
    )?;
    success(&prepared);
    retained(&h, &prepared, &room)?;
    assert_eq!(prepared["result"]["effect"]["native"]["phase"], "prepared");
    let cancelled = h.run(
        "fortress.cancel",
        Ok(Action::Cancel(plan.key().into(), plan.digest())),
    )?;
    success(&cancelled);
    retained(&h, &cancelled, &room)?;
    assert_eq!(
        cancelled["result"]["effect"]["native"]["reason"],
        "cancelled_before_dispatch"
    );
    assert_eq!(cancelled["result"]["blueprint"]["recovery"], recovery);
    let calls = h.game.borrow().calls.len();
    h.reopen(DigMode::Offline)?;
    assert!(h.state.blueprint.as_ref().ok_or_else(exhausted)?.stopped());
    full_export(&mut h, &input, &room)?;
    assert_eq!(h.game.borrow().calls.len(), calls);
    h.reopen(DigMode::Control)?;
    let calls = h.game.borrow().calls.len();
    assert_eq!(h.observe(1)?["result"]["ok"], false);
    assert_eq!(h.game.borrow().calls.len(), calls);
    assert_eq!(h.game.borrow().count(DigStage::Commit), 0);
    assert_eq!(h.game.borrow().count(DigStage::Query), 1);
    assert_eq!(h.game.borrow().count(DigStage::Cancel), 1);
    Ok(())
}
