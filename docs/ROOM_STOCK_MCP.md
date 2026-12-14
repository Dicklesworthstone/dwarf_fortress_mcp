# Produce missing furniture for an original room

The current-state, read-only `room_stock` query in the unadmitted spatial/1.6
and spatial/1.8 development servers connects a complete original room to the
existing native finite `stock_targets` planner. It creates no order, reservation,
labor assignment, native owner or completion credit.

## Request

Retain the exact original returned by `room_excavation`, recovered from a dig
parent's `blueprint_layout`, or exported by the room converter. Serialize it as
the `room_request` string:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "room_stock",
    "room_request": "<serialized complete original room>",
    "max_work": 1000000,
    "production": {
      "expected_observation": "<current native citizen observation seal>",
      "units": ["101"],
      "assign_labor": false,
      "deadline_tick": 1120,
      "poll_interval_ticks": 5,
      "stable_samples": 2,
      "max_order_amount": 100
    }
  }
}
```

Choose an actual future deadline within one game year of the current tick,
allowing time for every stability sample. Obtain the citizen observation seal
from the native production/workforce session; a spatial anchor or inventory
fingerprint is not that seal.

Omit `production` to inspect shortages and targets without choosing workers or
timing. Explicit null, unknown fields, duplicate/malformed worker IDs and
invalid timing are rejected. The query never selects workers or silently
enables carpentry. `assign_labor` defaults to false. See the
[closed input schema](../schemas/mcp_room_stock_v1.json).

Both original room generations use the shared strict decoder. Every floor,
wall, entrance, furniture constraint, exclusion and dependency is retained.
Separate room, slot, site or terrain overrides are forbidden. The original
world and site must match the current source.

### Start directly from a room recipe

For a new original, replace `room_request` with `world_folder`, `site` and a
closed `room_layout`. The same four recipes used by excavation are supported:
`bedroom_cluster`, `office_cluster`, `dormitory` and `dining_pairs`.

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "room_stock",
    "world_folder": "region1",
    "site": 2,
    "room_layout": {
      "origin": [10, 10, 2],
      "template": {"kind": "dining_pairs", "table_count": 3, "columns": 2}
    },
    "excluded_items": [],
    "max_work": 1000000
  }
}
```

The result includes the complete compiled `room_request` and recipe evidence.
Recipe compilation and stock assessment consume one cumulative `max_work`.
Optional `production` has the same explicit worker and timing requirements in
both input forms. A recipe cannot be mixed with an existing original or used
to replace its constraints. Retain the returned original for excavation,
production and later exact delivery. Recipe geometry does not establish that
terrain is ready; this inventory query can run before excavation.

## Matching and finite targets

Each required kind first uses the shared native `available_furniture` census.
Contained, held, attached or otherwise unavailable items do not become supply.
Maximum distinct matching then applies the original exclusions, material,
subtype, same-level position and distance limits. Each item fills at most one
slot. Original delivery dependencies are retained for the later route planner.

| Row field | Meaning |
| --- | --- |
| `required_slots` | Original slots of this kind |
| `available_units` | Complete native available inventory before room exclusions and distance limits |
| `maximum_assignable` | Maximum distinct original slots filled by compatible current items |
| `additional_needed` | Required slots minus maximum assignable |
| `minimum_stack_units` | Complete available inventory plus additional needed |

For example, three available beds may include one excluded and one distant bed.
A two-bed room can use only the remaining bed. The shortage is one and the
finite stock target is four. Setting the target to two would let the native
planner conclude incorrectly that no production was needed.

Only positive shortages become targets for wooden beds, chairs and tables.
The proposal is complete or withheld; blocked assessments export no successful
subset. A deficient kind with explicit material/subtype constraints is blocked
because the wooden recipe cannot guarantee them. A fully supplied constrained
kind does not prevent an unrelated unconstrained shortage proposal.

An unpaused source, matching production job (including suspended jobs),
unknown-output reaction, or finite order cap below the increment also blocks
the complete proposal. Native queue, worker, workshop and input prerequisites
still require independent native checks.

## Cross-plugin inventory identity

Spatial and native operations plugins have independent bridge generations.
The result distinguishes three identities:

- `source_digest`: enclosing spatial source.
- `inventory_source_digest`: embedded operations/1.3 source, including the
  spatial plugin's generation; diagnostic rather than a cross-plugin pin.
- `inventory_census_digest`: complete canonical operations/1.3 payload plus
  DF/DFHack versions in the separate `dfmcp-operations-census-1.3` domain,
  excluding only the plugin-local bridge generation.

The proposal uses `expected_inventory_census_digest`. Initial native Plan
independently reacquires and qualifies its census, then checks that expectation
before sizing amounts, preparing inputs, or publishing a no-work watch/effect
original. Tick, pause, world/site, versions, counters, jobs, buildings, items
and attachments must agree. Native source identity, citizen seal, admission,
entity generations and effect ownership remain independent and authoritative.
The older `expected_inventory_source_digest` keeps its same-plugin semantics.
See [native inventory guards](STOCK_TARGET_SOURCE_GUARD.md).

## Continue through native review

When `production_request_available` is true, serialize `production_request`
as the `request` argument of a separate `fortress.plan` call in the combined
native production/workforce development server. The query checks that object
with the real `StockTargetsRequest` parser. Review and confirm the resulting
native plan through its existing workflow; the spatial server remains read-only.

`production_status` is `worker_selection_required` when targets exist without
a selection, `ready_for_separate_review` when a request is available, `blocked`
when a complete proposal is withheld, or `not_needed` when all slots can be
matched. These statuses do not claim room completion.

After production or any source change, observe again and pass the unchanged
original to `furniture_route_allocation` with `sequence_deliveries: true` and
the same world/site. It checks actual items, terrain, routes, ordering and
whole-room access before fresh native placement review. Stock completion
cannot prove delivery, placement or the original room.

## Bounds and evidence

Current Query authority, complete source admission, cooperative cancellation,
one work/deadline allowance and the complete native operations/1.3 size limits
apply before hashing and matching. An oversized paged inventory cannot produce
a misleading native pin. Source analysis and response publishing have separate
bounds. The entire result, original and handoff must fit; no truncated success
is returned.

This query performs zero native captures. It proves no terrain/routes, future
output compatibility, native eligibility, production attribution or room
completion and grants no mutation authority. Automatic stage execution, live
DFHack qualification and production admission remain separate work. See the
current [validation scope](../IMPLEMENTATION_STATUS.md).

Use [room_plan](ROOM_PLAN_MCP.md) when the next preparation stage is unknown.
It checks terrain and existing or pending placement before considering stock,
then reuses this finite handoff or the complete original's delivery analysis.
Each selected native action still requires separate review.
