# Select a complete furniture layout using observed routes

`furniture_route_allocation` chooses distinct observed bed, chair and table items
for every target in a declared layout. It uses the terrain and inventory from one
published citizen-inclusive spatial/1.8 observation, so a nearby item separated
by an observed wall cannot win merely because its coordinates are close. By default, the
solver minimizes the sum of shortest initial modeled routes across the whole
layout, then breaks ties by the native item-ID vector in lexical slot-name order.
Material-constrained slots participate in the same global assignment.

Opt-in `sequence_deliveries=true` also checks whether those selected items can be
delivered after earlier furniture targets become blocked in the captured model.
It preserves a feasible canonical order or strengthens dependencies to enforce a
complete feasible order. This prevents a near-door placement from silently
blocking the selected deliveries farther inside. Supplying a retained complete
`room_request` keeps its exact dependency graph and withholds a candidate that
would require additional edges.

The query is available through the existing `fortress.query` tool in the
[spatial/1.8 development runtime](LIVE_SPATIAL_CITIZENS.md). Schema mode advertises
its closed request. It uses the current published observation, makes no native
read and preserves the eleven-tool surface. Operations-only and historical
query profiles refuse it. The existing geometric
[`furniture_allocation`](FURNITURE_ALLOCATION_MCP.md) query retains its behavior,
schema and artifact digests.

## Request a layout

Open and observe the spatial/1.8 runtime first. Supply the following envelope as
the `query` argument of `fortress.query`, with the current `session_id` supplied
separately. Fortress identity, material and coordinates are examples; use the
values in the actual observation.

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "furniture_route_allocation",
    "world_folder": "region1",
    "site": 2,
    "slots": [
      {"name": "bed", "kind": "bed", "target": [15, 15, 2]},
      {"name": "chair", "kind": "chair", "target": [18, 15, 2],
       "material": [419, -1], "max_distance": 100, "after": ["bed"]},
      {"name": "table", "kind": "table", "target": [20, 15, 2],
       "after": ["chair"]}
    ],
    "excluded_items": [123],
    "max_route_steps": 200,
    "maximum_work": 10000000
  }
}
```

An optional top-level `expected_anchor` must equal the complete current canonical
anchor. The world folder and site must match the same source. Current Query
authority, cancellation and the call's wall deadline apply throughout admission,
route search, matching, witness construction and response publication.

Each slot has a unique ASCII name and target, a furniture kind and optional exact
material and subtype constraints. Dependencies retain the later placement order.
The slot and exclusion bounds match the geometric query: 1..32 slots, up to 31
dependencies per slot and at most 4,096 distinct excluded native IDs. Cycles,
duplicate names or targets, unsupported fields and malformed values are refused.

Two distance limits have separate meanings:

| Field | Meaning | Default and bound |
| --- | --- | --- |
| Slot `max_distance` | Horizontal Manhattan distance between item and target; endpoints must share a z-level | 65,532; inclusive 0..65,532 |
| Query `max_route_steps` | Shortest accepted route through the observed floor/stair graph | 16,383; inclusive 0..16,383 |

Increasing the route limit cannot override a slot's material, subtype, exclusion,
same-level or Manhattan constraint. A route can detour through complementary
stairs and return to the target's level. Cross-level item endpoints are not
accepted by this query. A zero route limit allows only an item already at its
target.

## Continue a retained original room

After [room excavation](ROOM_EXCAVATION_MCP.md), submit the saved complete
`room_request` directly instead of reconstructing its slots, terrain and entrance.
This also accepts the complete original recovered from a room-backed dig
parent's `blueprint_layout` query. Obtain a fresh spatial/1.8 observation first.

```python
route_query = {
    "schema": "dfmcp.query/1",
    "expected_anchor": fresh_anchor,
    "query": {
        "kind": "furniture_route_allocation",
        "world_folder": "region1",
        "site": 2,
        "sequence_deliveries": True,
        "room_request": json.dumps(saved_original_room),
    },
}
```

The original must be a complete strict `dfmcp.room-construction-request/1`
or `/2` JSON string. The enclosing world folder and site must match it exactly.
Choose one mode: manual slots, a new room recipe, or a retained original.
Original mode requires sequencing and forbids separate `slots`, `room_layout`,
`room_terrain`, `room_entrance` and `excluded_items`, even as null or empty
overrides. The existing complete-query input, whole-source and output bounds
still apply. The source allowance must cover the complete captured observation;
a smaller room footprint does not reduce that charge.

Every original furnishing constraint, exclusion, dependency, floor, required
wall and optional entrance stays fixed. Allocation, route sequencing or optional
joint optimization, and whole-room terrain/access checks use the existing
shared work ceiling and deadline. Missing furniture, unknown cells, mismatched
terrain and failed final access retain their separate outcomes.

Inspect `room_original` and `room_preflight`. When
`room_preflight.handoff_available` is true, the exported room is canonically
identical to the supplied original, and the fixed selected-item plan validates
against its exact furniture request. Pass both artifacts to the existing
[native room intake](ROOM_CONSTRUCTION_MCP.md):

```python
open_arguments = {
    "furniture_plan": json.dumps(route["plan"]),
    "room_request": json.dumps(route["room_request"]),
}
```

A selected delivery order may require additional dependencies. Retained-original
mode refuses to change the original in that case: status becomes
`room_original_dependency_conflict`, the original top-level request and room
intent digest remain fixed, and `plan`, `plan_digest` and `room_request` are
withheld. Sequence and optimizer diagnostics still describe the candidate.
This does not prove every other item assignment or delivery order infeasible.
Use another fresh assessment, or explicitly plan a separate original; do not
replace an original already retained by a native owner.

The `room_original` summary records the original identity, candidate identity,
dependency agreement and handoff availability. Its distinct analysis digest
binds both the candidate diagnostics and the complete-original preflight.
Importing an original does not run recipe compilation again or renew a budget.

Fresh native item validation and exact placement review remain required.
No excavation custody or completion credit transfers into the furniture owner.
After placement, the existing joint room monitor checks the complete original
terrain, furnishings and retained entrance. Furniture shortages still require
supply before reassessment; this query does not create production orders.

## Compile a complete room recipe

Instead of enumerating slots and terrain cells, supply `room_layout` and enable
delivery sequencing. This example proposes four private sleeping rooms with
one bed each, preserving their corridors, doorways, walls and generated entrance.

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "furniture_route_allocation",
    "world_folder": "region1",
    "site": 2,
    "sequence_deliveries": true,
    "room_layout": {
      "origin": [12, 12, 0],
      "template": {
        "kind": "bedroom_cluster",
        "rooms": 4,
        "room_size": [3, 3]
      }
    }
  }
}
```

The closed template variants are:

| Template kind | Required fields | Complete objective |
| --- | --- | --- |
| `bedroom_cluster` | `rooms` in 1..24; `room_size` with two dimensions at least 2 | One bed per private interior, full walls except the south doorway, connected corridors and entrance |
| `office_cluster` | The same cluster bounds | One chair per private interior with the same enclosure and approach requirements |
| `dormitory` | `bed_count` in 1..16; `columns` in 1..8 | All shared floor cells, beds and open approach aisles |
| `dining_pairs` | `table_count` in 1..8; `columns` in 1..4 | Every table and chair, shared floors and connecting aisles |

The origin is the first interior's northwest cell. Private layouts extend west
and north for walls and entrance. Their complete hull must fit a single level,
4,096 cells, 128 cells per axis and native coordinates. Every intended remaining
floor and furnishing approach must connect after all targets are removed.
Shared templates impose no enclosing-wall requirement. See
[the geometry contract](NATIVE_ROOM_LAYOUT.md) for the exact patterns and limits.

Optional `material`, `subtype` and `max_distance` inside `room_layout` apply to
every generated slot. The query's `excluded_items` also applies. They remain
hard selection constraints in the final original room. Use manual slots when
different furnishings need different constraints. A recipe cannot be combined
with `slots`, `room_terrain` or `room_entrance`; its complete geometry owns those
fields. It requires `sequence_deliveries=true`. Joint delivery optimization and
strict-optimality options remain available with their existing semantics.

A successful result returns the usual exact `plan` and
`dfmcp.room-construction-request/2` in `room_request`. The request preserves
every generated requirement and the effective sequenced dependencies. Import
both into the existing furniture host; reopening never regenerates or replaces
this original geometry. `room_layout` in the result records normalized recipe,
bounds, counts, original room/request digests and compilation work. The final
analysis identity also binds the observed room and delivery assessments.

Compilation is declared geometry, not an observation or an excavation plan.
All required terrain must match the current captured map before a handoff is
available. Missing inventory, unobserved or incorrect terrain, disconnected
access and incomplete strict optimization keep their existing distinct outcomes;
none exports a smaller room. No digging, room assignment or game effect occurs.
Recipe compilation, source admission, delivery analysis and access preflight
share the one work ceiling and original deadline. The complete expanded result
must fit the remaining response allowance.

## Select the first established site in a bounded origin grid

Add `origin_grid` inside `room_layout` to try nearby recipe origins. For example:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "furniture_route_allocation",
    "world_folder": "region1",
    "site": 2,
    "sequence_deliveries": true,
    "room_layout": {
      "origin": [12, 12, 0],
      "origin_grid": [2, 2],
      "template": {"kind": "dormitory", "bed_count": 4, "columns": 2}
    }
  }
}
```

Both extents must be positive integers and their product must be at most 16.
The example evaluates origins `[12,12,0]`, `[13,12,0]`, `[12,13,0]`,
`[13,13,0]`, stopping at the first complete handoff established by the selected
delivery mode. Each candidate runs the complete recipe compiler, source
admission, exact item allocation, delivery sequencing or optimization, terrain
check and retained-access preflight. Delivery optimization applies within each
candidate; site selection does not minimize cost across origins.

The entire translated geometry domain must fit the real map dimensions and
native coordinate bounds, even when its first origin could qualify. A missing
or hidden captured cell inside those dimensions remains unknown. An unknown,
mismatched, short-of-inventory or otherwise unestablished candidate remains
visible in the attempt report; none is treated as proof that native placement
is impossible. Authority, cancellation, stale-anchor, budget and invariant
errors stop the call rather than being swallowed as site rejections.

All candidates use the same immutable capture and original deadline. The
query's `maximum_work` is a single total allowance, including the prepaid
candidate enumeration and every attempted compilation, allocation and
preflight. The complete combined response must fit the output allowance;
neither a partial search report nor a partial room is returned.

`site_search` describes the bounded search:

| Field | Meaning |
| --- | --- |
| `policy` | `first-established-complete-room-x-fastest/1` |
| `origin`, `origin_grid`, `candidate_count` | Original finite domain |
| `candidates_tested`, `entire_domain_evaluated` | Exact extent of the completed search |
| `status`, `selected_origin` | `selected` with the accepted origin, or `unestablished` with null |
| `attempts` | Each evaluated origin's ordinary status, terrain status, analysis and room identities, charged work and complete-handoff availability |
| `maximum_work`, `work_units` | Original total allowance and cumulative work |
| `native_site_impossibility_proven` | Always false |
| `selected_site_frozen_in_handoff` | True only when a complete handoff was selected |
| `recovery_reruns_search` | Always false |

A selected result preserves the exact `plan`, `room_request`, constraints and
dependencies from that candidate. The top-level analysis digest additionally
commits the search domain and attempt outcomes. Subsequent native review and
recovery use the frozen handoff; they do not pick another site or item set.

If the whole domain finishes without a handoff, top-level status is
`room_site_unestablished`, and `plan`, `plan_digest` and `room_request` remain
null. Top-level geometry and delivery diagnostics describe the last evaluated
origin; the attempt list preserves the earlier outcomes. This result says
only that the finite search did not establish a complete handoff under the
requested mode and limits.

## Account for earlier placements

Add this boolean to the query object to request delivery sequencing:

```json
{"sequence_deliveries": true}
```

Omission or `false` preserves the existing output, request/plan artifacts and
analysis identity. Explicit `null`, strings and numbers are refused. The opt-in
uses the same observation and work allowance, with no additional native read.

With `minimize_delivery_cost` omitted or false, the initial globally selected
items stay fixed. Sequencing removes each earlier
placement's target from the captured graph, including when that target covers
an item that has not yet been delivered. Every later route must still satisfy
the original `max_route_steps`. This is a conservative target-removal model;
it does not assert that every type of native furniture actually blocks walking.

The planner first checks the batch executor's canonical order: after each step,
choose the lexically first slot whose dependencies are satisfied. If that order
works, the normalized request and exact plan remain byte-identical. Otherwise,
the planner chooses a complete feasible order and adds dependency edges that
force it. All original edges, items, targets, material/subtype selectors,
exclusions and distance constraints remain intact. It never relaxes a caller's
dependency to make a plan work.

The deterministic policy is
`preserve-canonical-else-reverse-feasible-sinks/1`. Its reverse phase chooses
dependency sinks that remain deliverable when every other remaining target is
blocked. It requires at most `N*(N+1)/2` reverse route probes; the initial check
and complete forward replay add at most `2*N`. The final order is replayed
forward before publication. The search is complete for the fixed selected
items and this monotone target-removal model; it does not search alternative
item assignments.

Opted-in results add `delivery_sequence`:

| Field | Meaning |
| --- | --- |
| `status` | `preserved`, `reordered`, `blocked`, or `not_attempted` when initial allocation already returned shortage/unestablished targets |
| `original_request`, `original_request_digest`, `original_plan_digest` | Complete normalized input constraints and identity before sequencing; the plan digest is null when no initial assignment exists |
| `effective_request_digest` | Identity of top-level `request`, including any additional dependency edges |
| `original_order`, `order` | Original canonical order and the complete accepted delivery order |
| `routes` | One complete prefix-route record per accepted step, with exact item/source/target, route steps, blocked-target count/digest and path witness |
| `total_delivery_route_steps` | Sum of forward routes after earlier targets are removed |
| `blockage` | Remaining slots and infeasible final-step candidates when no order exists for the fixed selections |
| `witness_digest` | Commitment to the complete sequence report, including both request identities, order, all prefix witnesses, outcome and work accounting |

When order changes, top-level `request` and `plan` are the **effective** artifacts.
Keep that pair together, and retain `delivery_sequence.original_request` for
inspection. The initial `assignments` and `total_route_steps` remain the globally
optimal assignment and cost in the original graph. Prefix routes may be longer;
the sequencer does not minimize their total. These two costs have different
meanings and are reported separately.

## Search alternative items and minimize complete delivery cost

To optimize both the exact item choices and their dependency-respecting delivery
order, enable the following options on the same query:

```json
{
  "sequence_deliveries": true,
  "minimize_delivery_cost": true,
  "delivery_search_nodes": 4096,
  "require_optimal_delivery": true
}
```

These fields belong inside the existing `query` object alongside its kind,
fortress identity and complete slot request. Minimization requires
`sequence_deliveries=true`. An explicit node limit or true strict-proof flag
requires minimization. The node ceiling is 1..4096, defaulting to 4096. Null,
nonboolean flags, invalid combinations and out-of-range node limits refuse
before source access. Omitted or false minimization preserves the existing
initial-matching or fixed-item sequencing mode.

The objective is the sum of shortest modeled routes at each delivery, after
earlier placement targets are removed. The optimizer considers the complete
admitted inventory and preserves every original selector, exclusion, target,
dependency and route/distance limit. It may choose a different item and
strengthen dependencies to preserve a complete selected order. Equal-cost
ties retain the first deterministic incumbent; no global lexical optimum among
joint schedules is claimed.

This can recover a layout that fixed-item sequencing reports as blocked.
For example, a nearer chair can become trapped behind an earlier bed placement,
while a farther eligible chair remains deliverable. It can also reduce a
complete layout's delivery cost even when the initial route matching was already
globally minimal for the unchanged map. Initial route cost and actual prefix
delivery cost are separate quantities.

The `delivery_optimization` object exposes `initial_complete_cost`,
`best_complete_cost`, `cost_lower_bound`, `absolute_cost_gap`,
`cost_optimality_proven`, `proof_basis`, search counters, node-limit status
and a source-bound witness. An already verified baseline that attains the exact
matching lower bound returns a zero-node proof without rebuilding the graph.

| Outcome | Top-level status | Export |
| --- | --- | --- |
| Complete cost optimum proved | `allocated` | Complete selected plan, assignments, effective request and delivery routes |
| Node cutoff with complete incumbent; strict proof disabled | `allocated` | Complete forward-verified incumbent, explicit lower bound/gap and unproved optimality |
| Node cutoff with no incumbent, or unproved incumbent with strict proof enabled | `delivery_optimization_incomplete` | No plan, plan digest, assignments or selected route certificate |
| Complete search proves no assignment/order in the captured model | `delivery_assignment_blocked` | No plan or partial sequence; scoped infeasibility proof |
| Initial static shortage or unestablished target | Original status | Optimization is `not_attempted` |

Strict mode is an export rule: an initial feasible baseline is not leaked as a
plan while its optimality remains unproved. Best cost and gap can remain
diagnostic. A search-node cutoff is distinct from exhausted work or wall time,
lost authority, cancellation or a response that cannot fit. Those hard failures
return an error without publishing an incumbent.

The immutable baseline stays separately identified by original request and plan
digests, initial route cost and initial sequence status. Selected initial routes
describe the selected items; `delivery_sequence.total_delivery_route_steps`
describes their complete prefix-route cost. Joint selections declare the joint
optimization policy in `delivery_sequence.policy`, with the existing forward
route witness format named by `route_witness_policy`. The sequence, optimizer
and final analysis witnesses bind the source, original/effective artifacts,
options, search and complete forward witnesses.

Retain the selected plan together with its top-level effective request for
the existing constrained batch intake. Optimization is not part of retained
review checking, recovery or placement. It reserves no items and does not
establish native hauling-time optimality, future native routes or placement
success. See the [Rust optimizer contract](FURNITURE_DELIVERY_OPTIMIZATION_RUST.md).

## Interpret the complete result

The result is atomic and never returns an executable subset of the requested
layout. The following table describes initial matching and fixed-selection
sequencing; joint optimization also uses the outcome table above.

| `status` | Established result | Plan and shortage |
| --- | --- | --- |
| `allocated` | Every slot has a distinct eligible item and an accepted modeled route; `model_feasible=true` | Complete `plan`, `plan_digest` and assignments; null shortage |
| `shortage` | All targets are supported, but the complete observed candidate graph cannot fill the layout; `model_feasible=false` | Complete competing-slot shortage with all neighboring candidate IDs/evidence; no plan or assignments |
| `target_unestablished` | At least one target is outside the captured region, hidden, unallocated or excluded by the route policy | Named `unestablished_targets`; null feasibility, maximum assignable count, compatible counts, shortage and plan |
| `delivery_order_blocked` | The initial assignment exists, but those fixed selected items cannot satisfy any order respecting the original dependencies in the target-removal model | Initial assignments/cost remain diagnostic; null plan, plan digest and shortage; no partial sequence routes |

For opted-in results, `model_feasibility_scope="initial_observed_candidate_graph"`
makes the initial matching claim explicit. A `delivery_order_blocked` result can
therefore retain `model_feasible=true` and a full maximum-assignable count while
`delivery_sequence.candidate_model_sequence_proven=false`. This does not claim
that another item assignment cannot work. Inspect the result status and plan
before attempting the handoff. An initial shortage or unestablished target
retains its original status and reports sequencing as `not_attempted`.

An allocated response includes `total_route_steps`, a route-step count for each
assignment and a `route` object containing source and target coordinates, the
step count, `path_witness` and whether that selected route touches the observed
region boundary. The witness commits to the deterministic target-rooted shortest
path under the declared path and terrain policies. It is not a native unit path.
Every selected native item also carries its canonical entity ID, generation and
revision.

`compatible_counts` counts the complete route-qualified candidates for each
supported slot. `summary.candidate_items` and
`item_counts_by_primary_policy_reason` describe the separate inventory policy;
an item classified as eligible furniture can still fail a particular target's
route or slot constraints. Shortage evidence covers the whole deficient slot
group, and `summary.maximum_assignable` reports the maximum filled count without
turning that partial count into a placement plan.

The result includes the normalized `dfmcp.furniture-request/1` and its existing
ASCII-canonical digest. The separate `analysis_digest` binds the session, full
anchor, enclosing source, map digest, normalized request, route and supply
policies, objective and effective work/route limits. Opted-in analysis additionally
binds the original and effective request/plan identities, sequencing policy,
model, outcome, order and complete sequence witness. A citizen-only change still
changes the enclosing source identity and path witnesses. A change to terrain outside the selected
path changes the map identity and path witness. Disappearance and reappearance
of a native item retain the enclosing state's generation history.

## Observation and route scope

The supply policy remains `direct-ground-unattached-singleton-furniture/1`.
Candidates are supported singleton furniture directly on the ground with known
material, bounded coordinates, only the observed ground flag, no container or
building holder, no observed contained items and no actual job attachment.

The route policy is `observed-dry-cardinal-floor-stairs/1`. It admits visible
floor/stair tiles with no observed liquid depth, building or unit occupancy and
nonzero walkability. Horizontal edges are cardinal. Vertical edges require
complementary observed stairs. Hidden or uncaptured tiles, ramps, diagonals and
unsupported shapes do not establish a route. Stable flattened tile indices
resolve shortest-path ties under
`target-rooted-bfs-stable-tile-index/1`.

The observation is one bounded region, with at most 16,384 tiles and at most 128
tiles per axis. The response names that region and explicitly excludes paths
outside it. A shortage therefore describes the declared conservative model in
this captured region. A missing route does not prove that the game's pathfinder
cannot reach an item by a route outside the observation or by unsupported
movement. Native hauling, worker eligibility, unobserved native flags, quality,
wear, continued item availability and successful construction remain unknown.

An unsupported target has a different evidence status from a supported target
with no compatible item. `target_unestablished` prevents an unknown target from
becoming a complete candidate-shortage claim.

## Check the room before placement

A route across a staircase can be valid for hauling while the staircase is
unsuitable as a bedroom floor. Set `room_terrain` to check the entire declared
room in the same spatial observation. For example, the following request
checks a bed target, two additional floor cells and two walls.

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "furniture_route_allocation",
    "world_folder": "region1",
    "site": 2,
    "slots": [{"name": "bed", "kind": "bed", "target": [10, 10, 0]}],
    "sequence_deliveries": true,
    "room_terrain": {
      "region": {"origin": [8, 8, 0], "size": [6, 6, 1]},
      "floors": [[9, 10, 0], [10, 10, 0], [11, 10, 0]],
      "walls": [[9, 9, 0], [10, 9, 0]]
    }
  }
}
```

The optional object has the same closed shape as the terrain in a
[construction request](ROOM_CONSTRUCTION_MCP.md). Select one level with at
most 4,096 cells, inside world dimensions. Include every target in the
nonempty floor set and supply an explicit wall array, possibly empty. The
sets must be disjoint and free of duplicates. Unselected cells make no
terrain claim. The existing 8,192-node and 128 KiB query shape limits still
apply, so large regions may require a sparse selection.

The `room_preflight` result reports full counts for both sets and up to 64
deficits in canonical floor-then-wall order. Check `deficits_truncated` for
omitted examples. A visible mistake takes precedence over unknown cells,
which retain an independent count. The checks use the same dry, undesignated
floor and unoccupied wall criteria as the joint completion monitor.

| Terrain status | Result when furniture alone is feasible |
| --- | --- |
| `matched` | Return `plan` and `room_request` together if the selected delivery mode allows export. |
| `mismatch` | Return `room_terrain_mismatch` and inspect visible shape, liquid, designation or wall occupancy conflicts. |
| `unknown` | Return `room_terrain_unknown` and refresh the capture to cover hidden, unallocated or uncaptured requirements. |

A shortage, unsupported target, blocked delivery or strict optimization
cutoff keeps its own status. A terrain match cannot override it. The
`model_feasible` field and delivery evidence describe the furniture model.
Only `room_preflight.handoff_available` indicates that the pair is available.
The combined analysis digest binds the preceding furniture analysis and map,
the normalized room intent with effective dependencies, and the assessment.
Work includes map verification, room volume and selected cells within the
same ceiling. Output overflow refuses the entire result.

For a successful result, import both artifacts into the furniture host.

```python
arguments = {
    "furniture_plan": json.dumps(result["plan"]),
    "room_request": json.dumps(result["room_request"]),
}
```

Opening validates the exact items on fresh inventory. It does not carry
forward a terrain guarantee. Use the [joint room monitor](ROOM_COMPLETION_MCP.md)
after placement to verify the retained original room and its furnishings.

### Require an approach after all deliveries

A bed placed across a narrow corridor might isolate the furniture beyond
it even when delivering the farthest item first succeeds. Set
`"room_entrance": [9, 10, 0]` alongside `room_terrain` in the example above to
check finished access. Choose a required floor outside all placement targets.
Include the connecting floor cells in the declared set.

The query removes **all** proposed targets and runs one bounded flood from
the entrance. It travels only through observed candidate floors in the set,
using same-level cardinal moves. Each slot needs a reachable adjacent floor.
Shortest step count wins, with the lowest x-fastest row-major index breaking
ties. Results are in lexical slot order. The entrance itself can be a
zero-step approach. The shared work limit includes projection and flood.

Inspect `room_preflight.access`. A matched room exports its pair only when
the optional access check returns `all_reachable`. An excluded entrance or
a disconnected approach produces `room_access_unestablished` for an otherwise
deliverable layout. Individual approaches and distances identify the blocked
slots. With incomplete or conflicting terrain, `terrain_not_matched` records
that the access search did not run. The analysis digest covers the entrance
and its result through `access_digest`; the room intent digest independently
binds the declared entrance, so changing it changes the durable original goal.

A successful access-aware result exports
`dfmcp.room-construction-request/2` with the exact `entrance`. Pass its
`room_request` and `plan` together to the furniture host. The entrance survives
exact-plan intake, placement and reopening; the original joint room monitor
requires the same access model in each qualifying sample. The query marks
`required_by_room_intent=true` and `required_by_completion_monitor=true`.
`retained_in_room_request` follows handoff availability and is true only when
the complete request is exported. These fields describe the proposed objective,
not an already-created monitor.

Omitting `room_entrance` preserves the existing version 1 request, identity and
terrain-and-furniture policy. A failed preflight exports no partial request.
This conservative model excludes paths through undeclared tiles and does not
establish actual dwarf movement, room ownership or permanent access. Planning
evidence remains historical: later joint samples must establish access again.

## Exact placement handoff

Save the complete returned `plan` and top-level **effective `request`** together,
retaining the original request, source, canonical item handles and route
witnesses for review. In the
[native batch MCP host](FURNITURE_BATCH_MCP.md), pass the exact complete objects
as the JSON-string `furniture_plan` and `furniture_request` arguments to
`fortress.open_session`. The [constrained handoff guide](FURNITURE_HANDOFF_MCP.md)
includes the dedicated executable and operator configuration.

The pair must have identical complete slot names, kinds, targets and dependencies,
with no selected ID excluded by the request. A sequenced plan must use the
top-level effective request; `delivery_sequence.original_request` may describe a
different dependency graph. These checks run before native contact. One fresh
operations capture then validates every fixed item against the complete supply
policy and its request constraints, without running another allocation. The
selected IDs, strengthened dependencies and normalized plan digest stay exact.
The existing `dfmcp.furniture-plan/1` and `dfmcp.furniture-request/1` digests agree
with the established Python codecs, including non-ASCII world names in requests.

A missing or ineligible fixed item refuses intake without substitution or a
partial batch. It does not claim an inventory shortage or that no alternative
assignment exists. After a successful intake, the retained handoff pins the
fresh source's native item type, material and subtype, and checks these alongside
the request's same-level and distance limits on later placement observations.

Passing only `furniture_request`, or a standalone `room_request` containing it,
retains the existing **new geometric allocation** behavior. It can choose
different items and does not preserve this selected-item sequence proof.
Passing only `furniture_plan` retains the legacy exact-item batch behavior,
including its dependencies, without carrying the request's material, subtype
or distance constraints into the handoff. For [joint room monitoring](ROOM_CONSTRUCTION_MCP.md),
pass `furniture_plan` alongside `room_request` with the effective `request` in
its `furniture` field. Omit the separate `furniture_request` argument.

The fresh operations handles do not establish continuity with the earlier
spatial canonical generations. The pair also does not carry the observed route
graph, route witnesses or `max_route_steps` as native effect preconditions.
Those remain historical review evidence. Each placement requires fresh exact
observation and review in the separately configured furniture/1.19 effect
session. Allocation creates no reservation, prepared MCP plan, effect authority
or production admission. Follow
[`FURNITURE_COMPLETION.md`](FURNITURE_COMPLETION.md) to monitor the complete
original layout after its placements have registered.

Ordinary routes are evaluated in the current observation. Sequenced routes also
account for earlier declared placement targets within that same captured model.
Other future changes and actual game behavior can still block a route.
`future_routes_preserved=false` and
`delivery_sequence.future_routes_guaranteed=false` retain this limitation;
modeled sequencing is not a promise of future native reachability.

## Shared work and whole-response budgets

One work allowance covers complete-source admission, inventory classification,
route searches, global matching, optional sequencing or joint optimization, and
complete forward path witnesses. The allowance is never renewed between allocation and sequencing.
`maximum_work` can
lower the 10,000,000-unit ceiling. The normalized request and plan artifacts must
each fit 16 KiB. No full slot-by-inventory or slot-by-terrain matrix is retained;
bounded per-slot route choices feed the exact global matcher.

Admission checks the complete source, including graph records and backing facts,
before source hashing under the original negotiated source allowance. The
`source_records` and conservative `source_bytes` charges are exposed separately
from the response's serialized size. Presentation uses the remaining byte and
token allowance after the required Agent Turn, active work and response metadata
have been reserved. Reducing the response allowance cannot enlarge the source
allowance.

`limit` and `continuation` are not accepted. If a complete assignment, shortage,
unknown-target response or full sequence certificate cannot fit, the query
refuses without a partial plan or partial sequence.
The caller can request a smaller complete layout or increase a permitted output
budget and retry against the same published source.

## Verification scope

Retained-original regressions exercise an actual recipe-to-excavation survey,
then a fresh completed-terrain observation and exact original-room delivery.
They cover version 1 and 2 constraints, fixed-plan validation, sequence and
optimizer dependency conflicts, shortages, unknown terrain, final access,
strict mode exclusions, fortress scope and shared source/work/output bounds.
See [current executed evidence](../IMPLEMENTATION_STATUS.md) for their results.

Adapter tests exercise route-qualified global matching, deterministic witnesses,
disconnected and stair-connected terrain, complete shortages, unsupported
targets and bounded authority/work. MCP query tests exercise the actual closed
parser and presenter against decoded coherent spatial/citizen observations:
global material competition, source and terrain identity, exact artifact digest
parity, item generation reuse, explicit unknown targets and independent source
and response allowances. Sequencing tests exercise blocked corridors, original
dependency conflicts, exact native batch decoder/order compatibility, longer
post-placement routes, complete 32-step certificates, original/effective digest
binding and shared work/output cutoffs. The geometric solver's independent exhaustive graph
oracle remains applicable to the shared exact matcher.

Joint-optimization regression source adds alternative-item rescue, complete-cost
improvement, strict/cutoff behavior and source/output-bound checks. These new
Rust tests were not executed in their authoring turn; see
[the current evidence](../IMPLEMENTATION_STATUS.d/2026-12-07-furniture-delivery-optimization-mcp.md).

These are development component checks. Their results do not establish full
transport or workspace qualification, a native DFHack SDK build, a live fortress
campaign or production admission.
