"""Observed material routes, source joins, continuation and operation bounds."""
from __future__ import annotations

from collections import deque
from dataclasses import replace
import hashlib
import os
import struct
from types import MappingProxyType, SimpleNamespace
import unittest
from unittest.mock import patch

import excavation_observer as native
import locate_workshop_site as site
import locate_workshop_site_approach as live
import workshop_site_approach as model
from build_placement_wire import canonical
from test_locate_workshop_site import capture_for
from test_route_furniture_allocation import capture
from test_workshop_site_capture import ITEM, TILE, GROUND, WORKERS, number
from workshop_log_inventory import LogInventory

VERSION = ('53.16', '53.16-r1')
REGION = native.Region((8, 10, 2), (23, 11, 1))
CENTER = (24, 15, 2)
POSITIONS = {41: (10, 11, 2), 42: (28, 15, 2)}
MAP_TOKEN, WORKSHOP_TOKEN, OPERATIONS_TOKEN = 'm' * 32, 'w' * 32, 'o' * 32


def environment(address='127.0.0.1:5000', inventory=False):
    result = {key: value for key, value in os.environ.items() if not key.startswith('DFMCP_')}
    result.update({live.OPT_IN: '1', live.ENDPOINT: address,
                   live.MAP_TOKEN: MAP_TOKEN, site.TOKEN: WORKSHOP_TOKEN})
    if inventory:
        result[live.wire.OPERATIONS_TOKEN] = OPERATIONS_TOKEN
    return result


def index(region, point):
    x, y, z = (point[i] - region.origin[i] for i in range(3))
    return (z * region.size[1] + y) * region.size[0] + x


def terrain(*, region=REGION, barrier=True, changes=None, tick=12345,
            generation=91, folder='region1', site_id=1, paused=True):
    selected = {}
    if barrier:
        for z in range(region.origin[2], region.origin[2] + region.size[2]):
            for y in range(region.origin[1], region.origin[1] + region.size[1]):
                point = (20, y, z)
                if region.origin[0] <= point[0] < region.origin[0] + region.size[0]:
                    selected[index(region, point)] = (2, 2, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
    selected.update(changes or {})
    raw = capture(region.size, origin=region.origin, changes=selected, tick=tick,
                  folder=folder, site=site_id, dimensions=(64, 64, 8), paused=paused)
    return native.decode_capture(raw, native.Manifest(generation, *VERSION), region)


def workshop_capture(item_id, center, observed_map, position=None):
    """Canonical native fixture with coordinate-ordered shared terrain."""
    raw = capture_for(item_id, center)
    position = POSITIONS.get(item_id, POSITIONS[42]) if position is None else position
    for axis, value in enumerate(position):
        raw = number(ITEM + 1 + axis * 4, value, raw=raw)
    for axis, value in enumerate((26, 17, center[2])):
        raw = number(WORKERS + 5 + axis * 4, value, raw=raw)

    def encoded_tile(point):
        if not all(observed_map.region.origin[i] <= point[i]
                   < observed_map.region.origin[i] + observed_map.region.size[i] for i in range(3)):
            return raw[GROUND:GROUND + 17]
        tile = observed_map.tiles[index(observed_map.region, point)]
        if tile.presence != 2:
            return bytes([tile.presence])
        a = tile.attributes
        return (b'\x02' + struct.pack('>I', a[0]) + bytes((a[1], a[2], a[5], 0, 0))
                + struct.pack('>I', 0) + bytes((bool(a[6]), 0, 0)))

    cells = [encoded_tile((center[0] + dx, center[1] + dy, center[2]))
             for dy in (-1, 0, 1) for dx in (-1, 0, 1)]
    ground = encoded_tile(position)
    material = (bytes([ground[0]]) if len(ground) != 17
                else raw[ITEM:GROUND] + ground + raw[GROUND + 17:WORKERS])
    return raw[:TILE] + b''.join(cells) + material + raw[WORKERS:]


def search(**kwargs):
    return site.Search(CENTER, (1, 1, 1), (41, 42), **kwargs)


class Ports:
    def __init__(self, before=None, after=None):
        self.before = terrain() if before is None else before
        self.maps = [self.before, self.before if after is None else after]
        self.calls, self.events, self.budgets = [], [], []
        self.on_workshop, self.on_map = None, None
        self.position = dict(POSITIONS)

    def map(self, authority, region, budget):
        owner = self
        self.events.append('map_open')
        self.budgets.append(budget)

        class Port:
            closed = False

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                self.closed = True
                owner.events.append('map_closed')

            def observe(self):
                value = owner.maps.pop(0)
                if owner.on_map is not None:
                    owner.on_map(len(owner.maps))
                return value
        return Port()

    def workshop(self, authority, budget):
        owner = self
        self.events.append('workshop_open')
        self.budgets.append(budget)

        class Port:
            closed = False
            manifest = dict(generation=7, df_version=VERSION[0], dfhack_version=VERSION[1])
            retained = 0

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                self.closed = True
                owner.events.append('workshop_closed')

            def observe(self, item_id, center):
                budget.remaining()
                owner.calls.append((item_id, center))
                raw = workshop_capture(item_id, center, owner.before, owner.position.get(item_id))
                if owner.on_workshop is not None:
                    raw = owner.on_workshop(item_id, center, len(owner.calls), raw)
                value = site.decode_capture(raw)
                site.require(value['generation'] == self.manifest['generation']
                             and value['item_id'] == item_id and value['center'] == list(center),
                             'fixture substituted native source')
                return value
        client = Port()
        client.authority, client.budget = authority, budget
        return client

    def inventory(self, authority, budget, scope, protected):
        self.events.append('inventory_acquire_release')
        self.budgets.append(budget)
        items = {}
        for identity, position in self.position.items():
            item = site.decode_capture(capture_for(identity, CENTER))['item']
            items[identity] = SimpleNamespace(position=position, native_type=item['native_type'],
                                             material=item['material'], material_index=item['material_index'])
        return LogInventory(MappingProxyType(items), {
            'world_folder': self.before.folder, 'site': self.before.site,
            'game_tick': self.before.tick, 'df_version': VERSION[0], 'dfhack_version': VERSION[1],
            'capture_sha256': hashlib.sha256(canonical(sorted(self.position.items()))).hexdigest(),
            'native_generation': 6, 'candidate_logs': len(items), 'capture_release_verified': True})


class WorkshopApproachTests(unittest.TestCase):
    def run_discovery(self, ports, selected=None, budget_hook=None, **options):
        inventory = 'inventory_start' in options
        with patch.dict(os.environ, environment(inventory=inventory), clear=True):
            authority = live.Authority.load(inventory)
            budget = live.Budget(10000, authority)
            if budget_hook is not None:
                budget_hook(budget)
            return live.run(selected or search(), ports.before.region, authority, budget,
                            map_factory=ports.map, workshop_factory=ports.workshop,
                            inventory_factory=ports.inventory, **options)

    def test_later_log_selected_without_crossing_footprint(self):
        ports = Ports()
        result = self.run_discovery(ports)
        self.assertEqual(result['status'], 'site_found')
        selected, route = result['discovery']['selection'], result['approach']
        self.assertEqual(selected['item_id'], 42)
        self.assertEqual(selected['center'], list(CENTER))
        self.assertEqual(route['path'], [[28, 15, 2], [27, 15, 2], [26, 15, 2]])
        self.assertEqual(route['steps'], 2)
        self.assertEqual(ports.calls, [(41, CENTER), (42, CENTER), (42, CENTER)])
        self.assertEqual(selected['witness'], hashlib.sha256(workshop_capture(42, CENTER, ports.before)).hexdigest())
        self.assertEqual(result['discovery']['approach_rejected_pair_counts'],
                         {'no_observed_material_approach_within_limit': 1})
        self.assertTrue(selected['eligible_workers'][0]['reachable'])
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'workshop_open', 'workshop_closed',
                                       'map_open', 'map_closed'])
        self.assertTrue(all(budget is ports.budgets[0] for budget in ports.budgets))
        self.assertEqual(result['approach_source']['map_manifest']['generation'], 91)
        self.assertEqual(result['discovery']['source']['generation'], 7)
        for key in ('native_hauling_pathfinding_proven', 'atomic_snapshot_proven',
                    'game_mutation_dispatched', 'global_unreachability_proven'):
            self.assertFalse(result[key])

    def test_route_limit_scope_and_protected_regions_are_binding(self):
        blocked = self.run_discovery(Ports(), max_steps=1)
        self.assertEqual(blocked['status'], 'no_site_with_observed_material_approach')
        self.assertFalse(blocked['discovery']['complete_negative'])
        for options in ({'protected': ((27, 10, 2, 27, 20, 2),)},
                        {'scope': (8, 10, 2, 27, 20, 2)}):
            with self.subTest(options=options):
                result = self.run_discovery(Ports(), search(**options))
                self.assertIsNone(result['approach'])
                self.assertNotIn('config_fields', result['discovery'])
        permitted = self.run_discovery(Ports(), search(scope=(8, 10, 2, 30, 20, 2)))
        self.assertEqual(permitted['status'], 'site_found')
        self.assertEqual(permitted['discovery']['config_fields']['scope'], (8, 10, 2, 30, 20, 2))

    def test_unknown_hazardous_and_occupied_cells_are_not_walkable(self):
        floor = (1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
        alternatives = [0, 1]
        for at, value in ((2, 1), (3, 1), (5, 1), (6, 1), (7, 1), (8, 0), (9, 10081), (10, 10081)):
            changed = list(floor)
            changed[at] = value
            alternatives.append(tuple(changed))
        for mutation in alternatives:
            with self.subTest(mutation=mutation):
                changed = {index(REGION, (27, y, 2)): mutation for y in range(10, 21)}
                result = self.run_discovery(Ports(terrain(changes=changed)))
                self.assertIsNone(result['approach'])
                self.assertFalse(result['global_unreachability_proven'])
                self.assertFalse(result['discovery']['complete_negative'])

    def test_missing_material_and_incomplete_worker_census_remain_unknown(self):
        for change, field in (
            (lambda raw: raw[:ITEM] + b'\x00' + raw[WORKERS:], 'unobserved_material_pairs'),
            (lambda raw: number(76, 0, 1, raw[:WORKERS] + b'\x00'), 'incomplete_worker_census_pairs')):
            ports = Ports()
            ports.on_workshop = lambda item, center, count, raw: change(raw)
            with self.subTest(field=field):
                result = self.run_discovery(ports, replace(search(), items=(42,)))
                self.assertEqual(result['discovery'][field], 1)
                self.assertFalse(result['native_workshop_evidence_complete'])
                self.assertFalse(result['discovery']['complete_negative'])

    def test_shared_fields_must_agree_at_footprint_and_material_coordinates(self):
        for offset, value, width in ((TILE + 1, 99, 4), (TILE + 5, 2, 1),
                                     (TILE + 6, 1, 1), (TILE + 7, 1, 1),
                                     (GROUND + 1, 99, 4), (GROUND + 5, 2, 1),
                                     (GROUND + 6, 1, 1), (GROUND + 7, 1, 1)):
            ports = Ports()
            ports.on_workshop = lambda item, center, count, raw: number(offset, value, width, raw)
            with self.subTest(offset=offset), self.assertRaisesRegex(ValueError, 'Map and Workshop'):
                self.run_discovery(ports)
            self.assertEqual(ports.events[-1], 'workshop_closed')
        ports = Ports()
        ports.on_workshop = lambda item, center, count, raw: number(24, 12346, 8, raw)
        with self.assertRaisesRegex(ValueError, 'sources disagree'):
            self.run_discovery(ports)

    def test_footprint_join_resolves_row_major_cells_by_world_coordinates(self):
        changed = {}
        for offset in range(9):
            point = (CENTER[0] - 1 + offset % 3, CENTER[1] - 1 + offset // 3, CENTER[2])
            changed[index(REGION, point)] = (11 + offset, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
        observed = terrain(changes=changed)
        self.assertEqual(self.run_discovery(Ports(observed))['status'], 'site_found')
        ports = Ports(observed)
        def swap(_item, _center, _count, raw):
            return (raw[:TILE] + raw[TILE + 8 * 17:TILE + 9 * 17]
                    + raw[TILE + 17:TILE + 8 * 17] + raw[TILE:TILE + 17]
                    + raw[TILE + 9 * 17:])
        ports.on_workshop = swap
        with self.assertRaisesRegex(ValueError, 'shared cell fields disagree'):
            self.run_discovery(ports)

    def test_winner_reread_and_final_map_bracket_withdraw_success_on_change(self):
        ports = Ports()
        ports.on_workshop = lambda item, center, count, raw: number(278, 1, raw=raw) if count == 3 else raw
        with self.assertRaisesRegex(ValueError, 'candidate changed'):
            self.run_discovery(ports)
        self.assertEqual(len(ports.maps), 1)
        for after in (terrain(tick=12346), terrain(generation=92), terrain(folder='other'),
                      terrain(changes={0: (1, 3, 0, 0, 1, 0, 0, 0, 1, 10015, 10015)})):
            with self.subTest(after=after.witness), self.assertRaisesRegex(ValueError, 'Map endpoints changed'):
                self.run_discovery(Ports(after=after))

    def test_continuation_binds_map_policy_and_exact_ordered_log_domain(self):
        first = self.run_discovery(Ports(), search(max_pairs=1))
        self.assertEqual((first['status'], first['next_index']), ('pair_budget_exhausted', 1))
        last = self.run_discovery(Ports(), search(start=1), expected_anchor=first['anchor_sha256'])
        self.assertEqual(last['discovery']['selection']['item_id'], 42)
        self.assertEqual(last['anchor_sha256'], first['anchor_sha256'])
        for selected, options, observed in (
            (search(start=1), {'max_steps': 10}, terrain()),
            (search(start=1, protected=((8, 10, 2, 8, 10, 2),)), {}, terrain()),
            (replace(search(start=1), items=(42, 41)), {}, terrain()),
            (search(start=1), {}, terrain(generation=92)),
            (search(start=1), {}, terrain(changes={0: (1, 3, 0, 0, 1, 0, 0, 0, 1, 10015, 10015)})),
        ):
            ports = Ports(observed)
            with self.subTest(options=options, policy=selected), self.assertRaisesRegex(ValueError, 'anchor differs'):
                self.run_discovery(ports, selected, expected_anchor=first['anchor_sha256'], **options)
            self.assertEqual(len(ports.calls), 1)
        ports = Ports()
        with self.assertRaisesRegex(ValueError, 'continuation requires'):
            self.run_discovery(ports, search(start=1))
        self.assertEqual(ports.events, [])

    def test_auto_inventory_shares_source_and_material_identity(self):
        ports = Ports()
        result = self.run_discovery(ports, replace(search(), items=(0,)), inventory_start=0)
        self.assertEqual(result['discovery']['selection']['item_id'], 42)
        self.assertEqual(ports.events[2], 'inventory_acquire_release')
        self.assertEqual(result['discovery']['inventory']['candidate_logs'], 2)
        self.assertTrue(result['approach_source']['operations_capture_acquired'])
        ports = Ports()
        original = ports.inventory
        def drift(*args):
            value = original(*args)
            value.summary['game_tick'] += 1
            return value
        ports.inventory = drift
        with self.assertRaisesRegex(ValueError, 'different fortresses'):
            self.run_discovery(ports, replace(search(), items=(0,)), inventory_start=0)
        self.assertNotIn('workshop_open', ports.events)

    def test_empty_inventory_is_bracketed_without_native_readiness_claim(self):
        ports = Ports()
        ports.position = {}
        result = self.run_discovery(ports, replace(search(), items=(0,)), inventory_start=0)
        self.assertEqual(result['status'], 'no_candidate_logs_observed')
        self.assertIsNone(result['approach'])
        self.assertFalse(result['native_workshop_evidence_complete'])
        self.assertFalse(result['discovery']['complete_negative'])
        self.assertNotIn('workshop_open', ports.events)
        self.assertEqual(ports.events[-2:], ['map_open', 'map_closed'])

    def test_invalid_domain_tampered_map_and_source_pins(self):
        for options in ({'pins': {'world_folder': 'other'}}, {'pins': {'site_id': -1}},
                        {'pins': {'unknown': 'value'}}, {'max_steps': -1}):
            with self.subTest(options=options), self.assertRaises(ValueError):
                self.run_discovery(Ports(), **options)
        for value in (replace(terrain(), tick=12346), terrain(paused=False),
                      replace(terrain(), raw=terrain().raw[:-1])):
            ports = Ports()
            ports.maps[0] = value
            with self.subTest(value=value.tick), self.assertRaises(ValueError):
                self.run_discovery(ports)
            self.assertEqual(ports.events, ['map_open', 'map_closed'])
        ports = Ports()
        with self.assertRaisesRegex(ValueError, 'footprint domain'):
            self.run_discovery(ports, replace(search(), origin=(8, 15, 2)))
        self.assertEqual(ports.events, [])

    def test_work_output_deadline_and_authority_failures(self):
        for hook in (lambda budget: setattr(budget, 'work_steps', 0),
                     lambda budget: setattr(budget, 'deadline', 0)):
            with self.subTest(hook=hook), self.assertRaises(ValueError):
                self.run_discovery(Ports(), budget_hook=hook)
        with patch.object(model, 'MAX_WORK', 1), self.assertRaisesRegex(ValueError, 'work allowance'):
            self.run_discovery(Ports())
        with patch.object(live, 'MAX_OUTPUT', 512), self.assertRaisesRegex(ValueError, 'complete Workshop approach'):
            self.run_discovery(Ports())
        ports = Ports()
        def revoke(remaining):
            if not remaining:
                os.environ[live.MAP_TOKEN] = 'x' * 32
        ports.on_map = revoke
        with self.assertRaisesRegex(ValueError, 'authority changed'):
            self.run_discovery(ports)
        self.assertEqual(ports.events[-1], 'map_closed')

    def test_complementary_stairs_and_material_outside_footprint(self):
        region = native.Region((22, 13, 2), (8, 5, 2))
        root, lower, upper = (28, 15, 2), (27, 15, 2), (27, 15, 3)
        center = (24, 15, 3)
        floor = (1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
        for shape, expected in ((7, True), (6, False)):
            observed = terrain(region=region, barrier=False, changes={
                index(region, lower): (1, 6, *floor[2:]),
                index(region, upper): (1, shape, *floor[2:])})
            path, _ = model.Approach(observed)._route(root, center)
            self.assertEqual(path is not None, expected)
            if expected:
                self.assertEqual(path, [[28, 15, 2], [27, 15, 2], [27, 15, 3], [26, 15, 3]])
        approach = model.Approach(terrain())
        self.assertEqual(approach._route(CENTER, CENTER)[1], 'material_inside_footprint')
        self.assertEqual(approach._route((0, 0, 2), CENTER)[1], 'material_outside_route_observation')

    def test_independent_small_maze_oracle_matches_length_and_stance(self):
        region = native.Region((19, 13, 2), (9, 5, 1))
        root, center = (19, 15, 2), CENTER
        variable = [(x, y, 2) for y in (14, 15) for x in (20, 21, 22)]
        footprint = {(x, y, 2) for y in range(14, 17) for x in range(23, 26)}
        targets = {(22, y, 2) for y in range(14, 17)} | {(26, y, 2) for y in range(14, 17)}
        targets |= {(x, y, 2) for x in range(23, 26) for y in (13, 17)}
        domain = {(x, y, 2) for y in range(13, 18) for x in range(19, 28)}
        for mask in range(64):
            walls = {point for bit, point in enumerate(variable) if mask & (1 << bit)}
            observed = terrain(region=region, barrier=False, changes={
                index(region, point): (2, 2, 0, 0, 0, 0, 0, 0, 1, 10015, 10015) for point in walls})
            permitted = domain - walls - footprint
            distance, queue = {root: 0}, deque([root])
            while queue:
                point = queue.popleft()
                for neighbor in ((point[0] - 1, point[1], 2), (point[0] + 1, point[1], 2),
                                 (point[0], point[1] - 1, 2), (point[0], point[1] + 1, 2)):
                    if neighbor in permitted and neighbor not in distance:
                        distance[neighbor] = distance[point] + 1
                        queue.append(neighbor)
            expected = min((distance[p], index(region, p), p) for p in targets if p in distance)
            path, blocker = model.Approach(observed)._route(root, center)
            with self.subTest(mask=mask):
                self.assertIsNone(blocker)
                self.assertEqual((len(path) - 1, tuple(path[-1])), (expected[0], expected[2]))
                self.assertTrue(all(tuple(p) in permitted for p in path))
                self.assertTrue(all(sum(abs(a - b) for a, b in zip(p, q)) == 1
                                    for p, q in zip(path, path[1:])))


if __name__ == '__main__':
    unittest.main()
