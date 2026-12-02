use super::*;
use super::super::{Mode, SessionId, WorkBudget, context};
use dfmcp_world::map_region::{Cell, MapRegion, Shape, Tile};
use std::time::Instant;

fn configured() -> Value {
    json!({
        "schema":CONFIG_SCHEMA, "directory":"/tmp/dfmcp-tree-staging",
        "endpoint":"127.0.0.1:5000", "initialize":true, "acknowledged":null,
        "world_folder":"region1", "site_id":1, "df_version":"test-df",
        "dfhack_version":"test-dfhack", "generation":7, "recovery_generation":null,
        "map_dimensions":[64,64,8], "root":[14,15,2], "root_extent":[2,1,1],
        "read_scope":[0,0,0,63,63,7], "scope":[0,0,0,63,63,7], "protected":[],
        "authority_expires_tick":30000, "lease_ticks":1200,
        "checkpoint":"disposable-fortress-no-checkpoint",
        "staging":{"map_generation":91,"region_origin":[10,12,2],"region_size":[10,7,1],"from":[18,15,2]}
    })
}
fn config(value: &Value) -> Result<TreeConfig> {
    TreeConfig::parse(&value.to_string())
}
fn policy(config: &TreeConfig) -> Result<&Config> {
    config.staging.as_ref().ok_or_else(|| denied("missing test staging policy"))
}
fn ctx(config: &TreeConfig) -> OperationContext {
    context(config, Mode::Control, SessionId::new(731), WorkBudget {
        max_wall_millis:60000,max_bytes:512*1024*1024,max_entities:4096,
        max_actions:1,max_output_tokens:131072,max_game_ticks:0,
    }, 1, 0, dfmcp_core::Digest32::ZERO)
}
fn map() -> Result<LiveMapObservation> {
    let map = LiveMapObservation {
        bridge_generation:91,df_version:"test-df".into(),dfhack_version:"test-dfhack".into(),
        year:0,year_tick:5,paused:true,site_id:1,world_folder:"region1".into(),
        map_dimensions:[64,64,8],
        map:MapRegion {region:Region {origin:[18,15,2],size:[1,1,1]},cells:vec![
            Cell::Visible(Tile {
                native_tiletype:1,shape:Shape::Floor,liquid_depth:0,magma:false,traffic:0,
                dig_designation:0,building_occupancy:0,unit_occupancy:0,walkable_region:1,
                temperature_1:10015,temperature_2:10015,
            })
        ]},
    };
    map.validate()?;
    Ok(map)
}

#[test]
fn staging_schema_requires_a_closed_explicit_map_policy() -> Result<()> {
    let value = configured();
    assert!(config(&value)?.has_root_search());
    for missing in [Value::Null,json!({})] {
        let mut bad = value.clone();
        bad["staging"] = missing;
        assert!(config(&bad).is_err());
    }
    let mut bad = value.clone();
    bad.as_object_mut().ok_or_else(|| denied("test object"))?.remove("staging");
    assert!(config(&bad).is_err());
    bad = value.clone();
    bad["staging"]["write"] = json!(true);
    assert!(config(&bad).is_err());
    for schema in ["dfmcp.tree-harvest-mcp-development/1",root_search::CONFIG_SCHEMA] {
        let mut bad = value.clone();
        bad["schema"] = json!(schema);
        if schema == "dfmcp.tree-harvest-mcp-development/1" {
            bad.as_object_mut().ok_or_else(|| denied("test object"))?.remove("root_extent");
        }
        for staging in [value["staging"].clone(),Value::Null] {
            bad["staging"] = staging;
            assert!(config(&bad).is_err(),"legacy schema rejects even a null selector");
        }
    }
    Ok(())
}

#[test]
fn staging_policy_pins_bounded_map_coverage_and_independent_generation() -> Result<()> {
    let value = configured();
    let parsed = config(&value)?;
    assert_ne!(policy(&parsed)?.generation, parsed.binding.generation);
    for generation in [0,u64::MAX] {
        let mut bad = value.clone();
        bad["staging"]["map_generation"] = json!(generation);
        assert!(config(&bad).is_err());
    }
    for (field,bad_value) in [
        ("region_size",json!([0,7,1])),("region_size",json!([64,64,2])),
        ("region_size",json!([u32::MAX,7,1])),("region_origin",json!([60,12,2])),
        ("region_origin",json!([15,12,2])),("from",json!([9,15,2])),
        ("from",json!([18,15,3])),
    ] {
        let mut bad = value.clone();
        bad["staging"][field] = bad_value;
        assert!(config(&bad).is_err(),"invalid staging field {field}");
    }
    let mut outside_last = value;
    outside_last["staging"]["region_origin"] = json!([10,12,2]);
    outside_last["staging"]["region_size"] = json!([5,7,1]);
    outside_last["staging"]["from"] = json!([13,15,2]);
    assert!(config(&outside_last).is_err(),"region must include the last root");
    Ok(())
}

#[test]
fn staging_recovery_keeps_original_policy_and_exact_selected_root() -> Result<()> {
    let value = configured();
    let fresh = config(&value)?;
    let mut recovered = value.clone();
    recovered["initialize"] = json!(false);
    recovered["acknowledged"] = json!({"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":0});
    assert!(config(&recovered).is_err(),"recovery cannot discover a replacement");
    recovered["selected_root"] = json!([15,15,2]);
    let original = config(&recovered)?;
    assert_eq!(original.project_root(),[15,15,2]);
    assert_eq!(original.project_identity(),fresh.project_identity());
    assert_eq!(policy(&original)?.policy(),policy(&fresh)?.policy());
    recovered["staging"]["from"] = json!([17,15,2]);
    assert_ne!(config(&recovered)?.project_identity(),original.project_identity());
    recovered = value;
    recovered["selected_root"] = json!([15,15,2]);
    assert!(config(&recovered).is_err(),"fresh opening cannot inject a prior selection");
    Ok(())
}

#[test]
fn staging_map_authority_and_tile_budget_are_checked_before_contact() -> Result<()> {
    let parsed = config(&configured())?;
    let policy = policy(&parsed)?;
    let current = ctx(&parsed);
    policy.preflight(&current)?;
    let mut narrow = current.clone();
    narrow.budget.max_entities = 69;
    assert!(policy.preflight(&narrow).is_err());
    for capability in [Capability::Query,Capability::Observe] {
        let mut absent = current.clone();
        absent.grants.retain(|grant|grant.capability != capability);
        assert!(policy.preflight(&absent).is_err());
        let mut spatial = current.clone();
        for grant in &mut spatial.grants {
            if grant.capability == capability {
                grant.scope.map_area = Some(MapCuboid::new(MapCoord::new(14,15,2),MapCoord::new(15,15,2))?);
            }
        }
        assert!(policy.preflight(&spatial).is_err(),"root-only grant cannot authorize the staging map");
    }
    let mut cancelled = current;
    cancelled.cancellation_requested = true;
    assert!(policy.preflight(&cancelled).is_err());
    Ok(())
}

#[test]
fn staging_complete_opening_budget_is_reserved_before_any_map_or_tree_io() -> Result<()> {
    let parsed = config(&configured())?;
    let mut current = ctx(&parsed);
    // Four Tree allowances, two Map reads/model, and the complete custody tail.
    current.budget.max_bytes = 4 * super::super::CONNECT_BYTES + WORK_BYTES
        + 64 * 1024 * 1024 + 32 + super::super::RESPONSE_BYTES - 1;
    let mut work = TurnWork::new(&current,Instant::now())?;
    let cause = parsed.discover_root(&mut work,&current,Mode::Control)
        .err().ok_or_else(|| denied("expected budget refusal"))?;
    assert_eq!(cause.code,ErrorCode::BudgetExceeded);
    assert!(cause.message.contains("complete tree search and opening"));
    assert!(parsed.discover_root(&mut work,&current,Mode::Offline).is_err());
    Ok(())
}

#[test]
fn staging_bracket_requires_identical_complete_paused_endpoints() -> Result<()> {
    let before = map()?;
    verify_bracket(&before,&before.clone())?;
    let mut changes = Vec::new();
    let mut changed = before.clone();changed.year_tick += 1;changes.push(changed);
    let mut changed = before.clone();changed.bridge_generation += 1;changes.push(changed);
    let mut changed = before.clone();changed.site_id += 1;changes.push(changed);
    let mut changed = before.clone();changed.world_folder.push('2');changes.push(changed);
    let mut changed = before.clone();changed.dfhack_version.push('2');changes.push(changed);
    let mut changed = before.clone();changed.map_dimensions[0] += 1;changes.push(changed);
    let mut changed = before.clone();changed.paused = false;changes.push(changed);
    let mut changed = before.clone();changed.map.cells[0] = Cell::Hidden;changes.push(changed);
    let mut changed = before.clone();
    if let Cell::Visible(tile) = &mut changed.map.cells[0] {tile.traffic = 1;}
    changes.push(changed);
    for after in changes {assert!(verify_bracket(&before,&after).is_err());}
    let mut both_running = before;
    both_running.paused = false;
    assert!(verify_bracket(&both_running,&both_running).is_err());
    Ok(())
}
