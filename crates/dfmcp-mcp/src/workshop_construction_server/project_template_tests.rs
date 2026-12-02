//! Pure preflight and closed historical-descriptor cases. Activation still has
//! to pass the real Offline journal/ACK importer before any native read.
use super::*;
use dfmcp_adapter::tree_harvest::{Capture, Plan, Progress};

fn vector(name: &str) -> Result<Vec<u8>> {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../tests/native/tree_harvest/vectors.json"
    ))
    .map_err(|_| invalid("Tree vectors"))?;
    vectors[name]
        .as_str()
        .ok_or_else(|| invalid("Tree vector absent"))?
        .as_bytes()
        .chunks_exact(2)
        .map(|v| {
            u8::from_str_radix(std::str::from_utf8(v).map_err(|_| invalid("hex"))?, 16)
                .map_err(|_| invalid("hex"))
        })
        .collect()
}
fn input() -> Result<Value> {
    let cap = Capture::decode(&vector("capture")?)?;
    let d = cap.dimensions;
    Ok(
        json!({"schema":SCHEMA,"directory":"/tmp/project-workshop-template",
        "endpoint":"127.0.0.1:5001","initialize":true,"acknowledged":null,
        "world_folder":cap.source.folder(),"site_id":cap.source.site(),
        "df_version":"test-df","dfhack_version":"test-dfhack","generation":cap.generation+7,
        "map_dimensions":d,"center":[25,25,2],"scope":[0,0,0,d[0]-1,d[1]-1,d[2]-1],
        "protected":[],"authority_expires_tick":cap.tick+20000,"lease_ticks":1200,
        "checkpoint":"disposable-fortress-no-checkpoint"}),
    )
}
fn template() -> Result<ProjectWorkshopTemplate> {
    let cap = Capture::decode(&vector("capture")?)?;
    let mut config = Config::parse_project_template(&input()?.to_string(), true)?;
    config.parent_check = Some(Arc::new(|| Ok(())));
    let binding = TreeBinding {
        endpoint: "127.0.0.1:5000".parse().map_err(|_| invalid("endpoint"))?,
        source: cap.source.clone(),
        generation: cap.generation,
        dimensions: cap.dimensions,
        scope: cap.effect_scope()?,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
    };
    let expected = ExpectedTree::new(
        &config,
        Path::new("/tmp/project-tree-template"),
        &binding,
        cap.root,
        cap.tick + 12000,
    )?;
    ProjectWorkshopTemplate {
        config,
        tree: Some(expected),
    }
    .with_project_deadline(cap.tick + 12000)
}
fn historical_reference(template: &ProjectWorkshopTemplate) -> Result<TreeProjectHandoff> {
    let cap = Capture::decode(&vector("capture")?)?;
    let plan = Plan::new("tree-001", cap.clone())?;
    let mut raw = vector("progress_supply")?;
    raw[24..32].copy_from_slice(&(cap.tick + 10).to_be_bytes());
    let progress = Progress::decode(&raw, &plan)?;
    let tree = template.tree.as_ref().ok_or_else(exhausted)?;
    let b = &tree.binding;
    // These pins are deliberately only descriptor syntax. No test treats them
    // as an acknowledged native origin or calls a native source with them.
    TreeProjectHandoff::from_json(
        &json!({"schema":"dfmcp.tree-project-handoff/1","directory":tree.directory,
        "binding":{"endpoint":b.endpoint.to_string(),"world_folder":b.source.folder(),"site_id":b.source.site(),
            "df_version":b.df_version,"dfhack_version":b.dfhack_version,"generation":b.generation,
            "map_dimensions":b.dimensions,"scope":[b.scope.min.x,b.scope.min.y,b.scope.min.z,b.scope.max.x,b.scope.max.y,b.scope.max.z]},
        "root":tree.root,"acknowledged":{"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":6},
        "original_key":plan.key(),"original_plan_digest":plan.digest.to_hex(),"deadline_tick":tree.deadline,
        "origin_witness":"c".repeat(64),"historical_supply_observed_tick":progress.tick,
        "progress_hex":hex(progress.bytes()),"high_tick":progress.tick,"high_generation":progress.generation,
        "high_sequence":progress.sequence,"high_next_item_id":progress.next_item}),
    )
}

#[test]
fn deferred_tree_template_is_closed_and_cannot_open_as_standalone_material() -> Result<()> {
    let value = input()?;
    assert!(Config::parse(&value.to_string()).is_err());
    let config = Config::parse_project_template(&value.to_string(), true)?;
    assert!(config.project_tree_pending);
    assert!(config.selection.is_none() && config.tree_material.is_none());
    for (field, value) in [
        ("item_id", json!(null)),
        ("item_id", json!(1000)),
        ("tree_material_source", json!(null)),
        ("approved_tree", json!(true)),
    ] {
        let mut changed = input()?;
        changed[field] = value;
        assert!(
            Config::parse_project_template(&changed.to_string(), true).is_err(),
            "{field}"
        );
    }
    let config = Config::parse_project_template(&input()?.to_string(), true)?;
    assert!(config.require_resolved_project_material().is_err());
    Ok(())
}

#[test]
fn deferred_tree_preflight_preserves_independent_generation_and_common_fortress() -> Result<()> {
    let template = template()?;
    let expected = template.tree.as_ref().ok_or_else(exhausted)?;
    assert_ne!(
        expected.binding.generation,
        template.config.input.generation
    );
    assert_ne!(expected.binding.endpoint, template.config.endpoint);
    for changed in 0..4 {
        let mut binding = expected.binding.clone();
        match changed {
            0 => binding.source = FortressIdentity::new("other-world", binding.source.site())?,
            1 => binding.df_version = "other-df".into(),
            2 => binding.dfhack_version = "other-dfhack".into(),
            _ => binding.dimensions[2] += 1,
        }
        assert!(
            ExpectedTree::new(
                &template.config,
                &expected.directory,
                &binding,
                expected.root,
                expected.deadline
            )
            .is_err()
        );
    }
    assert!(
        ExpectedTree::new(
            &template.config,
            template.project_directory(),
            &expected.binding,
            expected.root,
            expected.deadline
        )
        .is_err()
    );
    assert!(
        template
            .clone()
            .with_project_deadline(expected.deadline + 1)
            .is_err()
    );
    Ok(())
}

#[test]
fn deferred_material_activation_keeps_policy_identity_and_requires_exact_typed_tree() -> Result<()>
{
    let template = template()?;
    assert!(template.activate_verified_policy(None).is_err());
    let handoff = historical_reference(&template)?;
    let activated = template.activate_verified_policy(Some(&handoff))?;
    assert_eq!(activated.project_identity(), template.project_identity());
    assert!(!activated.project_tree_pending);
    assert!(activated.selection.is_none());
    assert_eq!(
        activated
            .tree_material
            .as_ref()
            .ok_or_else(exhausted)?
            .directory(),
        handoff.directory()
    );
    for (field, changed) in [
        ("root", json!([14, 15, 2])),
        ("deadline_tick", json!(handoff.project_deadline_tick() + 1)),
        ("directory", json!("/tmp/another-tree-project")),
    ] {
        let mut value = handoff.to_json();
        value[field] = changed;
        let changed = TreeProjectHandoff::from_json(&value)?;
        assert!(
            template.activate_verified_policy(Some(&changed)).is_err(),
            "{field}"
        );
    }
    Ok(())
}

#[test]
fn legacy_project_material_preserves_existing_pinned_input_behavior() -> Result<()> {
    let mut value = input()?;
    value["schema"] = json!("dfmcp.workshop-mcp-development/1");
    value["item_id"] = json!(42);
    let cap = Capture::decode(&vector("capture")?)?;
    let legacy = ProjectWorkshopTemplate::parse(&value.to_string(), None, Arc::new(|| Ok(())))?
        .with_project_deadline(cap.tick + 12000)?;
    let activated = legacy.activate_verified_policy(None)?;
    assert_eq!(activated.selection.ok_or_else(exhausted)?.item_id(), 42);
    assert!(activated.tree_material.is_none());
    let harvesting = template()?;
    assert!(
        legacy
            .activate_verified_policy(Some(&historical_reference(&harvesting)?))
            .is_err()
    );
    Ok(())
}

#[test]
fn project_workshop_clock_cannot_initialize_during_existing_child_recovery() -> Result<()> {
    let cap = Capture::decode(&vector("capture")?)?;
    let mut value = input()?;
    value["schema"] = json!("dfmcp.workshop-mcp-development/1");
    value["item_id"] = json!(42);
    value["clock"] = json!({"initialize":true,"generation":12,"recovery_generation":null,
        "deadline_tick":cap.tick+12000,"recovery":null});
    ProjectWorkshopTemplate::parse(&value.to_string(), None, Arc::new(|| Ok(())))?;
    value["initialize"] = json!(false);
    value["acknowledged"] = json!({"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":0});
    assert!(
        Config::parse(&value.to_string()).is_ok(),
        "standalone independent clock semantics remain unchanged"
    );
    assert!(ProjectWorkshopTemplate::parse(&value.to_string(), None, Arc::new(|| Ok(()))).is_err());
    value["clock"]["initialize"] = json!(false);
    value["clock"]["recovery"] = json!({"journal_id":"c".repeat(64),"head":"d".repeat(64)});
    ProjectWorkshopTemplate::parse(&value.to_string(), None, Arc::new(|| Ok(())))?;
    value["initialize"] = json!(true);
    value["acknowledged"] = Value::Null;
    assert!(ProjectWorkshopTemplate::parse(&value.to_string(), None, Arc::new(|| Ok(()))).is_err());
    Ok(())
}

#[test]
fn deferred_tree_site_search_activates_only_the_exact_parent_donor_and_keeps_domain_identity()
-> Result<()> {
    for schema in [
        site_search::PROJECT_TREE_SCHEMA,
        site_search::PROJECT_TREE_PAIR_SCHEMA,
    ] {
        let mut value = input()?;
        value["schema"] = json!(schema);
        value["center_extent"] = json!([2, 2, 1]);
        assert!(Config::parse(&value.to_string()).is_err());
        let mut template = template()?;
        let mut config = Config::parse_project_template(&value.to_string(), true)?;
        config.parent_check = Some(Arc::new(|| Ok(())));
        let deadline = template.tree.as_ref().ok_or_else(exhausted)?.deadline;
        template.config = config.with_project_deadline(deadline)?;
        let handoff = historical_reference(&template)?;
        let activated = template.activate_verified_policy(Some(&handoff))?;
        assert_eq!(activated.project_identity(), template.project_identity());
        assert!(activated.tree_material.is_some() && !activated.project_tree_pending);
        assert_eq!(
            activated
                .site_search
                .as_ref()
                .ok_or_else(exhausted)?
                .extent(),
            [2, 2, 1]
        );
        assert!(activated.selection_allowed(WorkshopSelection::new(42, [26, 26, 2])?));
        assert!(!activated.selection_allowed(WorkshopSelection::new(42, [27, 26, 2])?));
        assert!(template.activate_verified_policy(None).is_err());
        let mut other = value.clone();
        other["center_extent"] = json!([3, 2, 1]);
        assert_ne!(
            Config::parse_project_template(&other.to_string(), true)?.project_identity(),
            Config::parse_project_template(&value.to_string(), true)?.project_identity()
        );
        for field in ["item_id", "tree_material_source"] {
            let mut changed = value.clone();
            changed[field] = Value::Null;
            assert!(Config::parse_project_template(&changed.to_string(), true).is_err());
        }
    }
    Ok(())
}

fn discovered_template() -> Result<(ProjectWorkshopTemplate, TreeProjectHandoff, Value)> {
    let mut template = template()?;
    let handoff = historical_reference(&template)?;
    let selected = handoff.root();
    let expected = template.tree.as_mut().ok_or_else(exhausted)?;
    let origin = [selected[0] - 1, selected[1], selected[2]];
    expected.root = origin;
    expected.search = Some(ExpectedTreeSearch {
        origin,
        extent: [3, 1, 1],
        recovered_root: None,
    });
    let checkpoint = selected_tree_checkpoint(&handoff);
    Ok((template, handoff, checkpoint))
}

fn selected_tree_checkpoint(handoff: &TreeProjectHandoff) -> Value {
    let pin = handoff.acknowledged();
    json!({
        "selected_root":handoff.root(),
        "acknowledged":{"journal_id":pin.journal_id.to_hex(),
            "head":pin.head.to_hex(),"frames":pin.frames},
        "original":{"key":handoff.original_key(),
            "plan_digest":handoff.original_plan_digest().to_hex(),
            "deadline_tick":handoff.project_deadline_tick(),
            "dispatch_started":true,"unresolved":false},
    })
}

#[test]
fn discovered_tree_template_accepts_later_selected_root_with_exact_parent_checkpoint() -> Result<()>
{
    let (template, handoff, checkpoint) = discovered_template()?;
    let expected = template.tree.as_ref().ok_or_else(exhausted)?;
    assert_ne!(expected.root, handoff.root());
    assert!(template.activate_verified_policy(Some(&handoff)).is_err());
    let activated =
        template.activate_verified_policy_with_checkpoint(Some(&handoff), Some(&checkpoint))?;
    assert_eq!(activated.project_identity(), template.project_identity());
    assert!(!activated.project_tree_pending);
    assert!(activated.selection.is_none());
    assert_eq!(
        activated
            .tree_material
            .as_ref()
            .ok_or_else(exhausted)?
            .directory(),
        handoff.directory()
    );
    assert_eq!(activated.scope, template.config.scope);
    assert_eq!(activated.protected, template.config.protected);
    assert_ne!(expected.binding.generation, activated.input.generation);
    Ok(())
}

#[test]
fn discovered_tree_material_refuses_another_selection_or_unacknowledged_original() -> Result<()> {
    let (template, handoff, checkpoint) = discovered_template()?;
    let root = handoff.root();
    for (path, value) in [
        ("/selected_root", json!([root[0] + 1, root[1], root[2]])),
        ("/selected_root", Value::Null),
        ("/acknowledged/journal_id", json!("d".repeat(64))),
        ("/acknowledged/head", json!("e".repeat(64))),
        (
            "/acknowledged/frames",
            json!(handoff.acknowledged().frames + 1),
        ),
        ("/original/key", json!("another-original")),
        ("/original/plan_digest", json!("f".repeat(64))),
        (
            "/original/deadline_tick",
            json!(handoff.project_deadline_tick() + 1),
        ),
        ("/original/dispatch_started", json!(false)),
        ("/original/unresolved", json!(true)),
    ] {
        let mut changed = checkpoint.clone();
        *changed.pointer_mut(path).ok_or_else(exhausted)? = value;
        assert!(
            template
                .activate_verified_policy_with_checkpoint(Some(&handoff), Some(&changed))
                .is_err(),
            "{path}"
        );
    }
    let mut erased = checkpoint.clone();
    erased
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("selected_root");
    assert!(
        template
            .activate_verified_policy_with_checkpoint(Some(&handoff), Some(&erased))
            .is_err()
    );
    let mut replaced = handoff.to_json();
    replaced["root"] = json!([root[0] + 1, root[1], root[2]]);
    let replaced = TreeProjectHandoff::from_json(&replaced)?;
    assert!(
        template
            .activate_verified_policy_with_checkpoint(Some(&replaced), Some(&checkpoint))
            .is_err()
    );
    // These descriptors are syntax fixtures; passing the pure join still does
    // not bypass the actual Offline journal/ACK/material importer.
    template.validate_tree_handoff(&handoff, Some(&checkpoint))?;
    Ok(())
}

#[test]
fn discovered_tree_recovery_cannot_select_another_in_domain_donor() -> Result<()> {
    let (mut template, handoff, checkpoint) = discovered_template()?;
    let root = handoff.root();
    template
        .tree
        .as_mut()
        .ok_or_else(exhausted)?
        .search
        .as_mut()
        .ok_or_else(exhausted)?
        .recovered_root = Some(root);
    template.validate_tree_handoff(&handoff, Some(&checkpoint))?;
    let mut replaced = handoff.to_json();
    replaced["root"] = json!([root[0] + 1, root[1], root[2]]);
    let replaced = TreeProjectHandoff::from_json(&replaced)?;
    // Even a matching replacement descriptor/checkpoint cannot override the
    // selected_root retained in the operator's exact recovery configuration.
    assert!(
        template
            .validate_tree_handoff(&replaced, Some(&selected_tree_checkpoint(&replaced)))
            .is_err()
    );
    Ok(())
}

#[test]
fn discovered_tree_domain_rejects_outside_roots_without_changing_legacy_templates() -> Result<()> {
    let (discovered, handoff, _) = discovered_template()?;
    let root = handoff.root();
    for replaced in [
        [root[0] - 2, root[1], root[2]],
        [root[0] + 2, root[1], root[2]],
        [root[0], root[1] + 1, root[2]],
        [root[0], root[1], root[2] + 1],
    ] {
        let mut value = handoff.to_json();
        value["root"] = json!(replaced);
        let changed = TreeProjectHandoff::from_json(&value)?;
        assert!(
            discovered
                .validate_tree_handoff(&changed, Some(&selected_tree_checkpoint(&changed)))
                .is_err()
        );
    }
    let legacy = template()?;
    let handoff = historical_reference(&legacy)?;
    legacy.activate_verified_policy(Some(&handoff))?;
    assert!(legacy.tree.as_ref().ok_or_else(exhausted)?.search.is_none());
    Ok(())
}

#[test]
fn discovered_tree_material_composes_with_bounded_workshop_site_selection() -> Result<()> {
    for schema in [
        site_search::PROJECT_TREE_SCHEMA,
        site_search::PROJECT_TREE_PAIR_SCHEMA,
    ] {
        let (mut template, handoff, checkpoint) = discovered_template()?;
        let mut value = input()?;
        value["schema"] = json!(schema);
        value["center_extent"] = json!([2, 2, 1]);
        let mut config = Config::parse_project_template(&value.to_string(), true)?;
        config.parent_check = Some(Arc::new(|| Ok(())));
        template.config = config.with_project_deadline(handoff.project_deadline_tick())?;
        let activated =
            template.activate_verified_policy_with_checkpoint(Some(&handoff), Some(&checkpoint))?;
        assert!(activated.tree_material.is_some() && activated.selection.is_none());
        assert!(!activated.project_tree_pending);
        assert_eq!(activated.project_identity(), template.project_identity());
        assert_eq!(
            activated
                .site_search
                .as_ref()
                .ok_or_else(exhausted)?
                .extent(),
            [2, 2, 1]
        );
        assert!(activated.selection_allowed(WorkshopSelection::new(42, [26, 26, 2])?));
        assert!(!activated.selection_allowed(WorkshopSelection::new(42, [27, 26, 2])?));
    }
    Ok(())
}
