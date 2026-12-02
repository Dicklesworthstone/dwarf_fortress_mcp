//! Search decisions use real native capsule decoding and injected read-only
//! replies. TCP/stdio cases separately exercise the actual owner and custody.
use super::*;
use super::super::{SessionId, WorkBudget, context};
use dfmcp_adapter::live_map::{LiveMapObservation, map_error};
use dfmcp_world::map_region::{Cell as MapCell, MapRegion, Region, Shape, Tile};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

fn configured() -> Value {
    json!({
        "schema":CONFIG_SCHEMA, "directory":"/tmp/dfmcp-tree-root-search",
        "endpoint":"127.0.0.1:5000", "initialize":true, "acknowledged":null,
        "world_folder":"region1", "site_id":1, "df_version":"test-df",
        "dfhack_version":"test-dfhack", "generation":7, "recovery_generation":null,
        "map_dimensions":[64,64,8], "root":[14,15,2], "root_extent":[2,1,1],
        "read_scope":[0,0,0,63,63,7], "scope":[0,0,0,63,63,7], "protected":[],
        "authority_expires_tick":30000, "lease_ticks":1200,
        "checkpoint":"disposable-fortress-no-checkpoint"
    })
}
fn config(value: &Value) -> Result<Config> {
    Config::parse(&value.to_string())
}
fn raw_capture() -> Result<Vec<u8>> {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../tests/native/tree_harvest/vectors.json"
    )).map_err(|_| denied("native fixture JSON"))?;
    vectors["capture"].as_str().ok_or_else(|| denied("native capture fixture"))?
        .as_bytes().chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).map_err(|_| denied("fixture UTF-8"))?, 16)
                .map_err(|_| denied("fixture hex"))
        }).collect()
}
fn golden() -> Result<Capture> {
    Capture::decode(&raw_capture()?)
}
fn source_end(raw: &[u8]) -> usize {
    54 + usize::from(u16::from_be_bytes([raw[52], raw[53]]))
}
fn empty(root: [u32; 3], presence: u8) -> Result<Capture> {
    let native = raw_capture()?;
    let mut raw = native[..source_end(&native)].to_vec();
    for n in root {
        raw.extend_from_slice(&n.to_be_bytes());
    }
    raw.push(presence);
    raw.extend_from_slice(&(-1i32).to_be_bytes());
    for _ in 0..6 {
        raw.extend_from_slice(&0u32.to_be_bytes());
    }
    // Paused, not mature, not alive, no complete tree census, no felling job.
    raw.extend_from_slice(&[1, 0, 0, 0, 0]);
    raw.extend_from_slice(&0u16.to_be_bytes()); // body
    raw.extend_from_slice(&0u16.to_be_bytes()); // cells
    raw.extend_from_slice(&[0, 0]); // workers and tools
    Capture::decode(&raw)
}
fn changed(capture: &Capture, offset: usize, bytes: &[u8]) -> Result<Capture> {
    let mut raw = capture.bytes().to_vec();
    raw[offset..offset + bytes.len()].copy_from_slice(bytes);
    Capture::decode(&raw)
}
fn incomplete() -> Result<Capture> {
    let native = raw_capture()?;
    changed(&Capture::decode(&native)?, source_end(&native) + 44, &[0])
}
fn ctx(config: &Config) -> OperationContext {
    context(
        config, Mode::Control, SessionId::new(501),
        WorkBudget {
            max_wall_millis:60000, max_bytes:512*1024*1024, max_entities:4096,
            max_actions:1, max_output_tokens:131072, max_game_ticks:0,
        },
        1, 0, Digest32::ZERO,
    )
}

struct Replies {
    binding: Binding,
    registry: (bool, u64),
    captures: VecDeque<Capture>,
    calls: Vec<[u32; 3]>,
    budgets: Vec<(u64, u64)>,
    changed_registry_at: Option<usize>,
    changed_software_at: Option<usize>,
    refused_at: Option<usize>,
    refused_tick: Option<u64>,
}
impl Replies {
    fn new(config: &Config, captures: Vec<Capture>) -> Self {
        Self {
            binding:config.binding.clone(), registry:(false,0), captures:captures.into(),
            calls:Vec::new(), budgets:Vec::new(), changed_registry_at:None,
            changed_software_at:None, refused_at:None, refused_tick:None,
        }
    }
}
impl Source for Replies {
    fn binding(&self) -> &Binding {
        &self.binding
    }
    fn registry(&self) -> (bool, u64) {
        self.registry
    }
    fn observe(&mut self, root: [u32; 3], current: &OperationContext) -> Result<Capture> {
        current.authorize(Capability::Observe, RiskTier::ReadOnly, &[], Some(self.binding.read_scope()?))?;
        assert!(current.budget.max_bytes >= CONNECT_BYTES);
        self.calls.push(root);
        self.budgets.push((current.budget.max_bytes, current.budget.max_wall_millis));
        if self.changed_registry_at == Some(self.calls.len()) {
            self.registry.1 += 1;
        }
        if self.changed_software_at == Some(self.calls.len()) {
            self.binding.dfhack_version.push_str("-changed");
        }
        if self.refused_at == Some(self.calls.len()) {
            let cause = error(ErrorCode::AdapterUnavailable, "lost scripted read");
            return Err(match self.refused_tick {
                Some(tick) => cause.with_detail("consumed_tree_tick", tick.to_string()),
                None => cause,
            });
        }
        self.captures.pop_front().ok_or_else(|| denied("unexpected extra read"))
    }
}
fn search(config: &Config, source: &mut Replies) -> Result<Outcome> {
    let current = ctx(config);
    let domain = config.root_search.as_ref().ok_or_else(|| denied("missing test domain"))?;
    let allowance = domain.native_allowance(&current)?;
    let mut work = TurnWork::new(&current, Instant::now())?;
    work.reserve(&current, allowance)?;
    scan(config, domain, source, &current, &mut work, allowance-CONNECT_BYTES)
}
fn failed(result: Result<Outcome>) -> Result<DfmcpError> {
    result.err().ok_or_else(|| denied("expected search refusal"))
}
fn consumed_tick(cause: &DfmcpError) -> u64 {
    cause.details.iter().filter(|(key, _)| key == "consumed_tree_tick")
        .filter_map(|(_, value)| value.parse::<u64>().ok()).max().unwrap_or(0)
}

#[test]
fn tree_search_configuration_preserves_fixed_schema_and_requires_exact_recovery_selection() -> Result<()> {
    let value = configured();
    let fresh = config(&value)?;
    assert_eq!(fresh.project_root_search_domain(), Some(([14,15,2],[2,1,1])));
    assert_eq!(fresh.project_root(), [14,15,2]);
    let mut recovery = value.clone();
    recovery["initialize"] = json!(false);
    recovery["acknowledged"] = json!({"journal_id":"a".repeat(64),"head":"b".repeat(64),"frames":0});
    assert!(config(&recovery).is_err());
    recovery["selected_root"] = json!([15,15,2]);
    let recovered = config(&recovery)?;
    assert_eq!(recovered.project_root(), [15,15,2]);
    assert_eq!(recovered.project_root_search_domain(), fresh.project_root_search_domain());
    assert_eq!(recovered.project_identity(), fresh.project_identity());
    recovery["selected_root"] = json!([16,15,2]);
    assert!(config(&recovery).is_err());
    for selected in [Value::Null, json!([14,15,2]), json!([15,15,2])] {
        let mut bad = value.clone();
        bad["selected_root"] = selected;
        assert!(config(&bad).is_err());
    }
    let mut fixed = value;
    fixed["schema"] = json!("dfmcp.tree-harvest-mcp-development/1");
    assert!(config(&fixed).is_err());
    fixed.as_object_mut().ok_or_else(|| denied("configuration object"))?.remove("root_extent");
    assert!(!config(&fixed)?.has_root_search());
    fixed["selected_root"] = Value::Null;
    assert!(config(&fixed).is_err());
    Ok(())
}

#[test]
fn tree_search_domains_are_bounded_canonical_and_inside_the_host_ceiling() -> Result<()> {
    let value = configured();
    for extent in [json!([0,1,1]),json!([33,1,1]),json!([4,3,3]),json!([u32::MAX,2,1]),Value::Null] {
        let mut bad = value.clone();
        bad["root_extent"] = extent;
        assert!(config(&bad).is_err());
    }
    let mut bad = value.clone();
    bad["root"] = json!([63,15,2]);
    assert!(config(&bad).is_err());
    bad = value.clone();
    bad["scope"] = json!([15,0,0,63,63,7]);
    assert!(config(&bad).is_err());
    let mut ordered = value;
    ordered["root_extent"] = json!([2,2,2]);
    let config = config(&ordered)?;
    let domain = config.root_search.as_ref().ok_or_else(|| denied("domain"))?;
    assert_eq!(domain.roots().collect::<Vec<_>>(), vec![
        [14,15,2],[15,15,2],[14,16,2],[15,16,2],
        [14,15,3],[15,15,3],[14,16,3],[15,16,3],
    ]);
    Ok(())
}

#[test]
fn tree_search_skips_known_empty_roots_and_confirms_the_first_eligible_capture() -> Result<()> {
    let config = config(&configured())?;
    let winner = golden()?;
    let mut replies = Replies::new(&config, vec![empty([14,15,2],2)?,winner.clone(),winner.clone()]);
    let found = search(&config,&mut replies)?;
    assert_eq!(found.selected, Some(winner.clone()));
    assert_eq!(replies.calls, vec![[14,15,2],[15,15,2],[15,15,2]]);
    assert_eq!(found.report["status"],"root_found");
    assert_eq!(found.report["roots_examined"],2);
    assert_eq!(found.report["observation_reads"],3);
    assert_eq!(found.report["unknown_eligibility_roots"],0);
    assert_eq!(found.report["examined_eligibility_complete"],true);
    assert_eq!(found.report["complete_negative"],false);
    assert_eq!(found.report["selected_witness"],winner.witness().to_hex());
    assert!(replies.budgets.windows(2).all(|pair| pair[1].0 + CONNECT_BYTES == pair[0].0 && pair[1].1 <= pair[0].1));
    Ok(())
}

#[test]
fn tree_search_unknown_roots_and_incomplete_native_census_never_prove_absence() -> Result<()> {
    let config = config(&configured())?;
    for presence in [0,1] {
        let mut replies = Replies::new(&config, vec![empty([14,15,2],presence)?,empty([15,15,2],2)?]);
        let negative = search(&config,&mut replies)?;
        assert!(negative.selected.is_none());
        assert_eq!(negative.report["entire_domain_examined"],true);
        assert_eq!(negative.report["unknown_eligibility_roots"],1);
        assert_eq!(negative.report["examined_eligibility_complete"],false);
        assert_eq!(negative.report["complete_negative"],false);
    }
    let mut replies = Replies::new(&config, vec![empty([14,15,2],2)?,incomplete()?]);
    let negative = search(&config,&mut replies)?;
    assert_eq!(negative.report["unknown_eligibility_roots"],1);
    assert_eq!(negative.report["complete_negative"],false);
    assert_eq!(negative.report["rejected_root_counts"]["native_readiness_incomplete"],1);
    let mut known = Replies::new(&config,vec![empty([14,15,2],2)?,empty([15,15,2],2)?]);
    let negative = search(&config,&mut known)?;
    assert_eq!(negative.report["complete_negative"],true);
    assert_eq!(negative.report["unknown_eligibility_roots"],0);
    assert!(negative.report.to_string().len() <= MAX_REPORT_BYTES);
    Ok(())
}

#[test]
fn tree_search_full_effect_block_and_protected_regions_constrain_ready_trees() -> Result<()> {
    for (policy, blocker) in [
        ("scope","tree_effect_exceeds_host_scope"),
        ("protected","tree_effect_intersects_protected_region"),
    ] {
        let mut value = configured();
        if policy == "scope" {
            value["scope"] = json!([14,0,0,63,63,7]);
        } else {
            // Outside the tree body but inside the complete touched 16x16 block.
            value["protected"] = json!([[30,0,2,30,0,2]]);
        }
        let config = config(&value)?;
        let mut replies = Replies::new(&config,vec![empty([14,15,2],2)?,golden()?]);
        let negative = search(&config,&mut replies)?;
        assert!(negative.selected.is_none());
        assert_eq!(negative.report["complete_negative"],true);
        assert_eq!(negative.report["rejected_root_counts"][blocker],1);
        assert_eq!(replies.calls.len(),2);
    }
    Ok(())
}

#[test]
fn tree_search_source_registry_and_canonical_capture_changes_fail_closed() -> Result<()> {
    let config = config(&configured())?;
    let winner = golden()?;
    for capture in [
        changed(&winner,8,&8u64.to_be_bytes())?,
        changed(&winner,16,&1u64.to_be_bytes())?,
        changed(&winner,24,&(winner.tick+1).to_be_bytes())?,
        changed(&winner,48,&(winner.next_item+1).to_be_bytes())?,
        changed(&winner,source_end(winner.bytes())+41,&[0])?,
    ] {
        let expected_tick = capture.tick.max(winner.tick);
        let mut replies = Replies::new(&config,vec![empty([14,15,2],2)?,capture]);
        let cause = failed(search(&config,&mut replies))?;
        assert_eq!(replies.calls.len(),2);
        assert!(consumed_tick(&cause) >= expected_tick);
    }
    for changed_registry in [true,false] {
        let mut replies = Replies::new(&config,vec![empty([14,15,2],2)?,winner.clone()]);
        if changed_registry {replies.changed_registry_at=Some(2);} else {replies.changed_software_at=Some(2);}
        assert!(search(&config,&mut replies).is_err());
        assert_eq!(replies.calls.len(),2);
    }
    let mut tampered = empty([14,15,2],2)?;
    tampered.species = 42;
    let mut replies = Replies::new(&config,vec![tampered]);
    assert!(search(&config,&mut replies).is_err());
    for registry in [(false,64),(true,1)] {
        let mut replies = Replies::new(&config,vec![]);
        replies.registry=registry;
        assert!(search(&config,&mut replies).is_err());
        assert!(replies.calls.is_empty());
    }
    Ok(())
}

#[test]
fn tree_search_changed_or_lost_confirmation_never_retries_another_root() -> Result<()> {
    let config = config(&configured())?;
    let mut replies = Replies::new(&config,vec![empty([14,15,2],2)?,golden()?,incomplete()?]);
    assert!(search(&config,&mut replies).is_err());
    assert_eq!(replies.calls,vec![[14,15,2],[15,15,2],[15,15,2]]);
    let mut lost = Replies::new(&config,vec![empty([14,15,2],2)?,golden()?]);
    lost.refused_at=Some(3);
    lost.refused_tick=Some(15000);
    let cause=failed(search(&config,&mut lost))?;
    assert_eq!(consumed_tick(&cause),15000);
    assert_eq!(lost.calls.len(),3);
    Ok(())
}

#[test]
fn tree_search_prepays_maximum_domain_and_preserves_one_shrinking_deadline() -> Result<()> {
    let mut value=configured();
    value["root"]=json!([0,15,2]);
    value["root_extent"]=json!([32,1,1]);
    let config=config(&value)?;
    let current=ctx(&config);
    let domain=config.root_search.as_ref().ok_or_else(||denied("domain"))?;
    let allowance=domain.native_allowance(&current)?;
    assert_eq!(allowance,272*1024*1024);
    let captures=(0..32).map(|x|empty([x,15,2],2)).collect::<Result<Vec<_>>>()?;
    let mut replies=Replies::new(&config,captures);
    let mut work=TurnWork::new(&current,Instant::now())?;
    work.reserve(&current,allowance)?;
    let negative=scan(&config,domain,&mut replies,&current,&mut work,allowance-CONNECT_BYTES)?;
    assert_eq!(negative.report["complete_negative"],true);
    assert_eq!(negative.report["roots_examined"],32);
    assert_eq!(replies.calls.len(),32);
    assert_eq!(work.left,current.budget.max_bytes-allowance);
    assert!(replies.budgets.windows(2).all(|pair|pair[1].0+CONNECT_BYTES==pair[0].0&&pair[1].1<=pair[0].1));
    let mut low=current.clone();
    low.budget.max_bytes=64*1024*1024;
    let mut work=TurnWork::new(&low,Instant::now())?;
    let cause=failed(config.discover_root(&mut work,&low,Mode::Control))?;
    assert_eq!(cause.code,ErrorCode::BudgetExceeded);
    let mut expired=TurnWork::new(&current,Instant::now()-Duration::from_secs(61))?;
    let mut untouched=Replies::new(&config,vec![]);
    let cause=failed(scan(&config,domain,&mut untouched,&current,&mut expired,allowance-CONNECT_BYTES))?;
    assert_eq!(cause.code,ErrorCode::BudgetExceeded);
    assert!(untouched.calls.is_empty());
    Ok(())
}

#[test]
fn tree_search_consumed_tick_survives_regression_expiry_and_negative_or_partial_opening() -> Result<()> {
    let config=config(&configured())?;
    let native=golden()?;
    let domain=config.root_search.as_ref().ok_or_else(||denied("domain"))?;
    for (floor,expiry) in [(native.tick+1,30000),(0,native.tick-1)] {
        let mut current=ctx(&config);
        current.anchor.tick=GameTick(floor);
        for grant in &mut current.grants {
            if grant.capability==Capability::Plan {
                grant.expires_at_tick=Some(GameTick(expiry));
            }
        }
        let mut work=TurnWork::new(&current,Instant::now())?;
        let mut replies=Replies::new(&config,vec![empty([14,15,2],2)?]);
        let cause=failed(scan(&config,domain,&mut replies,&current,&mut work,3*CONNECT_BYTES))?;
        assert!(consumed_tick(&cause)>=native.tick.max(floor));
        assert_eq!(replies.calls.len(),1);
    }
    let mut replies=Replies::new(&config,vec![empty([14,15,2],2)?,empty([15,15,2],2)?]);
    let negative=search(&config,&mut replies)?;
    let cause=no_candidate(&negative.report);
    assert_eq!(consumed_tick(&cause),native.tick);
    assert_eq!(failure_report(&cause),Some(negative.report));
    let mut replies=Replies::new(&config,vec![empty([14,15,2],2)?,native.clone(),native.clone()]);
    let positive=search(&config,&mut replies)?;
    let cause=retain_opening_failure(error(ErrorCode::CorruptLedger,"scripted local opening failure"),Some(&positive.report));
    let report=failure_report(&cause).ok_or_else(||denied("opening failure report"))?;
    assert_eq!(report["selected_root"],json!([15,15,2]));
    assert_eq!(report["status"],"selected_root_opening_failed");
    assert_eq!(report["selection_currently_verified"],false);
    assert_eq!(report["custody_creation_may_have_started"],true);
    assert_eq!(consumed_tick(&cause),native.tick);
    assert!(failure_report(&error(ErrorCode::AdapterRejected,"private").with_detail("credential","secret")).is_none());
    Ok(())
}

#[test]
fn tree_search_decision_witness_binds_even_unused_host_policy() -> Result<()> {
    let mut digests=Vec::new();
    for protected in [json!([]),json!([[63,63,7,63,63,7]])] {
        let mut value=configured();
        value["protected"]=protected;
        let config=config(&value)?;
        let winner=golden()?;
        let mut replies=Replies::new(&config,vec![empty([14,15,2],2)?,winner.clone(),winner]);
        let outcome=search(&config,&mut replies)?;
        assert_eq!(outcome.report["selected_root"],json!([15,15,2]));
        digests.push((outcome.report["policy_sha256"].clone(),outcome.report["capture_chain_sha256"].clone()));
    }
    assert_ne!(digests[0].0,digests[1].0);
    assert_ne!(digests[0].1,digests[1].1);
    Ok(())
}

const STAGING: [u32; 3] = [28, 15, 2];

fn staged_value(root: [u32; 3], extent: [u32; 3]) -> Value {
    let mut value = configured();
    value["schema"] = json!(super::super::staging::CONFIG_SCHEMA);
    value["root"] = json!(root);
    value["root_extent"] = json!(extent);
    value["staging"] = json!({
        "map_generation":91, "region_origin":[10,12,2], "region_size":[20,7,1],
        "from":STAGING,
    });
    value
}

fn route_tile(shape: Shape) -> Tile {
    Tile {
        native_tiletype: if shape == Shape::Wall { 2 } else { 1 }, shape,
        liquid_depth:0, magma:false, traffic:0, dig_designation:0,
        building_occupancy:0, unit_occupancy:0, walkable_region:1,
        temperature_1:10015, temperature_2:10015,
    }
}

fn map_cell(map: &mut LiveMapObservation, point: [u32; 3]) -> Result<&mut MapCell> {
    let index = map.map.region.index(point).ok_or_else(|| denied("route fixture coordinate"))?;
    map.map.cells.get_mut(index).ok_or_else(|| denied("route fixture cell"))
}

fn terrain(config: &Config, region: Region, roots: &[[u32; 3]], barrier: bool) -> Result<LiveMapObservation> {
    let native = golden()?;
    let mut map = LiveMapObservation {
        bridge_generation:91, df_version:config.binding.df_version.clone(),
        dfhack_version:config.binding.dfhack_version.clone(),
        year:(native.tick / 403200) as u32, year_tick:(native.tick % 403200) as u32,
        paused:true, site_id:config.binding.source.site(),
        world_folder:config.binding.source.folder().to_owned(), map_dimensions:config.binding.dimensions,
        map:MapRegion { region, cells:vec![MapCell::Visible(route_tile(Shape::Floor)); region.volume().map_err(map_error)?] },
    };
    for root in roots {
        for point in [*root, [root[0] + 1, root[1], root[2]]] {
            if region.index(point).is_some() {
                *map_cell(&mut map, point)? = MapCell::Visible(route_tile(Shape::Wall));
            }
        }
    }
    if barrier {
        for y in region.origin[1]..region.origin[1] + region.size[1] {
            *map_cell(&mut map, [19, y, 2])? = MapCell::Visible(route_tile(Shape::Wall));
        }
    }
    map.validate()?;
    Ok(map)
}

fn route_region() -> Region {
    Region { origin:[10,12,2], size:[20,7,1] }
}

fn write_coord(raw: &mut [u8], offset: usize, point: [u32; 3]) {
    for (axis, value) in point.into_iter().enumerate() {
        raw[offset + 4 * axis..offset + 4 * axis + 4].copy_from_slice(&value.to_be_bytes());
    }
}

/// Relocate the real native capsule without exposing a production encoder.
/// Keep native-only fields intact and join the fixture's overlapping Map facts.
fn capture_at(root: [u32; 3], map: &LiveMapObservation) -> Result<Capture> {
    let original = golden()?;
    let mut raw = original.bytes().to_vec();
    let shift = |point: [u32; 3]| -> [u32; 3] {
        std::array::from_fn(|axis| {
            (i64::from(point[axis]) + i64::from(root[axis]) - i64::from(original.root[axis])) as u32
        })
    };
    let start = source_end(&raw);
    write_coord(&mut raw, 36, map.map_dimensions);
    write_coord(&mut raw, start, root);
    write_coord(&mut raw, start + 29, shift(original.designation));
    let mut offset = start + 50 + 2 * original.body.len();
    for cell in &original.cells {
        let position = shift(cell.position);
        write_coord(&mut raw, offset, position);
        if cell.presence == 2 {
            if let Some(index) = map.map.region.index(position)
                && let MapCell::Visible(tile) = map.map.cells[index]
            {
                raw[offset + 13..offset + 17].copy_from_slice(&tile.native_tiletype.to_be_bytes());
                raw[offset + 29..offset + 31].copy_from_slice(&tile.temperature_1.to_be_bytes());
                raw[offset + 31..offset + 33].copy_from_slice(&tile.temperature_2.to_be_bytes());
                raw[offset + 33] = tile.dig_designation;
                raw[offset + 34] = tile.liquid_depth;
            }
            offset += 36;
        } else {
            offset += 13;
        }
    }
    offset += 1; // Worker count.
    for worker in &original.workers {
        write_coord(&mut raw, offset + 4, shift(worker.position));
        offset += 23;
    }
    offset += 1; // Tool count.
    for tool in &original.tools {
        write_coord(&mut raw, offset + 20, shift(tool.position));
        offset += 36;
    }
    assert_eq!(offset, raw.len(), "native fixture layout remains exact");
    Capture::decode(&raw)
}

fn route_model(map: LiveMapObservation, from: [u32; 3]) -> Result<Model> {
    Model::new(map, from, &[], 1_000_000, || Ok(()))
}

fn staged_search(
    config: &Config, source: &mut Replies, model: Option<&mut Model>,
    checkpoint: &dyn Fn() -> Result<()>,
) -> Result<Outcome> {
    let current = ctx(config);
    let domain = config.root_search.as_ref().ok_or_else(|| denied("missing staged domain"))?;
    let allowance = domain.native_allowance(&current)?;
    let mut work = TurnWork::new(&current, Instant::now())?;
    work.reserve(&current, allowance + super::super::staging::WORK_BYTES)?;
    scan_with_approach(config, domain, source, &current, &mut work, allowance - CONNECT_BYTES, model, checkpoint)
}

#[test]
fn staged_tree_search_skips_disconnected_ready_root_and_preserves_complete_winning_route() -> Result<()> {
    let first = [13,15,2];
    let second = [24,15,2];
    let config = config(&staged_value(first, [12,1,1]))?;
    let map = terrain(&config, route_region(), &[first, second], true)?;
    let disconnected = capture_at(first, &map)?;
    let winner = capture_at(second, &map)?;
    assert!(disconnected.eligible() && winner.eligible());
    assert_ne!(map.bridge_generation, winner.generation);
    let mut captures = vec![disconnected];
    for x in 14..24 {
        captures.push(empty([x,15,2], 2)?);
    }
    captures.extend([winner.clone(), winner.clone()]);
    let mut replies = Replies::new(&config, captures);
    let mut model = route_model(map.clone(), STAGING)?;
    let found = staged_search(&config, &mut replies, Some(&mut model), &|| Ok(()))?;
    assert_eq!(found.selected, Some(winner.clone()));
    assert_eq!(found.report["roots_examined"], 12);
    assert_eq!(found.report["observation_reads"], 13);
    assert_eq!(found.report["rejected_root_counts"]["no_observed_staging_approach"], 1);
    assert_eq!(found.report["staging_approach"]["designation"], json!([25,15,2]));
    assert_eq!(found.report["staging_approach"]["stance"], json!([26,15,2]));
    assert_eq!(found.report["staging_approach"]["path"], json!([STAGING, [27,15,2], [26,15,2]]));
    assert_eq!(found.report["staging_approach"]["steps"], 2);
    assert_eq!(found.report["staging_approach"]["tree_witness"], winner.witness().to_hex());
    assert_eq!(found.report["staging_approach"]["map_source_sha256"], map.source_digest()?.to_hex());
    assert_eq!(found.report["staging_source"]["map_observation_reads"], 1);
    assert_eq!(found.report["staging_source"]["equal_map_endpoints_verified"], false);
    assert_eq!(found.report["staging_source"]["atomic_snapshot_proven"], false);
    assert_eq!(found.report["staging_approach"]["route_currently_verified_after_opening"], false);
    assert_eq!(replies.calls.last(), Some(&second));
    assert!(replies.budgets.windows(2).all(|pair| pair[1].0 + CONNECT_BYTES == pair[0].0));
    Ok(())
}

#[test]
fn staged_tree_search_distinguishes_observed_model_negative_from_absence_and_unknown_native_evidence() -> Result<()> {
    let root = [13,15,2];
    let config = config(&staged_value(root, [1,1,1]))?;
    let mut map = terrain(&config, route_region(), &[root], true)?;
    *map_cell(&mut map, [19,12,2])? = MapCell::Hidden;
    let capture = capture_at(root, &map)?;
    let mut replies = Replies::new(&config, vec![capture]);
    let mut model = route_model(map.clone(), STAGING)?;
    let negative = staged_search(&config, &mut replies, Some(&mut model), &|| Ok(()))?;
    assert!(negative.selected.is_none());
    assert_eq!(negative.report["complete_observed_model_negative"], true);
    assert_eq!(negative.report["complete_negative"], false);
    assert_eq!(negative.report["native_tree_evidence_complete"], true);
    assert_eq!(negative.report["staging_source"]["coverage"]["hidden"], 1);
    assert_eq!(negative.report["staging_approach"], Value::Null);
    *map_cell(&mut map, root)? = MapCell::Hidden;
    let mut replies = Replies::new(&config, vec![empty(root, 1)?]);
    let mut model = route_model(map, STAGING)?;
    let unknown = staged_search(&config, &mut replies, Some(&mut model), &|| Ok(()))?;
    assert_eq!(unknown.report["unknown_eligibility_roots"], 1);
    assert_eq!(unknown.report["native_tree_evidence_complete"], false);
    assert_eq!(unknown.report["complete_observed_model_negative"], false);
    assert_eq!(unknown.report["complete_negative"], false);
    Ok(())
}

#[test]
fn staged_tree_search_refuses_map_tree_contradictions_instead_of_publishing_a_negative() -> Result<()> {
    let root = [24,15,2];
    let config = config(&staged_value(root, [1,1,1]))?;
    let original = terrain(&config, route_region(), &[root], false)?;
    let capture = capture_at(root, &original)?;
    for variant in 0..5 {
        let mut map = original.clone();
        match variant {
            0 => *map_cell(&mut map, root)? = MapCell::Hidden,
            1 => *map_cell(&mut map, root)? = MapCell::Unallocated,
            2 | 3 => {
                let MapCell::Visible(tile) = map_cell(&mut map, capture.cells[0].position)? else {
                    return Err(denied("visible overlap fixture"));
                };
                if variant == 2 { tile.native_tiletype += 1; } else { tile.temperature_1 += 1; }
            }
            _ => map.year_tick += 1,
        }
        let mut model = route_model(map, STAGING)?;
        let mut replies = Replies::new(&config, vec![capture.clone()]);
        let cause = failed(staged_search(&config, &mut replies, Some(&mut model), &|| Ok(())))?;
        assert_eq!(replies.calls, vec![root], "variant {variant}");
        assert!(consumed_tick(&cause) >= capture.tick);
        assert!(failure_report(&cause).is_none());
    }
    Ok(())
}

#[test]
fn staged_tree_search_requires_its_model_and_never_replaces_a_changed_confirmed_root() -> Result<()> {
    let root = [24,15,2];
    let config = config(&staged_value(root, [2,1,1]))?;
    let mut untouched = Replies::new(&config, vec![]);
    assert!(staged_search(&config, &mut untouched, None, &|| Ok(())).is_err());
    assert!(untouched.calls.is_empty());
    let map = terrain(&config, route_region(), &[root], false)?;
    let capture = capture_at(root, &map)?;
    let changed = changed(&capture, source_end(capture.bytes()) + 13, &(capture.species + 1).to_be_bytes())?;
    let mut replies = Replies::new(&config, vec![capture.clone(), changed]);
    let mut model = route_model(map, STAGING)?;
    let cause = failed(staged_search(&config, &mut replies, Some(&mut model), &|| Ok(())))?;
    assert_eq!(cause.code, ErrorCode::StaleAnchor);
    assert_eq!(replies.calls, vec![root, root]);
    assert_eq!(consumed_tick(&cause), capture.tick);
    Ok(())
}

#[test]
fn staged_tree_search_cancellation_stops_before_io_during_join_and_before_publication() -> Result<()> {
    let root = [24,15,2];
    let config = config(&staged_value(root, [1,1,1]))?;
    let map = terrain(&config, route_region(), &[root], false)?;
    let capture = capture_at(root, &map)?;
    let checks = std::cell::Cell::new(0usize);
    let mut replies = Replies::new(&config, vec![capture.clone(), capture.clone()]);
    let mut model = route_model(map.clone(), STAGING)?;
    staged_search(&config, &mut replies, Some(&mut model), &|| {
        checks.set(checks.get() + 1);
        Ok(())
    })?;
    let total = checks.get();
    assert!(total > 4);
    for (stop, expected_reads) in [(1, 0), (2, 1), (total, 2)] {
        checks.set(0);
        let mut replies = Replies::new(&config, vec![capture.clone(), capture.clone()]);
        let mut model = route_model(map.clone(), STAGING)?;
        let cause = failed(staged_search(&config, &mut replies, Some(&mut model), &|| {
            checks.set(checks.get() + 1);
            if checks.get() == stop {
                Err(error(ErrorCode::CancellationRequested, "scripted staging cancellation"))
            } else { Ok(()) }
        }))?;
        assert_eq!(cause.code, ErrorCode::CancellationRequested);
        assert_eq!(replies.calls.len(), expected_reads);
        assert!(failure_report(&cause).is_none());
        if expected_reads != 0 { assert_eq!(consumed_tick(&cause), capture.tick); }
    }
    Ok(())
}

#[test]
fn staged_tree_search_refuses_oversized_complete_path_without_truncating_its_report() -> Result<()> {
    let root = [24,30,2];
    let from = [1,0,2];
    let mut value = staged_value(root, [1,1,1]);
    value["map_dimensions"] = json!([128,64,8]);
    value["read_scope"] = json!([0,0,0,127,63,7]);
    value["scope"] = value["read_scope"].clone();
    value["staging"]["region_origin"] = json!([0,0,2]);
    value["staging"]["region_size"] = json!([128,32,1]);
    value["staging"]["from"] = json!(from);
    let config = config(&value)?;
    let mut map = terrain(&config, Region { origin:[0,0,2], size:[128,32,1] }, &[], false)?;
    map.map.cells.fill(MapCell::Visible(route_tile(Shape::Wall)));
    for row in 0..16u32 {
        for x in 1..=126 {
            *map_cell(&mut map, [x,2 * row,2])? = MapCell::Visible(route_tile(Shape::Floor));
        }
        if row < 15 {
            let x = if row.is_multiple_of(2) { 126 } else { 1 };
            *map_cell(&mut map, [x,2 * row + 1,2])? = MapCell::Visible(route_tile(Shape::Floor));
        }
    }
    for point in [root, [25,30,2]] {
        *map_cell(&mut map, point)? = MapCell::Visible(route_tile(Shape::Wall));
    }
    let capture = capture_at(root, &map)?;
    let mut proof = route_model(map.clone(), from)?;
    proof.verify(&capture, &config.binding, || Ok(()))?;
    let route = proof.selected(&capture)?;
    assert_eq!(route.path.len(), 2006);
    assert_eq!(route.steps, 2005);
    assert_eq!(route.path.first(), Some(&from));
    assert_eq!(route.path.last(), Some(&[26,30,2]));
    assert!(serde_json::to_string(&route.path).map_err(|_| denied("path fixture JSON"))?.len() > MAX_REPORT_BYTES);
    let mut replies = Replies::new(&config, vec![capture.clone(), capture.clone()]);
    let mut model = route_model(map, from)?;
    let cause = failed(staged_search(&config, &mut replies, Some(&mut model), &|| Ok(())))?;
    assert_eq!(cause.code, ErrorCode::BudgetExceeded);
    assert_eq!(replies.calls, vec![root, root]);
    assert_eq!(consumed_tick(&cause), capture.tick);
    assert!(failure_report(&cause).is_none());
    Ok(())
}
