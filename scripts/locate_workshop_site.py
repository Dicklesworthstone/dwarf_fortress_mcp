#!/usr/bin/env python3
"""Find a Carpenter's Workshop footprint, log and eligible worker in one paused fortress."""
from __future__ import annotations

import argparse
import hashlib
import os
import secrets
import socket
import struct
import sys
from dataclasses import dataclass, field, replace

import construction_monitor_rpc as wire
from build_placement_wire import MAX_I32, MAX_U64, Rejected, canonical, integer, require, text
from workshop_site_capture import decode_capture

OPT_IN = 'DFMCP_ALLOW_UNADMITTED_WORKSHOP_V1_20'
TOKEN = 'DFMCP_WORKSHOP_TOKEN'
ENDPOINT = 'DFMCP_WORKSHOP_ENDPOINT'
METHODS = ('Handshake', 'ReadWorkshop')
MAX_OUTPUT = 64 * 1024


@dataclass(frozen=True)
class Authority:
    address: tuple[str, int]
    token: bytes = field(repr=False)

    operations_token: bytes | None = field(default=None, repr=False)

    @classmethod
    def load(cls, discover_logs=False):
        allowed = (OPT_IN, TOKEN, ENDPOINT, wire.OPERATIONS_TOKEN) if discover_logs else (OPT_IN, TOKEN, ENDPOINT)
        require(all(not key.startswith('DFMCP_') or key in allowed for key in os.environ),
                'use the isolated workshop observation environment')
        token = os.environ.get(TOKEN, '').encode('utf-8')
        require(os.environ.get(OPT_IN) == '1' and 32 <= len(token) <= 256 and b'\0' not in token,
                'workshop observation opt-in and credential required')
        operations = None
        if discover_logs:
            operations = os.environ.get(wire.OPERATIONS_TOKEN, '').encode('utf-8')
            require(32 <= len(operations) <= 256 and b'\0' not in operations, 'Operations read credential required')
        return cls(wire.endpoint(os.environ.get(ENDPOINT, '127.0.0.1:5000')), token, operations)

    def guard(self):
        require(self == Authority.load(self.operations_token is not None), 'workshop observation configuration changed')


class SiteClient(wire.Client):
    """Reuse bounded DFHack framing, with only the workshop read methods bound."""

    def __init__(self, authority, budget):
        self.authority, self.budget = authority, budget
        self.nonce, self.methods = secrets.token_bytes(32), {}
        self.closed, self.notifications_left = False, 2 * 1024 * 1024
        self.manifest, self.retained = None, None
        self.socket = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            authority.guard()
            self.socket.settimeout(budget.remaining())
            self.socket.connect(authority.address)
            self._send(b'DFHack?\n' + struct.pack('<i', 1))
            require(self._read(12) == b'DFHack!\n' + struct.pack('<i', 1), 'wrong DFHack greeting')
            for name in METHODS:
                bind = wire.encode({1: name.encode('ascii'), 2: b'dfmcp.workshop.v1_20.Request',
                                    3: b'dfmcp.workshop.v1_20.Reply', 4: b'dfmcp_workshop_v1_20'})
                bound = wire.decode(self._frame(0, bind), 1, maximum_bytes=8192)
                require(set(bound) == {1}, 'invalid workshop read binding')
                method = integer(bound[1], 2, 32767)
                require(method not in self.methods.values(), 'aliased workshop read methods')
                self.methods[name] = method
            self._request(None)
        except BaseException:
            self.close()
            raise

    def _request(self, selection):
        fields = {1: self.authority.token, 2: self.nonce, 3: 1, 4: 20}
        name = 'Handshake' if selection is None else 'ReadWorkshop'
        expected = set(range(1, 9)) | {12, 13}
        if selection is not None:
            fields.update(dict(zip((5, 6, 7, 8), selection)))
            expected.add(9)
        reply = wire.decode(self._frame(self.methods[name], wire.encode(fields)), 13, maximum_bytes=8192)
        require(set(reply) == expected and reply[1] == 1 and reply[2] == 0 and reply[3] == self.nonce
                and reply[4] == 1 and reply[5] == 20, 'workshop discovery read refused or malformed')
        current = {'generation': integer(reply[6], 1, MAX_U64 - 1), 'df_version': text(reply[7], 128),
                   'dfhack_version': text(reply[8], 128)}
        require(self.manifest is None or current == self.manifest, 'workshop source changed during discovery')
        retained = integer(reply[13], 0, 64)
        require(integer(reply[12], 0, 1) == 0 and retained < 64, 'workshop registration unresolved or full')
        require(self.retained is None or self.retained == retained, 'workshop registry changed during discovery')
        self.manifest, self.retained = current, retained
        self.authority.guard()
        self.budget.remaining()
        return reply.get(9)

    def observe(self, item_id, center):
        raw = self._request((item_id, *center))
        capture = decode_capture(raw)
        require(capture['generation'] == self.manifest['generation'] and capture['item_id'] == item_id
                and capture['center'] == list(center), 'workshop capture substituted selection or generation')
        return capture


def cuboid(box):
    require(len(box) == 6, 'scope requires two 3D corners')
    for axis in range(3):
        integer(box[axis], 0, 32767)
        integer(box[axis + 3], box[axis], 32767)
    return tuple(box)


def intersects(a, b):
    return all(a[i] <= b[i + 3] and b[i] <= a[i + 3] for i in range(3))


def scope_blockers(center, position, scope, protected):
    x, y, z = center
    boxes = ((x - 1, y - 1, z, x + 1, y + 1, z), tuple(position) * 2)
    reasons = []
    if scope is not None and any(not all(scope[i] <= b[i] <= b[i + 3] <= scope[i + 3]
                                         for i in range(3)) for b in boxes):
        reasons.append('outside_host_scope')
    if any(intersects(b, excluded) for b in boxes for excluded in protected):
        reasons.append('intersects_protected_region')
    return reasons


@dataclass(frozen=True)
class Search:
    origin: tuple
    size: tuple
    items: tuple
    start: int = 0
    max_pairs: int = 64
    scope: tuple | None = None
    protected: tuple = ()

    def __post_init__(self):
        require(len(self.origin) == len(self.size) == 3, 'three search axes required')
        for axis, (start, length) in enumerate(zip(self.origin, self.size)):
            edge = 1 if axis < 2 else 0
            integer(start, edge, 32767 - edge)
            integer(length, 1, 32768 - edge - start)
        require(1 <= len(self.items) <= 65536 and len(set(self.items)) == len(self.items),
                'supply between one and 65536 distinct item IDs')
        for item_id in self.items:
            integer(item_id, 0, MAX_I32 - 1)
        integer(self.start, 0, self.count - 1)
        integer(self.max_pairs, 1, 256)
        if self.scope is not None:
            cuboid(self.scope)
        require(len(self.protected) <= 32, 'too many protected cuboids')
        for box in self.protected:
            cuboid(box)

    @property
    def count(self):
        w, h, levels = self.size
        return w * h * levels * len(self.items)

    def pair(self, index):
        center_index, item_index = divmod(index, len(self.items))
        row, dx = divmod(center_index, self.size[0])
        dz, dy = divmod(row, self.size[1])
        x, y, z = self.origin
        return self.items[item_index], (x + dx, y + dy, z + dz)


def validate_continuation(start, expected_anchor):
    """A later pair index is meaningful only in the previous exact search."""
    integer(start, 0, 2**64 - 1)
    require(start == 0 or expected_anchor is not None,
            'Workshop continuation requires the previous discovery anchor')
    if expected_anchor is not None:
        require(type(expected_anchor) is str and len(expected_anchor) == 64
                and all(c in '0123456789abcdef' for c in expected_anchor),
                'invalid source anchor SHA-256')


def encode_result(result, budget):
    """Check the whole escaped JSON result, including its newline, before publication."""
    budget.remaining()
    output = canonical(result)
    require(len(output) + 1 <= MAX_OUTPUT, 'complete Workshop discovery output exceeds allowance')
    budget.remaining()
    return output


def locate(client, search, pins=None, expected_anchor=None, inventory=None, *, approach=None):
    """Read one bounded page, rechecking a ready candidate before returning its witness."""
    require(type(search) is Search, 'closed Workshop search policy required')
    search.__post_init__()
    validate_continuation(search.start, expected_anchor)
    if approach is not None:
        from workshop_site_approach import Approach
        require(type(approach) is Approach, 'closed Workshop approach model required')
        require((approach.scope, approach.protected) == (search.scope, search.protected),
                'Workshop approach restrictions differ from the search')
    pins = pins or {}
    endpoint = '%s:%d' % client.authority.address
    result = {'schema': 'dfmcp.workshop-site-discovery/1', 'profile': 'workshop/1.20',
              'read_only': True, 'game_mutation_dispatched': False, 'pairs_examined': 0,
              'total_pairs': search.count, 'start_index': search.start, 'next_index': None,
              'observation_reads': 0, 'rejected_pair_counts_by_blocker': {}, 'selection': None,
              'unknown_eligibility_pairs': 0, 'incomplete_footprint_pairs': 0,
              'unobserved_material_pairs': 0, 'incomplete_worker_census_pairs': 0,
              'atomic_snapshot_proven': False, 'global_workshop_absence_proven': False}
    # Pair indices use both center order and item order. Include the full
    # inventory identity: at the same paused tick another consumer can move
    # a log or change the roster without changing the workshop counters.
    policy = {'center_origin': search.origin, 'center_extent': search.size,
              'candidate_item_count': len(search.items),
              'ordered_item_ids_sha256': hashlib.sha256(canonical(search.items)).hexdigest(),
              'scope': search.scope, 'protected': search.protected,
              'inventory_capture_sha256': None if inventory is None else inventory.summary['capture_sha256'],
              'inventory_generation': None if inventory is None else inventory.summary['native_generation']}
    if approach is not None:
        policy['material_approach'] = approach.source()
        result['approach_pairs_checked'] = 0
        result['approach_rejected_pair_counts'] = {}
    result['search'] = policy
    source = None
    end = min(search.count, search.start + search.max_pairs)
    for index in range(search.start, end):
        item_id, center = search.pair(index)
        observed = client.observe(item_id, center)
        result['observation_reads'] += 1
        if approach is not None:
            approach.verify(observed, client.manifest)
        if inventory is not None:
            inventory.check_source({**client.manifest, 'folder': observed['folder'],
                                    'site': observed['site'], 'tick': observed['tick']})
        current = {'endpoint': endpoint, **client.manifest, 'world_folder': observed['folder'],
                   'site_id': observed['site'], 'map_dimensions': observed['dimensions'],
                   'tick': observed['tick'], 'intervention_sequence': observed['sequence'],
                   'next_building_id': observed['next_building'], 'next_job_id': observed['next_job'],
                   'building_count': observed['building_count'], 'zone_count': observed['zone_count'],
                   'paused': observed['paused'], 'retained_records': client.retained}
        require(current['paused'], 'workshop discovery requires a paused fortress')
        if source is None:
            source = current
            require(all(k in source and source[k] == v for k, v in pins.items()), 'workshop source pin differs')
            dims = source['map_dimensions']
            require(all(start + size + int(axis < 2) <= dims[axis]
                        for axis, (start, size) in enumerate(zip(search.origin, search.size))),
                    'workshop center domain or footprint exceeds observed map')
            boxes = search.protected if search.scope is None else (*search.protected, search.scope)
            require(all(box[i + 3] < dims[i] for box in boxes for i in range(3)), 'host policy cuboid exceeds observed map')
            anchor = hashlib.sha256(canonical({'source': source, 'search': policy})).hexdigest()
            require(expected_anchor is None or anchor == expected_anchor, 'workshop source or search anchor differs')
            result.update(source=source, anchor_sha256=anchor)
        require(current == source, 'workshop source or high-water counters changed between pairs')
        reasons = list(observed['blockers'])
        if observed['item']['presence'] == 'visible':
            reasons += scope_blockers(center, observed['item']['position'], search.scope, search.protected)
        workers = observed['eligible_workers']
        if search.scope is not None and workers:
            workers = [w for w in workers if all(search.scope[i] <= p <= search.scope[i + 3]
                                                 for i, p in enumerate(w['position']))]
            if not workers:
                reasons.append('no_eligible_carpenter_in_host_scope')
        if approach is not None and not reasons:
            result['approach_pairs_checked'] += 1
            blocker = approach.blocker(observed)
            if blocker is not None:
                reasons.append(blocker)
                counts = result['approach_rejected_pair_counts']
                counts[blocker] = counts.get(blocker, 0) + 1
        result['pairs_examined'] += 1
        # Missing material can also mean an unallocated ground tile or an
        # unplaced item, so it is not a complete item-absence witness. Native
        # false defaults behind hidden terrain or a clipped worker census must
        # likewise remain unknown rather than establish a negative.
        incomplete_footprint = any(tile['presence'] != 'visible' for tile in observed['tiles'])
        unobserved_material = observed['item']['presence'] != 'visible'
        incomplete_census = not observed['census_complete']
        result['incomplete_footprint_pairs'] += int(incomplete_footprint)
        result['unobserved_material_pairs'] += int(unobserved_material)
        result['incomplete_worker_census_pairs'] += int(incomplete_census)
        result['unknown_eligibility_pairs'] += int(
            incomplete_footprint or unobserved_material or incomplete_census)
        for reason in reasons:
            counts = result['rejected_pair_counts_by_blocker']
            counts[reason] = counts.get(reason, 0) + 1
        if reasons:
            continue
        confirmed = client.observe(item_id, center)
        result['observation_reads'] += 1
        require(confirmed['witness'] == observed['witness'], 'workshop candidate changed before confirmation')
        if approach is not None:
            approach.verify(confirmed, client.manifest)
        if inventory is not None:
            inventory.check_source({**client.manifest, 'folder': confirmed['folder'],
                                    'site': confirmed['site'], 'tick': confirmed['tick']})
            item = confirmed['item']
            inventory.check_selection(item_id, item['position'], item['native_type'], item['material'], item['material_index'])
        result.update(status='site_found', selection={'kind': 'carpenters', 'center': list(center),
                      'item_id': item_id, 'item_position': confirmed['item']['position'],
                      'eligible_workers': workers, 'witness': confirmed['witness']},
                      config_fields={k: source[k] for k in ('endpoint', 'world_folder', 'site_id',
                                     'map_dimensions', 'df_version', 'dfhack_version', 'generation')})
        result['config_fields'].update(center=list(center), item_id=item_id)
        if search.scope is not None:
            result['config_fields']['scope'] = search.scope
        if search.protected:
            result['config_fields']['protected'] = search.protected
        break
    else:
        result.update(status='pair_budget_exhausted' if end < search.count else 'no_eligible_site_observed',
                      next_index=end if end < search.count else None)
    if inventory is not None:
        result['inventory'] = inventory.summary
    result['end_index_exclusive'] = search.start + result['pairs_examined']
    result['entire_domain_examined'] = search.start == 0 and result['pairs_examined'] == search.count
    result['page_eligibility_complete'] = result['unknown_eligibility_pairs'] == 0
    result['complete_negative'] = (result['selection'] is None and result['entire_domain_examined']
                                   and result['page_eligibility_complete'] and approach is None)
    result['negative_scope'] = (
        'only the inspected center/log pairs and configured host policy at the observed frontier; '
        'previous-page readiness and uninspected materials or sites are not inferred')
    encode_result(result, client.budget)
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for axis in ('x', 'y', 'z', 'width', 'height'):
        parser.add_argument('--' + axis, type=int, required=True)
    parser.add_argument('--levels', type=int, default=1)
    material = parser.add_mutually_exclusive_group(required=True)
    material.add_argument('--item-id', type=int, action='append')
    material.add_argument('--discover-logs', action='store_true')
    parser.add_argument('--max-pairs', type=int, default=64)
    parser.add_argument('--start-index', type=int, default=0)
    parser.add_argument('--scope', type=int, nargs=6)
    parser.add_argument('--protected', type=int, nargs=6, action='append', default=[])
    parser.add_argument('--world-folder')
    parser.add_argument('--site-id', type=int)
    parser.add_argument('--generation', type=int)
    parser.add_argument('--df-version')
    parser.add_argument('--dfhack-version')
    parser.add_argument('--expect-anchor', help='require the previous page source, search and inventory SHA-256')
    parser.add_argument('--timeout-ms', type=int, default=10000)
    args = parser.parse_args(argv)
    try:
        search = Search((args.x, args.y, args.z), (args.width, args.height, args.levels),
                        tuple(args.item_id) if args.item_id else (0,), args.start_index if args.item_id else 0, args.max_pairs,
                        None if args.scope is None else tuple(args.scope), tuple(map(tuple, args.protected)))
        # In inventory mode Search still holds a placeholder item here. Check
        # the caller's actual continuation before acquiring either native source.
        validate_continuation(args.start_index, args.expect_anchor)
        pins = {k: v for k, v in vars(args).items()
                if k in ('world_folder', 'site_id', 'generation', 'df_version', 'dfhack_version') and v is not None}
        if args.discover_logs:
            integer(args.start_index, 0, search.count * 65536 - 1)
        elif len(search.items) > 256:
            raise Rejected('supply at most 256 explicit log IDs')
        authority = Authority.load(args.discover_logs)
        budget = wire.Budget(args.timeout_ms)
        inventory = None
        if args.discover_logs:
            from workshop_log_inventory import acquire_logs
            # The regular Operations allowance covers its paginated capture and release.
            # Both families share the original deadline and total network-byte ceiling.
            budget.calls += search.max_pairs + 4
            inventory = acquire_logs(authority, budget, search.scope, search.protected)
            if not inventory.ids:
                require(args.expect_anchor is None and args.generation is None,
                        'empty operations inventory cannot verify a Workshop generation or prior page anchor')
                require(args.start_index == 0, 'empty inventory has no continuation index')
                require(all(inventory.summary['site' if k == 'site_id' else k] == v
                            for k, v in pins.items()), 'empty log inventory differs from source pins')
                budget.remaining()
                result = {'schema': 'dfmcp.workshop-site-discovery/1', 'profile': 'workshop/1.20',
                          'status': 'no_candidate_logs_observed', 'inventory': inventory.summary,
                          'total_pairs': 0, 'pairs_examined': 0, 'observation_reads': 0,
                          'selection': None, 'next_index': None, 'start_index': 0, 'end_index_exclusive': 0,
                          'entire_domain_examined': True, 'read_only': True, 'game_mutation_dispatched': False,
                          'page_eligibility_complete': False, 'complete_negative': False,
                          'native_readiness_examined': False, 'atomic_snapshot_proven': False,
                          'global_workshop_absence_proven': False}
                print(encode_result(result, budget).decode('ascii'))
                return 0
            search = replace(search, items=inventory.ids, start=args.start_index)
        with SiteClient(authority, budget) as client:
            result = locate(client, search, pins, args.expect_anchor, inventory)
        print(encode_result(result, budget).decode('ascii'))
        return 0
    except (ValueError, OSError, struct.error, TypeError, RecursionError) as error:
        # Native bytes and operator credentials are never included in diagnostics.
        detail = str(error) if isinstance(error, Rejected) else 'workshop evidence or connection unavailable'
        print(canonical({'schema': 'dfmcp.workshop-site-discovery/1', 'status': 'refused',
                         'read_only': True, 'game_mutation_dispatched': False, 'error': detail}).decode('ascii'))
        return 2


if __name__ == '__main__':
    sys.exit(main())
