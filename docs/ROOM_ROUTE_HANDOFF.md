# Original rooms with route-aware furnishings

Beads: `df-dfhack-bridge-plane-c-pic.3/.4/.5`,
`dfmcp-wp-pln01-spatial-blueprint-layout-pwd` and
`df-franken-storage-mvcc-54h.4` (remain open).

`room_route_handoff.RoomRouteHandoff` retains the complete original `RoomPlan`
and immutable route-furniture `Review` together. The child codecs remain
unchanged. Decoding regenerates the complete room and validates every route-review
field before accepting their relationship.

## Versioned request binding

The artifact has exactly five fields: `schema`, `policy`, `room_plan`,
`route_review` and `route_review_digest`. Both child objects are complete canonical
artifacts; their bytes and identities survive unchanged. No copied Boolean or
caller-written preservation assertion authorizes the binding.

| Schema | Required policy | Permitted relationship |
| --- | --- | --- |
| `dfmcp.room-route-handoff/1` | `complete-original-room-and-unchanged-route-request/1` | Byte-exact original furnishing request, including dependencies |
| `dfmcp.room-route-handoff/2` | `complete-original-room-with-added-route-dependencies/1` | Exact original furnishing constraints and dependencies, with extra precedence edges permitted |

Default `RoomRouteHandoff.create(room, review)` still creates v1. Its canonical
bytes, strict request-equality check and SHA-256 digest domain
`dfmcp-room-route-handoff/1\0` are unchanged. A sequencer-strengthened request
cannot silently acquire the v1 policy.

Pass the exact Boolean `allow_added_dependencies=True` to create a v2 artifact.
It uses the separate SHA-256 digest domain `dfmcp-room-route-handoff/2\0`.
The domain separators end in a NUL byte. Decoding checks both the selected digest
and its agreement with the artifact's exact schema/policy pair. Unknown versions,
cross-version policy substitutions and a v2 artifact hashed under the v1 domain
are refused, even if a caller recomputed the wrong hash.

The v2 binding checker regenerates the original RoomPlan and validates the
bounded effective Request. World folder, site, excluded item set, slot count,
slot order and every per-slot field except `after` must equal the original.
That includes slot identity, furnishing kind, target, material/subtype selectors,
maximum distance and maximum vertical distance. Every original dependency must
remain a direct edge; dropping an edge because it became transitively redundant
is still forbidden. Added edges pass the same bounded, acyclic dependency
validation as any furnishing request. No room subset or weakened constraint is
accepted. Geometry, exclusions, corridor intent, excavation blueprint and other
RoomPlan fields remain exact, independent of delivery reordering.

`request_binding(room, request, allow_added_dependencies=...)` derives the policy,
original/effective request digests, added-edge count,
`original_request_unchanged`, `original_dependencies_preserved` and
`original_furnishing_constraints_preserved`. Both preservation flags are true
only after complete validation; invalid input raises rather than returning a
partly positive result. A v2 handoff may legitimately contain zero extra edges
and an unchanged effective request.

The route capture must cover every original floor, doorway, corridor and required
bedroom wall, not merely furnishing targets. Region bounds are checked before
expansion; existing tile, plan and review limits remain. The combined canonical
JSON is bounded to 100 KiB and selected by a domain-separated expected digest.
Keep that digest separately. It identifies bytes, not authority or native
acquisition.

## One combined current-model check

`revalidate(handoff, candidates, native_types, raw_map, source, guard)` performs
three checks against the same supplied map/source:

1. Revalidate every retained selected item with the unchanged route-review code.
2. Assess every original room floor and separating wall in the raw map/1.5 bytes.
3. Replay the complete frozen delivery order with the unchanged suffix checker,
   treating earlier targets as blocked. No item or dependency is replaced.

For v2, the check retains the added dependencies chosen at creation and returns
`dfmcp.room-route-check/2` with a derived `request_binding`. Its evidence digest
uses `dfmcp-room-route-check/2\0`; v1 check bytes and domain remain unchanged.
`dependencies_changed: false` describes this recheck: it does not undo or replace
the creation-time order. The binding separately reports whether the retained
request differs from the original room request.

Terrain classification matches the existing whole-room condition: floors require
shape 3, walls shape 2; liquid/magma and designations contradict the condition;
occupied walls contradict it; hidden and unallocated cells are unknown. Floor
occupancy is reported, not interpreted as missing terrain. Routing separately
applies its conservative occupancy policy. At most 64 deficit rows are displayed,
but all required cells are evaluated and omitted counts remain explicit.

The top-level `plan` is nonnull only for `ready_in_captured_model`. A known
contradiction produces `blocked_in_captured_model`; otherwise missing evidence
produces `unestablished`. The nested route-review report retains its narrower
individual-route result and original-plan history. Room terrain can block a
result even when every individual route exists; sequential target removal can
block it even when terrain and all current individual routes match. A proven
minimum delivery cost does not establish room completion.

This function checks an unstarted original plan. It does not authenticate a
placed prefix, resolve outstanding effects, create room assignments, prove
construction complete or reserve items. Current acquisition and authority are
the caller's responsibility. No temporal stability or live hauling safety follows
from one capture. Separate room-backed durable batch initialization and execution
can retain either version; [ROOM_ROUTE_BATCH.md](ROOM_ROUTE_BATCH.md) governs
private custody, authenticated prefixes and native preparation/commit gates.
Accepting a handoff into this pure check does not start a batch.

One structural allowance covers original decoding, region checks, all individual
routes, terrain assessment, complete delivery replay, v2 binding derivation and
publication. Work exhaustion or caller cancellation raises without returning
partial success. Complete results are bounded to 128 KiB rather than omitting an
original room.

## Component verification and evidence limits

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -W error \
  -m unittest test_room_route_handoff test_room_route_delivery -v
```

All 30 tests in this focused command pass, zero skips: 15 original component
regressions and 15 delivery-mode regressions. The original cases exercise four
rotations, all 32 furnishings,
omitted geometry, changed constraints, sequential blockage, missing original
items, source changes, every prefix and single-byte corruption of a handoff,
rehashed false claims, exact work limits and callback interruption points.
The additional delivery regressions cover both digest domains and policies,
exact v1 bytes, removed original edges, changed per-slot constraints, full-room
preservation, explicit offline binding and frozen v2 rechecks. They reuse the
complete existing compiler, allocator, sequencer, optimizer, review codec and
suffix implementation.

Inputs are independently encoded synthetic maps and supplied candidate facts,
not a real DFHack inventory. These components establish no native TCP, game,
SDK/plugin, Rust/MCP, private-parent batch or full-workspace qualification.
Production admission is unchanged.
