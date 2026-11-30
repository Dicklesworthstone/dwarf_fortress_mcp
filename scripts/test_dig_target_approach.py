"""Pure mining routes over independently encoded map/1.5 captures."""
from dataclasses import replace
import hashlib
import struct
import unittest

import dig_designation_client as dig
from dig_locator_scope import LocatorScope
from dig_target_approach import Approach, MAX_OUTPUT, MAX_TILES
from excavation_observer import Manifest, Region, Tile, decode_capture


MANIFEST = Manifest(991, '51.15', '51.15-r1')
FLOOR = (1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
WALL = (1, 2, 0, 0, 0, 0, 0, 0, 0, 10015, 10015)


def tile(**fields):
    value = list(FLOOR)
    names = ('native', 'shape', 'depth', 'magma', 'traffic', 'dig',
             'building', 'units', 'walkable', 'temperature1', 'temperature2')
    for key, setting in fields.items():
        value[names.index(key)] = setting
    return tuple(value)


def capture(size=(9, 7, 1), *, origin=(1, 1, 1), changes=None, default=WALL,
            paused=True, tick=200, dimensions=(128, 128, 32)):
    selected = Region(origin, size)
    folder = b'region-test'
    raw = bytearray(b'DFMM1500')
    raw += struct.pack('>IIBIH', tick // 403200, tick % 403200, paused, 4, len(folder))
    raw += folder
    raw += struct.pack('>10I', *dimensions, *origin, *size, selected.volume)
    changes = changes or {}
    for z in range(origin[2], origin[2] + size[2]):
        for y in range(origin[1], origin[1] + size[1]):
            for x in range(origin[0], origin[0] + size[0]):
                value = changes.get((x, y, z), default)
                if type(value) is int:
                    raw += bytes([value])
                else:
                    raw += b'\x02' + struct.pack('>IBBBBBBBIHH', *value)
    return decode_capture(bytes(raw), MANIFEST, selected)


def rectangle(x=5, y=3, z=1, width=2, height=2):
    return dict(zip(dig.REGION_KEYS, (x, y, z, width, height)))


def corridor(**kwargs):
    return capture(changes={(x, 3, 1): FLOOR for x in range(1, 5)}, **kwargs)


def source(captured, **changes):
    value = {'generation': 77, 'df_version': MANIFEST.df_version,
             'dfhack_version': MANIFEST.dfhack_version,
             'folder': captured.folder, 'site': captured.site,
             'dimensions': list(captured.dimensions), 'sequence': 8,
             'tick': captured.tick}
    return {**value, **changes}


def scope(captured, *, bounds=(0, 0, 0, 31, 31, 3), protected=()):
    value = {'schema': 'dfmcp.semantic-dig-development/1',
             'endpoint': '127.0.0.1:5000', 'scope': list(bounds),
             'protected': [list(area) for area in protected],
             'sources': {'kind': 'operator-development-source-acceptance/1',
                         'world_folder': captured.folder, 'site_id': captured.site,
                         'df_version': MANIFEST.df_version,
                         'dfhack_version': MANIFEST.dfhack_version,
                         'spatial_generation': 123, 'dig_generation': 77,
                         'map_dimensions': list(captured.dimensions)}}
    return LocatorScope.decode(dig.canonical(value))


class ApproachTests(unittest.TestCase):
    def test_connected_side_stance_has_exact_inspectable_path_and_witness(self):
        observed = corridor()
        approach = Approach(observed, (1, 3, 1))
        approach.verify_source(source(observed))
        target = rectangle()
        self.assertIsNone(approach.blocker(target))
        selected = approach.selected(target)
        self.assertEqual(selected['root'], [1, 3, 1])
        self.assertEqual(selected['stance'], [4, 3, 1])
        self.assertEqual(selected['steps'], 3)
        self.assertEqual(selected['path'], [[x, 3, 1] for x in range(1, 5)])
        self.assertEqual(selected['map_witness'], observed.witness)
        self.assertEqual(selected['map_sha256'], hashlib.sha256(observed.raw).hexdigest())
        self.assertEqual(selected['map_manifest'], MANIFEST.json())
        self.assertEqual(selected, approach.selected(target))
        witness = selected.pop('path_witness')
        self.assertEqual(witness, hashlib.sha256(
            b'dfmcp-mining-approach/1\0' + dig.canonical(selected)).hexdigest())
        for field in ('native_pathfinding_proven', 'mining_reachability_proven',
                      'excavation_safety_proven', 'continuous_stability_proven'):
            self.assertFalse(selected[field])
        self.assertEqual(approach.blocker(rectangle(7, 5, 1, 1, 1)),
                         'no_observed_approach')
        with self.assertRaises(ValueError):
            approach.selected(rectangle(7, 5, 1, 1, 1))

    def test_nearest_stance_and_full_path_have_stable_independent_ties(self):
        observed = capture((5, 5, 1), default=FLOOR, changes={(3, 3, 1): WALL})
        target = rectangle(3, 3, 1, 1, 1)
        selected = Approach(observed, (1, 1, 1)).selected(target)
        self.assertEqual(selected['stance'], [3, 2, 1])  # Same cost as [2,3,1]; lower y wins.
        self.assertEqual(selected['steps'], 3)
        self.assertEqual(selected['path'],
                         [[1, 1, 1], [2, 1, 1], [3, 1, 1], [3, 2, 1]])
        zero = Approach(observed, (3, 2, 1)).selected(target)
        self.assertEqual(zero['steps'], 0)
        self.assertEqual(zero['path'], [[3, 2, 1]])

    def test_corner_contact_does_not_establish_a_side_stance(self):
        observed = capture(changes={(2, 2, 1): FLOOR})
        approach = Approach(observed, (2, 2, 1))
        self.assertEqual(approach.blocker(rectangle(3, 3, 1, 1, 1)),
                         'no_observed_approach')

    def test_vertical_route_needs_both_observed_complementary_stairs(self):
        changes = {(1, 1, 1): tile(shape=6),
                   (1, 1, 2): tile(shape=7), (2, 1, 2): FLOOR}
        target = rectangle(3, 1, 2, 1, 1)
        selected = Approach(capture((3, 1, 2), changes=changes), (1, 1, 1)).selected(target)
        self.assertEqual(selected['path'], [[1, 1, 1], [1, 1, 2], [2, 1, 2]])
        self.assertEqual(selected['steps'], 2)
        for position in ((1, 1, 1), (1, 1, 2)):
            broken = {**changes, position: FLOOR}
            approach = Approach(capture((3, 1, 2), changes=broken), (1, 1, 1))
            self.assertEqual(approach.blocker(target), 'no_observed_approach')

    def test_every_route_exclusion_blocks_an_intermediate_corridor(self):
        excluded = [0, 1, tile(shape=0), tile(shape=1), tile(shape=2), tile(shape=4),
                    tile(shape=5), tile(depth=1), tile(magma=1), tile(dig=1),
                    tile(building=1), tile(units=1), tile(units=2), tile(walkable=0),
                    tile(temperature1=10081), tile(temperature2=10081)]
        for value in excluded:
            with self.subTest(value=value):
                changes = {(x, 3, 1): FLOOR for x in range(1, 5)}
                changes[2, 3, 1] = value
                observed = capture(changes=changes)
                approach = Approach(observed, (1, 3, 1))
                self.assertEqual(approach.blocker(rectangle()), 'no_observed_approach')
                self.assertEqual(observed.raw, approach.capture.raw)
        # The last permitted temperature and valid alternate traffic remain modeled.
        changes = {(x, 3, 1): tile(temperature1=10080, temperature2=10080, traffic=3)
                   for x in range(1, 5)}
        self.assertIsNone(Approach(capture(changes=changes), (1, 3, 1)).blocker(rectangle()))

    def test_invalid_or_occupied_roots_refuse_before_any_dig_use(self):
        for root in ((), (1, 3), [1, 3, 1], (True, 3, 1), (-1, 3, 1),
                     (32768, 3, 1), (127, 127, 31), (5, 3, 1)):
            with self.subTest(root=root), self.assertRaises(ValueError):
                Approach(corridor(), root)
        for value in (0, 1, tile(units=1), tile(building=1), tile(magma=1), tile(dig=1)):
            changes = {(x, 3, 1): FLOOR for x in range(1, 5)}
            changes[1, 3, 1] = value
            with self.subTest(value=value), self.assertRaises(ValueError):
                Approach(capture(changes=changes), (1, 3, 1))

    def test_independent_map_and_dig_generations_join_only_shared_source(self):
        observed = corridor()
        approach = Approach(observed, (1, 3, 1), scope(observed))
        for generation in (77, 992, 2**64 - 2):
            approach.verify_source(source(observed, generation=generation))
        approach.verify_source(source(observed, paused=True))
        for key, value in [('folder', 'other'), ('site', 5), ('tick', 201),
                           ('dimensions', [129, 128, 32]), ('df_version', 'other'),
                           ('dfhack_version', 'other'), ('paused', False),
                           ('generation', 0), ('sequence', True), ('tick', False),
                           ('dimensions', [True, 128, 32]), ('unexpected', True)]:
            with self.subTest(field=key), self.assertRaises(ValueError):
                approach.verify_source(source(observed, **{key: value}))
        incomplete = source(observed)
        incomplete.pop('tick')
        with self.assertRaises(ValueError):
            approach.verify_source(incomplete)

    def test_policy_excludes_routes_and_binds_the_selected_policy(self):
        changes = {(x, 3, 1): FLOOR for x in range(1, 19)}
        observed = capture((22, 5, 1), changes=changes)
        target = rectangle(19, 3, 1, 2, 2)
        permitted = scope(observed)
        unrestricted = Approach(observed, (1, 3, 1), permitted).selected(target)
        self.assertEqual(unrestricted['steps'], 17)
        self.assertEqual(unrestricted['semantic_config_sha256'], permitted.digest)
        protected = scope(observed, protected=((3, 3, 1, 3, 3, 1),))
        self.assertIsNone(protected.blocker(target))  # Target's different write block is allowed.
        self.assertEqual(Approach(observed, (1, 3, 1), protected).blocker(target),
                         'no_observed_approach')
        protected_root = scope(observed, protected=((1, 3, 1, 1, 3, 1),))
        with self.assertRaises(ValueError):
            Approach(observed, (1, 3, 1), protected_root)
        # The only detour leaves the permitted row while both endpoints remain in it.
        changes = {(1, 3, 1): FLOOR, (4, 3, 1): FLOOR,
                   **{(x, 2, 1): FLOOR for x in range(1, 5)}}
        observed = capture(changes=changes)
        self.assertIsNone(Approach(observed, (1, 3, 1)).blocker(rectangle(height=1)))
        narrow = scope(observed, bounds=(0, 3, 0, 15, 3, 3))
        self.assertEqual(Approach(observed, (1, 3, 1), narrow).blocker(rectangle(height=1)),
                         'no_observed_approach')

    def test_map_target_contradictions_cannot_route_through_a_claimed_wall(self):
        for value in (FLOOR, tile(shape=6), 0, 1):
            observed = capture(changes={**{(x, 3, 1): FLOOR for x in range(1, 5)},
                                        (5, 3, 1): value})
            approach = Approach(observed, (1, 3, 1))
            self.assertEqual(approach.blocker(rectangle()), 'no_observed_approach')
        with self.assertRaises(ValueError):
            Approach(corridor(), (1, 3, 1)).blocker(rectangle(x=0))

    def test_supplied_projection_cannot_replace_native_bytes_or_expand_bounds(self):
        observed = corridor()
        changed_tiles = list(observed.tiles)
        changed_tiles[0] = Tile(2, FLOOR)
        for fake in (replace(observed, tick=201), replace(observed, paused=False),
                     replace(observed, site=5), replace(observed, tiles=tuple(changed_tiles)),
                     replace(observed, raw=observed.raw[:-1])):
            with self.subTest(fake=fake.tick), self.assertRaises(ValueError):
                Approach(fake, (1, 3, 1))
        with self.assertRaises(ValueError):
            Approach(corridor(paused=False), (1, 3, 1))
        with self.assertRaises(ValueError):
            Approach(capture((65, 65, 1), default=FLOOR), (1, 1, 1))
        altered = scope(observed)
        altered.sources['df_version'] = 'wrong'
        with self.assertRaises(ValueError):
            Approach(observed, (1, 3, 1), altered)

    def test_all_small_obstacle_maps_match_independent_distance_relaxation(self):
        target = rectangle(3, 3, 1, 1, 1)
        positions = [(x, y, 1) for y in range(1, 4) for x in range(1, 4)]
        for mask in range(256):
            changes = {positions[i]: 1 for i in range(8) if mask & (1 << i)}
            changes[3, 3, 1] = WALL
            observed = capture((3, 3, 1), default=FLOOR, changes=changes)
            if mask & 1:
                with self.assertRaises(ValueError):
                    Approach(observed, (1, 1, 1))
                continue
            allowed = {position for i, position in enumerate(positions[:8])
                       if not mask & (1 << i)}
            known = {position: 100 for position in allowed}
            known[1, 1, 1] = 0
            for _ in range(9):
                for a in allowed:
                    for b in allowed:
                        if sum(abs(x - y) for x, y in zip(a, b)) == 1:
                            known[b] = min(known[b], known[a] + 1)
            choices = [(known[p], p[1], p[0], p) for p in ((3, 2, 1), (2, 3, 1))
                       if known.get(p, 100) < 100]
            approach = Approach(observed, (1, 1, 1))
            if not choices:
                self.assertEqual(approach.blocker(target), 'no_observed_approach', mask)
                continue
            expected = min(choices)
            selected = approach.selected(target)
            self.assertEqual((selected['steps'], selected['stance']),
                             (expected[0], list(expected[3])), mask)
            self.assertEqual(len(selected['path']), expected[0] + 1, mask)
            self.assertTrue(all(tuple(p) in allowed for p in selected['path']), mask)
            for a, b in zip(selected['path'], selected['path'][1:]):
                self.assertEqual(sum(abs(x - y) for x, y in zip(a, b)), 1, mask)

    def test_maximum_map_keeps_a_complete_long_path_within_output_limit(self):
        origin = (32000, 32000, 5)
        changes = {}
        for row in range(16):
            y = origin[1] + 2 * row
            for x in range(origin[0], origin[0] + 128):
                changes[x, y, 5] = FLOOR
            if row != 15:
                x = origin[0] + (127 if row % 2 == 0 else 0)
                changes[x, y + 1, 5] = FLOOR
        observed = capture((128, 32, 1), origin=origin, dimensions=(32768, 32768, 32),
                           changes=changes)
        self.assertEqual(observed.region.volume, MAX_TILES)
        target = rectangle(32000, 32031, 5, 1, 1)
        selected = Approach(observed, origin).selected(target)
        self.assertEqual(selected['steps'], 2062)
        self.assertEqual(len(selected['path']), 2063)
        self.assertEqual(selected['stance'], [32000, 32030, 5])
        self.assertLess(len(dig.canonical(selected)), MAX_OUTPUT)

    def test_deadline_guard_survives_decode_routing_filter_and_publication(self):
        observed = corridor()
        calls = []
        Approach(observed, (1, 3, 1), guard=lambda: calls.append(1))
        for stop in range(1, len(calls) + 1):
            count = 0
            def guard():
                nonlocal count
                count += 1
                if count == stop:
                    raise TimeoutError('deadline expired')
            with self.subTest(stop=stop), self.assertRaises(TimeoutError):
                Approach(observed, (1, 3, 1), guard=guard)
        revoked = False
        def guard():
            if revoked:
                raise TimeoutError('deadline expired')
        approach = Approach(observed, (1, 3, 1), guard=guard)
        revoked = True
        for call in (lambda: approach.blocker(rectangle()),
                     lambda: approach.selected(rectangle()),
                     lambda: approach.verify_source(source(observed))):
            with self.assertRaises(TimeoutError):
                call()


if __name__ == '__main__':
    unittest.main()
