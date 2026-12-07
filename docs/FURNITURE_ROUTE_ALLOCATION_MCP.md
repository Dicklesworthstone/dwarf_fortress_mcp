# Select a complete furniture layout using observed routes

`furniture_route_allocation` chooses distinct observed bed, chair and table items
for every target in a declared layout. It uses the terrain and inventory from one
published citizen-inclusive spatial/1.8 observation, so a nearby item separated
by an observed wall cannot win merely because its coordinates are close. The
solver minimizes the sum of shortest modeled delivery routes across the whole
layout, then breaks ties by the native item-ID vector in lexical slot-name order.
Material-constrained slots participate in the same global assignment.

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

## Interpret the complete result

The result is atomic and never returns an executable subset of the requested
layout.

| `status` | Established result | Plan and shortage |
| --- | --- | --- |
| `allocated` | Every slot has a distinct eligible item and an accepted modeled route; `model_feasible=true` | Complete `plan`, `plan_digest` and assignments; null shortage |
| `shortage` | All targets are supported, but the complete observed candidate graph cannot fill the layout; `model_feasible=false` | Complete competing-slot shortage with all neighboring candidate IDs/evidence; no plan or assignments |
| `target_unestablished` | At least one target is outside the captured region, hidden, unallocated or excluded by the route policy | Named `unestablished_targets`; null feasibility, maximum assignable count, compatible counts, shortage and plan |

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
policies, objective and effective work/route limits. A citizen-only change still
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

## Exact placement handoff

Save the complete returned `plan` object for the existing
[furniture batch workflow](FURNITURE_BATCHES.md), retaining the request, source,
canonical item handles and route witnesses for review. The artifact is the
existing `dfmcp.furniture-plan/1`: its digest agrees with the established Python
codec, including non-ASCII world names in the normalized request. Placement
dependencies remain intact.

The artifact records exact items, targets and dependencies. It does not carry
route, material or distance constraints as future effect preconditions. Each
placement requires fresh exact observation and review in the separately
configured furniture/1.19 effect session. Allocation creates no reservation,
prepared MCP plan, effect authority or production admission. Follow
[`FURNITURE_COMPLETION.md`](FURNITURE_COMPLETION.md) to monitor the complete
original layout after its placements have registered.

Routes are evaluated in the current observation. A selected route may cross
another slot's future furniture location, and later construction can block it.
`future_routes_preserved=false` makes this limitation explicit; dependencies
retain placement order without proving that every later route will remain open.

## Shared work and whole-response budgets

One work allowance covers complete-source admission, inventory classification,
route searches, global matching and selected path witnesses. `maximum_work` can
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

`limit` and `continuation` are not accepted. If a complete assignment, shortage
or unknown-target response cannot fit, the query refuses without a partial plan.
The caller can request a smaller complete layout or increase a permitted output
budget and retry against the same published source.

## Verification scope

Adapter tests exercise route-qualified global matching, deterministic witnesses,
disconnected and stair-connected terrain, complete shortages, unsupported
targets and bounded authority/work. MCP query tests exercise the actual closed
parser and presenter against decoded coherent spatial/citizen observations:
global material competition, source and terrain identity, exact artifact digest
parity, item generation reuse, explicit unknown targets and independent source
and response allowances. The geometric solver's independent exhaustive graph
oracle remains applicable to the shared exact matcher.

These are development component checks. Their results do not establish full
transport or workspace qualification, a native DFHack SDK build, a live fortress
campaign or production admission.
