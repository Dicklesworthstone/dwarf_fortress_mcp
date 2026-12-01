# Create and recheck complete room-backed route plans

Beads: `df-dfhack-bridge-plane-c-pic.3/.4/.5`,
`dfmcp-wp-pln01-spatial-blueprint-layout-pwd` and
`df-franken-storage-mvcc-54h.4` (remain open).

`review_room_routes.py` joins the original room compiler, route allocation,
retained route review and combined room/item/delivery condition. It exposes
create, check, bind and inspect without changing native clients or child room,
furniture and route-review codecs. The complete room plan stays attached.

## Create from one map/inventory acquisition

Supply an existing canonical RoomPlan and its independently selected digest:

```sh
python3 scripts/review_room_routes.py create \
  --room-plan-file room-plan.json --expected-room-plan ORIGINAL_ROOM_DIGEST \
  --origin 0 0 5 --size 64 64 1 --max-route-steps 1000 \
  --timeout-ms 10000 > room-route-report.json
```

Paths, digest and coordinates are illustrative. The region must include every
original floor, doorway, corridor and required bedroom wall as well as candidate
item routes. All room geometry is validated before native acquisition; capturing
only the furniture targets is rejected. Exact source identity and map dimensions
remain checked after acquisition.

Use the existing isolated read-only environment:

```text
DFMCP_ALLOW_UNADMITTED_ROUTE_FURNITURE=1
DFMCP_ROUTE_FURNITURE_ENDPOINT=127.0.0.1:5000
DFMCP_MAP_TOKEN=<operator-configured map read token>
DFMCP_OPERATIONS_PAGED_TOKEN=<operator-configured inventory read token>
```

The default acquisition adapter delegates to the unchanged
`route_furniture_review_runtime.acquire`: two equal paused map/1.5 endpoints
bracket one completely decoded, released operations/1.4 roster on one connection.
That connection closes before allocation or checking. There is no new native
method, credential, protocol selector, retry or automatic game effect. Equality
of paused endpoints is not an atomic cross-profile snapshot.

### Choose a delivery mode explicitly

The default preserves the original request byte for byte and uses the existing
polynomial fixed-order allocator. It emits the unchanged
`dfmcp.room-route-handoff/1` artifact and `dfmcp.room-route-workflow/1` report.

Add `--sequence-deliveries` to search for a feasible deterministic delivery order
for the initial complete item assignment. This can move an item away from another
furnishing target before that target becomes occupied. The existing sequencer
preserves every original dependency and all furnishing constraints; it adds only
the precedence edges needed to retain its chosen order. If that assignment has
no admissible order, creation returns its bounded shortage/blockage result.

For joint item-assignment and order search, also add
`--minimize-delivery-cost`:

```sh
python3 scripts/review_room_routes.py create \
  --room-plan-file room-plan.json --expected-room-plan ORIGINAL_ROOM_DIGEST \
  --origin 0 0 5 --size 64 64 1 --max-route-steps 1000 \
  --sequence-deliveries --minimize-delivery-cost --require-optimal-delivery \
  --delivery-search-nodes 4096 --timeout-ms 10000 > room-route-report.json
```

This reuses the existing bounded assignment/ordering optimizer and its independent
suffix replay. Its objective is the sum of shortest modeled delivery-route
distances as earlier targets become blocked, within the captured conservative
route model. It is not an elapsed-time, native hauling or globally optimal
fortress layout claim. See [OPTIMAL_DELIVERY_ALLOCATION.md](OPTIMAL_DELIVERY_ALLOCATION.md)
for the search, lower bound and proof semantics.

`--require-optimal-delivery` requires `--minimize-delivery-cost`, which requires
`--sequence-deliveries`. The search-node limit is an integer from 1 through 4096;
a nondefault limit requires optimization. Invalid combinations are refused before
file reads or native acquisition. Without the strict proof flag, a bounded search
may return its best feasible complete assignment with an explicit unresolved cost
gap. With the flag, an unproved search emits no handoff and no partial plan.

Both opt-in modes select `dfmcp.room-route-handoff/2` and
`dfmcp.room-route-workflow/2`, even when no extra dependency was needed.
Their `request_binding` reports the original and effective request digests,
added-edge count and derived preservation checks. Every original slot, target,
selector, exclusion, distance bound and dependency survives; only extra
precedence edges are permitted. `original_request_unchanged` is true only when
there are no added edges. Full geometry and the original RoomPlan remain exact.
The v2 digest has a separate domain; a v1 reader cannot silently adopt this policy.

A single structural allowance covers selection, sequencing/optimization, review
sealing, combined-handoff validation, raw room-terrain assessment and independent
delivery replay. Each phase receives only its predecessor's remaining allowance.
The node cap is an additional bound, not a renewal of structural work or wall
time. Artifact export has a separate reservation that the solver cannot borrow.
Authority and wall time are rechecked after serialization and immediately before
the final output attempt.

## Interpret the whole result

Exit zero / `ok: true` means a report, not readiness. Use `result.status` and
`result.plan`, not the nested allocation's successful item selection alone.
The combined status is ready only when the room terrain, all original selections
and the entire frozen delivery order satisfy their captured-model conditions.
Known contradiction is blocked; missing evidence is unestablished. Optimization
proof does not override a blocked or unknown room condition.

A complete allocation may emit a historical `handoff` even when the room is
blocked or unknown. This permits later checks without reselecting items. Its
presence is NOT a ready or executable-plan assertion. Shortage and strict
optimization without a proof emit no handoff, no partial review and no top-level
plan. Reports always retain complete room intent. Historical nested plan fields
retain their narrower scope; only the combined top-level plan is
readiness-conditioned.

To export canonical artifact bytes directly, add `--emit handoff`. For CREATE,
this narrow export refuses unless the whole combined condition is ready. Artifact
exports have no trailing newline; reports/error objects end in one newline.
Retain the report's `result.handoff_digest` independently. The digest is not a
signature, custody proof, observation issuer or authority grant.

## Check frozen intent, without reallocation

```sh
python3 scripts/review_room_routes.py check \
  --handoff-file room-route.json --expected-handoff ORIGINAL_HANDOFF_DIGEST \
  --timeout-ms 10000
```

The complete artifact determines the original room, effective request, selected
items, dependency order, route limit and region. Creation and optimization
overrides are not accepted by check. Reacquisition uses the original source
binding; a changed endpoint is refused before contact. The checker never calls an
allocator or optimizer, adds dependencies, replaces a missing item, or renews a
constraint. Each current map must cover all original geometry. Its report returns
the existing handoff identity and policy-derived binding rather than a replacement
artifact. A missing selected item is not repaired by choosing an available spare.

## Offline bind and inspect

Existing canonical room/route artifacts can be paired without network access:

```sh
python3 scripts/review_room_routes.py bind \
  --room-plan-file room-plan.json --expected-room-plan ORIGINAL_ROOM_DIGEST \
  --review-file route-review.json --expected-review ORIGINAL_ROUTE_REVIEW_DIGEST \
  --emit handoff > room-route.json

python3 scripts/review_room_routes.py inspect \
  --handoff-file room-route.json --expected-handoff ORIGINAL_HANDOFF_DIGEST
```

Default bind requires exact furnishing-request equality and produces v1.
To bind an independently selected sequenced/optimized review, explicitly add
`--allow-added-dependencies` to bind. This selects v2, fully revalidates both child
codecs and permits only additional precedence edges. Removed dependencies,
changed constraints, omitted furnishings and changed geometry are refused.
The opt-in is unavailable to check and cannot reauthorize a changed artifact.

Inspect and bind remain historical intent only and need no credentials or native
module imports. Their `--emit handoff` explicitly exports historical canonical
bytes, not fresh readiness. Inspect reports the v2 binding derived from the
validated original room and route request.

Inputs are bounded regular files opened without following the final symlink;
file/path identities and metadata must remain stable during reading. This is
ordinary input stability, NOT all-parent private-journal custody. No files are
created or replaced by this command. Shell output redirection above is explicit
operator file handling. The command emits one complete response of at most
256 KiB, never silently omits rooms to fit, and never emits a second object after
a short stdout write. Refusal exits two, omits cached intent/source facts and
sanitizes errors. There are no background tasks.

## Verification and execution boundaries

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -W error -m unittest \
  test_room_route_handoff test_room_route_workflow test_room_route_delivery -v
```

All 48 actual Python tests pass, zero skips: the existing 15 core and 18 workflow/
CLI regressions plus 15 delivery-mode regressions. They execute the complete room
compiler, route solvers, review codecs, full suffix replay, input readers and CLI.
The added suite covers explicit v2 binding, unchanged v1 bytes, removal or
substitution of original constraints, deterministic sequencing, joint assignment/
order optimization, strict proof exhaustion, frozen-item checking, whole-room
rejection despite successful selection, exact work/output bounds and precontact
option validation. A four-furnishing fixture that the fixed order cannot deliver
becomes ready after dependency-preserving sequencing. A six-furnishing fixture
whose initial assignment cannot be sequenced becomes ready through a different
assignment with proven total modeled delivery cost 13. At the one-node limit,
strict optimization exports no partial plan.

A direct comparison against the prior modules also preserves exact v1 handoff,
create, check, offline bind and inspect bytes. Real offline inspect subprocesses
run with sockets/child processes forbidden after startup and produce identical
reports under two Python hash seeds.

Live create/check tests inject the acquisition port and use test authority and
foreground-budget objects. They do NOT exercise default native imports, a real
network budget, full operations projection, TCP/paging/release or a DFHack
process. Basic geometry and rotations are exercised; cost-aware corridor fallback
combinations are not newly qualified.

Creation/checking is an unstarted-plan read workflow and does not automatically
start or alter a batch. An operator can explicitly initialize a room-backed
durable batch with a selected v1 or v2 parent; the separate
[ROOM_ROUTE_BATCH.md](ROOM_ROUTE_BATCH.md) contract governs private custody,
placed-prefix authentication and the terrain plus remaining-delivery gates.
No room assignment, completed-construction proof, clock effect, current
usability, Rust/MCP, native SDK/plugin, full-workspace or production admission is
established by these read-workflow tests. The broader integration beads remain open.
