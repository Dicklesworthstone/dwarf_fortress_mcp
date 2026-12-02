use super::*;

fn configured() -> Value {
    json!({
        "schema":SCHEMA,"directory":"/tmp/dfmcp-workshop-tree-consumer",
        "endpoint":"127.0.0.1:5000","initialize":true,"acknowledged":null,
        "world_folder":"region1","site_id":7,"df_version":"53.16",
        "dfhack_version":"53.16-r3","generation":3,"recovery_generation":null,
        "map_dimensions":[48,48,4],"center":[20,20,2],
        "scope":[0,0,0,47,47,3],"protected":[],"authority_expires_tick":20000,
        "lease_ticks":1200,"checkpoint":"disposable-fortress-no-checkpoint",
        "tree_material_source":{
            "directory":"/tmp/dfmcp-tree-donor","endpoint":"127.0.0.1:5001",
            "generation":9,"root":[10,10,2],"scope":[0,0,0,31,31,3],
            "read_scope":[0,0,0,47,47,3],
            "acknowledged":{"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":4}
        }
    })
}

#[test]
fn workshop_tree_material_policy_is_closed_and_keeps_independent_source_pins() -> Result<()> {
    let value = configured();
    let config = WorkshopConfig::parse(&value.to_string())?;
    assert!(config.selection.is_none());
    let donor = config.tree_material.as_ref().ok_or_else(exhausted)?;
    assert_eq!(donor.binding.generation, 9);
    assert_eq!(config.input.generation, 3);
    assert_ne!(donor.binding.endpoint, config.endpoint);
    assert_eq!(donor.binding.source, config.identity);
    assert_eq!(donor.binding.dimensions, config.input.map_dimensions);
    assert_eq!(donor.pin.frames, 4);
    let selected = WorkshopSelection::new(42, config.input.center)?;
    assert!(host_candidate(&config, selected, [10, 10, 2]));
    assert!(!host_candidate(&config, selected, [20, 20, 2]));
    assert!(!host_candidate(&config, selected, [48, 10, 2]));
    let mut protected = value.clone();
    protected["protected"] = json!([[10, 10, 2, 10, 10, 2]]);
    let protected = WorkshopConfig::parse(&protected.to_string())?;
    assert!(!host_candidate(&protected, selected, [10, 10, 2]));
    let mut narrowed = value.clone();
    narrowed["scope"] = json!([0, 0, 0, 19, 47, 3]);
    let narrowed = WorkshopConfig::parse(&narrowed.to_string())?;
    assert!(!host_candidate(&narrowed, selected, [10, 10, 2]));

    for key in [
        "item_id",
        "native_command",
        "initialize",
        "recovery_generation",
    ] {
        let mut changed = value.clone();
        changed["tree_material_source"][key] = json!(42);
        assert!(
            WorkshopConfig::parse(&changed.to_string()).is_err(),
            "{key}"
        );
    }
    let mut changed = value.clone();
    changed["item_id"] = json!(42);
    assert!(WorkshopConfig::parse(&changed.to_string()).is_err());
    let mut changed = value.clone();
    changed["schema"] = json!("dfmcp.workshop-mcp-development/1");
    assert!(WorkshopConfig::parse(&changed.to_string()).is_err());
    let mut changed = value;
    changed
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("tree_material_source");
    assert!(WorkshopConfig::parse(&changed.to_string()).is_err());
    Ok(())
}

#[test]
fn workshop_tree_material_configuration_refuses_incomplete_scope_and_ambiguous_custody() {
    let cases = [
        ("read_scope", json!([0, 0, 0, 31, 47, 3])),
        ("scope", json!([0, 0, 0, 48, 47, 3])),
        ("root", json!([48, 10, 2])),
        ("generation", json!(0)),
        ("generation", json!(u64::MAX)),
        ("endpoint", json!("localhost:5001")),
        ("endpoint", json!("127.0.0.1:0")),
        ("directory", json!("/tmp/dfmcp-workshop-tree-consumer")),
        ("directory", json!("/tmp/../dfmcp-tree-donor")),
        ("directory", json!("relative/tree-donor")),
        (
            "acknowledged",
            json!({"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":0}),
        ),
    ];
    for (key, value) in cases {
        let mut input = configured();
        input["tree_material_source"][key] = value;
        assert!(WorkshopConfig::parse(&input.to_string()).is_err(), "{key}");
    }
}

#[test]
fn workshop_legacy_material_and_recovery_configuration_remain_distinct() -> Result<()> {
    let mut legacy = configured();
    legacy["schema"] = json!("dfmcp.workshop-mcp-development/1");
    legacy["item_id"] = json!(42);
    legacy
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("tree_material_source");
    let pinned = WorkshopConfig::parse(&legacy.to_string())?;
    assert_eq!(pinned.selection.ok_or_else(exhausted)?.item_id(), 42);
    assert!(pinned.tree_material.is_none());

    let mut recovery = configured();
    recovery["initialize"] = json!(false);
    recovery["acknowledged"] =
        json!({"journal_id":"c".repeat(64),"head":"d".repeat(64),"frames":3});
    let config = WorkshopConfig::parse(&recovery.to_string())?;
    assert!(!config.input.initialize);
    assert!(config.selection.is_none());
    assert!(config.pin.is_some());
    // Configuration parsing is offline: neither directory nor native peer needs
    // to exist. Runtime recovery obtains selection only from its original plan.
    Ok(())
}

#[test]
fn workshop_tree_material_search_has_closed_domain_and_recovery_selection() -> Result<()> {
    let mut value = configured();
    value["schema"] = json!(super::super::site_search::TREE_SCHEMA);
    value["center_extent"] = json!([2, 1, 1]);
    let config = WorkshopConfig::parse(&value.to_string())?;
    assert!(config.tree_material.is_some() && config.selection.is_none());
    assert_eq!(config.default_bytes(), 256 * 1024 * 1024);
    assert!(config.selection_allowed(WorkshopSelection::new(42, [21, 20, 2])?));
    assert!(!config.selection_allowed(WorkshopSelection::new(42, [22, 20, 2])?));
    assert!(!config.selection_allowed(WorkshopSelection::new(42, [19, 20, 2])?));
    // A log on the origin footprint may be used at a different permitted center.
    let selected = WorkshopSelection::new(42, config.input.center)?;
    assert!(!host_candidate(&config, selected, [19, 20, 2]));
    assert!(host_material_candidate(&config, selected, [19, 20, 2]));
    assert!(!host_material_candidate(&config, selected, [20, 20, 2]));
    let mut clocked = value.clone();
    clocked["clock"] = json!({
        "initialize":true, "generation":9, "recovery_generation":null,
        "deadline_tick":19000, "recovery":null
    });
    assert_eq!(
        WorkshopConfig::parse(&clocked.to_string())?.default_bytes(),
        384 * 1024 * 1024
    );
    clocked["schema"] = json!(SCHEMA);
    clocked
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("center_extent");
    assert_eq!(
        WorkshopConfig::parse(&clocked.to_string())?.default_bytes(),
        256 * 1024 * 1024
    );
    let mut fixed = value.clone();
    fixed["schema"] = json!(SCHEMA);
    assert!(WorkshopConfig::parse(&fixed.to_string()).is_err());
    for (field, bad) in [
        ("center_extent", Value::Null),
        ("center_extent", json!([0, 1, 1])),
        ("center_extent", json!([65, 1, 1])),
        ("item_id", json!(42)),
        ("scope", json!([0, 0, 0, 21, 47, 3])),
    ] {
        let mut changed = value.clone();
        changed[field] = bad;
        assert!(
            WorkshopConfig::parse(&changed.to_string()).is_err(),
            "{field}"
        );
    }
    value["initialize"] = json!(false);
    value["acknowledged"] = json!({"journal_id":"c".repeat(64),"head":"d".repeat(64),"frames":3});
    let recovery = WorkshopConfig::parse(&value.to_string())?;
    assert!(recovery.selection.is_none());
    assert!(recovery.selection_allowed(WorkshopSelection::new(42, [21, 20, 2])?));
    assert!(!recovery.selection_allowed(WorkshopSelection::new(42, [22, 20, 2])?));
    Ok(())
}

#[test]
fn joint_tree_material_policy_is_explicit_and_preserves_original_recovery() -> Result<()> {
    let mut value = configured();
    value["schema"] = json!(super::super::site_search::TREE_PAIR_SCHEMA);
    value["center_extent"] = json!([2, 2, 1]);
    let joint = WorkshopConfig::parse(&value.to_string())?;
    assert!(joint.has_joint_material_search());
    assert!(joint.tree_material.is_some() && joint.selection.is_none());
    assert_eq!(joint.default_bytes(), 512 * 1024 * 1024);
    let mut legacy = value.clone();
    legacy["schema"] = json!(super::super::site_search::TREE_SCHEMA);
    let legacy = WorkshopConfig::parse(&legacy.to_string())?;
    assert!(!legacy.has_joint_material_search());
    assert_ne!(joint.hash, legacy.hash);
    for (field, bad) in [("item_id", json!(42)), ("center_extent", Value::Null)] {
        let mut changed = value.clone();
        changed[field] = bad;
        assert!(WorkshopConfig::parse(&changed.to_string()).is_err());
    }
    value["initialize"] = json!(false);
    value["acknowledged"] = json!({"journal_id":"c".repeat(64),"head":"d".repeat(64),"frames":3});
    let recovery = WorkshopConfig::parse(&value.to_string())?;
    assert!(recovery.has_joint_material_search() && recovery.selection.is_none());
    assert!(recovery.selection_allowed(WorkshopSelection::new(43, [21, 21, 2])?));
    assert!(!recovery.selection_allowed(WorkshopSelection::new(43, [22, 21, 2])?));
    Ok(())
}

#[test]
fn tree_material_coverage_requires_the_entire_fresh_inventory_and_pair_domain() -> Result<()> {
    let mut report = json!({"schema":"dfmcp.workshop-material-site-search/1",
        "ordered_item_ids":[42,43],"complete_pair_coverage":true});
    assert!(all_materials_examined(&report, &[42, 43])?);
    // Finding an early winner does not inspect the remaining pairs.
    report["complete_pair_coverage"] = json!(false);
    assert!(!all_materials_examined(&report, &[42, 43])?);
    // Explicit Plan keeps its chosen log and cannot claim all offers were tried.
    report["complete_pair_coverage"] = json!(true);
    report["ordered_item_ids"] = json!([43]);
    assert!(!all_materials_examined(&report, &[42, 43])?);
    for bad in [
        json!([44]),
        json!([43, 42]),
        json!([42, 42]),
        json!([]),
        Value::Null,
    ] {
        report["ordered_item_ids"] = bad;
        assert!(all_materials_examined(&report, &[42, 43]).is_err());
    }
    report["schema"] = json!("dfmcp.workshop-site-search/1");
    report["ordered_item_ids"] = json!([42]);
    assert!(!all_materials_examined(&report, &[42])?);
    Ok(())
}
