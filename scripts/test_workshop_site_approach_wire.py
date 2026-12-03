"""Real loopback Map/Workshop/Map discovery, including released inventory."""
from __future__ import annotations

import json
from pathlib import Path
import socket
import struct
import subprocess
import sys
import threading
from types import SimpleNamespace
import unittest

import locate_workshop_site_approach as live
from test_construction_monitor_rpc import NativePeer, read_message, wire_message
from test_furniture_inventory import Peer as InventoryPeer, TOKEN as INVENTORY_TOKEN, capture as inventory_capture
from test_locate_workshop_site import serve_workshop
from test_workshop_log_inventory import wood
from test_workshop_site_approach import (
    CENTER, MAP_TOKEN, POSITIONS, REGION, VERSION, environment, terrain, workshop_capture)
from test_workshop_site_capture import number

ROOT = Path(__file__).resolve().parents[1]


class JoinedPeer:
    """Accept the next producer only after the previous connection has closed."""
    def __init__(self, before=None, after=None, change=None, map_reply_change=None,
                 inventory=None, inventory_fault=None):
        self.before = terrain() if before is None else before
        self.after = self.before if after is None else after
        self.change, self.map_reply_change = change, map_reply_change
        self.inventory, self.inventory_fault = inventory, inventory_fault
        self.calls, self.events, self.errors = [], [], []
        self.stopped = threading.Event()
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(4)
        self.listener.settimeout(.1)
        self.address = '%s:%d' % self.listener.getsockname()
        self.connection = None
        self.thread = threading.Thread(target=self._run)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *_args):
        self.stopped.set()
        if self.connection is not None:
            try:
                self.connection.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
        self.thread.join(6)
        self.listener.close()
        if self.thread.is_alive():
            raise AssertionError('joined native peer did not stop')
        if self.errors:
            raise self.errors[0]

    def _accept(self):
        while not self.stopped.is_set():
            try:
                return self.listener.accept()[0]
            except socket.timeout:
                continue
        return None

    def _run(self):
        try:
            stages = [('map_before', self.before)]
            if self.inventory is not None:
                stages.append(('inventory', self.inventory))
            stages += [('workshop', None), ('map_after', self.after)]
            for label, capture in stages:
                sock = self._accept()
                if sock is None:
                    return
                self.connection = sock
                sock.settimeout(5)
                sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                self.events.append(label + '_open')
                with sock:
                    if label == 'workshop':
                        def selected(item_id, center, read_number):
                            value = workshop_capture(item_id, center, self.before)
                            return (self.change(item_id, center, read_number, value)
                                    if self.change is not None else value)
                        serve_workshop(sock, selected, self.calls)
                    elif label == 'inventory':
                        # Exercise the real existing paged wire on this already
                        # accepted same-endpoint connection, including release.
                        peer = InventoryPeer(capture, fault=self.inventory_fault, version=VERSION)
                        peer.listener.close()
                        peer.listener = SimpleNamespace(accept=lambda: (sock, ('127.0.0.1', 0)))
                        peer.serve()
                        self.calls.extend(('inventory', phase) for phase in peer.calls)
                        if peer.errors:
                            raise peer.errors[0]
                    else:
                        self._map(sock, capture, label)
                self.connection = None
                self.events.append(label + '_closed')
        except (OSError, EOFError) as error:
            if not self.stopped.is_set():
                self.errors.append(error)
        except BaseException as error:
            self.errors.append(error)

    def _map(self, sock, capture, label):
        assert NativePeer.exact(sock, 12) == b'DFHack?\n\x01\0\0\0'
        sock.sendall(b'DFHack!\n\x01\0\0\0')
        bound, nonce, reads = {}, None, 0
        while True:
            try:
                method, size = struct.unpack('<h2xi', NativePeer.exact(sock, 8))
                assert 0 <= size <= 2048
                request = read_message(NativePeer.exact(sock, size))
            except EOFError:
                return
            if method == 0:
                name = request[1].decode('ascii')
                assert name in ('Handshake', 'ReadObservation') and name not in bound.values()
                assert request == {1: name.encode(), 2: b'dfmcp.map.v1_5.Request',
                                   3: b'dfmcp.map.v1_5.Reply', 4: b'dfmcp_map_v1_5'}
                serial = 2 + len(bound)
                bound[serial] = name
                self.calls.append(('map_bind', name))
                reply = {1: serial}
            else:
                assert len(bound) == 2 and method in bound
                name = bound[method]
                expected = {1: MAP_TOKEN.encode(), 3: 1, 4: 5,
                            **{i + 5: value for i, value in enumerate(REGION.origin + REGION.size)},
                            11: max(1024, 575 + 20 * REGION.volume)}
                assert set(request) == set(expected) | {2} and len(request[2]) == 32
                assert all(request[key] == value for key, value in expected.items())
                assert nonce is None or nonce == request[2]
                nonce = request[2]
                self.calls.append((label, name))
                reply = {1: 1, 2: 0, 3: nonce, 4: 1, 5: 5,
                         6: capture.manifest.generation, 7: VERSION[0].encode(),
                         8: VERSION[1].encode()}
                if name == 'ReadObservation':
                    reads += 1
                    assert reads == 1
                    reply[9] = capture.raw
                else:
                    assert name == 'Handshake' and reads == 0
                if self.map_reply_change is not None:
                    reply = self.map_reply_change(label, name, reply)
            payload = wire_message(reply)
            framed = struct.pack('<h2xi', -1, len(payload)) + payload
            for offset in range(0, len(framed), 29):
                sock.sendall(framed[offset:offset + 29])


class WorkshopApproachWireTests(unittest.TestCase):
    def cli(self, peer, *additional):
        material = (['--item-id', '41', '--item-id', '42'] if peer.inventory is None
                    else ['--discover-logs'])
        command = [sys.executable, '-W', 'error', str(ROOT / 'scripts/locate_workshop_site_approach.py'),
                   '--x', str(CENTER[0]), '--y', str(CENTER[1]), '--z', str(CENTER[2]),
                   '--width', '1', '--height', '1', *material,
                   '--approach-origin', *map(str, REGION.origin),
                   '--approach-extent', *map(str, REGION.size), '--timeout-ms', '10000', *additional]
        env = environment(peer.address, inventory=peer.inventory is not None)
        if peer.inventory is not None:
            env[live.wire.OPERATIONS_TOKEN] = INVENTORY_TOKEN
        env['PYTHONDONTWRITEBYTECODE'] = '1'
        process = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True, timeout=15)
        self.assertEqual(process.stderr, '')
        self.assertEqual(len(process.stdout.splitlines()), 1)
        value = json.loads(process.stdout)
        self.assertLessEqual(len(process.stdout.encode('ascii')), live.MAX_OUTPUT)
        return process, value

    def test_cli_selects_exact_route_winner_and_closes_three_connections(self):
        with JoinedPeer() as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 0, result)
        self.assertEqual(result['status'], 'site_found')
        self.assertEqual(result['discovery']['selection']['item_id'], 42)
        self.assertEqual(result['approach']['path'], [[28, 15, 2], [27, 15, 2], [26, 15, 2]])
        self.assertEqual([call for call in peer.calls if call[0] == 'ReadWorkshop'],
                         [('ReadWorkshop', 41, CENTER), ('ReadWorkshop', 42, CENTER),
                          ('ReadWorkshop', 42, CENTER)])
        self.assertEqual(peer.events, ['map_before_open', 'map_before_closed', 'workshop_open',
                                       'workshop_closed', 'map_after_open', 'map_after_closed'])
        self.assertEqual([call for call in peer.calls if call[0] == 'map_bind'],
                         [('map_bind', 'Handshake'), ('map_bind', 'ReadObservation')] * 2)
        self.assertEqual([call for call in peer.calls if call[0] == 'bind'],
                         [('bind', 'Handshake'), ('bind', 'ReadWorkshop')])
        self.assertFalse(result['game_mutation_dispatched'])
        self.assertGreater(result['budget']['wire_bytes'], len(peer.before.raw) * 2)

    def test_discovered_inventory_is_released_before_same_source_workshop(self):
        raw = inventory_capture(items=[wood(identity, position=position)
                                      for identity, position in POSITIONS.items()], site=1, tick=12345)
        with JoinedPeer(inventory=raw) as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 0, result)
        self.assertEqual(result['discovery']['selection']['item_id'], 42)
        self.assertTrue(result['discovery']['inventory']['capture_release_verified'])
        self.assertEqual(result['discovery']['inventory']['native_generation'], 987)
        self.assertEqual(result['discovery']['source']['generation'], 7)
        self.assertEqual([call[1] for call in peer.calls if call[0] == 'inventory'],
                         ['handshake', 'page', 'release'])
        self.assertLess(peer.events.index('inventory_closed'), peer.events.index('workshop_open'))
        with JoinedPeer(inventory=raw, inventory_fault='drop_release') as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 2)
        self.assertNotIn('workshop_open', peer.events)
        self.assertNotIn('discovery', result)

    def test_changed_winner_refused_before_final_map_without_selection(self):
        def changed(_identity, _center, count, raw):
            return number(278, 1, raw=raw) if count == 3 else raw
        with JoinedPeer(change=changed) as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 2)
        self.assertEqual(result['status'], 'refused')
        self.assertIn('candidate changed', result['error'])
        self.assertNotIn('approach', result)
        self.assertNotIn('discovery', result)
        self.assertNotIn('map_after_open', peer.events)

    def test_final_map_drift_withdraws_confirmed_native_success(self):
        for after in (terrain(tick=12346), terrain(generation=92), terrain(folder='other')):
            with self.subTest(after=after.witness), JoinedPeer(after=after) as peer:
                process, result = self.cli(peer)
            self.assertEqual(process.returncode, 2)
            self.assertEqual(result['status'], 'refused')
            self.assertIn('Map endpoints changed', result['error'])
            self.assertEqual(len([call for call in peer.calls if call[0] == 'ReadWorkshop']), 3)
            self.assertNotIn('approach', result)
            self.assertNotIn('discovery', result)

    def test_wrong_nonce_or_shared_source_never_publishes_route(self):
        def wrong_nonce(_label, name, reply):
            return {**reply, 3: b'x' * 32} if name == 'ReadObservation' else reply
        with JoinedPeer(map_reply_change=wrong_nonce) as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 2)
        self.assertEqual(result['status'], 'refused')
        self.assertNotIn('workshop_open', peer.events)
        self.assertNotIn('approach', result)
        with JoinedPeer(change=lambda _item, _center, _count, raw: number(24, 12346, 8, raw)) as peer:
            process, result = self.cli(peer)
        self.assertEqual(process.returncode, 2)
        self.assertIn('sources disagree', result['error'])
        self.assertNotIn('map_after_open', peer.events)

    def test_continuation_requires_anchor_before_any_native_connection(self):
        with JoinedPeer() as peer:
            process, result = self.cli(peer, '--start-index', '1')
        self.assertEqual(process.returncode, 2)
        self.assertIn('continuation requires', result['error'])
        self.assertEqual(peer.events, [])


if __name__ == '__main__':
    unittest.main()
