# Workshop material approach discovery

Owner bead: `dfmcp-reality-wiring-proof-4bf.14`.

`scripts/locate_workshop_site_approach.py` finds a native-ready Carpenter
Workshop site with a bounded observed route from its exact construction log to
an outside approach tile. It accepts explicit log IDs or discovers logs through
the existing complete, released Operations inventory.

The original locator already checks native Workshop readiness, including its
walk-group predicates. This additional command requires a route witness through
the observed host-approved area before selecting a pair. Existing
`locate_workshop_site.py` invocations and their default output remain unchanged.

This is an unadmitted development reader. It adds no MCP tool, native RPC,
reservation, construction command, simulation advance, or completion claim.

## Acquisition and source identity

One deadline and cumulative RPC, wire-byte and work allowances cover:

1. A paused Map/1.5 observation over the explicit route region, followed by
   verified connection closure.
2. When requested, the existing bounded Operations/1.4 paged inventory,
   including verified capture release and closure.
3. Workshop/1.20 candidate search in the existing center/item order, retaining
   all native readiness and host-policy checks. Every candidate is joined to
   the original Map source. The exact winning item/site is reread and must
   retain its complete native Workshop witness.
4. Workshop closure, then a second Map observation whose complete canonical
   bytes and manifest must equal the first.
5. Publication of the complete selection and route after all final checks.

Map and Workshop must agree on paused tick, fortress folder, site, map dimensions
and DF/DFHack versions. Their generation values are separate namespaces and are
retained independently. Each of the nine footprint cells, and visible material
ground within the Map region, must agree on presence and the shared tiletype,
shape, liquid and dig fields. Native Workshop emits its footprint in y-then-x
order; both native producers use the same explicit canonical shape tags.

The final bracket compares canonical observation bytes, including fields unused
by the route model. Per-request nonces and transport envelopes are not compared.
Equal endpoints do not establish an atomic snapshot or continuous stability
between reads.

For automatic log discovery, the inventory must also match the paused fortress,
site, tick and software. The winner must retain its exact observed item ID,
position, native type and material identity. The inventory capture digest and
generation participate in the continuation anchor. Empty inventory is bracketed
by both Map reads without claiming native Workshop readiness or global absence.

## Route model

The caller's explicit Map region is capped at 4,096 tiles. A route tile must be:

- Present and visible, with a supported floor or stair shape.
- Dry, without magma, active dig designation, building occupancy or unit
  occupancy, and with a nonzero native walkable-region value.
- At or below 10,080 in both observed native temperature fields.
- Inside the supplied host scope and outside every protected cuboid.

Horizontal edges are cardinal neighbors. Vertical edges require complementary
observed up/down stairs. Hidden cells, missing cells, unsupported shapes,
diagonals and unobserved continuation beyond the region supply no edges.

The candidate's entire 3×3 footprint is excluded from transit. Destinations are
the twelve cardinal cells immediately outside that footprint on its z level.
Material inside the footprint remains excluded by native readiness and by the
route model.

Breadth-first search starts at the exact log position. It minimizes modeled
steps and breaks destination ties by the decoder's stable z/y/x tile index.
Sorted adjacency also makes the path deterministic. The result describes the
shortest path in this filtered observed model, not a globally shortest DF path.

Native readiness, including eligible carpenter and material reachability
predicates, remains mandatory. The route does not prove native hauling,
worker arrival, job execution, or completed construction.

## Running the command

Use this closed development environment:

- `DFMCP_ALLOW_UNADMITTED_WORKSHOP_APPROACH=1`
- `DFMCP_WORKSHOP_APPROACH_ENDPOINT=127.0.0.1:5000` (numeric loopback only)
- `DFMCP_MAP_TOKEN`
- `DFMCP_WORKSHOP_TOKEN`
- `DFMCP_OPERATIONS_PAGED_TOKEN` only when using `--discover-logs`

Credentials must be 32–256 bytes and remain unchanged throughout the operation.
Unrelated `DFMCP_*` variables are rejected, preserving development isolation.

After arranging that environment, an explicit-material search is:

```sh
python3 scripts/locate_workshop_site_approach.py \
  --x 24 --y 15 --z 2 --width 1 --height 1 \
  --item-id 41 --item-id 42 \
  --approach-origin 8 10 2 --approach-extent 23 11 1 \
  --scope 8 10 2 30 20 2 \
  --max-route-steps 128 --max-pairs 64 --timeout-ms 10000
```

The x/y/z and width/height/levels arguments describe candidate **centers**.
Approach origin/extent describe a separate route observation. Every possible
3×3 candidate footprint must fit inside it before any native connection.
Material or outside approaches absent from the region have no established
route in this model.

Replace all item-ID arguments with `--discover-logs` to use the released
inventory projection. Explicit and discovered modes are mutually exclusive.
At most 256 explicit IDs are accepted; automatic inventory retains its existing
bounded capture and candidate limits.

Scope and protected regions use inclusive six-coordinate cuboids. Protected
regions may be repeated up to 32 times. Source pins are `--world-folder`,
`--site-id`, `--generation` (Workshop generation), `--df-version` and
`--dfhack-version`. The route limit accepts 0–4,095 steps; zero permits
material already on a valid approach tile.

## Results and continuation

Results have schema `dfmcp.workshop-site-approach-discovery/1`.

A `site_found` result retains the exact native-confirmed selection under
`discovery.selection` and the original configuration fields under
`discovery.config_fields`. The added `approach` identifies the exact item
position, center, outside stance, full path, step count, Map source, native
Workshop witness and domain-separated path witness. Configuration fields remain
inputs to the separately authorized Workshop workflow; discovery grants no
effect authority.

If a page exhausts its pair allowance, status is `pair_budget_exhausted`.
Repeat the same search, region and policy with both `--start-index NEXT_INDEX`
and `--expect-anchor ANCHOR_SHA256`.

The anchor binds Map evidence and manifest, region, route policy and step limit,
scope, protected cuboids, full center domain, ordered log domain, native
Workshop source, and any inventory binding. A changed map or restriction refuses
continuation. Resumption reacquires native evidence and still rereads its exact
winner; the anchor never authorizes execution against cached state.

`no_site_with_observed_material_approach` means no pair in the completed
search satisfied native, host and modeled-route checks.
`no_candidate_logs_observed` means the bounded inventory projection supplied
no candidate logs. Neither establishes global absence or unreachability.
Route failures are counted separately in
`discovery.approach_rejected_pair_counts`. Native hidden/missing evidence and
incomplete worker census retain the original unknown counters.

The composed reader always reports `discovery.complete_negative: false`.
`native_workshop_evidence_complete` describes native readiness evidence for
that page only, not complete global routing evidence.

## Bounds and evidence

The command shares at most 544 RPC calls, 48 MiB of wire traffic and 20,000,000
work units across all producers and candidate routes. It constructs the graph
once and never resets the work allowance between pairs. A selected complete
route report is capped at 128 KiB; the complete composed JSON response is capped
at 512 KiB. The nested original locator retains its own output bound.

Source drift, a changed winner, malformed replies, changed credentials,
deadline expiry or exhausted bounds produce one `refused` result without a
partial selection. Native connections close through their context lifetimes.

Component tests include an independent small-maze oracle, policy exclusions,
stairs, source contradictions, continuations and budget failures. Real loopback
child-CLI tests exercise exact Map/Workshop framing, optional paged inventory
and release, later reachable-log selection, exact winner rereads, final Map
drift and refusal without partial output. These are fixture/loopback checks,
not a loaded DFHack adapter, live fortress campaign or production admission.
