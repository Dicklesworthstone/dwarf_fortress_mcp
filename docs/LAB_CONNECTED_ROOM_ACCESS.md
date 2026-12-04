# Connect and furnish a laboratory room

The `connected_room` blueprint combines a complete item-backed room with a
connector from an explicitly selected entrance. It reuses eligible furniture,
manufactures missing items from finite WOOD when needed, excavates the room and
connector, and installs exact items. Its final goal also requires current access
to every furnishing from that original entrance. Use the existing
`fortress.plan`, `fortress.commit`, wait and prove workflow; no tool is added.

When wood must be gathered first, add `acquire_resources` to the nested room.
The distinct `connected_room_resources_v1` and
`connected_room_stairs_resources_v1` generations retain this complete access
request through separately reviewed acquisition and furnished-room stages.
Their continuation `/2` evaluates full project completion separately from
historical harvest proof. See [finite-input room projects](LAB_RESOURCE_ROOM_PROJECTS.md).

This is the bounded reference simulator's structural movement model. The
default completion predicate is `Predicate::LaboratoryRoomAccess`, with fixed policy
`dfmcp.laboratory-room-access/1`. The explicit multi-level generation below uses
a separate paired-stair predicate. Both retain the entrance, domain and furnishing
targets and is evaluated against the current snapshot whenever an original
goal, forecast or archived proof is checked. Implementation and development
checks do not establish full runtime qualification or native compatibility;
the exact evidence posture remains in
[IMPLEMENTATION_STATUS.md](../IMPLEMENTATION_STATUS.md).

In a shared-workforce scenario, add `"workforce":"complete_project_v1"` to
`room.prerequisites` to plan missing mining and construction labor along with
carpentry. `assign_labor:true` permits qualified labor enables; `false` requires
the necessary workers to be already enabled. See
[LAB_SHARED_WORKFORCE.md](LAB_SHARED_WORKFORCE.md#staff-a-complete-project) for
the complete setup policy. The request below keeps the original default policy.

## Find a feasible connected room site

Use the additive `site_connected_room` version 1 blueprint when the room origin
can move within a small bounded search. The nested `room` is a complete ordinary
`connected_room` request; `origin_grid` gives the width and height of possible
origins, with a product from one through sixteen:

```json
{
  "template": "site_connected_room",
  "version": 1,
  "origin_grid": [3, 2],
  "room": {
    "template": "connected_room",
    "room": {
      "template": "provisioned_room",
      "layout": {
        "template": "dormitory",
        "origin": [2, 6, 10],
        "bed_count": 2,
        "columns": 2
      }
    },
    "access": {
      "entry": [0, 2, 10],
      "region": {"min": [0, 0, 10], "max": [12, 12, 10]}
    }
  }
}
```

Pass the object as the existing Plan tool's `blueprint` JSON string. The
decoded grammar is published in
[`lab_connected_room_site.schema.json`](../schemas/lab_connected_room_site.schema.json).
All current room layouts, paired-stair generations, resource-acquisition
permissions and staged-room generations retain their ordinary interpretation.

The first origin must satisfy the nested request's geometry contract. Search
then tries `origin + [dx, dy, 0]` with increasing `dy`, then increasing `dx`.
Only the layout moves. The entrance, routing region, explicitly selected
workshop locations, setup permissions and resource policy remain absolute.
Later origins outside that same routing region are skipped. A room candidate
must pass ordinary complete connected-room compilation and plan preparation:
inventory, staffing, excavation, hazards, occupancy, current authority and its
modeled entrance route all still matter. Resource and staged sources retain
their downstream room/access preflight before a harvest or production stage
can qualify.

Selection uses `first_feasible_y_x_v1`. It does not compare every candidate's
cost or claim a global optimum. The ordinary connector solver still applies its
declared minimum-mining policy inside each candidate. The response uses
`dfmcp.connected-room-site/1` and reports the selected offset and origin,
candidate count, examined prefix, whether the full domain was exhausted, and
the complete canonical `room_site.selected_room`. Unexamined alternatives
remain outside the result.

Before trying any candidate, the owner reserves full source record, byte and
structural work for every possible candidate plus ordinary source admission.
All attempts share one request wall deadline, with cancellation and authority
checks at candidate boundaries. At most sixteen ordinary compiler attempts
can occur. Their connected-access work is bounded by sixteen times the
existing 12,000,000-unit per-attempt bound, or 192,000,000 units at the maximum
domain. The response names this limit
`maximum_connected_access_structural_work`; it covers the connected-access
accounting domain. Nested room/production compilation, plan preparation,
forecasting and complete response publication retain their own bounds.
A budget, cancellation, capability or internal failure stops the whole search;
it cannot be treated as an ordinary unsuitable site.

Success seals only the chosen ordinary `connected_room` source. Review the
complete returned steps and separately Commit its plan digest. Later stale
review, durable recovery and `continue_goal` retain that chosen layout,
entrance, region and permissions; they never run this search again or silently
move the original room. Search and rejected candidates create no effects.
No pending plan is replaced until the complete winning review and Agent Turn
fit the response budget. A failed search or publication preserves prior work.

The existing `site_provisioned_room` request keeps its original behavior and
minimum-excavation ranking for rooms without an entrance requirement.

### Choose the least excavation across complete feasible sites

Set the same request's `version` to **2** to compare the whole bounded origin
grid. This generation ranks every ordinarily compiled and prepared candidate by:

1. The number of distinct currently observed ordinary wall cells in the union
   of the original room excavation geometry and its complete compiled access route.
2. The number of edges in that route, including paired-stair transitions.
3. The smallest y offset, then the smallest x offset.

Overlapping room and route cells count once. Existing floor and stairs cost no
new excavation; each new stair-shaft wall counts once. Full room geometry and
the complete access route are evaluated even when the currently executable
stage only gathers wood or manufactures furniture. A harvest-only plan cannot
win merely because its present action program contains no mining.

For example, when the first room site requires four new room tiles, the next
requires two, and the third uses an existing floor, version 2 can select the
third after checking its complete entrance route and ordinary feasibility.
Version 1 still stops at its first feasible site.

The response is `dfmcp.connected-room-site/2`. `room_site.candidate_costs` lists
every feasible origin in canonical search order, with `new_excavation_tiles`
and `route_edges`; `selected_cost` repeats the winner's values. Examined,
feasible and rejected counts account for the entire grid. The fixed policy is
`fewest_complete_room_access_excavation_then_route_edges_y_x_v1`.
`domain_cost_optimality: true` applies only to these admitted candidates and
this declared cost. It does not cover sites outside the requested grid,
alternative compiler routes, workshop preparation, material consumption,
labor time or future-stage outcomes. Those costs are explicitly listed as
unmodeled. Ordinary route selection and complete feasibility remain unchanged.

All origins must finish evaluation before a winning review can be published.
A later budget, cancellation, authority, malformed-cost or internal failure
refuses the whole search, even after a feasible candidate has been found; no
partial optimum replaces pending work. Shared source admission and compiler
bounds are the same as version 1. Ranking adds one cumulative 8,421,376-unit
structural cap for the sixteen-origin maximum and checks cancellation during
bounded terrain inspection. The report exposes actual `ranking_work` and its
maximum. Only the chosen exact ordinary source is retained, so commit, recovery
and continuation preserve the selected site and never rerun the optimization.

## Connect rooms across levels

Open `scenario: "starter_fortress_multilevel"` for a built-in world with the finite
shared workforce, construction WOOD and PLANT provisions models, plus five
observed rock levels at z=8 through z=12. The entrance remains at z=10; the extra
outer levels provide the hazard halos needed for room and shaft work at z=9 or
z=11. Existing scenarios keep their exact opening snapshots.

For finite input acquisition as part of the same project, open
`starter_fortress_multilevel_resources` and use
`connected_room_stairs_resources_v1` with an inner
`provisioned_room_resources_v1` request and `acquire_resources`. This combines
the same multilevel terrain with finite WOOD/PLANT sources and their qualified
workers. The complete [resource-and-stairs example](LAB_RESOURCE_ROOM_PROJECTS.md#connected-rooms-and-stairs)
includes a workflow that consumes starting wood through real production first.

Choose the new planner explicitly. This example connects the entrance hall to
two furnished bedrooms one level below it:

```json
{
  "template": "connected_room",
  "planner": "connected_room_stairs_v1",
  "room": {
    "template": "provisioned_room",
    "planner": "provisioned_room_v1",
    "layout": {
      "template": "bedroom_cluster",
      "origin": [2, 6, 9],
      "rooms": 2,
      "room_size": [3, 3]
    },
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

The routing policy is `laboratory-room-mining-paired-stairs/1`. It minimizes new
ordinary wall tiles, then path length, then the complete `(z, y, x)` path. A wall
costs one new tile whether it becomes a horizontal corridor or part of a shaft.
A vertical step requires the same `(x, y)` on adjacent levels and both cells to
be existing stairs or safe ordinary rock. Selected shaft rock becomes
`UpDownStair`; other selected wall cells become `Mine`. Existing stair cells and
floor cells are reused. Floor cells are never converted into new shafts, and
original room floor masks and protected bedroom walls cannot host a shaft.

The entry may be observed FLOOR or STAIR. The entire supplied volume must be
observed and still contains at most 1,024 cells, with one to sixteen furnishing
targets. Occupancy is clipped to each building's actual levels; a building above
or below a route does not block unrelated cells. Every new stair/corridor part
passes the existing hazard checks and shares the total 64-action limit with
staffing, production, room excavation and furnishing. Each furnishing waits for
all required access excavation. The analysis adds `new_stair_tiles`,
`stair_parts`, `vertical_edges`, `stair_model` and `shaft_policy`.

The terminal predicate is `Predicate::LaboratoryRoomAccessPairedStairs`, with
policy `dfmcp.laboratory-room-access-paired-stairs/1`. FLOOR and STAIR permit
horizontal travel; vertical travel requires **both adjacent cells to be STAIR**.
Every furnishing still needs a horizontal approach, and furnishing cells and
occupied building footprints remain blocked. A lone stair does not prove an
inter-level connection. Missing terrain supports only a potential route;
unqualified occupancy remains Unknown. Generic laboratory stairs are treated as
bidirectional pairs. This does not establish native up/down stair semantics,
native unit pathfinding, actual hauling or room ownership.

`continue_goal` preserves this exact model, entrance, volume and complete room.
Its private envelope names `connected_room_stairs_residual_v1` and refuses a
mismatched residual compiler. A lost stair half can be repaired while keeping
completed installations and spending no additional WOOD; retained room floor
designations may remain as already-satisfied steps. The new predicate uses
canonical/archive tag 13. Original `connected_room_v1` sources, single-level
predicate tag 11, ordinary room compilers and old continuation bytes are unchanged.
Omitting the outer planner continues to select the original single-level model.

## Plan a connected room on one level

Pass this object as the JSON string in `fortress.plan`'s `blueprint` argument:

```json
{
  "template": "connected_room",
  "planner": "connected_room_v1",
  "room": {
    "template": "provisioned_room",
    "planner": "provisioned_room_v1",
    "layout": {
      "template": "bedroom_cluster",
      "origin": [2, 6, 10],
      "rooms": 2,
      "room_size": [3, 3]
    },
    "prerequisites": {
      "assign_labor": true,
      "workshops": [
        {
          "building": "workshop:Carpenters",
          "location": [1, 0, 10]
        }
      ]
    }
  },
  "access": {
    "entry": [0, 2, 10],
    "region": {
      "min": [0, 0, 10],
      "max": [12, 12, 10]
    }
  }
}
```

These coordinates match the starter-fortress example. For another snapshot,
select an observed, unoccupied FLOOR entrance and a domain containing that
entrance plus all original rooms, doorways, corridors and furnishing targets.
Region endpoints are inclusive. The entry cannot be a furnishing target or a
protected bedroom wall tile. The complete routing region must be observed;
planning does not assume missing terrain is safe to excavate.

The nested `room` accepts the same `bedroom_cluster` and `dining_hall` layouts
and optional prerequisite grammar as [item-backed furniture](LAB_ITEM_FURNITURE.md).
The setup above permits labor assignment and an explicitly chosen carpenter
site when required. Existing suitable capacity is reused, and unused setup
choices remain part of the sealed request. A dining hall supplies its table and
chair through the same exact-item workflow. Doors are not added automatically.

New intake may omit the two `planner` markers; canonical retained source fixes
them to the versions shown. Unknown fields, replacement planner generations,
and archived source missing its original version markers are refused. Review
the returned inventory and allocation analysis together with the `access`
analysis: `route`, `room_endpoint`, `new_corridor_tiles`, `corridor_parts`, the
selection policy and work estimate. Planning and forecasting leave the source
fortress unchanged.

## Deterministic connector routing

The compiler first fixes the room endpoint. A bedroom cluster uses its template's
designated access point. A dining hall uses the first unoccupied, non-furnishing
perimeter tile in `(z, y, x)` order. It verifies that the intended room floor
geometry connects this endpoint to an approach beside every furnishing.

Within that endpoint contract, routing policy
`laboratory-room-mining-cardinal/1` chooses:

1. The fewest new ordinary wall tiles outside the room's already planned floor
   geometry.
2. The shortest cardinal path among those choices.
3. The lexicographically first complete path in `(z, y, x)` order when both
   costs are equal.

Observed floor can therefore win over a shorter route that requires mining.
The compiler avoids current qualified building footprints, furnishing target
tiles and workshops actually planned by the same production setup. Ordinary
wall candidates must pass the existing hazard checks; other terrain cannot be
used as a connector. An incomplete hazard halo, magma proximity or unsupported
excavation span refuses the affected route. The optimization does not search
for a cheaper alternative room entrance or leave the supplied domain.

For an outside entry, the route joins the room at its fixed endpoint. An entry
already inside the intended floor geometry must be in the same connected
internal circulation. A narrow layout whose furniture blocks every required
approach is refused even if its excavation and item quantities are otherwise
valid.

Bedroom wall rings constrain routing: the connector does not mine through the
template's separating wall tiles outside its explicit doorway and corridor
openings. **This is not a terminal wall-preservation promise.** The compiler
does not establish that every ring tile is currently a wall, and the final goal
does not require those tiles to remain walls after unrelated changes.

Only selected connector wall tiles become mining actions. Contiguous runs are
partitioned into disjoint exact rectangles; the compiler does not excavate a
route's entire bounding box. Existing route floor needs no new mining action.
Each new furniture placement waits for verified production, all remaining room
excavation and every connector excavation. Work-scaled excavation deadlines and
the ordinary dependency deadlines remain in force.

## Complete terminal goal

The reviewed pursuit must establish all of the following:

- Every original room, doorway and internal corridor terrain region.
- Every connector region that this pursuit selected for new excavation.
- Every exact installed furnishing, including original generation, material,
  production provenance and exclusive reciprocal item/building custody.
- Current entrance-to-furnishing access within the original routing domain.

Production stock quotas are intermediate conditions. Installing furniture spends
loose inventory, so those quotas are not retained as final room requirements.
Neither a completed work order nor a compile-time route proves the full goal.

## Meaning of access

The region contains at most 1,024 tiles on one level. The entrance and all
one to sixteen distinct furnishing targets must be inside it. Movement uses
cardinal neighbors whose observed canonical terrain is FLOOR. Buildings and
all furnishing target tiles block traversal, including planned furnishings
that have not yet been installed. Each target must have at least one adjacent
floor tile reachable from the original entrance.

This model treats every building footprint as an obstacle, including doors.
It describes structural floor access from the selected point. It does not
establish native DF pathfinding, actual hauling, unit access permissions,
connection of an arbitrary selected point to the whole fortress, bedroom
ownership, or a sleeping/needs benefit.

The predicate is true when every target has a currently established approach.
It is false when even allowing unknown terrain cannot provide every approach
inside this exact region. It is unknown when missing terrain could contain a
necessary route, or the complete qualified building census is unavailable.
A route outside the supplied region does not satisfy this bounded claim.

## Current occupancy and source authority

The complete building domain is inspected, including canonical aliases of the
building kind. Its bound is 65,536 entities. Qualified laboratory lifecycle and
full footprint facts establish occupied tiles. A malformed or unqualified
building record cannot silently become free space. Valid cancelled generic
buildings and cancelled/released furniture no longer obstruct the route;
marked furniture history must still establish the registered original
placement identity before its old footprint can be ignored.

An aliased building remains a routing obstacle. If its footprint overlaps the
original room geometry or an actual proposed workshop, connected compilation
refuses: the older excavation and installation machinery cannot establish
typed custody for that representation. Unrelated aliases do not prevent a
safe route around them.

The reference model's trusted laboratory evidence owner is required to use
this predicate as a proof. An arbitrary hash-valid snapshot, caller-provided
source label, replay fact or live scoped grant cannot acquire laboratory
authority. Raw queries remain structural inspection rather than admission.
Terrain absence stays unknown, even within the complete laboratory entity
universe.

Occupancy is rasterized with bounded rectangle differences, then two cardinal
searches distinguish established and potential routes. Both predicate-tree
shape and query work budgets include these extra census/search costs. All
shape checks run before allocation and recursive evaluation; duplicates,
out-of-region targets, multiple levels and oversized work refuse explicitly.

## Durable proof and concurrency

Canonical and plan-archive predicate tags append the new variant while
preserving all earlier tags and bytes. Target order is normalized by level,
row and column; duplicates remain invalid after normalization. Archived
reconstruction retains the exact entrance, domain and furnishing targets.

Read witnesses include the complete building domain as well as the terrain
region. Inserting a previously unseen building, moving a footprint, changing
a lifecycle or removing a building invalidates the old occupancy witness.
Existing witness certificates that do not use this predicate retain their
original representation. Compilers that also select inventory, retain
installation custody or choose routes must recheck those additional inputs at
a changed anchor.

A later obstruction can change current goal truth without rewriting an old
receipt or the first-achieved historical record. Current access may use any
qualifying route inside the original domain; the selected route is not an
instruction to treat those coordinates as permanently traversable. The other
terrain and exact-furniture clauses still have to hold.

## Continue an interrupted room or repair access

Use the existing retained-goal request:

```json
{
  "template": "continue_goal",
  "plan_digest": "<retained committed connected-room plan digest>"
}
```

The digest can identify the original connected plan or an earlier connected
continuation. The new pursuit preserves the complete original room request,
all supplied setup choices, **the original entry and the exact original access
region**. A caller cannot replace the entry, enlarge the domain, inject lineage
or drop an inconvenient furnishing through this request.

The residual compiler retains valid completed installations under their exact
original identities, then allocates or manufactures only missing furnishings.
It excludes installed tiles from new excavation and recomputes any necessary
connector in the original domain. If the room is already furnished but a wall
now cuts access, a continuation can contain only mining actions. It neither
rebuilds furniture nor spends new WOOD solely to repair that connector. An
entry that has ceased to be unoccupied observed floor is refused rather than
silently replaced.

Current Observe and Plan authority, a retained nonabandoned source, current
False goal evidence and proven quiet work across every same-root pursuit are
required. These conditions are rechecked at commit. Unknown goal evidence
requires reconciliation; an active sibling or a currently satisfied quiet
same-root pursuit prevents duplicate continuation. The proposal requires an
explicit commit of its own new seal.

Successful continuation proves the complete room and access request for that
reviewed pursuit. It preserves earlier cancelled action outcomes, original
exact goals and first-achieved records. A historical original goal can remain
False while its child pursuit is True. See
[room goal continuation](ROOM_GOAL_CONTINUATION.md) for the common authority,
custody and historical-proof rules.

## Replay and durable recovery

The full connected request, including unused setup and access choices, is bound
into the intent summary and seal. Any changed anchor requires a newly reviewed
source replay for both original connected plans and continuations. This also
applies to excavation-only access repairs: ordinary action witnesses cannot
stand in for current route, inventory, occupancy and retained-generation checks.
A stale commit dispatches nothing; when replay succeeds, review and explicitly
commit the replacement seal.

Original source uses the distinct durable `connected_room` tag. Continuations
use `connected_room_continuation`, the private
`dfmcp.connected-room-continuation/1` envelope and fixed
`connected_room_residual_v1` compiler. The envelope keeps parent/root digests and
the complete original `connected_room_v1` request without nesting earlier
envelopes. It is retained server source, not an accepted public blueprint.

Exact archived reconstruction uses the original source, sealed snapshot and
intent identity. It does not consult the current mutable goal book, grant
authority or dispatch effects. Durable compaction and verified reopen preserve
the original source and each pursuit's separate history under the recovered
observation frontier. Checkpoint restore still abandons prior pursuits; restore
cannot turn an old connected request into implicitly authorized current work.

## Explicit limits and compatibility

| Domain | Current bound |
| --- | --- |
| Connected request and its canonical source | 65,536 bytes |
| Private continuation envelope | 16,384 bytes, including the retained request |
| Routing region | At most 1,024 cells; one level by default, multiple levels only with `connected_room_stairs_v1` |
| Furnishing targets | 1 to 16 distinct tiles, all inside the region |
| Combined setup, production, excavation and placement | At most 64 actions |
| Source census | At most 65,536 entities and 4,096 terrain chunks |
| Each source terrain chunk | Canonical 16-by-16 shape, at most 256 positive runs totaling 256 tiles, and at most 256 valid overlay offsets |
| Compiler structural work | At most 12,000,000 charged work units |

The work allowance includes source validation, spatial indexing, occupancy,
route search and route reconstruction. It is a conservative structural bound,
not elapsed time. Predicate-tree and query limits separately charge current
access evaluation. Session authority, response, action and general planner
budgets may refuse a request before these maxima; the bounds are not a promise
that every combination is accepted.

Ordinary `provisioned_room_v1` and `provisioned_room_residual_v1` requests retain
their previous output, source identity and semantics. They do not silently gain
an access requirement. The legacy abstract `bedroom_cluster` and `dining_hall`
blueprints also retain their interpretation. This new wrapper does not add
native pathfinding, hauling execution, construction staffing, room ownership
or a sleeping/needs benefit.
