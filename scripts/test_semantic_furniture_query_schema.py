#!/usr/bin/env python3
"""Validate retained furniture queries, route bounds and ranked continuation pins.

Beads: df-dfhack-bridge-plane-c-pic.3 / .4. Schema checks are independent of
Rust parsing, native eligibility and game execution.
"""
import copy
import hashlib
import json
from pathlib import Path

from jsonschema import Draft202012Validator


def ranked_cases(base):
    """Rank pagination is separate from legacy pair offsets and source authority."""
    ranked = {key: value for key, value in base.items() if key != 'offset'}
    ranked.update(selection='shortest_delivery', route={'max_steps': 100, 'max_work': 100000})
    cases = [(ranked, True), ({**ranked, 'rank_offset': 0}, True),
             ({**ranked, 'item': None, 'target': None}, True)]
    for steps in (0, 100, 16383):
        for work in (1, 100000, 1000000):
            cases.append(({**ranked, 'route': {'max_steps': steps, 'max_work': work}}, True))
    for kind in ('bed', 'chair', 'table'):
        cases.append(({**ranked, 'kind': kind, 'item': '2199023255563', 'target': [12, 12, 5]}, True))
    for offset in (1, 17, 4096):
        cases.append(({**ranked, 'rank_offset': offset, 'expected_selection': 'b' * 64}, True))
    cases.extend([
        ({**ranked, 'limit': 1, 'max_pairs': 1, 'route': {'max_steps': 0, 'max_work': 1}}, True),
        ({**ranked, 'limit': 32, 'max_pairs': 4096,
          'route': {'max_steps': 16383, 'max_work': 1000000}}, True),
    ])
    for field in ('mode', 'expected_observation', 'kind', 'selection', 'route', 'limit', 'max_pairs'):
        incomplete = copy.deepcopy(ranked)
        del incomplete[field]
        cases.append((incomplete, False))
    for value in (-1, 4097, 1.5, True, '1', None):
        cases.append(({**ranked, 'rank_offset': value}, False))
    for value in ('0' * 64, 'B' * 64, 'b' * 63, 'g' * 64, 1, None, '', 'b' * 65):
        cases.append(({**ranked, 'rank_offset': 1, 'expected_selection': value}, False))
    for value in (None, 'shortest_route', 'ShortestDelivery', True, 1, {}):
        cases.append(({**ranked, 'selection': value}, False))
    for value in (0, 1, None):
        cases.append(({**ranked, 'offset': value}, False))
    for value in (None, {}, [], {'max_steps': 100}, {'max_work': 100000}):
        cases.append(({**ranked, 'route': value}, False))
    for field, values in {
        'max_steps': [-1, 16384, 1.5, True, '1', None],
        'max_work': [0, 1000001, 1.5, True, '1', None],
    }.items():
        for value in values:
            cases.append(({**ranked, 'route': {**ranked['route'], field: value}}, False))
    cases.extend([
        ({**ranked, 'expected_selection': 'b' * 64}, False),
        ({**ranked, 'rank_offset': 0, 'expected_selection': 'b' * 64}, False),
        ({**ranked, 'rank_offset': 1}, False),
    ])
    for field, value in {
        'source': 'another-map', 'endpoint': '127.0.0.1:5000',
        'scope': [0, 0, 0, 20, 20, 5], 'protected': [],
        'command': 'place', 'native_item_id': 11, 'deadline_tick': 1000, 'policy': 'caller',
    }.items():
        cases.append(({**ranked, field: value}, False))
    cases.extend([
        ({**base, 'rank_offset': 0}, False),
        ({**base, 'expected_selection': 'b' * 64}, False),
        ({**base, 'selection': None}, False),
        ({**base, 'selection': 'shortest_delivery', 'route': ranked['route']}, False),
    ])
    items = {'mode': 'items', 'expected_observation': 'a' * 64, 'offset': 0, 'limit': 32}
    for field, value in (('selection', 'shortest_delivery'), ('rank_offset', 0),
                         ('expected_selection', 'b' * 64)):
        cases.append(({**items, field: value}, False))
    for field, values in {
        'kind': ['door'], 'item': ['01'], 'target': [[0, 12, 5]],
        'limit': [0, 33], 'max_pairs': [0, 4097],
        'expected_observation': ['0' * 64, 'A' * 64, 'a' * 63],
    }.items():
        cases.extend(({**ranked, field: value}, False) for value in values)
    if len(cases) != 95 or sum(expected for _, expected in cases) != 20:
        raise AssertionError('ranked query schema case inventory changed')
    return cases


def main():
    path = Path(__file__).resolve().parents[1] / 'schemas/mcp_semantic_furniture_query_v1.json'
    raw = path.read_bytes()
    schema = json.loads(raw)
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    base = {'mode': 'furniture_candidates', 'expected_observation': 'a' * 64,
            'kind': 'bed', 'offset': 0, 'limit': 16, 'max_pairs': 256}
    cases = [(base, True), ({**base, 'route': None}, True)]
    for steps in (0, 100, 16383):
        for work in (1, 100000, 1000000):
            cases.append(({**base, 'route': {'max_steps': steps, 'max_work': work}}, True))
    for kind in ('bed', 'chair', 'table'):
        cases.append(({**base, 'kind': kind, 'item': '2199023255563', 'target': [12, 12, 5]}, True))
    for field, values in {
        'max_steps': [-1, 16384, 1.5, True, '100', None],
        'max_work': [0, -1, 1000001, 1.5, True, '100000', None],
        'allow_hidden': [True], 'scope': [[0, 0, 0, 20, 20, 5]],
        'source': ['another-map'], 'path': [[[1, 2, 3], [2, 2, 3]]],
    }.items():
        for value in values:
            route = {'max_steps': 100, 'max_work': 100000, field: value}
            cases.append(({**base, 'route': route}, False))
    for route in ({}, {'max_steps': 100}, {'max_work': 100000}, [], True, 1, 'route'):
        cases.append(({**base, 'route': route}, False))
    for field, values in {
        'kind': ['door', 'Bed'], 'item': ['0', '01', 11],
        'target': [[0, 12, 5], [12, 12, 32768], [12.5, 12, 5], [12, 12, 5, 1]],
        'offset': [-1, 1073741825], 'limit': [0, 33], 'max_pairs': [0, 4097],
        'expected_observation': ['0' * 64, 'A' * 64, 'a' * 63],
        'native_item_id': [11], 'command': ['place'], 'deadline_tick': [1000],
    }.items():
        cases.extend(({**base, field: value}, False) for value in values)
    items = {'mode': 'items', 'expected_observation': 'a' * 64, 'offset': 0, 'limit': 32}
    cases.extend([(items, True), ({**items, 'route': {'max_steps': 100, 'max_work': 100000}}, False)])
    for field in ('mode', 'expected_observation', 'kind', 'offset', 'limit', 'max_pairs'):
        incomplete = copy.deepcopy(base)
        del incomplete[field]
        cases.append((incomplete, False))
    cases.extend(ranked_cases(base))
    for value, expected in cases:
        if validator.is_valid(value) != expected:
            raise AssertionError((value, expected, list(validator.iter_errors(value))))
    print(json.dumps({'cases': len(cases), 'accepted': sum(expected for _, expected in cases),
                      'rejected': sum(not expected for _, expected in cases),
                      'schema_sha256': hashlib.sha256(raw).hexdigest(),
                      'evidence': 'Standalone schema; Rust duplicate-field, authority and native checks are separate'},
                     indent=2))


if __name__ == '__main__':
    main()
