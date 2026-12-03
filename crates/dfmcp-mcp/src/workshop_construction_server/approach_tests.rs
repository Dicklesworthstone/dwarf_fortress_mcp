//! Closed host policy, source bracketing and recovery identity. These tests use
//! the actual parsers and native plan decoder without opening files or sockets.
use super::super::WorkshopCapture;
use super::*;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, GameTick, ObservationCursor, RequestId, SessionId,
    StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::{Cell, MapRegion, Shape, Tile};

fn configured() -> Value {
    json!({
        "schema":SCHEMA,"directory":"/tmp/dfmcp-workshop-approach-policy-tests",
        "endpoint":"127.0.0.1:5000","initialize":true,"acknowledged":null,
        "world_folder":"region1","site_id":1,"df_version":"test-df",
        "dfhack_version":"test-dfhack","generation":7,"map_dimensions":[64,64,8],
        "item_id":42,"center":[15,15,2],"center_extent":[2,1,1],
        "scope":[0,0,0,63,63,7],"protected":[],"authority_expires_tick":1000000,
        "lease_ticks":1200,"checkpoint":"disposable-fortress-no-checkpoint",
        "approach":{"map_generation":9,"region_origin":[0,0,2],
            "region_size":[32,32,1],"max_route_steps":50,"max_model_work":1000000}
    })
}

fn tree_configured() -> Result<Value> {
    let mut value = configured();
    value["schema"] = json!(TREE_PAIR_SCHEMA);
    value
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("item_id");
    value["tree_material_source"] = json!({
        "directory":"/tmp/dfmcp-workshop-approach-tree-donor",
        "endpoint":"127.0.0.1:5001","generation":11,"root":[10,10,2],
        "scope":[0,0,0,63,63,7],"read_scope":[0,0,0,63,63,7],
        "acknowledged":{"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":4}
    });
    Ok(value)
}

fn retained(mut value: Value) -> Value {
    value["initialize"] = json!(false);
    value["acknowledged"] = json!({"journal_id":"c".repeat(64),"head":"d".repeat(64),"frames":2});
    value["recovery_generation"] = json!(8);
    value
}

fn native_capture(center: [u32; 3]) -> Result<WorkshopCapture> {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../tests/native/workshop/vectors.json"
    ))
    .map_err(|_| invalid("native Workshop fixture JSON"))?;
    let raw = vectors["capture"].as_str().ok_or_else(exhausted)?;
    let mut bytes = raw
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).map_err(|_| exhausted())?, 16)
                .map_err(|_| exhausted())
        })
        .collect::<Result<Vec<_>>>()?;
    for (axis, value) in center.into_iter().enumerate() {
        bytes[82 + axis * 4..86 + axis * 4].copy_from_slice(&value.to_be_bytes());
    }
    WorkshopCapture::decode(&bytes)
}

fn context() -> Result<OperationContext> {
    let config = WorkshopConfig::parse(&configured().to_string())?;
    Ok(OperationContext {
        session_id: SessionId::new(1),
        request_id: RequestId::new(2),
        anchor: StateAnchor {
            fortress_id: config.identity.fortress_id(),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(100),
            state_hash: Digest32::of_bytes(b"approach test source"),
        },
        budget: WorkBudget {
            max_wall_millis: 60000,
            max_bytes: config.default_bytes(),
            max_entities: 4096,
            ..WorkBudget::CONSERVATIVE_DEFAULT
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                scope: CapabilityScope {
                    fortress_id: Some(config.identity.fortress_id()),
                    ..CapabilityScope::default()
                },
                max_risk: RiskTier::ReadOnly,
                expires_at_tick: Some(GameTick(1000000)),
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    })
}

#[test]
fn three_approach_profiles_keep_material_ownership_and_generations_distinct() -> Result<()> {
    let config = WorkshopConfig::parse(&configured().to_string())?;
    assert!(config.approach_configured());
    assert_eq!(
        config.approach.as_ref().ok_or_else(exhausted)?.generation,
        9
    );
    assert_eq!(config.input.generation, 7);
    assert!(config.tree_material.is_none() && !config.project_tree_pending);
    assert!(!config.has_joint_material_search());
    assert_eq!(config.default_bytes(), 128 * 1024 * 1024 + WORK_BYTES);

    let tree = tree_configured()?;
    let config = WorkshopConfig::parse(&tree.to_string())?;
    assert!(config.tree_material.is_some() && config.selection.is_none());
    assert!(config.has_joint_material_search());
    assert_eq!(config.default_bytes(), 512 * 1024 * 1024 + WORK_BYTES);
    let mut mixed = tree.clone();
    mixed["item_id"] = json!(42);
    assert!(WorkshopConfig::parse(&mixed.to_string()).is_err());

    let mut project = tree;
    project["schema"] = json!(PROJECT_TREE_PAIR_SCHEMA);
    project
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("tree_material_source");
    assert!(WorkshopConfig::parse(&project.to_string()).is_err());
    let config = WorkshopConfig::parse_project_template(&project.to_string(), true)?;
    assert!(config.project_tree_pending && config.selection.is_none());
    assert!(config.has_joint_material_search() && config.approach_configured());
    assert!(config.require_resolved_project_material().is_err());
    assert_eq!(config.default_bytes(), 512 * 1024 * 1024 + WORK_BYTES);
    for field in ["item_id", "tree_material_source"] {
        let mut mixed = project.clone();
        mixed[field] = Value::Null;
        assert!(WorkshopConfig::parse_project_template(&mixed.to_string(), true).is_err());
    }
    Ok(())
}

#[test]
fn legacy_profiles_reject_approach_even_when_it_is_null() -> Result<()> {
    let mut variants = Vec::new();
    let mut fixed = configured();
    fixed["schema"] = json!("dfmcp.workshop-mcp-development/1");
    fixed
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("center_extent");
    variants.push((fixed, false));
    let mut site = configured();
    site["schema"] = json!(site_search::SCHEMA);
    variants.push((site, false));
    for schema in [
        super::super::tree_material::SCHEMA,
        site_search::TREE_SCHEMA,
        site_search::TREE_PAIR_SCHEMA,
    ] {
        let mut tree = tree_configured()?;
        tree["schema"] = json!(schema);
        if schema == super::super::tree_material::SCHEMA {
            tree.as_object_mut()
                .ok_or_else(exhausted)?
                .remove("center_extent");
        }
        variants.push((tree, false));
    }
    for schema in [
        super::super::project_template::SCHEMA,
        site_search::PROJECT_TREE_SCHEMA,
        site_search::PROJECT_TREE_PAIR_SCHEMA,
    ] {
        let mut project = configured();
        project["schema"] = json!(schema);
        project
            .as_object_mut()
            .ok_or_else(exhausted)?
            .remove("item_id");
        if schema == super::super::project_template::SCHEMA {
            project
                .as_object_mut()
                .ok_or_else(exhausted)?
                .remove("center_extent");
        }
        variants.push((project, true));
    }
    for (mut input, deferred) in variants {
        input
            .as_object_mut()
            .ok_or_else(exhausted)?
            .remove("approach");
        let legacy = WorkshopConfig::parse_project_template(&input.to_string(), deferred)?;
        assert_eq!(legacy.approach_work_bytes(), 0);
        for value in [Value::Null, configured()["approach"].clone()] {
            let mut changed = input.clone();
            changed["approach"] = value;
            assert!(
                WorkshopConfig::parse_project_template(&changed.to_string(), deferred).is_err(),
                "{}",
                input["schema"]
            );
        }
    }
    Ok(())
}

#[test]
fn approach_policy_is_closed_complete_and_duplicate_free() -> Result<()> {
    let base = configured();
    for field in [
        "map_generation",
        "region_origin",
        "region_size",
        "max_route_steps",
        "max_model_work",
    ] {
        let mut missing = base.clone();
        missing["approach"]
            .as_object_mut()
            .ok_or_else(exhausted)?
            .remove(field);
        assert!(
            WorkshopConfig::parse(&missing.to_string()).is_err(),
            "{field}"
        );
        let mut null = base.clone();
        null["approach"][field] = Value::Null;
        assert!(WorkshopConfig::parse(&null.to_string()).is_err(), "{field}");
    }
    for field in [
        "endpoint",
        "token",
        "directory",
        "native_command",
        "allow_unknown",
        "allow_footprint",
    ] {
        let mut extra = base.clone();
        extra["approach"][field] = json!(true);
        assert!(
            WorkshopConfig::parse(&extra.to_string()).is_err(),
            "{field}"
        );
    }
    for field in ["approach", "center_extent"] {
        let mut missing = base.clone();
        missing.as_object_mut().ok_or_else(exhausted)?.remove(field);
        assert!(WorkshopConfig::parse(&missing.to_string()).is_err());
        missing[field] = Value::Null;
        assert!(WorkshopConfig::parse(&missing.to_string()).is_err());
    }
    let raw = base.to_string();
    let duplicate = raw.replace(
        "\"map_generation\":9",
        "\"map_generation\":9,\"map_generation\":10",
    );
    assert_ne!(duplicate, raw);
    assert!(WorkshopConfig::parse(&duplicate).is_err());
    let duplicate = format!("{{\"approach\":{},{}", base["approach"], &raw[1..]);
    assert!(WorkshopConfig::parse(&duplicate).is_err());
    Ok(())
}

#[test]
fn approach_bounds_cover_every_footprint_and_reject_overflow() -> Result<()> {
    let base = configured();
    for (field, value) in [
        ("map_generation", json!(0)),
        ("map_generation", json!(u64::MAX)),
        ("map_generation", json!(-1)),
        ("map_generation", json!(9.5)),
        ("map_generation", json!("9")),
        ("region_size", json!([0, 32, 1])),
        ("region_size", json!([64, 64, 2])),
        ("region_size", json!([16, 32, 1])),
        ("region_origin", json!([15, 0, 2])),
        ("region_origin", json!([u32::MAX, 0, 2])),
        ("max_route_steps", json!(4096)),
        ("max_route_steps", json!(-1)),
        ("max_model_work", json!(0)),
        ("max_model_work", json!(20000001)),
    ] {
        let mut value_input = base.clone();
        value_input["approach"][field] = value;
        assert!(
            WorkshopConfig::parse(&value_input.to_string()).is_err(),
            "{field}: {}",
            value_input["approach"][field]
        );
    }
    for center in [[0, 15, 2], [15, 0, 2], [u32::MAX, 15, 2], [63, 15, 2]] {
        let mut value = base.clone();
        value["center"] = json!(center);
        assert!(WorkshopConfig::parse(&value.to_string()).is_err());
    }
    for steps in [0, 4095] {
        for work in [1, 20000000] {
            let mut edge = base.clone();
            edge["approach"]["region_size"] = json!([64, 64, 1]);
            edge["approach"]["max_route_steps"] = json!(steps);
            edge["approach"]["max_model_work"] = json!(work);
            assert!(WorkshopConfig::parse(&edge.to_string()).is_ok());
        }
    }
    Ok(())
}

#[test]
fn route_policy_identity_survives_exact_recovery_and_later_center_selection() -> Result<()> {
    let input = configured();
    let mut fresh = WorkshopConfig::parse(&input.to_string())?;
    let journal = Digest32::of_bytes(b"original Workshop journal");
    let key = fresh.original_key(journal);
    assert!(key.starts_with(ORIGINAL_PREFIX) && key.len() <= 128);
    let selected = native_capture([16, 15, 2])?;
    assert!(fresh.selection_allowed(selected.selection()));
    fresh.selection = Some(selected.selection());
    assert_eq!(fresh.original_key(journal), key);
    let plan = WorkshopPlan::new(&key, selected)?;
    fresh.validate_original_policy(journal, Some(&plan))?;

    let mut reopened = WorkshopConfig::parse(&retained(input).to_string())?;
    assert_eq!(reopened.project_identity(), fresh.project_identity());
    reopened.selection = Some(plan.before().selection());
    assert_eq!(reopened.original_key(journal), key);
    reopened.validate_original_policy(journal, Some(&plan))?;
    assert!(
        reopened
            .validate_original_policy(Digest32::of_bytes(b"other journal"), Some(&plan))
            .is_err()
    );
    assert_ne!(reopened.input.center, plan.before().selection().center());
    Ok(())
}

#[test]
fn original_route_policy_cannot_be_changed_removed_or_added_during_recovery() -> Result<()> {
    let input = configured();
    let config = WorkshopConfig::parse(&input.to_string())?;
    let journal = Digest32::of_bytes(b"retained Workshop journal");
    let plan = WorkshopPlan::new(&config.original_key(journal), native_capture([16, 15, 2])?)?;
    for (field, value) in [
        ("map_generation", json!(10)),
        ("region_origin", json!([1, 0, 2])),
        ("region_size", json!([31, 32, 1])),
        ("max_route_steps", json!(51)),
        ("max_model_work", json!(999999)),
    ] {
        let mut changed = retained(input.clone());
        changed["approach"][field] = value;
        let config = WorkshopConfig::parse(&changed.to_string())?;
        assert!(
            config
                .validate_original_policy(journal, Some(&plan))
                .is_err(),
            "{field}"
        );
    }
    for (field, value) in [
        ("center_extent", json!([3, 1, 1])),
        ("item_id", json!(43)),
        ("scope", json!([0, 0, 2, 63, 63, 2])),
        ("protected", json!([[20, 20, 2, 20, 20, 2]])),
        ("endpoint", json!("127.0.0.1:5001")),
        ("checkpoint", json!("required")),
    ] {
        let mut changed = retained(input.clone());
        changed[field] = value;
        let config = WorkshopConfig::parse(&changed.to_string())?;
        assert!(
            config
                .validate_original_policy(journal, Some(&plan))
                .is_err(),
            "{field}"
        );
    }
    let mut legacy = retained(input);
    legacy["schema"] = json!(site_search::SCHEMA);
    legacy
        .as_object_mut()
        .ok_or_else(exhausted)?
        .remove("approach");
    let legacy = WorkshopConfig::parse(&legacy.to_string())?;
    assert!(
        legacy
            .validate_original_policy(journal, Some(&plan))
            .is_err()
    );
    let legacy_key = format!("workshop-{}", journal.to_hex());
    assert_eq!(legacy.original_key(journal), legacy_key);
    let old_plan = WorkshopPlan::new(&legacy_key, native_capture([16, 15, 2])?)?;
    legacy.validate_original_policy(journal, Some(&old_plan))?;
    assert!(
        config
            .validate_original_policy(journal, Some(&old_plan))
            .is_err()
    );
    // Empty retained custody has no new immutable original to rebind. The
    // runtime separately withholds planning and never searches on recovery.
    config.validate_original_policy(journal, None)?;
    Ok(())
}

#[test]
fn clock_restart_selectors_do_not_change_the_original_approach_policy() -> Result<()> {
    let mut input = configured();
    input["clock"] = json!({"initialize":true,"generation":21,
        "recovery_generation":null,"deadline_tick":900000,"recovery":null});
    let fresh = WorkshopConfig::parse(&input.to_string())?;
    let journal = Digest32::of_bytes(b"clocked Workshop journal");
    let mut recovered = retained(input);
    recovered["clock"]["initialize"] = json!(false);
    recovered["clock"]["recovery_generation"] = json!(22);
    recovered["clock"]["recovery"] = json!({"journal_id":"e".repeat(64),"head":"f".repeat(64)});
    let reopened = WorkshopConfig::parse(&recovered.to_string())?;
    assert_eq!(fresh.original_key(journal), reopened.original_key(journal));
    recovered["clock"]["deadline_tick"] = json!(900001);
    assert_ne!(
        fresh.original_key(journal),
        WorkshopConfig::parse(&recovered.to_string())?.original_key(journal)
    );
    Ok(())
}

#[test]
fn map_preflight_requires_both_read_capabilities_full_region_and_original_budget() -> Result<()> {
    let config = WorkshopConfig::parse(&configured().to_string())?;
    let policy = config.approach.as_ref().ok_or_else(exhausted)?;
    let original = context()?;
    policy.preflight(&original)?;
    for missing in [Capability::Query, Capability::Observe] {
        let mut denied = original.clone();
        denied.grants.retain(|grant| grant.capability != missing);
        assert!(policy.preflight(&denied).is_err());
    }
    let mut small = original.clone();
    small.budget.max_entities = 1023;
    assert_eq!(
        policy.preflight(&small).err().ok_or_else(exhausted)?.code,
        ErrorCode::BudgetExceeded
    );
    let mut narrow = original.clone();
    for grant in &mut narrow.grants {
        grant.scope.map_area = Some(MapCuboid::new(
            MapCoord::new(14, 14, 2),
            MapCoord::new(17, 16, 2),
        )?);
    }
    assert!(policy.preflight(&narrow).is_err());
    let mut expired = original;
    expired.anchor.tick = GameTick(1000001);
    assert!(policy.preflight(&expired).is_err());
    Ok(())
}

fn map_observation() -> LiveMapObservation {
    LiveMapObservation {
        bridge_generation: 9,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
        year: 0,
        year_tick: 12345,
        paused: true,
        site_id: 1,
        world_folder: "region1".into(),
        map_dimensions: [64, 64, 8],
        map: MapRegion {
            region: Region {
                origin: [0, 0, 2],
                size: [2, 2, 1],
            },
            cells: vec![
                Cell::Visible(Tile {
                    native_tiletype: 1,
                    shape: Shape::Floor,
                    liquid_depth: 0,
                    magma: false,
                    traffic: 0,
                    dig_designation: 0,
                    building_occupancy: 0,
                    unit_occupancy: 0,
                    walkable_region: 1,
                    temperature_1: 10015,
                    temperature_2: 10015,
                });
                4
            ],
        },
    }
}

#[test]
fn equal_map_bracket_rejects_same_tick_payload_and_source_changes() -> Result<()> {
    let before = map_observation();
    verify_bracket(&before, &before)?;
    for field in 0..7 {
        let mut after = before.clone();
        match field {
            0 => after.map.cells[0] = Cell::Hidden,
            1 => after.bridge_generation += 1,
            2 => after.year_tick += 1,
            3 => after.df_version.push_str("-changed"),
            4 => after.world_folder.push_str("-changed"),
            5 => after.paused = false,
            _ => after.map.region.origin[0] += 1,
        }
        assert_eq!(
            verify_bracket(&before, &after)
                .err()
                .ok_or_else(exhausted)?
                .code,
            ErrorCode::StaleAnchor
        );
    }
    let mut invalid = before.clone();
    invalid.map.cells.pop();
    assert!(verify_bracket(&invalid, &invalid).is_err());
    Ok(())
}

#[test]
fn failed_map_and_workshop_reads_preserve_later_ticks_and_the_original_cause() -> Result<()> {
    let mut work = Work::new(&context()?, 0)?;
    let cause = error(ErrorCode::StaleAnchor, "shared source changed")
        .with_detail("consumed_tree_tick", "150")
        .with_detail("consumed_workshop_tick", "140")
        .with_detail("unrelated_clock", "900");
    let result = retain_failure(&mut work, cause.clone());
    assert_eq!(work.context.anchor.tick, GameTick(150));
    assert_eq!(result.code, cause.code);
    assert_eq!(result.message, cause.message);
    assert_eq!(
        &result.details[..cause.details.len()],
        cause.details.as_slice()
    );
    assert_eq!(
        result.details.last(),
        Some(&("consumed_workshop_tick".into(), "150".into()))
    );
    for malformed in [
        "",
        "-1",
        "+160",
        "00160",
        "160.0",
        " 160",
        "18446744073709551615",
    ] {
        let mut work = Work::new(&context()?, 0)?;
        let cause = error(ErrorCode::AdapterRejected, "Map read rejected")
            .with_detail("consumed_tree_tick", malformed);
        let result = retain_failure(&mut work, cause);
        assert_eq!(
            work.context.anchor.tick.get(),
            dfmcp_adapter::bounded_run::MAX_NATIVE_TICK,
            "{malformed}"
        );
        assert_eq!(result.code, ErrorCode::AdapterRejected);
    }
    Ok(())
}

#[test]
fn model_check_preserves_cancellation_callback_and_permission_failures() -> Result<()> {
    let work = Work::new(&context()?, 0)?;
    check_model(&work, &|| Ok(()))?;
    let denied = check_model(&work, &|| {
        Err(error(
            ErrorCode::CapabilityDenied,
            "original owner withdrawn",
        ))
    })
    .err()
    .ok_or_else(exhausted)?;
    assert_eq!(denied.code, ErrorCode::CapabilityDenied);
    assert_eq!(denied.message, "original owner withdrawn");
    let mut cancelled = context()?;
    cancelled.cancellation_requested = true;
    let cancelled = Work::new(&cancelled, 0)?;
    assert_eq!(
        check_model(&cancelled, &|| Ok(()))
            .err()
            .ok_or_else(exhausted)?
            .code,
        ErrorCode::CancellationRequested
    );
    let mut revoked = context()?;
    revoked
        .grants
        .retain(|grant| grant.capability != Capability::Observe);
    let revoked = Work::new(&revoked, 0)?;
    assert!(check_model(&revoked, &|| Ok(())).is_err());
    Ok(())
}
