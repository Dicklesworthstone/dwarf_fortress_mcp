# Preserve a complete room intent through native furnishing

The furniture development server accepts a bounded room request containing
required floor cells, required wall cells, the complete existing furniture
request and, in version 2, a declared entrance. It allocates or validates all
furnishings from one fresh operations/1.4 capture and retains the original
geometry, every allocation constraint and the optional access goal before any
placement. These become the fixed objective for subsequent joint monitoring.

This is an explicitly unadmitted development extension of the existing eleven
MCP tools. It introduces no native method or mutation protocol. Configure the
server and private placement/batch files as described in
[the furniture MCP guide](BUILD_PLACEMENT_MCP.md).

## Open with the complete declared intent

Pass this JSON string as `room_request` to `fortress.open_session`:

```json
{
  "schema": "dfmcp.room-construction-request/1",
  "terrain": {
    "region": {"origin": [14, 14, 2], "size": [5, 4, 1]},
    "floors": [[15, 15, 2], [16, 15, 2], [17, 15, 2], [16, 16, 2]],
    "walls": [[14, 15, 2], [18, 15, 2], [16, 14, 2]]
  },
  "furniture": {
    "schema": "dfmcp.furniture-request/1",
    "world_folder": "region1",
    "site": 2,
    "slots": [
      {"name": "bed", "kind": "bed", "target": [15, 15, 2]},
      {"name": "chair", "kind": "chair", "target": [16, 15, 2],
       "material": [419, -1], "max_distance": 100, "after": ["bed"]},
      {"name": "table", "kind": "table", "target": [17, 15, 2],
       "after": ["chair"]}
    ],
    "excluded_items": [123]
  }
}
```

Coordinates, native material values and fortress identity above are illustrative.
The version 1 outer request has exactly `schema`, `terrain` and `furniture`;
each nested terrain object is closed. Duplicate keys, floating-point coordinates, unknown
fields, repeated coordinates and overlapping floor/wall requirements are
refused. The complete input is limited to 128 KiB and nesting depth 16. The
nested furniture object passes the existing strict decoder with its original
bytes, so duplicate fields or noninteger IDs cannot disappear during projection.

### Retain an entrance and the finished access requirement

Use `dfmcp.room-construction-request/2` to require access in the original goal.
Its closed outer object requires the same three fields plus `entrance`, an
integer `[x,y,z]` coordinate. The entrance must be a declared required floor,
on the room's level and outside every furniture target. Declare all connecting
floor cells; the access model never traverses undeclared cells.

For example, change the request above to version 2, add
`"entrance": [16, 16, 2]`, and add `[15, 16, 2]` and `[17, 16, 2]` to
`terrain.floors`. This leaves a declared corridor alongside all three targets
after the furniture occupies those targets. Version 2 without an entrance,
version 1 with an entrance, and explicit `null` are refused. Version 1 retains
its original terrain-and-furniture semantics and exact canonical identity.

The complete closed input schema is
[`mcp_room_construction_v2.json`](../schemas/mcp_room_construction_v2.json);
`fortress.query` with `{"mode":"schema"}` also returns it under
`room_intake.access_input_schema`. Runtime validation additionally checks
duplicate fields, integer wire syntax, mask geometry, dependencies and the
entrance's relationship to the complete target set.

### Preserve a selected spatial plan

Supply `room_request` alone for a new geometric allocation. To keep the exact
items and order from a [spatial allocation](FURNITURE_ROUTE_ALLOCATION_MCP.md),
pass its `plan` as the JSON string `furniture_plan` and place its effective
`request` inside `room_request.furniture`. For example, given the declared
terrain above and a successful result for those same targets, use

```python
arguments = {
    "furniture_plan": json.dumps(allocation["plan"]),
    "room_request": json.dumps({
        "schema": "dfmcp.room-construction-request/1",
        "terrain": terrain,
        "furniture": allocation["request"],
    }),
}
```

For a spatial result with `room_entrance`, pass the returned
`allocation["room_request"]` verbatim instead of reconstructing version 1:
it already contains version 2, the normalized effective request and the original
entrance. The fixed path checks the complete slot correspondence, dependencies
and exclusions before native contact. Fresh inventory must qualify every selected
item. Failure refuses the entire pair without substitution or a shortage
claim. Geometry, constraints and exact order survive reopening and remain
available for joint monitoring. Route evidence grants no placement authority.
Omit `selection` and `furniture_request` with either room input mode.
Omit all four inputs when reopening existing custody.
Clock-configured and monitor-only recovery profiles refuse new intent inputs.

The region has exactly one z-level, at most 4,096 cells and side lengths no
greater than 128. Required floors must be nonempty. All selected coordinates lie
inside the region, floor and wall sets are disjoint, and every requested
furniture target must be a required floor. Cells in neither set make no terrain
condition claim. The complete region must fit the operator's scope and the native
map dimensions returned by placement bootstrap.

The full furniture request retains its 1..32 slots, exact optional material and
subtype constraints, distance ceilings, dependencies and exclusions. Existing
allocation feasibility and current-authority checks apply to the whole request.
An allocation shortage returns the complete declared room and shortage evidence,
opens no session and creates no partial batch.

## Retain the same identity through placement and recovery

Version 1 intake stores a `DFMFBD03` batch with a `DFMRIN01` room intent.
Version 2 stores `DFMFBD04` with `DFMRIN02`. Both retain the full furniture
request once through the existing allocation handoff. The new generation adds
the exact twelve-byte entrance after canonical terrain; decoding reconstructs
the complete original room from the same retained request. A change to geometry
or entrance produces a different batch identity and different original placement
keys, even if every selected item and furniture target is unchanged.

Existing `DFMFBD01` exact-item, `DFMFBD02` allocation-backed and `DFMFBD03`
version 1 room batches keep their original bytes, digest domains and keys.
They cannot acquire geometry or an entrance retrospectively on reopen. A changed request cannot replace
an existing room-backed parent. The original definition survives stop, offline
inspection and reopening under the existing private-file custody rules.

Continue with the same explicit prepare, review, commit and reconcile workflow
used for furniture batches. Every placement still requires current native
evidence and all existing construction policy checks. Room intake neither
prepares a placement nor advances game time.

`result.batch.room` reports the full retained furniture request, its digest, the
room intent digest, the exact region and both complete terrain masks. The mask
encoding is `x-fastest-row-major-lsb0-hex`: flatten the region with x changing
fastest; cell `i` uses bit `i % 8` of byte `i / 8`. Each mask has exactly
`ceil(region volume / 8)` bytes and unused high bits are zero. The projection
contains every selected cell without expanding thousands of coordinate rows.
For version 2, the room projection uses `dfmcp.room-intent/2`, includes
`entrance`, `access_required=true` and the fixed access policy, and reports
`access_observed=false` at intake. The complete projected result is reserved
before new custody is created.

Canonical terrain is bounded by 1,058 bytes. The standalone version 2 room
intent is bounded by 17,470 bytes and its combined batch definition by 43,110
bytes; version 1 retains its respective 17,458-byte and 43,098-byte bounds.
Maximum canonical definitions remain inside the unchanged 64 KiB parent store
and existing complete construction-origin bound. Complete MCP responses have a
separate 64 KiB limit. The individual 32-slot and 48-byte name limits do not
guarantee that their largest combination fits with all retained intent and
assessment evidence; later monitor creation can refuse that combination before
creating monitor custody.

## Evidence scope

Intake reads furniture inventory and preserves declared geometry. It does not
observe terrain or establish room completion. A native `Placed` receipt proves
the recorded placement outcome; ordinary furniture completion concerns the
original furnishings and does not prove all retained room terrain requirements.
The explicit room projection keeps those distinctions visible.

This narrow Rust request generation is separate from the Python `RoomPlan`
format. It does not import or discard that format's routing fields, compile a
layout, designate terrain, create a native room assignment, prove pathfinding or
certify structural safety. The owning bridge beads remain in progress pending
their broader functionality and qualification work.

Focused checks exercise canonical masks, complete 32-slot requests, the 4,096-cell
bound, constraint retention, original keys, exact legacy compatibility, shortage
behavior and real private-parent reopening. See
[implementation status](../IMPLEMENTATION_STATUS.md) for the exact executed
component evidence and the remaining runtime/native/live qualification limits.

## Check the complete original room after placement

After every original furnishing has a resolved Placed receipt, the
[joint room completion workflow](ROOM_COMPLETION_MCP.md) can inspect the retained
terrain and all furnishings in one sampled stability window. For version 2,
the same sample must also establish every target's approach from the retained
entrance after all targets are removed from the traversable set. A blocked
entrance or unreachable target withdraws unfinished stability. Its separate
operator-configured journal preserves the fixed original objective and recovery
identity. Ordinary furniture completion and clock receipts retain their own
meanings; neither alone proves the joint room condition.

## Create missing terrain without dropping the original

Use the [original-room excavation workflow](ROOM_EXCAVATION_MCP.md) when floors
are still walls or furniture stock is not ready. The spatial room-excavation
query assesses the full request, derives an exact residual, and exports a pair
that the existing dig owner retains through restart. The original room can then
be retrieved unchanged for fresh terrain review and this same furnishing intake.
The [Python room exporter](ROOM_FURNITURE_EXPORT.md) also now produces this native
request directly after whole-room terrain completion and a fresh map check.
