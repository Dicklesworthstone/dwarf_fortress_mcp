# JSON Schemas

`dfmcp.schema.json` is the phase-zero design contract for the 11-tool narrow waist. The per-tool
files are convenience entry points that reference the shared definitions. They are strict by
default: unknown top-level mutation fields are rejected, authority and digest fields are never
defaulted, and recursive values are bounded by runtime budgets in addition to schema limits.

These schemas describe the intended protocol and support review/example validation. They do not
claim that a live MCP server is implemented yet.

`lab_query_comparison.schema.json` describes the decoded `mode` string for the
default laboratory runtime's `query_changes` operation. It references the
existing entity-selection definitions in `mcp_query_v1.json` (`urn:dfmcp:query:1`)
and is also discoverable at `query.input.schema.json#/$defs/laboratory_query_changes`.
Its exact retained hashes, current authority and epoch checks, distinct-source
work budget and complete-page behavior are documented in
[`LAB_QUERY_COMPARISON.md`](../docs/LAB_QUERY_COMPARISON.md). This runtime mode
does not change the phase-zero root envelope or add a top-level tool.

`lab_query_baselines.schema.json` describes the decoded `mode` string for the
default laboratory's `temporal` baseline lifecycle: capture, changes, list and
explicit release. It reuses the same `mcp_query_v1.json` selection and anchor
definitions and is discoverable at
`query.input.schema.json#/$defs/laboratory_query_baselines`. Session ownership,
exclusive deadlines, restore invalidation, complete publication and bounded
process-local retention are documented in
[`LAB_QUERY_BASELINES.md`](../docs/LAB_QUERY_BASELINES.md). These operations add
neither a root tool envelope nor a native protocol, watch or durability claim.

`lab_query_watches.schema.json` describes the `temporal` watch lifecycle in the
same laboratory mode string: registration, explicit single or atomic batch
polling, listing, cancellation and terminal release. Its closed laboratory
condition definition is shared by `lab_condition_evaluation.schema.json`, the
stateless `structured` preflight wrapper at current or exact retained snapshots.
The corresponding convenience definitions are
`query.input.schema.json#/$defs/laboratory_query_watches` and
`query.input.schema.json#/$defs/laboratory_condition_evaluation`.
Source qualification, explicit sampling, three-valued conditions, catalog
discovery and complete precommit publication are documented in
[`LAB_CONDITION_WATCHES.md`](../docs/LAB_CONDITION_WATCHES.md). These operations
add no native protocol, detached work, implicit clock control or durable watch
claim.


`lab_connected_room_site.schema.json` describes the decoded laboratory Plan
blueprint `site_connected_room` versions 1 and 2. Both bound the origin grid to
sixteen candidates and retain the complete ordinary connected-room source.
Version 1 chooses the first feasible origin. Version 2 compares every feasible
origin by distinct new room/access excavation, route length and canonical y/x;
it refuses incomplete searches instead of publishing a partial optimum. Selection,
current authority, source and output budgets, separately reviewed effects and
fixed-source continuation are described in
[`LAB_CONNECTED_ROOM_ACCESS.md`](../docs/LAB_CONNECTED_ROOM_ACCESS.md#find-a-feasible-connected-room-site).
The request adds no tool, native protocol or live compatibility claim.
