"""Public mining selection against an independent complete-domain terrain oracle.

The fixtures encode matching Map/1.5 and Dig/1.16 observations. Their native
ports are test doubles; these checks make no DFHack or live-fortress claim.
Expected targets use coordinate sets and a separate BFS, without production
window partitioning, route graph construction, candidate filtering or ranking.
"""
from collections import Counter, deque
import os
import unittest
from unittest.mock import patch

import excavation_observer as native
import locate_mining_approach as live
from test_dig_target_locator import Terrain, rectangle, walls_in
from test_locate_mining_approach import MAP_MANIFEST, Ports, environment
from test_route_furniture_allocation import capture


SHAPES = {'floor': 3, 'wall': 2, 'up': 6, 'down': 7, 'both': 8}


def coordinates(domain, levels):
    return [(x, y, z)
            for z in range(domain['z'], domain['z'] + levels)
            for y in range(domain['y'], domain['y'] + domain['height'])
            for x in range(domain['x'], domain['x'] + domain['width'])]


def origins(domain, levels, width, height):
    return [(x, y, z)
            for z in range(domain['z'], domain['z'] + levels)
            for y in range(domain['y'], domain['y'] + domain['height'] - height + 1)
            for x in range(domain['x'], domain['x'] + domain['width'] - width + 1)]


def fixture(domain, walls, *, levels=1, stairs=None, jobs=()):
    """Encode the same tiles independently into both native read profiles."""
    cells = {point: 'wall' if point in walls else 'floor'
             for point in coordinates(domain, levels)}
    cells.update(stairs or {})
    changes = {}
    for index, point in enumerate(coordinates(domain, levels)):
        shape = SHAPES[cells[point]]
        changes[index] = (1, shape, 0, 0, 0, 0, 0, 0, int(shape != 2), 10015, 10015)
    region = native.Region((domain['x'], domain['y'], domain['z']),
                           (domain['width'], domain['height'], levels))
    raw = capture(region.size, origin=region.origin, changes=changes,
                  folder='region-test', site=1, tick=100, dimensions=(128, 128, 32))
    observed = native.decode_capture(raw, MAP_MANIFEST, region)
    ports = Ports(before=observed)
    ports.game = Terrain(walls, jobs)
    return ports, cells


def neighbors(cells, point):
    """Cardinal floors and explicitly paired stairs, without production helpers."""
    x, y, z = point
    for destination in ((x - 1, y, z), (x + 1, y, z),
                        (x, y - 1, z), (x, y + 1, z)):
        if cells.get(destination) in ('floor', 'up', 'down', 'both'):
            yield destination
    above, below = (x, y, z + 1), (x, y, z - 1)
    if cells[point] in ('up', 'both') and cells.get(above) in ('down', 'both'):
        yield above
    if cells[point] in ('down', 'both') and cells.get(below) in ('up', 'both'):
        yield below


def oracle(domain, root, cells, *, levels=1, width=1, height=1, jobs=()):
    """Exhaust every legal origin; rank full shortest distances, then z/y/x."""
    distance = {root: 0}
    pending = deque([root])
    while pending:
        source = pending.popleft()
        for destination in neighbors(cells, source):
            if destination not in distance:
                distance[destination] = distance[source] + 1
                pending.append(destination)
    candidates = []
    for x, y, z in origins(domain, levels, width, height):
        target_cells = {(px, py, z)
                        for py in range(y, y + height)
                        for px in range(x, x + width)}
        if any(cells[point] != 'wall' for point in target_cells) or target_cells.intersection(jobs):
            continue
        sides = {(px, sy, z) for px in range(x, x + width) for sy in (y - 1, y + height)}
        sides.update((sx, py, z) for py in range(y, y + height) for sx in (x - 1, x + width))
        reachable = [(distance[point], point[1], point[0], point)
                     for point in sides if point in distance]
        if reachable:
            steps, _, _, stance = min(reachable)
            candidates.append(((steps, z, y, x), stance))
    if not candidates:
        return None
    (steps, z, y, x), stance = min(candidates)
    return rectangle(x, y, z, width, height), steps, stance


class CompleteMiningSelectionTests(unittest.TestCase):
    def invoke(self, domain, root, ports, *, shortest=True, **options):
        with patch.dict(os.environ, environment(), clear=True):
            authority = live.Authority.load()
            budget = live.Budget(10000, authority.guard)
            if shortest:
                options['selection'] = 'shortest_approach'
            return live.run(domain, root, authority, budget,
                            map_factory=ports.map, dig_factory=ports.dig, **options)

    def assert_oracle(self, domain, root, walls, *, levels=1, width=1, height=1,
                      stairs=None, jobs=()):
        ports, cells = fixture(domain, walls, levels=levels, stairs=stairs, jobs=jobs)
        expected = oracle(domain, root, cells, levels=levels, width=width, height=height, jobs=jobs)
        result = self.invoke(domain, root, ports, target_width=width, target_height=height,
                             levels=levels, max_windows=256)
        self.assertTrue(result['entire_domain_examined'])
        self.assertIsNone(result['next_window'])
        for key in ('game_mutation_dispatched', 'unit_path_proven',
                    'global_unreachability_proven', 'atomic_snapshot_proven'):
            self.assertIs(result[key], False)
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open',
                                        'dig_closed', 'map_open', 'map_closed'])
        if expected is None:
            self.assertIsNone(result['target'])
            self.assertEqual(result['status'], 'no_eligible_target_observed')
            discovery = ports.game.calls
        else:
            target, steps, stance = expected
            self.assertEqual(result['status'], 'target_found')
            self.assertEqual(result['target'], target)
            approach = result['approach']
            self.assertEqual(approach['steps'], steps)
            self.assertEqual(approach['stance'], list(stance))
            path = [tuple(point) for point in approach['path']]
            self.assertEqual((path[0], path[-1]), (root, stance))
            self.assertEqual(len(path), steps + 1)
            self.assertEqual(len(set(path)), len(path))
            for source, destination in zip(path, path[1:]):
                self.assertIn(destination, tuple(neighbors(cells, source)))
            self.assertEqual(ports.game.calls[-1], target)
            discovery = ports.game.calls[:-1]
        # Reconstruct what each actually read window covered without using the
        # implementation's partition formula. Every domain origin occurs once.
        seen = Counter(point for window in discovery for point in origins(window, 1, width, height))
        expected_origins = Counter(origins(domain, levels, width, height))
        self.assertEqual(seen, expected_origins)
        self.assertEqual(result['origins_examined'], sum(expected_origins.values()))
        self.assertEqual(result['windows_read'], len(discovery))
        self.assertEqual(result['approach_source']['dig_reads'], len(ports.game.calls))
        return result

    def test_later_closer_target_wins_and_default_preserves_first_match(self):
        domain, root = rectangle(10, 10, 2, 16, 5), (24, 12, 2)
        first = rectangle(11, 11, 2, 2, 2)
        nearest = rectangle(20, 11, 2, 2, 2)
        walls = walls_in(first) | walls_in(nearest)
        ports, _ = fixture(domain, walls)
        legacy = self.invoke(domain, root, ports, shortest=False)
        self.assertEqual(legacy['target'], first)
        selected = self.assert_oracle(domain, root, walls, width=2, height=2)
        self.assertEqual(selected['target'], nearest)
        self.assertLess(selected['approach']['steps'], legacy['approach']['steps'])

    def test_equal_cost_tie_uses_global_coordinates_across_window_order(self):
        domain, root = rectangle(10, 10, 2, 16, 8), (17, 13, 2)
        walls = {(16, 14, 2), (18, 12, 2)}
        selected = self.assert_oracle(domain, root, walls)
        self.assertEqual(selected['target'], rectangle(18, 12, 2, 1, 1))
        self.assertEqual(selected['approach']['steps'], 1)
        # With equal level and row, the lower target x resolves the tie.
        selected = self.assert_oracle(domain, root, {(15, 13, 2), (19, 13, 2)})
        self.assertEqual(selected['target']['x'], 15)

    def test_rectangle_seams_and_eight_by_eight_origin_partition(self):
        domain, root = rectangle(10, 10, 2, 17, 11), (24, 18, 2)
        far = rectangle(11, 11, 2, 3, 2)
        near = rectangle(17, 17, 2, 3, 2)
        selected = self.assert_oracle(domain, root, walls_in(far) | walls_in(near),
                                      width=3, height=2)
        self.assertEqual(selected['target'], near)
        domain, root = rectangle(10, 10, 2, 9, 10), (14, 19, 2)
        wall_patch = {(x, y, 2) for y in range(10, 18) for x in range(10, 19)}
        selected = self.assert_oracle(domain, root, wall_patch,
                                      width=8, height=8)
        self.assertEqual(selected['target'], rectangle(10, 10, 2, 8, 8))

    def test_route_detour_beats_nearer_straight_line_target(self):
        domain, root = rectangle(10, 10, 2, 16, 9), (13, 13, 2)
        near_in_straight_line = rectangle(16, 12, 2, 2, 2)
        shorter_route = rectangle(11, 17, 2, 2, 2)
        barrier = {(14, y, 2) for y in range(10, 17)}
        walls = walls_in(near_in_straight_line) | walls_in(shorter_route) | barrier
        selected = self.assert_oracle(domain, root, walls, width=2, height=2)
        self.assertEqual(selected['target'], shorter_route)
        self.assertEqual(selected['approach']['steps'], 4)

    def test_paired_stairs_connect_levels_and_unpaired_stairs_do_not(self):
        domain, root = rectangle(10, 10, 2, 8, 5), (10, 12, 2)
        walls = {(16, 12, 2), (11, 12, 3)}
        selected = self.assert_oracle(domain, root, walls, levels=2,
                                      stairs={(10, 12, 3): 'down'})
        self.assertEqual(selected['target']['z'], 2)
        selected = self.assert_oracle(domain, root, walls, levels=2,
                                      stairs={root: 'up', (10, 12, 3): 'down'})
        self.assertEqual(selected['target'], rectangle(11, 12, 3, 1, 1))
        self.assertEqual(selected['approach']['steps'], 1)

    def test_equal_cost_prefers_lower_level_before_lower_x(self):
        domain, root = rectangle(10, 10, 2, 8, 5), (14, 12, 3)
        stairs = {root: 'both', (14, 12, 2): 'up', (14, 12, 4): 'down'}
        selected = self.assert_oracle(domain, root, {(16, 12, 2), (12, 12, 4)},
                                      levels=3, stairs=stairs)
        self.assertEqual(selected['target'], rectangle(16, 12, 2, 1, 1))
        self.assertEqual(selected['approach']['steps'], 2)

    def test_nearest_wall_with_existing_job_is_not_an_eligible_target(self):
        domain, root = rectangle(10, 10, 2, 16, 5), (24, 12, 2)
        far = rectangle(11, 11, 2, 2, 2)
        near = rectangle(20, 11, 2, 2, 2)
        selected = self.assert_oracle(domain, root, walls_in(far) | walls_in(near),
                                      width=2, height=2, jobs={(20, 11, 2)})
        self.assertEqual(selected['target'], far)

    def test_exhaustive_three_by_three_wall_patterns_and_rectangle_sizes(self):
        domain, root = rectangle(10, 10, 2, 3, 3), (10, 10, 2)
        variable = [point for point in coordinates(domain, 1) if point != root]
        for mask in range(1 << len(variable)):
            walls = {point for bit, point in enumerate(variable) if mask & (1 << bit)}
            for size in (1, 2):
                with self.subTest(mask=mask, target_size=size):
                    self.assert_oracle(domain, root, walls, width=size, height=size)

    def test_incomplete_domain_selection_is_refused_before_native_contact(self):
        domain, root = rectangle(10, 10, 2, 16, 5), (24, 12, 2)
        for options in ({'start_window': 1}, {'max_windows': 1}):
            with self.subTest(options=options):
                ports, _ = fixture(domain, walls_in(rectangle(11, 11, 2, 2, 2)))
                with self.assertRaises(ValueError):
                    self.invoke(domain, root, ports, **options)
                self.assertEqual(ports.events, [])

    def test_later_source_drift_refuses_even_with_zero_cost_early_candidate(self):
        domain, root = rectangle(10, 10, 2, 16, 5), (10, 11, 2)
        ports, _ = fixture(domain, walls_in(rectangle(11, 11, 2, 2, 2)))

        def change_on_second_discovery(game):
            wide = [selected for selected in game.calls if selected['width'] > 2]
            if len(wide) == 2:
                game.tick += 1

        ports.game.change = change_on_second_discovery
        with self.assertRaises(ValueError):
            self.invoke(domain, root, ports)
        self.assertEqual(len(ports.game.calls), 2)
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_changed_exact_winner_refuses_without_fallback(self):
        domain, root = rectangle(10, 10, 2, 16, 5), (24, 12, 2)
        far, near = rectangle(11, 11, 2, 2, 2), rectangle(20, 11, 2, 2, 2)
        ports, _ = fixture(domain, walls_in(far) | walls_in(near))

        def change_winning_reread(game):
            if game.calls[-1] == near:
                game.changed_temperatures[(20, 11, 2)] = 10016

        ports.game.change = change_winning_reread
        with self.assertRaises(ValueError):
            self.invoke(domain, root, ports)
        self.assertEqual(ports.game.calls[-1], near)
        self.assertEqual(len(ports.game.calls), 4)
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])


if __name__ == '__main__':
    unittest.main()
