"""Exercise bracketed multi-window discovery, source refusal and the real CLI.

Protocol peers are joined test doubles, not DFHack or live fortress evidence.
"""
from contextlib import redirect_stdout
from dataclasses import replace
from io import StringIO
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import unittest
from unittest.mock import patch

import dig_designation_client as dig
import excavation_observer as native
import locate_mining_approach as live
from test_dig_designation_client import MANIFEST, Peer, TOKEN
from test_dig_target_locator import Terrain, rectangle, walls_in
from test_route_furniture_allocation import capture

ROOT = Path(__file__).resolve().parents[1]
DOMAIN = rectangle(10, 10, 2, 16, 5)
STAGING = (24, 12, 2)
FIRST = rectangle(11, 11, 2, 2, 2)
TARGET = rectangle(19, 11, 2, 2, 2)
MAP_TOKEN = b'm' * 32
MAP_MANIFEST = native.Manifest(91, MANIFEST['df_version'], MANIFEST['dfhack_version'])


def environment(address='127.0.0.1:5000'):
    env = {key: value for key, value in os.environ.items() if not key.startswith('DFMCP_')}
    env.update({live.OPT_IN: '1', live.ENDPOINT: address,
                'DFMCP_MAP_TOKEN': MAP_TOKEN.decode(), 'DFMCP_DIG_TOKEN': TOKEN.decode()})
    return env


def terrain_map(*, tick=100, changes=None, generation=91):
    walls = walls_in(FIRST) | walls_in(TARGET) | {(16, y, 2) for y in range(10, 15)}
    altered = {(y - 10) * 16 + x - 10: (1, 2, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
               for x, y, _ in walls}
    altered.update(changes or {})
    region = native.Region((10, 10, 2), (16, 5, 1))
    raw = capture(region.size, origin=region.origin, changes=altered, folder='region-test',
                  site=1, tick=tick, dimensions=(128, 128, 32))
    return native.decode_capture(raw, replace(MAP_MANIFEST, generation=generation), region)


def connected_map():
    floor = (1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015)
    return terrain_map(changes={row * 16 + 6: floor for row in range(5)})


def changed_dig_cells(reply, changes):
    """Independently encode changed cells, retaining the exact native halo layout."""
    names = ('tiletype', 'designation_other', 'occupancy', 'priority', 'cooldown',
             'block_other', 'temperature1', 'temperature2', 'dig', 'hazards', 'flags')
    observed = reply['observation']
    raw = bytearray(reply['raw'][:observed['cells'][0]['offset']])
    for original in observed['cells']:
        cell = {**original, **changes.get(tuple(original['coordinate']), {})}
        raw.append(cell['presence'])
        if cell['presence'] == 2:
            raw.extend(struct.pack('>IIIIIIHHBBB', *(cell[name] for name in names)))
    value = bytes(raw)
    return {**reply, 'raw': value, 'observation': dig.observation(value, observed['region'])}


class Ports:
    def __init__(self, before=None, after=None):
        self.captures = [before or terrain_map(), after or before or terrain_map()]
        self.game = Terrain(walls_in(FIRST) | walls_in(TARGET))
        self.events = []
        self.on_map = None
        self.on_dig = None

    def map(self, authority, region, budget):
        outer = self
        outer.events.append('map_open')

        class Port:
            closed = False

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                self.closed = True
                outer.events.append('map_closed')

            def observe(self):
                value = outer.captures.pop(0)
                if outer.on_map is not None:
                    outer.on_map()
                return value

        return Port()

    def dig(self, authority, budget):
        outer = self
        outer.events.append('dig_open')

        class Port:
            closed = False
            address = authority.address
            manifest = dict(MANIFEST)

            def __enter__(self):
                return self

            def __exit__(self, *_args):
                self.closed = True
                outer.events.append('dig_closed')

            def remaining(self):
                return budget.remaining()

            def observe(self, selected):
                self.remaining()
                result = outer.game.observe(selected)
                return result if outer.on_dig is None else outer.on_dig(result)

        return Port()


class JoinedPeer(Peer):
    """Three sequential connections on one endpoint; only two read profiles."""
    def __init__(self, after=None, *, transform=None, connections=3):
        self.maps = [terrain_map(), after or terrain_map()]
        self.terrain = Terrain(walls_in(FIRST) | walls_in(TARGET))
        self.calls = []
        self.transform = transform
        super().__init__(None, connections=connections)

    def serve_one(self):
        try:
            sock, _ = self.listener.accept()
            self.connection = sock
            sock.settimeout(3)
            with sock:
                assert self.exact(sock, 12) == b'DFHack?\n' + struct.pack('<i', 1)
                self.send(b'DFHack!\n' + struct.pack('<i', 1))
                family, index = None, 0
                while True:
                    method, size = struct.unpack('<h2xi', self.exact(sock, 8))
                    assert 0 <= size <= 2048
                    fields = dig.decode(self.exact(sock, size), 14)
                    if method == 0:
                        new_family = {b'dfmcp_map_v1_5': 'map', b'dfmcp_dig_v1_16': 'dig'}[fields[4]]
                        assert family in (None, new_family)
                        family = new_family
                        names = ('Handshake', 'ReadObservation') if family == 'map' else dig.METHODS
                        package = b'dfmcp.map.v1_5' if family == 'map' else b'dfmcp.dig.v1_16'
                        assert fields[1] == names[index].encode()
                        assert fields[2] == package + b'.Request' and fields[3] == package + b'.Reply'
                        self.response({1: 2 + index})
                        index += 1
                        continue
                    assert index == len(names) and 2 <= method < 2 + len(names)
                    operation = names[method - 2]
                    assert operation in ('Handshake', 'ReadObservation', 'ReadDesignation')
                    self.calls.append((family, operation))
                    version = 5 if family == 'map' else 16
                    assert fields[1] == (MAP_TOKEN if family == 'map' else TOKEN)
                    assert fields[3] == 1 and fields[4] == version
                    assert 16 <= len(fields[2]) <= 64
                    response = {1: 1, 2: 0, 3: fields[2], 4: 1, 5: version,
                                6: 91 if family == 'map' else MANIFEST['generation'],
                                7: MANIFEST['df_version'].encode(), 8: MANIFEST['dfhack_version'].encode()}
                    if family == 'map':
                        assert set(fields) == set(range(1, 12))
                        assert tuple(fields[i] for i in range(5, 11)) == (10, 10, 2, 16, 5, 1)
                        if operation == 'ReadObservation':
                            value = self.maps.pop(0)
                            response[6], response[9] = value.manifest.generation, value.raw
                    elif operation == 'ReadDesignation':
                        assert set(fields) == set(range(1, 10))
                        region = dict(zip(dig.REGION_KEYS, (fields[i] for i in range(5, 10))))
                        reply = self.terrain.observe(region)
                        if self.transform is not None:
                            reply = self.transform(reply)
                        response[9] = reply['raw']
                    else:
                        assert set(fields) == {1, 2, 3, 4}
                    self.response(response)
        except (EOFError, ConnectionResetError, BrokenPipeError):
            pass
        except BaseException as cause:
            self.errors.append(cause)


class ApproachWorkflowTests(unittest.TestCase):
    def execute(self, ports, **kwargs):
        authority = live.Authority.load()
        budget = live.Budget(10000, authority.guard)
        return live.run(DOMAIN, STAGING, authority, budget,
                        map_factory=ports.map, dig_factory=ports.dig, **kwargs)

    def test_skips_isolated_wall_and_finds_second_window_with_complete_route(self):
        ports = Ports()
        with patch.dict(os.environ, environment(), clear=True):
            result = self.execute(ports)
        self.assertEqual(result['target'], TARGET)
        self.assertEqual(result['windows_read'], 2)
        self.assertGreater(result['rejected_origin_counts_by_blocker']['no_observed_approach'], 0)
        route = result['approach']
        self.assertEqual(route['path'][0], list(STAGING))
        self.assertEqual(route['path'][-1], route['stance'])
        self.assertEqual(route['steps'], len(route['path']) - 1)
        self.assertEqual(result['approach_source']['manifest']['generation'], 91)
        self.assertEqual(result['source']['generation'], 7)
        self.assertFalse(result['unit_path_proven'])
        self.assertFalse(result['atomic_snapshot_proven'])
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed',
                                       'map_open', 'map_closed'])

    def test_conflicting_map_and_dig_temperatures_refuse_before_selection(self):
        ports = Ports()
        ports.game.changed_temperatures[TARGET['x'], TARGET['y'], TARGET['z']] = 10016
        with patch.dict(os.environ, environment(), clear=True), self.assertRaises(dig.Rejected):
            self.execute(ports)
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_every_shared_field_is_joined_even_before_an_empty_page(self):
        # This cell is only halo for the native window, inside the Map region.
        # Its contradiction must refuse even when no target in the window passes.
        point = (18, 10, 2)
        variants = ({'presence': 0}, {'presence': 1}, {'tiletype': 2}, {'dig': 1},
                    {'temperature1': 10016}, {'temperature2': 10016},
                    {'hazards': 1}, {'hazards': 8}, {'flags': 1})
        for change in variants:
            ports = Ports()
            ports.game.walls.clear()
            ports.on_dig = lambda reply, change=change: changed_dig_cells(reply, {point: change})
            with self.subTest(change=change), patch.dict(os.environ, environment(), clear=True), \
                    self.assertRaises(dig.Rejected):
                self.execute(ports, max_windows=1)
            self.assertEqual(len(ports.game.calls), 1)
            self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_map_building_and_unit_occupancy_cannot_disappear_in_dig(self):
        for field, value in ((6, 1), (7, 1), (7, 2)):
            attributes = [1, 3, 0, 0, 0, 0, 0, 0, 1, 10015, 10015]
            attributes[field] = value
            ports = Ports(before=terrain_map(changes={8: tuple(attributes)}))
            with self.subTest(field=field, value=value), \
                    patch.dict(os.environ, environment(), clear=True), \
                    self.assertRaises(dig.Rejected):
                self.execute(ports)
            self.assertEqual(len(ports.game.calls), 1)

    def test_nonshared_native_flags_do_not_invent_map_contradictions(self):
        # Item-only occupancy has no Map occupancy field; liquid_type can remain
        # magma while depth is zero. Constructed walls need not be natural walls.
        variants = (
            (None, {(18, 10, 2): {'flags': 4}}),
            ({8: (1, 3, 0, 1, 0, 0, 0, 0, 1, 10015, 10015)}, {}),
            (None, {(16, 10, 2): {'flags': 0}}),
        )
        for map_changes, dig_changes in variants:
            ports = Ports(before=terrain_map(changes=map_changes))
            ports.on_dig = lambda reply, changes=dig_changes: changed_dig_cells(reply, changes)
            with self.subTest(map=map_changes, dig=dig_changes), \
                    patch.dict(os.environ, environment(), clear=True):
                result = self.execute(ports)
            self.assertEqual(result['target'], TARGET)

    def test_matching_hidden_and_missing_cells_keep_negative_evidence_bounded(self):
        point = (TARGET['x'], TARGET['y'], TARGET['z'])
        for presence in (0, 1):
            index = (point[1] - 10) * 16 + point[0] - 10
            ports = Ports(before=terrain_map(changes={index: presence}))
            ports.on_dig = lambda reply, presence=presence: changed_dig_cells(
                reply, {point: {'presence': presence}})
            with self.subTest(presence=presence), patch.dict(os.environ, environment(), clear=True):
                result = self.execute(ports)
            self.assertEqual(result['status'], 'no_eligible_target_observed')
            self.assertIsNone(result['target'])
            self.assertFalse(result['global_unreachability_proven'])
            self.assertEqual(result['approach_source']['map_reads'], 2)

    def test_dig_projection_cannot_substitute_native_bytes_at_winner_reread(self):
        ports = Ports()
        def substitute(reply):
            if len(ports.game.calls) == 3:
                reply['observation']['witness'] = '0' * 64
            return reply
        ports.on_dig = substitute
        with patch.dict(os.environ, environment(), clear=True), self.assertRaises(dig.Rejected):
            self.execute(ports)
        self.assertEqual(ports.game.calls[-1], TARGET)
        self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_shared_cell_join_keeps_the_original_guard_and_source(self):
        observed = terrain_map()
        armed, count = False, 0
        def guard():
            nonlocal count
            if armed:
                count += 1
                if count == 4:
                    raise TimeoutError('original request deadline expired')
        approach = live.Approach(observed, STAGING, guard=guard)
        game = Terrain(walls_in(FIRST) | walls_in(TARGET))
        reply = game.observe(rectangle(10, 10, 2, 8, 5))
        original = observed.raw
        armed = True
        with self.assertRaises(TimeoutError):
            approach.verify_observation(reply)
        self.assertEqual(count, 4)
        self.assertEqual(approach.capture.raw, original)

    def test_cli_refuses_conflicting_native_cells_without_returning_a_target(self):
        point = (TARGET['x'], TARGET['y'], TARGET['z'])
        transform = lambda reply: changed_dig_cells(reply, {point: {'temperature1': 10016}})
        with JoinedPeer(transform=transform, connections=2) as peer:
            command = [sys.executable, str(ROOT / 'scripts/locate_mining_approach.py')]
            for key, value in DOMAIN.items():
                command.extend(['--' + key, str(value)])
            command.extend(['--approach-from', *map(str, STAGING)])
            process = subprocess.run(command, env=environment(peer.address),
                                     capture_output=True, text=True, timeout=10)
        self.assertEqual(process.returncode, 2, process.stderr)
        result = json.loads(process.stdout)
        self.assertFalse(result['ok'])
        self.assertNotIn('target', result)
        self.assertNotIn('approach', result)
        self.assertEqual(peer.calls[-1], ('dig', 'ReadDesignation'))
        self.assertEqual(sum(operation == 'ReadDesignation' for _, operation in peer.calls), 2)
        self.assertNotIn(TOKEN.decode(), process.stdout)
        self.assertNotIn(MAP_TOKEN.decode(), process.stdout)

    def test_changed_map_or_incarnation_cannot_publish_a_target(self):
        changed = terrain_map(changes={0: (1, 3, 0, 0, 0, 0, 0, 0, 1, 10016, 10015)})
        for after in (changed, terrain_map(tick=101), terrain_map(generation=92)):
            ports = Ports(after=after)
            with self.subTest(after=after.witness), patch.dict(os.environ, environment(), clear=True):
                with self.assertRaises(ValueError):
                    self.execute(ports)
            self.assertEqual(ports.events[-1], 'map_closed')

    def test_wrong_dig_source_closes_before_second_map(self):
        for key, value in (('tick', 101), ('folder', 'other'), ('site', 2),
                           ('dimensions', (129, 128, 32)), ('dfhack_version', 'other')):
            ports = Ports()
            setattr(ports.game, key, value)
            with self.subTest(key=key), patch.dict(os.environ, environment(), clear=True):
                with self.assertRaises(ValueError):
                    self.execute(ports)
            self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_invalid_scope_or_route_root_stops_before_dig_contact(self):
        blocked_root = terrain_map(changes={46: 1})
        ports = Ports(before=blocked_root)
        with patch.dict(os.environ, environment(), clear=True), self.assertRaises(ValueError):
            self.execute(ports)
        self.assertEqual(ports.events, ['map_open', 'map_closed'])
        for area, root in ((dict(DOMAIN, width=128, height=128), STAGING),
                           (DOMAIN, (9, 12, 2)), (DOMAIN, (True, 12, 2))):
            ports = Ports()
            with patch.dict(os.environ, environment(), clear=True):
                authority = live.Authority.load()
                with self.assertRaises(ValueError):
                    live.run(area, root, authority, live.Budget(10000, authority.guard),
                             map_factory=ports.map, dig_factory=ports.dig)
            self.assertEqual(ports.events, [])

    def test_partial_page_brackets_negative_then_fresh_page_finds_target(self):
        with patch.dict(os.environ, environment(), clear=True):
            first = self.execute(Ports(), max_windows=1)
            second = self.execute(Ports(), max_windows=1, start_window=first['next_window'])
        self.assertEqual(first['status'], 'window_budget_exhausted')
        self.assertIsNone(first['target'])
        self.assertEqual(first['approach_source']['map_reads'], 2)
        self.assertFalse(first['entire_domain_examined'])
        self.assertEqual(second['target'], TARGET)
        self.assertFalse(second['entire_domain_examined'])

    def test_revocation_and_expired_shared_deadline_stop_after_closing_map(self):
        for mode in ('authority', 'deadline'):
            ports = Ports()
            with patch.dict(os.environ, environment(), clear=True):
                authority = live.Authority.load()
                budget = live.Budget(10000, authority.guard)
                if mode == 'authority':
                    ports.on_map = lambda: os.environ.__setitem__(live.OPT_IN, '0')
                else:
                    ports.on_map = lambda: setattr(budget, 'deadline', 0)
                with self.assertRaises(ValueError):
                    live.run(DOMAIN, STAGING, authority, budget,
                             map_factory=ports.map, dig_factory=ports.dig)
            self.assertEqual(ports.events, ['map_open', 'map_closed'])

    def test_read_client_refuses_every_effect_before_native_invocation(self):
        client = object.__new__(live.DigReadClient)
        with patch.object(dig.Client, '_invoke') as invoke:
            for name in ('PrepareDesignation', 'CommitDesignation', 'CancelDesignation', 'QueryDesignation'):
                with self.subTest(name=name), self.assertRaises(dig.Rejected):
                    client._invoke(name, {})
            invoke.assert_not_called()

    def test_cli_reads_both_profiles_on_same_endpoint_and_refuses_changed_bracket(self):
        for changed in (False, True):
            with self.subTest(changed=changed), JoinedPeer(after=terrain_map(tick=101) if changed else None) as peer:
                command = [sys.executable, str(ROOT / 'scripts/locate_mining_approach.py')]
                for key, value in DOMAIN.items():
                    command.extend(['--' + key, str(value)])
                command.extend(['--approach-from', *map(str, STAGING)])
                process = subprocess.run(command, env=environment(peer.address),
                                         capture_output=True, text=True, timeout=10)
            self.assertEqual(process.returncode, 2 if changed else 0, process.stderr)
            result = json.loads(process.stdout)
            self.assertEqual(result['ok'], not changed)
            if not changed:
                self.assertEqual(result['target'], TARGET)
                self.assertGreater(result['wire_bytes'], 0)
                self.assertLess(result['wire_bytes'], live.MAX_WIRE_BYTES)
            self.assertEqual(peer.calls[:2], [('map', 'Handshake'), ('map', 'ReadObservation')])
            self.assertEqual(peer.calls[-2:], [('map', 'Handshake'), ('map', 'ReadObservation')])
            self.assertNotIn(TOKEN.decode(), process.stdout)
            self.assertNotIn(MAP_TOKEN.decode(), process.stdout)


class ShortestApproachTests(unittest.TestCase):
    def execute(self, ports, selection='shortest_approach', **kwargs):
        return ApproachWorkflowTests().execute(ports, selection=selection, **kwargs)

    def test_later_shorter_target_uses_full_scan_and_one_final_reread(self):
        first_ports, shortest_ports = Ports(before=connected_map()), Ports(before=connected_map())
        with patch.dict(os.environ, environment(), clear=True):
            first = self.execute(first_ports, selection='first')
            result = self.execute(shortest_ports)
        self.assertEqual(first['target'], FIRST)
        self.assertEqual(first['approach']['steps'], 13)
        self.assertEqual(first['windows_read'], 1)
        self.assertEqual(len(first_ports.game.calls), 2)
        self.assertNotIn('selection', first)
        self.assertEqual(result['target'], TARGET)
        self.assertEqual(result['approach']['steps'], 3)
        self.assertEqual(result['windows_read'], result['total_windows'])
        self.assertEqual(result['origins_examined'], 60)
        self.assertTrue(result['entire_domain_examined'])
        self.assertIsNone(result['next_window'])
        self.assertEqual(len(shortest_ports.game.calls), 4)
        self.assertEqual(shortest_ports.game.calls[-1], TARGET)
        self.assertNotEqual(shortest_ports.game.calls[-2], TARGET)

    def test_selection_witness_binds_all_windows_model_request_and_exact_winner(self):
        captures = []
        ports = Ports(before=connected_map())
        def remember(reply):
            captures.append(reply)
            return reply
        ports.on_dig = remember
        with patch.dict(os.environ, environment(), clear=True):
            result = self.execute(ports)
        proof = result['selection']
        self.assertEqual(proof['rank_order'], ['steps', 'z', 'y', 'x'])
        self.assertEqual(proof['selected_rank'], [3, 2, 11, 19])
        self.assertEqual(proof['eligible_targets'], 2)
        self.assertEqual(proof['origins_examined'], proof['total_origins'])
        self.assertEqual(proof['windows_examined'], proof['total_windows'])
        self.assertEqual(proof['source'], result['source'])
        self.assertEqual(proof['route_source']['root'], list(STAGING))
        self.assertEqual(proof['route_source']['map_witness'], result['approach_source']['witness'])
        self.assertEqual(proof['selected_window_witness'], result['window_witness'])
        self.assertEqual(proof['selected_path_witness'], result['approach']['path_witness'])
        self.assertEqual(proof['selected_native_witness'], hashlib.sha256(captures[-1]['raw']).hexdigest())
        self.assertTrue(proof['minimum_for_observed_candidates'])
        self.assertFalse(proof['atomic_snapshot_proven'])
        self.assertFalse(proof['continuous_stability_proven'])
        scan = hashlib.sha256(b'dfmcp-mining-approach-window-scan/1\0')
        for index, observed in enumerate(captures[:-1]):
            region = observed['observation']['region']
            scan.update(struct.pack('>6I', index, *(region[key] for key in ('x', 'y', 'z', 'width', 'height'))))
            scan.update(hashlib.sha256(observed['raw']).digest())
        self.assertEqual(proof['scan_witness'], scan.hexdigest())
        without_witness = {key: value for key, value in proof.items() if key != 'witness'}
        raw = json.dumps(without_witness, sort_keys=True, separators=(',', ':'), ensure_ascii=True).encode('ascii')
        self.assertEqual(proof['witness'], hashlib.sha256(
            b'dfmcp-mining-approach-selection/1\0' + raw).hexdigest())

        # A valid Dig-only change in a nonwinning window leaves the selected
        # path and exact winner unchanged, but must change the complete scan proof.
        changed = Ports(before=connected_map())
        changed.on_dig = lambda reply: changed_dig_cells(reply, {(10, 10, 2): {'priority': 1234}})
        with patch.dict(os.environ, environment(), clear=True):
            other = self.execute(changed)
            narrowed = self.execute(Ports(before=connected_map()), max_windows=4)
        self.assertEqual(other['target'], result['target'])
        self.assertEqual(other['approach'], result['approach'])
        self.assertEqual(other['expected_witness'], result['expected_witness'])
        self.assertNotEqual(other['selection']['scan_witness'], proof['scan_witness'])
        self.assertNotEqual(other['selection']['witness'], proof['witness'])
        self.assertEqual(narrowed['selection']['scan_witness'], proof['scan_witness'])
        self.assertNotEqual(narrowed['selection']['witness'], proof['witness'])

    def test_empty_complete_scan_has_no_minimum_or_winner_claim(self):
        ports = Ports(before=connected_map())
        ports.game.walls.clear()
        with patch.dict(os.environ, environment(), clear=True):
            result = self.execute(ports)
        self.assertEqual(result['status'], 'no_eligible_target_observed')
        self.assertTrue(result['entire_domain_examined'])
        self.assertIsNone(result['target'])
        self.assertEqual(len(ports.game.calls), result['total_windows'])
        proof = result['selection']
        self.assertEqual(proof['eligible_targets'], 0)
        self.assertFalse(proof['minimum_for_observed_candidates'])
        self.assertIsNone(proof['selected_rank'])
        self.assertIsNone(proof['selected_native_witness'])
        self.assertIsNone(proof['selected_path_witness'])
        self.assertEqual(result['approach_source']['map_reads'], 2)
        self.assertFalse(result['global_unreachability_proven'])

    def test_ranking_preserves_semantic_scope_and_ordinary_mine_handoff(self):
        from dig_locator_scope import LocatorScope
        from test_dig_locator_scope import settings
        config = settings()
        # This protected point is outside the route observation but shares the
        # nearer target's scheduling block. The farther target remains allowed.
        config['protected'] = [[31, 0, 2, 31, 0, 2]]
        scope = LocatorScope.decode(dig.canonical(config))
        with patch.dict(os.environ, environment(), clear=True):
            result = self.execute(Ports(before=connected_map()), scope=scope)
        self.assertEqual(result['target'], FIRST)
        self.assertEqual(result['approach']['steps'], 13)
        self.assertEqual(result['mcp_target'], [11, 11, 2, 2, 2])
        self.assertNotIn('confirm_plan', result)
        self.assertEqual(result['selection']['eligible_targets'], 1)
        self.assertEqual(result['selection']['route_source']['semantic_config_sha256'], scope.digest)
        self.assertEqual(result['selection']['selected_native_witness'], result['native_dig_witness'])
        self.assertGreater(result['rejected_origin_counts_by_blocker']['protected_scheduling_blocks'], 0)

    def test_cli_partial_domain_refuses_before_any_native_contact(self):
        base = ['--selection', 'shortest_approach', '--approach-from', *map(str, STAGING)]
        for key, value in DOMAIN.items():
            base.extend(['--' + key, str(value)])
        for extra in (['--max-windows', '1'], ['--start-window', '1']):
            output = StringIO()
            with self.subTest(extra=extra), patch.dict(os.environ, environment(), clear=True), \
                    patch.object(dig.socket, 'socket') as socket, redirect_stdout(output):
                self.assertEqual(live.main(base + extra), 2)
            socket.assert_not_called()
            result = json.loads(output.getvalue())
            self.assertFalse(result['ok'])
            self.assertNotIn('selection', result)

    def test_late_deadline_revocation_and_contradiction_discard_the_best(self):
        for failure in ('deadline', 'authority', 'cell'):
            ports = Ports(before=connected_map())
            with self.subTest(failure=failure), patch.dict(os.environ, environment(), clear=True):
                authority = live.Authority.load()
                budget = live.Budget(60000, authority.guard)
                def fail_late(reply):
                    if len(ports.game.calls) == 3:
                        if failure == 'deadline':
                            budget.deadline = 0
                        elif failure == 'authority':
                            os.environ[live.OPT_IN] = '0'
                        else:
                            return changed_dig_cells(reply, {(25, 10, 2): {'temperature2': 10016}})
                    return reply
                ports.on_dig = fail_late
                with self.assertRaises(dig.Rejected):
                    live.run(DOMAIN, STAGING, authority, budget, selection='shortest_approach',
                             map_factory=ports.map, dig_factory=ports.dig)
            self.assertEqual(len(ports.game.calls), 3)
            self.assertEqual(ports.events, ['map_open', 'map_closed', 'dig_open', 'dig_closed'])

    def test_cli_shortest_selection_and_final_bracket_failure_use_only_reads(self):
        for changed in (False, True):
            observed = connected_map()
            with self.subTest(changed=changed), JoinedPeer() as peer:
                peer.maps = [observed, terrain_map(tick=101) if changed else observed]
                command = [sys.executable, str(ROOT / 'scripts/locate_mining_approach.py'),
                           '--selection', 'shortest_approach', '--approach-from', *map(str, STAGING)]
                for key, value in DOMAIN.items():
                    command.extend(['--' + key, str(value)])
                process = subprocess.run(command, env=environment(peer.address),
                                         capture_output=True, text=True, timeout=10)
            self.assertEqual(process.returncode, 2 if changed else 0, process.stderr)
            result = json.loads(process.stdout)
            self.assertEqual(result['ok'], not changed)
            self.assertEqual(sum(operation == 'ReadDesignation' for _, operation in peer.calls), 4)
            self.assertTrue(all(operation in ('Handshake', 'ReadObservation', 'ReadDesignation')
                                for _, operation in peer.calls))
            if changed:
                self.assertNotIn('target', result)
                self.assertNotIn('selection', result)
            else:
                self.assertEqual(result['target'], TARGET)
                self.assertEqual(result['approach']['steps'], 3)
                self.assertEqual(result['selection']['coverage'], 'complete_requested_scan')
                self.assertTrue(result['entire_domain_examined'])
            self.assertNotIn(TOKEN.decode(), process.stdout)
            self.assertNotIn(MAP_TOKEN.decode(), process.stdout)


if __name__ == '__main__':
    unittest.main()
