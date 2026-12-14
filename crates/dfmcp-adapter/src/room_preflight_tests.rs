use super::*;
use crate::furniture_handoff::FurnitureRequest;
use crate::room_condition::{MAX_DEFICITS, preflight_with_check};
use crate::room_intent::{RoomIntent, TerrainRequirements};

fn room(region: Region, floors: Vec<[u32; 3]>, walls: Vec<[u32; 3]>) -> Result<RoomIntent> {
    let requested = request(vec![slot("bed", floors[0])]);
    RoomIntent::new(
        FurnitureRequest::new(FOLDER.into(), SITE, requested)?,
        TerrainRequirements::new(region, floors, walls)?,
    )
}

#[test]
fn room_preflight_matches_a_subregion_without_claiming_construction() -> Result<()> {
    let mut map = grid([7, 5, 1]);
    set(&mut map, [5, 4, 0], tile(Shape::Wall));
    let state = published(map, vec![item(1, [1, 1, 0])]);
    let region = Region {
        origin: [3, 3, 0],
        size: [3, 2, 1],
    };
    let intent = room(region, vec![[4, 3, 0], [3, 3, 0]], vec![[5, 4, 0]])?;
    let routes = report(&state, intent.furniture().request());
    assert_eq!(ids(&routes), vec![1]);
    let result = preflight_with_check(
        &state,
        &context(&state),
        &intent,
        routes.map_digest,
        MAX_WORK - routes.work_units,
        &mut || Ok(()),
    )?;
    assert_eq!(result.work_units, 35 + 6 + 3);
    assert_eq!(result.room_intent_digest, intent.digest());
    assert_eq!(result.map_digest, routes.map_digest);
    assert_eq!(result.terrain.floors.matched, 2);
    assert_eq!(result.terrain.walls.matched, 1);
    assert!(result.terrain.terrain_met());
    assert!(!result.terrain.condition_met());
    assert!(!result.terrain.unknown());
    Ok(())
}

#[test]
fn route_eligible_stairs_and_uncaptured_walls_do_not_establish_a_room() -> Result<()> {
    let mut map = grid([4, 2, 1]);
    set(&mut map, [2, 1, 0], tile(Shape::StairUp));
    set(&mut map, [3, 1, 0], Cell::Hidden);
    set(&mut map, [4, 1, 0], Cell::Unallocated);
    let state = published(map, vec![item(1, [1, 1, 0])]);
    let region = Region {
        origin: [2, 1, 0],
        size: [4, 1, 1],
    };
    let intent = room(
        region,
        vec![[2, 1, 0]],
        vec![[5, 1, 0], [4, 1, 0], [3, 1, 0]],
    )?;
    let routes = report(&state, intent.furniture().request());
    assert_eq!(ids(&routes), vec![1]);
    let result = preflight_with_check(
        &state,
        &context(&state),
        &intent,
        routes.map_digest,
        MAX_WORK,
        &mut || Ok(()),
    )?;
    let terrain = result.terrain;
    assert_eq!(terrain.floors.wrong_shape, 1);
    assert_eq!(terrain.walls.hidden, 1);
    assert_eq!(terrain.walls.missing, 2);
    assert!(terrain.unknown());
    assert!(!terrain.terrain_met());
    assert_eq!(terrain.deficit_count(), 4);
    assert_eq!(terrain.deficits[1].position, [3, 1, 0]);
    Ok(())
}

#[test]
fn preflight_refuses_other_maps_anchors_dimensions_authority_and_short_work() -> Result<()> {
    let map = grid([4, 2, 1]);
    let intent = room(map.region, vec![[1, 1, 0]], vec![])?;
    let mut changed = map.clone();
    set(&mut changed, [4, 2, 0], Cell::Hidden);
    let other = published(changed, vec![]);
    let state = published(map, vec![]);
    let c = context(&state);
    let digest = state
        .observation()
        .ok_or_else(|| invalid("missing test map"))?
        .terrain()
        .source_digest()?;
    let run = |ctx: &OperationContext, room: &RoomIntent, pin: Digest32, work: u64| {
        preflight_with_check(&state, ctx, room, pin, work, &mut || Ok(()))
    };
    assert_eq!(run(&c, &intent, digest, 17)?.work_units, 17);
    assert!(matches!(
        run(&c, &intent, digest, 16),
        Err(error) if error.code == ErrorCode::BudgetExceeded
    ));
    let other_digest = other
        .observation()
        .ok_or_else(|| invalid("missing test map"))?
        .terrain()
        .source_digest()?;
    assert!(matches!(
        run(&c, &intent, other_digest, 17),
        Err(error) if error.code == ErrorCode::StaleAnchor
    ));
    let mut stale = c.clone();
    stale.anchor.state_hash = Digest32::of_bytes(b"other");
    assert!(matches!(
        run(&stale, &intent, digest, 17),
        Err(error) if error.code == ErrorCode::StaleAnchor
    ));
    let mut denied = c.clone();
    denied.grants.clear();
    assert!(matches!(
        run(&denied, &intent, digest, 17),
        Err(error) if error.code == ErrorCode::CapabilityDenied
    ));
    let outside = room(
        Region {
            origin: [255, 1, 0],
            size: [2, 1, 1],
        },
        vec![[255, 1, 0]],
        vec![],
    )?;
    assert!(matches!(
        run(&c, &outside, digest, 17),
        Err(error) if error.code == ErrorCode::InvalidRequest
    ));
    Ok(())
}

#[test]
fn full_region_counts_survive_diagnostic_cap_and_cancellation_stops_the_scan() -> Result<()> {
    let mut map = grid([64, 64, 1]);
    let floors = (0..4096).filter_map(|i| map.region.position(i)).collect();
    let intent = room(map.region, floors, vec![])?;
    map.cells.fill(Cell::Hidden);
    let state = published(map, vec![]);
    let digest = state
        .observation()
        .ok_or_else(|| invalid("missing test map"))?
        .terrain()
        .source_digest()?;
    let c = context(&state);
    let full = preflight_with_check(&state, &c, &intent, digest, MAX_WORK, &mut || Ok(()))?;
    assert_eq!(full.terrain.deficit_count(), 4096);
    assert_eq!(full.terrain.floors.hidden, 4096);
    assert_eq!(full.terrain.deficits.len(), MAX_DEFICITS);
    let mut checks = 0;
    let result = preflight_with_check(&state, &c, &intent, digest, MAX_WORK, &mut || {
        checks += 1;
        if checks == 4 {
            return Err(DfmcpError::new(ErrorCode::CancellationRequested, "stop"));
        }
        Ok(())
    });
    assert!(matches!(result, Err(error) if error.code == ErrorCode::CancellationRequested));
    assert_eq!(checks, 4);
    Ok(())
}

#[test]
fn retained_entrance_is_checked_by_default_and_cannot_be_replaced() -> Result<()> {
    let map = grid([4, 3, 1]);
    let state = published(map.clone(), vec![item(1, [1, 1, 0])]);
    let terrain = TerrainRequirements::new(
        map.region,
        (0..map.cells.len())
            .filter_map(|index| map.region.position(index))
            .collect(),
        vec![],
    )?;
    let request =
        FurnitureRequest::new(FOLDER.into(), SITE, request(vec![slot("bed", [4, 3, 0])]))?;
    let room = RoomIntent::with_entrance(request, terrain, [1, 1, 0])?;
    let digest = state
        .observation()
        .ok_or_else(|| invalid("missing test map"))?
        .terrain()
        .source_digest()?;
    let assessment = preflight_with_check(
        &state,
        &context(&state),
        &room,
        digest,
        MAX_WORK,
        &mut || Ok(()),
    )?;
    assert!(
        assessment
            .access
            .as_ref()
            .is_some_and(crate::room_condition::RoomAccess::established)
    );
    assert_eq!(
        assessment.access.as_ref().map(|value| value.entrance),
        room.entrance()
    );
    assert!(matches!(
        crate::room_condition::preflight_with_access_check(
            &state, &context(&state), &room, digest, MAX_WORK, Some([2, 1, 0]), &mut || Ok(())
        ),
        Err(error) if error.code == ErrorCode::InvalidRequest
    ));
    Ok(())
}
