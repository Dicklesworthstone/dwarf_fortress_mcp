"""Complete-room delivery modes through the actual solvers and CLI.

Acquisition, authority and foreground budget are injected. No native transport,
DFHack process or production admission is qualified by these component tests.
"""
from __future__ import annotations

from dataclasses import replace
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from furniture_allocation import Request
from furniture_plan import canonical
import room_route_handoff as model
import room_route_workflow as flow
import review_room_routes as cli
import route_furniture_review as reviews
from test_room_route_handoff import fixture, raw_map, room_plan, source
from test_room_route_workflow import Authority, Port


def sequencing_fixture():
    """Chair two starts on table one's target; it must leave before that table."""
    f = fixture(room_plan(dining=True, count=2))
    slots = f[0].request().slots
    items = tuple(replace(item, position=slots[1].target) if index == 2 else item
                  for index, item in enumerate(f[2]))
    return f[0], f[1], items, f[3], f[4]


def optimization_fixture():
    """Initial assignment is blocked; another complete assignment costs 13."""
    room = room_plan(dining=True, count=3)
    f = fixture(room, raw=raw_map(room, origin=(4, 4, 2), size=(12, 6, 1)))
    positions = ((5, 5, 2), (7, 5, 2), (7, 8, 2), (9, 6, 2), (12, 6, 2), (14, 6, 2))
    items = tuple(replace(item, position=position) for item, position in zip(f[2], positions))
    return f[0], f[1], items, f[3], f[4]


def create(f=None, *, port=None, authority=None, budget=None, **options):
    f = sequencing_fixture() if f is None else f
    port = Port(f) if port is None else port
    authority = Authority() if authority is None else authority
    budget = cli.OfflineBudget(60000) if budget is None else budget
    origin, size = source(f[4]).origin, source(f[4]).size
    options.setdefault('sequence_deliveries', True)
    raw = flow.create(f[0], origin, size, authority, budget, acquire=port, **options)
    return json.loads(raw), port, authority, budget


def handoff(value):
    return model.RoomRouteHandoff.decode(canonical(value['handoff']),
                                         value['result']['handoff_digest'])


class DeliveryBindingTests(unittest.TestCase):
    def test_added_dependencies_require_explicit_version_and_digest_domain(self):
        value, *_ = create()
        h = handoff(value)
        room, review = h.unpack()
        self.assertEqual(h.json()['schema'], model.SEQUENCED_SCHEMA)
        self.assertEqual(h.json()['policy'], model.SEQUENCED_POLICY)
        self.assertEqual(h.digest, hashlib.sha256(b'dfmcp-room-route-handoff/2\0' + h.raw).hexdigest())
        self.assertNotEqual(h.digest, model.object_digest(h.raw))
        self.assertEqual(room.encode(), sequencing_fixture()[0].encode())
        with self.assertRaises(ValueError):
            model.RoomRouteHandoff.create(room, review)
        with self.assertRaises(ValueError):
            model.RoomRouteHandoff.create(room, review, allow_added_dependencies=1)
        with self.assertRaises(ValueError):
            model.RoomRouteHandoff.decode(h.raw, model.object_digest(h.raw))
        for schema, policy in ((model.SCHEMA, model.POLICY),
                               (model.SCHEMA, model.SEQUENCED_POLICY),
                               (model.SEQUENCED_SCHEMA, model.POLICY)):
            changed = h.json()
            changed.update(schema=schema, policy=policy)
            raw = canonical(changed)
            with self.subTest(schema=schema, policy=policy), self.assertRaises(ValueError):
                model.RoomRouteHandoff.decode(raw, model.object_digest(raw, schema=schema))
        explicit = model.RoomRouteHandoff.create(fixture()[0], fixture()[1],
                                                 allow_added_dependencies=True)
        room, review = explicit.unpack()
        binding = model.request_binding(room, review.unpack()[1], allow_added_dependencies=True)
        self.assertTrue(binding['original_request_unchanged'])
        self.assertEqual(binding['added_dependency_count'], 0)

    def test_binding_rejects_every_constraint_change_and_dependency_removal(self):
        room = room_plan(dining=True, count=2)
        request = room.request()
        changed_requests = [
            replace(request, folder='different'),
            replace(request, site=request.site + 1),
            replace(request, excluded_items=()),
            replace(request, slots=request.slots[:2]),
        ]
        for field, changed in (('kind', 'bed'), ('target', (20, 20, 2)),
                               ('material', (0, -1)), ('subtype', -1),
                               ('max_distance', 100), ('max_vertical_distance', 1)):
            changed_requests.append(replace(request, slots=(
                replace(request.slots[0], **{field: changed}), *request.slots[1:])))
        changed_requests.append(replace(request, slots=(
            *request.slots[:-1], replace(request.slots[-1], name='renamed'))))
        for changed in changed_requests:
            with self.subTest(request=changed.json()), self.assertRaises(ValueError):
                model.request_binding(room, changed, allow_added_dependencies=True)
        slots = (*request.slots[:-1], replace(request.slots[-1], after=()))
        removed = replace(request, slots=slots)
        f = fixture(room, request=removed)
        with self.assertRaises(ValueError):
            model.RoomRouteHandoff.create(room, f[1], allow_added_dependencies=True)
        with self.assertRaises(ValueError):
            Request(request.folder, request.site,
                (replace(request.slots[0], after=(request.slots[1].name,)), *request.slots[1:]),
                request.excluded_items)

    def test_v1_handoff_and_default_packet_remain_exact(self):
        f = fixture()
        h = model.RoomRouteHandoff.create(f[0], f[1])
        expected = canonical({'schema': 'dfmcp.room-route-handoff/1',
            'policy': 'complete-original-room-and-unchanged-route-request/1',
            'room_plan': f[0].json(), 'route_review': f[1].json(),
            'route_review_digest': f[1].digest})
        self.assertEqual(h.raw, expected)
        self.assertEqual(h.digest, hashlib.sha256(b'dfmcp-room-route-handoff/1\0' + expected).hexdigest())
        value, *_ = create(f, sequence_deliveries=False)
        self.assertEqual(value['schema'], flow.SCHEMA)
        self.assertEqual(value['handoff']['schema'], model.SCHEMA)
        self.assertNotIn('request_binding', value['result'])
        self.assertNotIn('delivery_planning', value['result'])
        self.assertNotIn('request_binding', value['agent_turn']['coverage'])
        self.assertEqual(value['result']['assessment']['schema'], 'dfmcp.room-route-check/1')

    def test_v2_full_check_keeps_exact_structural_budget_boundary(self):
        f = sequencing_fixture()
        value, *_ = create(f)
        h = handoff(value)
        report = model.revalidate(h, f[2], f[3], f[4], source(f[4]))
        exact = model.revalidate(h, f[2], f[3], f[4], source(f[4]),
                                 maximum_work=report['work_units'])
        self.assertEqual(exact['status'], report['status'])
        self.assertEqual(exact['request_binding'], report['request_binding'])
        self.assertEqual(exact['work_units'], report['work_units'])
        with self.assertRaises(ValueError):
            model.revalidate(h, f[2], f[3], f[4], source(f[4]),
                             maximum_work=report['work_units'] - 1)


class DeliveryWorkflowTests(unittest.TestCase):
    def test_sequencing_unlocks_whole_room_without_changing_constraints(self):
        f = sequencing_fixture()
        fixed, *_ = create(f, sequence_deliveries=False)
        self.assertEqual(fixed['result']['status'], 'delivery_order_shortage')
        self.assertIsNone(fixed['handoff'])
        value, port, *_ = create(f)
        result = value['result']
        self.assertEqual(len(port.calls), 1)
        self.assertEqual(value['schema'], flow.SEQUENCED_SCHEMA)
        self.assertEqual(result['status'], 'ready_in_captured_model')
        self.assertEqual(result['assessment']['delivery_suffix']['status'], 'ready')
        self.assertEqual(len(result['plan']['steps']), 4)
        self.assertEqual(result['room_plan'], f[0].json())
        self.assertEqual(result['request_binding']['added_dependency_count'], 3)
        self.assertFalse(result['original_request_unchanged'])
        room, review = handoff(value).unpack()
        effective = review.unpack()[1]
        for before, after in zip(room.request().slots, effective.slots):
            old, new = before.json(), after.json()
            self.assertLessEqual(set(old.pop('after')), set(new.pop('after')))
            self.assertEqual(old, new)
        self.assertEqual([step.name for step in review.unpack()[3].ordered],
                         ['rooms.001.chair', 'rooms.002.chair', 'rooms.001.table', 'rooms.002.table'])
        for field in ('game_effect_performed', 'room_completion_proven', 'placement_gate_enforced'):
            self.assertFalse(result[field])

    def test_optimization_finds_new_assignment_and_proves_complete_cost(self):
        f = optimization_fixture()
        sequenced, *_ = create(f)
        self.assertEqual(sequenced['result']['status'], 'delivery_order_blocked')
        self.assertIsNone(sequenced['handoff'])
        value, port, *_ = create(f, minimize_delivery_cost=True, require_optimal_delivery=True)
        self.assertEqual(len(port.calls), 1)
        result = value['result']
        self.assertEqual(result['status'], 'ready_in_captured_model')
        self.assertEqual(len(result['plan']['steps']), 6)
        proof = result['allocation']['delivery_optimization']
        self.assertTrue(proof['cost_optimality_proven'])
        self.assertEqual(proof['best_complete_cost'], 13)
        self.assertEqual(proof['absolute_cost_gap'], 0)
        self.assertGreater(proof['improvements'], 0)
        self.assertTrue(value['agent_turn']['briefing']['delivery_cost_optimality_proven'])
        self.assertEqual(result['assessment']['delivery_suffix']['status'], 'ready')
        self.assertEqual(handoff(value).unpack()[0].encode(), f[0].encode())

    def test_strict_node_exhaustion_never_leaks_partial_artifacts(self):
        f = optimization_fixture()
        value, port, *_ = create(f, minimize_delivery_cost=True,
                                require_optimal_delivery=True, max_search_nodes=1)
        result = value['result']
        self.assertEqual(len(port.calls), 1)
        self.assertEqual(result['status'], 'delivery_optimization_incomplete')
        self.assertFalse(result['allocation']['delivery_optimization']['cost_optimality_proven'])
        self.assertIsNone(value['handoff'])
        self.assertIsNone(result['handoff_digest'])
        self.assertIsNone(result['plan'])
        self.assertIsNone(result['assessment'])
        self.assertEqual(result['allocation']['assignments'], [])
        self.assertEqual(result['room_plan'], f[0].json())

    def test_check_freezes_original_items_and_order_without_any_solver(self):
        f = optimization_fixture()
        value, *_ = create(f, minimize_delivery_cost=True, require_optimal_delivery=True)
        h = handoff(value)
        original = h.raw
        with patch.object(flow.fixed, 'allocate_fixed_order_routes', side_effect=AssertionError('reallocated')), \
             patch.object(flow.sequencing, 'allocate_sequenced_routes', side_effect=AssertionError('reordered')), \
             patch.object(flow.optimal, 'allocate_optimal_routes', side_effect=AssertionError('optimized')):
            checked = json.loads(flow.check(h, Authority(), cli.OfflineBudget(60000), acquire=Port(f)))
            self.assertEqual(checked['result']['status'], 'ready_in_captured_model')
            self.assertEqual(checked['result']['plan'], value['result']['plan'])
            self.assertEqual(checked['result']['request_binding'], value['result']['request_binding'])
            self.assertIsNone(checked['handoff'])
            self.assertIsNone(checked['result']['allocation'])
            port = Port(f)
            port.items = (replace(port.items[0], id=900), *port.items[1:])
            port.types = {item.id: ('bed', 'chair', 'table').index(item.kind) for item in port.items}
            missing = json.loads(flow.check(h, Authority(), cli.OfflineBudget(60000), acquire=port))
            self.assertEqual(missing['result']['status'], 'unestablished')
            self.assertIsNone(missing['result']['plan'])
            self.assertIsNone(missing['result']['assessment']['delivery_suffix'])
        self.assertEqual(h.raw, original)

    def test_optimized_items_do_not_override_blocked_original_room_geometry(self):
        f = fixture()
        port = Port(f)
        port.raw = raw_map(f[0], changes={(4, 4, 2): {'shape': 3}})
        value, *_ = create(f, port=port, minimize_delivery_cost=True, require_optimal_delivery=True)
        self.assertEqual(value['result']['allocation']['status'], 'allocated')
        self.assertTrue(value['result']['allocation']['delivery_optimization']['cost_optimality_proven'])
        self.assertEqual(value['result']['status'], 'blocked_in_captured_model')
        self.assertIsNone(value['result']['plan'])
        self.assertIsNotNone(value['handoff'])
        self.assertEqual(handoff(value).unpack()[0].encode(), f[0].encode())

    def test_options_refuse_before_acquisition_and_work_allowance_is_not_renewed(self):
        f = fixture()
        invalid = (
            {'sequence_deliveries': 1},
            {'sequence_deliveries': False, 'minimize_delivery_cost': True},
            {'require_optimal_delivery': True},
            {'max_search_nodes': 2},
            {'minimize_delivery_cost': True, 'max_search_nodes': 0},
            {'minimize_delivery_cost': True, 'max_search_nodes': 4097},
            {'minimize_delivery_cost': True, 'max_search_nodes': True},
        )
        for options in invalid:
            port = Port(f)
            with self.subTest(options=options), self.assertRaises(ValueError):
                create(f, port=port, **options)
            self.assertEqual(port.calls, [])
        budget = cli.OfflineBudget(60000)
        budget.work_steps = 300_000
        value, _, _, budget = create(f, budget=budget, minimize_delivery_cost=True)
        result = value['result']
        self.assertLess(result['structural_work_reserved'], 300_000 - flow.EXPORT_WORK)
        self.assertLessEqual(result['structural_work_units'], result['structural_work_reserved'])
        self.assertLess(budget.work_steps, flow.EXPORT_WORK)

    def test_cancellation_and_late_authority_loss_publish_no_result(self):
        authority = Authority()
        original_guard = authority.guard
        def cancel():
            original_guard()
            if authority.checks == 120:
                raise InterruptedError('cancelled fixture')
        authority.guard = cancel
        with self.assertRaises(InterruptedError):
            create(authority=authority, minimize_delivery_cost=True)
        authority = Authority()
        original_encode = flow.encode
        def revoke(value):
            raw = original_encode(value)
            authority.denied = True
            return raw
        with patch.object(flow, 'encode', side_effect=revoke), self.assertRaises(ValueError):
            create(authority=authority, minimize_delivery_cost=True)

    def test_all_32_furnishings_fit_versioned_handoff_and_response_limits(self):
        f = fixture(room_plan(dining=True, count=16))
        value, *_ = create(f, minimize_delivery_cost=True, require_optimal_delivery=True)
        self.assertEqual(value['result']['status'], 'ready_in_captured_model')
        self.assertEqual(len(value['result']['plan']['steps']), 32)
        self.assertEqual(len(value['result']['assessment']['delivery_suffix']['routes']), 32)
        self.assertLessEqual(len(handoff(value).raw), model.MAX_BYTES)
        self.assertLessEqual(len(canonical(value['result']['assessment'])), model.MAX_RESULT_BYTES)
        self.assertLessEqual(len(flow.encode(value)), flow.MAX_OUTPUT)


class DeliveryCliTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.f = sequencing_fixture()
        self.roomfile = self.root / 'room.json'
        self.roomfile.write_bytes(self.f[0].encode())

    def create_args(self):
        src = source(self.f[4])
        return ['create', '--room-plan-file', str(self.roomfile),
                '--expected-room-plan', self.f[0].digest,
                '--origin', *map(str, src.origin), '--size', *map(str, src.size)]

    def invoke(self, args, *, port=None, stdout=None):
        port = Port(self.f) if port is None else port
        stdout = io.BytesIO() if stdout is None else stdout
        with patch.object(sys, 'stdout', type('Output', (), {'buffer': stdout})()):
            status = cli.main(args, backend=lambda _: (cli.OfflineBudget(60000), Authority()), acquire=port)
        return status, stdout.getvalue(), port

    def test_create_bind_and_true_offline_inspect_keep_the_same_versioned_artifact(self):
        args = self.create_args() + ['--sequence-deliveries', '--minimize-delivery-cost',
                                    '--require-optimal-delivery', '--delivery-search-nodes', '4096']
        status, raw, port = self.invoke(args)
        self.assertEqual(status, 0)
        self.assertEqual(len(port.calls), 1)
        value = json.loads(raw)
        h = handoff(value)
        review = h.unpack()[1]
        reviewfile = self.root / 'review.json'
        reviewfile.write_bytes(review.raw)
        bind = ['bind', '--room-plan-file', str(self.roomfile),
                '--expected-room-plan', self.f[0].digest, '--review-file', str(reviewfile),
                '--expected-review', review.digest, '--emit', 'handoff']
        self.assertEqual(self.invoke(bind)[0], 2)
        status, bound, port = self.invoke(bind + ['--allow-added-dependencies'])
        self.assertEqual(status, 0)
        self.assertEqual(port.calls, [])
        self.assertEqual(bound, h.raw)
        handofffile = self.root / 'handoff.json'
        handofffile.write_bytes(bound)
        before = {p: p.read_bytes() for p in (self.roomfile, reviewfile, handofffile)}
        script = Path(cli.__file__)
        runner = ("import sys,runpy; sys.addaudithook(lambda e,a: "
                  "(_ for _ in ()).throw(RuntimeError('I/O forbidden')) "
                  "if e in ('socket.__new__','subprocess.Popen') else None); "
                  "sys.argv=sys.argv[1:]; runpy.run_path(sys.argv[0],run_name='__main__')")
        replies = []
        for seed in ('1', '7123'):
            env = {'PATH': os.environ['PATH'], 'PYTHONDONTWRITEBYTECODE': '1',
                   'PYTHONPATH': str(script.parent), 'PYTHONHASHSEED': seed}
            viewed = subprocess.run([sys.executable, '-W', 'error', '-c', runner, str(script),
                'inspect', '--handoff-file', str(handofffile), '--expected-handoff', h.digest],
                env=env, capture_output=True, timeout=20)
            self.assertEqual(viewed.returncode, 0, viewed.stderr)
            self.assertEqual(viewed.stderr, b'')
            replies.append(viewed.stdout)
            self.assertEqual(json.loads(viewed.stdout)['result']['request_binding'],
                             value['result']['request_binding'])
        self.assertEqual(replies[0], replies[1])
        self.assertEqual(before, {p: p.read_bytes() for p in before})

    def test_invalid_modes_and_check_overrides_refuse_before_backend_or_file_reads(self):
        invalid = (['--minimize-delivery-cost'], ['--require-optimal-delivery'],
                   ['--delivery-search-nodes', '2'],
                   ['--sequence-deliveries', '--minimize-delivery-cost', '--delivery-search-nodes', '0'],
                   ['--sequence-deliveries', '--minimize-delivery-cost', '--delivery-search-nodes', '4097'])
        for extra in invalid:
            output = io.BytesIO()
            with patch.object(sys, 'stdout', type('Output', (), {'buffer': output})()), \
                 patch.object(cli, 'read_file', side_effect=AssertionError('read before validation')):
                status = cli.main(self.create_args() + extra,
                    backend=lambda _: self.fail('backend before validation'))
            self.assertEqual(status, 2)
            self.assertIsNone(json.loads(output.getvalue())['result'])
        for flag in ('--sequence-deliveries', '--minimize-delivery-cost',
                     '--require-optimal-delivery', '--allow-added-dependencies'):
            output = io.BytesIO()
            with patch.object(sys, 'stdout', type('Output', (), {'buffer': output})()):
                status = cli.main(['check', '--handoff-file', 'missing',
                    '--expected-handoff', '0' * 64, flag],
                    backend=lambda _: self.fail('check override reached backend'))
            self.assertEqual(status, 2)

    def test_single_short_publication_attempt_and_ready_only_handoff_export(self):
        class Short(io.BytesIO):
            calls = 0
            def write(self, raw):
                self.calls += 1
                return super().write(raw[:7])
        output = Short()
        status, raw, port = self.invoke(self.create_args() + ['--sequence-deliveries'], stdout=output)
        self.assertEqual(status, 2)
        self.assertEqual(output.calls, 1)
        self.assertEqual(len(raw), 7)
        self.assertEqual(len(port.calls), 1)
        status, raw, _ = self.invoke(self.create_args() + ['--sequence-deliveries', '--emit', 'handoff'])
        self.assertEqual(status, 0)
        self.assertFalse(raw.endswith(b'\n'))
        h = model.RoomRouteHandoff.decode(raw, model.object_digest(raw, schema=model.SEQUENCED_SCHEMA))
        self.assertEqual(h.unpack()[0].digest, self.f[0].digest)


if __name__ == '__main__':
    unittest.main()

