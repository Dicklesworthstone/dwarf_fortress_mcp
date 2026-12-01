#!/usr/bin/env python3
"""Find a visible Tree/1.21 root with observed woodcutter and axe offers.

Only Handshake and ReadTreeHarvest are bound. A bounded coordinate scan and an
independent exact winning read supply configuration inputs for a NEW original
Tree session; they never designate, reserve, assign or advance the game.
Bead: dfmcp-reality-wiring-proof-4bf.14.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field
import hashlib
import json
import math
import os
from pathlib import Path
import secrets
import socket
import struct
import sys

import construction_monitor_rpc as wire
from build_placement_wire import MAX_I32, MAX_TICK, MAX_U64, Rejected, canonical, integer, require, text
from read_stable_repository_file import read_stable_regular_file
from tree_harvest_capture import MAX_CAPTURE_BYTES, decode_capture

SCHEMA = 'dfmcp.tree-harvest-discovery/1'
OPT_IN = 'DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_V1_21'
TOKEN = 'DFMCP_TREE_HARVEST_TOKEN'
ENDPOINT = 'DFMCP_TREE_HARVEST_ENDPOINT'
METHODS = ('Handshake', 'ReadTreeHarvest')
MAX_REPLY = MAX_CAPTURE_BYTES + 4096
MAX_OUTPUT = 384 * 1024
PIN_FIELDS = ('world_folder', 'site_id', 'generation', 'df_version', 'dfhack_version')


@dataclass(frozen=True)
class Authority:
    address: tuple[str, int]
    token: bytes = field(repr=False)

    @classmethod
    def load(cls):
        require(all(not key.startswith('DFMCP_') or key in (OPT_IN, TOKEN, ENDPOINT)
                    for key in os.environ), 'Tree discovery requires its isolated read-only environment')
        token = os.environ.get(TOKEN, '').encode('utf-8')
        require(os.environ.get(OPT_IN) == '1' and 32 <= len(token) <= 256 and b'\0' not in token,
                'Tree observation opt-in and credential required')
        return cls(wire.endpoint(os.environ.get(ENDPOINT, '127.0.0.1:5000')), token)

    def guard(self):
        require(self == Authority.load(), 'Tree discovery environment changed')


class TreeClient(wire.Client):
    """One owned foreground connection with the existing bounded read framing."""

    def __init__(self, authority, budget):
        self.authority, self.budget = authority, budget
        self.nonce, self.methods = secrets.token_bytes(32), {}
        self.closed, self.notifications_left = False, 2 * 1024 * 1024
        self.manifest, self.retained, self.last_raw = None, None, None
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            authority.guard()
            self.socket.settimeout(budget.remaining())
            self.socket.connect(authority.address)
            self._send(b'DFHack?\n' + struct.pack('<i', 1))
            require(self._read(12) == b'DFHack!\n' + struct.pack('<i', 1), 'wrong DFHack greeting')
            for name in METHODS:
                request = wire.encode({1: name.encode('ascii'), 2: b'dfmcp.tree_harvest.v1_21.Request',
                                       3: b'dfmcp.tree_harvest.v1_21.Reply', 4: b'dfmcp_tree_harvest_v1_21'})
                reply = wire.decode(self._frame(0, request), 1, maximum_bytes=8192)
                require(set(reply) == {1}, 'invalid Tree read binding')
                method = integer(reply[1], 2, 32767)
                require(method not in self.methods.values(), 'aliased Tree read methods')
                self.methods[name] = method
            self._request(None)
        except BaseException:
            self.close()
            raise

    def _frame(self, method, payload):
        # Tree capsules can exceed the Operations pager's 64 KiB frame bound.
        # Keep that other consumer's limit unchanged and opt in only here.
        require(not self.closed and len(payload) <= 2048, 'closed or oversized Tree read request')
        self.authority.guard()
        self.budget.reserve('calls', 1)
        self._send(struct.pack('<h2xi', method, len(payload)) + payload)
        notifications, notified = 0, 0
        while True:
            kind, size = struct.unpack('<h2xi', self._read(8))
            require(kind in (-1, -3), 'native transport refused Tree read')
            require(0 <= size <= (MAX_REPLY if kind == -1 else 65536), 'oversized Tree read frame')
            if kind == -3:
                notifications += 1
                notified += size
                require(notifications <= 8 and notified <= 262144 and size <= self.notifications_left,
                        'Tree notification allowance exhausted')
                self.notifications_left -= size
            raw = self._read(size)
            if kind == -1:
                return raw

    def _request(self, root):
        fields = {1: self.authority.token, 2: self.nonce, 3: 1, 4: 21}
        expected = set(range(1, 9)) | {12, 13}
        name = 'Handshake' if root is None else 'ReadTreeHarvest'
        if root is not None:
            require(type(root) is tuple and len(root) == 3, 'three Tree root coordinates required')
            fields.update({key: integer(value, 0, 32767) for key, value in zip((6, 7, 8), root)})
            expected.add(9)
        reply = wire.decode(self._frame(self.methods[name], wire.encode(fields)), 13, maximum_bytes=MAX_REPLY)
        require(set(reply) == expected and integer(reply[1], 0, 1) == 1 and integer(reply[2], 0, 8) == 0
                and reply[3] == self.nonce and reply[4] == 1 and reply[5] == 21,
                'Tree read refused or malformed; discovery remains unestablished')
        current = {'generation': integer(reply[6], 1, MAX_U64 - 1), 'df_version': text(reply[7], 128),
                   'dfhack_version': text(reply[8], 128)}
        require(self.manifest is None or current == self.manifest, 'Tree source changed during discovery')
        retained = integer(reply[13], 0, 64)
        require(integer(reply[12], 0, 1) == 0 and retained < 64, 'Tree native registry is unresolved or full')
        require(self.retained is None or self.retained == retained, 'Tree native registry changed during discovery')
        self.manifest, self.retained = current, retained
        self.authority.guard()
        self.budget.remaining()
        return reply.get(9)

    def observe(self, root):
        raw = self._request(root)
        capture = decode_capture(raw, self.budget.work)
        require(capture['generation'] == self.manifest['generation'] and capture['root'] == list(root),
                'Tree capture substituted its root or native generation')
        self.last_raw = raw
        return capture


def cuboid(raw):
    require(type(raw) in (list, tuple) and len(raw) == 6, 'six cuboid coordinates required')
    for axis in range(3):
        integer(raw[axis], 0, 32767)
        integer(raw[axis + 3], raw[axis], 32767)
    return tuple(raw)


def contains(outer, inner):
    return all(outer[i] <= inner[i] <= inner[i + 3] <= outer[i + 3] for i in range(3))


def intersects(a, b):
    return all(a[i] <= b[i + 3] and b[i] <= a[i + 3] for i in range(3))


@dataclass(frozen=True)
class Search:
    origin: tuple
    size: tuple
    read_scope: tuple
    scope: tuple | None = None
    protected: tuple = ()
    start: int = 0
    max_roots: int = 64

    def __post_init__(self):
        require(type(self.origin) is tuple and type(self.size) is tuple
                and len(self.origin) == len(self.size) == 3, 'three root search axes required')
        cuboid(self.read_scope)
        require(self.read_scope[:3] == (0, 0, 0), 'explicit complete loaded-map registry read scope required')
        for axis, (origin, size) in enumerate(zip(self.origin, self.size)):
            integer(origin, 0, self.read_scope[axis + 3])
            integer(size, 1, min(128, self.read_scope[axis + 3] - origin + 1))
        integer(self.count, 1, 65536)
        integer(self.start, 0, self.count - 1)
        integer(self.max_roots, 1, 256)
        if self.scope is not None:
            require(contains(self.read_scope, cuboid(self.scope)), 'effect scope exceeds explicit read scope')
        require(type(self.protected) is tuple and len(self.protected) <= 32, 'too many protected cuboids')
        for box in self.protected:
            require(contains(self.read_scope, cuboid(box)), 'protected region exceeds explicit read scope')

    @property
    def count(self):
        return math.prod(self.size)

    def root(self, index):
        integer(index, 0, self.count - 1)
        row, dx = divmod(index, self.size[0])
        dz, dy = divmod(row, self.size[1])
        return (self.origin[0] + dx, self.origin[1] + dy, self.origin[2] + dz)

    def policy(self):
        return {'root_origin': self.origin, 'root_extent': self.size, 'read_scope': self.read_scope,
                'scope': self.scope, 'protected': self.protected, 'order': 'z_y_x'}


def validate_pins(pins):
    require(type(pins) is dict and set(pins) <= set(PIN_FIELDS) | {'authority_expires_tick'},
            'unknown Tree source pin')
    for key in ('world_folder', 'df_version', 'dfhack_version'):
        if key in pins:
            require(type(pins[key]) is str, 'invalid Tree source text')
            text(pins[key].encode('utf-8'), 512 if key == 'world_folder' else 128)
    for key, low, high in (('site_id', 0, MAX_I32), ('generation', 1, MAX_U64 - 1),
                           ('authority_expires_tick', 1, MAX_TICK)):
        if key in pins:
            integer(pins[key], low, high)


def load_host_policy(path):
    """Extract immutable read/effect/source restrictions, never open host custody."""
    saved = read_stable_regular_file(Path(path), 16384, 'Tree host configuration')

    def unique(fields):
        result = {}
        for key, value in fields:
            require(key not in result, 'duplicate Tree configuration field')
            result[key] = value
        return result

    value = json.loads(saved.content.decode('utf-8'), object_pairs_hook=unique,
                       parse_constant=lambda _constant: (_ for _ in ()).throw(Rejected('nonfinite Tree configuration')))
    required = {'schema', 'directory', 'endpoint', 'initialize', 'world_folder', 'site_id', 'df_version',
                'dfhack_version', 'generation', 'map_dimensions', 'root', 'read_scope', 'scope',
                'protected', 'authority_expires_tick', 'lease_ticks', 'checkpoint'}
    require(type(value) is dict and required <= value.keys()
            <= required | {'acknowledged', 'recovery_generation', 'clock'}, 'unknown or missing Tree configuration field')
    require(value['schema'] == 'dfmcp.tree-harvest-mcp-development/1' and value['initialize'] is True
            and value.get('acknowledged') is None, 'Tree discovery only selects a root for new original custody')
    address = wire.endpoint(value['endpoint'])
    dims = value['map_dimensions']
    require(type(dims) is list and len(dims) == 3, 'invalid host map dimensions')
    for dimension in dims:
        integer(dimension, 1, 32768)
    read_scope = cuboid(value['read_scope'])
    require(read_scope == (0, 0, 0, dims[0] - 1, dims[1] - 1, dims[2] - 1),
            'Tree host requires complete loaded-map registry read scope')
    require(type(value['root']) is list and len(value['root']) == 3, 'invalid configured root')
    for position, dimension in zip(value['root'], dims):
        integer(position, 0, dimension - 1)
    require(type(value['protected']) is list and len(value['protected']) <= 32, 'invalid protected regions')
    pins = {key: value[key] for key in (*PIN_FIELDS, 'authority_expires_tick')}
    validate_pins(pins)
    return saved, address, pins, read_scope, cuboid(value['scope']), tuple(cuboid(p) for p in value['protected'])


def locate(client, search, pins=None, expected_anchor=None, host_digest=None):
    """Scan a bounded page and re-read the exact first eligible root before publication."""
    require(type(search) is Search, 'closed Tree search policy required')
    search.__post_init__()
    pins = {} if pins is None else pins
    validate_pins(pins)
    require(search.start == 0 or expected_anchor is not None,
            'Tree continuation requires the previous discovery anchor')
    if expected_anchor is not None:
        require(type(expected_anchor) is str and len(expected_anchor) == 64
                and all(c in '0123456789abcdef' for c in expected_anchor), 'invalid discovery anchor')
    policy = search.policy()
    if host_digest is not None:
        policy['host_config_sha256'] = host_digest
    result = {'schema': SCHEMA, 'profile': 'tree-harvest/1.21', 'read_only': True,
              'game_mutation_dispatched': False, 'production_admitted': False,
              'search': policy, 'total_roots': search.count, 'start_index': search.start,
              'roots_examined': 0, 'observation_reads': 0, 'next_index': None, 'selection': None,
              'rejected_root_counts_by_blocker': {}, 'unobserved_roots': 0,
              'unknown_eligibility_roots': 0,
              'atomic_snapshot_proven': False, 'plant_identity_proven': False}
    source = None
    trace = hashlib.sha256(b'dfmcp.tree-discovery-observations/1\0')
    end = min(search.count, search.start + search.max_roots)

    def check(observed):
        nonlocal source
        current = {'endpoint': '%s:%d' % client.authority.address, **client.manifest,
                   'world_folder': observed['folder'], 'site_id': observed['site'],
                   'map_dimensions': observed['dimensions'], 'tick': observed['tick'],
                   'intervention_sequence': observed['sequence'], 'next_item_id': observed['next_item'],
                   'paused': observed['paused'], 'retained_records': client.retained}
        require(current['paused'], 'Tree discovery requires a paused fortress')
        require(search.read_scope == (0, 0, 0, *(d - 1 for d in current['map_dimensions'])),
                'observed map differs from explicit loaded-map read scope')
        require(all(current[key] == value for key, value in pins.items() if key != 'authority_expires_tick'),
                'Tree source differs from host pins')
        if 'authority_expires_tick' in pins:
            require(current['tick'] < pins['authority_expires_tick'], 'Tree host authority has expired')
        if source is None:
            source = current
            anchor = hashlib.sha256(canonical({'source': source, 'search': policy, 'pins': pins})).hexdigest()
            require(expected_anchor is None or expected_anchor == anchor, 'Tree source or search anchor differs')
            result.update(source=source, anchor_sha256=anchor)
        require(source == current, 'Tree source, clock or high-water counters changed during discovery')

    for index in range(search.start, end):
        client.budget.work()
        root = search.root(index)
        observed = client.observe(root)
        result['observation_reads'] += 1
        check(observed)
        trace.update(struct.pack('>I', index) + bytes.fromhex(observed['witness']))
        blockers = list(observed['blockers'])
        effect = observed['effect_scope']
        if effect is not None:
            if search.scope is not None and not contains(search.scope, effect):
                blockers.append('tree_effect_outside_host_scope')
            if any(intersects(effect, p) for p in search.protected):
                blockers.append('tree_effect_intersects_protected_region')
        result['roots_examined'] += 1
        result['unobserved_roots'] += int(observed['root_presence'] != 2)
        # A visible empty root is observed negative evidence. A mature tree's
        # incomplete body/halo or clipped actor census leaves readiness unknown.
        result['unknown_eligibility_roots'] += int(observed['root_presence'] != 2
                                                 or (observed['mature'] and not observed['complete']))
        for blocker in blockers:
            counts = result['rejected_root_counts_by_blocker']
            counts[blocker] = counts.get(blocker, 0) + 1
        if blockers:
            continue
        confirmed = client.observe(root)
        result['observation_reads'] += 1
        check(confirmed)
        require(confirmed['witness'] == observed['witness'], 'Tree candidate changed before confirmation')
        trace.update(struct.pack('>I', index) + bytes.fromhex(confirmed['witness']))
        result.update(status='tree_found', selection={
            'kind': 'fell_one_visible_tree', 'root': confirmed['root'], 'species': confirmed['species'],
            'designation': confirmed['designation'], 'body_size': confirmed['size'],
            'effect_scope': confirmed['effect_scope'], 'eligible_workers': confirmed['eligible_workers'],
            'offered_tools': confirmed['offered_tools'], 'witness': confirmed['witness'],
            'capture_bytes': confirmed['capture_bytes'], 'native_capture_hex': client.last_raw.hex(),
            'independently_rechecked': True, 'worker_assignment_proven': False,
            'tool_acquisition_proven': False, 'harvest_completion_proven': False,
        })
        result['config_fields'] = {key: source[key] for key in (*PIN_FIELDS, 'endpoint', 'map_dimensions')}
        result['config_fields'].update(root=list(root), read_scope=search.read_scope,
                                       scope=search.scope if search.scope is not None else confirmed['effect_scope'],
                                       protected=search.protected)
        break
    else:
        result.update(status='root_budget_exhausted' if end < search.count else 'no_eligible_tree_observed',
                      next_index=end if end < search.count else None)
    result['end_index_exclusive'] = search.start + result['roots_examined']
    result['page_eligibility_complete'] = result['unknown_eligibility_roots'] == 0
    result['entire_domain_examined'] = search.start == 0 and result['roots_examined'] == search.count
    result['observations_sha256'] = trace.hexdigest()
    # A negative search is readiness evidence, never global absence of trees.
    result['global_tree_absence_proven'] = False
    client.authority.guard()
    client.budget.remaining()
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('x', 'y', 'z', 'width', 'height'):
        parser.add_argument('--' + name, type=int, required=True)
    parser.add_argument('--levels', type=int, default=1)
    parser.add_argument('--max-roots', type=int, default=64)
    parser.add_argument('--start-index', type=int, default=0)
    parser.add_argument('--read-scope', type=int, nargs=6)
    parser.add_argument('--scope', type=int, nargs=6)
    parser.add_argument('--protected', type=int, nargs=6, action='append', default=[])
    parser.add_argument('--tree-config', help='read scope and source pins from a new Tree host configuration')
    for name in ('world-folder', 'df-version', 'dfhack-version'):
        parser.add_argument('--' + name)
    for name in ('site-id', 'generation'):
        parser.add_argument('--' + name, type=int)
    parser.add_argument('--expect-anchor', help='require the previous page source and policy SHA-256')
    parser.add_argument('--timeout-ms', type=int, default=10000)
    args = parser.parse_args(argv)
    try:
        pins = {key: getattr(args, key) for key in PIN_FIELDS if getattr(args, key) is not None}
        validate_pins(pins)
        budget = wire.Budget(args.timeout_ms)
        budget.network_bytes = 40 * 1024 * 1024
        saved, configured_address = None, None
        if args.tree_config is not None:
            require(not pins and args.read_scope is None and args.scope is None and not args.protected,
                    'host configuration cannot be combined with source or scope overrides')
            saved, configured_address, pins, read_scope, scope, protected = load_host_policy(args.tree_config)
        else:
            require(args.read_scope is not None, 'explicit --read-scope or --tree-config is required')
            read_scope = cuboid(args.read_scope)
            scope = None if args.scope is None else cuboid(args.scope)
            protected = tuple(cuboid(p) for p in args.protected)
        search = Search((args.x, args.y, args.z), (args.width, args.height, args.levels),
                        read_scope, scope, protected, args.start_index, args.max_roots)
        require(search.start == 0 or args.expect_anchor is not None,
                'Tree continuation requires the previous discovery anchor')
        if args.expect_anchor is not None:
            require(len(args.expect_anchor) == 64 and all(c in '0123456789abcdef' for c in args.expect_anchor),
                    'invalid discovery anchor')
        authority = Authority.load()
        require(configured_address is None or authority.address == configured_address, 'Tree host endpoint differs')
        with TreeClient(authority, budget) as client:
            result = locate(client, search, pins, args.expect_anchor, None if saved is None else saved.sha256)
        if saved is not None:
            current = read_stable_regular_file(saved.path, 16384, 'Tree host configuration')
            require(current.content == saved.content, 'Tree host policy changed during discovery')
        authority.guard()
        budget.remaining()
        output = canonical(result)
        require(len(output) + 1 <= MAX_OUTPUT, 'complete Tree discovery output exceeds allowance')
        budget.remaining()
        print(output.decode('ascii'))
        return 0
    except (ValueError, OSError, struct.error, TypeError, RecursionError) as error:
        # Never echo a raw peer payload, input config, credential, or host path.
        detail = str(error) if isinstance(error, Rejected) else 'Tree evidence, host policy or connection unavailable'
        print(canonical({'schema': SCHEMA, 'status': 'refused', 'read_only': True,
                         'game_mutation_dispatched': False, 'error': detail}).decode('ascii'))
        return 2


if __name__ == '__main__':
    sys.exit(main())
