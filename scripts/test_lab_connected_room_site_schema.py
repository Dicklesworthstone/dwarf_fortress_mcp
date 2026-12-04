#!/usr/bin/env python3
"""Check the closed connected-room site request grammar and bounded grid."""

import copy
import json
import pathlib
import unittest

from jsonschema import Draft202012Validator


ROOT = pathlib.Path(__file__).resolve().parent.parent


def request():
    return {
        "template": "site_connected_room",
        "version": 1,
        "origin_grid": [3, 2],
        "room": {
            "template": "connected_room",
            "room": {
                "template": "provisioned_room",
                "layout": {
                    "template": "dormitory",
                    "origin": [2, 6, 10],
                    "bed_count": 2,
                    "columns": 2,
                },
            },
            "access": {
                "entry": [0, 2, 10],
                "region": {"min": [0, 0, 10], "max": [12, 12, 10]},
            },
        },
    }


class ConnectedRoomSiteSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        schema = json.loads(
            (ROOT / "schemas/lab_connected_room_site.schema.json").read_text()
        )
        Draft202012Validator.check_schema(schema)
        cls.validator = Draft202012Validator(schema)

    def test_complete_origin_domain_has_exact_product_bound(self):
        for version in [1, 2]:
            for width in range(18):
                for height in range(18):
                    value = request()
                    value["version"] = version
                    value["origin_grid"] = [width, height]
                    with self.subTest(version=version, width=width, height=height):
                        self.assertEqual(
                            self.validator.is_valid(value),
                            width > 0 and height > 0 and width * height <= 16,
                        )

    def test_all_current_room_and_access_generations_keep_their_tuple(self):
        generations = [
            ("connected_room_v1", "provisioned_room_v1", False),
            ("connected_room_stairs_v1", "provisioned_room_v1", False),
            ("connected_room_resources_v1", "provisioned_room_resources_v1", True),
            ("connected_room_stairs_resources_v1", "provisioned_room_resources_v1", True),
            ("connected_room_staged_resources_v1", "provisioned_room_staged_resources_v1", True),
            ("connected_room_stairs_staged_resources_v1", "provisioned_room_staged_resources_v1", True),
            ("connected_room_staged_resources_v2", "provisioned_room_staged_resources_v2", True),
            ("connected_room_stairs_staged_resources_v2", "provisioned_room_staged_resources_v2", True),
        ]
        self.assertTrue(self.validator.is_valid(request()))
        for outer, inner, resources in generations:
            value = request()
            value["room"]["planner"] = outer
            value["room"]["room"]["planner"] = inner
            if resources:
                value["room"]["room"]["acquire_resources"] = {"assign_labor": True}
            with self.subTest(outer=outer):
                self.assertTrue(self.validator.is_valid(value))
                altered = copy.deepcopy(value)
                altered["room"]["room"]["planner"] = (
                    "provisioned_room_v1" if resources else "provisioned_room_resources_v1"
                )
                self.assertFalse(self.validator.is_valid(altered))
                if resources:
                    altered = copy.deepcopy(value)
                    del altered["room"]["room"]["acquire_resources"]
                    self.assertFalse(self.validator.is_valid(altered))

    def test_closed_inputs_and_exact_control_values(self):
        invalid = []
        for field, value in [
            ("version", 0),
            ("version", 3),
            ("version", True),
            ("template", "site_provisioned_room"),
            ("origin_grid", [1, 1, 1]),
            ("origin_grid", [True, 1]),
            ("origin_grid", [1.5, 1]),
            ("room", None),
            ("allow_partial", True),
        ]:
            changed = request()
            changed[field] = value
            invalid.append(changed)
        for path in [
            ("room", "allow_unknown"),
            ("room", "access", "allow_unknown"),
            ("room", "room", "layout", "unknown"),
        ]:
            changed = request()
            target = changed
            for part in path[:-1]:
                target = target[part]
            target[path[-1]] = True
            invalid.append(changed)
        changed = request()
        changed["room"]["room"]["acquire_resources"] = None
        invalid.append(changed)
        for value in invalid:
            with self.subTest(value=value):
                self.assertFalse(self.validator.is_valid(value))

    def test_ranked_generation_preserves_resource_and_stair_grammars(self):
        for planner in [
            "connected_room_resources_v1", "connected_room_stairs_resources_v1",
            "connected_room_staged_resources_v2", "connected_room_stairs_staged_resources_v2",
        ]:
            value = request()
            value["version"] = 2
            value["room"]["planner"] = planner
            value["room"]["room"]["planner"] = (
                "provisioned_room_staged_resources_v2" if "staged" in planner
                else "provisioned_room_resources_v1"
            )
            value["room"]["room"]["acquire_resources"] = {"assign_labor": True}
            with self.subTest(planner=planner):
                self.assertTrue(self.validator.is_valid(value))
                value["policy"] = "return_partial_best"
                self.assertFalse(self.validator.is_valid(value))


if __name__ == "__main__":
    unittest.main()
