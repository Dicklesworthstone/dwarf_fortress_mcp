//! Source and model regressions for bounded complete connected-room selection.

use super::*;
use crate::room_provisioning::siting::ConnectedRequest;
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
            0 => raw["version"] = json!(2),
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
    assert!(crate::room_provisioning::siting::is_request(
        &valid.to_string()
    ));
    assert!(crate::room_provisioning::siting::is_connected_request(
        &valid.to_string()
    ));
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
