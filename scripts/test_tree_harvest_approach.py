"""Staging selection, source joins, immutable evidence and owned budget failures.

All captures/ports below are independent fixtures, not native or live evidence.
"""
from __future__ import annotations

from dataclasses import replace
import os
import unittest
from unittest.mock import patch

from build_placement_wire import Rejected
import excavation_observer as native
import locate_tree_harvest as tree
import locate_tree_harvest_approach as live
import tree_harvest_approach as model
from test_tree_harvest_capture import absent, encoded, fixture
from test_route_furniture_allocation import capture

VERSION = ('53.16', '53.16-r1')
FIRST, SECOND = (13, 15, 2), (24, 15, 2)
STAGING = (28, 15, 2)
REGION = native.Region((10, 12, 2), (20, 7, 1))
READ_SCOPE = (0, 0, 0, 63, 63, 7)
MAP_TOKEN, TREE_TOKEN = 'm' * 32, 't' * 32


def environment(address='127.0.0.1:5000'):
    env = {key: value for key, value in os.environ.items() if not key.startswith('DFMCP_')}
    env.update({live.OPT_IN: '1', live.ENDPOINT: address,
                live.MAP_TOKEN: MAP_TOKEN, tree.TOKEN: TREE_TOKEN})
    return env


def index(region, point):
    x, y, z = (point[i] - region.origin[i] for i in range(3))
    return (z * region.size[1] + y) * region.size[0] + x


def terrain(*, region=REGION, trees=(FIRST, SECOND), barrier=True, changes=None,
            tick=12345, generation=91, folder='region1', site=1, paused=True):
    walls = {tuple(root) for root in trees} | {(r[0] + 1, r[1], r[2]) for r in trees}
    if barrier:
        walls |= {(19, y, z) for y in range(region.origin[1], region.origin[1] + region.size[1])
                  for z in range(region.origin[2], region.origin[2] + region.size[2])}
    selected = {}
    for point in walls:
        if all(region.origin[i] <= point[i] < region.origin[i] + region.size[i] for i in range(3)):
            selected[index(region, point)] = (2, 2, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
    selected.update(changes or {})
    raw = capture(region.size, origin=region.origin, changes=selected, tick=tick,
                  folder=folder, site=site, dimensions=(64, 64, 8), paused=paused)
    return native.decode_capture(raw, native.Manifest(generation, *VERSION), region)


def tree_capture(root, observed_map=None):
    value = fixture(root)
    for cell in value['cells']:
        point = tuple(cell['position'])
        cell.update(tile_type=2 if point in (root, (root[0] + 1, root[1], root[2])) else 1,
                    temperature=[10015, 10015], dig=0, liquid=0)
        if observed_map is not None and all(
                observed_map.region.origin[i] <= point[i]
                < observed_map.region.origin[i] + observed_map.region.size[i] for i in range(3)):
            tile = observed_map.tiles[index(observed_map.region, point)]
            if tile.presence == 2:
                cell.update(tile_type=tile.attributes[0], liquid=tile.attributes[2],
                            dig=tile.attributes[5], temperature=list(tile.attributes[9:11]))
    return encoded(value)


class Ports:
    def __init__(self, before=None, after=None, trees=(FIRST, SECOND)):
        self.before = terrain(trees=trees) if before is None else before
        self.maps = [self.before, self.before if after is None else after]
        self.raw = {root: tree_capture(root, self.before) for root in trees}
        self.calls, self.events, self.budgets = [], [], []
        self.on_tree, self.on_map = None, None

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
                result = owner.maps.pop(0)
                if owner.on_map is not None:
                    owner.on_map(len(owner.maps))
                return result
        return Port()

    def tree(self, authority, budget):
        owner = self
        self.events.append('tree_open')
        self.budgets.append(budget)

        class Port:
            closed = False
            manifest = dict(generation=7, df_version=VERSION[0], dfhack_version=VERSION[1])
            retained = 0
            last_raw = None

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                self.closed = True
                owner.events.append('tree_closed')

            def observe(self, root):
                budget.remaining()
                owner.calls.append(root)
                raw = owner.raw.get(root, absent(root))
                if owner.on_tree is not None:
                    raw = owner.on_tree(root, len(owner.calls), raw)
                self.last_raw = raw
                value = tree.decode_capture(raw, budget.work)
                tree.require(value['generation'] == self.manifest['generation'] and value['root'] == list(root),
                             'fixture substituted native source')
                return value
        client = Port()
        client.authority, client.budget = authority, budget
        return client


def search(origin=FIRST, size=(12, 1, 1), **kwargs):
    return tree.Search(origin, size, READ_SCOPE, **kwargs)


class TreeApproachTests(unittest.TestCase):
    def run_discovery(self, ports, selected=None, staging=STAGING, budget_hook=None, **options):
        with patch.dict(os.environ, environment(), clear=True):
            authority = live.Authority.load()
            budget = live.Budget(10000, authority)
            if budget_hook is not None:
                budget_hook(budget)
            return live.run(selected or search(), ports.before.region, staging, authority, budget,
                            map_factory=ports.map, tree_factory=ports.tree, **options)

    def test_disconnected_first_native_candidate_yields_later_connected_tree(self):
        ports = Ports()
        result = self.run_discovery(ports)
        self.assertEqual(result['status'], 'tree_found')
        discovery, path = result['discovery'], result['approach']
        self.assertEqual(discovery['selection']['root'], list(SECOND))
        self.assertEqual(discovery['selection']['designation'], [25, 15, 2])
        self.assertEqual(path['path'], [[28, 15, 2], [27, 15, 2], [26, 15, 2]])
        self.assertEqual(path['stance'], [26, 15, 2])
        self.assertEqual(result['staging_model_rejected_root_counts'], {'no_observed_staging_approach': 1})
        self.assertEqual(result['native_ready_roots_examined'], 2)
        self.assertEqual(ports.calls, [(x, 15, 2) for x in range(13, 25)] + [SECOND])
        self.assertEqual(bytes.fromhex(discovery['selection']['native_capture_hex']), ports.raw[SECOND])
        self.assertTrue(discovery['selection']['eligible_workers'][0]['reachable'])
        self.assertTrue(discovery['selection']['offered_tools'][0]['reachable'])
        self.assertFalse(result['native_staging_pathfinding_proven'])
        self.assertFalse(result['atomic_snapshot_proven'])
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'tree_open', 'tree_closed',
                                       'map_open', 'map_closed'])
        self.assertTrue(all(budget is ports.budgets[0] for budget in ports.budgets))
        self.assertEqual(result['approach_source']['map_manifest']['generation'], 91)
        self.assertEqual(discovery['source']['generation'], 7)

    def test_route_can_leave_the_direct_tree_effect_ceiling(self):
        ports = Ports(trees=(FIRST,))
        # The vector's designation is x14, so the schedule block ends at x15.
        staged = (18, 15, 2)
        exact = tuple(tree.decode_capture(ports.raw[FIRST])['effect_scope'])
        result = self.run_discovery(ports, search(FIRST, (1, 1, 1), scope=exact), staging=staged)
        self.assertEqual(result['status'], 'tree_found')
        self.assertGreater(staged[0], exact[3])
        self.assertEqual(result['discovery']['config_fields']['scope'], exact)

    def test_complementary_stairs_connect_levels_and_unpaired_stairs_do_not(self):
        root = (24, 15, 3)
        region = native.Region(REGION.origin, (20, 7, 2))
        lower, upper = index(region, STAGING), index(region, (28, 15, 3))
        floor = (1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
        for up_shape, expected in ((7, 'tree_found'), (6, 'no_tree_with_observed_staging_approach')):
            observed = terrain(region=region, trees=(root,), changes={
                lower: (1, 6, *floor[2:]), upper: (1, up_shape, *floor[2:])})
            ports = Ports(observed, trees=(root,))
            result = self.run_discovery(ports, search(root, (1, 1, 1)))
            self.assertEqual(result['status'], expected)
            if up_shape == 7:
                self.assertEqual(result['approach']['path'],
                                 [[28, 15, 2], [28, 15, 3], [27, 15, 3], [26, 15, 3]])

    def test_unknown_map_cells_never_become_walkable_or_prove_unreachability(self):
        changes = {index(REGION, (27, y, 2)): 1 for y in range(12, 19)}
        observed = terrain(changes=changes)
        ports = Ports(observed, trees=(SECOND,))
        result = self.run_discovery(ports, search(SECOND, (1, 1, 1)))
        self.assertEqual(result['status'], 'no_tree_with_observed_staging_approach')
        self.assertEqual(result['approach_source']['map_coverage']['hidden'], 7)
        self.assertTrue(result['native_tree_evidence_complete'])
        self.assertTrue(result['discovery']['page_eligibility_complete'])
        self.assertIsNone(result['approach'])
        self.assertFalse(result['global_unreachability_proven'])
        self.assertFalse(result['global_tree_absence_proven'])
        self.assertEqual(len(ports.maps), 0)

    def test_hidden_tree_root_and_clipped_census_remain_unknown_native_evidence(self):
        observed = terrain(trees=(), changes={index(REGION, SECOND): 1})
        ports = Ports(observed, trees=())
        ports.raw[SECOND] = absent(SECOND, presence=1)
        result = self.run_discovery(ports, search(SECOND, (1, 1, 1)))
        self.assertFalse(result['native_tree_evidence_complete'])
        self.assertEqual(result['native_tree_unknown_eligibility_roots'], 1)
        self.assertEqual(result['discovery']['unobserved_roots'], 1)
        self.assertFalse(result['global_tree_absence_proven'])
        ports = Ports(trees=(SECOND,))
        clipped = tree.decode_capture(ports.raw[SECOND])
        clipped['complete'] = False
        ports.raw[SECOND] = encoded(clipped)
        result = self.run_discovery(ports, search(SECOND, (1, 1, 1)))
        self.assertFalse(result['native_tree_evidence_complete'])
        self.assertEqual(result['native_tree_unknown_eligibility_roots'], 1)
        self.assertEqual(result['discovery']['unobserved_roots'], 0)
        self.assertEqual(len(ports.calls), 1)

    def test_exact_map_capture_types_and_encoded_fields_are_required_before_tree(self):
        class OtherManifest(native.Manifest):
            pass
        class OtherRegion(native.Region):
            pass
        original = terrain()
        bad = (
            replace(original, manifest=OtherManifest(91, *VERSION)),
            replace(original, region=OtherRegion(REGION.origin, REGION.size)),
            replace(original, tick=12346),
            replace(original, raw=original.raw[:-1]),
            terrain(paused=False),
        )
        for capture in bad:
            ports = Ports()
            ports.maps[0] = capture
            with self.subTest(capture=capture.tick), self.assertRaises(ValueError):
                self.run_discovery(ports)
            self.assertEqual(ports.events, ['map_open', 'map_closed'])

    def test_designation_outside_route_region_is_an_explicit_coverage_negative(self):
        region = native.Region((10, 12, 2), (15, 7, 1))  # x24 root observed; x25 target omitted.
        observed = terrain(region=region, trees=(SECOND,), barrier=False)
        ports = Ports(observed, trees=(SECOND,))
        result = self.run_discovery(ports, search(SECOND, (1, 1, 1)), staging=(23, 12, 2))
        self.assertEqual(result['status'], 'no_tree_with_observed_staging_approach')
        self.assertEqual(result['staging_model_rejected_root_counts'],
                         {'tree_chopping_target_outside_route_observation': 1})
        self.assertEqual(len(ports.calls), 1)
        self.assertFalse(result['global_unreachability_proven'])

    def test_shared_cell_and_trunk_geometry_contradictions_are_refused(self):
        baseline = terrain()
        point = (26, 15, 2)  # A candidate stance inside Tree's full halo.
        original = baseline.tiles[index(REGION, point)].attributes
        mutations = [1]  # visibility mismatch
        for at, value in ((0, 99), (2, 1), (5, 1), (9, 10016), (10, 10017)):
            changed = list(original)
            changed[at] = value
            mutations.append(tuple(changed))
        for mutation in mutations:
            with self.subTest(mutation=mutation):
                altered = terrain(changes={index(REGION, point): mutation})
                ports = Ports(altered, trees=(SECOND,))
                ports.raw[SECOND] = tree_capture(SECOND, baseline)
                with self.assertRaisesRegex(ValueError, 'Map and Tree'):
                    self.run_discovery(ports, search(SECOND, (1, 1, 1)))
                self.assertEqual(ports.events[-1], 'tree_closed')
        for target in (SECOND, (25, 15, 2)):
            altered = terrain(changes={index(REGION, target):
                (2, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)})
            with self.assertRaisesRegex(ValueError, 'trunk geometry'):
                self.run_discovery(Ports(altered, trees=(SECOND,)), search(SECOND, (1, 1, 1)))

    def test_pins_tree_source_and_final_map_drift_fail_without_publishing(self):
        with self.assertRaisesRegex(ValueError, 'host pins'):
            self.run_discovery(Ports(), pins={'world_folder': 'elsewhere'})
        for pins in ({'world_folder': 'elsewhere'}, {'site_id': 2},
                     {'df_version': 'other'}, {'dfhack_version': 'other'},
                     {'authority_expires_tick': 12345}):
            ports = Ports()
            with self.assertRaises(ValueError):
                self.run_discovery(ports, pins=pins)
            self.assertEqual(ports.events, ['map_open', 'map_closed'])
        for field, value in (('tick', 12346), ('folder', 'elsewhere'), ('site', 2),
                             ('paused', False), ('sequence', 1)):
            ports = Ports(trees=(SECOND,))
            def change(root, count, raw, field=field, value=value):
                decoded = tree.decode_capture(raw)
                if count == 2:
                    decoded[field] = value
                return encoded(decoded)
            ports.on_tree = change
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.run_discovery(ports, search(SECOND, (1, 1, 1)))
            self.assertEqual(ports.events[-1], 'tree_closed')
        for after in (terrain(tick=12346), terrain(generation=92),
                      terrain(changes={0: (1, 3, 0, 0, 1, 0, 0, 0, 1, 10015, 10015)})):
            with self.assertRaisesRegex(ValueError, 'Map endpoints changed'):
                self.run_discovery(Ports(after=after))

    def test_same_source_winner_geometry_change_is_rejected(self):
        ports = Ports(trees=(SECOND,))
        def change(root, count, raw):
            value = tree.decode_capture(raw)
            if count == 2:
                value['species'] += 1
            return encoded(value)
        ports.on_tree = change
        with self.assertRaisesRegex(ValueError, 'candidate changed'):
            self.run_discovery(ports, search(SECOND, (1, 1, 1)))

    def test_protected_routes_and_native_effect_cuboids_are_preserved(self):
        protected = ((27, 12, 2, 27, 18, 2),)
        ports = Ports(trees=(SECOND,))
        result = self.run_discovery(ports, search(SECOND, (1, 1, 1), protected=protected))
        self.assertEqual(result['status'], 'no_tree_with_observed_staging_approach')
        self.assertIn('tree_effect_intersects_protected_region',
                      result['discovery']['rejected_root_counts_by_blocker'])
        with self.assertRaisesRegex(ValueError, 'staging tile'):
            self.run_discovery(Ports(), search(protected=((28, 15, 2, 28, 15, 2),)))

    def test_validation_failure_and_occupied_staging_do_not_open_tree_connection(self):
        for selected, region, staging in (
                (search(size=(17, 16, 1)), REGION, STAGING),
                (search(start=1), REGION, STAGING),
                (search(), native.Region((10, 12, 2), (64, 64, 2)), STAGING),
                (search(), REGION, (9, 15, 2))):
            with patch.dict(os.environ, environment(), clear=True):
                authority = live.Authority.load()
                ports = Ports()
                with self.assertRaises(ValueError):
                    live.run(selected, region, staging, authority, live.Budget(10000, authority),
                             map_factory=ports.map, tree_factory=ports.tree)
                self.assertEqual(ports.events, [])
        for change in (1, (1, 3, 0, 0, 0, 0, 0, 1, 1, 10015, 10015),
                       (1, 3, 0, 1, 0, 0, 0, 0, 1, 10015, 10015),
                       (1, 3, 0, 0, 0, 1, 0, 0, 1, 10015, 10015),
                       (1, 3, 0, 0, 0, 0, 0, 0, 1, 10081, 10015)):
            ports = Ports(terrain(changes={index(REGION, STAGING): change}))
            with self.assertRaisesRegex(ValueError, 'staging tile'):
                self.run_discovery(ports)
            self.assertEqual(ports.events, ['map_open', 'map_closed'])

    def test_budget_exhaustion_deadline_and_authority_change_are_not_negatives(self):
        ports = Ports()
        with self.assertRaisesRegex(ValueError, 'work allowance'):
            self.run_discovery(ports, budget_hook=lambda budget: setattr(budget, 'work_steps', 0))
        self.assertEqual(ports.events, ['map_open', 'map_closed'])
        ports = Ports()
        with self.assertRaisesRegex(ValueError, 'deadline'):
            self.run_discovery(ports, budget_hook=lambda budget: setattr(budget, 'deadline', 0))
        self.assertEqual(ports.events, [])
        with patch.object(model, 'MAX_WORK', 1):
            ports = Ports()
            with self.assertRaisesRegex(ValueError, 'work allowance'):
                self.run_discovery(ports)
            self.assertNotIn('tree_open', ports.events)
        ports = Ports()
        def revoke(_remaining):
            os.environ[live.MAP_TOKEN] = 'x' * 32
        ports.on_map = revoke
        with self.assertRaisesRegex(ValueError, 'authority changed'):
            self.run_discovery(ports)
        self.assertEqual(ports.events, ['map_open', 'map_closed'])

    def test_cancellation_after_winner_closes_tree_before_final_map(self):
        ports = Ports(trees=(SECOND,))
        def cancel(root, count, raw):
            if count == 2:
                os.environ[live.OPT_IN] = '0'
            return raw
        ports.on_tree = cancel
        with self.assertRaises(ValueError):
            self.run_discovery(ports, search(SECOND, (1, 1, 1)))
        self.assertEqual(ports.events[-1], 'tree_closed')
        self.assertEqual(len(ports.maps), 1)

    def test_invalid_and_injected_authority_is_refused_without_environment_changes(self):
        for extra in ({'DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_V1_21': '1'},
                      {'DFMCP_BUILD_TOKEN': 'x' * 32}, {'DFMCP_PRODUCTION': '1'},
                      {live.ENDPOINT: '8.8.8.8:5000'}, {tree.TOKEN: 'short'}):
            supplied = {**environment(), **extra}
            with patch.dict(os.environ, supplied, clear=True):
                with self.assertRaises(ValueError):
                    live.Authority.load()
                self.assertEqual(dict(os.environ), supplied)

    def test_anchor_binds_staging_region_and_protected_policy(self):
        base = self.run_discovery(Ports(trees=(SECOND,)), search(SECOND, (1, 1, 1)))
        changed = self.run_discovery(Ports(trees=(SECOND,)), search(SECOND, (1, 1, 1)),
                                     staging=(29, 15, 2))
        self.assertEqual(base['discovery']['anchor_sha256'], changed['discovery']['anchor_sha256'])
        self.assertNotEqual(base['approach_anchor_sha256'], changed['approach_anchor_sha256'])
        self.assertNotEqual(base['approach']['path_witness'], changed['approach']['path_witness'])


if __name__ == '__main__':
    unittest.main()

