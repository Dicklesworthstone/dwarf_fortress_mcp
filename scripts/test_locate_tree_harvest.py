"""Read-only Tree discovery through fragmented TCP and the actual child CLI."""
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
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import locate_tree_harvest as scout
from build_placement_wire import Rejected, canonical
from test_construction_monitor_rpc import NativePeer, read_message, wire_message
from test_tree_harvest_capture import GOLDEN, ROOT, absent, encoded, fixture, large_fixture

SECRET = b'tree-read-test-credential-0000000'
VERSION = (b'53.16', b'53.16-r1')
BASE = ['--x', '14', '--y', '15', '--z', '2', '--width', '2', '--height', '1']
READ_SCOPE = ['--read-scope', '0', '0', '0', '63', '63', '7']


def ordinary(root, _number):
    return GOLDEN if root == (15, 15, 2) else absent(root)


class TreePeer:
    """A finite peer that asserts the only bound/called native methods are reads."""
    def __init__(self, captures=ordinary, alter=None, lose_at=None):
        self.captures, self.alter, self.lose_at = captures, alter, lose_at
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(1)
        self.listener.settimeout(5)
        self.address = '%s:%d' % self.listener.getsockname()
        self.calls, self.error = [], None
        self.thread = threading.Thread(target=self.serve)

    def serve(self):
        try:
            with self.listener.accept()[0] as sock:
                sock.settimeout(5)
                sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                assert NativePeer.exact(sock, 12) == b'DFHack?\n\x01\0\0\0'
                sock.sendall(b'DFHack!\n\x01\0\0\0')
                methods, reads, nonce = {}, 0, None
                try:
                    while True:
                        method, size = struct.unpack('<h2xi', NativePeer.exact(sock, 8))
                        assert 0 <= size <= 2048
                        fields = read_message(NativePeer.exact(sock, size))
                        if method == 0:
                            name = fields[1].decode()
                            assert name in scout.METHODS and name not in methods.values()
                            assert fields == {1: name.encode(), 2: b'dfmcp.tree_harvest.v1_21.Request',
                                              3: b'dfmcp.tree_harvest.v1_21.Reply',
                                              4: b'dfmcp_tree_harvest_v1_21'}
                            number = 2 + len(methods)
                            methods[number] = name
                            self.calls.append(('bind', name))
                            tag, reply = 'bind', {1: number}
                        else:
                            assert len(methods) == 2 and fields[1] == SECRET and len(fields[2]) == 32
                            assert fields[3] == 1 and fields[4] == 21
                            assert nonce is None or fields[2] == nonce
                            nonce = fields[2]
                            tag = methods[method]
                            reply = {1: 1, 2: 0, 3: nonce, 4: 1, 5: 21, 6: 7,
                                     7: VERSION[0], 8: VERSION[1], 12: 0, 13: 0}
                            if tag == 'Handshake':
                                assert set(fields) == {1, 2, 3, 4}
                                self.calls.append((tag,))
                            else:
                                assert tag == 'ReadTreeHarvest' and set(fields) == {1, 2, 3, 4, 6, 7, 8}
                                reads += 1
                                root = tuple(fields[k] for k in (6, 7, 8))
                                self.calls.append((tag, root))
                                if self.lose_at == reads:
                                    return
                                reply[9] = self.captures(root, reads)
                        if self.alter is not None:
                            self.alter(tag, reads, reply)
                        raw = wire_message(reply)
                        frame = struct.pack('<h2xi', -1, len(raw)) + raw
                        for offset in range(0, len(frame), 47):
                            sock.sendall(frame[offset:offset + 47])
                except (EOFError, BrokenPipeError, ConnectionResetError):
                    pass
        except BaseException as cause:
            self.error = cause
        finally:
            self.listener.close()

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.thread.join(10)
        assert not self.thread.is_alive(), 'Tree peer did not quiesce'
        if self.error:
            raise self.error

    def environment(self):
        env = {k: v for k, v in os.environ.items() if not k.startswith('DFMCP_')}
        env.update({scout.OPT_IN: '1', scout.TOKEN: SECRET.decode(), scout.ENDPOINT: self.address})
        return env

    def run(self, *extra, child=False, host=False):
        args = [*BASE, *([] if host else READ_SCOPE), *extra]
        env = self.environment()
        if child:
            run = subprocess.run([sys.executable, str(ROOT / 'scripts/locate_tree_harvest.py'), *args],
                                 env=env, text=True, capture_output=True, timeout=15)
            assert SECRET.decode() not in run.stdout + run.stderr
            return run.returncode, json.loads(run.stdout)
        output = io.StringIO()
        with patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(output):
            status = scout.main(args)
        assert SECRET.decode() not in output.getvalue()
        return status, json.loads(output.getvalue())


def fake_client(captures=ordinary):
    client = SimpleNamespace(authority=SimpleNamespace(address=('127.0.0.1', 5000), guard=lambda: None),
                             budget=SimpleNamespace(work=lambda: None, remaining=lambda: 1),
                             manifest=dict(generation=7, df_version='53.16', dfhack_version='53.16-r1'),
                             retained=0, last_raw=None, calls=[])
    def observe(root):
        client.calls.append(root)
        client.last_raw = captures(root, len(client.calls))
        return scout.decode_capture(client.last_raw)
    client.observe = observe
    return client


def host_config(address):
    return {'schema': 'dfmcp.tree-harvest-mcp-development/1', 'directory': '/private/new-tree',
            'endpoint': address, 'initialize': True, 'acknowledged': None,
            'world_folder': 'region1', 'site_id': 1, 'df_version': '53.16', 'dfhack_version': '53.16-r1',
            'generation': 7, 'recovery_generation': None, 'map_dimensions': [64, 64, 8],
            'root': [14, 15, 2], 'read_scope': [0, 0, 0, 63, 63, 7],
            'scope': [0, 0, 0, 63, 63, 7], 'protected': [], 'authority_expires_tick': 20000,
            'lease_ticks': 1200, 'checkpoint': 'disposable-fortress-no-checkpoint'}


class TreeLocatorTests(unittest.TestCase):
    def test_child_cli_finds_exact_root_and_returns_rechecked_native_evidence(self):
        with TreePeer() as peer:
            code, result = peer.run('--world-folder', 'region1', '--site-id', '1', '--generation', '7', child=True)
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual(result['selection']['root'], [15, 15, 2])
        self.assertEqual(result['selection']['designation'], [16, 15, 2])
        self.assertEqual(bytes.fromhex(result['selection']['native_capture_hex']), GOLDEN)
        self.assertTrue(result['selection']['independently_rechecked'])
        self.assertFalse(result['selection']['harvest_completion_proven'])
        self.assertEqual(result['config_fields'], {
            'endpoint': peer.address, 'world_folder': 'region1', 'site_id': 1,
            'df_version': '53.16', 'dfhack_version': '53.16-r1', 'generation': 7,
            'map_dimensions': [64, 64, 8], 'root': [15, 15, 2],
            'read_scope': [0, 0, 0, 63, 63, 7], 'scope': [13, 0, 2, 31, 17, 2], 'protected': []})
        self.assertEqual((result['roots_examined'], result['observation_reads']), (2, 3))
        self.assertEqual(peer.calls, [('bind', 'Handshake'), ('bind', 'ReadTreeHarvest'), ('Handshake',),
            ('ReadTreeHarvest', (14, 15, 2)), ('ReadTreeHarvest', (15, 15, 2)), ('ReadTreeHarvest', (15, 15, 2))])

    def test_search_uses_canonical_3d_root_order_and_stops_after_confirmation(self):
        found = (15, 16, 3)
        with TreePeer(lambda root, n: encoded(fixture(root)) if root == found else absent(root)) as peer:
            code, result = peer.run('--height', '2', '--levels', '2')
        self.assertEqual((code, result['roots_examined']), (0, 8))
        self.assertEqual(result['selection']['root'], list(found))
        self.assertEqual([call[1] for call in peer.calls if call[0] == 'ReadTreeHarvest'],
                         [(x, y, z) for z in (2, 3) for y in (15, 16) for x in (14, 15)] + [found])

    def test_host_scope_and_protection_include_complete_scheduling_block(self):
        for options, reason in [
                (['--scope', '13', '13', '2', '17', '17', '2'], 'tree_effect_outside_host_scope'),
                (['--protected', '30', '0', '2', '31', '1', '2'], 'tree_effect_intersects_protected_region')]:
            with self.subTest(options=options):
                with TreePeer() as peer:
                    code, result = peer.run(*options)
                self.assertEqual((code, result['status']), (0, 'no_eligible_tree_observed'))
                self.assertEqual(result['rejected_root_counts_by_blocker'][reason], 1)
                self.assertNotIn('config_fields', result)
                self.assertEqual(result['observation_reads'], 2)
        with TreePeer() as peer:
            code, result = peer.run('--scope', '13', '0', '2', '31', '17', '2',
                                    '--protected', '32', '0', '2', '32', '1', '2')
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual(result['config_fields']['scope'], [13, 0, 2, 31, 17, 2])

    def test_hidden_roots_never_establish_absence(self):
        with TreePeer(lambda root, n: absent(root, presence=1)) as peer:
            code, result = peer.run()
        self.assertEqual((code, result['status'], result['unobserved_roots']), (0, 'no_eligible_tree_observed', 2))
        self.assertTrue(result['entire_domain_examined'])
        self.assertFalse(result['global_tree_absence_proven'])
        self.assertFalse(result['atomic_snapshot_proven'])

    def test_pages_pin_source_and_policy_without_inventing_cumulative_absence(self):
        search = scout.Search((14, 15, 2), (2, 1, 1), (0, 0, 0, 63, 63, 7), max_roots=1)
        client = fake_client(lambda root, n: absent(root))
        first = scout.locate(client, search)
        self.assertEqual((first['status'], first['next_index'], first['end_index_exclusive']),
                         ('root_budget_exhausted', 1, 1))
        second_search = scout.Search(search.origin, search.size, search.read_scope, start=1, max_roots=1)
        second = scout.locate(client, second_search, expected_anchor=first['anchor_sha256'])
        self.assertFalse(second['entire_domain_examined'])
        self.assertEqual((second['status'], second['next_index']), ('no_eligible_tree_observed', None))
        for changed in [scout.Search((13, 15, 2), search.size, search.read_scope),
                        scout.Search(search.origin, search.size, search.read_scope, protected=((30, 0, 2, 31, 1, 2),))]:
            with self.assertRaisesRegex(Rejected, 'anchor differs'):
                scout.locate(client, changed, expected_anchor=first['anchor_sha256'])

    def test_exact_winner_recheck_rejects_changed_fields_without_claiming_a_candidate(self):
        def mutate(field, value):
            def captures(root, number):
                c = fixture(root)
                if number == 2:
                    c[field] = value
                return encoded(c)
            return captures
        cases = [mutate('tick', 12346), mutate('generation', 8), mutate('sequence', 1),
                 mutate('next_item', 1001), mutate('folder', 'region2'), mutate('paused', False),
                 mutate('alive', False), mutate('existing_job', True), mutate('species', 4)]
        for captures in cases:
            with self.subTest(captures=captures):
                with TreePeer(captures) as peer:
                    code, result = peer.run('--x', '15', '--width', '1')
                self.assertEqual((code, result['status']), (2, 'refused'))
                self.assertNotIn('selection', result)
        with TreePeer(lambda root, n: GOLDEN) as peer:
            code, result = peer.run()
        self.assertEqual((code, result['status']), (2, 'refused'))

    def test_source_drift_on_rejected_root_does_not_become_a_negative_page(self):
        def drift(root, number):
            c = scout.decode_capture(absent(root))
            if number == 2:
                c['tick'] += 1
            return encoded(c)
        with TreePeer(drift) as peer:
            code, result = peer.run()
        self.assertEqual((code, result['status']), (2, 'refused'))
        self.assertNotIn('next_index', result)

    def test_wire_manifest_native_registry_and_selection_substitutions_refuse(self):
        cases = [('Handshake', {12: 1}), ('Handshake', {13: 64}), ('ReadTreeHarvest', {13: 1}),
                 ('ReadTreeHarvest', {6: 8}), ('ReadTreeHarvest', {7: b'other'}),
                 ('ReadTreeHarvest', {3: b'wrong nonce'}), ('ReadTreeHarvest', {10: b'write receipt'}),
                 ('ReadTreeHarvest', {9: 1}), ('ReadTreeHarvest', {1: 0, 2: 4}),
                 ('bind', {1: 1})]
        for tag, changed in cases:
            with self.subTest(tag=tag, changed=changed):
                with TreePeer(alter=lambda name, n, reply: reply.update(changed) if name == tag else None) as peer:
                    code, result = peer.run()
                self.assertEqual((code, result['status']), (2, 'refused'))

    def test_lost_reply_is_not_retried_and_never_becomes_empty_search(self):
        for lost in (1, 3):
            with self.subTest(lost=lost):
                with TreePeer(lose_at=lost) as peer:
                    code, result = peer.run()
                self.assertEqual((code, result['status']), (2, 'refused'))
                self.assertEqual(sum(call[0] == 'ReadTreeHarvest' for call in peer.calls), lost)

    def test_maximum_halo_crosses_64k_page_limit_in_actual_child_cli(self):
        raw = large_fixture()
        with TreePeer(lambda root, n: raw) as peer:
            code, result = peer.run('--x', '40', '--y', '40', '--width', '1',
                                    '--read-scope', '0', '0', '0', '127', '127', '7', child=True)
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual(bytes.fromhex(result['selection']['native_capture_hex']), raw)
        self.assertLess(len(canonical(result)), scout.MAX_OUTPUT)

    def test_source_pins_and_full_loaded_map_scope_are_required_before_results(self):
        for options in (['--site-id', '2'], ['--generation', '9'], ['--world-folder', 'other'],
                        ['--read-scope', '0', '0', '0', '64', '63', '7'], ['--expect-anchor', '0' * 64]):
            with self.subTest(options=options):
                with TreePeer() as peer:
                    code, result = peer.run(*options)
                self.assertEqual((code, result['status']), (2, 'refused'))

    def test_host_configuration_preserves_pins_scope_and_only_proposes_new_root(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / 'tree.json'
            with TreePeer() as peer:
                config = host_config(peer.address)
                config['scope'] = [13, 0, 2, 31, 17, 2]
                path.write_bytes(canonical(config))
                before = path.read_bytes()
                code, result = peer.run('--tree-config', str(path), host=True, child=True)
            self.assertEqual((code, result['status']), (0, 'tree_found'))
            self.assertEqual(result['config_fields']['root'], [15, 15, 2])
            self.assertEqual(result['config_fields']['scope'], config['scope'])
            self.assertEqual(result['search']['host_config_sha256'], scout.hashlib.sha256(before).hexdigest())
            self.assertEqual(path.read_bytes(), before)
            self.assertNotIn('directory', result['config_fields'])

    def test_host_configuration_cannot_widen_recovery_or_ignore_expiry(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / 'tree.json'
            for changes in ({'initialize': False, 'acknowledged': {'head': '0' * 64}},
                            {'read_scope': [0, 0, 0, 31, 63, 7]}, {'generation': True}, {'shell': 'arbitrary'},
                            {'protected': [[0, 0, 0, 64, 64, 8]]}):
                config = host_config('127.0.0.1:5000')
                config.update(changes)
                path.write_bytes(canonical(config))
                with self.subTest(changes=changes), patch.object(scout, 'TreeClient') as contact:
                    with contextlib.redirect_stdout(io.StringIO()):
                        self.assertEqual(scout.main([*BASE, '--tree-config', str(path)]), 2)
                    contact.assert_not_called()
            with TreePeer() as peer:
                config = host_config(peer.address)
                config['authority_expires_tick'] = 12345
                path.write_bytes(canonical(config))
                code, result = peer.run('--tree-config', str(path), host=True)
            self.assertEqual((code, result['status']), (2, 'refused'))

    def test_host_file_duplicates_links_changes_and_policy_overrides_refuse(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / 'tree.json'
            config = host_config('127.0.0.1:5000')
            valid = canonical(config)
            for raw in (valid[:-1] + b',"site_id":1}', valid[:-1] + b',"clock":NaN}', b'\xff'):
                path.write_bytes(raw)
                with self.assertRaises(ValueError):
                    scout.load_host_policy(path)
            path.write_bytes(valid)
            alias = Path(name) / 'alias.json'
            alias.symlink_to(path)
            with self.assertRaises(ValueError):
                scout.load_host_policy(alias)
            with patch.object(scout, 'TreeClient') as contact, contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(scout.main([*BASE, *READ_SCOPE, '--tree-config', str(path)]), 2)
                contact.assert_not_called()
            def change(root, number):
                if number == 3:
                    path.write_bytes(path.read_bytes() + b'\n')
                return ordinary(root, number)
            with TreePeer(change) as peer:
                path.write_bytes(canonical(host_config(peer.address)))
                code, result = peer.run('--tree-config', str(path), host=True)
            self.assertEqual((code, result['status']), (2, 'refused'))

    def test_input_environment_output_and_deadline_bounds_fail_closed(self):
        for options in (['--width', '0'], ['--max-roots', '257'], ['--start-index', '2'],
                        ['--timeout-ms', '60001'], ['--read-scope', '1', '0', '0', '63', '63', '7'],
                        ['--scope', '0', '0', '0', '64', '63', '7'], ['--expect-anchor', 'bad']):
            with self.subTest(options=options), patch.object(scout.Authority, 'load') as load:
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(scout.main([*BASE, *READ_SCOPE, *options]), 2)
                load.assert_not_called()
        valid_env = {scout.OPT_IN: '1', scout.TOKEN: SECRET.decode()}
        for key in ('DFMCP_ADMITTED_BRIDGE_PROTOCOL', 'DFMCP_TREE_HARVEST_ALLOW_DESIGNATE', 'DFMCP_RUN_TOKEN'):
            with patch.dict(os.environ, {**valid_env, key: '1'}, clear=True), self.assertRaises(Rejected):
                scout.Authority.load()
        with TreePeer() as peer, patch.object(scout, 'MAX_OUTPUT', 100):
            code, result = peer.run()
        self.assertEqual((code, result['status']), (2, 'refused'))
        self.assertNotIn('native_capture_hex', result)
        client = fake_client()
        budget = scout.wire.Budget(1000)
        budget.deadline = 0
        client.budget = budget
        with self.assertRaisesRegex(Rejected, 'deadline exhausted'):
            scout.locate(client, scout.Search((14, 15, 2), (2, 1, 1), (0, 0, 0, 63, 63, 7)))
        self.assertEqual(client.calls, [])


if __name__ == '__main__':
    unittest.main()
