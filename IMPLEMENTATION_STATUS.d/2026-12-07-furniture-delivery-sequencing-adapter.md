# Complete fixed-selection furniture delivery sequencing in Rust

Owning beads: `df-franken-storage-mvcc-54h.4`,
`df-dfhack-bridge-plane-c-pic.3` and `df-dfhack-bridge-plane-c-pic.4`.

## Functional increment

An initially optimal furniture assignment can still have no usable execution
order: placing furniture near an entrance can obstruct later deliveries, or
cover an item that has not yet been hauled. The Rust route allocator now exposes
`plan_sequenced` and `plan_sequenced_with_check` to evaluate the complete selected
layout after every earlier placement target is removed from the observed graph.

The additive result retains the original allocation report and initial-route
objective, an effective request, optional typed delivery evidence and cumulative
work usage. It does not reassign items or relax material, subtype, exclusions,
same-level endpoints, Manhattan limits, route limits or original dependencies.
The original allocation API and default report stay unchanged.

The sequencer first replays the exact canonical execution order: the lexically
first ready step after each preceding step. An already feasible order retains
the normalized request and plan meaning unchanged. Otherwise, a reverse search
chooses a feasible dependency sink under the worst remaining target prefix, then
repeats on the remaining slots. A feasible sink can move to the end of any
feasible ordering because every other delivery only loses an obstruction. This
establishes completeness for the fixed-selection monotone model without a
factorial permutation search.

The search has at most N*(N+1)/2 reverse route probes for N <= 32. It preserves
every original dependency and adds a chain only when a different order is
needed. Independent forward replay verifies the complete resulting order,
source-item availability and inclusive route limit. A failed prefix never
becomes a partial successful sequence certificate.

Typed outcomes distinguish preserved and reordered complete sequences from a
blocked fixed selection. Blockage identifies remaining slots and infeasible
final candidates; it does not claim a global inventory shortage or exclude
different item assignments. Existing initial shortages and unestablished
targets retain their original evidence and do not become sequence successes.

One charged adjacency projection is built from the same observed dry cardinal
floor/stair policy. Prefix searches retain bounded state and stable tile-index
ties. Every successful route witness commits to the complete enclosing anchor,
source and captured map, canonical item identity/generation/revision, route
limit, sequence policies, removed-target prefix and every selected coordinate.

The same Work instance and nonrenewing deadline cover complete-source admission,
initial allocation, ordering, dependency compilation and witness construction.
Current Query authority and cooperative cancellation remain required; there is
no native read, mutation, reservation, clock advance or admission change.

## Verification and limits

All 63 actual-source adapter component tests pass on the December 7 nightly:
15 existing allocation, 20 supply, 15 route-allocation and 13 new sequencing
groups. Scoped rustfmt, whitespace and independent source review also pass.
The sequencing groups cover exact
FurniturePlan decoding/order compatibility, the b/a/c first-ready distinction,
doorway and source-item blockers, original dependency conflicts, post-placement
route limits and stair detours, the 32-slot/528-reverse-probe case, 500 independent
coordinate-BFS/permutation comparisons, complete witness reconstruction,
full-source/generation binding, exact cumulative work, every cooperative
cancellation checkpoint and deadline exhaustion before sequencing.

The focused run compiles the actual full adapter dependency under a locked,
offline component harness, with one compiler and debug/incremental compilation
disabled. It completed in 37.37 seconds (8.25 seconds in tests), with zero failed,
ignored or filtered tests. Before/after checks preserved all 547 source records,
33 exact source copies and 11 generated/harness records. The original formatted
source survived a temporary host outage and was the source actually executed;
temporary reconstruction candidates were not used.

Evidence is retained under `target/furniture-component-harness/`:

- `sequence-adapter-results.json`
- `sequence-adapter-tests.log`
- `sequence-adapter-source-manifest.json`

Manifest SHA-256:
`f8b07337a3876f90e396d72aedee9daef3de6c585de6dec5af20fcddcf09dcb8`.
Raw test log SHA-256:
`25d68e682a9971a263ca89e0f259136de115f85ef9305508ca0fcb5f5aaa253a`.
These are focused component results, not a full workspace qualification receipt.
The earlier 152-test result still applies only to predecessor e42da05.

The unchanged Python sequencing/reference/review/CLI suite was freshly executed:
all 33 tests passed in 1.080 seconds. Those results establish the reference's
component behavior, not execution of the new Rust implementation.

This increment exposes a Rust adapter API. Public MCP opt-in follows separately.
The deletion model is conservative and does not certify the native walkability
of a particular furniture type. It proves neither later-world route stability
nor actual hauling or placement success; fresh exact effect review remains
required. It does not jointly optimize selected items and execution order or
minimize post-placement delivery distance.

Full workspace/transport, native SDK, live fortress and production admission
qualification remain open. The registry remains empty, and no owning bead is
closed by this component increment. See [the API and model
contract](../docs/FURNITURE_DELIVERY_SEQUENCING_RUST.md).
