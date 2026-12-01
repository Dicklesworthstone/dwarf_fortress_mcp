"""Sequenced whole rooms retain their exact delivery order through real custody.

The room compiler, sequencer, review codecs, private batch/child journals,
placement coordinator and route/room gates execute. Native placement and the
construction-prefix observation are the existing explicit test ports. These
checks do not establish DFHack or live hauling behavior.
"""
from __future__ import annotations

from contextlib import ExitStack
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import build_placement_client as placement
import build_placement_rpc as native
from furniture_allocation import Candidate
from furniture_plan import canonical
import room_route_handoff as handoffs
import route_furniture_batch as runtime
import route_furniture_batch_store as stores
import route_furniture_fixed_order as fixed
import route_furniture_review as reviews
from route_furniture_sequence import allocate_sequenced_routes
from test_room_route_batch import Acquisition, ENV, Game, capture
from test_room_route_frontier import fixture


def sequenced_room():
    _, room, _, source, raw = fixture(dining=True, count=2)
    request = room.request()
    # Both chairs start on the first chair's target. Delivering that chair
    # first strands the second item in the target-removal model. The original
    # room still requires each chair to precede its matching table.
    chair_source = request.slots[0].target
    candidates = tuple(Candidate(100 + index, slot.kind,
        chair_source if slot.kind == 'chair' else slot.target, (419, -1), -1)
        for index, slot in enumerate(request.slots))
    native_types = {item.id: ('bed', 'chair', 'table').index(item.kind) for item in candidates}
    effective, allocation = allocate_sequenced_routes(request, candidates, raw)
    review = reviews.create(effective, allocation, source, native_types)
    handoff = handoffs.RoomRouteHandoff.create(room, review, allow_added_dependencies=True)
    return handoff, room, review, source, raw, candidates, allocation


class SequencedRoomBatchTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name) / 'batch'
        self.path.mkdir(mode=0o700)
        (self.handoff, self.room, self.review, self.source, self.raw,
         self.candidates, self.allocation) = sequenced_room()
        self.before = capture(self.review, self.room)
        self.manifest = native.Manifest(11, 'df', 'dfhack')
        self.stack = ExitStack()
        self.addCleanup(self.stack.close)
        self.stack.enter_context(patch.dict(os.environ, ENV, clear=True))
        self.authority = runtime.Authority.load(True)
        self.game = Game(self.review, self.room)
        self.stack.enter_context(patch.object(native, 'Client', self.game.client))
        self.stack.enter_context(patch.object(placement, 'Client', self.game.client))

    def create(self, handoff=None):
        return stores.Batch(str(self.path), None, runtime.Budget(60000), writable=True,
            initial=(self.handoff if handoff is None else handoff, self.manifest, self.before))

    def test_complete_reordered_room_executes_across_reopens_without_reallocation(self):
        _, old = fixed.allocate_fixed_order_routes(self.room.request(), self.candidates, self.raw)
        self.assertNotEqual(old['status'], 'allocated')
        self.assertEqual(self.allocation['delivery_sequence']['status'], 'reordered')
        expected_order = ('rooms.002.chair', 'rooms.001.chair',
                          'rooms.001.table', 'rooms.002.table')
        self.assertEqual(tuple(s.name for s in self.review.unpack()[3].ordered), expected_order)
        with self.create() as owner:
            identity = owner.id
            definition = owner.files['batch.json'].raw
        for index, name in enumerate(expected_order):
            with stores.Batch(str(self.path), identity, runtime.Budget(60000), writable=True) as owner:
                self.game.batch = owner
                self.assertEqual(owner.files['batch.json'].raw, definition)
                self.assertEqual(owner.room_handoff.raw, self.handoff.raw)
                self.assertFalse(owner.audit()['room_constraints_checked_this_call'])
                self.assertEqual(owner.plan.ordered[index].name, name)
                acquisition = Acquisition(self.room)
                reviewed = runtime.review_step(owner, self.authority, acquisition)
                self.assertEqual(reviewed['route_frontier']['status'], 'ready')
                state = runtime.advance(owner, reviewed['expected_plan'],
                    reviewed['confirm_review'], self.authority, acquisition)
                self.assertEqual(state['placed'], index + 1)
                self.assertEqual(state['original_room_plan'], self.room.json())
                self.assertEqual(state['room_handoff_digest'], self.handoff.digest)
                self.assertEqual(self.game.calls.count('commit'), index + 1)
                self.assertEqual(self.game.calls.count('prepare'), index + 1)
        with stores.Batch(str(self.path), identity, runtime.Budget(60000)) as owner:
            self.assertEqual(owner.audit()['placed'], 4)
            self.assertEqual(owner.review.raw, self.review.raw)
            self.assertEqual(owner.request.json(), self.review.unpack()[1].json())
            self.assertNotEqual(owner.request.json(), self.room.request().json())

    def test_lost_reply_recovers_the_same_reordered_first_step_without_source_reads(self):
        with self.create() as owner:
            self.game.batch = owner
            acquisition = Acquisition(self.room)
            reviewed = runtime.review_step(owner, self.authority, acquisition)
            self.game.lose_commit = True
            with self.assertRaises(ConnectionError):
                runtime.advance(owner, reviewed['expected_plan'], reviewed['confirm_review'],
                    self.authority, acquisition)
            identity = owner.id
            key = owner.key(owner.plan.ordered[0])
        with stores.Batch(str(self.path), identity, runtime.Budget(60000), writable=True) as owner:
            self.assertEqual(owner.key(owner.plan.ordered[0]), key)
            self.assertEqual(owner.plan.ordered[0].name, 'rooms.002.chair')
            with patch.dict(os.environ, {native.OPT_IN: '1', native.TOKEN: 'b' * 32}, clear=True):
                state = runtime.recover(owner, owner.plan.ordered[0].name, native.Authority.load())
            self.assertEqual(state['placed'], 1)
            self.assertEqual(state['room_handoff_digest'], self.handoff.digest)
            self.assertFalse(state['room_constraints_checked_this_call'])
            self.assertEqual(acquisition.calls, 3)
            self.assertEqual(self.game.calls.count('prepare'), 1)
            self.assertEqual(self.game.calls.count('commit'), 1)

    def test_resequencing_does_not_weaken_room_gate_after_durable_dispatch(self):
        with self.create() as owner:
            self.game.batch = owner
            acquisition = Acquisition(self.room)
            reviewed = runtime.review_step(owner, self.authority, acquisition)
            floor = next(p for p, shape in handoffs._requirements(self.room.json(), lambda: None).items()
                         if shape == 3 and p not in {s.target for s in owner.plan.steps})
            def change_floor(_plan):
                acquisition.changes[floor] = {1: 2}
            self.game.before_prepare = change_floor
            with self.assertRaises(ValueError):
                runtime.advance(owner, reviewed['expected_plan'], reviewed['confirm_review'],
                    self.authority, acquisition)
            self.assertEqual(self.game.calls.count('prepare'), 1)
            self.assertEqual(self.game.calls.count('commit'), 0)
            child = owner.effects.get(owner.key(owner.plan.ordered[0]))
            self.assertTrue(child.state.dispatched)
            self.assertTrue(child.state.pending)
            self.assertEqual(owner.room_handoff.raw, self.handoff.raw)

    def test_downgraded_or_cross_policy_handoff_refuses_before_batch_creation(self):
        for schema, policy in ((handoffs.SCHEMA, handoffs.POLICY),
                               (handoffs.SEQUENCED_SCHEMA, handoffs.POLICY),
                               (handoffs.SCHEMA, handoffs.SEQUENCED_POLICY)):
            value = json.loads(self.handoff.raw)
            value.update(schema=schema, policy=policy)
            raw = canonical(value)
            malformed = handoffs.RoomRouteHandoff(raw, handoffs.object_digest(raw, schema=schema))
            with self.assertRaises(ValueError):
                self.create(malformed)
            self.assertEqual(list(self.path.iterdir()), [])
        self.assertEqual(self.game.calls, [])


if __name__ == '__main__':
    unittest.main()
