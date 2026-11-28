# Choose a complete connected room layout

The offline `room_layout.solve` search accepts the existing bedroom and dining
recipes without manually specified origins. It places the entire request inside
one explicit same-level region, preserving furnishing constraints, excluded item
IDs, protected target regions and optional per-area origin constraints. Every
complete candidate is compiled by the existing `RoomPlan`, including its exact
corridor router, wall rules, circulation checks and output bounds. No alternate
template or mutation compiler is introduced.

## Request

Use schema `dfmcp.room-layout-request/1`, a `world_folder`, `site`, a `region`
(`origin` and `size`), and 1..8 named `areas`. Areas use the existing `template`
and optional `item_constraints`. Unlike a provisioning request, their `origin`
is optional. An area may instead declare an `origin_region` restricting its
allowed origin positions. Specifying both refuses. Full floor and required wall
geometry must fit the outer region, not merely the selected origin.

`focus` optionally names a point inside the region. It is a geometric preference,
NOT an observed fortress entrance. Candidate entries nearer it are tried first.
`excluded_regions` retains the existing target-mask exclusion meaning: no
excavation enters one; a required unexcavated wall may lie inside it. Excluded
volumes are intersected with the bounded search grid, not expanded in full.
All chosen areas are connected; multi-level placement, rotation, stairs and
connection to an existing fortress are outside this generation.

## Deterministic whole-request search

The current compiler derives each template once. Translated floor/wall bitsets
permit bounded compatibility checks without cloning a full plan for each origin.
At every step, search selects the remaining area with the fewest compatible
origins; ties use ASCII area names. Candidate order is entry-to-focus Manhattan
distance, then y/x/z origin. Backtracking removes tentative choices when a later
area cannot fit or the connected compiler rejects a complete arrangement. It
never drops an area or weakens a constraint to manufacture a successful prefix.

The first full compiler-valid layout is returned. This is NOT a global packing,
travel-distance, excavation or corridor optimum. The existing corridor compiler
still owns routing within the complete placement's bounding capture.

The result retains the normalized original request, complete lowered `RoomPlan`,
candidate counts, search nodes, backtracks, compiler refusals and a deterministic
trace digest. Digests are comparison identities, not signatures or authority.
`Layout.decode` reruns the original search and compares all canonical bytes.
Changing only the chosen coordinates, constraints, counters or result labels is
not a valid import. A lowered plan is a frozen chosen geometry; it does not cause
automatic re-layout during subsequent allocation, excavation or monitoring.

`layout_found` contains one complete plan. `no_layout_in_domain` means every
translation combination in this finite model was exhausted or soundly pruned,
with no plan accepted by the existing bounded compiler. It is not global
infeasibility or a native safety claim. `search_limit_reached` is inconclusive
and contains no plan. Cancellation or aggregate work exhaustion raises without
returning any partial plan. Caller exceptions are never treated as rejected
geometry and swallowed by backtracking.

## Bounds and evidence

Limits remain 8 areas, 32 furnishings, 32 excavation parts, 512 target floor
cells and a same-level region of at most 1024 cells (128 per axis). Each area has
at most 1024 translated candidates, 8192 across a whole request. Node budget is
1..100000 (default 10000); aggregate search/compiler work is 1..20000000 (default
2000000). All template compilation, candidate enumeration, compatibility checks,
and final compilation share that work allowance and the caller's guard. Input
parsing has a separate fixed 16 KiB/10-depth bound and invokes the same guard.
Results fit 96 KiB. Search does not acquire native or file authority.

All 16 core tests execute the actual solver, compiler, corridor router and
furniture allocator. They cover 256 obstacle masks against an independent
cell-set oracle, 24 two-area domains against exhaustive origin pairs,
backtracking, exact full-wall and exclusion preservation, eight areas/32 slots,
constraint-retaining allocation/shortage, node/work bounds, every guard
interruption for a representative request, import mutations and independent
process hash seeds. The four unchanged imported modules match their Git blob
hashes. No producer doubles, native DFHack, Rust/MCP, live campaign or full
repository qualification is implied.

Owning beads: `dfmcp-wp-pln01-spatial-blueprint-layout-pwd` and the still-open
bridge integration work `df-dfhack-bridge-plane-c-pic.3/.4/.5` (WP-05/WP-10).

## Executable layout and downstream exports

`scripts/layout_rooms.py` is an offline entry point. The complete example is
`schemas/examples/automatic_room_layout_v1.json`; its two bedrooms and three
chair/table pairs retain all 12 furnishings and produce 59 intended floor cells.
The room origins are chosen by search, not specified in that request.

```sh
python3 scripts/layout_rooms.py \
  --request-file schemas/examples/automatic_room_layout_v1.json > layout.json

python3 scripts/layout_rooms.py --layout-file layout.json \
  --emit room-plan > room-plan.json

python3 scripts/layout_rooms.py --layout-file layout.json \
  --emit excavation > excavation.json

python3 scripts/layout_rooms.py --layout-file layout.json \
  --emit furniture-request > furniture-request.json
```

`--emit room-request` exports the complete lowered provisioning request with all
chosen origins. `--emit report` returns a bounded Agent Turn packet alongside
the full layout result; its anchor is null and its claims remain offline intended
geometry. Default `--emit layout` returns the full canonical search artifact.
Artifact exports have no trailing newline, matching the existing import codecs.
Only report/error packets append a newline. Retain `layout.json` for original
search constraints and evidence: the lowered RoomPlan freezes the selected
coordinates, rather than embedding or rerunning the layout search downstream.

The unchanged existing consumers accept the exports. `room-plan.json` goes to
`plan_rooms.py allocate --plan-file room-plan.json` in that command's separately
configured inventory environment; the furniture request goes to
`allocate_furniture.py`. `excavation.json` is the existing blueprint artifact for
its separately reviewed designation workflow. The layout command NEVER starts
any of these workflows, reserves items, opens native sockets or reads credentials.
No caller-supplied coordinate or exclusion is certified as native-safe terrain.

Input is either one bounded request file or one canonical saved layout artifact,
never both. Imported layouts are regenerated and byte-compared before export.
One 1..60000 ms foreground wall allowance (default 10000) covers file reading,
search/revalidation and final output. Regular files are opened without following
the final symlink; descriptor/path identity, size and timestamps must remain
stable. FIFOs, directories, oversize, missing or replaced files refuse. This is
ordinary operator input, not private-journal custody or all-parent path fencing.

Exit 0 for `layout`/`report` means a valid result, which may be `layout_found`,
`no_layout_in_domain` or `search_limit_reached`; inspect the status. Narrow
artifact exports require `layout_found`, otherwise exit 2 and return a structured
error with no partial plan. Invalid input, exhausted work, timeout and failed
publication also exit 2. Partial stdout writes never trigger a second object or
another search. Errors disclose neither caller paths nor ambient credentials.
Complete command responses fit 128 KiB without truncating an area or a plan.

### Executed command and schema tests

All 31 test methods pass across four scoped runs: 16 solver tests, 13 CLI tests
and two schema tests. The CLI cases launch the actual command in subprocesses
with real bounded files and import its exact artifacts through the unchanged
RoomPlan and furniture Request codecs. Complete allocation and shortage behavior
execute the existing allocator. Eight-area/32-furnishing requests pass every
export. A subprocess audit hook rejects any socket or child-process effect while
the actual command runs. Fault cases exercise real file replacement, final
serialization timeout, rejected inputs, short stdout writes, and regenerated
import mutations. Schema metaschema, example, normalized requests and 21
malformed structural cases are checked against both schema and runtime.

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts:tests python3 -m unittest \
  test_room_layout test_layout_rooms_cli -v
```

These tests execute real Python modules, not isolated source bodies or synthetic
compiler implementations. The native inventory CLI/TCP, excavation execution,
room monitoring, Rust/MCP and full-repository/live qualification were not run.

## Fit the room shape to the site

A layout request may give `template.columns` as a list of allowed row widths.
For example, `"template": {"kind":"bedroom_cluster","rooms_count":7,"room_size":[1,2],"furnishings":"bed_only","columns":[1,2,4]}`
lets seven private bedrooms use a single-file corridor on a narrow site. Dining
halls accept widths 1–4. Dormitories, private bedrooms and offices accept 1–8.
The solver chooses widths, origins and any allowed rotations for the entire
project together. The lowered room plan fixes one width per area and preserves
the requested unit count, item constraints, walls and access.

Widths must be distinct. A singleton has the same canonical result as its
integer form. For multiple widths, the retained request lists every choice in
ascending order, including individual shapes that exceed the compiler's spatial
capacity. At least one shape per area must be representable. The full search
shares one work budget, node limit and 32,768-candidate project ceiling.
Equal-distance candidates at the same origin are tried by angle then width.
The tile and excavation objectives compare complete connected projects across
the permitted widths. The observed excavation objective can select a different
width to reuse existing floor.

## Choose a site that the observed furniture can supply

`python3 scripts/plan_rooms.py site-and-allocate --request-file layout.json`
reads one complete Operations/1.4 furniture census using the same isolated
inventory credentials as `plan_rooms.py allocate`. It releases that capture
before searching. Each complete connected layout must admit a distinct
eligible item for every slot, with the original material, subtype, same-level
distance and exclusion constraints. A shortage at one origin sends the search
on to another origin, width or orientation. When an objective is requested,
only layouts with complete assignments compete for it.

The report retains the original normalized layout request, capture digest and
source, projection counts, search outcome, inventory rejections and selected
room handoff. Use `--emit room-handoff` for the existing fixed-geometry and
exact-item artifact. Each successful invocation acquires its own census. A
search limit with no complete incumbent or an exhausted domain produces no
handoff. Full-project work and time limits also apply to inventory matching.

The census observes furniture at its capture tick. Terrain and hauling routes
need separate observation, and the existing placement workflow must still review
the selected items. Positive vertical hauling distances belong to the
route-aware allocation workflow.

A shortage that applies to the entire site produces `inventory_shortage_in_domain`
before the first placement is tried. The `domain_supply.shortage` witness names
the competing slots, every eligible item ID they can share in the relaxed domain,
and a lower bound on the additional eligible items needed. This check lets each
slot occupy any tile in the region, retaining the level, material, subtype,
exclusion and maximum haul distance constraints. A successful relaxed match
still requires the complete spatial search and an exact assignment.

To site the project against both terrain and stock, supply the canonical padded
map compilation from the room layout excavation command:

```sh
python3 scripts/plan_rooms.py site-and-allocate \
  --excavation-layout-file original-excavation-layout.json --emit report
```

This replays the original terrain capture and opens one inventory reader. Both
observations must identify the same endpoint, paused game tick, fortress and
DF/DFHack versions. Their plugin generations are recorded independently. The
search can replace the archive's earlier choice of site. It checks each
inventory-feasible candidate against the original padded map, including the
remaining-wall halo, preserved private walls and native excavation part limits.

On success the report's `room_handoff` and any `excavation_handoff` refer to
the same fixed room plan. The latter contains only observed remaining wall
targets. When every target is already open, the terrain survey records that
condition and the furniture handoff remains available. Both artifacts can be
taken directly from this single report. The two captures have independent
provenance; matching ticks cannot attest an atomic snapshot or a restore epoch.
The existing dig and placement workflows still require separate review.

### Excavate while furniture is still being sourced

Pass `--max-missing-items N` to `site-and-allocate` to allow up to N of the
original furniture slots to await procurement. N ranges from 0 through 32 and
defaults to 0. For example, a project awaiting one table can retain its selected
dining room and propose excavation from the matching map capture.

```sh
python3 scripts/plan_rooms.py site-and-allocate \
  --excavation-layout-file terrain-layout.json --max-missing-items 1 > siting.json
```

A result with `status: layout_requires_furniture` contains the entire sited
`stock_shortfall.room_plan`, a minimum replenishment list for its fixed slots,
and a null `room_handoff`. Where the selected terrain has remaining dig targets,
the same report contains the matching `excavation_handoff`. The allowance is
a feasibility threshold. The existing search order or requested geometry
objective decides between sites within it, so an allowed shortfall can win over
a farther fully stocked site. A limited search retains its normal proof limits.

Save the plan and excavation handoff from **one report** to keep both tied to
that selection. The CLI also supports `--emit room-plan` for callers that only
need the plan. After the items arrive, pass the saved plan to
`plan_rooms.py allocate --plan-file room.json --emit room-handoff`. This makes
a fresh allocation for the exact selected geometry. Placement requires all
original slots to be filled. A request without a terrain archive can plan a
shortfall but provides no excavation handoff.

### Choose the site that needs the fewest new items

Use `--minimize-missing-items` to compare complete room layouts against the
same captured inventory. The primary score counts how many distinct items would
have to be added for every original slot to receive a compatible assignment.
The request's geometry objective breaks ties. Without one, the first site in
deterministic search order wins a tie.

```sh
python3 scripts/plan_rooms.py site-and-allocate \
  --request-file rooms.json --minimize-missing-items --max-missing-items 2
```

With the new flag, the default allowance is 32 and an explicit cap still
applies. Use `--max-missing-items 0` to require a complete allocation.
Archived terrain requests use the same ranking after the site passes terrain
survey. The furniture score and any geometry tie-break share one node and work
budget.

`stock_optimization` gives the relaxed domain lower bound, the first feasible
shortage, the selected shortage, the plan digest and the reason the search
stopped. Reaching the lower bound proves the minimum shortage. Exhausting the
compiler domain can also prove it when the bound is optimistic. A node-limited
search can return an incumbent with its actual shortage. Check
`minimum_missing_in_domain_proven` before treating that count as the minimum,
and check `optimization.minimum_in_compiler_domain_proven` separately for a
requested geometry tie-break. Only a fully stocked project can export a
furniture handoff.
