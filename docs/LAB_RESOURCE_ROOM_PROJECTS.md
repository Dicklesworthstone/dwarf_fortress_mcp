# Gather finite inputs for a complete furnished room

The laboratory can retain a complete `provisioned_room` or `connected_room`
project while gathering its missing materials. Add `acquire_resources` to the
room request. If the observed supplies cannot fund the project, the first
review contains finite WOOD harvesting and any explicitly permitted harvesting
labor. After that work is quiet, `continue_goal` compiles the next stage from
the observed yield. Each stage requires its own review and commit.

This closes the gap between resource acquisition and item-backed room building:
the caller does not need to discard the intended room, calculate a separate
wood target, or reconstruct the room request after harvesting. The original
geometry, furnishing slots, setup permissions and any entrance/access policy
remain bound to the project. This is laboratory functionality; current native
and live admission boundaries are unchanged.

## Separately reviewed production, excavation and furnishing

Select `provisioned_room_staged_resources_v2` explicitly to split the remaining
room work into smaller, independently executable plans. This generation retains
the same original room objective and finite acquisition permission. It compiles
only the first phase still needed in the current observed world:

| Stage | Executable work | Stage goal |
| --- | --- | --- |
| `acquire_resources` | Finite harvesting and permitted harvesting labor | The observed material stock needed for the project |
| `produce_furniture` | Required factory setup and finite furniture work orders | Qualified loose furniture available for the room |
| `excavate_room` | Remaining room floors and requested access, with permitted staffing | The complete requested terrain preparation |
| `room` | Installation of exact observed items | The complete original room, including access |

A phase is omitted when its requirements are already observed. For example,
existing loose beds skip production, and complete floor/access terrain skips
excavation. Partly excavated rooms retain completed cells and plan only missing
terrain. Future work-order output is never treated as an observed item.

Remaining terrain is partitioned into exact rectangles by merging identical
horizontal runs on consecutive rows. Completed cells, including tiles beneath
retained furniture, are excluded from these new designations. Every original
terrain region remains in the stage and room goals, so later damage to a
previously completed cell can still invalidate completion. Unknown or invalid
terrain refuses planning; it cannot make excavation appear finished. Excessive
fragmentation refuses under the shared sixty-four-action bound. This partition
applies only to the explicit staged v2 generations. Published staged v1 and all
earlier compiler generations retain their original action programs, including
already-satisfied excavation parts, so existing sealed plans still reconstruct
exactly. New projects should select v2; no retained source is silently upgraded.

For two bedrooms, the explicit staged blueprint is:

```json
{
  "template": "provisioned_room",
  "planner": "provisioned_room_staged_resources_v2",
  "layout": {
    "template": "bedroom_cluster",
    "origin": [2, 6, 10],
    "rooms": 2,
    "room_size": [3, 3]
  },
  "acquire_resources": {"assign_labor": false},
  "prerequisites": {
    "assign_labor": true,
    "workforce": "complete_project_v1"
  }
}
```

Supply an observed suitable Carpenter workshop, or include its permitted site
in `prerequisites.workshops` using the existing grammar below. Factory setup
and production stay together so their capacity, queue and deadline conditions
remain attached to the strict production compiler's exact action program.
Room mining and construction staffing are preflighted before early phases;
their permitted changes are compiled afresh when the relevant room phase is
reviewed.

For a connected room, use that staged request in `room` and select
`connected_room_staged_resources_v2`, or
`connected_room_stairs_staged_resources_v2` for paired stairs. Omitting the
outer planner follows the explicit inner staged generation with same-level
access. An explicit outer generation must match the inner one. The original
entrance, routing region and stair policy remain bound through every phase.

After each committed phase is quiet, use its retained `continuation_request`
or `{"template":"continue_goal","plan_digest":"<retained digest>"}`, review
the new plan and commit it explicitly. Replanning uses current qualified
evidence, so material loss, changed terrain or changed staffing can alter the
next required phase. No phase is dispatched automatically.

The top-level response remains `dfmcp.resource-room/2`. The nested
`resource_workflow` declares `dfmcp.staged-resource-room/2`. Stage observations
use `resource_acquisition_stage`, `furniture_production_stage`,
`room_excavation_stage` and `reviewed_room_pursuit` respectively. Exact stage
success remains separate from `semantic_room_goal.truth`: harvest, furniture
production and excavation do not by themselves prove the room complete.

Staged v2 room and connected-room continuation sources use generation `/4` and
their corresponding `/4` digest domains. Published staged v1 sources retain
generation `/3` and its exact lowering. They cannot be relabeled as other
continuation generations. Existing planner names, omitted inner planner
defaults, and earlier source archives retain their behavior.

Separate phases reduce the executable work in each review; a complete packet
must still fit the caller's explicit output allowance. This feature does not
raise that allowance or promise that every room fits the default 4,096-token
budget. Whole-project candidate forecasts can follow all four discarded
laboratory phases while publishing only the current reviewed plan.

## Shared dormitory

For seven beds on the laboratory MCP server, use this `fortress.plan` blueprint:

```json
{"template":"provisioned_room","layout":{"template":"dormitory","origin":[2,6,10],"bed_count":7,"columns":4}}
```

The plan needs a suitable observed site, a bed for each position and the
production prerequisites for any missing beds. The existing room procurement,
optional finite-resource acquisition and separately reviewed continuation apply.
Supply `layout` through the provisioned room inside `connected_room` to require
the original entrance as well. The laboratory supports 1..16 beds and 1..8
columns (default 4) under its existing exact-furnishing limit. All beds and the
complete excavated floor participate in original-goal proof. Native zone
creation and sleeping assignments are separate game operations.

## Request

Pass this object as the JSON string in `fortress.plan`'s `blueprint` argument in
the `starter_fortress_resources` scenario:

```json
{
  "template": "provisioned_room",
  "planner": "provisioned_room_resources_v1",
  "layout": {
    "template": "bedroom_cluster",
    "origin": [2, 6, 10],
    "rooms": 2,
    "room_size": [3, 3]
  },
  "acquire_resources": {"assign_labor": false},
  "prerequisites": {
    "assign_labor": true,
    "workforce": "complete_project_v1",
    "workshops": [
      {"building": "workshop:Carpenters", "location": [0, 0, 10]}
    ]
  }
}
```

New requests may omit `planner`; intake fixes the matching generation. The
presence of the closed `acquire_resources` object enables this workflow. Its
`assign_labor` defaults to false and controls harvesting labor only. The
separate `prerequisites.assign_labor` controls production setup; with
`workforce: "complete_project_v1"`, it also covers the room's mining and
construction staffing. An omitted permission cannot authorize a labor enable.
Duplicate keys, unknown fields, null policies and mismatched planner generations
are refused. The request schema is
[`lab_resource_room.schema.json`](../schemas/lab_resource_room.schema.json).

`dining_hall` is also supported with its existing origin, width and height
layout. Eligible loose items and complete installed items in a continuation
reduce manufacturing demand. Available supplies may fund the room immediately;
opting in never forces an unnecessary harvest. A room requiring two new beds
and a missing Carpenter workshop needs three modeled logs: one for the
workshop, two for its output. An existing suitable workshop removes that setup
cost. Every amount is derived from the actual current source.

## Connected rooms and stairs

Put the same resource-aware request in the `room` field of `connected_room` and
provide the original `access.entry` and bounded `access.region`. The matching
single-level compiler is `connected_room_resources_v1`; omitting the outer
planner selects it when the inner room opts in. For paired stairs, explicitly
select `connected_room_stairs_resources_v1`. The inner room still uses
`provisioned_room_resources_v1`.

The routing and hazard rules are those in
[connected room access](LAB_CONNECTED_ROOM_ACCESS.md): current qualified
occupancy, complete observed routing terrain, ordinary safe mining and, for
stairs, paired adjacent stair cells. Resource acquisition does not grant
permission to enlarge the routing volume, replace the entrance, change the
stair model or weaken its proof. A room with an impossible connector, unsafe
geometry, conflicting workshop site or unavailable required staffing is refused
before its finite sources are depleted.

Open `starter_fortress_multilevel_resources` for the combined built-in world:
the same finite sources, worker assignments and opening stocks as
`starter_fortress_resources`, plus observed rock at z=8 through z=12. This
provides the complete hazard halo for rooms one level above or below the
entrance. Prior scenarios keep their exact opening snapshots.

For example, this request builds two bedrooms below the entrance:

```json
{
  "template": "connected_room",
  "planner": "connected_room_stairs_resources_v1",
  "room": {
    "template": "provisioned_room",
    "planner": "provisioned_room_resources_v1",
    "layout": {
      "template": "bedroom_cluster",
      "origin": [2, 6, 9],
      "rooms": 2,
      "room_size": [3, 3]
    },
    "acquire_resources": {"assign_labor": false},
    "prerequisites": {
      "assign_labor": true,
      "workforce": "complete_project_v1"
    }
  },
  "access": {
    "entry": [0, 2, 10],
    "region": {"min": [0, 0, 9], "max": [12, 12, 10]}
  }
}
```

The scenario starts with 20 WOOD and a working Carpenter workshop, so the
example normally proceeds directly to the room stage. To exercise the finite
input path through ordinary game actions, first plan and complete
`{"template":"production","quotas":[{"item":"DOOR","minimum":20}]}`.
Those twenty observed outputs consume the starting wood. After that work is
quiet, the same bedroom request proposes harvesting the two missing logs,
then a separately reviewed continuation manufactures its beds and builds its
stair connection. No fixture-only stock edit is needed.

## Review, commit, observe and continue

The initial response uses schema `dfmcp.resource-room/2` and kind
`resource_room`. Its complete analysis is under `room`, including
`room.resource_workflow.original_request`, the current `stage`, material
requirements and downstream preflight. The response retains the exact current
plan steps and mandatory proof obligations. Its forecast is explicitly scoped
to the current reviewed stage; a harvest forecast is not a forecast of room
completion.

Response generation `/2` retains all readable steps and shares repeated
predicate nodes in the same response. `predicate_encoding` identifies
`dfmcp.plan-predicate-references/1`; a predicate such as
`{"$ref":"/predicates/0"}` resolves to that JSON pointer in the response's
complete `predicates` array. The final `terminal_condition`, each step's
`postconditions`, and each obligation's `terminal` use this encoding. Boolean
children can also contain references. Expand them to recover exactly the
existing readable predicate projection. This prevents the same item custody
proof from occupying space repeatedly in the final goal, action and obligation.

When that complete packet exceeds its allowance, publication can select the
lossless `dfmcp.plan-predicate-references/2` table representation. Predicate
references become zero-based integer indices, and each table row names its kind
and values in declared column order. For example, a field row is
`["field","207","construction_stage","eq","complete"]`. Only declared
predicate positions interpret indices; field values, source requests, entity
identities and coordinates remain literal. The encoder compares the exact
inverse with the original complete response, and later-turn caches retain
expanded standalone proofs. Fitting `/1` packets keep their representation.
See [Compact plan reviews](COMPACT_PLAN_REVIEWS.md) for the complete format.

References are canonical, local and acyclic, with bounded expanded size and
depth. The pending-plan catalog references `/steps` and explicitly points to
`/predicate_encoding`. All dependencies, capabilities, risk and obligation
timing remain present. The exact typed sealed plan and its archive, source
generations and digests are unchanged; readable proofs remain requirements to
verify, not evidence that work has already happened. An oversized complete
packet still refuses before changing pending work.

`anchor_encoding` separately declares `dfmcp.current-anchor-references/1`.
Typed work and objective-history anchor fields that exactly equal the full
top-level `current_anchor` use `{"$ref":"/current_anchor"}`. Expanding those
pointers restores every original observation and history value. Distinct old
anchors and unknown values remain inline; source requests and predicate data
are not rewritten. The canonical Agent Turn anchor also remains complete.
These declarations apply only to their own response. Subsequent turns retain
self-contained plan proof and publish their own current evidence.

Complete furnished-room reviews can still exceed a session's default
`max_output_tokens: 4096`. Component measurements of two bedrooms with an
existing Carpenter workshop fit `max_output_tokens: 8192`, including connected
access, retained harvesting evidence and the complete continuation lineage.
Select that explicit allowance when opening such a session, or use
`fortress_open_session` with only the existing `session_id` and
`max_output_tokens: 8192` after a default-sized review refuses. The latter
preserves the private world, observed harvest and complete original goal;
repeat the same `continue_goal` request after its acknowledgement. See
[same-session output negotiation](LAB_SESSION_OUTPUT_BUDGET.md).
Missing-workshop setup requires more room in the response. Bounds are never raised implicitly;
an oversized review refuses and preserves the prior pending plan. These are
measured component limits, with full facade execution tracked separately in
`IMPLEMENTATION_STATUS.md`.

The compact `/2` implementation adds regression sources for lossless proof
reconstruction and for safe default-budget success or refusal across plain
and connected rooms with present or missing workshops. Those new Rust tests
were not executed in the implementation session because the execution
environment became unavailable. They do not establish that all complete room
reviews fit 4,096 tokens or supersede the measurements above.

| Stage | Executable work | Exact goal of this plan |
| --- | --- | --- |
| `acquire_resources` | Finite harvesting and permitted harvesting labor | Observed stock for this acquisition stage, with its ordinary harvest proof |
| `room` | Funded setup, production, room/access excavation and exact item placement | The complete reviewed room pursuit, including access when requested |

After reviewing the first seal, call `fortress.commit`, wait for its work to
finish, and observe the retained goal. When eligible, its `continuation_request`
provides the next public call. The equivalent blueprint is:

```json
{
  "template": "continue_goal",
  "plan_digest": "<retained original room or continuation digest>"
}
```

The continuation response has kind `resource_room_continuation`. The server
reconstructs the full original request and recompiles against current observed
inputs. Review and explicitly commit the new seal. If a canceled harvest left
only part of the required wood, continuation gathers the remaining deficit;
if the inputs now suffice, it proposes the room stage. No future harvest yield
is inserted into stock, and no future furniture identity is invented to stand
in for an acquisition stage's final room.

The entire deferred room program is bounded and preflighted before harvesting:
geometry, actual proposed workshop footprints, access, staffing and the shared
64-action limit. Preflight does not execute or reserve that future program.
Later world changes can invalidate it, and every later stage needs fresh
observed evidence and a new review.

## Complete project truth and exact historical proof

Goal observations add `semantic_room_goal.truth`. This reads the complete
original terrain and all required installed furniture with qualified,
reciprocal item/building custody. Connected projects additionally evaluate the
original entrance, region and movement model. Complete source evidence is
required; unknown terrain or unqualified custody cannot establish completion.

The existing `predicate_truth`, action results and first-achieved record still
describe the exact sealed stage. The separate `goal_scope` and
`historical_achievement_scope` label that meaning. A successful harvest can have
True exact stage truth while `semantic_room_goal.truth` is False. Conversely,
after its wood has been consumed to finish the room, the old harvest stock
predicate can be False while the complete project is True. Neither event
rewrites an original action or its historical achievement.

When an observation exceeds its output allowance, the compact briefing retains
the exact stage truth and scope alongside the complete `semantic_room_goal`,
its current evidence, physical quiescence and any authorized continuation
request. It marks omitted source detail explicitly. An achieved harvest must
not appear to be a completed room merely because the response was compacted;
an unknown current room result must not inherit an earlier achievement.

An unfinished or unqualified room project remains protected from goal-capacity
eviction after harvesting. A project with qualified complete room truth and
quiet work can be considered under the ordinary verified-history and custody
rules even when its old WOOD target is no longer held. Candidate comparison
also requires the same complete canonical room request: two different rooms
are not interchangeable merely because their harvest stages need equal WOOD.

## Authority, cancellation and recovery

Current Observe, Query and Plan authority and the complete source budget are
required before proposals and repeated before commit. The complete response
must fit its publication budget before replacing an existing pending plan.
Refused requests preserve the previously reviewed plan. A changed source
anchor requires an explicit new resource-room review; it does not silently
publish or commit replacement work.

Continuation requires verified retained source and physical quiescence across
every pursuit sharing the original root. The check runs again before commit,
so two sessions cannot use separately reviewed continuations to duplicate
active work. Cancellation retains actually observed yield and valid completed
installations. Residual planning reuses them without refunding spent inputs,
minting replacements for retained items or claiming old canceled action proof.

The additive private source generations are `dfmcp.room-continuation/2` and
`dfmcp.connected-room-continuation/2`, with distinct digest domains and matching
resource residual compilers. They retain the complete original request and
flat parent/root lineage. Verified durable recovery reconstructs the exact
source at its original snapshot; it restores no grants or implicit dispatch
authority. Checkpoint restore continues to abandon prior pursuits.

Original room/connected compilers and continuation `/1` retain their canonical
source and semantics. No top-level tool, native RPC or live mutation capability
is added. Current execution evidence and remaining qualification limits are
recorded in [implementation status](../IMPLEMENTATION_STATUS.md).

## Furnish private offices

In a laboratory session, pass this blueprint to `fortress_plan` to request two
private offices. Inspect the resulting production, excavation and chair placement
steps before committing the plan.

```json
{"template":"provisioned_room","layout":{"template":"office_cluster",
 "origin":[2,6,10],"rooms":2,"room_size":[3,3]}}
```

The compiler checks that solid walls surround each interior except for its
doorway. Its original goal retains those walls, each planned floor and the exact
installed chair in every office. Available chair items count toward the request.
The existing procurement planner produces any shortage. An interior must be at
least two tiles wide and two deep. In a connected-room request, the path planner
also keeps the walls intact. An office in this model is a physical room. Native
office zoning and assignment to a noble are separate operations.

## Select a site for a furnished room

Send this JSON in the ordinary `fortress.plan` blueprint argument to review a
furnished room at a feasible origin. The nested design can use any provisioned
room layout, workshop prerequisites and finite resource policy.

```json
{
  "template": "site_provisioned_room",
  "version": 1,
  "origin_grid": [4, 2],
  "room": {
    "template": "provisioned_room",
    "layout": {"template": "office_cluster", "origin": [2, 6, 10], "rooms": 1, "room_size": [3, 3]}
  }
}
```

Here the eight possible origins run from `[2,6,10]` through `[5,7,10]`.
The grid limits the origins, so room interiors and corridors can extend beyond
it. Each request supports up to sixteen origins on one level. The planner
checks observed terrain, complete building footprints and the required office
walls. It ranks candidates by the number of tiles that need excavation, then
by increasing y and x, and prepares the first one that passes the ordinary
room and plan checks. Workshop sites use their supplied absolute coordinates.

Read `room_site.selected_room` for the chosen fixed source and review the
sealed steps before committing its plan digest. The retained room goal and any
continuation use that exact origin. If the search finds no eligible site,
the previously reviewed plan remains available.
