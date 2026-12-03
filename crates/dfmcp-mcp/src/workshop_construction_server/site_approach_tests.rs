//! Exercise the real production bracket and scan control flow with native
//! capture vectors and explicit read-only source ports.
use super::*;
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::workshop_construction::approach::{MAX_STEPS, MAX_WORK, Model};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use std::cell::RefCell;
use std::rc::Rc;
#[test]
fn rejected_native_reply_floor_is_folded_after_workshop_is_fenced() -> Result<()> {
    let config = Config::parse(&route_config(false)?.to_string())?;
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut source = Source::new(vec![])?;
    source.events = Some(events.clone());
    source.observe_error = Some(
        error(
            ErrorCode::CapabilityDenied,
            "native reply failed fresh authority",
        )
        .with_detail("consumed_workshop_tick", "12400"),
    );
    let mut source = Some(source);
    let mut work = route_work()?;
    let result = scan_with_sources(
        &config,
        domain,
        &[42],
        &mut work,
        WorkshopMode::Control,
        &mut |_, _| Ok(()),
        &mut |_| {
            events.borrow_mut().push("map");
            Ok(route_map())
        },
        &mut |_| {
            events.borrow_mut().push("connect");
            source.take().ok_or_else(exhausted)
        },
        &|| Ok(()),
    );
    let cause = result.err().ok_or_else(exhausted)?;
    assert_eq!(cause.code, ErrorCode::CapabilityDenied);
    assert_eq!(work.context.anchor.tick.get(), 12400);
    assert_eq!(
        *events.borrow(),
        vec!["map", "connect", "workshop", "fence"]
    );
    assert!(
        cause
            .details
            .iter()
            .any(|(key, value)| key == "consumed_workshop_tick" && value == "12400")
    );
    Ok(())
}

fn route_policy() -> Value {
    json!({"map_generation":91,"region_origin":[8,9,2],"region_size":[14,14,1],
        "max_route_steps":4095,"max_model_work":20000000})
}
fn route_config(joint: bool) -> Result<Value> {
    let mut value = if joint {
        pair_configured()?
    } else {
        configured()
    };
    value["schema"] = json!(if joint {
        approach::TREE_PAIR_SCHEMA
    } else {
        approach::SCHEMA
    });
    value["approach"] = route_policy();
    Ok(value)
}
fn floor() -> Tile {
    Tile {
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
    }
}
fn route_map() -> LiveMapObservation {
    LiveMapObservation {
        bridge_generation: 91,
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
                origin: [8, 9, 2],
                size: [14, 14, 1],
            },
            cells: vec![Cell::Visible(floor()); 196],
        },
    }
}
fn route_work() -> Result<Work> {
    let mut context = pair_work()?.context;
    context.budget.max_entities = 4096;
    Work::new(&context, 4 * 1024 * 1024)
}
fn material_at(item: u32, center: [u32; 3], position: [u32; 3]) -> Result<WorkshopCapture> {
    let mut capture = material_capture(item, center, true)?;
    for (axis, coordinate) in position.into_iter().enumerate() {
        capture = changed(&capture, 248 + axis * 4, &coordinate.to_be_bytes())?;
    }
    Ok(capture)
}
fn barrier(map: &mut LiveMapObservation) -> Result<()> {
    for y in 9..23 {
        let index = map.map.region.index([12, y, 2]).ok_or_else(exhausted)?;
        let mut wall = floor();
        wall.native_tiletype = 2;
        wall.shape = Shape::Wall;
        map.map.cells[index] = Cell::Visible(wall);
    }
    Ok(())
}
fn scripted(
    config: &Config,
    items: &[u32],
    captures: Vec<WorkshopCapture>,
    maps: Vec<Result<LiveMapObservation>>,
    work: &mut Work,
) -> Result<(Result<Outcome>, Vec<&'static str>)> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut source = Source::new(captures)?;
    source.events = Some(events.clone());
    let mut source = Some(source);
    let mut maps: VecDeque<_> = maps.into();
    let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
    let result = scan_with_sources(
        config,
        domain,
        items,
        work,
        WorkshopMode::Control,
        &mut |_, _| Ok(()),
        &mut |_| {
            events.borrow_mut().push("map");
            maps.pop_front()
                .ok_or_else(|| invalid("unexpected Map acquisition"))?
        },
        &mut |context| {
            events.borrow_mut().push("connect");
            assert_eq!(
                context.budget.max_bytes,
                (u64::from(domain.pair_count(items)?) + 2) * CONNECT_BYTES
            );
            source
                .take()
                .ok_or_else(|| invalid("unexpected Workshop reconnection"))
        },
        &|| Ok(()),
    );
    let events = events.borrow().clone();
    Ok((result, events))
}

#[test]
fn route_bracket_selects_later_reachable_log_and_confirms_that_exact_pair() -> Result<()> {
    let config = Config::parse(&route_config(true)?.to_string())?;
    let mut map = route_map();
    barrier(&mut map)?;
    let winner = material_at(43, [15, 15, 2], [13, 11, 2])?;
    let mut work = route_work()?;
    let remaining = work.bytes;
    let (outcome, events) = scripted(
        &config,
        &[42, 43],
        vec![capture([15, 15, 2], true)?, winner.clone(), winner.clone()],
        vec![Ok(map.clone()), Ok(map)],
        &mut work,
    )?;
    let outcome = outcome?;
    assert_eq!(outcome.selected, Some(winner.clone()));
    assert_eq!(outcome.report["selected_item_id"], 43);
    assert_eq!(outcome.report["pairs_checked"], 2);
    assert_eq!(outcome.report["native_capture_reads"], 3);
    assert_eq!(
        outcome.report["approach_rejected_pair_counts"]["no_observed_material_approach_within_limit"],
        1
    );
    assert_eq!(
        outcome.report["approach_source"]["equal_map_endpoints_verified"],
        true
    );
    assert_eq!(
        outcome.report["material_approach"]["item_position"],
        json!([13, 11, 2])
    );
    assert_eq!(
        outcome.report["material_approach"]["complete_route_verified"],
        true
    );
    assert_eq!(
        outcome.report["material_approach"]["workshop_witness"],
        winner.witness().to_hex()
    );
    assert_eq!(outcome.report["game_mutation_dispatched"], false);
    assert_eq!(
        events,
        vec![
            "map", "connect", "workshop", "workshop", "workshop", "fence", "map"
        ]
    );
    assert_eq!(
        remaining - work.bytes,
        6 * CONNECT_BYTES + approach::WORK_BYTES
    );
    assert_eq!(work.context.anchor.tick.get(), 12345);
    Ok(())
}

#[test]
fn route_search_can_skip_an_unreachable_site_without_changing_the_material() -> Result<()> {
    let mut value = route_config(false)?;
    value["approach"]["max_route_steps"] = json!(2);
    let config = Config::parse(&value.to_string())?;
    let first = material_at(42, [15, 15, 2], [20, 15, 2])?;
    let winner = material_at(42, [16, 15, 2], [20, 15, 2])?;
    let (outcome, events) = scripted(
        &config,
        &[42],
        vec![first, winner.clone(), winner.clone()],
        vec![Ok(route_map()), Ok(route_map())],
        &mut route_work()?,
    )?;
    let outcome = outcome?;
    assert_eq!(outcome.selected, Some(winner));
    assert_eq!(outcome.report["material_approach"]["steps"], 2);
    assert_eq!(outcome.report["selected_item_id"], 42);
    assert_eq!(outcome.report["selected_center"], json!([16, 15, 2]));
    assert_eq!(events.last(), Some(&"map"));
    Ok(())
}

#[test]
fn selected_material_route_rescan_never_substitutes_another_tree_log() -> Result<()> {
    let config = Config::parse(&route_config(true)?.to_string())?;
    let mut map = route_map();
    barrier(&mut map)?;
    let (outcome, events) = scripted(
        &config,
        &[42],
        vec![capture([15, 15, 2], true)?, capture([16, 15, 2], true)?],
        vec![Ok(map.clone()), Ok(map)],
        &mut route_work()?,
    )?;
    let outcome = outcome?;
    assert!(outcome.selected.is_none());
    assert_eq!(outcome.report["ordered_item_ids"], json!([42]));
    assert_eq!(outcome.report["total_pairs"], 2);
    assert_eq!(outcome.report["complete_pair_coverage"], true);
    assert_eq!(outcome.report["native_workshop_evidence_complete"], true);
    assert_eq!(outcome.report["complete_negative"], false);
    assert_eq!(outcome.report["global_unreachability_proven"], false);
    assert_eq!(
        events,
        vec!["map", "connect", "workshop", "workshop", "fence", "map"]
    );
    Ok(())
}

#[test]
fn route_bracket_rejects_final_drift_and_keeps_the_later_authority_floor() -> Result<()> {
    let config = Config::parse(&route_config(false)?.to_string())?;
    let winner = capture([15, 15, 2], true)?;
    for source_clock_drift in [false, true] {
        let mut after = route_map();
        if source_clock_drift {
            after.year_tick = 12346;
        } else {
            let index = after.map.region.index([11, 11, 2]).ok_or_else(exhausted)?;
            if let Cell::Visible(tile) = &mut after.map.cells[index] {
                tile.traffic = 1;
            }
        }
        let mut work = route_work()?;
        let (result, events) = scripted(
            &config,
            &[42],
            vec![winner.clone(), winner.clone()],
            vec![Ok(route_map()), Ok(after)],
            &mut work,
        )?;
        let cause = result
            .err()
            .ok_or_else(|| invalid("changed Map accepted"))?;
        assert_eq!(cause.code, ErrorCode::StaleAnchor);
        assert_eq!(
            work.context.anchor.tick.get(),
            if source_clock_drift { 12346 } else { 12345 }
        );
        assert_eq!(
            events,
            vec!["map", "connect", "workshop", "workshop", "fence", "map"]
        );
        assert!(
            cause
                .details
                .iter()
                .any(|(key, value)| key == "consumed_workshop_tick"
                    && value == &work.context.anchor.tick.get().to_string())
        );
    }
    Ok(())
}

#[test]
fn route_reader_and_join_failures_consume_ticks_and_do_not_publish_partial_winners() -> Result<()> {
    let config = Config::parse(&route_config(false)?.to_string())?;
    let winner = capture([15, 15, 2], true)?;
    let mut work = route_work()?;
    let (result, events) = scripted(
        &config,
        &[42],
        vec![winner.clone(), winner.clone()],
        vec![
            Ok(route_map()),
            Err(error(ErrorCode::CapabilityDenied, "Map revoked")
                .with_detail("consumed_tree_tick", "12400")),
        ],
        &mut work,
    )?;
    let cause = result.err().ok_or_else(exhausted)?;
    assert_eq!(cause.code, ErrorCode::CapabilityDenied);
    assert_eq!(work.context.anchor.tick.get(), 12400);
    assert_eq!(events.last(), Some(&"map"));

    let later = changed(&winner, 24, &12346u64.to_be_bytes())?;
    let mut work = route_work()?;
    let (result, events) = scripted(
        &config,
        &[42],
        vec![later, winner],
        vec![Ok(route_map())],
        &mut work,
    )?;
    assert!(result.is_err());
    assert_eq!(work.context.anchor.tick.get(), 12346);
    assert_eq!(events, vec!["map", "connect", "workshop", "fence"]);
    Ok(())
}

#[test]
fn exact_winner_drift_fences_workshop_without_trying_a_replacement_or_final_map() -> Result<()> {
    let config = Config::parse(&route_config(false)?.to_string())?;
    let winner = capture([15, 15, 2], true)?;
    let changed = changed(&winner, 278, &1u16.to_be_bytes())?;
    let (result, events) = scripted(
        &config,
        &[42],
        vec![winner, changed, capture([16, 15, 2], true)?],
        vec![Ok(route_map())],
        &mut route_work()?,
    )?;
    assert_eq!(
        result.err().ok_or_else(exhausted)?.code,
        ErrorCode::StaleAnchor
    );
    assert_eq!(
        events,
        vec!["map", "connect", "workshop", "workshop", "fence"]
    );
    Ok(())
}

#[test]
fn complete_native_and_map_allowances_are_prepaid_before_any_source_opens() -> Result<()> {
    let config = Config::parse(&route_config(true)?.to_string())?;
    let mut work = route_work()?;
    work.bytes = 6 * CONNECT_BYTES + approach::WORK_BYTES - 1;
    let (result, events) = scripted(&config, &[42, 43], vec![], vec![], &mut work)?;
    assert_eq!(
        result.err().ok_or_else(exhausted)?.code,
        ErrorCode::BudgetExceeded
    );
    assert!(events.is_empty());
    let mut work = route_work()?;
    work.context.budget.max_entities = 128;
    let (result, events) = scripted(&config, &[42, 43], vec![], vec![], &mut work)?;
    assert_eq!(
        result.err().ok_or_else(exhausted)?.code,
        ErrorCode::BudgetExceeded
    );
    assert!(events.is_empty());
    Ok(())
}

#[test]
fn route_cumulative_work_limit_stops_between_pairs_without_resetting_the_model() -> Result<()> {
    let mut map = route_map();
    barrier(&mut map)?;
    let first = capture([15, 15, 2], true)?;
    let source = Source::new(vec![])?;
    let mut model = Model::new(
        map.clone(),
        Config::parse(&configured().to_string())?.scope,
        &[],
        MAX_STEPS,
        MAX_WORK,
        || Ok(()),
    )?;
    model.verify(&first, source.manifest(), || Ok(()))?;
    assert!(model.blocker(&first, || Ok(()))?.is_some());
    let first_pair_work = model.work_units();
    let mut value = route_config(true)?;
    value["approach"]["max_model_work"] = json!(first_pair_work + 1);
    let config = Config::parse(&value.to_string())?;
    let second = material_at(43, [15, 15, 2], [13, 11, 2])?;
    let (result, events) = scripted(
        &config,
        &[42, 43],
        vec![first, second],
        vec![Ok(map)],
        &mut route_work()?,
    )?;
    assert_eq!(
        result.err().ok_or_else(exhausted)?.code,
        ErrorCode::BudgetExceeded
    );
    assert_eq!(
        events,
        vec!["map", "connect", "workshop", "workshop", "fence"]
    );
    Ok(())
}

#[test]
fn legacy_discovery_uses_no_map_port_and_preserves_native_budget_and_report() -> Result<()> {
    let config = Config::parse(&configured().to_string())?;
    let winner = capture([15, 15, 2], true)?;
    let mut work = work()?;
    let before = work.bytes;
    let (outcome, events) = scripted(
        &config,
        &[42],
        vec![winner.clone(), winner.clone()],
        vec![],
        &mut work,
    )?;
    let outcome = outcome?;
    assert_eq!(outcome.selected, Some(winner));
    assert_eq!(events, vec!["connect", "workshop", "workshop", "fence"]);
    assert_eq!(before - work.bytes, 4 * CONNECT_BYTES);
    assert!(outcome.report.get("material_approach").is_none());
    assert!(outcome.report.get("approach_source").is_none());
    Ok(())
}

#[test]
fn recovery_never_opens_discovery_ports_even_with_complete_approach_configuration() -> Result<()> {
    let config = Config::parse(&route_config(false)?.to_string())?;
    for mode in [WorkshopMode::Recover, WorkshopMode::Offline] {
        let domain = config.site_search.as_ref().ok_or_else(exhausted)?;
        let mut work = route_work()?;
        let mut contacts = 0;
        let result = scan_with_sources::<Source>(
            &config,
            domain,
            &[42],
            &mut work,
            mode,
            &mut |_, _| Ok(()),
            &mut |_| {
                contacts += 1;
                Err(invalid("Map contacted during recovery"))
            },
            &mut |_| Err(invalid("Workshop contacted during recovery")),
            &|| Ok(()),
        );
        assert!(result.is_err());
        assert_eq!(contacts, 0);
    }
    Ok(())
}

#[test]
fn complete_long_route_witness_survives_bounded_path_output() -> Result<()> {
    let mut value = route_config(false)?;
    value["center"] = json!([5, 16, 2]);
    value["center_extent"] = json!([1, 1, 1]);
    value["approach"]["region_origin"] = json!([0, 0, 2]);
    value["approach"]["region_size"] = json!([64, 20, 1]);
    let config = Config::parse(&value.to_string())?;
    let winner = material_at(42, [5, 16, 2], [2, 2, 2])?;
    let mut map = route_map();
    let mut wall = floor();
    wall.native_tiletype = 2;
    wall.shape = Shape::Wall;
    map.map = MapRegion {
        region: Region {
            origin: [0, 0, 2],
            size: [64, 20, 1],
        },
        cells: vec![Cell::Visible(wall); 64 * 20],
    };
    // Six alternating corridors make a complete >256-step route while each
    // map side remains inside the native 128-tile region limit.
    for y in [2, 4, 6, 8, 10, 12] {
        for x in 2..=60 {
            let index = map.map.region.index([x, y, 2]).ok_or_else(exhausted)?;
            map.map.cells[index] = Cell::Visible(floor());
        }
    }
    for (x, y) in [(60, 3), (2, 5), (60, 7), (2, 9), (60, 11)] {
        let index = map.map.region.index([x, y, 2]).ok_or_else(exhausted)?;
        map.map.cells[index] = Cell::Visible(floor());
    }
    for y in 12..20 {
        for x in 2..=8 {
            let index = map.map.region.index([x, y, 2]).ok_or_else(exhausted)?;
            map.map.cells[index] = Cell::Visible(floor());
        }
    }
    let mut model = Model::new(map.clone(), config.scope, &[], MAX_STEPS, MAX_WORK, || {
        Ok(())
    })?;
    let source = Source::new(vec![])?;
    model.verify(&winner, source.manifest(), || Ok(()))?;
    let whole = model.selected(&winner, || Ok(()))?;
    assert!(whole.path.len() > 256);
    let (outcome, events) = scripted(
        &config,
        &[42],
        vec![winner.clone(), winner],
        vec![Ok(map.clone()), Ok(map)],
        &mut route_work()?,
    )?;
    let outcome = outcome?;
    assert_eq!(
        outcome.report["material_approach"]["path_prefix"]
            .as_array()
            .map(Vec::len),
        Some(256)
    );
    assert_eq!(
        outcome.report["material_approach"]["path_vertex_count"],
        whole.path.len()
    );
    assert_eq!(
        outcome.report["material_approach"]["path_output_complete"],
        false
    );
    assert_eq!(
        outcome.report["material_approach"]["complete_route_verified"],
        true
    );
    assert_eq!(
        outcome.report["material_approach"]["path_witness_covers_complete_path"],
        true
    );
    assert_eq!(
        outcome.report["material_approach"]["path_witness"],
        whole.path_witness.to_hex()
    );
    assert!(outcome.report.to_string().len() <= approach::MAX_REPORT_BYTES);
    assert_eq!(
        events,
        vec!["map", "connect", "workshop", "workshop", "fence", "map"]
    );
    Ok(())
}
