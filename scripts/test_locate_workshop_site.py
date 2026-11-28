#!/usr/bin/env python3
"""Joined real TCP and child CLI tests for read-only Carpenter's Workshop discovery."""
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
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import locate_workshop_site as site
from test_construction_monitor_rpc import NativePeer, read_message, wire_message

ROOT = Path(__file__).resolve().parents[1]
GOLDEN = bytes.fromhex(json.loads((ROOT / 'tests/native/workshop/vectors.json').read_text())['capture'])
WORKSHOP_TOKEN = b'w' * 32
DF_VERSION, DFHACK_VERSION = b'53.16', b'53.16-r1'
ORIGINAL_SELECTION = b'\x01' + struct.pack('>IIII', 42, 15, 15, 2)


def capture_for(item_id, center, read_number=1):
    assert GOLDEN.count(ORIGINAL_SELECTION) == 1
    return GOLDEN.replace(ORIGINAL_SELECTION, b'\x01' + struct.pack('>IIII', item_id, *center))


def unavailable(raw):
    # Remove the visible item's entire payload while retaining the worker roster.
    start = raw.index(b'\x02' + struct.pack('>III', 10, 11, 2) + b'\x01\x01')
    worker = b'\x01' + struct.pack('>IIII', 3, 20, 20, 2) + b'\x01' * 7
    assert raw.endswith(worker)
    return raw[:start] + b'\x00' + worker


def serve_workshop(sock, captures, calls, *, alter=None):
    """Serve one joined workshop peer; tests can multiplex other profiles on the listener."""
    sock.settimeout(5)
    sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    assert NativePeer.exact(sock, 12) == b'DFHack?\n\x01\0\0\0'
    sock.sendall(b'DFHack!\n\x01\0\0\0')
    methods = {}
    reads = 0
    nonce = None
    try:
        while True:
            method, size = struct.unpack('<h2xi', NativePeer.exact(sock, 8))
            assert 0 <= size <= 2048
            fields = read_message(NativePeer.exact(sock, size))
            if method == 0:
                name = fields[1].decode()
                assert name in ('Handshake', 'ReadWorkshop') and name not in methods.values()
                assert fields == {1: name.encode(), 2: b'dfmcp.workshop.v1_20.Request',
                                  3: b'dfmcp.workshop.v1_20.Reply', 4: b'dfmcp_workshop_v1_20'}
                number = 2 + len(methods)
                methods[number] = name
                calls.append(('bind', name))
                reply = {1: number}
                tag = 'bind'
            else:
                assert len(methods) == 2 and fields[1] == WORKSHOP_TOKEN and len(fields[2]) == 32
                assert fields[3] == 1 and fields[4] == 20 and (nonce is None or nonce == fields[2])
                nonce = fields[2]
                tag = methods[method]
                reply = {1: 1, 2: 0, 3: nonce, 4: 1, 5: 20, 6: 7,
                         7: DF_VERSION, 8: DFHACK_VERSION, 12: 0, 13: 0}
                if tag == 'Handshake':
                    assert set(fields) == set(range(1, 5))
                    calls.append((tag,))
                else:
                    assert tag == 'ReadWorkshop' and set(fields) == set(range(1, 9))
                    item_id, center = fields[5], tuple(fields[i] for i in (6, 7, 8))
                    reads += 1
                    calls.append((tag, item_id, center))
                    reply[9] = captures(item_id, center, reads)
            if alter:
                alter(tag, reads, reply)
            body = wire_message(reply)
            frame = struct.pack('<h2xi', -1, len(body)) + body
            for i in range(0, len(frame), 47):
                sock.sendall(frame[i:i + 47])
    except (EOFError, BrokenPipeError, ConnectionResetError):
        return


class WorkshopPeer:
    def __init__(self, captures=capture_for, alter=None):
        self.captures, self.alter = captures, alter
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(1)
        self.listener.settimeout(30)
        self.address = '%s:%d' % self.listener.getsockname()
        self.calls, self.error = [], None
        self.thread = threading.Thread(target=self.serve)

    def serve(self):
        try:
            with self.listener.accept()[0] as sock:
                serve_workshop(sock, self.captures, self.calls, alter=self.alter)
        except BaseException as error:
            self.error = error
        finally:
            self.listener.close()

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.thread.join(32)
        assert not self.thread.is_alive()
        if self.error:
            raise self.error

    def run(self, *args, child=False):
        env = {k: v for k, v in os.environ.items() if not k.startswith('DFMCP_')}
        env.update({site.TOKEN: WORKSHOP_TOKEN.decode(), site.ENDPOINT: self.address, site.OPT_IN: '1'})
        base = ['--x', '15', '--y', '15', '--z', '2', '--width', '2', '--height', '1']
        if child:
            result = subprocess.run([sys.executable, str(ROOT / 'scripts/locate_workshop_site.py'), *base, *args],
                                    env=env, capture_output=True, text=True, timeout=40)
            assert WORKSHOP_TOKEN.decode() not in result.stdout + result.stderr
            return result.returncode, json.loads(result.stdout)
        output = io.StringIO()
        with patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(output):
            status = site.main([*base, *args])
        assert WORKSHOP_TOKEN.decode() not in output.getvalue()
        return status, json.loads(output.getvalue())


class WorkshopSiteTests(unittest.TestCase):
    def test_real_cli_picks_ground_log_empty_footprint_and_available_worker(self):
        def terrain(item_id, center, index):
            raw = capture_for(item_id, center)
            return unavailable(raw) if item_id == 41 else raw
        with WorkshopPeer(terrain) as peer:
            code, out = peer.run('--item-id', '41', '--item-id', '42', '--world-folder', 'region1', '--site-id', '1',
                                 child=True)
        self.assertEqual(code, 0)
        self.assertEqual(out['status'], 'site_found')
        self.assertEqual(out['config_fields'], {'endpoint': peer.address, 'world_folder': 'region1', 'site_id': 1,
            'df_version': '53.16', 'dfhack_version': '53.16-r1', 'generation': 7, 'map_dimensions': [64, 64, 8],
            'center': [15, 15, 2], 'item_id': 42})
        self.assertEqual(out['selection']['witness'], 'b1e18bc5954d8b2a57867e49afe2e2c35be56927a2119e4e89d05fa158457e02')
        self.assertEqual(out['selection']['item_position'], [10, 11, 2])
        self.assertEqual([w['id'] for w in out['selection']['eligible_workers']], [3])
        self.assertEqual((out['pairs_examined'], out['observation_reads']), (2, 3))
        self.assertEqual(out['rejected_pair_counts_by_blocker'], {'material_unavailable': 1})
        self.assertEqual(peer.calls, [('bind', 'Handshake'), ('bind', 'ReadWorkshop'), ('Handshake',),
            ('ReadWorkshop', 41, (15,15,2)), ('ReadWorkshop', 42, (15,15,2)), ('ReadWorkshop', 42, (15,15,2))])

    def test_cursor_counts_and_host_cuboids_apply_to_both_log_and_footprint(self):
        for option in [('--scope','14','14','2','17','16','2'),
                       ('--protected','10','11','2','10','11','2'),
                       ('--protected','15','15','2','15','15','2')]:
            with self.subTest(option=option):
                with WorkshopPeer() as peer:
                    code, first = peer.run('--item-id', '42', '--max-pairs', '1', *option)
                self.assertEqual((code, first['status'], first['next_index']), (0, 'pair_budget_exhausted', 1))
                reason = 'outside_host_scope' if option[0] == '--scope' else 'intersects_protected_region'
                self.assertEqual(first['rejected_pair_counts_by_blocker'][reason], 1)
                with WorkshopPeer() as peer:
                    code, last = peer.run('--item-id', '42', '--start-index', '1', *option)
                self.assertEqual((code, last['status'], last['next_index']), (0, 'no_eligible_site_observed', None))
                self.assertEqual(last['pairs_examined'], 1)
                self.assertNotIn('config_fields', last)

    def test_worker_scope_and_separate_material_footprint_protection_match_mcp_planning(self):
        with WorkshopPeer() as peer:
            code, blocked = peer.run('--item-id','42','--scope','10','11','2','17','16','2')
        self.assertEqual(code, 0)
        self.assertEqual(blocked['status'], 'no_eligible_site_observed')
        self.assertEqual(blocked['rejected_pair_counts_by_blocker'], {'no_eligible_carpenter_in_host_scope': 2})
        def two_workers(item, center, index):
            raw = capture_for(item, center)
            # Second eligible carpenter is outside the host's scope.
            return raw[:-24] + b'\x02' + raw[-23:] + struct.pack('>IIII', 5, 25, 25, 2) + b'\x01' * 7
        with WorkshopPeer(two_workers) as peer:
            code, found = peer.run('--item-id','42','--scope','10','11','2','20','20','2',
                                   '--protected','12','13','2','12','13','2')
        self.assertEqual((code, found['status']), (0, 'site_found'))
        self.assertEqual([w['id'] for w in found['selection']['eligible_workers']], [3])
        self.assertEqual(found['config_fields']['scope'], [10,11,2,20,20,2])

    def test_cursor_anchor_seals_ordered_ids_geometry_source_and_inventory(self):
        client = SimpleNamespace(authority=SimpleNamespace(address=('127.0.0.1',5000)),
                                 budget=SimpleNamespace(remaining=lambda: 10),
                                 manifest=dict(generation=7,df_version='53.16',dfhack_version='53.16-r1'),
                                 retained=0, observe=lambda i,c: site.decode_capture(unavailable(capture_for(i,c))))
        area = site.Search((15,15,2), (2,1,1), (41,42), max_pairs=1)
        page = site.locate(client, area)
        self.assertEqual((page['end_index_exclusive'], page['entire_domain_examined']), (1, False))
        second = site.locate(client, site.replace(area,start=1), expected_anchor=page['anchor_sha256'])
        self.assertEqual(second['next_index'], 2)
        for change in [dict(items=(42,41)),dict(origin=(14,15,2)),dict(scope=(0,0,0,63,63,7)),
                       dict(protected=((17,17,2,18,18,2),))]:
            with self.assertRaises(ValueError):
                site.locate(client, site.replace(area, start=1, **change), expected_anchor=page['anchor_sha256'])
        inventory = SimpleNamespace(summary={'capture_sha256':'a'*64, 'native_generation':6}, check_source=lambda _s: None)
        page = site.locate(client, area, inventory=inventory)
        inventory.summary['capture_sha256'] = 'b'*64
        with self.assertRaises(ValueError):
            site.locate(client, site.replace(area,start=1), expected_anchor=page['anchor_sha256'], inventory=inventory)

    def test_empty_inventory_checks_pins_without_a_workshop_connection(self):
        base = ['--discover-logs','--x','15','--y','15','--z','2','--width','2','--height','2']
        roster = SimpleNamespace(ids=(), summary={'site':1,'world_folder':'region1',
                                                 'df_version':'53.16','dfhack_version':'53.16-r1'})
        for args, status in [(['--site-id','1','--world-folder','region1','--df-version','53.16'],0),
                             (['--site-id','2'],2), (['--world-folder','other'],2), (['--df-version','other'],2),
                             (['--generation','7'],2), (['--expect-anchor','f'*64],2), (['--start-index','1'],2)]:
            with self.subTest(args=args), patch.object(site.Authority,'load'), patch.object(site,'SiteClient') as connection:
                out = io.StringIO()
                with patch('workshop_log_inventory.acquire_logs',return_value=roster), contextlib.redirect_stdout(out):
                    self.assertEqual(site.main(base+args), status)
                if status == 0:
                    result = json.loads(out.getvalue())
                    self.assertEqual((result['status'],result['observation_reads']), ('no_candidate_logs_observed',0))
                connection.assert_not_called()

    def test_native_anchor_recheck_and_exact_selection_refuse_drift(self):
        def alter_tick(raw):
            result = bytearray(raw)
            struct.pack_into('>Q', result, 24, 12346)
            return bytes(result)
        def occupied_worker(raw):
            return raw[:-1] + b'\0'
        def substitute(raw):
            return capture_for(43, (15,15,2))
        def foreign_generation(raw):
            return raw[:8] + struct.pack('>Q', 8) + raw[16:]
        def highwater(raw):
            return raw[:48] + struct.pack('>I', 71) + raw[52:]
        for change in (alter_tick, occupied_worker, substitute, foreign_generation, highwater):
            with self.subTest(change=change):
                with WorkshopPeer(lambda i, c, n: change(capture_for(i, c)) if n == 2 else capture_for(i, c)) as peer:
                    code, result = peer.run('--item-id','42')
                self.assertEqual((code, result['status']), (2, 'refused'))
                self.assertNotIn('config_fields', result)
        with WorkshopPeer() as peer:
            code, result = peer.run('--item-id','42','--expect-anchor','0' * 64)
        self.assertEqual((code, result['status']), (2, 'refused'))
        self.assertEqual(sum(c[0]=='ReadWorkshop' for c in peer.calls), 1)

    def test_registry_or_wire_substitutions_never_offer_a_site(self):
        for tag, invalid in [('Handshake', {12: 1, 13: 1}), ('Handshake', {13: 64}),
                             ('ReadWorkshop', {3: b'bad nonce'}), ('ReadWorkshop', {10: b'mutation'}),
                             ('ReadWorkshop', {13: 1}), ('ReadWorkshop', {7: b'other-version'})]:
            with self.subTest(tag=tag, invalid=invalid):
                with WorkshopPeer(alter=lambda name, n, r: r.update(invalid) if name == tag else None) as peer:
                    code, out = peer.run('--item-id', '42')
                self.assertEqual((code,out['status']), (2,'refused'))

    def test_rejects_malformed_input_prior_to_opening_a_connection(self):
        base = ['--x','15','--y','15','--z','0','--width','2','--height','1','--item-id','42']
        for extra in [('--item-id','42'), ('--width','0'), ('--x','32767'), ('--start-index','2'),
                      ('--scope','1','1','0','0','2','0'), ('--max-pairs','257')]:
            with self.subTest(extra=extra), patch.object(site.Authority, 'load') as load:
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(site.main(base+list(extra)), 2)
                load.assert_not_called()


if __name__ == '__main__':
    unittest.main()
