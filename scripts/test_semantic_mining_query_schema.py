#!/usr/bin/env python3
"""Check source-bound ranked mining requests and the unchanged origin grammar."""

import json
from pathlib import Path
import unittest

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parent.parent


def legacy():
    return {"mode": "mine_candidates", "expected_observation": "a" * 64,
            "width": 2, "height": 2}


def ranked():
    return {**legacy(), "selection": "shortest_approach", "approach_from": [4, 5, 6]}


class SemanticMiningQuerySchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        schema = json.loads((ROOT / "schemas/mcp_semantic_dig_query_v1.json").read_text())
        Draft202012Validator.check_schema(schema)
        cls.validator = Draft202012Validator(schema)

    def test_legacy_origins_and_tiles_keep_their_closed_contracts(self):
        for query in [legacy(), {**legacy(), "offset": 16384, "limit": 32,
                                "max_origins": 4096, "approach_from": [0, 32767, 0]},
                      {"mode": "tiles", "expected_observation": "b" * 64,
                       "offset": 32768, "limit": 32}]:
            with self.subTest(query=query):
                self.assertTrue(self.validator.is_valid(query))
        for field, value in [("offset", None), ("rank_offset", 0),
                             ("expected_selection", "b" * 64), ("selection", "first")]:
            with self.subTest(field=field):
                self.assertFalse(self.validator.is_valid({**legacy(), field: value}))

    def test_ranked_pages_require_exact_continuation_identity(self):
        for offset in [None, 0, 1, 16, 4096]:
            for pin in [None, "b" * 64]:
                query = ranked()
                if offset is not None:
                    query["rank_offset"] = offset
                if pin is not None:
                    query["expected_selection"] = pin
                with self.subTest(offset=offset, pin=pin):
                    self.assertEqual(self.validator.is_valid(query),
                                     (offset is not None and offset > 0) == (pin is not None))

    def test_ranked_request_bounds_and_complete_root(self):
        for field, values in {
            "width": [1, 8], "height": [1, 8], "limit": [1, 32],
            "max_origins": [1, 4096], "approach_from": [[0, 0, 0], [32767, 32767, 32767]],
        }.items():
            for value in values:
                with self.subTest(field=field, value=value):
                    self.assertTrue(self.validator.is_valid({**ranked(), field: value}))
        missing_root = ranked()
        del missing_root["approach_from"]
        self.assertFalse(self.validator.is_valid(missing_root))

    def test_ranked_grammar_rejects_ambiguous_offsets_and_source_overrides(self):
        bad = [
            ("offset", 0), ("rank_offset", -1), ("rank_offset", 4097),
            ("rank_offset", None), ("rank_offset", True), ("rank_offset", 0.5),
            ("width", 0), ("width", 9), ("height", False),
            ("limit", 0), ("limit", 33), ("max_origins", 0), ("max_origins", 4097),
            ("approach_from", None), ("approach_from", [1, 2]),
            ("approach_from", [1, 2, 32768]), ("approach_from", [1, 2, -1]),
            ("approach_from", [1, True, 2]), ("selection", None),
            ("selection", "first"), ("selection", "nearest"),
            ("expected_observation", "0" * 64), ("expected_observation", "A" * 64),
            ("scope", [0, 0, 0, 63, 63, 7]), ("protected", []),
            ("allow_partial", True), ("endpoint", "127.0.0.1:5000"),
        ]
        for field, value in bad:
            with self.subTest(field=field, value=value):
                self.assertFalse(self.validator.is_valid({**ranked(), field: value}))
        for pin in [None, "0" * 64, "A" * 64, "short", 1]:
            with self.subTest(pin=pin):
                self.assertFalse(self.validator.is_valid(
                    {**ranked(), "rank_offset": 1, "expected_selection": pin}))


if __name__ == "__main__":
    unittest.main()
