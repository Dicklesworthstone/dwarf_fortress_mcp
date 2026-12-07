# Sequence complete furniture deliveries against the observed route model

The Rust adapter can now keep an entire selected furniture layout deliverable
in the declared captured-terrain model after earlier placements. This closes a
practical gap in initial route allocation: placing furniture near an entrance
first can block the route or cover the source item for a later placement.

Owning beads are `df-franken-storage-mvcc-54h.4` and
`df-dfhack-bridge-plane-c-pic.3/.4`. This is a bounded read-only proposal. It
does not add a native method, effect, reservation or admission capability.

## Additive adapter API

`furniture_route_allocation::plan_sequenced` accepts the same published spatial
state, original `OperationContext`, fortress identity, furniture request and
`Options` as `plan`. `plan_sequenced_with_check` additionally accepts the same
foreground owner-check callback as `plan_with_check`.

Both return `SequencedReport`:

- `original` retains the unchanged initial `Report`: normalized original
  request, globally chosen distinct items, original canonical item handles,
  initial routes and initial work accounting.
- `effective_request` is the complete request to retain and export with those
  same item selections. Only dependency edges may be added.
- `delivery_sequence` is present only after a complete initial allocation.
  It records the original and effective orders, complete prefix-route witnesses,
  probe counts, delivery lengths and an explicit preserved/reordered/blocked
  outcome.
- `work_units` counts the entire operation, including initial source admission
  and allocation, ordering, dependency validation and forward replay.

The existing `Options`, `Report`, `plan` and `plan_with_check` contracts and
default work accounting remain unchanged. Initial shortage and unestablished
target results pass through without a sequence or changed work accounting.

## Fixed-selection model

The model `captured-route-graph-delete-placed-targets/1` removes the target of
every earlier placement from the captured dry cardinal floor/stair graph. A
source covered by an earlier target becomes unavailable too. This deliberately
conservative model does not assert the native walkability of individual
furniture kinds or simulate advance hauling.

Every original item selection, target, material, subtype, exclusion,
same-level endpoint constraint and Manhattan limit remains fixed. Each later
delivery must also fit the original `max_route_steps` after its prefix is
removed. Initial allocation still minimizes initial summed route distance;
sequencing does not search alternative items or minimize later delivery cost.

| Sequence status | Result |
| --- | --- |
| `preserved` | The original canonical execution order works. Request and plan artifacts keep their original bytes. |
| `reordered` | A complete modeled order exists. Its predecessor chain is added while retaining every original dependency. |
| `blocked` | No dependency-respecting order works for these fixed items and the declared route limit. The complete initial assignment remains diagnostic; consumers must publish no executable plan or plan digest. |

A blocked sequence has no partial order, prefix certificate or delivery total.
Its blockage names the remaining slots and dependency sinks whose final delivery
could not pass. It is distinct from inventory shortage. A different allocation,
larger observed region or native movement model may behave differently.

## Deterministic complete search and replay

The policy is `preserve-canonical-else-reverse-feasible-sinks/1`. The original
canonical order chooses the lexically first ready step after each removal,
matching `FurniturePlan::ordered_steps`; it does not process ready nodes in
batches.

If that order fails, search backwards. Choose the lexically greatest remaining
dependency sink whose selected item can reach its target with every other
remaining target blocked, append it to the suffix, and repeat. At most
`N*(N+1)/2` reverse route probes are needed for at most 32 slots. A feasible
sink can move to the end of any feasible order: other deliveries only lose
blockers, and the sink has already passed the worst remaining prefix. Thus a
failure to find a feasible sink establishes infeasibility within this fixed
monotone model without factorial enumeration.

After adding the chain, the ordinary request normalizer revalidates all fields
and dependencies. The canonical execution order must equal the chosen order.
An independent forward replay then checks every original dependency and every
delivery under its actual removed-target prefix before returning a certificate.

One bounded adjacency projection is built from the existing `Tile::candidate`
and complementary-stair policy. Probes use target-rooted BFS with stable tile
indices, stop at the requested source or route limit, and retain only bounded
visited/parent state. They do not clone or validate a whole map per sink. Initial
allocation, graph construction, probes, dependency validation and witnesses
share one work allowance, owner callback and nonrenewing wall deadline.

## Source and path witnesses

Every delivery route retains the original item identity, source and target,
actual prefix-specific route length, removed-target count and digest, complete
path witness and selected-path boundary contact. The witness binds the full
canonical anchor, enclosing source, complete captured map, route/sequence
policies, item entity generation and revision, route limit, blocked prefix and
every coordinate of the selected item-to-target path.

These are deterministic content commitments, not independent acquisition
attestations. Source admission and retained generation semantics are those of
the existing whole-layout allocator. Native pathfinding, future routes, worker
eligibility, future item availability and construction success remain unproved.
Every eventual placement still requires its own fresh exact review and normal
effect custody. The effective request and original selected items must stay
together in any exported `dfmcp.furniture-plan/1` artifact.

## Validation scope

Focused tests cover the doorway blocker, source-item coverage, original
dependency conflicts, longer prefix routes, paired stairs, unchanged canonical
artifacts, exact actual execution order, all 32 slots and the quadratic probe
bound. A 500-instance independent coordinate-BFS/permutation oracle checks
fixed-assignment feasibility and each returned route length. Additional cases
cover full-source/generation/route-limit witness binding, exact cumulative work,
every owner-check cancellation boundary and a deadline exhausted before
sequencing. Execution results and source identities are recorded in
Implementation Status; these tests do not establish native or live qualification.

The existing [Python sequencing workflow](ROUTE_FURNITURE_SEQUENCING.md)
describes the same fixed-selection model and its separate retained-review and
execution-prefix integrations.
