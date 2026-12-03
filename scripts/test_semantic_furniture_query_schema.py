#!/usr/bin/env python3
"""Validate retained furniture queries and optional observed route bounds.

Beads: df-dfhack-bridge-plane-c-pic.3 / .4. Schema checks are independent of
Rust parsing, native eligibility and game execution.
"""
import copy
import hashlib
import json
from pathlib import Path

from jsonschema import Draft202012Validator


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
