"""Joined Map/Tree discovery against strict fragmented TCP peers and its CLI.

These independent peers assert both protocol namespaces, credentials and exact
read-only request shapes. They are deterministic fixtures, not live admission.
"""
from __future__ import annotations

import contextlib
import io
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

import locate_tree_harvest as tree
import locate_tree_harvest_approach as live
from build_placement_wire import canonical
from test_construction_monitor_rpc import NativePeer, read_message, wire_message
from test_locate_tree_harvest import host_config
from test_tree_harvest_approach import (
    FIRST, SECOND, STAGING, REGION, READ_SCOPE, VERSION, MAP_TOKEN, TREE_TOKEN,
    environment, terrain, tree_capture,
)
from test_tree_harvest_capture import absent, encoded


class JoinedPeer:
    """Accept each next profile only after the previous socket reaches EOF."""
    def __init__(self, *, before=None, after=None, captures=None, alter=None, lose=None):
        self.before = terrain() if before is None else before
        self.after = self.before if after is None else after
        ordinary = {root: tree_capture(root, self.before) for root in (FIRST, SECOND)}
        self.captures = captures or (lambda root, _read: ordinary.get(root, absent(root)))
        self.alter, self.lose = alter, lose
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(3)
        self.listener.settimeout(0.1)
        self.address = '%s:%d' % self.listener.getsockname()
        self.calls, self.events, self.error = [], [], None
        self.wire_bytes = 0
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.serve)

    def receive(self, sock, count):
        value = NativePeer.exact(sock, count)
        self.wire_bytes += len(value)
        return value

    def send(self, sock, value):
        # Non-frame-aligned writes exercise both native clients' exact reads.
        for offset in range(0, len(value), 47):
            chunk = value[offset:offset + 47]
            sock.sendall(chunk)
            self.wire_bytes += len(chunk)

    def serve(self):
        try:
            index = 0
            while not self.stop.is_set() and index < 3:
                try:
                    sock, _address = self.listener.accept()
                except socket.timeout:
                    continue
                family = 'tree' if index == 1 else 'map'
                stage = ('before_map', 'tree', 'after_map')[index]
                observed_map = self.before if index == 0 else self.after
                self.events.append((stage, 'open'))
                with sock:
                    sock.settimeout(5)
                    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                    try:
                        self.connection(sock, family, stage, observed_map)
                    except (EOFError, BrokenPipeError, ConnectionResetError):
                        pass
                self.events.append((stage, 'closed'))
                index += 1
        except BaseException as error:
            self.error = error
        finally:
            self.listener.close()

    def connection(self, sock, family, stage, observed_map):
        assert self.receive(sock, 12) == b'DFHack?\n\x01\0\0\0'
        self.send(sock, b'DFHack!\n\x01\0\0\0')
        methods, nonce, reads = {}, None, 0
        package = b'dfmcp.map.v1_5' if family == 'map' else b'dfmcp.tree_harvest.v1_21'
        plugin = b'dfmcp_map_v1_5' if family == 'map' else b'dfmcp_tree_harvest_v1_21'
        names = ('Handshake', 'ReadObservation') if family == 'map' else tree.METHODS
        while True:
            method, size = struct.unpack('<h2xi', self.receive(sock, 8))
            assert 0 <= size <= 2048
            fields = read_message(self.receive(sock, size))
            if method == 0:
                name = fields[1].decode('ascii')
                assert name in names and name not in methods.values(), 'effectful or duplicate binding'
                assert fields == {1: name.encode(), 2: package + b'.Request',
                                  3: package + b'.Reply', 4: plugin}
                identity = 2 + len(methods)
                methods[identity] = name
                tag, reply = 'bind', {1: identity}
                self.calls.append((stage, 'bind', name))
            else:
                assert len(methods) == 2 and method in methods
                tag = methods[method]
                expected_token = MAP_TOKEN if family == 'map' else TREE_TOKEN
                assert fields[1] == expected_token.encode(), 'cross-profile credential substitution'
                assert type(fields[2]) is bytes and len(fields[2]) == 32
                assert nonce is None or fields[2] == nonce
                nonce = fields[2]
                minor = 5 if family == 'map' else 21
                assert fields[3] == 1 and fields[4] == minor
                generation = observed_map.manifest.generation if family == 'map' else 7
                reply = {1: 1, 2: 0, 3: nonce, 4: 1, 5: minor, 6: generation,
                         7: VERSION[0].encode(), 8: VERSION[1].encode()}
                if family == 'map':
                    assert set(fields) == set(range(1, 12))
                    assert tuple(fields[k] for k in range(5, 11)) == REGION.origin + REGION.size
                    assert fields[11] == max(1024, 575 + 20 * REGION.volume)
                    self.calls.append((stage, tag))
                    if tag == 'ReadObservation':
                        reads += 1
                        assert reads == 1
                        reply[9] = observed_map.raw
                    else:
                        assert tag == 'Handshake' and reads == 0
                else:
                    reply.update({12: 0, 13: 0})
                    if tag == 'Handshake':
                        assert set(fields) == {1, 2, 3, 4} and reads == 0
                        self.calls.append((stage, tag))
                    else:
                        assert tag == 'ReadTreeHarvest' and set(fields) == {1, 2, 3, 4, 6, 7, 8}
                        root = tuple(fields[k] for k in (6, 7, 8))
                        reads += 1
                        self.calls.append((stage, tag, root))
                        reply[9] = self.captures(root, reads)
            if self.lose == (stage, tag, reads):
                return
            if self.alter is not None:
                self.alter(stage, tag, reads, reply)
            if tag in ('ReadObservation', 'ReadTreeHarvest'):
                notice = b'fixture read only'
                self.send(sock, struct.pack('<h2xi', -3, len(notice)) + notice)
            raw = wire_message(reply)
            self.send(sock, struct.pack('<h2xi', -1, len(raw)) + raw)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.stop.set()
        self.thread.join(6)
        assert not self.thread.is_alive(), 'joined peer did not quiesce'
        if self.error is not None:
            raise self.error

    def run(self, *extra, child=False, host=False, extra_environment=None):
        args = ['--x', str(FIRST[0]), '--y', '15', '--z', '2', '--width', '12', '--height', '1',
                '--approach-origin', *map(str, REGION.origin),
                '--approach-extent', *map(str, REGION.size),
                '--approach-from', *map(str, STAGING)]
        if not host:
            args += ['--read-scope', *map(str, READ_SCOPE)]
        args += list(extra)
        env = {**environment(self.address), **(extra_environment or {})}
        if child:
            completed = subprocess.run([sys.executable, str(Path(__file__).with_name(
                'locate_tree_harvest_approach.py')), *args], env=env,
                text=True, capture_output=True, timeout=15)
            code, output = completed.returncode, completed.stdout
            assert not completed.stderr, completed.stderr
        else:
            stream = io.StringIO()
            with patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(stream):
                code = live.main(args)
            output = stream.getvalue()
        assert MAP_TOKEN not in output and TREE_TOKEN not in output
        return code, json.loads(output)


class TreeApproachWireTests(unittest.TestCase):
    def assert_refused(self, code, result):
        self.assertEqual((code, result['status']), (2, 'refused'))
        self.assertFalse(result['game_mutation_dispatched'])
        self.assertNotIn('approach', result)
        self.assertNotIn('discovery', result)

    def test_child_cli_selects_later_connected_tree_and_accounts_for_all_wire_calls(self):
        with JoinedPeer() as peer:
            code, result = peer.run('--world-folder', 'region1', '--site-id', '1',
                                    '--generation', '7', child=True)
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual(peer.events, [(s, e) for s in ('before_map', 'tree', 'after_map')
                                      for e in ('open', 'closed')])
        discovery = result['discovery']
        self.assertEqual(discovery['schema'], tree.SCHEMA)
        self.assertIn('page_eligibility_complete', discovery)
        self.assertIn('unknown_eligibility_roots', discovery)
        self.assertEqual(discovery['selection']['root'], list(SECOND))
        self.assertEqual(bytes.fromhex(discovery['selection']['native_capture_hex']),
                         tree_capture(SECOND, peer.before))
        self.assertEqual(result['approach']['path'], [[28, 15, 2], [27, 15, 2], [26, 15, 2]])
        self.assertEqual(result['approach']['stance'], [26, 15, 2])
        self.assertNotEqual(result['approach']['stance'], discovery['selection']['designation'])
        self.assertEqual(result['staging_model_rejected_root_counts'], {'no_observed_staging_approach': 1})
        self.assertEqual([c[2] for c in peer.calls if c[1] == 'ReadTreeHarvest'],
                         [(x, 15, 2) for x in range(13, 25)] + [SECOND])
        self.assertEqual(result['approach_source']['map_manifest']['generation'], 91)
        self.assertEqual(discovery['source']['generation'], 7)
        self.assertEqual(result['budget']['calls'], len(peer.calls))
        self.assertEqual(result['budget']['wire_bytes'], peer.wire_bytes)
        self.assertFalse(result['native_staging_pathfinding_proven'])
        self.assertFalse(result['atomic_snapshot_proven'])
        self.assertFalse(result['game_mutation_dispatched'])

    def test_wire_final_map_changes_refuse_the_already_confirmed_winner(self):
        for after in (terrain(tick=12346), terrain(generation=92), terrain(folder='other')):
            with self.subTest(manifest=after.manifest, tick=after.tick, folder=after.folder):
                with JoinedPeer(after=after) as peer:
                    code, result = peer.run(child=True)
                self.assert_refused(code, result)
                self.assertIn('Map endpoints changed', result['error'])
                self.assertEqual(peer.calls[-1], ('after_map', 'ReadObservation'))

    def test_malformed_map_and_tree_replies_do_not_cross_the_profile_boundary(self):
        cases = [
            ('before_map', 'Handshake', {4: 2}),
            ('before_map', 'ReadObservation', {9: 1}),
            ('tree', 'Handshake', {12: 1}),
            ('tree', 'ReadTreeHarvest', {10: b'write receipt'}),
            ('tree', 'ReadTreeHarvest', {3: b'not the request nonce'}),
            ('after_map', 'ReadObservation', {7: b'other software'}),
        ]
        for stage, tag, values in cases:
            def alter(current_stage, current_tag, _reads, reply):
                if (current_stage, current_tag) == (stage, tag):
                    reply.update(values)
            with self.subTest(stage=stage, tag=tag, fields=tuple(values)):
                with JoinedPeer(alter=alter) as peer:
                    code, result = peer.run()
                self.assert_refused(code, result)
                self.assertEqual(peer.events[-1], (stage, 'closed'))

    def test_lost_winner_confirmation_is_not_retried_or_published(self):
        with JoinedPeer(lose=('tree', 'ReadTreeHarvest', 13)) as peer:
            code, result = peer.run(child=True)
        self.assert_refused(code, result)
        self.assertEqual(peer.calls[-1], ('tree', 'ReadTreeHarvest', SECOND))
        self.assertEqual(peer.events[-1], ('tree', 'closed'))
        self.assertEqual(len([c for c in peer.calls if c == ('tree', 'ReadTreeHarvest', SECOND)]), 2)

    def test_same_source_winner_change_is_refused_on_actual_transport(self):
        observed_map = terrain()
        def captures(root, reads):
            raw = tree_capture(root, observed_map) if root in (FIRST, SECOND) else absent(root)
            if reads == 13:
                value = tree.decode_capture(raw)
                value['species'] += 1
                raw = encoded(value)
            return raw
        with JoinedPeer(before=observed_map, captures=captures) as peer:
            code, result = peer.run()
        self.assert_refused(code, result)
        self.assertIn('candidate changed', result['error'])
        self.assertEqual(peer.events[-1], ('tree', 'closed'))

    def test_host_file_change_during_final_map_read_is_detected_before_publication(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'tree.json'
            def alter(stage, tag, _reads, _reply):
                if (stage, tag) == ('after_map', 'ReadObservation'):
                    value = json.loads(path.read_text())
                    value['lease_ticks'] += 1
                    path.write_bytes(canonical(value))
            with JoinedPeer(alter=alter) as peer:
                path.write_bytes(canonical(host_config(peer.address)))
                code, result = peer.run('--tree-config', str(path), host=True, child=True)
        self.assert_refused(code, result)
        self.assertIn('host policy changed', result['error'])
        self.assertEqual(peer.events[-1], ('after_map', 'closed'))

    def test_authority_revoked_during_final_map_read_cannot_publish(self):
        def alter(stage, tag, _reads, _reply):
            if (stage, tag) == ('after_map', 'ReadObservation'):
                os.environ[live.MAP_TOKEN] = 'x' * 32
        with JoinedPeer(alter=alter) as peer:
            code, result = peer.run()
        self.assert_refused(code, result)
        self.assertIn('authority changed', result['error'])
        self.assertEqual(peer.events[-1], ('after_map', 'closed'))

    def test_call_budget_exhaustion_survives_transition_between_profiles(self):
        original = live.Budget.__init__
        def limited(budget, *args):
            original(budget, *args)
            budget.calls = 7  # Map binds/handshake/read and Tree binds/handshake.
        with patch.object(live.Budget, '__init__', limited):
            with JoinedPeer() as peer:
                code, result = peer.run()
        self.assert_refused(code, result)
        self.assertIn('allowance exhausted', result['error'])
        self.assertEqual(len(peer.calls), 7)
        self.assertEqual(peer.calls[-1], ('tree', 'Handshake'))
        self.assertFalse(any(c[1] == 'ReadTreeHarvest' for c in peer.calls))

    def test_extra_native_authority_is_refused_before_connect_without_sanitizing_it(self):
        with JoinedPeer() as peer:
            code, result = peer.run(child=True,
                extra_environment={'DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_V1_21': '1'})
        self.assert_refused(code, result)
        self.assertEqual(peer.events, [])
        self.assertIn('isolated read-only environment', result['error'])


if __name__ == '__main__':
    unittest.main()
