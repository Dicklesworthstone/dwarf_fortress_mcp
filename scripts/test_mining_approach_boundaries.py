"""Shared acquisition limits apply before bytes or new profile handshakes."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
import time
import unittest
from unittest.mock import Mock, patch

import dig_designation_client as dig
import excavation_observer as native
import locate_mining_approach as live


def environment():
    return {live.OPT_IN: '1', live.ENDPOINT: '127.0.0.1:5000',
            'DFMCP_MAP_TOKEN': 'm' * 32, 'DFMCP_DIG_TOKEN': 'd' * 32}


class MiningApproachBoundaryTests(unittest.TestCase):
    def test_environment_rejects_unrelated_authority_before_any_connection(self):
        for forbidden in ('DFMCP_DIG_ENDPOINT', 'DFMCP_ALLOW_LIVE_INPUT',
                          'DFMCP_ALLOW_UNADMITTED_DIG', 'DFMCP_UNRECOGNIZED'):
            env = dict(environment(), **{forbidden: '0'})
            output = StringIO()
            arguments = ['--x', '1', '--y', '1', '--z', '1', '--width', '4',
                         '--height', '4', '--approach-from', '1', '1', '1']
            with self.subTest(forbidden=forbidden), patch.dict(os.environ, env, clear=True), \
                    patch.object(dig.socket, 'socket') as socket, redirect_stdout(output):
                self.assertEqual(live.main(arguments), 2)
            socket.assert_not_called()
            self.assertFalse(json.loads(output.getvalue())['ok'])
            self.assertNotIn(env['DFMCP_MAP_TOKEN'], output.getvalue())
            self.assertNotIn(env['DFMCP_DIG_TOKEN'], output.getvalue())

    def test_credentials_endpoint_and_opt_in_are_closed_and_rechecked(self):
        mutations = [(live.OPT_IN, '0'), (live.ENDPOINT, 'example.com:5000'),
                     (live.ENDPOINT, '192.0.2.1:5000')]
        for name in ('DFMCP_MAP_TOKEN', 'DFMCP_DIG_TOKEN'):
            mutations.extend(((name, ''), (name, 'a' * 31), (name, 'b' * 257)))
        for name, value in mutations:
            with self.subTest(name=name, length=len(value)), \
                    patch.dict(os.environ, environment(), clear=True):
                authority = live.Authority.load()
                os.environ[name] = value
                with self.assertRaises(ValueError):
                    authority.guard()
        with patch.dict(os.environ, environment(), clear=True):
            authority = live.Authority.load()
            os.environ['DFMCP_MAP_TOKEN'] = 'r' * 32
            with self.assertRaises(ValueError):
                authority.guard()

    def test_shared_wire_ceiling_counts_both_profiles_and_refuses_before_io(self):
        with patch.dict(os.environ, environment(), clear=True), \
                patch.object(live, 'MAX_WIRE_BYTES', 5):
            authority = live.Authority.load()
            budget = live.Budget(10000, authority.guard)
            clients = []
            for kind in (live.MapReadClient, live.DigReadClient):
                client = object.__new__(kind)
                client.budget, client.closed = budget, False
                client.deadline = time.monotonic() + 60
                client.sock, client.left = Mock(), native.MAX_WIRE
                clients.append(client)
            map_client, dig_client = clients
            map_client.send(b'ab')
            dig_client.sock.recv.return_value = b'xyz'
            self.assertEqual(dig_client.read(3), b'xyz')
            self.assertEqual(budget.wire_bytes, 5)
            with self.assertRaises(ValueError):
                map_client.read(1)
            with self.assertRaises(ValueError):
                dig_client.send(b'!')
            map_client.sock.sendall.assert_called_once_with(b'ab')
            map_client.sock.recv.assert_not_called()
            dig_client.sock.recv.assert_called_once_with(3)
            dig_client.sock.sendall.assert_not_called()
            self.assertEqual(budget.wire_bytes, 5)

    def test_expired_shared_deadline_prevents_each_profile_connect_and_closes(self):
        for kind in (live.MapReadClient, live.DigReadClient):
            with self.subTest(profile=kind.__name__), \
                    patch.dict(os.environ, environment(), clear=True), \
                    patch.object(live.time, 'monotonic', return_value=10.0) as now, \
                    patch.object(dig.socket, 'socket') as socket:
                authority = live.Authority.load()
                budget = live.Budget(1000, authority.guard)
                now.return_value = 11.0
                args = (authority, native.Region((1, 1, 1), (4, 4, 1)), budget) \
                    if kind is live.MapReadClient else (authority, budget)
                with self.assertRaises(ValueError):
                    kind(*args)
                socket.return_value.connect.assert_not_called()
                socket.return_value.sendall.assert_not_called()
                socket.return_value.close.assert_called_once()

    def test_fragmented_greeting_cannot_restart_shared_deadline(self):
        for kind in (live.MapReadClient, live.DigReadClient):
            with self.subTest(profile=kind.__name__), \
                    patch.dict(os.environ, environment(), clear=True), \
                    patch.object(live.time, 'monotonic', return_value=10.0) as now, \
                    patch.object(dig.socket, 'socket') as socket:
                authority = live.Authority.load()
                budget = live.Budget(1000, authority.guard)

                def partial(_size):
                    now.return_value = 11.0
                    return b'DFHa'

                socket.return_value.recv.side_effect = partial
                args = (authority, native.Region((1, 1, 1), (4, 4, 1)), budget) \
                    if kind is live.MapReadClient else (authority, budget)
                with self.assertRaises(ValueError):
                    kind(*args)
                socket.return_value.connect.assert_called_once_with(('127.0.0.1', 5000))
                socket.return_value.recv.assert_called_once_with(12)
                socket.return_value.close.assert_called_once()
                self.assertEqual(budget.wire_bytes, 24)


if __name__ == '__main__':
    unittest.main()

