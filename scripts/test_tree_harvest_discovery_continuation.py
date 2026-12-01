"""Continuation identity and incomplete readiness in the read-only Tree locator."""
from __future__ import annotations

import contextlib
import copy
import io
import json
import unittest
from unittest.mock import patch

import locate_tree_harvest as scout
from build_placement_wire import Rejected, canonical
from test_locate_tree_harvest import BASE, READ_SCOPE, TreePeer, fake_client
from test_tree_harvest_capture import absent, encoded, fixture, large_fixture


class TreeDiscoveryContinuationTests(unittest.TestCase):
    def test_continuation_requires_anchor_before_authority_or_observation(self):
        search = scout.Search((14, 15, 2), (2, 1, 1), (0, 0, 0, 63, 63, 7), start=1)
        client = fake_client()
        with self.assertRaisesRegex(Rejected, 'continuation requires'):
            scout.locate(client, search)
        self.assertEqual(client.calls, [])
        for anchor in (None, '', 'A' * 64):
            extra = [] if anchor is None else ['--expect-anchor', anchor]
            output = io.StringIO()
            with self.subTest(anchor=anchor), patch.object(scout.Authority, 'load') as authority:
                with patch.object(scout, 'TreeClient') as contact, contextlib.redirect_stdout(output):
                    code = scout.main([*BASE, *READ_SCOPE, '--start-index', '1', *extra])
                authority.assert_not_called()
                contact.assert_not_called()
            result = json.loads(output.getvalue())
            self.assertEqual((code, result['status']), (2, 'refused'))
            self.assertNotIn('selection', result)

    def test_continuation_anchor_pins_item_horizon_registry_source_and_host_policy(self):
        first_search = scout.Search((14, 15, 2), (2, 1, 1), (0, 0, 0, 63, 63, 7), max_roots=1)
        first = scout.locate(fake_client(lambda root, n: absent(root)), first_search, host_digest='1' * 64)
        resumed_search = scout.Search(first_search.origin, first_search.size, first_search.read_scope, start=1)
        anchor = first['anchor_sha256']
        current = scout.locate(fake_client(lambda root, n: absent(root)), resumed_search,
                               expected_anchor=anchor, host_digest='1' * 64)
        self.assertEqual((current['status'], current['start_index'], current['roots_examined']),
                         ('no_eligible_tree_observed', 1, 1))
        self.assertTrue(current['page_eligibility_complete'])
        self.assertFalse(current['entire_domain_examined'])
        for changed in ('next_item', 'tick', 'sequence', 'folder', 'retained',
                        'version', 'endpoint', 'host_policy'):
            with self.subTest(changed=changed):
                def capture(root, _number):
                    c = scout.decode_capture(absent(root))
                    if changed in ('next_item', 'tick', 'sequence'):
                        c[changed] += 1
                    elif changed == 'folder':
                        c['folder'] = 'region2'
                    return encoded(c)
                client = fake_client(capture)
                if changed == 'retained':
                    client.retained = 1
                elif changed == 'version':
                    client.manifest['dfhack_version'] = 'other-build'
                elif changed == 'endpoint':
                    client.authority.address = ('127.0.0.1', 5001)
                with self.assertRaisesRegex(Rejected, 'anchor differs'):
                    scout.locate(client, resumed_search, expected_anchor=anchor,
                                 host_digest=('2' if changed == 'host_policy' else '1') * 64)
                self.assertEqual(client.calls, [(15, 15, 2)])

    def test_unknown_eligibility_distinguishes_empty_roots_hidden_halos_and_clipped_censuses(self):
        hidden_halo = fixture()
        hidden_halo['cells'][0] = {'position': hidden_halo['cells'][0]['position'], 'presence': 1}
        hidden_halo.update(body=[], designation=[0, 0, 0], complete=False, workers=[], tools=[])
        clipped_workers, clipped_tools, known_unavailable = fixture(), fixture(), fixture()
        clipped_workers['complete'] = clipped_tools['complete'] = False
        clipped_workers['workers'] = [
            dict(copy.deepcopy(clipped_workers['workers'][0]), id=252 + i) for i in range(32)]
        clipped_tools['tools'] = [
            dict(copy.deepcopy(clipped_tools['tools'][0]), id=62 + i) for i in range(8)]
        known_unavailable['alive'] = False
        cases = [
            ('visible empty', absent(), 0, 0),
            ('missing root', absent(presence=0), 1, 1),
            ('hidden root', absent(presence=1), 1, 1),
            ('hidden halo and unavailable body', encoded(hidden_halo), 1, 0),
            ('clipped worker census', encoded(clipped_workers), 1, 0),
            ('clipped axe census', encoded(clipped_tools), 1, 0),
            ('fully observed unavailable tree', encoded(known_unavailable), 0, 0),
        ]
        for name, raw, unknown, unobserved in cases:
            with self.subTest(case=name), TreePeer(lambda root, n: raw) as peer:
                code, result = peer.run('--x', '15', '--width', '1')
            self.assertEqual((code, result['status']), (0, 'no_eligible_tree_observed'))
            self.assertEqual(result['unknown_eligibility_roots'], unknown)
            self.assertEqual(result['unobserved_roots'], unobserved)
            self.assertEqual(result['page_eligibility_complete'], unknown == 0)
            self.assertTrue(result['entire_domain_examined'])
            self.assertFalse(result['global_tree_absence_proven'])
            self.assertFalse(result['atomic_snapshot_proven'])
            self.assertNotIn('config_fields', result)

    def test_unknown_earlier_read_is_preserved_when_a_later_candidate_is_confirmed(self):
        def captures(root, _number):
            c = fixture(root)
            if root[0] == 14:
                c['complete'] = False
            return encoded(c)
        with TreePeer(captures) as peer:
            code, result = peer.run()
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual((result['roots_examined'], result['observation_reads']), (2, 3))
        self.assertEqual((result['unknown_eligibility_roots'], result['unobserved_roots']), (1, 0))
        self.assertFalse(result['page_eligibility_complete'])
        self.assertTrue(result['selection']['independently_rechecked'])

    def test_default_handoff_scope_tracks_the_complete_selected_effect_and_keeps_explicit_scope(self):
        for extra, expected in [
                ([], [30, 14, 2, 47, 31, 2]),
                (['--scope', '0', '0', '0', '63', '63', '7'], [0, 0, 0, 63, 63, 7])]:
            with self.subTest(extra=extra), TreePeer(lambda root, n: encoded(fixture(root))) as peer:
                code, result = peer.run('--x', '32', '--y', '16', '--width', '1', *extra)
            self.assertEqual((code, result['status']), (0, 'tree_found'))
            self.assertEqual(result['selection']['effect_scope'], [30, 14, 2, 47, 31, 2])
            self.assertEqual(result['config_fields']['scope'], expected)
            self.assertEqual(result['config_fields']['read_scope'], [0, 0, 0, 63, 63, 7])
            self.assertEqual(result['search']['scope'], expected if extra else None)

    def test_full_default_page_of_maximum_halos_is_bounded_and_readiness_stays_unknown(self):
        def captures(root, _number):
            c = scout.decode_capture(large_fixture(root))
            c['complete'] = False
            return encoded(c)
        with TreePeer(captures) as peer:
            code, result = peer.run('--x', '40', '--y', '40', '--width', '8', '--height', '8',
                                    '--read-scope', '0', '0', '0', '127', '127', '7',
                                    '--timeout-ms', '60000')
        self.assertEqual((code, result['status']), (0, 'no_eligible_tree_observed'))
        self.assertEqual((result['roots_examined'], result['observation_reads']), (64, 64))
        self.assertEqual((result['unknown_eligibility_roots'], result['unobserved_roots']), (64, 0))
        self.assertTrue(result['entire_domain_examined'])
        self.assertFalse(result['page_eligibility_complete'])
        self.assertLessEqual(len(canonical(result)) + 1, scout.MAX_OUTPUT)
        self.assertEqual(len(peer.calls), 67)
        self.assertNotIn('config_fields', result)

    def test_winner_wrong_wire_types_or_changed_native_source_never_publish_selection(self):
        for changed in ({9: 1}, {6: b'7'}, {7: 53}, {12: b'\0'}, {13: b'\0'},
                        {13: 1}, {7: b'other-build'}):
            with self.subTest(changed=changed):
                with TreePeer(alter=lambda name, n, reply: reply.update(changed)
                              if name == 'ReadTreeHarvest' and n == 2 else None) as peer:
                    code, result = peer.run('--x', '15', '--width', '1')
                self.assertEqual((code, result['status']), (2, 'refused'))
                self.assertNotIn('selection', result)
                self.assertNotIn('config_fields', result)
                self.assertEqual(sum(call[0] == 'ReadTreeHarvest' for call in peer.calls), 2)

    def test_maximum_halo_and_escaped_source_text_fit_complete_child_cli_output(self):
        c = scout.decode_capture(large_fixture())
        c['folder'] = '\1' * 512
        raw = encoded(c)
        with TreePeer(lambda root, n: raw, alter=lambda name, n, reply:
                      reply.update({7: b'\2' * 128, 8: b'\3' * 128}) if name != 'bind' else None) as peer:
            code, result = peer.run('--x', '40', '--y', '40', '--width', '1',
                                    '--read-scope', '0', '0', '0', '127', '127', '7', child=True)
        self.assertEqual((code, result['status']), (0, 'tree_found'))
        self.assertEqual(result['config_fields']['world_folder'], '\1' * 512)
        self.assertEqual(result['config_fields']['df_version'], '\2' * 128)
        self.assertEqual(result['config_fields']['dfhack_version'], '\3' * 128)
        self.assertEqual(bytes.fromhex(result['selection']['native_capture_hex']), raw)
        self.assertLessEqual(len(canonical(result)) + 1, scout.MAX_OUTPUT)


if __name__ == '__main__':
    unittest.main()
