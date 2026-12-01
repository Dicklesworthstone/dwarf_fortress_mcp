"""Actual native Tree vectors and independent malformed-capsule regressions."""
from __future__ import annotations

import copy
import hashlib
import json
from pathlib import Path
import struct
import unittest

from build_placement_wire import Rejected
import tree_harvest_capture as tree

ROOT = Path(__file__).resolve().parents[1]
GOLDEN = bytes.fromhex(json.loads((ROOT / 'tests/native/tree_harvest/vectors.json').read_text())['capture'])


def encoded(c):
    """Independent test peer encoding of the documented native field order."""
    pos = lambda p: struct.pack('>III', *p)
    folder = c['folder'].encode('utf-8')
    raw = bytearray(b'DFMTC021' + struct.pack('>QQQIIIII', c['generation'], c['sequence'], c['tick'],
                                           c['site'], *c['dimensions'], c['next_item']))
    raw += struct.pack('>H', len(folder)) + folder + pos(c['root'])
    raw += struct.pack('>BiIII', c['root_presence'], c['species'], *c['size']) + pos(c['designation'])
    raw += bytes(c[k] for k in ('paused', 'mature', 'alive', 'complete', 'existing_job'))
    raw += struct.pack('>H', len(c['body'])) + b''.join(struct.pack('>H', value) for value in c['body'])
    raw += struct.pack('>H', len(c['cells']))
    for cell in c['cells']:
        raw += pos(cell['position']) + bytes([cell['presence']])
        if cell['presence'] == 2:
            raw += struct.pack('>IIIIHHBBB', *(cell[k] for k in ('tile_type', 'designation_other', 'occupancy',
                               'block_other')), *cell['temperature'], cell['dig'], cell['liquid'], cell['designated'])
    raw += bytes([len(c['workers'])])
    for worker in c['workers']:
        raw += struct.pack('>I', worker['id']) + pos(worker['position'])
        raw += bytes(worker[k] for k in tree.WORKER_FIELDS)
    raw += bytes([len(c['tools'])])
    for tool in c['tools']:
        raw += struct.pack('>IIIIi', tool['id'], tool['flags'], tool['flags2'], tool['holder'], tool['role'])
        raw += pos(tool['position']) + bytes(tool[k] for k in tree.TOOL_FIELDS)
    return bytes(raw)


def fixture(root=(15, 15, 2)):
    c = tree.decode_capture(GOLDEN)
    shift = [root[i] - c['root'][i] for i in range(3)]
    for p in [c['root'], c['designation'], *(cell['position'] for cell in c['cells'])]:
        for i in range(3):
            p[i] += shift[i]
    return c


def absent(root=(15, 15, 2), presence=2):
    c = fixture(root)
    c.update(root_presence=presence, species=-1, size=[0, 0, 0], designation=[0, 0, 0],
             mature=False, alive=False, complete=False, existing_job=False, body=[], cells=[], workers=[], tools=[])
    return encoded(c)


def large_fixture(root=(40, 40, 2)):
    c = fixture(root)
    c.update(dimensions=[128, 128, 8], size=[30, 30, 2], designation=list(root), body=[0] * 1800)
    c['body'][15 * 30 + 15] = 1
    cell = c['cells'][0]
    c['cells'] = []
    for z in range(root[2], root[2] + 2):
        for y in range(root[1] - 16, root[1] + 16):
            for x in range(root[0] - 16, root[0] + 16):
                next_cell = copy.deepcopy(cell)
                next_cell['position'] = [x, y, z]
                c['cells'].append(next_cell)
    return encoded(c)


class TreeCaptureTests(unittest.TestCase):
    def test_native_golden_capture_and_independent_encoding_agree(self):
        c = tree.decode_capture(GOLDEN)
        self.assertEqual(encoded(c), GOLDEN)
        self.assertEqual(c['witness'], 'c444ed57eeae164822fb45fe2b15ec4f678683de3d06d44bb26651dcb95eddbd')
        self.assertTrue(c['eligible'])
        self.assertEqual(c['root'], [15, 15, 2])
        self.assertEqual(c['designation'], [16, 15, 2])
        self.assertEqual(c['effect_scope'], [13, 0, 2, 31, 17, 2])
        self.assertEqual([w['id'] for w in c['eligible_workers']], [252])
        self.assertEqual([t['id'] for t in c['offered_tools']], [62])

    def test_every_truncation_and_trailing_bytes_are_rejected(self):
        for end in range(len(GOLDEN)):
            with self.subTest(end=end), self.assertRaises(Rejected):
                tree.decode_capture(GOLDEN[:end])
        for raw in (GOLDEN + b'\0', b'OTHER021' + GOLDEN[8:], b'\0' * (tree.MAX_CAPTURE_BYTES + 1)):
            with self.assertRaises(Rejected):
                tree.decode_capture(raw)

    def test_invalid_source_fields_fail_before_readiness(self):
        cases = [('generation', 0), ('generation', 2**64 - 1), ('sequence', 2**64 - 1),
                 ('tick', tree.MAX_TICK + 1), ('site', 2**31), ('next_item', 2**31),
                 ('dimensions', [0, 64, 8]), ('dimensions', [32769, 64, 8]),
                 ('root', [64, 15, 2]), ('root_presence', 3), ('folder', 'bad\0folder'),
                 ('paused', 2)]
        for key, value in cases:
            with self.subTest(key=key, value=value), self.assertRaises(Rejected):
                c = fixture()
                c[key] = value
                tree.decode_capture(encoded(c))
        broken_utf8 = GOLDEN.replace(b'region1', b'\xffegion1')
        with self.assertRaises(Rejected):
            tree.decode_capture(broken_utf8)

    def test_missing_hidden_and_visible_absent_roots_stay_distinct(self):
        for presence in (0, 1, 2):
            c = tree.decode_capture(absent(presence=presence))
            self.assertEqual(c['root_presence'], presence)
            self.assertFalse(c['eligible'])
            self.assertIsNone(c['effect_scope'])
            self.assertEqual(c['workers'], [])
            self.assertEqual('root_not_visible' in c['blockers'], presence != 2)
        c = fixture()
        c['mature'] = False
        with self.assertRaises(Rejected):
            tree.decode_capture(encoded(c))

    def test_hidden_halo_preserves_redaction_and_checks_its_whole_domain(self):
        c = fixture()
        c['cells'][0] = {'position': c['cells'][0]['position'], 'presence': 1}
        c.update(body=[], designation=[0, 0, 0], complete=False, workers=[], tools=[])
        observed = tree.decode_capture(encoded(c))
        self.assertIn('tree_halo_not_fully_visible', observed['blockers'])
        self.assertIsNone(observed['effect_scope'])
        for change in ({'complete': True}, {'body': [1] * 9}, {'workers': fixture()['workers']},
                       {'designation': [16, 15, 2]}, {'cells': c['cells'][:-1]}):
            with self.subTest(change=change), self.assertRaises(Rejected):
                invalid = copy.deepcopy(c)
                invalid.update(change)
                tree.decode_capture(encoded(invalid))

    def test_complete_geometry_rejects_fabricated_trunks_halos_and_designations(self):
        for mutate in (
            lambda c: c['body'].pop(),
            lambda c: c['body'].__setitem__(4, 0),
            lambda c: c['cells'].reverse(),
            lambda c: c['cells'].pop(),
            lambda c: c['cells'][0]['position'].__setitem__(0, 64),
            lambda c: c.__setitem__('designation', [15, 15, 2]),
            lambda c: c.__setitem__('size', [65, 3, 1]),
            lambda c: c.__setitem__('size', [64, 64, 64]),
            lambda c: c.__setitem__('root', [1, 15, 2]),
            lambda c: c['workers'][0]['position'].__setitem__(1, 64),
            lambda c: c['tools'][0]['position'].__setitem__(2, 8),
        ):
            with self.subTest(mutate=mutate), self.assertRaises(Rejected):
                c = fixture()
                mutate(c)
                tree.decode_capture(encoded(c))

    def test_readiness_never_assigns_workers_tools_or_ignores_hazards(self):
        changes = [({'paused': False}, 'game_not_paused'), ({'alive': False}, 'tree_not_alive'),
                   ({'complete': False}, 'tree_capture_incomplete'),
                   ({'existing_job': True}, 'existing_target_job'), ({'species': -1}, 'tree_species_unknown'),
                   ({'sequence': 2**64 - 2}, 'sequence_exhausted')]
        for values, reason in changes:
            c = fixture()
            c.update(values)
            self.assertIn(reason, tree.decode_capture(encoded(c))['blockers'])
        for field in tree.WORKER_FIELDS:
            c = fixture()
            c['workers'][0][field] = False
            self.assertIn('no_observed_available_woodcutter', tree.decode_capture(encoded(c))['blockers'])
        for field, value in [(name, False) for name in tree.TOOL_FIELDS] + [
                ('role', -1), ('role', 1), ('role', 2), ('flags2', 1), ('flags', 1 << 12)]:
            c = fixture()
            c['tools'][0][field] = value
            self.assertIn('no_observed_available_axe', tree.decode_capture(encoded(c))['blockers'])
        for field, value, reason in [('liquid', 1, 'tree_halo_liquid'),
                                      ('temperature', [10081, 10000], 'tree_halo_too_hot')]:
            c = fixture()
            c['cells'][0][field] = value
            self.assertIn(reason, tree.decode_capture(encoded(c))['blockers'])
        for field in ('dig', 'occupancy'):
            c = fixture()
            next(cell for cell in c['cells'] if cell['position'] == c['designation'])[field] = 1
            self.assertIn('designation_not_free', tree.decode_capture(encoded(c))['blockers'])

    def test_duplicate_actor_ids_noncanonical_flags_and_excess_censuses_refuse(self):
        for mutate in (lambda c: c['workers'].append(c['workers'][0]),
                       lambda c: c['tools'].append(c['tools'][0]),
                       lambda c: c['workers'][0].__setitem__('visible', 2),
                       lambda c: c['tools'][0].__setitem__('role', 3),
                       lambda c: c['cells'][0].__setitem__('dig', 8),
                       lambda c: c.__setitem__('workers', c['workers'] * 33),
                       lambda c: c.__setitem__('tools', c['tools'] * 9)):
            with self.subTest(mutate=mutate), self.assertRaises(Rejected):
                c = fixture()
                mutate(c)
                tree.decode_capture(encoded(c))

    def test_maximum_halo_can_exceed_operations_page_size(self):
        raw = large_fixture()
        self.assertGreater(len(raw), 64 * 1024 + 4096)
        c = tree.decode_capture(raw)
        self.assertEqual(len(c['cells']), tree.MAX_CELLS)
        self.assertTrue(c['eligible'])
        self.assertEqual(c['effect_scope'], [24, 24, 2, 55, 55, 3])
        self.assertEqual(c['witness'], hashlib.sha256(raw).hexdigest())

    def test_cooperative_budget_failure_never_yields_partial_readiness(self):
        calls = 0
        def guard():
            nonlocal calls
            calls += 1
            if calls == 20:
                raise Rejected('test allowance exhausted')
        with self.assertRaisesRegex(Rejected, 'allowance exhausted'):
            tree.decode_capture(GOLDEN, guard)
        self.assertEqual(calls, 20)


if __name__ == '__main__':
    unittest.main()
