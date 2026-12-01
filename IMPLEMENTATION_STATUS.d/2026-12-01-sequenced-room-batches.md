# Retain sequenced rooms through durable execution

Owner: `df-dfhack-bridge-plane-c-pic.4` (remains in progress).

An explicit `dfmcp.room-route-handoff/2` joins the complete original RoomPlan to
a route review whose only request changes are added delivery dependencies.
Every original dependency, slot, target, selector, exclusion and distance limit
remains binding. The full original room is regenerated on decode; schema,
policy and digest domain must agree. Default v1 envelopes, strict equality,
digest domains and current-check packets retain their original bytes.

`RoomRouteHandoff.create(..., allow_added_dependencies=True)` enables this
policy for already selected sequenced or optimized route reviews. Rechecking
retains the exact review, selected items and effective order. It cannot allocate,
resequence or replace a missing original item.

The existing room-backed batch already retains the entire versioned handoff.
Its initialization, reopen and frontier gates now accept the validated v2 parent
through that decoder, preserving the original child keys and whole-room checks.
The outer batch schema remains unchanged. Old handoff readers reject v2; no
migration, downgraded identity or retry after uncertainty is introduced.

## Executed evidence

~~~sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -W error -m unittest \
  test_room_route_handoff test_room_route_frontier \
  test_room_route_batch test_room_route_sequenced_batch -v
~~~

All 60 tests pass with no skips: 15 handoff, 15 frontier, 26 existing batch and
4 new sequenced-parent integration tests. The new cases complete a four-item
room stranded by fixed order, reopen before each delivery, recover a lost commit
reply with the original key and build-only authority, reject a room change after
durable dispatch, and refuse cross-policy/downgraded parents before creating
private files. The real journals, synchronization, placement coordinator, codecs,
route checks and room gate execute with explicit native/acquisition ports.

Independent source review confirms v1 compatibility and that v2 can only add
dependency edges. Native/SDK, live construction, Rust/MCP and full-workspace
qualification remain separate; these tests do not establish any of them.

See [versioned handoffs](../docs/ROOM_ROUTE_HANDOFF.md) and
[durable execution](../docs/ROOM_ROUTE_BATCH.md).
