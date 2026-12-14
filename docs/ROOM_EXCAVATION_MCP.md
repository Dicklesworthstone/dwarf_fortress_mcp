# Plan and retain original-room excavation through MCP

The existing spatial query and dig-control tools can now carry one complete
native room request through the missing excavation. Furniture stock is not a
prerequisite for surveying the room. The dig parent retains every original
floor, wall, furnishing constraint and optional entrance through restart, so
later furnishing can use the same goal without reconstructing it.

These are explicitly unadmitted development paths. They preserve the existing
eleven tools and native protocols. The original room request is the closed
`dfmcp.room-construction-request/1` or `/2` described in
[room construction](ROOM_CONSTRUCTION_MCP.md). The
[completed Python room exporter](ROOM_FURNITURE_EXPORT.md) also produces that
same intake format; its pure converter can project an original RoomPlan without
acquiring terrain or furniture.

## Survey before furniture is available

In an existing spatial/1.6 or spatial/1.8 session, use `fortress.query` with:

```python
query = {
    "schema": "dfmcp.query/1",
    "expected_anchor": current_anchor,
    "query": {
        "kind": "room_excavation",
        "room_request": json.dumps(original_room_request),
        "max_work": 1_000_000,
    },
}
```

`room_request` is a JSON string so the shared strict intake decoder can detect
duplicate fields and noninteger coordinates before any projection. The entire
query remains within the existing 64 KiB input bound. Current source checks,
complete result and active-work reservations, cancellation and the original
wall deadline all apply. Schema discovery includes the closed query definition.
The initial profile supports current published captures; it does not add this
query to the historical-query allowlist.

The query reuses the exact composite source digest already bound to the
published capture. Before computing the separate map digest it admits source
entities, conservative encoding memory and minimum assessment work. The shared
`max_work` includes `source_work_units` (64 plus the captured map cell count)
and `assessment_work_units`; `work_units` is their sum. Source and result byte
allowances stay separate so packet framing does not accidentally remove the
map analysis allowance. Neither helper renews the foreground deadline.

The spatial capture must include the complete declared room and the full
three-dimensional one-cell halos of any remaining dig targets. Open a suitable
capture region including the level above and below; unknown halo cells block
the proposal. The original room itself still has exactly one required level.

The response always retains the complete normalized `room_request`, its binary
native room-intent digest, source identity and original terrain assessment.
It also reports current entrance access when required, the exact residual mask,
blocker totals and bounded diagnostics. No successful subset is exported.

| Result | Next step |
| --- | --- |
| `excavation_proposed`, with `dig_request_available=true` | Review and import the complete `dig_request` into the configured dig owner. |
| `terrain_shapes_satisfied_at_sample` | No residual exists. Inspect current access and furnishing prerequisites using the same original room. |
| `blocked` | Inspect the reported original requirement, halo or capacity issue, then reacquire and reassess. No dig request is returned. |
| `dig_intake_capacity_exceeded` | The complete original and residual exceed the dig host's export allowance. The assessment and original remain available, but no unusable dig request is advertised. |

A valid residual contains only remaining observed wall cells that are required
floors. Already-dug floors and required walls are excluded. Full observed halo
checks and the existing 32-part, 512-target, 1024-cell residual enclosure and
128-native-region bounds apply. The [adapter contract](ROOM_RESIDUAL_EXCAVATION_RUST.md)
describes classification, deterministic exact cover and shared work accounting.
Output overflow refuses the complete response instead of dropping constraints.

## Publish the original room with its exact residual

Configure and open the existing [dig-control blueprint workflow](DIG_BLUEPRINT_MCP.md).
Pass the returned object serialized as the existing `blueprint` argument:

```python
arguments = {
    "session_id": dig_session_id,
    "blueprint": json.dumps(survey_result["dig_request"]),
}
```

The closed wrapper is `dfmcp.room-excavation-request/1` with two JSON-string
fields: `room_request` and `blueprint`. Its schema is available in the dig
server's existing schema query under `room_excavation_input_schema`.

This wrapper carries the declared original and selected residual, not raw
survey evidence, a native eligibility witness or mutation authority. Intake
validates that every residual target is an original required floor. The native
bootstrap independently binds the configured fortress, source, dimensions and
journal, and validates the complete original room against that scope. The new
parent generation binds the entire room into every deterministic child key.
The same residual paired with a different entrance or furniture constraint is
a different original project.

Before native contact, intake reserves the full original request and blueprint
for later export: their combined normalized JSON plus 16 KiB of packet reserve
must fit the existing 32 KiB response bound. Some individually valid maximum
room requests therefore refuse this composed path. They are never reduced to
fit. The outer input is capped at 160 KiB, while its nested inputs retain their
128 KiB room and 16 KiB blueprint caps.

Survey and intake use the same complete-export check. If that check fails,
`assessment_status` preserves the terrain planner's conclusion and
`dig_intake_blocker` reports the required and maximum JSON bytes. The result
retains the entire original and never drops requirements to make the wrapper
fit. `dig_request_available` is true only when the complete wrapper passes this
shared capacity check.

Publication does not designate terrain. Continue with the same separate fresh
observation, explicit review, commit and original-key reconciliation for each
child. Current native policy and checkpoint rules remain in force. A stopped,
refused or uncertain prefix cannot be skipped; reopening restores no old review
seal or dispatch permit. An existing parent refuses a changed or removed room,
including an attempt to replace it with the same residual as a plain blueprint.

## Recover and continue the whole original room

The ordinary blueprint progress includes a bounded `room` summary containing
the original digest, entrance and complete floor/wall/furnishing counts. Use the
existing local query to retrieve the full request after restart:

```json
{"mode":"blueprint_layout","blueprint_id":"<original blueprint id>"}
```

For a room-backed parent, `result.room_request` is the complete original native
request. It is available with original private-file custody and Query authority,
including an offline reopening after the native source has disappeared.
Legacy blueprint results retain their original layout-only shape.

Reassess that exact request against a fresh spatial capture after excavation.
Then use it for the existing native room intake and complete exact furniture
allocation. Shortages still return the existing full shortage diagnostics; this
increment does not automatically create production orders. Successful placement
continues into the existing joint terrain/furnishing/access completion monitor.

`all_designated` remains historical designation evidence. The optional blueprint
monitor checks only the selected excavation footprint; it cannot prove the
original walls, already-dug floors, furniture or entrance condition. Neither
result proves a finished room. This increment retains the full goal across the
stages; it does not introduce an automatic combined excavation/production/
furnishing controller, native room assignment or a new live admission.

Focused tests exercise the actual planner, strict codecs, native dig parent,
MCP handlers, simulated native peers and original-key recovery. See
[implementation status](../IMPLEMENTATION_STATUS.md) for executed counts and
qualification limits (df-room-native-handoff-6e3).
