# Native Tree discovery with a modeled staging approach

The new `scripts/locate_tree_harvest_approach.py` command combines Map/1.5
observations with native Tree/1.21 discovery. It can skip a native-ready tree
disconnected from an explicit staging tile in the selected model, continue to
later roots, and return the complete path to a cardinal neighboring stance of
the actual southeast chopping designation. Native Tree already checks worker
and tool reachability; this adds a caller-selected staging constraint.

The implementation reuses the existing cardinal floor/paired-stair graph and
breadth-first search. One explicit domain contains at most 256 roots and the
route observation at most 4,096 cells. Routes preserve protected regions without
requiring the read-only path to fit the prospective Tree effect ceiling.
Native capture bytes, eligibility facts, exact winner confirmation, host pins,
authority expiry and the complete Tree effect scope remain intact.

## Source and bounds

Three sequential owned connections acquire Map, Tree, then Map evidence.
Both Map endpoints must have identical bytes and manifest. Common fortress,
software, tick and dimensions agree across profiles; generation counters stay
in their own namespaces. Every overlapping cell agrees on presence and shared
raw tile/liquid/dig/temperature fields. Unknown terrain stays unknown and
contradictions refuse publication. Common Map pins and expiry are checked before
opening Tree; the stable host file is rechecked immediately before return.

All bindings, handshakes, root reads, winner confirmation and final Map evidence
share one absolute deadline and ceilings of 272 calls, 48 MiB of wire traffic
and 20 million counted work units. Routing additionally has a one-million-work
ceiling. Complete output must fit 512 KiB. A new combined anchor binds both
source families and route/search policy; standalone Tree continuation is not
reused for a different Map/staging selection.

## Verification scope

The final focused suite passed all **50 tests in 6.395 seconds**, with no skips:
16 new model/workflow tests, 9 independent real TCP/child-CLI tests, 10 existing
strict Tree decoder tests and 15 existing locator tests. Coverage includes
later connected winners, paired stairs, source/cell contradictions, unknown
Map and Tree evidence, no-contact pin/expiry refusal, exact capture types,
host effect/protected restrictions, shared budgets, cancellation and closure.
Actual peer transcripts match reported call/byte consumption across all three
connections; malformed replies, lost/changed winners and final Map/host-file/
credential changes cannot publish a partial result. Independent review found
no remaining functional blocker.

These are Python model/protocol/CLI fixture results. Native SDK, live fortress
behavior, full Rust/repository qualification, production-chain completion and
admission remain unestablished by this change. No effect method, protocol
generation, MCP tool, runtime admission or original acceptance closure is added.
The broader workshop-prerequisite bead stays in progress.

See [operator usage and result contract](../docs/TREE_HARVEST_APPROACH.md).
