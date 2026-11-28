"""Semantic locator reads within its pinned host scope and filters whole-block writes."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import dig_designation_client as dig
import dig_target_locator as locator
from dig_locator_scope import LocatorScope
from test_dig_target_locator import FakeGame, MANIFEST, Peer, REGION, TOKEN, Terrain, rectangle, walls_in
from test_dig_designation_client import VECTORS


def settings(address='127.0.0.1:5000', observation=None):
    source = observation or {'folder': 'region-test', 'site': 1, 'dimensions': [128, 128, 32]}
    return {'schema': 'dfmcp.semantic-dig-development/1', 'directory': '/tmp/never-opened',
            'endpoint': address, 'initialize': True, 'scope': [0, 0, 0, 31, 31, 4],
            'sources': {'kind': 'operator-development-source-acceptance/1', 'world_folder': source['folder'],
                        'site_id': source['site'], 'map_dimensions': source['dimensions'],
                        'df_version': MANIFEST['df_version'], 'dfhack_version': MANIFEST['dfhack_version'],
                        'spatial_generation': 44, 'dig_generation': MANIFEST['generation']}}


def search(terrain, config, domain, **params):
    terrain.address = config['endpoint']
    terrain.manifest = dict(MANIFEST)
    return locator.search(terrain, domain, scope=LocatorScope.decode(dig.canonical(config)), **params)


class ScopeTests(unittest.TestCase):
    def test_protected_block_and_seam_skipped_then_next_candidate_selected(self):
        area = rectangle(13, 10, 2, 8, 2)
        game = Terrain(walls_in(area))
        config = settings()
        config['protected'] = [[0, 0, 2, 0, 0, 2]]  # Remote corner of the first scheduling block.
        result = search(game, config, area)
        self.assertEqual(result['mcp_target'], [16, 10, 2, 2, 2])
        self.assertEqual(game.calls, [area, rectangle(16, 10, 2, 2, 2)])
        self.assertEqual(result['rejected_origin_counts_by_blocker']['protected_scheduling_blocks'], 3)
        self.assertNotIn('expected_observation', result)
        self.assertNotIn('confirm_plan', result)
        self.assertFalse(result['spatial_observation_acquired'])
        self.assertEqual(result['native_dig_witness'], game.observe(result['target'])['observation']['witness'])

    def test_whole_block_scope_and_z_are_independent_of_tile_halo(self):
        target = rectangle(15, 12, 2, 2, 1)
        config = settings()
        config['scope'][3] = 18  # Observation halo fits, second write block does not.
        result = search(Terrain(walls_in(target)), config, target, target_height=1)
        self.assertEqual(result['status'], 'no_eligible_target_observed')
        self.assertEqual(result['rejected_origin_counts_by_blocker'], {'scheduling_blocks_outside_scope': 1})
        config['scope'][3] = 31
        config['protected'] = [[0, 0, 3, 31, 31, 3]]
        self.assertEqual(search(Terrain(walls_in(target)), config, target, target_height=1)['status'], 'target_found')

    def test_budget_only_reports_local_coverage_and_full_search_finishes(self):
        area = rectangle(2, 3, 2, 20, 2)
        config = settings()
        config['protected'] = [[0, 0, 2, 31, 31, 2]]
        walls = {(x, y, 2) for x in range(2, 22) for y in (3, 4)}
        first = search(Terrain(walls), config, area, max_windows=1)
        self.assertEqual(first['status'], 'window_budget_exhausted')
        self.assertEqual(first['next_window'], 1)
        self.assertFalse(first['entire_domain_examined'])
        full = search(Terrain(walls), config, area)
        self.assertEqual(full['status'], 'no_eligible_target_observed')
        self.assertTrue(full['entire_domain_examined'])
        self.assertIsNone(full['mcp_target'])

    def test_wide_window_and_upper_level_halos_checked_before_any_read(self):
        game, config = Terrain(), settings()
        for area, levels in ((rectangle(4, 4, 2, 28, 2), 1), (rectangle(4, 4, 2, 2, 2), 3)):
            with self.subTest(area=area, levels=levels), self.assertRaises(dig.Rejected):
                search(game, config, area, levels=levels, max_windows=1)
            self.assertEqual(game.calls, [])

    def test_pin_mismatch_stops_before_read_or_after_first_capture(self):
        area = rectangle(4, 4, 2, 2, 2)
        for field, value in [('dig_generation', 99), ('df_version', 'wrong'),
                             ('dfhack_version', 'other'), ('world_folder', 'wrong'),
                             ('site_id', 3), ('map_dimensions', [129, 128, 32])]:
            with self.subTest(field=field):
                game, config = Terrain(walls_in(area)), settings()
                config['sources'][field] = value
                with self.assertRaises(dig.Rejected):
                    search(game, config, area)
                self.assertEqual(len(game.calls), int(field in ('world_folder', 'site_id', 'map_dimensions')))

    def test_host_initialization_and_reopening_project_the_same_geometric_limits(self):
        config = settings()
        projection = {k: config[k] for k in ('schema', 'scope', 'endpoint', 'sources')}
        journal = '1' * 64
        clock_journal = '2' * 64
        reopening = dict(config, initialize=False, journal_id=journal, checkpoint='required',
                         clock={'generation': 12, 'journal_id': clock_journal},
                         recovery={'journal_id': journal, 'plan_digest': '3'*64, 'object_digest': '4'*64,
                                   'anchor': {'fortress_id': '225936378934057323', 'epoch': 1, 'sequence': 2, 'tick': 3,
                                              'state_hash': '5'*64}, 'clock_journal_id': clock_journal})
        for document in (projection, config, dict(config, clock={'generation': 12}),
                         dict(config, clock=None, journal_id=None, recovery=None),
                         dict(config, clock={'generation': 12, 'journal_id': None}), reopening):
            with self.subTest(keys=sorted(document)):
                scope = LocatorScope.decode(dig.canonical(document))
                self.assertEqual(scope.sources, projection['sources'])
                self.assertEqual(scope.bounds, tuple(projection['scope']))
                self.assertEqual(scope.blocker(rectangle(4, 4, 2, 2, 2)), None)

    def test_public_cli_source_and_precontact_refusals(self):
        game = FakeGame()
        reference = dig.observation(VECTORS['observation'], REGION)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory, 'config.json')
            env = {k: v for k, v in os.environ.items() if not k.startswith('DFMCP_')}
            env.update(DFMCP_ALLOW_UNADMITTED_DIG_V1_16='1', DFMCP_DIG_ENDPOINT='127.0.0.1:5000',
                       DFMCP_DIG_TOKEN=TOKEN.decode())
            command = ['locate', '--semantic-config', str(path)]
            for key, value in REGION.items():
                command.extend(['--'+key, str(value)])
            good = settings(env['DFMCP_DIG_ENDPOINT'], reference)
            with patch.dict(os.environ, env, clear=True), patch.object(dig, 'Client') as client:
                for bad in (dict(good, endpoint='127.0.0.1:1'), dict(good, scope=[15, 15, 2, 31, 31, 2]),
                            dict(good, protected=None), dict(good, unexpected=True)):
                    path.write_bytes(dig.canonical(bad))
                    with redirect_stdout(StringIO()):
                        self.assertEqual(dig.main(command), 2)
                    client.assert_not_called()
            output = StringIO()
            with Peer(game) as peer:
                env['DFMCP_DIG_ENDPOINT'] = peer.address
                path.write_bytes(dig.canonical(settings(peer.address, reference)))
                with patch.dict(os.environ, env, clear=True), redirect_stdout(output):
                    self.assertEqual(dig.main(command), 0, output.getvalue())
            result = json.loads(output.getvalue())
            self.assertEqual(result['mcp_target'], list(dig.region(REGION)))
            self.assertEqual(result['source']['folder'], reference['folder'])
            self.assertEqual(game.calls, ['Handshake', 'ReadDesignation', 'ReadDesignation'])
            self.assertNotIn(TOKEN.decode(), output.getvalue())
