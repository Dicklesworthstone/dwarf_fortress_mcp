#!/usr/bin/env python3
"""Find a native mining target with an observed route from an empty staging tile.

Read-only Map/1.5 endpoints bracket bounded Dig/1.16 discovery. Equal paused
endpoints are evidence of that bracket, not an atomic snapshot or a dwarf path.
Bead: dfmcp-reality-wiring-proof-4bf.5.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, field
import hashlib
import os
from pathlib import Path
import sys
import time

import dig_designation_client as dig
from dig_locator_scope import LocatorScope, read_config
from dig_target_approach import Approach, MAX_TILES
import dig_target_locator as locator
import excavation_observer as native

SCHEMA = 'dfmcp.mining-approach-locator/1'
OPT_IN = 'DFMCP_ALLOW_UNADMITTED_MINE_APPROACH'
ENDPOINT = 'DFMCP_MINE_APPROACH_ENDPOINT'
ENVIRONMENT = frozenset((OPT_IN, ENDPOINT, 'DFMCP_MAP_TOKEN', 'DFMCP_DIG_TOKEN'))
ACQUISITION_POLICY = 'equal-paused-map-endpoints-around-dig-search/1'
MAX_WIRE_BYTES = 96 * 1024 * 1024


@dataclass(frozen=True)
class Authority:
    address: str
    map_token: bytes = field(repr=False)
    dig_token: bytes = field(repr=False)

    @classmethod
    def load(cls):
        dig.require(all(not key.startswith('DFMCP_') or key in ENVIRONMENT for key in os.environ),
                    'mining approach discovery requires its isolated read-only environment')
        dig.require(os.environ.get(OPT_IN) == '1', 'mining approach development opt-in required')
        address = os.environ.get(ENDPOINT, '127.0.0.1:5000')
        dig.endpoint(address)
        tokens = tuple(os.environ.get(key, '').encode('utf-8')
                       for key in ('DFMCP_MAP_TOKEN', 'DFMCP_DIG_TOKEN'))
        dig.require(all(32 <= len(token) <= 256 for token in tokens), 'invalid read credential bound')
        return cls(address, *tokens)

    def guard(self):
        dig.require(Authority.load() == self, 'mining approach authority changed')


class Budget:
    """One absolute deadline and byte ceiling include every profile connection."""
    def __init__(self, timeout_ms, guard):
        self.deadline = time.monotonic() + dig.integer(timeout_ms, 1, 60000) / 1000
        self.guard = guard
        self.wire_bytes = 0
        self.remaining()

    def remaining(self):
        self.guard()
        left = self.deadline - time.monotonic()
        dig.require(left > 0, 'mining approach request deadline exhausted')
        return left

    def charge(self, size):
        self.remaining()
        dig.integer(size, 0, MAX_WIRE_BYTES - self.wire_bytes)
        self.wire_bytes += size


class MapReadClient(native.MapClient):
    def __init__(self, authority, region, budget):
        self.budget = budget
        super().__init__(authority.address, authority.map_token, region, 60000)

    def remaining(self):
        return min(self.budget.remaining(), super().remaining())

    def charge(self, size):
        self.budget.charge(size)
        super().charge(size)


class DigReadClient(dig.Client):
    def __init__(self, authority, budget):
        self.budget = budget
        super().__init__(authority.address, authority.dig_token, 60000)

    def remaining(self):
        return min(self.budget.remaining(), super().remaining())

    def send(self, data):
        self.budget.charge(len(data))
        super().send(data)

    def read(self, size):
        self.budget.charge(size)
        return super().read(size)

    def _invoke(self, operation, fields, intent=None):
        dig.require(operation in ('Handshake', 'ReadDesignation') and intent is None,
                    'mining approach client permits only native reads')
        return super()._invoke(operation, fields)


def selected_region(domain, levels, root):
    """Validate the whole route domain, including the root, before contact."""
    region = native.Region(tuple(domain[key] for key in ('x', 'y', 'z')),
                           (domain['width'], domain['height'], levels))
    dig.require(region.volume <= MAX_TILES, 'mining approach map exceeds 4096 tiles')
    dig.require(type(root) is tuple and len(root) == 3, 'three staging coordinates required')
    for coordinate, origin, size in zip(root, region.origin, region.size):
        dig.integer(coordinate, origin, origin + size - 1)
    return region


def _capture(factory, authority, region, budget):
    budget.remaining()
    with factory(authority, region, budget) as client:
        capture = client.observe()
    dig.require(client.closed, 'map acquisition must close before the next stage')
    dig.require(type(capture) is native.Capture, 'exact native map capture required')
    dig.require(native.decode_capture(capture.raw, capture.manifest, region) == capture,
                'map capture substituted its source or selection')
    budget.remaining()
    return capture


def run(domain, root, authority, budget, *, target_width=2, target_height=2,
        levels=1, max_windows=64, start_window=0, scope=None,
        selection='first',
        map_factory=MapReadClient, dig_factory=DigReadClient):
    """Discover once, recheck both map endpoints, then publish a complete result."""
    dig.require(type(authority) is Authority and type(budget) is Budget,
                'closed mining approach authority and budget required')
    options = (target_width, target_height, levels, max_windows, start_window)
    columns, rows, _, _ = locator.window_grid(domain, *options)
    locator.validate_selection(selection, columns * rows * levels, max_windows, start_window)
    region = selected_region(domain, levels, root)
    dig.require(scope is None or type(scope) is LocatorScope, 'closed semantic scope required')
    if scope is not None:
        scope.domain(domain, levels, authority.address)
    authority.guard()
    before = _capture(map_factory, authority, region, budget)
    approach = Approach(before, root, scope=scope, guard=budget.remaining)
    # Ineligible roots fail above without contacting the designation service.
    with dig_factory(authority, budget) as client:
        result = locator.search(client, domain, *options, scope=scope, approach=approach,
                                selection=selection)
    dig.require(client.closed, 'dig acquisition must close before the final map endpoint')
    after = _capture(map_factory, authority, region, budget)
    dig.require(before.manifest == after.manifest and before.raw == after.raw,
                'map endpoints changed around mining target discovery')
    result.update(schema=SCHEMA, approach_from=list(root), unit_path_proven=False,
                  global_unreachability_proven=False, atomic_snapshot_proven=False,
                  approach_source={'policy': ACQUISITION_POLICY,
                      'endpoint': authority.address, 'manifest': before.manifest.json(),
                      'region': region.json(), 'witness': before.witness,
                      'sha256': hashlib.sha256(before.raw).hexdigest(), 'bytes': len(before.raw),
                      'map_reads': 2, 'dig_reads': result['windows_read'] + int(result['target'] is not None)},
                  wire_bytes=budget.wire_bytes, maximum_wire_bytes=MAX_WIRE_BYTES)
    budget.remaining()
    dig.require(len(dig.canonical(result)) <= dig.MAX_OUTPUT,
                'complete mining approach response exceeds 128 KiB')
    authority.guard()
    budget.remaining()
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for key in dig.REGION_KEYS:
        parser.add_argument('--' + key, type=int, required=True)
    parser.add_argument('--approach-from', type=int, nargs=3, required=True, metavar=('X', 'Y', 'Z'))
    parser.add_argument('--target-width', type=int, default=2)
    parser.add_argument('--target-height', type=int, default=2)
    parser.add_argument('--levels', type=int, default=1)
    parser.add_argument('--max-windows', type=int, default=64)
    parser.add_argument('--start-window', type=int, default=0)
    parser.add_argument('--selection', choices=locator.SELECTIONS, default='first')
    parser.add_argument('--timeout-ms', type=int, default=10000)
    parser.add_argument('--semantic-config', type=Path)
    args = parser.parse_args(argv)
    try:
        authority = Authority.load()
        budget = Budget(args.timeout_ms, authority.guard)
        scope = read_config(args.semantic_config) if args.semantic_config is not None else None
        result = run({key: getattr(args, key) for key in dig.REGION_KEYS},
                     tuple(args.approach_from), authority, budget,
                     target_width=args.target_width, target_height=args.target_height,
                     levels=args.levels, max_windows=args.max_windows,
                     start_window=args.start_window, scope=scope, selection=args.selection)
        output = dig.canonical(result)
        dig.require(len(output) <= dig.MAX_OUTPUT, 'complete mining approach output exceeds bound')
        budget.remaining()
        print(output.decode('ascii'))
        return 0
    except (ValueError, OSError, KeyError, TypeError, RecursionError):
        print(dig.canonical({'schema': SCHEMA, 'ok': False,
            'error': 'Request, source, authority or budget refused. No mining approach established.',
            'game_mutation_dispatched': False, 'unit_path_proven': False,
            'excavation_completion_proven': False}).decode('ascii'))
        return 2


if __name__ == '__main__':
    sys.exit(main())
