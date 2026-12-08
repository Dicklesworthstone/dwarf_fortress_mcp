# Bounded joint furniture delivery optimization — adapter source

Owning beads: df-franken-storage-mvcc-54h.4 and
df-dfhack-bridge-plane-c-pic.3/.4.

## Functional increment

The Rust route adapter now exposes explicit joint item/order cost optimization
for new whole-layout proposals. The existing initial global assignment and
fixed-item sequencer remain the baseline. Alternative candidates come from the
complete admitted inventory under the same source/authority/work/deadline owner.

The new search retains original hard selectors and dependencies, uses mandatory
predecessor matching lower bounds, reduces candidates only after current prefix
routing and suffix-item exclusion, and independently replays the complete chosen
order before export. It reports node cutoff, cost bounds/gaps, proved optimum
and complete captured-model infeasibility separately. Strict callers receive no
selected report when optimality is unproved. An initial complete sequence that
already reaches the exact matching lower bound is reused with a charged evidence
clone and zero search nodes, avoiding a second graph build and route scan.

The initial SequencedReport remains immutable and separate from the optional
selected result. No native bridge method, credential, protocol, effect, original
review, custody mechanism or production runner is changed.

See [the adapter contract](../docs/FURNITURE_DELIVERY_OPTIMIZATION_RUST.md).

## Validation posture

Implementation and regression source received independent review. Added test
source includes an independent forward coordinate-BFS oracle over 512 obstacle
masks and 160 constrained domains, fixed-assignment rescue, 9-to-7 and 12-to-8
cost fixtures, strict/node-cutoff semantics, complete candidate inventory,
32 slots, source/generation changes, stair detours, exact work and cancellation.

No execution computer is attached to this turn. Rust compilation, rustfmt,
Clippy and the new Rust tests have **not run**. Independent hosted-JavaScript
checks of fixture mathematics and matching-reduction cases are algorithm
sanity checks only; they are not Rust or Python execution evidence.
No qualification receipt is issued. Full workspace, MCP process, native and
live-game qualification remain open; the broader beads stay open/in progress.
