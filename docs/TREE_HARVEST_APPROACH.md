# Tree harvest discovery from a staging tile

`scripts/locate_tree_harvest_approach.py` finds a native Tree/1.21 harvest
candidate with an observed terrain route from an explicitly chosen staging
tile. This makes it possible to look for harvest supply connected to a chosen
fortress entrance, stockpile district or workshop area.

Native Tree discovery already checks an eligible woodcutter and an offered axe
with DFHack's reachability predicate. This command adds a separate staging
constraint: it skips a native-ready tree whose chopping side has no path in the
selected Map/1.5 model and continues to later roots. Its output includes the
exact native winner capture, normal Tree configuration fields and the complete
modeled path. It performs no designation, worker assignment, tool acquisition,
reservation, game advancement or host-custody initialization.

This is an unadmitted development workflow for
`dfmcp-reality-wiring-proof-4bf.14`. Synthetic tests establish implementation
behavior, not compatibility with a live DFHack build or production admission.

## Run

Load the existing Map/1.5 and Tree/1.21 plugins on the same numeric loopback
endpoint. Supply their existing native tokens and the composite opt-in to this
process. Do not also set standalone profile opt-ins, effect switches, journal
configuration or other `DFMCP_*` variables: the joined reader has its own closed
environment and does not hide variables from the leaf clients.

With `DFMCP_MAP_TOKEN` and `DFMCP_TREE_HARVEST_TOKEN` already supplied securely,
a bounded example is:

```bash
DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_APPROACH=1 \
DFMCP_TREE_HARVEST_APPROACH_ENDPOINT=127.0.0.1:5000 \
python3 scripts/locate_tree_harvest_approach.py \
  --x 13 --y 15 --z 2 --width 12 --height 1 \
  --approach-origin 10 12 2 --approach-extent 20 7 1 \
  --approach-from 28 15 2 \
  --read-scope 0 0 0 63 63 7 \
  --world-folder region1 --site-id 1 \
  --timeout-ms 10000
```

Coordinates and dimensions above are illustrative. Select actual loaded-map
dimensions and a visibly empty staging floor or stair. Region extents are sizes;
`--read-scope`, `--scope` and `--protected` are inclusive cuboids.

The root domain is one complete search of at most 256 coordinate roots, in
z/y/x order. Each side is at most 128; `--levels` defaults to one. The command
stops at the first candidate passing native readiness, effect restrictions and
the staging model, then rereads that exact winner. There is no paging or
continuation: a standalone Tree discovery anchor does not bind this command's
Map evidence, staging tile or route policy.

The explicit route region contains the whole root domain and staging tile,
fits the supplied loaded-map read scope, and has at most 4,096 cells. A tree's
southeast chopping designation can extend beyond its root coordinate. If the
designation is outside the selected route region, that root receives
`tree_chopping_target_outside_route_observation` and the search continues.
Select a route region with enough space for the intended tree sides and paths.

## Preserve host restrictions

Instead of supplying source and scope flags, use:

```bash
python3 scripts/locate_tree_harvest_approach.py \
  --x 13 --y 15 --z 2 --width 12 --height 1 \
  --approach-origin 10 12 2 --approach-extent 20 7 1 \
  --approach-from 28 15 2 \
  --tree-config /private/new-tree-host.json
```

The same composite environment is required. This reuses standalone discovery's
strict configuration reader: the host must describe a new original session
(`initialize=true`, no acknowledged receipt), endpoint and source pins must
match, and the current tick must precede authority expiry. Source/scope
overrides cannot accompany `--tree-config`. The initial Map read checks shared
host pins and expiry before Tree is contacted. Tree generation is checked in
its own namespace. The stable configuration bytes are checked again after the
final Map read and route construction, before publication.

The existing complete Tree effect restriction is retained, including the body
halo and designation's full scheduling block. Protected cuboids also exclude
route cells. The Tree effect ceiling does **not** restrict the staging path:
that route is read-only analysis outside the prospective effect footprint.
Discovery never rewrites the host configuration or opens its custody directory.

## Read the result

The output schema is `dfmcp.tree-harvest-approach-discovery/1`.

| Field | Meaning |
| --- | --- |
| `status=tree_found` | One native-ready root passed effect restrictions and the staging model; its native capture was independently reread. |
| `status=no_tree_with_observed_staging_approach` | No passing root was observed in this bounded search. This is not a global absence or game-unreachability claim. |
| `discovery` | The original Tree discovery result shape, including source/search anchors, blockers, exact winner capsule and `config_fields` for a new original host session. |
| `approach` | Staging tile, actual chopping designation, neighboring stance, complete cardinal floor/stair path, unit-weight steps and path witness; null for a negative search. |
| `approach_source` | Both-read acquisition policy, Map manifest/witness/raw hash, region, coverage and read counts. |
| `native_tree_evidence_complete` | Native Tree readiness evidence only; unsupported or unknown Map routes can still prevent selection. |
| `staging_model_rejected_root_counts` | Native-ready roots excluded by the extra staging model, counted once per root. |
| `approach_anchor_sha256` | Commitment to the Tree source/search anchor plus Map evidence, staging, route policies and protected restrictions. It is not an authentication token. |
| `budget` | Shared call, byte and work usage and ceilings, including both profiles' bindings and handshakes. |

Use `discovery.config_fields` only as inputs to the existing new-session flow.
No discovery result authorizes a game effect, establishes a stable plant
identity, or establishes a completed harvest.

## Evidence and limits

Acquisition owns three sequential foreground connections:
Map capture, bounded Tree scan plus independent winner reread, then final Map
capture. Each connection closes before the next opens. Both Map endpoints must
have identical raw bytes and manifest. All captures must be paused and match
fortress, site, software, tick and dimensions. Map and Tree generation counters
remain separate.

Every overlapping Tree/Map cell must agree on presence and, when visible, raw
tile type, liquid depth, dig designation and both temperatures. The Map model
also requires wall geometry for the Tree root and chopping designation. It does
not guess bit layouts to compare Tree's raw occupancy with Map's normalized
occupancy subsets. Contradictions refuse the entire request. Equal endpoints
still do not prove an atomic combined snapshot or continuous stability.

The model reuses the existing deterministic cardinal floor/paired-stair graph
and breadth-first search. It ends on one of the **four cardinal same-level
neighbors of the actual southeast chopping designation**, not on the root or
trunk. Native Tree's worker/tool predicate considers eight same-level
neighbors; this additional staging model is intentionally more restrictive.

Only visible dry floors and stairs with a nonzero observed walkable-region
value and no building/unit occupancy enter the graph. Magma, active dig
designations, temperatures above 10080 and protected cells are also excluded.
Vertical edges need complementary observed stairs. Hidden/unallocated cells,
walls, ramps, doors and other unsupported mechanics cannot supply a route.
The complete observation retains their presence; they are never treated as
known empty space. Occupied staging cells are rejected.

A missing model path does not prove the game cannot route a dwarf. A found
path does not establish hauling, unit-specific pathfinding, safety, route
survival during felling, or a future woodcutting outcome.

One absolute deadline of 1–60,000 ms and shared ceilings of 272 calls, 48 MiB of
wire traffic and 20 million counted work units cover the full operation. The
route model additionally permits at most one million work units. Both Map
captures, both profiles' bindings/handshakes, every root and the winner reread
consume the same pool. Output must fit completely within 512 KiB. Exhaustion,
authority changes, source drift, malformed evidence and losing the final
bracket return refusal, never a shortened success or a negative search.

## Reproduce focused verification

```bash
PYTHONPATH=scripts python3 -m unittest \
  test_tree_harvest_approach test_tree_harvest_approach_wire
```

These tests cover later reachable winners, exact designation-side paths,
paired stairs, incomplete map coverage, shared-field contradictions, source and
host-policy drift, unchanged native evidence, closed read-only authority,
whole-operation budgets and connection closure. TCP peers and child processes
exercise the real Python readers; no game or mutation is executed. Real DFHack
headers/loading, live fortress behavior, Rust qualification and production
admission remain separate work.

