"""Exercise paged log discovery and cross-profile evidence checks."""
from __future__ import annotations

import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from construction_receipt import Manifest
import furniture_inventory as inventory
from test_furniture_inventory import Peer, TOKEN, capture, environment, item, job
from workshop_log_inventory import acquire_logs, project_logs


ROOT = Path(__file__).resolve().parents[1]
MANIFEST = Manifest(987, '53.16', '53.16-r1')


def wood(identity, **changes):
    options = dict(native_type=5, kind='WOOD', material=420, material_index=163, position=(10, 11, 2))
    options.update(changes)
    return item(identity, **options)


class WorkshopLogInventoryTests(unittest.TestCase):
    def test_complete_roster_filters_related_items_and_scoped_material(self):
        rows = [wood(1), wood(2, flags=65), wood(3, container=4), wood(4), wood(5),
                wood(6, position=(40, 10, 2)), wood(7, position=(2, 3, 2)),
                item(8), wood(9, stack=3), wood(10, position=(-1, 0, 0))]
        raw = capture(items=rows, jobs=[job(count=1)], attachments=[(90, 5, 0, -1)])
        logs = project_logs(raw, MANIFEST, lambda: None, [0, 0, 0, 32, 32, 5], [(2, 3, 2, 3, 4, 3)])
        self.assertEqual(logs.ids, (1, 9))
        self.assertEqual(logs.summary['wood_items'], 9)
        self.assertEqual(logs.summary['roster_items'], 10)
        logs.check_selection(9, [10, 11, 2], 5, 420, 163)
        for args in [(10, [10, 11, 2], 5, 420, 163), (9, [11, 11, 2], 5, 420, 163),
                     (9, [10, 11, 2], 6, 420, 163), (9, [10, 11, 2], 5, 421, 163),
                     (9, [10, 11, 2], 5, 420, -1)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                logs.check_selection(*args)

    def test_two_profiles_match_named_source_and_tick_with_independent_generations(self):
        raw = capture(items=[wood(42)], site=1, tick=12345)
        logs = project_logs(raw, MANIFEST, lambda: None)
        source = {'folder': 'region1', 'site': 1, 'tick': 12345, 'df_version': '53.16',
                  'dfhack_version': '53.16-r1', 'generation': 7}
        logs.check_source(source)
        for key, val in [('folder', 'region2'), ('site', 7), ('tick', 12344), ('df_version', 'other'),
                         ('dfhack_version', 'other')]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                logs.check_source(dict(source, **{key: val}))
        at = raw.index(b'DFMJ1200') + 16
        for altered in [raw[:-1], raw + b'!', raw[:at] + b'\0' + raw[at + 1:]]:
            with self.assertRaises(ValueError):
                project_logs(altered, MANIFEST, lambda: None)

    def test_paged_census_released_before_returning_ids(self):
        raw = capture(items=[wood(i) for i in range(1700)])
        with Peer(raw, version=('53.16', '53.16-r1')) as peer:
            with patch.dict(os.environ, environment(peer.address), clear=True):
                logs = acquire_logs(inventory.Authority.load(), inventory.Budget(10000))
        self.assertEqual(logs.ids, tuple(range(1700)))
        self.assertEqual(logs.summary['capture_bytes'], len(raw))
        self.assertTrue(logs.summary['capture_release_verified'])
        self.assertGreaterEqual(peer.calls.count('page'), 2)
        self.assertEqual(peer.calls[-1], 'release')

    def run_cli(self, operations, *extra, child=True):
        from test_locate_workshop_site import WORKSHOP_TOKEN
        import locate_workshop_site
        env = {k: v for k, v in os.environ.items() if not k.startswith('DFMCP_')}
        env.update(DFMCP_ALLOW_UNADMITTED_WORKSHOP_V1_20='1',
                   DFMCP_WORKSHOP_ENDPOINT='%s:%s' % operations.address,
                   DFMCP_WORKSHOP_TOKEN=WORKSHOP_TOKEN.decode(), DFMCP_OPERATIONS_PAGED_TOKEN=TOKEN)
        args = ['--discover-logs', '--x', '15', '--y', '15', '--z', '2', '--width', '1', '--height', '1',
                '--timeout-ms', '10000', *extra]
        if child:
            command = [sys.executable, str(ROOT / 'scripts/locate_workshop_site.py'), *args]
            return subprocess.run(command, env=env, capture_output=True, text=True, timeout=20)
        output = io.StringIO()
        with patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(output):
            status = locate_workshop_site.main(args)
        return subprocess.CompletedProcess(args, status, stdout=output.getvalue(), stderr='')

    def test_cli_empty_or_incomplete_inventory_cannot_offer_a_workshop(self):
        for fault, expected_code in [(None, 0), ('drop_release', 2)]:
            with self.subTest(fault=fault):
                with Peer(capture(), fault=fault, version=('53.16', '53.16-r1')) as operations:
                    run = self.run_cli(operations, child=False)
                self.assertEqual(run.returncode, expected_code, run.stdout + run.stderr)
                result = json.loads(run.stdout)
                self.assertNotIn('config_fields', result)
                if fault is None:
                    self.assertEqual(result['status'], 'no_candidate_logs_observed')
                    self.assertEqual(result['observation_reads'], 0)
                    self.assertEqual(result['inventory']['candidate_logs'], 0)

    def test_cli_discovers_log_then_validates_it_on_the_same_loopback_endpoint(self):
        from test_locate_workshop_site import capture_for, serve_workshop
        raw = capture(items=[wood(42)], site=1, tick=12345)
        with Peer(raw, version=('53.16', '53.16-r1')) as operations:
            calls, errors = [], []

            def accept_workshop():
                try:
                    operations.thread.join(7)
                    self.assertFalse(operations.thread.is_alive())
                    conn, _ = operations.listener.accept()
                    with conn:
                        conn.settimeout(3)
                        serve_workshop(conn, capture_for, calls)
                except Exception as exc:
                    errors.append(exc)

            host = threading.Thread(target=accept_workshop)
            host.start()
            try:
                run = self.run_cli(operations)
            finally:
                host.join(8)
        self.assertFalse(host.is_alive())
        self.assertEqual(errors, [])
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        result = json.loads(run.stdout)
        self.assertEqual(result['config_fields']['item_id'], 42)
        self.assertEqual(result['config_fields']['center'], [15, 15, 2])
        self.assertEqual(result['inventory']['candidate_logs'], 1)
        self.assertEqual(result['config_fields']['generation'], 7)
        self.assertEqual(result['inventory']['native_generation'], 987)
        self.assertEqual(operations.calls, ['handshake', 'page', 'release'])
        self.assertEqual(sum(row[0] == 'ReadWorkshop' for row in calls), 2)

    def test_continuation_binds_exact_inventory_bytes_generation_and_ordered_ids(self):
        import locate_workshop_site as site
        from test_locate_workshop_site import capture_for, unavailable

        original = project_logs(capture(items=[wood(41), wood(42)], site=1, tick=12345),
                                MANIFEST, lambda: None)
        calls = []

        def observe(item_id, center):
            calls.append((item_id, center))
            return site.decode_capture(unavailable(capture_for(item_id, center)))

        client = SimpleNamespace(authority=SimpleNamespace(address=('127.0.0.1', 5000)),
                                 budget=SimpleNamespace(remaining=lambda: 10),
                                 manifest=dict(generation=7, df_version='53.16', dfhack_version='53.16-r1'),
                                 retained=0, observe=observe)
        search = site.Search((15, 15, 2), (1, 1, 1), original.ids, max_pairs=1)
        first = site.locate(client, search, inventory=original)
        self.assertEqual(first['next_index'], 1)
        second = site.locate(client, site.replace(search, start=1),
                             expected_anchor=first['anchor_sha256'], inventory=original)
        self.assertEqual(second['status'], 'no_eligible_site_observed')
        self.assertFalse(second['complete_negative'])
        alternatives = [
            project_logs(capture(items=[wood(41), wood(42, position=(11, 11, 2))], site=1, tick=12345),
                         MANIFEST, lambda: None),
            project_logs(capture(items=[wood(41), wood(42, material_index=164)], site=1, tick=12345),
                         MANIFEST, lambda: None),
            project_logs(capture(items=[wood(41), wood(42)], site=1, tick=12345),
                         Manifest(988, '53.16', '53.16-r1'), lambda: None),
            project_logs(capture(items=[wood(40), wood(42)], site=1, tick=12345),
                         MANIFEST, lambda: None),
        ]
        for changed in alternatives:
            before = len(calls)
            with self.subTest(summary=changed.summary), self.assertRaisesRegex(ValueError, 'anchor differs'):
                site.locate(client, site.replace(search, start=1, items=changed.ids),
                            expected_anchor=first['anchor_sha256'], inventory=changed)
            self.assertEqual(len(calls), before + 1)
        with self.assertRaisesRegex(ValueError, 'anchor differs'):
            site.locate(client, site.replace(search, start=1, items=tuple(reversed(original.ids))),
                        expected_anchor=first['anchor_sha256'], inventory=original)


if __name__ == '__main__':
    unittest.main()
