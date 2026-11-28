"""Workshop/1.20 eligibility and canonical decoding against the native capture vectors."""
import hashlib
import json
from pathlib import Path
import unittest

from workshop_site_capture import MAX_I32, MAX_TICK, MAX_U64, decode_capture

VECTORS = json.loads((Path(__file__).resolve().parents[1] / 'tests/native/workshop/vectors.json').read_bytes())
CAPTURE = bytes.fromhex(VECTORS['capture'])
# Native golden: seven-byte folder, nine 17-byte visible tiles, one visible log,
# zero job references, and one worker. Variable-width cases splice complete records.
TILE, ITEM, GROUND, WORKERS = 94, 247, 297, 315


def number(at, value, width=4, raw=CAPTURE):
    return raw[:at] + value.to_bytes(width, 'big') + raw[at + width:]


class CaptureTests(unittest.TestCase):
    def test_native_capture_and_digest(self):
        c = decode_capture(CAPTURE)
        self.assertEqual((c['generation'], c['sequence'], c['tick'], c['folder'], c['site']),
                         (7, 0, 12345, 'region1', 1))
        self.assertEqual((c['dimensions'], c['center'], c['item_id']), ([64, 64, 8], [15, 15, 2], 42))
        self.assertTrue(c['eligible'])
        self.assertEqual(c['blockers'], [])
        self.assertEqual((c['item']['material'], c['item']['position']), (420, [10, 11, 2]))
        self.assertEqual([(w['id'], w['position']) for w in c['eligible_workers']], [(3, [20, 20, 2])])
        self.assertEqual(c['witness'], hashlib.sha256(CAPTURE).hexdigest())
        selection = CAPTURE[77:TILE]
        self.assertEqual(hashlib.sha256(b'dfmcp-workshop-plan/1\0' + selection +
                                        bytes.fromhex(c['witness'])).hexdigest(), VECTORS['plan'])

    def test_native_stage_zero_readback_preserves_the_original_selection(self):
        record = bytes.fromhex(VECTORS['placed'])
        at = record.index(b'DFMWC020', record.index(CAPTURE) + len(CAPTURE))
        size = int.from_bytes(record[at - 2:at], 'big')
        c = decode_capture(record[at:at + size])
        self.assertEqual(c['sequence'], 1)
        self.assertTrue(c['item']['in_job'])
        self.assertEqual(c['item']['jobs'], [90])
        self.assertTrue(all(t['occupied'] and t['building'] == 70 for t in c['tiles']))
        self.assertEqual(c['blockers'], ['footprint_not_free', 'footprint_not_empty_floor',
                                         'material_unavailable'])

    def test_redacted_tiles_and_material(self):
        for tag, presence in [(0, 'missing'), (1, 'hidden')]:
            c = decode_capture(CAPTURE[:TILE] + bytes([tag]) + CAPTURE[TILE + 17:])
            self.assertEqual(c['tiles'][0], {'presence': presence})
            self.assertEqual(c['blockers'], ['footprint_not_fully_visible', 'footprint_not_empty_floor'])
            c = decode_capture(CAPTURE[:ITEM] + bytes([tag]) + CAPTURE[WORKERS:])
            self.assertEqual(c['item'], {'presence': presence})
            self.assertEqual(c['blockers'], ['material_unavailable'])

    def test_all_blockers_and_canonical_order(self):
        raw = CAPTURE[:WORKERS] + b'\x00'
        for offset, value, size in [(16, MAX_U64 - 1, 8), (48, MAX_I32, 4), (52, MAX_I32, 4),
                                    (56, 65536, 4), (73, 0, 4), (248, 16, 4), (252, 14, 4),
                                    (260, 0, 1)]:
            raw = number(offset, value, size, raw)
        raw = raw[:TILE] + b'\x01' + raw[TILE + 17:]
        self.assertEqual(decode_capture(raw)['blockers'], [
            'game_not_paused', 'footprint_not_free', 'footprint_not_supported', 'worker_census_incomplete',
            'sequence_exhausted', 'building_id_exhausted', 'job_id_exhausted', 'building_capacity_exhausted',
            'footprint_not_fully_visible', 'footprint_not_empty_floor', 'material_unavailable',
            'material_inside_footprint', 'no_observed_available_carpenter',
        ])

    def test_material_and_footprint_have_different_native_requirements(self):
        for offset, value, size in [(TILE+5, 2, 1), (TILE+6, 1, 1), (TILE+7, 1, 1),
                                    (TILE+8, 1, 1), (TILE+9, 1, 1), (TILE+10, 1, 4),
                                    (TILE+14, 1, 1), (TILE+16, 1, 1)]:
            self.assertEqual(decode_capture(number(offset, value, size))['blockers'],
                             ['footprint_not_empty_floor'])
        for offset, value, size in [(260, 0, 1), (261, 0, 1), (270, 0xffffffff, 4), (282, 1, 4),
                                    (286, 1, 4), (290, 1, 4), (294, 0, 1), (295, 1, 1),
                                    (GROUND+5, 2, 1), (GROUND+6, 1, 1), (GROUND+14, 1, 1),
                                    (314, 0, 1)]:
            self.assertEqual(decode_capture(number(offset, value, size))['blockers'], ['material_unavailable'])
        for bits in [1 << 28, 1 << 29, 3 << 28]:
            self.assertTrue(decode_capture(number(286, bits))['eligible'])
        self.assertTrue(decode_capture(number(GROUND+16, 1, 1))['eligible'])
        self.assertTrue(decode_capture(number(GROUND+8, 1, 1))['eligible'])
        self.assertEqual(decode_capture(CAPTURE[:296] + b'\x01' +
                                        (42).to_bytes(4, 'big') + CAPTURE[GROUND:])['blockers'],
                         ['material_unavailable'])

    def test_worker_eligibility_and_complete_census(self):
        for offset in range(332, 339):
            c = decode_capture(number(offset, 0, 1))
            self.assertFalse(c['eligible'])
            self.assertEqual(c['eligible_workers'], [])
            self.assertEqual(c['blockers'], ['no_observed_available_carpenter'])
        second = number(0, 4, raw=CAPTURE[316:])
        raw = number(315, 2, 1, number(337, 0, 1)) + second
        c = decode_capture(raw)
        self.assertEqual([w['id'] for w in c['eligible_workers']], [4])
        self.assertEqual(len(c['workers']), 2)
        self.assertEqual(decode_capture(CAPTURE[:315] + b'\x00')['blockers'],
                         ['no_observed_available_carpenter'])
        empty = number(76, 0, 1, CAPTURE[:315] + b'\x00')
        self.assertEqual(decode_capture(empty)['blockers'],
                         ['worker_census_incomplete', 'no_observed_available_carpenter'])

    def test_binary_bounds_and_bad_native_values(self):
        for end in range(len(CAPTURE)):
            with self.assertRaises(ValueError):
                decode_capture(CAPTURE[:end])
        bad = [CAPTURE + b'\0', b'\0' * 2049, bytearray(CAPTURE), number(0, 0, 1),
               number(8, 0, 8), number(8, MAX_U64, 8), number(16, MAX_U64, 8),
               number(24, MAX_TICK+1, 8), number(32, MAX_I32+1), number(36, 0),
               number(40, 32769), number(48, MAX_I32+1), number(56, 65537), number(60, 1),
               number(64, 513, 2), number(66, 0, 1), number(66, 255, 1), number(77, 2, 1),
               number(78, MAX_I32), number(82, 0), number(86, 63), number(90, 8),
               number(TILE, 3, 1), number(TILE+1, MAX_I32+1), number(TILE+5, 9, 1),
               number(TILE+6, 8, 1), number(TILE+7, 8, 1), number(TILE+9, 4, 1),
               number(ITEM, 3, 1), number(248, 64), number(262, MAX_I32+1),
               number(278, MAX_I32+1), number(282, MAX_I32+1), number(290, 4097),
               number(296, 9, 1), number(GROUND, 1, 1), number(315, 33, 1),
               number(76, 0, 1), number(316, MAX_I32), number(320, 64),
               number(315, 2, 1) + CAPTURE[316:],
               CAPTURE[:296] + b'\x02' + (7).to_bytes(4, 'big') * 2 + CAPTURE[GROUND:],
               CAPTURE[:TILE+15] + b'\x01' + MAX_I32.to_bytes(4, 'big') + CAPTURE[TILE+16:]]
        bad.extend(number(offset, 2, 1) for offset in [73, 74, 75, 76, TILE+8, TILE+14, TILE+15,
                                                        TILE+16, 260, 261, 294, 295, 314, *range(332, 339)])
        for i, raw in enumerate(bad):
            with self.subTest(i=i), self.assertRaises(ValueError):
                decode_capture(raw)


if __name__ == '__main__':
    unittest.main()
