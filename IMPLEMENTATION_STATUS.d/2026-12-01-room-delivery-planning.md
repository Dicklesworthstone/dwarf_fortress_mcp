# Sequence and optimize complete-room deliveries

Owner: `df-dfhack-bridge-plane-c-pic.4` (remains in progress).

The complete-room workflow now connects the existing route sequencer and
bounded joint item-assignment/order optimizer to original room handoffs and
whole-room assessment. The default remains fixed order with the exact v1
request and packet bytes. Explicit creation options are:

- `--sequence-deliveries`: add precedence edges needed to deliver the complete
  room without stranding a later selected item.
- `--minimize-delivery-cost`: jointly choose items and a feasible order under
  the existing bounded captured-route cost model; requires sequencing.
- `--require-optimal-delivery`: publish no executable plan or handoff until
  minimum cost is established; requires optimization.
- `--delivery-search-nodes 1..4096`: bound optimizer search; the shared work and
  wall allowances still apply.

One original map/inventory acquisition feeds allocation, review construction,
versioned room binding and complete-room assessment. Whole-room terrain and
all original furnishing constraints remain binding even when the optimizer
finds a low-cost assignment. Reports expose the selected policy, added edges,
effective request identity, cost proof/gap and search mode.

Offline `bind --allow-added-dependencies` accepts an independently selected
sequenced review using the v2 policy. `inspect` derives and reports its exact
binding. `check` reuses the frozen selected items and order; it cannot accept
creation-mode options, rerun a solver or substitute an available spare. An
operator may separately initialize the existing durable room-backed batch with
the resulting complete handoff.

## Executed evidence

~~~sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -W error -m unittest \
  test_room_route_handoff test_room_route_workflow test_room_route_delivery -v
~~~

All 48 methods pass with no skips: 15 existing handoff, 18 existing workflow and
15 new delivery tests. The new functional fixtures demonstrate:

- A four-furnishing room stranded by fixed order becomes ready after sequencing.
- A six-furnishing room whose initial assignment cannot be sequenced becomes
  ready after joint assignment/order optimization, with proven modeled cost 13.
- A strict one-node search cannot export a partial plan, review or handoff.
- A contradicted original room wall blocks readiness despite an optimized route.
- Frozen checks work with every allocator/optimizer forbidden and refuse to
  replace a missing selected item with a spare.
- All 32 furnishings fit complete v2 artifacts, assessments and workflow output.
- Mode combinations, exact work boundaries, cancellation, late authority loss,
  one-attempt output and actual offline CLI/hash-seed stability are enforced.

A separate comparison against the preceding modules establishes byte-identical
default v1 handoff, create, check, offline bind and inspect packets. Independent
source review found no blocking defect.

The 60 handoff/frontier/batch tests also pass; the overlapping 15 handoff tests
make 93 distinct room tests across the two commands, including 19 new methods.
The concurrent Tree-discovery implementation was preserved byte-for-byte and its
25 tests pass separately. All room evidence uses the actual Python algorithms
and storage/coordinator with explicit acquisition/native test ports.

Full qualification remains unestablished: the mandatory baseline stops at the
missing `br` executable, exact offline Rust dependencies were unavailable, and
the execution host repeatedly disconnected or exhausted shared storage. No
live-game, native/SDK, Rust/MCP or production-admission claim is made.

See [CLI and policy examples](../docs/ROOM_ROUTE_WORKFLOW.md) and
[durable handoff execution](../docs/ROOM_ROUTE_BATCH.md).
