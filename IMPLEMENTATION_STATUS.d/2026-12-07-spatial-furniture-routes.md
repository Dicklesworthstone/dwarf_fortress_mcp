# Whole-layout furniture allocation through observed spatial routes

Owning beads: `df-dfhack-bridge-plane-c-pic.3` and `df-dfhack-bridge-plane-c-pic.4`;
related graph/route work: `df-franken-storage-mvcc-54h.4`.

## Functional increment

Current citizen-inclusive spatial/1.8 sessions now accept
`query.kind="furniture_route_allocation"` through the existing `fortress.query`
tool. The adapter combines the existing conservative available-furniture census,
observed dry cardinal floor/stair graph and exact distinct-item global matcher.
It minimizes total shortest modeled route steps across the complete declared
layout, then the item-ID vector in lexical slot-name order. A nearby item behind
a wall cannot win on geometric distance, and generic slots cannot greedily take
the only material-qualified item needed elsewhere.

The normalized request retains unique targets, dependency order, material,
subtype, exclusions, same-level endpoints and each slot's horizontal Manhattan
limit. The separate inclusive `max_route_steps` limit bounds observed delivery
routes, which can detour through paired stairs and return to the target level.
Successful results preserve the existing ASCII-canonical
`dfmcp.furniture-request/1` and `dfmcp.furniture-plan/1` artifact contracts.

Complete assignments include original canonical item handles, generations,
revisions, per-slot route steps and deterministic complete-path witnesses.
Source identity covers the enclosing citizen-inclusive observation, all observed
items and the complete captured map. The analysis digest also binds the session,
normalized request, policies, objective and effective route/work limits. Selected-path
boundary contact is computed from that path, independently of whether some
other reachable tile touches the capture boundary.

All supported targets with insufficient compatible distinct items produce a
complete Hall shortage and maximum assignable count without a partial plan.
Hidden, unallocated, outside-region or policy-excluded targets instead produce
`target_unestablished`, with null feasibility and shortage. These observations
cannot falsely establish an inventory deficit for an unknown target.

Complete-source admission covers entities, edges, chunks, events, backing fact
values and presence/provenance representations before source hashing. Record,
byte, value-depth and frontier bounds apply even to a one-slot request. One
shared work allowance and nonrenewing wall deadline cover source admission,
inventory, BFS searches, matching and selected-path witnesses. One route field
is retained at a time and at most N-squared matching edges survive reduction;
there is no slot-by-inventory distance matrix. Query authority and cooperative
cancellation are checked through execution and before publication.

The live wrapper preserves the original negotiated source byte allowance while
rendering against the smaller remaining Agent Turn allowance. Oversized whole
results refuse without a partial executable subset. The eleven-tool surface,
native commands, effect authority, operations-only query and historical query
allowlists remain unchanged. The geometric allocator uses the same unchanged
matching tail and keeps its existing defaults, costs and artifact digests.

## Verification and limits

All 152 final-source Rust component tests pass, with zero failures, ignored
tests or filtered cases, on the December 7 nightly. The run includes 15 original
global allocator groups, 20 original furniture supply/check groups, 15 new route
allocation groups, 12 new MCP query groups and the existing 90 runtime,
presentation, parser and Agent Turn groups. The latter 90 were rerun against the
new actual adapter; the earlier pre-feature result is not substituted for this
execution.

The new route oracle independently computes all-pairs Floyd-Warshall distances
and exhaustive assignments: 512 comparisons cover 128 established-root obstacle
maps under four route caps, followed by 120 varied material/subtype/distance
inventories. The legacy matcher's 4,096-graph exhaustive oracle also passes.
Other executed cases cover disconnected nearer supply, paired/unpaired stairs,
complete competing-slot shortages, unsupported targets, full source and item
generation identity, exact work boundaries, every cooperative callback abort,
source record/byte/value-frontier refusal and the maximum reduced candidate
graph. Query tests exercise actual closed parsing, exact legacy/Python artifact
digests, canonical handles, effective-limit identity and separate source/output
admission.

The compiler is `rustc 1.102.0-nightly (d25cb0721 2026-12-06)` with
`cargo 1.102.0-nightly (17f7fa48a 2026-12-05)`. The locked offline component run
completed in 51.45 seconds, including compilation. Its 552 bound source records
and 37 byte-identical copies were verified before and after execution without
drift. Source manifest SHA-256:
`81af0f5d01c3625d847f0c75c055b5ab99b58a1067c8c0d9961c54e4f100c223`.
Raw test-log SHA-256:
`ffe4bb75af590463af6d91994069c58372197e1d01ae02476f0db73af44ca47b`.

The harness compiles the actual full core, world, intent and adapter libraries,
complete furniture runtime/presentation modules, the new spatial query and
legacy shared presenter. Private allocator/supply/route tests use exact original
module copies with other adapter APIs reexported from the actual library.
The parser, admission provenance and parent anchor renderer use exact excerpts.
This is component execution, not an original full adapter crate-unit run or a
complete FastMCP host/executable build.

Scoped latest-nightly formatting, JSON parsing and whitespace checks pass.
`scripts/verify.sh` passed the integrity, source/status, static contracts,
operating-model, native bridge, live-read/admission and closed-dependency gates,
then stopped at bead coverage because `br` is unavailable. The closed dependency
universe is unchanged. Full workspace dependencies, including the pinned
FastMCP Git dependency, are not available in the offline cache.

The query makes no native capture and creates no reservation or prepared MCP
effect plan. Its observed route does not establish native hauling, worker
eligibility, successful construction or continued item availability. Later
placements can obstruct routes; `future_routes_preserved=false` is explicit.
Every placement still requires fresh exact review in the separately configured
furniture/1.19 workflow. No full CLI/transport, workspace, native SDK, live game
or compatibility/admission qualification is inferred from component checks.
The compatibility registry remains empty and no owning bead is closed.

See [request, result and placement handoff](../docs/FURNITURE_ROUTE_ALLOCATION_MCP.md).
