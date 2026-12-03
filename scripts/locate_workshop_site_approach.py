#!/usr/bin/env python3
"""Find a native Carpenter Workshop site with an observed material approach.

Map/1.5 brackets the same-source Workshop/1.20 search and exact winner reread.
This added model performs no construction, reservation or game advancement.
Owner: dfmcp-reality-wiring-proof-4bf.14.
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
import locate_workshop_site as site
from build_placement_wire import MAX_I32, MAX_U64, Rejected, canonical, integer, require, text
from locate_tree_harvest_approach import MapReadClient, _capture
from workshop_log_inventory import acquire_logs
from workshop_site_approach import Approach, MAX_TILES

SCHEMA = 'dfmcp.workshop-site-approach-discovery/1'
OPT_IN = 'DFMCP_ALLOW_UNADMITTED_WORKSHOP_APPROACH'
ENDPOINT = 'DFMCP_WORKSHOP_APPROACH_ENDPOINT'
MAP_TOKEN = 'DFMCP_MAP_TOKEN'
ACQUISITION_POLICY = 'equal-paused-map-endpoints-around-workshop-search/1'
MAX_CALLS = 544
MAX_WIRE_BYTES = 48 * 1024 * 1024
MAX_WORK = 20_000_000
MAX_OUTPUT = 512 * 1024
PIN_FIELDS = ('world_folder', 'site_id', 'generation', 'df_version', 'dfhack_version')


@dataclass(frozen=True)
class Authority:
    """An explicit composite read-only environment, checked by every leaf client."""
    address: tuple[str, int]
    map_token: bytes = field(repr=False)
    token: bytes = field(repr=False)
    operations_token: bytes | None = field(default=None, repr=False)

    @classmethod
    def load(cls, discover_logs=False):
        require(type(discover_logs) is bool, 'explicit inventory-read selection required')
        allowed = {OPT_IN, ENDPOINT, MAP_TOKEN, site.TOKEN}
        if discover_logs:
            allowed.add(wire.OPERATIONS_TOKEN)
        require(all(not key.startswith('DFMCP_') or key in allowed for key in os.environ),
                'Workshop approach requires its isolated read-only environment')
        require(os.environ.get(OPT_IN) == '1', 'Workshop approach development opt-in required')
        keys = (MAP_TOKEN, site.TOKEN, wire.OPERATIONS_TOKEN) if discover_logs else (MAP_TOKEN, site.TOKEN)
        tokens = tuple(os.environ.get(key, '').encode('utf-8') for key in keys)
        require(all(32 <= len(value) <= 256 and b'\0' not in value for value in tokens),
                'bounded Map, Workshop and requested Operations credentials required')
        return cls(wire.endpoint(os.environ.get(ENDPOINT, '127.0.0.1:5000')), *tokens)

    def guard(self):
        require(self == Authority.load(self.operations_token is not None),
                'Workshop approach authority changed')


class Budget(wire.Budget):
    """One shrinking allowance spans Map, optional inventory and all candidate routes."""
    def __init__(self, timeout_ms, authority):
        require(type(authority) is Authority, 'closed Workshop approach authority required')
        self.authority = authority
        super().__init__(timeout_ms)
        self.calls, self.network_bytes, self.work_steps = MAX_CALLS, MAX_WIRE_BYTES, MAX_WORK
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


def validate_pins(pins):
    require(type(pins) is dict and set(pins) <= set(PIN_FIELDS), 'unknown Workshop source pin')
    for name, value in pins.items():
        if name == 'site_id':
            integer(value, 0, MAX_I32)
        elif name == 'generation':
            integer(value, 1, MAX_U64 - 1)
        else:
            require(type(value) is str, 'bounded source pin text required')
            text(value.encode('utf-8'), 512 if name == 'world_folder' else 128)


def validate_domain(search, region):
    require(type(search) is site.Search and type(region) is native.Region,
            'closed Workshop search and Map region required')
    search.__post_init__()
    region.__post_init__()
    require(region.volume <= MAX_TILES, 'Workshop approach map exceeds 4096 tiles')
    lower = (search.origin[0] - 1, search.origin[1] - 1, search.origin[2])
    upper = tuple(search.origin[i] + search.size[i] - 1 + int(i < 2) for i in range(3))
    require(all(region.origin[i] <= lower[i] <= upper[i] < region.origin[i] + region.size[i]
                for i in range(3)), 'complete Workshop footprint domain must fit route observation')


def _empty_inventory(search, inventory):
    return {'schema': 'dfmcp.workshop-site-discovery/1', 'profile': 'workshop/1.20',
            'status': 'no_candidate_logs_observed', 'inventory': inventory.summary,
            'total_pairs': 0, 'pairs_examined': 0, 'observation_reads': 0,
            'selection': None, 'next_index': None, 'start_index': 0, 'end_index_exclusive': 0,
            'entire_domain_examined': True, 'read_only': True, 'game_mutation_dispatched': False,
            'page_eligibility_complete': False, 'complete_negative': False,
            'native_readiness_examined': False, 'atomic_snapshot_proven': False,
            'global_workshop_absence_proven': False,
            'search': {'center_origin': search.origin, 'center_extent': search.size,
                       'scope': search.scope, 'protected': search.protected}}


def run(search, region, authority, budget, *, pins=None, expected_anchor=None,
        max_steps=MAX_TILES - 1, inventory_start=None, map_factory=MapReadClient,
        workshop_factory=site.SiteClient, inventory_factory=acquire_logs):
    """Publish only after exact final Map custody and independent winner confirmation."""
    require(type(authority) is Authority and type(budget) is Budget
            and budget.authority == authority, 'closed joined authority and budget required')
    validate_domain(search, region)
    integer(max_steps, 0, MAX_TILES - 1)
    require((authority.operations_token is not None) == (inventory_start is not None),
            'inventory mode must match explicit Operations read authority')
    requested_start = search.start if inventory_start is None else integer(
        inventory_start, 0, search.count * 65536 - 1)
    site.validate_continuation(requested_start, expected_anchor)
    pins = {} if pins is None else pins
    validate_pins(pins)
    budget.remaining()
    before = _capture(map_factory, authority, region, budget)
    common = {'world_folder': before.folder, 'site_id': before.site,
              'df_version': before.manifest.df_version, 'dfhack_version': before.manifest.dfhack_version}
    require(all(common[key] == value for key, value in pins.items() if key in common),
            'Map source differs from Workshop host pins')
    approach = Approach(before, search.scope, search.protected, max_steps=max_steps,
                        guard=budget.remaining, charge=budget.work)
    inventory = None
    if inventory_start is not None:
        inventory = inventory_factory(authority, budget, search.scope, search.protected)
        inventory.check_source({'folder': before.folder, 'site': before.site, 'tick': before.tick,
                                'df_version': before.manifest.df_version,
                                'dfhack_version': before.manifest.dfhack_version})
        if inventory.ids:
            search = replace(search, items=inventory.ids, start=requested_start)
        else:
            require(expected_anchor is None and 'generation' not in pins and requested_start == 0,
                    'empty inventory cannot verify a Workshop generation or continuation')
    if inventory is not None and not inventory.ids:
        discovery = _empty_inventory(search, inventory)
    else:
        with workshop_factory(authority, budget) as client:
            discovery = site.locate(client, search, pins, expected_anchor, inventory, approach=approach)
        require(client.closed, 'Workshop acquisition must close before the final Map read')
    after = _capture(map_factory, authority, region, budget)
    require(before.manifest == after.manifest and before.raw == after.raw,
            'Map endpoints changed around Workshop discovery')
    budget.remaining()
    path = None if discovery['selection'] is None else approach.selected(discovery['selection'])
    source = {**approach.source(), 'acquisition_policy': ACQUISITION_POLICY,
              'endpoint': '%s:%d' % authority.address, 'map_reads': 2,
              'workshop_reads': discovery['observation_reads'],
              'operations_capture_acquired': inventory is not None}
    anchor = discovery.get('anchor_sha256')
    if anchor is None:
        anchor = hashlib.sha256(b'dfmcp-empty-workshop-approach/1\0' + canonical({
            'approach_source': source, 'discovery': discovery})).hexdigest()
    status = (discovery['status'] if discovery['status'] in
              ('site_found', 'pair_budget_exhausted', 'no_candidate_logs_observed')
              else 'no_site_with_observed_material_approach')
    result = {'schema': SCHEMA, 'status': status, 'read_only': True,
              'game_mutation_dispatched': False, 'production_admitted': False,
              'anchor_sha256': anchor, 'next_index': discovery['next_index'],
              'approach': path, 'approach_source': source, 'discovery': discovery,
              'native_workshop_evidence_complete': discovery['page_eligibility_complete'],
              'native_hauling_pathfinding_proven': False, 'global_unreachability_proven': False,
              'global_workshop_absence_proven': False, 'atomic_snapshot_proven': False,
              'construction_completion_proven': False, 'budget': budget.usage()}
    encode_result(result, budget)
    return result


def encode_result(result, budget):
    budget.remaining()
    output = canonical(result)
    require(len(output) + 1 <= MAX_OUTPUT, 'complete Workshop approach output exceeds allowance')
    budget.remaining()
    return output


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('x', 'y', 'z', 'width', 'height'):
        parser.add_argument('--' + name, type=int, required=True)
    parser.add_argument('--levels', type=int, default=1)
    material = parser.add_mutually_exclusive_group(required=True)
    material.add_argument('--item-id', type=int, action='append')
    material.add_argument('--discover-logs', action='store_true')
    parser.add_argument('--approach-origin', type=int, nargs=3, required=True)
    parser.add_argument('--approach-extent', type=int, nargs=3, required=True)
    parser.add_argument('--max-route-steps', type=int, default=MAX_TILES - 1)
    parser.add_argument('--max-pairs', type=int, default=64)
    parser.add_argument('--start-index', type=int, default=0)
    parser.add_argument('--expect-anchor')
    parser.add_argument('--scope', type=int, nargs=6)
    parser.add_argument('--protected', type=int, nargs=6, action='append', default=[])
    for name in ('world-folder', 'df-version', 'dfhack-version'):
        parser.add_argument('--' + name)
    for name in ('site-id', 'generation'):
        parser.add_argument('--' + name, type=int)
    parser.add_argument('--timeout-ms', type=int, default=10000)
    args = parser.parse_args(argv)
    try:
        search = site.Search((args.x, args.y, args.z), (args.width, args.height, args.levels),
                             tuple(args.item_id) if args.item_id else (0,),
                             args.start_index if args.item_id else 0, args.max_pairs,
                             None if args.scope is None else tuple(args.scope),
                             tuple(map(tuple, args.protected)))
        region = native.Region(tuple(args.approach_origin), tuple(args.approach_extent))
        validate_domain(search, region)
        site.validate_continuation(args.start_index, args.expect_anchor)
        integer(args.max_route_steps, 0, MAX_TILES - 1)
        if args.discover_logs:
            integer(args.start_index, 0, search.count * 65536 - 1)
        else:
            require(len(search.items) <= 256, 'supply at most 256 explicit log IDs')
        pins = {key: getattr(args, key) for key in PIN_FIELDS if getattr(args, key) is not None}
        validate_pins(pins)
        authority = Authority.load(args.discover_logs)
        budget = Budget(args.timeout_ms, authority)
        result = run(search, region, authority, budget, pins=pins, expected_anchor=args.expect_anchor,
                     max_steps=args.max_route_steps,
                     inventory_start=args.start_index if args.discover_logs else None)
        print(encode_result(result, budget).decode('ascii'))
        return 0
    except (ValueError, OSError, KeyError, struct.error, TypeError, RecursionError) as error:
        detail = str(error) if isinstance(error, Rejected) else 'Map, Workshop or inventory evidence unavailable'
        print(canonical({'schema': SCHEMA, 'status': 'refused', 'read_only': True,
                         'game_mutation_dispatched': False, 'error': detail}).decode('ascii'))
        return 2


if __name__ == '__main__':
    sys.exit(main())
