# Optimize complete furniture deliveries in Rust

Owning beads: `df-franken-storage-mvcc-54h.4` and
`df-dfhack-bridge-plane-c-pic.3/.4`.

The route allocator now has an opt-in joint search over furniture item choices
and dependency-respecting delivery order. It closes a practical gap between
initial shortest-route matching and a complete deliverable layout: placing an
earlier item can block the route to a later item, while a different eligible
item would still be deliverable.

For example, in a corridor from x=1 to x=11, place a bed at x=4 before a chair
at x=5. A chair at x=3 is closer initially but becomes blocked by the bed.
A chair at x=8 preserves the original dependency and makes the whole layout
feasible. The optimizer can select that alternative before any original plan
is retained.

This is a read-only proposal over one complete captured source. It creates no
native effect, reservation, prepared effect token or admission capability.
The existing initial allocator and fixed-item sequencer remain unchanged.

## Adapter API and immutable baseline

`furniture_route_allocation::plan_optimized` accepts the same published
spatial state, `OperationContext`, fortress identity, `Request` and
`Options` as the existing allocator, followed by:

```rust
OptimizationOptions {
    max_search_nodes: 4096,
    require_optimal: true,
}
```

`plan_optimized_with_check` additionally accepts the existing foreground
owner-check callback. Search nodes are bounded to 1..4096. The original source,
wall-time and work allowances are never renewed between allocation, sequencing,
optimization and complete replay.

The result is `OptimizedReport`:

| Field | Meaning |
| --- | --- |
| `initial` | The unchanged initial `SequencedReport`, including its initial assignment, source handles, original request and fixed-selection sequence outcome. |
| `selected` | A complete `SequencedReport` only when export is permitted. Its item assignment and initial routes describe the selected items; its effective request and complete prefix routes describe their actual delivery order. |
| `optimization` | Search, bound and outcome evidence. Absent only when initial allocation already found an inventory shortage or an unestablished target. |
| `work_units` | Cumulative admission, baseline, optimization and witness work. |

The original report is retained independently from the selected one. Consumers
must use `selected` to decide whether to export a plan. An initial feasible
baseline is not export permission when strict optimization withholds the result.

## Objective and original constraints

The objective is the sum of shortest modeled routes **at each delivery**, after
every earlier placement target has been removed from the captured graph.
The model remains `captured-route-graph-delete-placed-targets/1`.

All original targets, direct dependency edges, item exclusions, material and
subtype selectors, same-level endpoint requirements, horizontal Manhattan limits
and per-delivery `max_route_steps` remain hard constraints. A route may detour
through complementary stairs and return to the target level. The Python API's
additional vertical-distance selector is not added to the Rust request.

The optimizer may strengthen dependencies to encode a complete chosen order.
It never relaxes an original dependency or substitutes an item in a retained
review or executing batch.

Initial route totals and complete delivery totals are different quantities.
The selected initial routes need not minimize initial distance; a longer initial
route can yield a cheaper or feasible complete layout. Numeric cost ties retain
the first deterministic incumbent. No globally lexical optimum among equal-cost
joint schedules is claimed.

## Bounded search and proof

The policy is
`minimum-complete-delivery-cost-bounded-reverse-assignment/1`.
A feasible fixed-selection sequence supplies the initial incumbent. When its
complete delivery cost already equals the initial exact matching lower bound,
the optimizer returns that independently replayed baseline with zero search
nodes. A bounded evidence clone is charged to the same work allowance, while a
second graph build and inventory route scan are avoided.

Search proceeds backward. Each branch selects a dependency sink and an unused
item that can reach its target with all other remaining targets blocked.
For R remaining slots, only the R cheapest currently deliverable unused items
are retained. This reduction happens after routing under the actual blockers,
never by truncating the initial-route choices. The complete qualified inventory
is considered, including items absent from the initial report's selected set.

Exact distinct-item matching supplies an admissible lower bound. Each row uses
routes with its mandatory predecessor targets removed, and excludes items
already consumed by the chosen suffix. These blockers exist in every valid
total order. Matching failure prunes an impossible branch; a bound no better
than the incumbent prunes a nonimproving branch. Reaching the global bound
proves numeric optimality without enumerating all schedules.

Search retains one bounded graph, at most 32 levels of slot/item state, bounded
matching rows and bounded trace material. A route flood is released before the
recursive search descends. Search nodes and ordinary work are separate limits.

Before export, the chosen order is compiled into a normalized effective request
and replayed forward. Every dependency, selected identity, removed-target prefix,
route cap and summed cost must agree. Route witnesses bind the captured source,
canonical item generation/revision and complete prefix path.

## Interpret outcomes

| Condition | Export and proof |
| --- | --- |
| Complete solution reaches a sound lower bound or complete search proves it best | `selected` is present and `cost_optimality_proven=true`. |
| Node limit interrupts search with a complete feasible incumbent; strict proof disabled | `selected` is present, with explicit lower bound, absolute gap and unproved optimality. |
| Node limit interrupts search with no complete incumbent | `selected` is absent; infeasibility is not proved. |
| Node limit leaves an incumbent unproved; strict proof enabled | `selected` is absent; best cost and gap remain diagnostic only. |
| Complete search proves no joint assignment/order | `selected` is absent; infeasibility is scoped to the captured model. |
| Initial inventory shortage or unestablished target | Original outcome remains; optimization is not attempted. |
| Work/deadline exhaustion, cancellation, authority loss or output failure | Return an error; no incumbent is published and no allowance is renewed. |

`DeliveryOptimization` includes node/prune/improvement counters, a deterministic
trace digest, initial and best complete costs, lower bound and absolute gap,
search completeness, node-limit status, proof basis and whether initial item
identities were preserved. `search_complete` includes sound pruning and
lower-bound attainment; it does not mean every permutation was visited.

## Validation and scope

Regression source covers the blocked-corridor alternative, complete-cost
improvements, continued search after a first improvement, strict and permissive
node cutoffs, infeasibility, original selectors, complete inventory scans,
32-slot layouts, same-level endpoints with stair detours, source identity,
shared work and owner cancellation.

The small-domain oracle independently enumerates forward dependency-ready
deliveries and exact item choices using coordinate BFS. It does not repeat the
optimizer's reverse search or matching bounds.

This increment is source-reviewed. The turn that authored it had no attached
execution computer; new Rust compilation, formatting, Clippy and test execution
are not claimed. Full workspace, MCP process, native DFHack and live-game
qualification remain separate. See Implementation Status for current evidence.
