//! Actual native Workshop vectors joined to bounded Map observations. These
//! component checks establish model behavior, never live hauling or admission.
use super::{MAX_STEPS, MAX_WORK, Model, Selection};
use crate::live_map::LiveMapObservation;
use crate::workshop_construction::{WorkshopCapture, rpc::WorkshopManifest};
use dfmcp_core::{DfmcpError, Digest32, ErrorCode, MapCoord, MapCuboid, Result};
use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
use std::collections::{BTreeMap, VecDeque};

const TILE: usize = 94;
const ITEM: usize = 247;
const GROUND: usize = 297;

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::AdapterRejected, message)
}
fn native_bytes() -> Result<Vec<u8>> {
    let text = include_str!("../../../../tests/native/workshop/vectors.json")
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"capture\": \""))
        .and_then(|rest| rest.split('"').next())
        .ok_or_else(|| invalid("native capture vector absent"))?;
    if !text.len().is_multiple_of(2) {
        return Err(invalid("native capture vector has odd hex width"));
    }
    text.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let raw = std::str::from_utf8(pair).map_err(|_| invalid("native vector encoding"))?;
            u8::from_str_radix(raw, 16).map_err(|_| invalid("native vector hex"))
        })
        .collect()
}
fn put_u32(bytes: &mut [u8], at: usize, value: u32) -> Result<()> {
    bytes
        .get_mut(at..at + 4)
        .ok_or_else(|| invalid("native u32 offset"))?
        .copy_from_slice(&value.to_be_bytes());
    Ok(())
}
fn put_u64(bytes: &mut [u8], at: usize, value: u64) -> Result<()> {
    bytes
        .get_mut(at..at + 8)
        .ok_or_else(|| invalid("native u64 offset"))?
        .copy_from_slice(&value.to_be_bytes());
    Ok(())
}
fn point(bytes: &mut [u8], at: usize, position: [u32; 3]) -> Result<()> {
    for (axis, value) in position.into_iter().enumerate() {
        put_u32(bytes, at + axis * 4, value)?;
    }
    Ok(())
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
fn area(min: [i32; 3], max: [i32; 3]) -> MapCuboid {
    MapCuboid {
        min: MapCoord::new(min[0], min[1], min[2]),
        max: MapCoord::new(max[0], max[1], max[2]),
    }
}
fn scope() -> MapCuboid {
    area([0, 0, 0], [63, 63, 7])
}
fn fixture() -> Result<(LiveMapObservation, WorkshopCapture, WorkshopManifest)> {
    let capture = WorkshopCapture::decode(&native_bytes()?)?;
    let region = Region {
        origin: [8, 9, 2],
        size: [14, 14, 1],
    };
    let observation = LiveMapObservation {
        bridge_generation: 91,
        df_version: "53.16".into(),
        dfhack_version: "53.16-r1".into(),
        year: 0,
        year_tick: 12345,
        paused: true,
        site_id: 1,
        world_folder: "region1".into(),
        map_dimensions: [64, 64, 8],
        map: MapRegion {
            region,
            cells: vec![Cell::Visible(floor()); 196],
        },
    };
    let manifest = WorkshopManifest {
        endpoint: "127.0.0.1:5000"
            .parse()
            .map_err(|_| invalid("fixture endpoint"))?,
        fortress: capture.fortress().clone(),
        generation: capture.generation(),
        df_version: observation.df_version.clone(),
        dfhack_version: observation.dfhack_version.clone(),
    };
    Ok((observation, capture, manifest))
}
fn cell(map: &mut LiveMapObservation, position: [u32; 3], value: Cell) -> Result<()> {
    let index = map
        .map
        .region
        .index(position)
        .ok_or_else(|| invalid("fixture coordinate"))?;
    map.map.cells[index] = value;
    Ok(())
}
fn edit(
    map: &mut LiveMapObservation,
    position: [u32; 3],
    edit: impl FnOnce(&mut Tile),
) -> Result<()> {
    let index = map
        .map
        .region
        .index(position)
        .ok_or_else(|| invalid("fixture coordinate"))?;
    let Cell::Visible(tile) = &mut map.map.cells[index] else {
        return Err(invalid("fixture tile not visible"));
    };
    edit(tile);
    Ok(())
}
fn selected(
    map: LiveMapObservation,
    capture: &WorkshopCapture,
    manifest: &WorkshopManifest,
    max_steps: u32,
    maximum_work: u64,
) -> Result<Selection> {
    let mut model = Model::new(map, scope(), &[], max_steps, maximum_work, || Ok(()))?;
    model.verify(capture, manifest, || Ok(()))?;
    model.selected(capture, || Ok(()))
}
fn optional(
    map: LiveMapObservation,
    capture: &WorkshopCapture,
    manifest: &WorkshopManifest,
    max_steps: u32,
) -> Result<Option<Selection>> {
    let mut model = Model::new(map, scope(), &[], max_steps, MAX_WORK, || Ok(()))?;
    model.verify(capture, manifest, || Ok(()))?;
    if model.blocker(capture, || Ok(()))?.is_some() {
        Ok(None)
    } else {
        model.selected(capture, || Ok(())).map(Some)
    }
}
fn stances(center: [u32; 3]) -> Vec<[u32; 3]> {
    let [x, y, z] = center;
    (0..3)
        .flat_map(|d| {
            [
                [x - 2, y - 1 + d, z],
                [x + 2, y - 1 + d, z],
                [x - 1 + d, y - 2, z],
                [x - 1 + d, y + 2, z],
            ]
        })
        .collect()
}
fn oracle_path_hash(route: &Selection) -> Digest32 {
    let mut bytes = b"dfmcp-workshop-material-approach-rust/1\0".to_vec();
    for digest in [
        route.policy_digest,
        route.map_source_digest,
        route.map_payload_digest,
        route.workshop_source_digest,
        route.workshop_witness,
    ] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    bytes.extend_from_slice(&route.item_id.to_be_bytes());
    for point in [route.item_position, route.center, route.stance] {
        for value in point {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    bytes.extend_from_slice(&route.steps.to_be_bytes());
    bytes.extend_from_slice(&(route.path.len() as u32).to_be_bytes());
    for point in &route.path {
        for value in point {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    Digest32::of_bytes(&bytes)
}
fn assert_path(route: &Selection, capture: &WorkshopCapture) {
    assert_eq!(route.path.len(), route.steps as usize + 1);
    assert_eq!(route.path.first(), Some(&route.item_position));
    assert_eq!(route.path.last(), Some(&route.stance));
    assert!(route.path.iter().all(|p| !capture.selection().contains(*p)));
    assert!(stances(route.center).contains(&route.stance));
    for pair in route.path.windows(2) {
        let distance: u32 = (0..3).map(|a| pair[0][a].abs_diff(pair[1][a])).sum();
        assert_eq!(distance, 1);
    }
    assert_eq!(route.path_witness, oracle_path_hash(route));
}

#[test]
fn actual_native_capture_selects_shortest_outer_stance_and_complete_path() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    assert!(capture.eligible());
    assert_ne!(map.bridge_generation, manifest.generation);
    let route = selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(
        (route.item_id, route.steps, route.stance),
        (42, 6, [14, 13, 2])
    );
    assert_eq!(
        route.path,
        vec![
            [10, 11, 2],
            [11, 11, 2],
            [12, 11, 2],
            [13, 11, 2],
            [14, 11, 2],
            [14, 12, 2],
            [14, 13, 2],
        ]
    );
    assert_eq!(route.map_source_digest, map.source_digest()?);
    assert_eq!(
        route.map_payload_digest,
        Digest32::of_bytes(&map.encode_payload()?)
    );
    assert_eq!(route.workshop_witness, capture.witness());
    assert_path(&route, &capture);
    let again = selected(map, &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(route, again);
    Ok(())
}

/// Independent cardinal BFS checks distances without sharing the route engine.
fn oracle(map: &LiveMapObservation, capture: &WorkshopCapture) -> Option<(u32, usize, [u32; 3])> {
    let start = capture.item_position()?;
    let mut distance = BTreeMap::from([(start, 0u32)]);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        let next_distance = distance[&p] + 1;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (x, y) = (p[0] as i32 + dx, p[1] as i32 + dy);
            if x < 0 || y < 0 {
                continue;
            }
            let q = [x as u32, y as u32, p[2]];
            let Some(i) = map.map.region.index(q) else {
                continue;
            };
            if capture.selection().contains(q)
                || distance.contains_key(&q)
                || !matches!(map.map.cells[i], Cell::Visible(t) if t.shape == Shape::Floor)
            {
                continue;
            }
            distance.insert(q, next_distance);
            queue.push_back(q);
        }
    }
    stances(capture.selection().center())
        .into_iter()
        .filter_map(|p| Some((*distance.get(&p)?, map.map.region.index(p)?, p)))
        .min()
}

#[test]
fn obstacle_families_match_independent_shortest_stance_oracle() -> Result<()> {
    let (base, capture, manifest) = fixture()?;
    let walls = [
        [11, 12, 2],
        [12, 12, 2],
        [13, 12, 2],
        [11, 13, 2],
        [12, 13, 2],
        [13, 13, 2],
    ];
    for mask in 0..64 {
        let mut map = base.clone();
        for (bit, &p) in walls.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                edit(&mut map, p, |t| t.shape = Shape::Wall)?;
            }
        }
        let expected = oracle(&map, &capture);
        let actual = optional(map, &capture, &manifest, MAX_STEPS)?;
        assert_eq!(
            actual
                .as_ref()
                .map(|v| (v.steps, base.map.region.index(v.stance), v.stance)),
            expected.map(|(d, i, p)| (d, Some(i), p)),
            "wall mask {mask}"
        );
        if let Some(route) = actual {
            assert_path(&route, &capture);
        }
    }
    Ok(())
}

#[test]
fn unknown_and_unsafe_barriers_never_become_routes() -> Result<()> {
    let (base, capture, manifest) = fixture()?;
    let mut cases = vec![Cell::Unallocated, Cell::Hidden];
    for kind in 0..12 {
        let mut tile = floor();
        match kind {
            0 => tile.shape = Shape::Wall,
            1 => tile.shape = Shape::Ramp,
            2 => tile.shape = Shape::RampTop,
            3 => tile.shape = Shape::Other,
            4 => tile.liquid_depth = 1,
            5 => tile.magma = true,
            6 => tile.temperature_1 = 10081,
            7 => tile.temperature_2 = 10081,
            8 => tile.dig_designation = 1,
            9 => tile.building_occupancy = 1,
            10 => tile.unit_occupancy = 1,
            _ => tile.walkable_region = 0,
        }
        cases.push(Cell::Visible(tile));
    }
    for (kind, replacement) in cases.into_iter().enumerate() {
        let mut map = base.clone();
        for y in 9..=22 {
            cell(&mut map, [12, y, 2], replacement)?;
        }
        let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        let coverage = model.coverage();
        assert_eq!(coverage.tiles, 196);
        assert_eq!(
            (coverage.hidden, coverage.missing),
            (
                if kind == 1 { 14 } else { 0 },
                if kind == 0 { 14 } else { 0 }
            )
        );
        assert_eq!(coverage.modeled_route_tiles, 182);
        model.verify(&capture, &manifest, || Ok(()))?;
        assert_eq!(
            model.blocker(&capture, || Ok(()))?,
            Some("no_observed_material_approach_within_limit"),
            "barrier {kind}"
        );
        assert!(model.selected(&capture, || Ok(())).is_err());
    }
    Ok(())
}

#[test]
fn a_constrained_stance_keeps_every_path_vertex_outside_the_complete_footprint() -> Result<()> {
    let (mut map, _, manifest) = fixture()?;
    let mut bytes = native_bytes()?;
    point(&mut bytes, ITEM + 1, [18, 15, 2])?;
    let capture = WorkshopCapture::decode(&bytes)?;
    // Leave only the west stance. All nine native footprint floor cells remain
    // ready, but the complete returned path must go around their outside ring.
    for p in stances(capture.selection().center()) {
        if p != [13, 15, 2] {
            edit(&mut map, p, |t| t.shape = Shape::Wall)?;
        }
    }
    let route = selected(map, &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(route.stance, [13, 15, 2]);
    assert_eq!(route.steps, 13);
    assert_path(&route, &capture);
    Ok(())
}

#[test]
fn scope_and_protected_cuboids_remove_otherwise_available_detours() -> Result<()> {
    let (base, capture, manifest) = fixture()?;
    let protected = [area([12, 9, 2], [12, 22, 2])];
    let mut model = Model::new(
        base.clone(),
        scope(),
        &protected,
        MAX_STEPS,
        MAX_WORK,
        || Ok(()),
    )?;
    model.verify(&capture, &manifest, || Ok(()))?;
    assert!(model.blocker(&capture, || Ok(()))?.is_some());

    let mut map = base;
    for y in 10..=20 {
        edit(&mut map, [12, y, 2], |t| t.shape = Shape::Wall)?;
    }
    assert!(optional(map.clone(), &capture, &manifest, MAX_STEPS)?.is_some());
    let mut model = Model::new(
        map,
        area([8, 10, 2], [21, 20, 2]),
        &[],
        MAX_STEPS,
        MAX_WORK,
        || Ok(()),
    )?;
    model.verify(&capture, &manifest, || Ok(()))?;
    assert!(model.blocker(&capture, || Ok(()))?.is_some());
    Ok(())
}

#[test]
fn stairs_require_matching_direction_in_both_travel_directions() -> Result<()> {
    let (mut map, _, manifest) = fixture()?;
    map.map.region.size[2] = 2;
    map.map.cells.resize(392, Cell::Visible(floor()));
    let mut bytes = native_bytes()?;
    put_u32(&mut bytes, 90, 3)?;
    let upper = WorkshopCapture::decode(&bytes)?;
    assert!(optional(map.clone(), &upper, &manifest, MAX_STEPS)?.is_none());
    edit(&mut map, [12, 11, 2], |t| t.shape = Shape::StairUp)?;
    edit(&mut map, [12, 11, 3], |t| t.shape = Shape::StairUp)?;
    assert!(optional(map.clone(), &upper, &manifest, MAX_STEPS)?.is_none());
    edit(&mut map, [12, 11, 3], |t| t.shape = Shape::StairDown)?;
    let up = selected(map.clone(), &upper, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(up.steps, 7);
    assert!(up.path.windows(2).any(|p| p == [[12, 11, 2], [12, 11, 3]]));
    assert_path(&up, &upper);

    put_u32(&mut bytes, 90, 2)?;
    put_u32(&mut bytes, ITEM + 9, 3)?;
    let lower = WorkshopCapture::decode(&bytes)?;
    let down = selected(map, &lower, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(down.steps, 7);
    assert!(
        down.path
            .windows(2)
            .any(|p| p == [[12, 11, 3], [12, 11, 2]])
    );
    assert_path(&down, &lower);
    Ok(())
}

#[test]
fn inclusive_step_limit_and_zero_step_approach_are_exact() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    assert!(optional(map.clone(), &capture, &manifest, 5)?.is_none());
    assert_eq!(
        selected(map.clone(), &capture, &manifest, 6, MAX_WORK)?.steps,
        6
    );
    let mut bytes = native_bytes()?;
    point(&mut bytes, ITEM + 1, [13, 15, 2])?;
    let adjacent = WorkshopCapture::decode(&bytes)?;
    let route = selected(map, &adjacent, &manifest, 0, MAX_WORK)?;
    assert_eq!(route.path, vec![[13, 15, 2]]);
    assert_eq!(route.steps, 0);
    assert_path(&route, &adjacent);
    Ok(())
}

#[test]
fn outside_unknown_source_and_missing_stances_have_distinct_blockers() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let mut bytes = native_bytes()?;
    point(&mut bytes, ITEM + 1, [1, 1, 2])?;
    let outside = WorkshopCapture::decode(&bytes)?;
    let mut model = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&outside, &manifest, || Ok(()))?;
    assert_eq!(
        model.blocker(&outside, || Ok(()))?,
        Some("material_outside_route_observation")
    );

    let mut blocked = map.clone();
    edit(&mut blocked, [10, 11, 2], |t| t.walkable_region = 0)?;
    let mut model = Model::new(blocked, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    assert_eq!(
        model.blocker(&capture, || Ok(()))?,
        Some("material_route_start_unestablished")
    );

    let mut blocked = map;
    for p in stances(capture.selection().center()) {
        edit(&mut blocked, p, |t| t.shape = Shape::Wall)?;
    }
    let mut model = Model::new(blocked, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    assert_eq!(
        model.blocker(&capture, || Ok(()))?,
        Some("workshop_approach_unestablished")
    );
    Ok(())
}

#[test]
fn native_footprint_order_and_every_shared_field_are_joined_exactly() -> Result<()> {
    let (mut map, _, manifest) = fixture()?;
    let mut bytes = native_bytes()?;
    for index in 0..9 {
        let tiletype = 20 + index as u32;
        put_u32(&mut bytes, TILE + 17 * index + 1, tiletype)?;
        edit(
            &mut map,
            [14 + index as u32 % 3, 14 + index as u32 / 3, 2],
            |t| t.native_tiletype = tiletype,
        )?;
    }
    let capture = WorkshopCapture::decode(&bytes)?;
    assert!(selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK).is_ok());
    for field in 0..5 {
        for p in [[14, 14, 2], [16, 16, 2], [10, 11, 2]] {
            let mut mismatch = map.clone();
            edit(&mut mismatch, p, |t| match field {
                0 => t.native_tiletype += 100,
                1 => t.shape = Shape::StairUp,
                2 => t.liquid_depth = 1,
                3 => t.dig_designation = 1,
                _ => t.building_occupancy = 1,
            })?;
            let mut model = Model::new(mismatch, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
            assert!(
                model.verify(&capture, &manifest, || Ok(())).is_err(),
                "field {field}, {p:?}"
            );
        }
    }
    for i in 0..17 {
        bytes.swap(TILE + i, TILE + 8 * 17 + i);
    }
    let swapped = WorkshopCapture::decode(&bytes)?;
    let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    assert!(model.verify(&swapped, &manifest, || Ok(())).is_err());
    Ok(())
}

#[test]
fn coherent_unknown_native_cells_stay_unknown_and_cannot_be_selected() -> Result<()> {
    let (base, _, manifest) = fixture()?;
    for (tag, unknown) in [(0, Cell::Unallocated), (1, Cell::Hidden)] {
        let mut map = base.clone();
        cell(&mut map, [14, 14, 2], unknown)?;
        let mut bytes = native_bytes()?;
        bytes.splice(TILE..TILE + 17, [tag]);
        let capture = WorkshopCapture::decode(&bytes)?;
        assert!(!capture.eligible());
        let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        model.verify(&capture, &manifest, || Ok(()))?;
        assert_eq!(model.coverage().hidden + model.coverage().missing, 1);
        assert!(model.blocker(&capture, || Ok(())).is_err());
        assert!(model.selected(&capture, || Ok(())).is_err());
    }
    // Native visible-item evidence requires visible ground; an impossible
    // mixed-presence record must fail before the route model can receive it.
    for tag in [0, 1] {
        let mut bytes = native_bytes()?;
        bytes.splice(GROUND..GROUND + 17, [tag]);
        assert!(WorkshopCapture::decode(&bytes).is_err());
    }
    Ok(())
}

#[test]
fn source_frontier_and_manifest_disagreement_fail_closed() -> Result<()> {
    let (base, capture, manifest) = fixture()?;
    for change in 0..6 {
        let mut map = base.clone();
        match change {
            0 => map.year_tick += 1,
            1 => map.world_folder = "region2".into(),
            2 => map.site_id = 2,
            3 => map.map_dimensions[0] = 65,
            4 => map.df_version = "other-df".into(),
            _ => map.dfhack_version = "other-dfhack".into(),
        }
        let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        assert!(
            model.verify(&capture, &manifest, || Ok(())).is_err(),
            "source change {change}"
        );
    }
    for change in 0..6 {
        let mut wrong = manifest.clone();
        match change {
            0 => wrong.generation += 1,
            1 => wrong.df_version = "other-df".into(),
            2 => wrong.dfhack_version = "other-dfhack".into(),
            3 => wrong.endpoint = "192.0.2.1:5000".parse().map_err(|_| invalid("endpoint"))?,
            4 => wrong.endpoint = "127.0.0.1:0".parse().map_err(|_| invalid("endpoint"))?,
            _ => {
                let mut bytes = native_bytes()?;
                put_u32(&mut bytes, 32, 2)?;
                wrong.fortress = WorkshopCapture::decode(&bytes)?.fortress().clone();
            }
        }
        let mut model = Model::new(base.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        assert!(
            model.verify(&capture, &wrong, || Ok(())).is_err(),
            "manifest change {change}"
        );
    }
    let mut running = base;
    running.paused = false;
    assert!(Model::new(running, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(())).is_err());
    Ok(())
}

#[test]
fn failed_verification_withdraws_a_previously_computed_candidate() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    let original = model.selected(&capture, || Ok(()))?;
    let mut wrong = manifest.clone();
    wrong.generation += 1;
    assert!(model.verify(&capture, &wrong, || Ok(())).is_err());
    assert!(model.selected(&capture, || Ok(())).is_err());
    model.verify(&capture, &manifest, || Ok(()))?;
    let renewed = model.selected(&capture, || Ok(()))?;
    assert_eq!(renewed.path_witness, original.path_witness);
    assert!(renewed.work_units > original.work_units);
    Ok(())
}

#[test]
fn witnesses_bind_complete_native_records_and_independent_source_identity() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let original = selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    // These all leave the route and material position unchanged.
    for change in 0..7 {
        let mut bytes = native_bytes()?;
        let mut pinned = manifest.clone();
        match change {
            0 => {
                put_u64(&mut bytes, 8, 8)?;
                pinned.generation = 8;
            }
            1 => put_u64(&mut bytes, 16, 1)?,
            2 => put_u32(&mut bytes, 78, 43)?,
            3 => put_u32(&mut bytes, 274, 164)?,
            4 => put_u32(&mut bytes, 278, 1)?,
            5 => put_u32(&mut bytes, 316, 4)?,
            _ => put_u32(&mut bytes, 48, 71)?,
        }
        let changed = WorkshopCapture::decode(&bytes)?;
        assert!(changed.eligible(), "native mutation {change}");
        let route = selected(map.clone(), &changed, &pinned, MAX_STEPS, MAX_WORK)?;
        assert_eq!(route.path, original.path);
        assert_ne!(route.workshop_witness, original.workshop_witness);
        assert_ne!(
            route.workshop_source_digest,
            original.workshop_source_digest
        );
        assert_ne!(route.path_witness, original.path_witness);
    }
    for change in 0..4 {
        let mut changed = map.clone();
        let mut pinned = manifest.clone();
        match change {
            0 => changed.bridge_generation += 1,
            1 => {
                changed.df_version = "53.17".into();
                pinned.df_version = changed.df_version.clone();
            }
            2 => edit(&mut changed, [21, 22, 2], |t| t.traffic = 1)?,
            _ => pinned.endpoint = "127.0.0.1:5001".parse().map_err(|_| invalid("endpoint"))?,
        }
        let route = selected(changed, &capture, &pinned, MAX_STEPS, MAX_WORK)?;
        assert_eq!(route.path, original.path);
        assert_ne!(route.path_witness, original.path_witness);
        if change != 3 {
            assert_ne!(route.map_source_digest, original.map_source_digest);
        } else {
            assert_ne!(
                route.workshop_source_digest,
                original.workshop_source_digest
            );
        }
    }
    Ok(())
}

#[test]
fn policy_witness_canonicalizes_protected_sets_and_excludes_work_allowance() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let a = area([20, 20, 2], [20, 20, 2]);
    let b = area([21, 21, 2], [21, 21, 2]);
    let mut digests = Vec::new();
    for protected in [vec![a, b], vec![b, a, a]] {
        let mut model = Model::new(
            map.clone(),
            scope(),
            &protected,
            MAX_STEPS,
            MAX_WORK,
            || Ok(()),
        )?;
        model.verify(&capture, &manifest, || Ok(()))?;
        digests.push(model.selected(&capture, || Ok(()))?.path_witness);
    }
    assert_eq!(digests[0], digests[1]);
    let plain = selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_ne!(digests[0], plain.path_witness);
    let fewer_steps = selected(map.clone(), &capture, &manifest, 100, MAX_WORK)?;
    assert_eq!(plain.path, fewer_steps.path);
    assert_ne!(plain.policy_digest, fewer_steps.policy_digest);
    let adequate = selected(map, &capture, &manifest, MAX_STEPS, plain.work_units)?;
    assert_eq!(adequate.path_witness, plain.path_witness);
    Ok(())
}

#[test]
fn work_bound_is_cumulative_and_has_an_exact_success_boundary() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let route = selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(
        selected(
            map.clone(),
            &capture,
            &manifest,
            MAX_STEPS,
            route.work_units
        )?
        .path_witness,
        route.path_witness
    );
    let short = selected(
        map.clone(),
        &capture,
        &manifest,
        MAX_STEPS,
        route.work_units - 1,
    );
    assert!(matches!(short, Err(error) if error.code == ErrorCode::BudgetExceeded));
    let mut model = Model::new(map, scope(), &[], MAX_STEPS, route.work_units, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    model.selected(&capture, || Ok(()))?;
    let mut bytes = native_bytes()?;
    put_u32(&mut bytes, 78, 43)?;
    let next_item = WorkshopCapture::decode(&bytes)?;
    assert!(matches!(model.verify(&next_item, &manifest, || Ok(())),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    assert!(matches!(model.selected(&capture, || Ok(())),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    Ok(())
}

#[test]
fn a_failed_flood_cannot_renew_its_original_allowance() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let mut probe = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    probe.verify(&capture, &manifest, || Ok(()))?;
    // Pay setup and flood initialization, but leave too little to expand a
    // complete connected region. This is an algorithm allowance, not a timer.
    let allowance = probe.work_units()
        + capture.canonical_bytes().len() as u64
        + 32
        + 2 * map.map.cells.len() as u64
        + 9
        + 12
        + map.map.cells.len() as u64
        + 20;
    let mut model = Model::new(map, scope(), &[], MAX_STEPS, allowance, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    assert!(matches!(model.blocker(&capture, || Ok(())),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    assert!(model.work_units() >= allowance);
    assert!(matches!(model.blocker(&capture, || Ok(())),
        Err(error) if error.code == ErrorCode::BudgetExceeded));
    Ok(())
}

#[test]
fn invalid_bounds_and_policy_regions_are_rejected_before_route_search() -> Result<()> {
    let (map, _, _) = fixture()?;
    for (steps, work) in [
        (MAX_STEPS + 1, MAX_WORK),
        (MAX_STEPS, 0),
        (MAX_STEPS, MAX_WORK + 1),
    ] {
        assert!(Model::new(map.clone(), scope(), &[], steps, work, || Ok(())).is_err());
    }
    assert!(
        Model::new(
            map.clone(),
            area([-1, 0, 0], [63, 63, 7]),
            &[],
            MAX_STEPS,
            MAX_WORK,
            || Ok(())
        )
        .is_err()
    );
    assert!(
        Model::new(
            map.clone(),
            scope(),
            &[area([0, 0, 0], [64, 63, 7])],
            MAX_STEPS,
            MAX_WORK,
            || Ok(())
        )
        .is_err()
    );
    assert!(
        Model::new(
            map.clone(),
            scope(),
            &vec![scope(); 33],
            MAX_STEPS,
            MAX_WORK,
            || Ok(())
        )
        .is_err()
    );
    let mut oversized = map;
    oversized.map.region = Region {
        origin: [0, 0, 0],
        size: [64, 64, 2],
    };
    oversized.map.cells = vec![Cell::Visible(floor()); 8192];
    assert!(Model::new(oversized, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(())).is_err());
    Ok(())
}

#[test]
fn cancellation_preserves_its_error_during_projection_join_and_flood() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let cancelled = || DfmcpError::new(ErrorCode::CancellationRequested, "test cancellation");
    for stop_at in [1, 3, 6] {
        let mut checks = 0;
        let result = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || {
            checks += 1;
            if checks == stop_at {
                Err(cancelled())
            } else {
                Ok(())
            }
        });
        assert!(matches!(result, Err(error) if error.code == ErrorCode::CancellationRequested));
        assert_eq!(checks, stop_at);
    }
    let mut model = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    let mut checks = 0;
    let result = model.verify(&capture, &manifest, || {
        checks += 1;
        if checks == 2 {
            Err(cancelled())
        } else {
            Ok(())
        }
    });
    assert!(matches!(result, Err(error) if error.code == ErrorCode::CancellationRequested));
    assert!(model.selected(&capture, || Ok(())).is_err());

    let mut probe = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    probe.verify(&capture, &manifest, || Ok(()))?;
    let mut count = 0;
    probe.blocker(&capture, || {
        count += 1;
        Ok(())
    })?;
    assert!(count > 10, "the flood must have periodic checkpoints");
    for stop_at in [5, count / 2] {
        let mut model = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        model.verify(&capture, &manifest, || Ok(()))?;
        let mut checks = 0;
        let result = model.blocker(&capture, || {
            checks += 1;
            if checks == stop_at {
                Err(cancelled())
            } else {
                Ok(())
            }
        });
        assert!(matches!(result, Err(error) if error.code == ErrorCode::CancellationRequested));
        assert_eq!(checks, stop_at);
        assert!(
            model.work_units() >= MAX_WORK,
            "partially cancelled flood must not renew work"
        );
    }
    Ok(())
}

#[test]
fn same_source_confirmation_reuses_flood_but_still_charges_full_witness() -> Result<()> {
    let (map, capture, manifest) = fixture()?;
    let mut model = Model::new(map, scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
    model.verify(&capture, &manifest, || Ok(()))?;
    let initial_work = model.work_units();
    let first = model.selected(&capture, || Ok(()))?;
    let first_cost = first.work_units - initial_work;
    model.verify(&capture, &manifest, || Ok(()))?;
    let confirmed_work = model.work_units();
    let again = model.selected(&capture, || Ok(()))?;
    let confirmation_cost = again.work_units - confirmed_work;
    assert_eq!(first.path_witness, again.path_witness);
    assert!(confirmation_cost > capture.canonical_bytes().len() as u64);
    assert!(confirmation_cost < first_cost);
    Ok(())
}

#[test]
fn long_complete_path_extraction_and_witness_remain_cancellable() -> Result<()> {
    let (mut map, _, manifest) = fixture()?;
    let mut wall = floor();
    wall.shape = Shape::Wall;
    map.map = MapRegion {
        region: Region {
            origin: [0, 0, 2],
            size: [64, 9, 1],
        },
        cells: vec![Cell::Visible(wall); 576],
    };
    for y in [1, 3, 5] {
        for x in 1..=60 {
            cell(&mut map, [x, y, 2], Cell::Visible(floor()))?;
        }
    }
    for p in [[60, 2, 2], [1, 4, 2]] {
        cell(&mut map, p, Cell::Visible(floor()))?;
    }
    for y in 6..=8 {
        for x in 57..=59 {
            cell(&mut map, [x, y, 2], Cell::Visible(floor()))?;
        }
    }
    let mut bytes = native_bytes()?;
    point(&mut bytes, 82, [58, 7, 2])?;
    point(&mut bytes, ITEM + 1, [1, 1, 2])?;
    let capture = WorkshopCapture::decode(&bytes)?;
    let route = selected(map.clone(), &capture, &manifest, MAX_STEPS, MAX_WORK)?;
    assert_eq!(route.steps, 178);
    assert_path(&route, &capture);
    // With the flood already retained, checkpoint six is parent traversal at
    // vertex 128 and checkpoint nine is complete-witness encoding at vertex 128.
    for stop_at in [6, 9] {
        let mut model = Model::new(map.clone(), scope(), &[], MAX_STEPS, MAX_WORK, || Ok(()))?;
        model.verify(&capture, &manifest, || Ok(()))?;
        assert!(model.blocker(&capture, || Ok(()))?.is_none());
        let mut checks = 0;
        let result = model.selected(&capture, || {
            checks += 1;
            if checks == stop_at {
                Err(DfmcpError::new(
                    ErrorCode::CancellationRequested,
                    "long path cancelled",
                ))
            } else {
                Ok(())
            }
        });
        assert!(matches!(result, Err(error) if error.code == ErrorCode::CancellationRequested));
        assert_eq!(checks, stop_at);
        // A failed extraction yields no partial witness; a later authorized
        // extraction still reproduces the complete source-bound path.
        let complete = model.selected(&capture, || Ok(()))?;
        assert_eq!(complete.path_witness, route.path_witness);
        assert_eq!(complete.path.len(), 179);
    }
    Ok(())
}
