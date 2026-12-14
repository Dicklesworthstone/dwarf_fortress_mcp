# Prepare a complete room from one current observation

The read-only `room_plan` query in the unadmitted spatial/1.6 and spatial/1.8
development servers selects the next preparation stage for one complete room.
It joins the existing excavation, finite stock and exact delivery analyses.
Each native owner still performs its own fresh acquisition, review and execution.

## Request

Supply a retained complete `room_request`, or start a new original with the
same four recipes accepted by `room_excavation` and `room_stock`:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "room_plan",
    "world_folder": "region1",
    "site": 2,
    "room_layout": {
      "origin": [10, 10, 2],
      "template": {"kind": "dormitory", "bed_count": 4, "columns": 2}
    },
    "max_work": 1000000,
    "max_route_steps": 16383
  }
}
```

The recipe form also accepts explicit item exclusions and material, subtype
and distance constraints. It cannot be mixed with a retained original.
For later calls, pass the returned complete `room_request` as a JSON string.
Do not rebuild a smaller original from whichever stage remains unfinished.
See the [closed input schema](../schemas/mcp_room_plan_v1.json).

Optional `production` supplies the same native citizen observation, selected
workers, labor consent, deadline, cadence, stability and finite order cap as
[room_stock](ROOM_STOCK_MCP.md). Omission never selects workers implicitly.
Explicit invalid choices are rejected even when the current stage is excavation.

## Stage selection

| Stage | What the current observation establishes | Next step |
| --- | --- | --- |
| `existing_placement_requires_original_owner` | A furniture target has building occupancy or intersects a native building footprint, including unfinished construction | Resume the retained native placement owner and its receipt-backed monitor; no dig, production or replacement placement handoff is exported |
| `excavation` | The complete original admits a residual floor excavation candidate | Review the selected dig request through its native dig owner |
| `blocked` | Terrain, retained entrance access or complete stock assessment prevents continuation | Inspect the complete diagnostics and obtain a fresh observation after addressing the prerequisite |
| `production` | Terrain and retained access match; a complete compatible inventory deficit remains | Supply explicit production choices if requested, then review the finite stock request |
| `delivery` | Every original furniture requirement has distinct matching stock | Inspect the exact original-preserving route result and review its placement handoff when available |

All original targets are checked for existing or pending buildings before any
action family is exposed. A completed bed is not available inventory, but that
does not authorize ordering a replacement. Unit occupancy alone is not treated
as proof of an installed building. Unrelated buildings remain ordinary source
facts rather than creating an original-room ownership claim.

Terrain shape matching alone does not establish the original entrance. Stock
planning begins only after every original terrain requirement and retained
entrance access pass. Delivery reuses the existing route sequencer and whole-room
preflight. A selected candidate requiring stronger dependencies withholds its
handoff; it does not rewrite the original or prove all alternative assignments
infeasible.

## Use the selected handoff

`handoff_available` is true only when `handoff` contains a complete selected
action. `handoff.owner`, `tool` and `arguments` identify its existing consumer:

| Owner | Tool | String arguments |
| --- | --- | --- |
| `dig_control` | `fortress.plan` | `blueprint`: complete room-bound residual dig request |
| `combined_production` | `fortress.plan` | `request`: finite census-pinned `stock_targets` request |
| `build_placement` | `fortress.open_session` | `furniture_plan` and `room_request`: the exact compatible complete pair |

`status` is `actionable`, `worker_selection_required` or `blocked`. The stage
identifies which prerequisite is being evaluated; it does not itself grant a
handoff. A finite production cap or route dependency conflict can block the
selected stage while preserving useful diagnostics.

After each stage changes the game, observe again and query the unchanged
original. There is deliberately no `complete` stage: completion requires the
original native construction owner, retained receipts and joint room monitor.

## Bounds and evidence

Recipe compilation, source admission, excavation, complete occupied-target
inspection, inventory matching and delivery share one `max_work` and original
deadline. The final output reports each stage's contribution. Parent cancellation
also reaches every existing route checkpoint, including final export. Source
admission and whole-response publication retain distinct byte allowances.
The full result and original must fit; a partial successful handoff is refused.

The query creates no owner, reservation, order, designation or placement and
performs no native capture. Fresh native eligibility and explicit review remain
required. Development tests and proposed handoffs do not establish live support
or production admission; see [implementation status](../IMPLEMENTATION_STATUS.md).
