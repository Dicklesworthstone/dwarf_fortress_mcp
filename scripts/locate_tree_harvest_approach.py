#!/usr/bin/env python3
"""Find a Tree/1.21 harvest candidate connected to an explicit staging tile.

Map/1.5 reads bracket native Tree discovery on one authorized endpoint. The
cardinal floor/stair path is an additional staging model, not worker pathfinding,
a haul guarantee, effect authorization, or an atomic combined snapshot.
Bead: dfmcp-reality-wiring-proof-4bf.14.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field, replace
import hashlib
import os
import struct
import sys

import construction_monitor_rpc as wire
import excavation_observer as native
import locate_tree_harvest as tree
from build_placement_wire import Rejected, canonical, integer, require
from read_stable_repository_file import read_stable_regular_file
from tree_harvest_approach import Approach, MAX_TILES

SCHEMA = 'dfmcp.tree-harvest-approach-discovery/1'
OPT_IN = 'DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_APPROACH'
ENDPOINT = 'DFMCP_TREE_HARVEST_APPROACH_ENDPOINT'
MAP_TOKEN = 'DFMCP_MAP_TOKEN'
ENVIRONMENT = frozenset((OPT_IN, ENDPOINT, MAP_TOKEN, tree.TOKEN))
ACQUISITION_POLICY = 'equal-paused-map-endpoints-around-tree-search/1'
MAX_ROOTS = 256
MAX_CALLS = 272
MAX_WIRE_BYTES = 48 * 1024 * 1024
MAX_WORK = 20_000_000
MAX_OUTPUT = 512 * 1024


@dataclass(frozen=True)
class Authority:
    """An explicit joined read-only environment; never hide variables from leaves."""
    address: tuple[str, int]
    map_token: bytes = field(repr=False)
    token: bytes = field(repr=False)

    @classmethod
    def load(cls):
        require(all(not key.startswith('DFMCP_') or key in ENVIRONMENT for key in os.environ),
                'Tree approach discovery requires its isolated read-only environment')
        require(os.environ.get(OPT_IN) == '1', 'Tree approach development opt-in required')
        tokens = tuple(os.environ.get(key, '').encode('utf-8') for key in (MAP_TOKEN, tree.TOKEN))
        require(all(32 <= len(value) <= 256 and b'\0' not in value for value in tokens),
                'bounded Map and Tree read credentials required')
        return cls(wire.endpoint(os.environ.get(ENDPOINT, '127.0.0.1:5000')), *tokens)

    def guard(self):
        require(self == Authority.load(), 'Tree approach authority changed')


class Budget(wire.Budget):
    """One shrinking pool covers both profiles, all handshakes and final brackets."""
    def __init__(self, timeout_ms, authority):
        require(type(authority) is Authority, 'closed Tree approach authority required')
        self.authority = authority
        super().__init__(timeout_ms)
        self.calls, self.network_bytes, self.work_steps = MAX_CALLS, MAX_WIRE_BYTES, MAX_WORK
        self.disk_bytes = 32768
        self.remaining()

    def remaining(self):
        self.authority.guard()
        return super().remaining()

    def usage(self):
        self.remaining()
        return {'calls': MAX_CALLS - self.calls, 'maximum_calls': MAX_CALLS,
                'wire_bytes': MAX_WIRE_BYTES - self.network_bytes,
                'maximum_wire_bytes': MAX_WIRE_BYTES,
                'work_units': MAX_WORK - self.work_steps, 'maximum_work_units': MAX_WORK}


class MapReadClient(native.MapClient):
    def __init__(self, authority, region, budget):
        self.budget = budget
        super().__init__('%s:%d' % authority.address, authority.map_token, region, 60000)

    def remaining(self):
        return min(self.budget.remaining(), super().remaining())

    def charge(self, size):
        self.budget.reserve('network_bytes', size)
        super().charge(size)

    def frame(self, method, request):
        self.budget.reserve('calls', 1)
        return super().frame(method, request)


class FilteredClient:
    """Keep native captures immutable; append only a separate model blocker."""
    def __init__(self, client, approach):
        self.client, self.approach = client, approach
        self.examined = set()
        self.native_ready = 0
        self.blocked = {}

    def __getattr__(self, name):
        return getattr(self.client, name)

    def observe(self, root):
        observed = self.client.observe(root)
        self.approach.verify(observed, self.client.manifest)
        blocker = None if observed['blockers'] else self.approach.blocker(observed['designation'])
        if root not in self.examined:
            self.examined.add(root)
            self.native_ready += int(not observed['blockers'])
            if blocker is not None:
                self.blocked[blocker] = self.blocked.get(blocker, 0) + 1
        if blocker is None:
            return observed
        # No native bytes, native witness or native worker/tool facts are changed.
        return {**observed, 'blockers': [*observed['blockers'], blocker], 'eligible': False}


def validate_domain(search, region, staging):
    require(type(search) is tree.Search and type(region) is native.Region,
            'closed Tree search and Map region required')
    search.__post_init__()
    region.__post_init__()
    require(search.start == 0 and 1 <= search.count <= MAX_ROOTS,
            'Tree approach requires one complete root domain of at most 256 roots')
    require(region.volume <= MAX_TILES, 'Tree approach map exceeds 4096 tiles')
    bounds = (*region.origin, *(a + b - 1 for a, b in zip(region.origin, region.size)))
    roots = (*search.origin, *(a + b - 1 for a, b in zip(search.origin, search.size)))
    require(tree.contains(search.read_scope, bounds) and tree.contains(bounds, roots),
            'root domain and route region must fit the explicit loaded-map read scope')
    require(type(staging) is tuple and len(staging) == 3, 'three staging coordinates required')
    for axis in range(3):
        integer(staging[axis], bounds[axis], bounds[axis + 3])


def _capture(factory, authority, region, budget):
    budget.remaining()
    with factory(authority, region, budget) as client:
        capture = client.observe()
    require(client.closed, 'Map acquisition must close before the next stage')
    require(type(capture) is native.Capture and type(capture.raw) is bytes
            and len(capture.raw) <= 575 + 20 * region.volume, 'bounded exact Map capture required')
    require(type(capture.manifest) is native.Manifest and type(capture.region) is native.Region,
            'exact Map manifest and region required')
    capture.manifest.__post_init__()
    capture.region.__post_init__()
    require(capture.region == region, 'Map capture substituted its requested region')
    for _ in range(region.volume):
        budget.work()
    require(native.decode_capture(capture.raw, capture.manifest, region) == capture,
            'Map capture substituted its source or selection')
    budget.remaining()
    return capture


def run(search, region, staging, authority, budget, *, pins=None, saved=None,
        map_factory=MapReadClient, tree_factory=tree.TreeClient):
    """Publish only after a closed Tree search and the second exact Map capture."""
    require(type(authority) is Authority and type(budget) is Budget
            and budget.authority == authority, 'closed joined authority and budget required')
    validate_domain(search, region, staging)
    pins = {} if pins is None else pins
    tree.validate_pins(pins)
    # A page's Tree-only anchor cannot bind a changed staging/Map policy. This
    # owner scans one bounded domain; larger searches are separate explicit runs.
    search = replace(search, max_roots=search.count)
    authority.guard()
    before = _capture(map_factory, authority, region, budget)
    require(search.read_scope == (0, 0, 0, *(d - 1 for d in before.dimensions)),
            'Map dimensions differ from explicit loaded-map read scope')
    common = {'world_folder': before.folder, 'site_id': before.site,
              'df_version': before.manifest.df_version, 'dfhack_version': before.manifest.dfhack_version}
    require(all(common[key] == value for key, value in pins.items() if key in common),
            'Map source differs from Tree host pins')
    if 'authority_expires_tick' in pins:
        require(before.tick < pins['authority_expires_tick'], 'Tree host authority has expired')
    approach = Approach(before, staging, search.protected, guard=budget.remaining, charge=budget.work)
    with tree_factory(authority, budget) as client:
        filtered = FilteredClient(client, approach)
        discovery = tree.locate(filtered, search, pins,
                                host_digest=None if saved is None else saved.sha256)
    require(client.closed, 'Tree acquisition must close before the final Map read')
    after = _capture(map_factory, authority, region, budget)
    require(before.manifest == after.manifest and before.raw == after.raw,
            'Map endpoints changed around Tree discovery')
    budget.remaining()
    path = None if discovery['selection'] is None else approach.selected(discovery['selection'])
    # These counters describe Tree evidence only. Unsupported/unknown Map cells
    # can prevent a modeled route without proving anything about game reachability.
    source = {**approach.source(), 'acquisition_policy': ACQUISITION_POLICY,
              'endpoint': '%s:%d' % authority.address, 'map_reads': 2,
              'tree_reads': discovery['observation_reads']}
    anchor = hashlib.sha256(b'dfmcp-tree-approach-discovery/1\0' + canonical({
        'tree_anchor_sha256': discovery['anchor_sha256'], 'approach_source': source})).hexdigest()
    result = {'schema': SCHEMA,
              'status': 'tree_found' if path is not None else 'no_tree_with_observed_staging_approach',
              'read_only': True, 'game_mutation_dispatched': False, 'production_admitted': False,
              'approach_from': list(staging), 'approach': path, 'approach_source': source,
              'approach_anchor_sha256': anchor, 'discovery': discovery,
              'native_tree_evidence_complete': discovery['page_eligibility_complete'],
              'native_tree_unknown_eligibility_roots': discovery['unknown_eligibility_roots'],
              'native_ready_roots_examined': filtered.native_ready,
              'staging_model_rejected_root_counts': filtered.blocked,
              'native_staging_pathfinding_proven': False, 'global_unreachability_proven': False,
              'global_tree_absence_proven': False, 'atomic_snapshot_proven': False,
              'harvest_completion_proven': False, 'budget': budget.usage()}
    require(len(canonical(result)) + 1 <= MAX_OUTPUT, 'complete Tree approach output exceeds allowance')
    if saved is not None:
        budget.reserve('disk_bytes', 16384)
        current = read_stable_regular_file(saved.path, 16384, 'Tree host configuration')
        require(current.content == saved.content, 'Tree host policy changed during discovery')
    budget.remaining()
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('x', 'y', 'z', 'width', 'height'):
        parser.add_argument('--' + name, type=int, required=True)
    parser.add_argument('--levels', type=int, default=1)
    parser.add_argument('--approach-origin', type=int, nargs=3, required=True)
    parser.add_argument('--approach-extent', type=int, nargs=3, required=True)
    parser.add_argument('--approach-from', type=int, nargs=3, required=True)
    parser.add_argument('--read-scope', type=int, nargs=6)
    parser.add_argument('--scope', type=int, nargs=6)
    parser.add_argument('--protected', type=int, nargs=6, action='append', default=[])
    parser.add_argument('--tree-config')
    for name in ('world-folder', 'df-version', 'dfhack-version'):
        parser.add_argument('--' + name)
    for name in ('site-id', 'generation'):
        parser.add_argument('--' + name, type=int)
    parser.add_argument('--timeout-ms', type=int, default=10000)
    args = parser.parse_args(argv)
    try:
        authority = Authority.load()
        budget = Budget(args.timeout_ms, authority)
        pins = {key: getattr(args, key) for key in tree.PIN_FIELDS if getattr(args, key) is not None}
        tree.validate_pins(pins)
        saved, configured_address = None, None
        if args.tree_config is not None:
            require(not pins and args.read_scope is None and args.scope is None and not args.protected,
                    'host configuration cannot be combined with source or scope overrides')
            budget.reserve('disk_bytes', 16384)
            saved, configured_address, pins, read_scope, scope, protected = tree.load_host_policy(args.tree_config)
        else:
            require(args.read_scope is not None, 'explicit --read-scope or --tree-config is required')
            read_scope = tree.cuboid(args.read_scope)
            scope = None if args.scope is None else tree.cuboid(args.scope)
            protected = tuple(tree.cuboid(p) for p in args.protected)
        require(configured_address is None or authority.address == configured_address,
                'Tree host endpoint differs')
        search = tree.Search((args.x, args.y, args.z), (args.width, args.height, args.levels),
                             read_scope, scope, protected)
        region = native.Region(tuple(args.approach_origin), tuple(args.approach_extent))
        result = run(search, region, tuple(args.approach_from), authority, budget, pins=pins, saved=saved)
        output = canonical(result)
        require(len(output) + 1 <= MAX_OUTPUT, 'complete Tree approach output exceeds allowance')
        budget.remaining()
        print(output.decode('ascii'))
        return 0
    except (ValueError, OSError, KeyError, struct.error, TypeError, RecursionError) as error:
        detail = str(error) if isinstance(error, Rejected) else 'Map or Tree evidence, policy or connection unavailable'
        print(canonical({'schema': SCHEMA, 'status': 'refused', 'read_only': True,
                         'game_mutation_dispatched': False, 'error': detail}).decode('ascii'))
        return 2


if __name__ == '__main__':
    sys.exit(main())

