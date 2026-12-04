//! Independent complete-domain oracle: coordinate sets, a separate BFS and
//! exhaustive legal rectangle origins. Expected answers do not call the
//! production route, candidate, region-index or ranking helpers.

use super::*;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, Digest32, FortressId, GameTick, ObservationCursor, RequestId,
    SessionId, StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::{Region, Tile};
use std::collections::VecDeque;

type Point = [u32; 3];
type Expected = ([u32; 5], Point, u32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    Floor,
    Wall,
    Up,
    Down,
    Other,
}

#[derive(Clone)]
struct Scene {
    origin: Point,
    size: Point,
    ground: BTreeMap<Point, Ground>,
}

impl Scene {
    fn new(origin: Point, size: Point) -> Self {
        let mut ground = BTreeMap::new();
        for z in origin[2]..origin[2] + size[2] {
            for y in origin[1]..origin[1] + size[1] {
                for x in origin[0]..origin[0] + size[0] {
                    ground.insert([x, y, z], Ground::Floor);
                }
            }
        }
        Self {
            origin,
            size,
            ground,
        }
    }

    fn paint(&mut self, origin: Point, size: Point, value: Ground) {
        for z in origin[2]..origin[2] + size[2] {
            for y in origin[1]..origin[1] + size[1] {
                for x in origin[0]..origin[0] + size[0] {
                    assert!(self.ground.insert([x, y, z], value).is_some());
                }
            }
        }
    }

    fn map(&self) -> Result<MapRegion> {
        let mut cells = Vec::new();
        for z in self.origin[2]..self.origin[2] + self.size[2] {
            for y in self.origin[1]..self.origin[1] + self.size[1] {
                for x in self.origin[0]..self.origin[0] + self.size[0] {
                    let ground = self
                        .ground
                        .get(&[x, y, z])
                        .ok_or_else(|| invalid("incomplete independent fixture"))?;
                    let shape = match ground {
                        Ground::Floor => Shape::Floor,
                        Ground::Wall => Shape::Wall,
                        Ground::Up => Shape::StairUp,
                        Ground::Down => Shape::StairDown,
                        Ground::Other => Shape::Other,
                    };
                    cells.push(Cell::Visible(Tile {
                        native_tiletype: 1,
                        shape,
                        liquid_depth: 0,
                        magma: false,
                        traffic: 0,
                        dig_designation: 0,
                        building_occupancy: 0,
                        unit_occupancy: 0,
                        walkable_region: u32::from(matches!(
                            ground,
                            Ground::Floor | Ground::Up | Ground::Down
                        )),
                        temperature_1: 10015,
                        temperature_2: 10015,
                    }));
                }
            }
        }
        Ok(MapRegion {
            region: Region {
                origin: self.origin,
                size: self.size,
            },
            cells,
        })
    }
}

fn policy() -> DiscoveryPolicy {
    DiscoveryPolicy {
        scope: MapCuboid {
            min: MapCoord::new(0, 0, 0),
            max: MapCoord::new(63, 63, 7),
        },
        protected: Vec::new(),
    }
}

fn context() -> OperationContext {
    OperationContext {
        session_id: SessionId::new(9),
        request_id: RequestId::new(10),
        anchor: StateAnchor {
            fortress_id: FortressId::new(1),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(100),
            state_hash: Digest32::of_bytes(b"independent ranked mining source"),
        },
        budget: WorkBudget {
            max_bytes: 1024 * 1024 * 1024,
            max_entities: 32768,
            max_actions: 1,
            max_wall_millis: 60000,
            max_output_tokens: 32768,
            max_game_ticks: 0,
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                max_risk: RiskTier::ReadOnly,
                scope: CapabilityScope::default(),
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    }
}

fn request(width: u32, height: u32, limit: usize) -> RankedDiscoveryRequest {
    RankedDiscoveryRequest {
        width,
        height,
        rank_offset: 0,
        limit,
        max_origins: 4096,
    }
}

fn contains(area: MapCuboid, point: Point) -> bool {
    let [x, y, z] = point.map(|v| v as i32);
    area.min.x <= x
        && x <= area.max.x
        && area.min.y <= y
        && y <= area.max.y
        && area.min.z <= z
        && z <= area.max.z
}

fn overlaps(area: MapCuboid, low: Point, high: Point) -> bool {
    let [x0, y0, z0] = low.map(|v| v as i32);
    let [x1, y1, z1] = high.map(|v| v as i32);
    area.min.x <= x1
        && x0 <= area.max.x
        && area.min.y <= y1
        && y0 <= area.max.y
        && area.min.z <= z1
        && z0 <= area.max.z
}

fn oracle(
    scene: &Scene,
    root: Point,
    jobs: &[MapCoord],
    p: &DiscoveryPolicy,
    width: u32,
    height: u32,
) -> Vec<Expected> {
    let occupied: BTreeSet<_> = jobs
        .iter()
        .map(|p| [p.x as u32, p.y as u32, p.z as u32])
        .collect();
    let route: BTreeSet<_> = scene
        .ground
        .iter()
        .filter_map(|(&point, ground)| {
            (matches!(ground, Ground::Floor | Ground::Up | Ground::Down)
                && contains(p.scope, point)
                && !p.protected.iter().any(|&a| contains(a, point))
                && !occupied.contains(&point))
            .then_some(point)
        })
        .collect();
    assert!(route.contains(&root));
    let mut distance = BTreeMap::from([(root, 0u32)]);
    let mut pending = VecDeque::from([root]);
    while let Some(point) = pending.pop_front() {
        let [x, y, z] = point;
        let mut neighbors = Vec::new();
        if let Some(v) = x.checked_sub(1) {
            neighbors.push([v, y, z]);
        }
        neighbors.push([x + 1, y, z]);
        if let Some(v) = y.checked_sub(1) {
            neighbors.push([x, v, z]);
        }
        neighbors.push([x, y + 1, z]);
        if scene.ground.get(&point) == Some(&Ground::Up)
            && scene.ground.get(&[x, y, z + 1]) == Some(&Ground::Down)
        {
            neighbors.push([x, y, z + 1]);
        }
        if let Some(v) = z.checked_sub(1) {
            if scene.ground.get(&point) == Some(&Ground::Down)
                && scene.ground.get(&[x, y, v]) == Some(&Ground::Up)
            {
                neighbors.push([x, y, v]);
            }
        }
        let next_distance = distance[&point] + 1;
        for next in neighbors {
            if route.contains(&next) && !distance.contains_key(&next) {
                distance.insert(next, next_distance);
                pending.push_back(next);
            }
        }
    }
    let [ox, oy, oz] = scene.origin;
    let [sx, sy, sz] = scene.size;
    if sx < width + 2 || sy < height + 2 || sz < 3 {
        return Vec::new();
    }
    let mut expected = Vec::new();
    for z in oz + 1..oz + sz - 1 {
        for y in oy + 1..oy + sy - height {
            for x in ox + 1..ox + sx - width {
                let low = [x / 16 * 16, y / 16 * 16, z];
                let high = [
                    (x + width - 1) / 16 * 16 + 15,
                    (y + height - 1) / 16 * 16 + 15,
                    z,
                ];
                if !contains(p.scope, [x - 1, y - 1, z - 1])
                    || !contains(p.scope, [x + width, y + height, z + 1])
                    || !contains(p.scope, low)
                    || !contains(p.scope, high)
                    || p.protected.iter().any(|&a| overlaps(a, low, high))
                {
                    continue;
                }
                if (y..y + height).any(|py| {
                    (x..x + width).any(|px| {
                        scene.ground.get(&[px, py, z]) != Some(&Ground::Wall)
                            || occupied.contains(&[px, py, z])
                    })
                }) {
                    continue;
                }
                let mut sides = Vec::new();
                for px in x..x + width {
                    sides.extend([[px, y - 1, z], [px, y + height, z]]);
                }
                for py in y..y + height {
                    sides.extend([[x - 1, py, z], [x + width, py, z]]);
                }
                let best = sides
                    .into_iter()
                    .filter_map(|stance| {
                        distance
                            .get(&stance)
                            .map(|&steps| ((steps, stance[1], stance[0]), stance))
                    })
                    .min();
                if let Some(((steps, _, _), stance)) = best {
                    expected.push(([x, y, z, width, height], stance, steps));
                }
            }
        }
    }
    expected.sort_by_key(|(target, _, steps)| (*steps, target[2], target[1], target[0]));
    expected
}

fn actual(page: &RankedDiscoveryPage) -> Result<Vec<Expected>> {
    page.candidates
        .iter()
        .map(|region| {
            let target = region.coordinates();
            let &(stance, steps) = page
                .approaches
                .get(&target)
                .ok_or_else(|| invalid("ranked candidate lost its approach"))?;
            Ok((target, stance, steps))
        })
        .collect()
}

fn check_pages(
    scene: &Scene,
    root: Point,
    jobs: &[MapCoord],
    p: &DiscoveryPolicy,
    width: u32,
    height: u32,
) -> Result<Vec<Expected>> {
    let expected = oracle(scene, root, jobs, p, width, height);
    let map = scene.map()?;
    let original = map.clone();
    let total = scene.size[0].saturating_sub(width + 1) as usize
        * scene.size[1].saturating_sub(height + 1) as usize
        * scene.size[2].saturating_sub(2) as usize;
    let mut scan = None;
    for limit in [1, 2, 5, 32] {
        let mut request = request(width, height, limit);
        let mut seen = Vec::new();
        for _ in 0..=expected.len() {
            let page = discover_ranked(&map, jobs, p, request, root, &context(), || Ok(()))?;
            assert_eq!(page.rank_offset, seen.len());
            assert_eq!((page.examined, page.total_origins), (total, total));
            assert_eq!(page.eligible_targets, expected.len());
            assert_eq!(
                page.rejected.values().sum::<usize>() + page.eligible_targets,
                total
            );
            assert_eq!(page.approaches.len(), page.candidates.len());
            assert_ne!(page.scan_witness, Digest32::ZERO);
            if let Some(witness) = scan {
                assert_eq!(page.scan_witness, witness);
            }
            scan = Some(page.scan_witness);
            seen.extend(actual(&page)?);
            let Some(next) = page.next_rank_offset else {
                break;
            };
            assert_eq!(next, seen.len());
            assert!(next > request.rank_offset);
            request.rank_offset = next;
        }
        assert_eq!(seen, expected);
    }
    let empty = discover_ranked(
        &map,
        jobs,
        p,
        RankedDiscoveryRequest {
            rank_offset: expected.len(),
            ..request(width, height, 2)
        },
        root,
        &context(),
        || Ok(()),
    )?;
    assert!(empty.candidates.is_empty());
    assert_eq!((empty.examined, empty.next_rank_offset), (total, None));
    assert_eq!(Some(empty.scan_witness), scan);
    assert_eq!(map, original);
    Ok(expected)
}

#[test]
fn every_small_wall_pattern_and_rectangle_size_matches_independent_complete_rank_pages()
-> Result<()> {
    let root = [1, 1, 1];
    let variables: Vec<_> = (1..=3)
        .flat_map(|y| (1..=3).map(move |x| [x, y, 1]))
        .filter(|p| *p != root)
        .collect();
    let mut cases = 0;
    for mask in 0..256u32 {
        let mut scene = Scene::new([0, 0, 0], [5, 5, 3]);
        for (index, &point) in variables.iter().enumerate() {
            if mask & (1 << index) != 0 {
                scene.paint(point, [1, 1, 1], Ground::Wall);
            }
        }
        for (width, height) in [(1, 1), (2, 2)] {
            check_pages(&scene, root, &[], &policy(), width, height)?;
            cases += 1;
        }
    }
    assert_eq!(cases, 512);
    Ok(())
}

#[test]
fn full_ranking_uses_detours_and_global_coordinate_ties_not_origin_order() -> Result<()> {
    let mut scene = Scene::new([0, 0, 0], [14, 10, 3]);
    let root = [11, 7, 1];
    for point in [[2, 2, 1], [10, 7, 1], [11, 6, 1]] {
        scene.paint(point, [1, 1, 1], Ground::Wall);
    }
    scene.paint([8, 0, 1], [1, 9, 1], Ground::Other);
    let ranked = check_pages(&scene, root, &[], &policy(), 1, 1)?;
    assert_eq!(
        ranked.iter().map(|(p, _, d)| (*p, *d)).collect::<Vec<_>>(),
        vec![
            ([11, 6, 1, 1, 1], 0),
            ([10, 7, 1, 1, 1], 0),
            ([2, 2, 1, 1, 1], 17)
        ]
    );
    let first = discover_from(
        &scene.map()?,
        &[],
        &policy(),
        DiscoveryRequest {
            width: 1,
            height: 1,
            offset: 0,
            limit: 1,
            max_origins: 4096,
        },
        Some(root),
        &context(),
        || Ok(()),
    )?;
    assert_eq!(first.candidates[0].coordinates(), [2, 2, 1, 1, 1]);
    assert_eq!(first.approaches[&[2, 2, 1, 1, 1]].1, 17);
    Ok(())
}

#[test]
fn complementary_stairs_and_z_ties_use_the_complete_three_dimensional_model() -> Result<()> {
    let mut scene = Scene::new([0, 0, 0], [7, 7, 4]);
    let root = [2, 2, 1];
    scene.paint(root, [1, 1, 1], Ground::Up);
    scene.paint([2, 2, 2], [1, 1, 1], Ground::Down);
    scene.paint([4, 2, 1], [1, 1, 1], Ground::Wall);
    scene.paint([3, 2, 2], [1, 1, 1], Ground::Wall);
    let ranked = check_pages(&scene, root, &[], &policy(), 1, 1)?;
    assert_eq!(
        ranked.iter().map(|(p, _, d)| (*p, *d)).collect::<Vec<_>>(),
        vec![([4, 2, 1, 1, 1], 1), ([3, 2, 2, 1, 1], 1)]
    );
    scene.paint([2, 2, 2], [1, 1, 1], Ground::Floor);
    let unmatched = check_pages(&scene, root, &[], &policy(), 1, 1)?;
    assert_eq!(unmatched.len(), 1);
    assert_eq!(unmatched[0].0, [4, 2, 1, 1, 1]);
    Ok(())
}

#[test]
fn maximum_rectangles_crossing_blocks_preserve_protected_writes_and_job_exclusions() -> Result<()> {
    let mut scene = Scene::new([8, 1, 0], [28, 12, 3]);
    let root = [19, 5, 1];
    scene.paint([10, 3, 1], [8, 8, 1], Ground::Wall);
    scene.paint([27, 3, 1], [8, 8, 1], Ground::Wall);
    let ranked = check_pages(&scene, root, &[], &policy(), 8, 8)?;
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].0, [10, 3, 1, 8, 8]);
    let mut protected = policy();
    let point = MapCoord::new(0, 15, 1);
    protected.protected.push(MapCuboid::new(point, point)?);
    let narrowed = check_pages(&scene, root, &[], &protected, 8, 8)?;
    assert_eq!(narrowed.len(), 1);
    assert_eq!(narrowed[0].0, [27, 3, 1, 8, 8]);
    assert!(check_pages(&scene, root, &[MapCoord::new(30, 5, 1)], &protected, 8, 8)?.is_empty());
    Ok(())
}

#[test]
fn nonwinning_candidate_changes_bind_the_scan_even_when_the_first_page_is_identical() -> Result<()>
{
    let mut scene = Scene::new([0, 0, 0], [12, 8, 3]);
    let root = [9, 5, 1];
    scene.paint([8, 5, 1], [1, 1, 1], Ground::Wall);
    scene.paint([2, 2, 1], [1, 1, 1], Ground::Wall);
    let map = scene.map()?;
    let first = discover_ranked(
        &map,
        &[],
        &policy(),
        request(1, 1, 1),
        root,
        &context(),
        || Ok(()),
    )?;
    let changed = discover_ranked(
        &map,
        &[MapCoord::new(2, 2, 1)],
        &policy(),
        request(1, 1, 1),
        root,
        &context(),
        || Ok(()),
    )?;
    assert_eq!(actual(&first)?, actual(&changed)?);
    assert_eq!((first.eligible_targets, changed.eligible_targets), (2, 1));
    assert_ne!(first.scan_witness, changed.scan_witness);
    Ok(())
}

#[test]
fn full_scan_admission_rank_bounds_and_current_authority_are_required_on_every_page() -> Result<()>
{
    let mut scene = Scene::new([0, 0, 0], [8, 8, 3]);
    let root = [6, 6, 1];
    scene.paint([2, 2, 1], [1, 1, 1], Ground::Wall);
    let map = scene.map()?;
    for rank_offset in [0, 1] {
        let partial = RankedDiscoveryRequest {
            max_origins: 35,
            rank_offset,
            ..request(1, 1, 1)
        };
        assert!(required_ranked_bytes(&map, 0, &policy(), partial, root).is_err());
        assert!(
            discover_ranked(&map, &[], &policy(), partial, root, &context(), || Ok(())).is_err()
        );
    }
    let beyond = RankedDiscoveryRequest {
        rank_offset: 2,
        ..request(1, 1, 1)
    };
    assert!(discover_ranked(&map, &[], &policy(), beyond, root, &context(), || Ok(())).is_err());
    for capability in [Capability::Observe, Capability::Query] {
        let mut c = context();
        c.grants.retain(|grant| grant.capability != capability);
        assert_eq!(
            discover_ranked(&map, &[], &policy(), request(1, 1, 1), root, &c, || Ok(()))
                .err()
                .ok_or_else(|| invalid("expected authority refusal"))?
                .code,
            ErrorCode::CapabilityDenied
        );
    }
    let mut c = context();
    c.cancellation_requested = true;
    assert_eq!(
        discover_ranked(&map, &[], &policy(), request(1, 1, 1), root, &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected cancelled request refusal"))?
            .code,
        ErrorCode::CancellationRequested
    );
    c = context();
    for grant in &mut c.grants {
        grant.expires_at_tick = Some(GameTick(99));
    }
    assert_eq!(
        discover_ranked(&map, &[], &policy(), request(1, 1, 1), root, &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected expired authority refusal"))?
            .code,
        ErrorCode::CapabilityDenied
    );
    c = context();
    c.budget.max_bytes = required_ranked_bytes(&map, 0, &policy(), request(1, 1, 1), root)? - 1;
    assert_eq!(
        discover_ranked(&map, &[], &policy(), request(1, 1, 1), root, &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected work refusal"))?
            .code,
        ErrorCode::BudgetExceeded
    );
    c = context();
    c.budget.max_entities = map.cells.len() as u32 - 1;
    assert_eq!(
        discover_ranked(&map, &[], &policy(), request(1, 1, 1), root, &c, || Ok(()))
            .err()
            .ok_or_else(|| invalid("expected census refusal"))?
            .code,
        ErrorCode::BudgetExceeded
    );
    for bad_root in [[2, 2, 1], [8, 0, 1], [32768, 0, 1]] {
        assert!(
            discover_ranked(
                &map,
                &[],
                &policy(),
                request(1, 1, 1),
                bad_root,
                &context(),
                || Ok(())
            )
            .is_err()
        );
    }
    assert!(
        discover_ranked(
            &map,
            &[MapCoord::new(6, 6, 1)],
            &policy(),
            request(1, 1, 1),
            root,
            &context(),
            || Ok(())
        )
        .is_err()
    );
    assert_eq!(map, scene.map()?);
    Ok(())
}

#[test]
fn late_control_failures_discard_a_retained_zero_step_candidate() -> Result<()> {
    let mut scene = Scene::new([0, 0, 0], [16, 12, 3]);
    let root = [1, 1, 1];
    scene.paint([2, 1, 1], [1, 1, 1], Ground::Wall);
    scene.paint([13, 9, 1], [1, 1, 1], Ground::Wall);
    let map = scene.map()?;
    let mut checks = 0usize;
    let result = discover_ranked(
        &map,
        &[],
        &policy(),
        request(1, 1, 1),
        root,
        &context(),
        || {
            checks += 1;
            Ok(())
        },
    )?;
    assert_eq!(actual(&result)?[0].2, 0);
    assert!(checks > result.total_origins);
    for at in [1, checks / 2, checks] {
        for code in [
            ErrorCode::CancellationRequested,
            ErrorCode::CapabilityDenied,
            ErrorCode::BudgetExceeded,
        ] {
            let mut current = 0;
            let failed = discover_ranked(
                &map,
                &[],
                &policy(),
                request(1, 1, 1),
                root,
                &context(),
                || {
                    current += 1;
                    if current == at {
                        Err(DfmcpError::new(code, "injected current control failure"))
                    } else {
                        Ok(())
                    }
                },
            );
            assert_eq!(
                failed
                    .err()
                    .ok_or_else(|| invalid("partial rank escaped interruption"))?
                    .code,
                code
            );
            assert_eq!(current, at);
        }
    }
    assert_eq!(map, scene.map()?);
    Ok(())
}
