#!/usr/bin/env python3
"""Exercise multi-window mine target discovery against canonical dig/1.16 captures."""
from __future__ import annotations

import collections
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import unittest

import dig_designation_client as dig
import dig_target_locator as locator
from test_dig_designation_client import FakeGame, MANIFEST, Peer, REGION, TOKEN

ROOT = Path(__file__).resolve().parents[1]


def rectangle(x, y, z, width, height):
    return dict(zip(dig.REGION_KEYS, (x, y, z, width, height)))


class Terrain:
    """Read the same terrain at any native-sized request, with exact native cell order."""

    def __init__(self, walls=(), jobs=()):
        self.walls = set(walls)
        self.jobs = set(jobs)
        self.calls = []
        self.folder = 'region-test'
        self.tick = 100
        self.sequence = 2
        self.site = 1
        self.dimensions = (128, 128, 32)
        self.generation = 7
        self.dfhack_version = MANIFEST['dfhack_version']
        self.change = None
        self.changed_temperatures = {}
        self.deadline_checks = 0
        self.extra_flags = {}

    def remaining(self):
        self.deadline_checks += 1
        return 10

    def observe(self, selected):
        x, y, z, width, height = dig.region(selected)
        self.calls.append(dict(selected))
        if self.change is not None:
            self.change(self)
        raw = bytearray(b'DFMDG016' + struct.pack('>QQQIIII', self.generation, self.sequence, self.tick,
                                                 self.site, *self.dimensions))
        raw += dig.region_bytes(selected) + b'\x01' + dig.text(self.folder.encode())
        raw += struct.pack('>H', (width + 2) * (height + 2) * 3)
        for pz in range(z - 1, z + 2):
            for py in range(y - 1, y + height + 1):
                for px in range(x - 1, x + width + 1):
                    coord = (px, py, pz)
                    target = pz == z and x <= px < x + width and y <= py < y + height
                    flags = int(coord in self.walls) | (8 if target and coord in self.jobs else 0)
                    flags |= self.extra_flags.get(coord, 0)
                    raw.append(2)
                    raw += struct.pack('>IIIIIIHHBBB', 1, 0, 0, 0, 0, 0,
                                       self.changed_temperatures.get(coord, 10015), 10015, 0, 0, flags)
        source = dict(MANIFEST, generation=self.generation, dfhack_version=self.dfhack_version)
        value = bytes(raw)
        return dict(manifest=source, observation=dig.observation(value, selected), raw=value)


def walls_in(selected):
    x, y, z, width, height = dig.region(selected)
    return {(px, py, z) for py in range(y, y + height) for px in range(x, x + width)}


class LocatorTests(unittest.TestCase):
    def test_find_across_both_native_window_seams_on_second_level(self):
        domain = rectangle(10, 10, 2, 15, 10)
        target = rectangle(17, 17, 3, 2, 2)
        terrain = Terrain(walls_in(target))
        result = locator.search(terrain, domain, levels=2)
        self.assertEqual(result['status'], 'target_found')
        self.assertEqual(result['target'], target)
        self.assertEqual(terrain.calls[-1], target)
        self.assertTrue(any(c['z'] == 2 for c in terrain.calls))
        self.assertEqual(result['windows_read'], len(terrain.calls) - 1)
        reference = Terrain(walls_in(target)).observe(target)
        witness = hashlib.sha256(reference['raw']).digest()
        self.assertEqual(result['expected_witness'], witness.hex())
        self.assertEqual(result['confirm_plan'], dig.plan_for(target, False, witness).hex())
        self.assertGreater(terrain.deadline_checks, 0)

    def test_empty_paginated_domain_tests_every_rectangular_origin_once(self):
        domain = rectangle(11, 9, 2, 23, 17)
        width, height, levels = 3, 4, 3
        terrain = Terrain()
        seen = collections.Counter()
        cursor = total = 0
        while True:
            first_call = len(terrain.calls)
            result = locator.search(terrain, domain, width, height, levels, 3, cursor)
            windows = terrain.calls[first_call:]
            self.assertEqual(result['windows_read'], len(windows))
            self.assertLessEqual(len(windows), 3)
            total += result['origins_examined']
            for window in windows:
                x, y, z, w, h = dig.region(window)
                seen.update((px, py, z) for py in range(y, y + h - height + 1)
                            for px in range(x, x + w - width + 1))
            if result['status'] == 'no_eligible_target_observed':
                self.assertIsNone(result.get('next_window'))
                break
            self.assertEqual(result['status'], 'window_budget_exhausted')
            self.assertEqual(result['next_window'], cursor + len(windows))
            self.assertGreater(result['next_window'], cursor)
            cursor = result['next_window']
        expected = {(px, py, z) for z in range(2, 2 + levels)
                    for py in range(9, 9 + domain['height'] - height + 1)
                    for px in range(11, 11 + domain['width'] - width + 1)}
        self.assertEqual(seen, collections.Counter(expected))
        self.assertEqual(total, len(expected))

    def test_source_and_per_cell_drift_refuse_exact_handoff(self):
        domain = rectangle(10, 10, 2, 8, 8)
        target = rectangle(12, 12, 2, 2, 2)
        changes = [
            lambda t: setattr(t, 'folder', 'other-save'),
            lambda t: setattr(t, 'site', 2),
            lambda t: setattr(t, 'sequence', 3),
            lambda t: setattr(t, 'generation', 8),
            lambda t: setattr(t, 'tick', 101),
            lambda t: setattr(t, 'dimensions', (128, 127, 32)),
            lambda t: setattr(t, 'dfhack_version', 'other-dfhack'),
            # Visible, still harmless change on the top halo layer.
            lambda t: t.changed_temperatures.update({(11, 11, 3): 10016}),
            lambda t: t.jobs.add((12, 12, 2)),
            lambda t: t.extra_flags.update({(11, 12, 2): 8}),  # impossible exact halo job bit
            lambda t: t.extra_flags.update({(11, 12, 2): 4}),  # changing halo occupancy
        ]
        for change in changes:
            with self.subTest(change=change):
                terrain = Terrain(walls_in(target))
                terrain.change = lambda t: change(t) if len(t.calls) == 2 else None
                with self.assertRaises(dig.Rejected):
                    locator.search(terrain, domain)
                self.assertEqual(terrain.calls, [domain, target])

    def test_existing_job_outside_exact_target_has_native_request_scoped_flag(self):
        domain = rectangle(10, 10, 2, 8, 8)
        target = rectangle(12, 12, 2, 2, 2)
        terrain = Terrain(walls_in(target), jobs=[(11, 12, 2)])
        result = locator.search(terrain, domain)
        self.assertEqual(result['status'], 'target_found')
        self.assertEqual(result['target'], target)

    def test_invalid_geometry_and_budgets_make_no_native_read(self):
        domain = rectangle(10, 10, 2, 8, 8)
        cases = [
            (dict(domain, x=0), {}), (dict(domain, y=32765), {}),
            (dict(domain, z=32766), {'levels': 2}), (domain, {'levels': 0}),
            (domain, {'target_width': 9}), (dict(domain, height=1), {'target_height': 2}),
            (domain, {'max_windows': 0}), (domain, {'start_window': 1}),
        ]
        for area, kwargs in cases:
            with self.subTest(area=area, kwargs=kwargs):
                terrain = Terrain()
                with self.assertRaises(dig.Rejected):
                    locator.search(terrain, area, **kwargs)
                self.assertEqual(terrain.calls, [])

    def test_cli_finds_confirmable_target_using_only_native_reads(self):
        game = FakeGame()
        with Peer(game) as peer:
            env = {k: v for k, v in os.environ.items() if not k.startswith('DFMCP_')}
            env.update(DFMCP_ALLOW_UNADMITTED_DIG_V1_16='1', DFMCP_DIG_TOKEN=TOKEN.decode(),
                       DFMCP_DIG_ENDPOINT=peer.address)
            command = [sys.executable, str(ROOT / 'scripts/dig_designation_client.py'), 'locate']
            for key, value in REGION.items():
                command.extend(['--' + key, str(value)])
            run = subprocess.run(command, env=env, capture_output=True, text=True, timeout=10)
        self.assertEqual(run.returncode, 0, run.stderr)
        result = json.loads(run.stdout)
        self.assertEqual(result['status'], 'target_found')
        self.assertEqual(result['target'], REGION)
        self.assertEqual(game.calls, ['Handshake', 'ReadDesignation', 'ReadDesignation'])
        self.assertNotIn(TOKEN.decode(), run.stdout)


if __name__ == '__main__':
    unittest.main()
