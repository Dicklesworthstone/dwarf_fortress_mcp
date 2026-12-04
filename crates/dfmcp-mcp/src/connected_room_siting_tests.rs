//! Source and model regressions for bounded complete connected-room selection.

use super::*;
use crate::server::room_provisioning::siting::ConnectedRequest;
use std::cell::Cell;

fn site_value() -> Json {
    let mut room = request_value(false);
    room["room"]["layout"] = json!({
        "template":"dormitory", "origin":[2,6,10], "bed_count":1, "columns":1
    });
    json!({
        "template":"site_connected_room", "version":1,
        "origin_grid":[3,1], "room":room
    })
}

fn prepare_site(
    candidate: &ConnectedRoomRequest,
    snapshot: &WorldSnapshot,
) -> Result<(Intent, Json, PreparedPlan)> {
    let (intent, analysis) = candidate.compile(IntentId::new(992), snapshot, "selected room")?;
    let plan =
        StaticPlanner::default().prepare_laboratory(snapshot, &intent, &context(snapshot))?;
    Ok((intent, analysis, plan))
}

#[test]
fn connected_room_siting_skips_an_occupied_origin_and_executes_the_whole_selected_goal()
-> Result<()> {
    let request = ConnectedRequest::parse(&site_value().to_string())?;
    let mut snapshot = source()?;
    let blocked = MapCoord::new(2, 6, 10);
    snapshot.set_tile_code(blocked, tile_codes::FLOOR)?;
    effects::apply_effect(
        &mut snapshot,
        &Action::Build {
            kind: BuildingKind::Furniture("Door".to_owned()),
            location: blocked,
            footprint: MapCuboid::new(blocked, blocked)?,
            material: MaterialSelector::default(),
        },
        "occupied-first-room-origin",
    )?;
    snapshot.refresh_hash();
    let before = snapshot.clone();
    let ((intent, analysis, plan), site) =
        request.select(|| Ok(()), |candidate| prepare_site(candidate, &snapshot))?;
    assert_eq!(snapshot, before);
    assert_eq!(site["selected_origin"], json!([3, 6, 10]));
    assert_eq!(site["selected_offset"], json!([1, 0]));
    assert_eq!(site["origins_examined"], 2);
    assert_eq!(site["candidate_count"], 3);
    assert_eq!(site["domain_exhausted"], false);
    assert_eq!(site["global_cost_optimality"], false);
    assert_eq!(site["maximum_connected_access_structural_work"], 36_000_000);
    assert_eq!(
        site["selected_room"]["access"],
        site_value()["room"]["access"]
    );
    let selected = ConnectedRoomRequest::parse(&site["selected_room"].to_string())?;
    assert_eq!(
        selected.compile(IntentId::new(992), &snapshot, "selected room")?,
        (intent.clone(), analysis)
    );
    assert_eq!(
        StaticPlanner::default().prepare_laboratory(&snapshot, &intent, &context(&snapshot))?,
        plan
    );
    let (finished, _) = execute(snapshot, &intent)?;
    assert_eq!(
        selected.semantic_goal_truth(&finished)?,
        PredicateTruth::True
    );
    Ok(())
}

#[test]
fn connected_room_siting_preserves_absolute_choices_and_skips_outside_domain_origins() -> Result<()>
{
    let mut raw = site_value();
    raw["origin_grid"] = json!([2, 2]);
    raw["room"]["room"]["layout"]["origin"] = json!([11, 10, 10]);
    raw["room"]["room"]["prerequisites"] = json!({
        "assign_labor":true,
        "workshops":[{"building":"workshop:Carpenters","location":[1,0,10]}]
    });
    let baseline = ConnectedRoomRequest::parse_current(&raw["room"].to_string())?;
    let canonical_baseline: Json = serde_json::from_str(&baseline.canonical_json())
        .map_err(|_| invalid("baseline source was not JSON"))?;
    let request = ConnectedRequest::parse(&raw.to_string())?;
    let calls = Cell::new(0_usize);
    let (chosen, site) = request.select(
        || Ok(()),
        |candidate| {
            calls.set(calls.get() + 1);
            if candidate.siting_origin() == [11, 10, 10] {
                return Err(precondition("first source has no feasible complete route"));
            }
            Ok(candidate.clone())
        },
    )?;
    // x=12 would put the room's far edge outside the unchanged x<=12 domain.
    // It is rejected before the prepare callback, then the next row is tried.
    assert_eq!(calls.get(), 2);
    assert_eq!(site["origins_examined"], 3);
    assert_eq!(site["selected_offset"], json!([0, 1]));
    assert_eq!(chosen.siting_origin(), [11, 11, 10]);
    let canonical: Json = serde_json::from_str(&chosen.canonical_json())
        .map_err(|_| invalid("selected source was not JSON"))?;
    assert_eq!(canonical["access"], raw["room"]["access"]);
    assert_eq!(
        canonical["room"]["prerequisites"],
        canonical_baseline["room"]["prerequisites"]
    );
    assert_eq!(
        chosen,
        ConnectedRoomRequest::parse(&chosen.canonical_json())?
    );
    Ok(())
}

#[test]
fn connected_room_siting_preserves_every_supported_resource_and_stair_generation() -> Result<()> {
    for (outer, inner, resources, stairs) in [
        ("connected_room_v1", "provisioned_room_v1", false, false),
        (
            "connected_room_stairs_v1",
            "provisioned_room_v1",
            false,
            true,
        ),
        (
            "connected_room_resources_v1",
            "provisioned_room_resources_v1",
            true,
            false,
        ),
        (
            "connected_room_stairs_resources_v1",
            "provisioned_room_resources_v1",
            true,
            true,
        ),
        (
            "connected_room_staged_resources_v1",
            "provisioned_room_staged_resources_v1",
            true,
            false,
        ),
        (
            "connected_room_stairs_staged_resources_v2",
            "provisioned_room_staged_resources_v2",
            true,
            true,
        ),
    ] {
        let mut raw = site_value();
        raw["room"]["planner"] = json!(outer);
        raw["room"]["room"]["planner"] = json!(inner);
        if resources {
            raw["room"]["room"]["acquire_resources"] = json!({"assign_labor":true});
        }
        if stairs {
            raw["room"]["room"]["layout"]["origin"] = json!([2, 6, 9]);
            raw["room"]["access"]["region"]["min"] = json!([0, 0, 9]);
        }
        let request = ConnectedRequest::parse(&raw.to_string())?;
        let (chosen, site) = request.select(|| Ok(()), |candidate| Ok(candidate.clone()))?;
        assert_eq!(chosen.planner(), outer);
        assert_eq!(site["selected_room"]["room"]["planner"], inner);
        assert_eq!(site["selected_room"]["access"], raw["room"]["access"]);
        assert_eq!(
            site["selected_room"]["room"]["acquire_resources"],
            raw["room"]["room"]["acquire_resources"]
        );
        assert_eq!(
            chosen,
            ConnectedRoomRequest::parse(&chosen.canonical_json())?
        );
    }
    Ok(())
}

#[test]
fn connected_room_siting_rejects_open_grammars_duplicate_keys_and_oversized_domains() -> Result<()>
{
    let valid = site_value();
    for mutation in 0..9 {
        let mut raw = valid.clone();
        match mutation {
            0 => raw["version"] = json!(3),
            1 => raw["origin_grid"] = json!([0, 1]),
            2 => raw["origin_grid"] = json!([4, 5]),
            3 => raw["origin_grid"] = json!([-1, 1]),
            4 => raw["origin_grid"] = json!([1, 1, 1]),
            5 => raw["allow_partial"] = json!(true),
            6 => raw["room"]["access"]["entry"] = json!(null),
            7 => raw["room"]["access"]["allow_unknown"] = json!(true),
            _ => raw["room"]["room"]["acquire_resources"] = json!(null),
        }
        assert!(
            ConnectedRequest::parse(&raw.to_string()).is_err(),
            "mutation {mutation}"
        );
    }
    let duplicate_origin = valid.to_string().replace(
        "\"origin\":[2,6,10]",
        "\"origin\":[2,6,10],\"origin\":[3,6,10]",
    );
    assert!(ConnectedRequest::parse(&duplicate_origin).is_err());
    let duplicate_permission = valid
        .to_string()
        .replace("\"bed_count\":1", "\"bed_count\":1,\"bed_count\":2");
    assert!(ConnectedRequest::parse(&duplicate_permission).is_err());
    assert!(crate::server::room_provisioning::siting::is_request(
        &valid.to_string()
    ));
    assert!(crate::server::room_provisioning::siting::is_connected_request(&valid.to_string()));
    Ok(())
}

#[test]
fn connected_room_siting_stops_on_hard_failure_and_checks_the_final_failed_attempt() -> Result<()> {
    let request = ConnectedRequest::parse(&site_value().to_string())?;
    for code in [ErrorCode::BudgetExceeded, ErrorCode::CapabilityDenied] {
        let calls = Cell::new(0_usize);
        let result = request.select::<()>(
            || Ok(()),
            |_| {
                calls.set(calls.get() + 1);
                Err(DfmcpError::new(code, "hard failure"))
            },
        );
        assert_eq!(result.err().map(|error| error.code), Some(code));
        assert_eq!(calls.get(), 1);
    }
    let mut raw = site_value();
    raw["origin_grid"] = json!([1, 1]);
    let request = ConnectedRequest::parse(&raw.to_string())?;
    let checks = Cell::new(0_usize);
    let error = request.select::<()>(
        || {
            checks.set(checks.get() + 1);
            if checks.get() == 2 {
                Err(bounds(
                    "shared wall budget expired during the final candidate",
                ))
            } else {
                Ok(())
            }
        },
        |_| Err(precondition("no route")),
    );
    assert_eq!(
        error.err().map(|error| error.code),
        Some(ErrorCode::BudgetExceeded)
    );
    assert_eq!(checks.get(), 2);
    let calls = Cell::new(0_usize);
    let refused = request.select::<()>(
        || Err(bounds("request cancelled before candidate work")),
        |_| {
            calls.set(calls.get() + 1);
            Ok(())
        },
    );
    assert!(refused.is_err());
    assert_eq!(calls.get(), 0);
    Ok(())
}

fn ranked_value() -> Json {
    let mut value = site_value();
    value["version"] = json!(2);
    value
}

fn floor_domain(snapshot: &mut WorldSnapshot) -> Result<()> {
    for y in 0..=12 {
        for x in 0..=12 {
            snapshot.set_tile_code(MapCoord::new(x, y, 10), tile_codes::FLOOR)?;
        }
    }
    snapshot.refresh_hash();
    Ok(())
}

fn ranked_prepare(
    candidate: &ConnectedRoomRequest,
    snapshot: &WorldSnapshot,
) -> Result<((Intent, Json, PreparedPlan), Json)> {
    let prepared = prepare_site(candidate, snapshot)?;
    let analysis = prepared.1.clone();
    Ok((prepared, analysis))
}

#[test]
fn ranked_connected_room_siting_finds_the_cheapest_complete_room_and_executes_it() -> Result<()> {
    let mut snapshot = source()?;
    floor_domain(&mut snapshot)?;
    for y in 6..=7 {
        for x in 2..=3 {
            snapshot.set_tile_code(MapCoord::new(x, y, 10), tile_codes::SOLID_WALL)?;
        }
    }
    snapshot.refresh_hash();
    let before = snapshot.clone();
    let request = ConnectedRequest::parse(&ranked_value().to_string())?;
    assert_eq!(request.version(), 2);
    let ((intent, analysis, plan), site) = request.select_ranked(
        &snapshot,
        || Ok(()),
        |candidate| ranked_prepare(candidate, &snapshot),
    )?;
    assert_eq!(snapshot, before);
    assert_eq!(site["selected_origin"], json!([4, 6, 10]));
    assert_eq!(site["selected_cost"]["new_excavation_tiles"], 0);
    assert_eq!(site["candidate_count"], 3);
    assert_eq!(site["origins_examined"], 3);
    assert_eq!(site["feasible_candidates"], 3);
    assert_eq!(site["rejected_candidates"], 0);
    assert_eq!(site["domain_exhausted"], true);
    assert_eq!(site["domain_cost_optimality"], true);
    assert_eq!(site["global_cost_optimality"], false);
    assert_eq!(site["candidate_costs"][0]["new_excavation_tiles"], 4);
    assert_eq!(site["candidate_costs"][1]["new_excavation_tiles"], 2);
    let selected = ConnectedRoomRequest::parse(&site["selected_room"].to_string())?;
    assert_eq!(
        selected.compile(IntentId::new(992), &snapshot, "selected room")?,
        (intent.clone(), analysis)
    );
    assert_eq!(
        StaticPlanner::default().prepare_laboratory(&snapshot, &intent, &context(&snapshot))?,
        plan
    );
    let legacy = ConnectedRequest::parse(&site_value().to_string())?;
    let (_, legacy_site) =
        legacy.select(|| Ok(()), |candidate| prepare_site(candidate, &snapshot))?;
    assert_eq!(legacy_site["selected_origin"], json!([2, 6, 10]));
    assert_eq!(legacy_site["origins_examined"], 1);
    assert!(legacy_site.get("selected_cost").is_none());
    let (finished, _) = execute(snapshot, &intent)?;
    assert_eq!(
        selected.semantic_goal_truth(&finished)?,
        PredicateTruth::True
    );
    Ok(())
}

#[test]
fn ranked_connected_room_siting_breaks_ties_by_route_then_y_then_x() -> Result<()> {
    let mut snapshot = source()?;
    floor_domain(&mut snapshot)?;
    let mut raw = ranked_value();
    raw["room"]["access"]["entry"] = json!([12, 6, 10]);
    let request = ConnectedRequest::parse(&raw.to_string())?;
    let ((_, analysis, _), report) = request.select_ranked(
        &snapshot,
        || Ok(()),
        |candidate| ranked_prepare(candidate, &snapshot),
    )?;
    assert_eq!(report["selected_origin"], json!([4, 6, 10]));
    // Only the room entrance may join the external access route. The direct
    // eight-edge approach from the east crosses reserved room floor [5,6,10],
    // so the shortest eligible path goes one row north and back: ten edges.
    // Every candidate has this detour; the later x origin still wins on length.
    for (index, edges) in [12, 11, 10].into_iter().enumerate() {
        assert_eq!(report["candidate_costs"][index]["route_edges"], edges);
    }
    let path = route(&analysis)?;
    let reserved = MapCuboid::new(MapCoord::new(4, 6, 10), MapCoord::new(5, 7, 10))?;
    assert_eq!(path.len(), 11);
    assert_eq!(path.first(), Some(&MapCoord::new(12, 6, 10)));
    assert_eq!(path.last(), Some(&MapCoord::new(4, 6, 10)));
    assert!(
        path[..path.len() - 1]
            .iter()
            .all(|at| !reserved.contains(*at))
    );
    assert_eq!(report["selected_cost"]["route_edges"], 10);
    assert_eq!(report["selected_cost"]["new_excavation_tiles"], 0);
    raw = ranked_value();
    raw["origin_grid"] = json!([2, 2]);
    let request = ConnectedRequest::parse(&raw.to_string())?;
    let (_, report) = request.select_ranked(
        &snapshot,
        || Ok(()),
        |candidate| {
            if candidate.siting_origin() == [2, 6, 10] {
                return Err(precondition("the canonical first site is unavailable"));
            }
            ranked_prepare(candidate, &snapshot)
        },
    )?;
    assert_eq!(report["selected_origin"], json!([3, 6, 10]));
    assert_eq!(report["selected_cost"]["route_edges"], 7);
    assert_eq!(report["candidate_costs"][1]["origin"], json!([2, 7, 10]));
    assert_eq!(report["candidate_costs"][1]["route_edges"], 7);
    assert_eq!(report["feasible_candidates"], 3);
    assert_eq!(report["rejected_candidates"], 1);
    Ok(())
}

#[test]
fn ranked_connected_room_siting_counts_overlap_once_and_includes_paired_stair_walls() -> Result<()>
{
    for stairs in [false, true] {
        let snapshot = if stairs {
            crate::lab_world::scenario_snapshot(
                "starter_fortress_multilevel",
                FortressId::new(982),
                false,
            )?
        } else {
            source()?
        };
        let mut raw = ranked_value();
        raw["origin_grid"] = json!([1, 1]);
        if stairs {
            raw["room"]["planner"] = json!("connected_room_stairs_v1");
            raw["room"]["room"]["layout"]["origin"] = json!([2, 6, 9]);
            raw["room"]["room"]["prerequisites"] =
                json!({"assign_labor":true,"workforce":"complete_project_v1"});
            raw["room"]["access"]["region"]["min"] = json!([0, 0, 9]);
        }
        let request = ConnectedRequest::parse(&raw.to_string())?;
        let ((intent, analysis, _), report) = request.select_ranked(
            &snapshot,
            || Ok(()),
            |candidate| ranked_prepare(candidate, &snapshot),
        )?;
        let mut actual = BTreeSet::new();
        let mut new_stairs = BTreeSet::new();
        for step in &intent.requested_actions {
            if let Action::DesignateDig { area, mode } = step.action {
                for at in dfmcp_world::terrain::region_tiles(area) {
                    if snapshot.tile_code_at(at) == Some(tile_codes::SOLID_WALL) {
                        actual.insert(at);
                        if mode == dfmcp_intent::DigMode::UpDownStair {
                            new_stairs.insert(at);
                        }
                    }
                }
            }
        }
        assert_eq!(
            report["selected_cost"]["new_excavation_tiles"],
            actual.len()
        );
        let compiled_route = route(&analysis)?;
        let endpoint = compiled_route
            .last()
            .ok_or_else(|| invalid("missing endpoint"))?;
        assert!(
            actual.contains(endpoint),
            "room and route must overlap in this fixture"
        );
        if stairs {
            assert_eq!(new_stairs.len(), 2);
            assert!(new_stairs.is_subset(&actual));
        }
    }
    Ok(())
}

#[test]
fn ranked_connected_room_siting_charges_complete_geometry_before_resource_stages() -> Result<()> {
    let mut snapshot = crate::lab_world::scenario_snapshot(
        "starter_fortress_resources",
        FortressId::new(983),
        false,
    )?;
    let ledger = effects::stock_ledger(&snapshot).ok_or_else(|| invalid("missing stock ledger"))?;
    let stock = snapshot
        .graph
        .entities
        .get_mut(&ledger)
        .ok_or_else(|| invalid("missing stock ledger"))?;
    stock.fields.insert(
        effects::STOCK_WOOD_FIELD.to_owned(),
        dfmcp_world::Fact::known(
            Value::U64(0),
            snapshot.tick,
            dfmcp_world::FactSource::Derived("dfmcp.lab-scenario/1".to_owned()),
            Digest32::ZERO,
        ),
    );
    snapshot.refresh_hash();
    let original = snapshot.clone();
    for staged in [false, true] {
        let mut raw = ranked_value();
        raw["origin_grid"] = json!([2, 1]);
        raw["room"]["room"]["acquire_resources"] = json!({"assign_labor":true});
        raw["room"]["room"]["prerequisites"] =
            json!({"assign_labor":true,"workforce":"complete_project_v1"});
        if staged {
            raw["room"]["planner"] = json!("connected_room_staged_resources_v2");
            raw["room"]["room"]["planner"] = json!("provisioned_room_staged_resources_v2");
        }
        let request = ConnectedRequest::parse(&raw.to_string())?;
        let ((intent, _, _), report) = request.select_ranked(
            &snapshot,
            || Ok(()),
            |candidate| ranked_prepare(candidate, &snapshot),
        )?;
        assert!(
            intent
                .requested_actions
                .iter()
                .any(|step| matches!(step.action, Action::HarvestResource { .. }))
        );
        assert!(
            !intent
                .requested_actions
                .iter()
                .any(|step| matches!(step.action, Action::DesignateDig { .. }))
        );
        assert!(
            report["selected_cost"]["new_excavation_tiles"]
                .as_u64()
                .is_some_and(|cost| cost > 0)
        );
        assert_eq!(report["feasible_candidates"], 2);
        assert_eq!(
            report["selected_room"]["room"]["acquire_resources"],
            raw["room"]["room"]["acquire_resources"]
        );
        assert_eq!(snapshot, original);
    }
    Ok(())
}

#[test]
fn ranked_connected_room_siting_never_returns_an_earlier_best_after_failure() -> Result<()> {
    let snapshot = source()?;
    let request = ConnectedRequest::parse(&ranked_value().to_string())?;
    for code in [
        ErrorCode::BudgetExceeded,
        ErrorCode::CapabilityDenied,
        ErrorCode::InternalInvariantViolation,
    ] {
        let calls = Cell::new(0_usize);
        let result = request.select_ranked(
            &snapshot,
            || Ok(()),
            |candidate| {
                calls.set(calls.get() + 1);
                if calls.get() == 3 {
                    return Err(DfmcpError::new(code, "last origin could not complete"));
                }
                ranked_prepare(candidate, &snapshot)
            },
        );
        assert_eq!(result.err().map(|error| error.code), Some(code));
        assert_eq!(calls.get(), 3);
    }
    let calls = Cell::new(0_usize);
    let result = request.select_ranked(
        &snapshot,
        || {
            if calls.get() == 3 {
                Err(bounds("last candidate exhausted wall time"))
            } else {
                Ok(())
            }
        },
        |candidate| {
            calls.set(calls.get() + 1);
            ranked_prepare(candidate, &snapshot)
        },
    );
    assert_eq!(
        result.err().map(|error| error.code),
        Some(ErrorCode::BudgetExceeded)
    );
    assert_eq!(calls.get(), 3);
    let result = request.select_ranked::<()>(
        &snapshot,
        || Ok(()),
        |_| Err(precondition("no complete site")),
    );
    assert_eq!(
        result.err().map(|error| error.code),
        Some(ErrorCode::PreconditionsFailed)
    );
    Ok(())
}

#[test]
fn ranked_connected_room_siting_refuses_incomplete_or_corrupt_compiler_costs() -> Result<()> {
    let snapshot = source()?;
    let request = ConnectedRequest::parse(&ranked_value().to_string())?;
    for mutation in 0..5 {
        let result = request.select_ranked(
            &snapshot,
            || Ok(()),
            |candidate| {
                let (prepared, mut analysis) = ranked_prepare(candidate, &snapshot)?;
                if candidate.siting_origin() == [3, 6, 10] {
                    analysis["access"]["route"] = match mutation {
                        0 => Json::Null,
                        1 => json!([]),
                        2 => json!([[0, 2, 10], [0, 2, 10]]),
                        3 => json!([[0, 2, 10], [2, 2, 10]]),
                        _ => json!([[0, 2, 10], [-1, 2, 10]]),
                    };
                }
                Ok((prepared, analysis))
            },
        );
        assert_eq!(
            result.err().map(|error| error.code),
            Some(ErrorCode::InternalInvariantViolation),
            "mutation {mutation}"
        );
    }
    Ok(())
}
