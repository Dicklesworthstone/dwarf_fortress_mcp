use super::super::tests::capture as native_capture;
use super::*;
use dfmcp_world::map_region::{MapRegion, Tile};

const FIRST: [u32; 3] = [13, 15, 2];
const SECOND: [u32; 3] = [24, 15, 2];
const STAGING: [u32; 3] = [28, 15, 2];

fn tile(shape: Shape) -> Tile {
    Tile {
        native_tiletype: if shape == Shape::Wall { 2 } else { 1 },
        shape,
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

fn at(map: &mut LiveMapObservation, point: [u32; 3]) -> Result<&mut Cell> {
    let index = map
        .map
        .region
        .index(point)
        .ok_or_else(|| refused("test map coordinate"))?;
    map.map
        .cells
        .get_mut(index)
        .ok_or_else(|| refused("test map cell"))
}

fn terrain(region: Region, roots: &[[u32; 3]], barrier: bool) -> Result<LiveMapObservation> {
    let source = native_capture()?;
    let mut map = LiveMapObservation {
        bridge_generation: 91,
        df_version: "53.16".into(),
        dfhack_version: "53.16-r1".into(),
        year: (source.tick / 403200) as u32,
        year_tick: (source.tick % 403200) as u32,
        paused: true,
        site_id: source.source.site(),
        world_folder: source.source.folder().to_owned(),
        map_dimensions: source.dimensions,
        map: MapRegion {
            region,
            cells: vec![Cell::Visible(tile(Shape::Floor)); region.volume().map_err(map_error)?],
        },
    };
    for root in roots {
        for point in [*root, [root[0] + 1, root[1], root[2]]] {
            if map.map.region.index(point).is_some() {
                *at(&mut map, point)? = Cell::Visible(tile(Shape::Wall));
            }
        }
    }
    if barrier {
        for z in region.origin[2]..region.origin[2] + region.size[2] {
            for y in region.origin[1]..region.origin[1] + region.size[1] {
                if map.map.region.index([19, y, z]).is_some() {
                    *at(&mut map, [19, y, z])? = Cell::Visible(tile(Shape::Wall));
                }
            }
        }
    }
    map.validate()?;
    Ok(map)
}

fn region() -> Region {
    Region {
        origin: [10, 12, 2],
        size: [20, 7, 1],
    }
}

fn capture_at(root: [u32; 3], map: &LiveMapObservation) -> Result<Capture> {
    let mut capture = native_capture()?;
    let original_root = capture.root;
    let shift = |point: [u32; 3]| -> [u32; 3] {
        std::array::from_fn(|axis| {
            (point[axis] as i64 + i64::from(root[axis]) - i64::from(original_root[axis])) as u32
        })
    };
    capture.root = root;
    capture.designation = shift(capture.designation);
    for cell in &mut capture.cells {
        cell.position = shift(cell.position);
        if let Some(index) = map.map.region.index(cell.position)
            && let Cell::Visible(tile) = map.map.cells[index]
        {
            cell.tile_type = tile.native_tiletype;
            cell.liquid = tile.liquid_depth;
            cell.dig = tile.dig_designation;
            cell.temperature = [tile.temperature_1, tile.temperature_2];
        }
    }
    for worker in &mut capture.workers {
        worker.position = shift(worker.position);
    }
    for tool in &mut capture.tools {
        tool.position = shift(tool.position);
    }
    Capture::decode(&capture.encode())
}

fn binding(capture: &Capture) -> Result<Binding> {
    Ok(Binding {
        endpoint: "127.0.0.1:5000"
            .parse()
            .map_err(|_| refused("test endpoint"))?,
        source: capture.source.clone(),
        generation: capture.generation,
        dimensions: capture.dimensions,
        scope: MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(63, 63, 7))?,
        df_version: "53.16".into(),
        dfhack_version: "53.16-r1".into(),
    })
}

fn model(map: LiveMapObservation, staging: [u32; 3]) -> Result<Model> {
    Model::new(map, staging, &[], MAX_WORK, || Ok(()))
}

#[test]
fn disconnected_first_root_does_not_hide_a_later_complete_route() -> Result<()> {
    let map = terrain(region(), &[FIRST, SECOND], true)?;
    let first = capture_at(FIRST, &map)?;
    let second = capture_at(SECOND, &map)?;
    let mut routes = model(map.clone(), STAGING)?;
    assert_ne!(map.bridge_generation, second.generation);
    routes.verify(&first, &binding(&first)?, || Ok(()))?;
    assert_eq!(
        routes.blocker(&first)?,
        Some("no_observed_staging_approach")
    );
    assert!(routes.selected(&first).is_err());
    let after_first = routes.work_units();
    routes.verify(&second, &binding(&second)?, || Ok(()))?;
    assert_eq!(routes.blocker(&second)?, None);
    let selected = routes.selected(&second)?;
    assert_eq!(selected.designation, [25, 15, 2]);
    assert_eq!(selected.stance, [26, 15, 2]);
    assert_eq!(selected.path, vec![STAGING, [27, 15, 2], [26, 15, 2]]);
    assert_eq!(selected.steps, 2);
    assert_eq!(selected.tree_witness, second.witness());
    assert_eq!(selected.map_source_digest, map.source_digest()?);
    assert_eq!(
        selected.map_payload_digest,
        Digest32::of_bytes(&map.encode_payload()?)
    );
    assert!(selected.work_units > after_first);
    let again = routes.selected(&second)?;
    assert_eq!(again.path_witness, selected.path_witness);
    assert_eq!(again.path, selected.path);
    assert!(again.work_units > selected.work_units);
    assert!(
        routes.blocker(&first).is_err(),
        "only the last verified capture is selectable"
    );
    Ok(())
}

#[test]
fn chopping_side_uses_actual_designation_and_canonical_equal_distance_ties() -> Result<()> {
    let root = [15, 15, 2];
    let map = terrain(region(), &[root], false)?;
    let capture = capture_at(root, &map)?;
    let mut routes = model(map, [14, 15, 2])?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let selected = routes.selected(&capture)?;
    assert_eq!(selected.stance, [16, 14, 2]);
    assert_eq!(selected.steps, 3);
    assert_eq!(
        selected.path,
        vec![[14, 15, 2], [14, 14, 2], [15, 14, 2], [16, 14, 2]]
    );
    assert_ne!(selected.path.last(), Some(&root));
    assert_ne!(
        selected.stance,
        [14, 15, 2],
        "being beside the root is insufficient"
    );
    Ok(())
}

#[test]
fn complementary_stairs_are_required_to_reach_the_chopping_level() -> Result<()> {
    let region = Region {
        origin: [22, 14, 1],
        size: [8, 3, 2],
    };
    let mut map = terrain(region, &[SECOND], false)?;
    *at(&mut map, [28, 15, 1])? = Cell::Visible(tile(Shape::StairUp));
    *at(&mut map, [28, 15, 2])? = Cell::Visible(tile(Shape::StairDown));
    let capture = capture_at(SECOND, &map)?;
    let mut routes = model(map.clone(), [29, 15, 1])?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let selected = routes.selected(&capture)?;
    assert_eq!(
        selected.path,
        vec![
            [29, 15, 1],
            [28, 15, 1],
            [28, 15, 2],
            [27, 15, 2],
            [26, 15, 2]
        ]
    );
    assert_eq!(selected.steps, 4);
    *at(&mut map, [28, 15, 2])? = Cell::Visible(tile(Shape::Floor));
    let mut routes = model(map, [29, 15, 1])?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    assert_eq!(
        routes.blocker(&capture)?,
        Some("no_observed_staging_approach")
    );
    Ok(())
}

fn corridor() -> Result<LiveMapObservation> {
    let mut map = terrain(region(), &[SECOND], false)?;
    map.map.cells.fill(Cell::Visible(tile(Shape::Wall)));
    for x in 26..=28 {
        *at(&mut map, [x, 15, 2])? = Cell::Visible(tile(Shape::Floor));
    }
    Ok(map)
}

#[test]
fn unknown_occupied_hazardous_and_protected_route_cells_cannot_supply_a_path() -> Result<()> {
    let original = corridor()?;
    let capture = capture_at(SECOND, &original)?;
    for variant in 0..10 {
        let mut map = original.clone();
        let mut gate = tile(Shape::Floor);
        *at(&mut map, [27, 15, 2])? = match variant {
            0 => Cell::Hidden,
            1 => Cell::Unallocated,
            2 => {
                gate.unit_occupancy = 1;
                Cell::Visible(gate)
            }
            3 => {
                gate.building_occupancy = 1;
                Cell::Visible(gate)
            }
            4 => {
                gate.temperature_1 = 10081;
                Cell::Visible(gate)
            }
            5 => {
                gate.temperature_2 = 10081;
                Cell::Visible(gate)
            }
            6 => {
                gate.magma = true;
                Cell::Visible(gate)
            }
            7 => {
                gate.liquid_depth = 1;
                Cell::Visible(gate)
            }
            8 => {
                gate.dig_designation = 1;
                Cell::Visible(gate)
            }
            _ => {
                gate.walkable_region = 0;
                Cell::Visible(gate)
            }
        };
        let mut routes = model(map, STAGING)?;
        routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
        assert_eq!(
            routes.blocker(&capture)?,
            Some("no_observed_staging_approach"),
            "variant {variant}"
        );
        assert_eq!(routes.coverage().modeled_route_tiles, 2);
    }
    let gate = MapCoord::new(27, 15, 2);
    let protected = [MapCuboid::new(gate, gate)?];
    let mut routes = Model::new(original, STAGING, &protected, MAX_WORK, || Ok(()))?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    assert_eq!(
        routes.blocker(&capture)?,
        Some("no_observed_staging_approach")
    );
    Ok(())
}

#[test]
fn excluded_staging_and_oversized_or_incomplete_observations_refuse() -> Result<()> {
    for variant in 0..5 {
        let mut map = corridor()?;
        *at(&mut map, STAGING)? = match variant {
            0 => Cell::Hidden,
            1 => Cell::Unallocated,
            2 => Cell::Visible(tile(Shape::Wall)),
            3 => {
                let mut t = tile(Shape::Floor);
                t.unit_occupancy = 1;
                Cell::Visible(t)
            }
            _ => {
                let mut t = tile(Shape::Floor);
                t.dig_designation = 1;
                Cell::Visible(t)
            }
        };
        assert!(model(map, STAGING).is_err());
    }
    let point = MapCoord::new(28, 15, 2);
    assert!(
        Model::new(
            corridor()?,
            STAGING,
            &[MapCuboid::new(point, point)?],
            MAX_WORK,
            || Ok(())
        )
        .is_err()
    );
    assert!(model(corridor()?, [30, 15, 2]).is_err());
    let mut map = corridor()?;
    map.map.cells.pop();
    assert!(model(map, STAGING).is_err());
    let large = terrain(
        Region {
            origin: [0, 0, 0],
            size: [64, 64, 2],
        },
        &[],
        false,
    )?;
    assert!(model(large, [0, 0, 0]).is_err());
    let mut map = corridor()?;
    map.paused = false;
    assert!(model(map, STAGING).is_err());
    let bad = MapCuboid {
        min: MapCoord::new(-1, 0, 0),
        max: MapCoord::new(1, 1, 1),
    };
    assert!(Model::new(corridor()?, STAGING, &[bad], MAX_WORK, || Ok(())).is_err());
    Ok(())
}

#[test]
fn shared_cell_contradictions_refuse_even_before_candidate_selection() -> Result<()> {
    let original = terrain(region(), &[SECOND], false)?;
    let capture = capture_at(SECOND, &original)?;
    for variant in 0..8 {
        let mut map = original.clone();
        let point = if variant == 7 {
            capture.root
        } else {
            capture.cells[0].position
        };
        let Cell::Visible(mut changed) = *at(&mut map, point)? else {
            return Err(refused("test visible tile"));
        };
        *at(&mut map, point)? = match variant {
            0 => Cell::Hidden,
            1 => Cell::Unallocated,
            2 => {
                changed.native_tiletype += 1;
                Cell::Visible(changed)
            }
            3 => {
                changed.liquid_depth = 1;
                Cell::Visible(changed)
            }
            4 => {
                changed.dig_designation = 1;
                Cell::Visible(changed)
            }
            5 => {
                changed.temperature_1 += 1;
                Cell::Visible(changed)
            }
            6 => {
                changed.temperature_2 += 1;
                Cell::Visible(changed)
            }
            _ => {
                changed.shape = Shape::Floor;
                Cell::Visible(changed)
            }
        };
        let mut routes = model(map, STAGING)?;
        assert!(
            routes
                .verify(&capture, &binding(&capture)?, || Ok(()))
                .is_err(),
            "variant {variant}"
        );
        assert!(routes.selected(&capture).is_err());
    }
    // Tree raw occupancy and Map normalized occupancy are deliberately not
    // equated; they encode distinct projections of the shared native object.
    let mut map = original;
    if let Cell::Visible(t) = at(&mut map, capture.cells[0].position)? {
        t.building_occupancy = 1;
    }
    let mut routes = model(map, STAGING)?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    Ok(())
}

#[test]
fn source_mismatch_and_public_projection_tampering_cannot_leave_a_verified_selection() -> Result<()>
{
    let map = terrain(region(), &[SECOND], false)?;
    let original = capture_at(SECOND, &map)?;
    for variant in 0..7 {
        let mut routes = model(map.clone(), STAGING)?;
        routes.verify(&original, &binding(&original)?, || Ok(()))?;
        let mut capture = original.clone();
        let mut source = binding(&capture)?;
        match variant {
            0 => source.df_version.push_str("-changed"),
            1 => source.dfhack_version.push_str("-changed"),
            2 => capture.tick += 1,
            3 => capture.paused = false,
            4 => {
                capture.source =
                    super::super::FortressIdentity::new("other", capture.source.site())?
            }
            5 => capture.dimensions[0] -= 1,
            _ => capture.species += 1,
        }
        if variant != 6 {
            capture = Capture::decode(&capture.encode())?;
        }
        assert!(
            routes.verify(&capture, &source, || Ok(())).is_err(),
            "variant {variant}"
        );
        assert!(routes.selected(&original).is_err());
    }
    let mut routes = model(map, STAGING)?;
    assert!(
        routes.selected(&original).is_err(),
        "must join evidence first"
    );
    routes.verify(&original, &binding(&original)?, || Ok(()))?;
    let mut forged = original;
    forged.designation = forged.root;
    assert!(
        routes.blocker(&forged).is_err(),
        "post-verification fields cannot override exact bytes"
    );
    Ok(())
}

#[test]
fn designation_outside_explicit_map_is_a_named_model_blocker() -> Result<()> {
    let region = Region {
        origin: [12, 14, 2],
        size: [4, 3, 1],
    };
    let root = [15, 15, 2];
    let map = terrain(region, &[root], false)?;
    let capture = capture_at(root, &map)?;
    let mut routes = model(map, [13, 15, 2])?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    assert_eq!(
        routes.blocker(&capture)?,
        Some("tree_chopping_target_outside_route_observation")
    );
    assert!(routes.selected(&capture).is_err());
    Ok(())
}

#[test]
fn lifetime_work_ceiling_and_interrupted_joins_never_become_negative_pages() -> Result<()> {
    let map = terrain(region(), &[SECOND], false)?;
    let capture = capture_at(SECOND, &map)?;
    let mut reference = model(map.clone(), STAGING)?;
    reference.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let ceiling = reference.work_units();
    let mut bounded = Model::new(map.clone(), STAGING, &[], ceiling, || Ok(()))?;
    bounded.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let error = bounded
        .verify(&capture, &binding(&capture)?, || Ok(()))
        .err()
        .ok_or_else(|| refused("expected cumulative budget refusal"))?;
    assert_eq!(error.code, ErrorCode::BudgetExceeded);
    assert!(bounded.blocker(&capture).is_err());
    for budget in [0, 1, MAX_WORK + 1] {
        assert!(Model::new(map.clone(), STAGING, &[], budget, || Ok(())).is_err());
    }
    let mut routes = model(map.clone(), STAGING)?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let mut checks = 0;
    assert!(
        routes
            .verify(&capture, &binding(&capture)?, || {
                checks += 1;
                if checks == 2 {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "test interruption",
                    ))
                } else {
                    Ok(())
                }
            })
            .is_err()
    );
    assert!(routes.selected(&capture).is_err());
    assert!(
        Model::new(map, STAGING, &[], MAX_WORK, || {
            Err(DfmcpError::new(
                ErrorCode::CancellationRequested,
                "test interruption",
            ))
        })
        .is_err()
    );
    Ok(())
}

#[test]
fn complete_long_route_is_preserved_without_a_small_path_truncation() -> Result<()> {
    let root = [24, 30, 2];
    let mut map = terrain(
        Region {
            origin: [0, 0, 2],
            size: [64, 32, 1],
        },
        &[],
        false,
    )?;
    map.map_dimensions[0] = 128;
    map.map.region.size[0] = 128;
    map.map.cells = vec![Cell::Visible(tile(Shape::Wall)); MAX_TILES];
    for row in 0..16u32 {
        for x in 1..=126 {
            *at(&mut map, [x, 2 * row, 2])? = Cell::Visible(tile(Shape::Floor));
        }
        if row < 15 {
            let x = if row.is_multiple_of(2) { 126 } else { 1 };
            *at(&mut map, [x, 2 * row + 1, 2])? = Cell::Visible(tile(Shape::Floor));
        }
    }
    for point in [root, [25, 30, 2]] {
        *at(&mut map, point)? = Cell::Visible(tile(Shape::Wall));
    }
    let mut capture = capture_at(root, &map)?;
    capture.dimensions = map.map_dimensions;
    let capture = Capture::decode(&capture.encode())?;
    let mut routes = model(map, [1, 0, 2])?;
    routes.verify(&capture, &binding(&capture)?, || Ok(()))?;
    let selection = routes.selected(&capture)?;
    assert_eq!(selection.stance, [26, 30, 2]);
    assert_eq!(selection.steps, 2005);
    assert_eq!(selection.path.len(), 2006);
    assert_eq!(selection.path.first(), Some(&[1, 0, 2]));
    assert_eq!(selection.path.last(), Some(&selection.stance));
    for pair in selection.path.windows(2) {
        let distance: u32 = (0..3)
            .map(|axis| pair[0][axis].abs_diff(pair[1][axis]))
            .sum();
        assert_eq!(distance, 1);
    }
    Ok(())
}
