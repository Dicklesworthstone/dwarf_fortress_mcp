"""Complete declared-room projection into the unchanged native intake grammar.

Actual RoomPlan regeneration and terrain selection; no native observation,
placement, Rust runtime, or live-game qualification is established here.
"""
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest
from unittest import mock

from furniture_plan import canonical
import room_construction_request as c
from room_provisioning import RoomPlan
import room_terrain_fixtures as f

ROOT = Path(__file__).resolve().parents[1]


def access_request():
    return {
        'schema': 'dfmcp.room-provisioning-request/1', 'world_folder': 'region1', 'site': 2,
        'connect_areas': True,
        'areas': [f.dining(1, 1, origin=(16, 10, 2))],
        'access': {'point': [10, 10, 2],
                   'region': {'origin': [10, 10, 2], 'size': [10, 6, 1]}},
    }


def points(rows):
    return {tuple(row) for row in rows}


class RoomConstructionRequestTests(unittest.TestCase):
    def test_private_room_keeps_every_required_wall_outside_the_floor_hull(self):
        plan = f.plan(f.bedroom(1))
        original = plan.encode()
        value = c.from_plan(plan)
        floors = {(x, y, 2) for y in range(10, 13) for x in range(10, 13)}
        floors |= {(11, 13, 2)} | {(x, 14, 2) for x in range(8, 13)}
        walls = {(x, y, 2) for y in range(9, 14) for x in range(9, 14)
                 if x in (9, 13) or y in (9, 13)} - {(11, 13, 2)}
        self.assertEqual(set(value), {'schema', 'terrain', 'furniture'})
        self.assertEqual(value['schema'], c.SCHEMA)
        self.assertEqual(value['terrain']['region'], {'origin': [8, 9, 2], 'size': [6, 6, 1]})
        self.assertEqual(points(value['terrain']['floors']), floors)
        self.assertEqual(points(value['terrain']['walls']), walls)
        self.assertEqual(value['furniture'], plan.request().json())
        self.assertEqual(plan.encode(), original)

    def test_original_entrance_and_entire_connector_mask_survive(self):
        request = access_request()
        plan = RoomPlan.compile(request)
        value = c.from_plan(plan)
        expected = {(x, 10, 2) for x in range(10, 16)}
        expected |= {(x, y, 2) for y in range(10, 13) for x in range(16, 20)}
        self.assertEqual(set(value), {'schema', 'terrain', 'furniture', 'entrance'})
        self.assertEqual(value['schema'], c.ACCESS_SCHEMA)
        self.assertEqual(value['entrance'], [10, 10, 2])
        self.assertEqual(points(value['terrain']['floors']), expected)
        self.assertEqual(value['terrain']['walls'], [])
        self.assertEqual(value['terrain']['region'], {'origin': [10, 10, 2], 'size': [10, 3, 1]})
        self.assertNotEqual(value['terrain']['region'], request['access']['region'])
        self.assertEqual(value['furniture'], plan.request().json())

    def test_connected_geometry_without_explicit_entrance_retains_version_one(self):
        request = access_request()
        request.pop('access')
        value = c.from_plan(RoomPlan.compile(request))
        self.assertEqual(value['schema'], c.SCHEMA)
        self.assertNotIn('entrance', value)

    def test_all_32_slots_materials_dependencies_exclusions_and_unicode_are_preserved(self):
        request = f.request(f.dining(16, 4))
        request['world_folder'] = 'région🌿'
        request['excluded_items'] = list(range(100, 746))
        request['areas'][0]['item_constraints'] = {
            'chair': {'material': [0, -1], 'subtype': -1, 'max_distance': 400},
            'table': {'material': [419, 7], 'subtype': 3, 'max_distance': 0},
        }
        plan = RoomPlan.compile(request)
        value = c.from_plan(plan)
        self.assertEqual(value['furniture'], plan.request().json())
        self.assertEqual(canonical(value['furniture']), canonical(plan.request().json()))
        self.assertEqual(len(value['furniture']['slots']), 32)
        self.assertEqual(value['furniture']['excluded_items'], list(range(100, 746)))
        self.assertIn(br'r\u00e9gion\ud83c\udf3f', canonical(value))
        self.assertLessEqual(len(canonical(value)), c.MAX_BYTES)
        self.assertTrue(all(slot['after'] for slot in value['furniture']['slots']
                            if slot['kind'] == 'table'))

    def test_rotated_bedrooms_and_offices_keep_exact_private_wall_boundaries(self):
        for kind in ('bedroom_cluster', 'office_cluster'):
            for rotation in (0, 90, 180, 270):
                area = f.bedroom(1, (3, 5), origin=(22, 22, 2))
                area['template']['kind'] = kind
                area['rotation'] = rotation
                plan = f.plan(area)
                value = c.from_plan(plan)
                body = plan.json()
                expected_walls = set()
                for unit in body['areas'][0]['units']:
                    x, y, z = unit['origin']
                    w, h, _ = unit['size']
                    expected_walls |= {(px, py, z) for px in range(x - 1, x + w + 1)
                                       for py in range(y - 1, y + h + 1)
                                       if px in (x - 1, x + w) or py in (y - 1, y + h)}
                    expected_walls.discard(tuple(unit['doorway']))
                with self.subTest(kind=kind, rotation=rotation):
                    self.assertEqual(points(value['terrain']['floors']), f.expand(body['excavation_blueprint']))
                    self.assertEqual(points(value['terrain']['walls']), expected_walls)
                    self.assertFalse(points(value['terrain']['floors']) & expected_walls)
                    self.assertEqual(value['furniture'], plan.request().json())

    def test_multiple_required_levels_refuse_without_flattening_or_selecting_subset(self):
        plan = f.plan(f.dining(1, 1, name='lower'),
                      f.dining(1, 1, origin=(10, 10, 3), name='upper'))
        original = plan.encode()
        with self.assertRaisesRegex(ValueError, 'multiple required room levels'):
            c.from_plan(plan)
        self.assertEqual(plan.encode(), original)
        self.assertEqual({slot.target[2] for slot in plan.request().slots}, {2, 3})

    def test_cross_level_item_constraint_refuses_instead_of_disappearing(self):
        request = f.request(f.dining(1, 1))
        request['areas'][0]['item_constraints'] = {'table': {'max_vertical_distance': 1}}
        plan = RoomPlan.compile(request)
        original = plan.encode()
        with self.assertRaisesRegex(ValueError, 'cross-level furniture constraints'):
            c.from_plan(plan)
        self.assertEqual(plan.encode(), original)
        self.assertEqual(plan.request().slots[-1].max_vertical_distance, 1)
        zero = deepcopy(request)
        zero['areas'][0]['item_constraints']['table']['max_vertical_distance'] = 0
        omitted = deepcopy(zero)
        omitted['areas'][0]['item_constraints']['table'].pop('max_vertical_distance')
        self.assertEqual(canonical(c.from_plan(RoomPlan.compile(zero))),
                         canonical(c.from_plan(RoomPlan.compile(omitted))))

    def test_forged_derived_plan_bytes_are_regenerated_before_projection(self):
        plan = RoomPlan.compile(access_request())
        for field in ('floor', 'furniture', 'entrance'):
            body = json.loads(plan._body)
            if field == 'floor':
                body['excavation_blueprint']['parts'][0]['region']['origin'][0] += 1
            elif field == 'furniture':
                body['furniture_request']['slots'][0]['target'][0] += 1
            else:
                body['project_connections']['access']['point'][0] += 1
            forged = RoomPlan(canonical(body))  # Its ordinary outer digest is recomputed.
            with self.subTest(field=field), self.assertRaises(ValueError):
                c.from_plan(forged)

    def test_complete_output_and_structural_allowances_refuse_atomically(self):
        plan = f.plan(f.bedroom(1))
        value = c.from_plan(plan)
        with mock.patch.object(c, 'MAX_BYTES', len(canonical(value)) - 1):
            with self.assertRaisesRegex(ValueError, 'byte bound'):
                c.from_plan(plan)
        selected_count = len(value['terrain']['floors']) + len(value['terrain']['walls'])
        with mock.patch.object(c, 'MAX_CELLS', selected_count - 1):
            with self.assertRaisesRegex(ValueError, 'selection exceeds'):
                c.from_plan(plan)
        with self.assertRaises(ValueError):
            c.from_plan(RoomPlan(b'x' * 49153))

    def test_every_guard_boundary_can_cancel_without_mutating_original(self):
        area = {'name': 'sleep', 'origin': [10, 10, 2],
                'template': {'kind': 'dormitory', 'bed_count': 1, 'columns': 1}}
        plan = f.plan(area)
        original = plan.encode()
        checks = []
        c.from_plan(plan, lambda: checks.append(1))
        class Stop(Exception):
            pass
        for stop in range(len(checks)):
            calls = [0]
            def guard():
                if calls[0] == stop:
                    raise Stop()
                calls[0] += 1
            self.assertRaises(Stop, c.from_plan, plan, guard)
        self.assertEqual(plan.encode(), original)

    def test_projection_bytes_are_stable_across_process_hash_seeds(self):
        program = ('import json,sys; from room_provisioning import RoomPlan; '
                   'from room_construction_request import from_plan; '
                   'from furniture_plan import canonical; '
                   'sys.stdout.buffer.write(canonical(from_plan(RoomPlan.compile(json.loads(sys.argv[1])))))')
        outputs = []
        for seed in ('1', '907'):
            result = subprocess.run([sys.executable, '-c', program, json.dumps(access_request())],
                env={**os.environ, 'PYTHONHASHSEED': seed, 'PYTHONDONTWRITEBYTECODE': '1',
                     'PYTHONPATH': str(ROOT / 'scripts')}, capture_output=True, timeout=20, check=False)
            self.assertEqual(result.returncode, 0, result.stderr.decode())
            outputs.append(result.stdout)
        self.assertEqual(outputs[0], outputs[1])
        self.assertEqual(outputs[0], canonical(c.from_plan(RoomPlan.compile(access_request()))))


if __name__ == '__main__':
    unittest.main()
