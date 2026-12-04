# Discover mining targets with an observed approach

The read-only developer command `scripts/locate_mining_approach.py` combines
bounded Dig/1.16 target discovery with the existing Map/1.5 floor-and-stair
route model. It can skip a wall rectangle isolated from the selected staging
tile and continue into later native windows or levels.

The command returns the selected rectangle, its independently rechecked native
designation witness, and the complete modeled route to a side-adjacent stance.
It does not assign a miner, designate terrain, unpause the game or prove that a
particular dwarf can reach or excavate the target.

## Setup and invocation

Both `dfmcp_map_v1_5` and `dfmcp_dig_v1_16` must be available on the same numeric
IPv4 loopback endpoint. The game-side Dig profile requires its existing
`DFMCP_ALLOW_UNADMITTED_DIG_V1_16=1` read gate and both plugins require their
corresponding tokens. No designation enablement is needed for this command.

The client has its own closed read-only environment:

| Variable | Meaning |
|---|---|
| `DFMCP_ALLOW_UNADMITTED_MINE_APPROACH` | Must equal `1`. |
| `DFMCP_MINE_APPROACH_ENDPOINT` | Both profiles' endpoint; defaults to `127.0.0.1:5000`. |
| `DFMCP_MAP_TOKEN` | Existing 32..256-byte map read credential. |
| `DFMCP_DIG_TOKEN` | Existing 32..256-byte designation-profile credential. |

Other `DFMCP_*` variables are rejected, including effect enablement and production
admission state. Credentials are never included in results or diagnostic text.

After configuring that environment, an illustrative request is:

~~~sh
python3 scripts/locate_mining_approach.py \
  --x 32 --y 40 --z 12 --width 24 --height 12 --levels 2 \
  --approach-from 34 42 12 --max-windows 64
~~~

The root must be an **empty, observed staging tile** inside the search domain.
An occupied dwarf position is excluded by this conservative route model.
The coordinates above are examples; select actual observed coordinates.

The route domain is exactly `[x,y,z]` with size `[width,height,levels]`, at most
4,096 cells, with each side at most 128. All route vertices stay inside it.
Dig reads additionally require each target's full one-cell three-dimensional
halo, which must fit the actual map.

`--target-width` and `--target-height` are 1..8 and default to 2.
`--max-windows` is 1..256, default 64. The default `--selection first` retains
the original first-eligible behavior and output. In this mode, `--start-window`
resumes origin coverage from a previous result's `next_window`, using a fresh
map bracket and new source evidence. The route and its source are never resumed
from an old page.

For the original semantic Mine workflow, add:

~~~sh
--semantic-config /path/to/semantic-dig-config.json
~~~

This uses the existing host configuration's source pins, read scope, and
protected regions. Every native discovery halo must fit that scope; every
target's affected 16x16 scheduling blocks must fit and avoid protected areas.
Routes also exclude every protected or out-of-scope tile. The report includes
the exact configuration SHA-256 and `mcp_target`. Obtain a new
`expected_observation` from the MCP session and use its normal Mine
plan/review/confirm/commit sequence. The Python map witness is not an MCP seal.

## Choose the shortest observed approach

Use `--selection shortest_approach` to compare every eligible target in the
requested domain and choose the one requiring the fewest steps in the observed
floor/stair model:

~~~sh
python3 scripts/locate_mining_approach.py \
  --x 32 --y 40 --z 12 --width 24 --height 12 --levels 2 \
  --approach-from 34 42 12 --target-width 2 --target-height 2 \
  --selection shortest_approach --max-windows 64
~~~

The rank is `(approach_steps, target_z, target_y, target_x)`. Distances come from
the complete observed route graph, including detours and complementary stairs;
they are not straight-line distances. The requested rectangle size remains
fixed. Ordinary native eligibility, semantic scope, protected scheduling blocks
and route restrictions apply before a target enters the comparison. The chosen
target still feeds the same ordinary developer or semantic Mine handoff.

This mode requires `--start-window 0` and enough `--max-windows` to cover the
entire requested domain. Otherwise it refuses **before either native profile is
contacted**. It does not produce a page-local minimum or reinterpret an earlier
page's source. Narrow the domain or raise the existing window allowance, up to
256, to make a complete request. The shared 4,096-tile route ceiling, original
deadline, wire ceiling, cumulative route-work allowance and complete-output
ceiling still apply.

Every window is checked even after a zero-step candidate appears. Only the best
window's immutable native bytes are retained; paths are not built for every
candidate. After the complete scan, the selected exact target and halo are read
again and must agree with that retained window. Failure of this reread, a later
window, the final Map bracket, authority or any budget aborts the complete
request. An earlier candidate is never returned as a substitute.

The additional `selection` object records the complete comparison:

| Fields | Meaning |
|---|---|
| `schema`, `policy`, `rank_order` | Versioned selection contract and explicit deterministic ordering. |
| `domain`, `levels`, `target_width`, `target_height`, `window_limit` | Exact requested geometry and admitted window allowance. |
| `windows_examined`, `total_windows`, `origins_examined`, `total_origins` | Complete scan counts; origins equal `(width-target_width+1) * (height-target_height+1) * levels`. |
| `eligible_targets` | Targets that passed native eligibility, semantic policy and the observed approach model. |
| `scan_witness` | Commitment to every discovery window, including nonwinning and empty windows. |
| `source`, `route_source` | Exact Dig source and Map model, source, staging tile and optional semantic configuration digest. |
| `selected_rank`, `selected_window`, `selected_*_witness` | Winning rank and its discovery-window, exact native target and complete path evidence. |
| `coverage`, `minimum_for_observed_candidates` | Complete requested scan; the minimum flag is false when no eligible target was observed. |
| `witness` | Commitment to all selection fields above and the explicit evidence limits. |

`scan_witness` hashes the domain `dfmcp-mining-approach-window-scan/1` plus NUL,
followed by one fixed-width record for each window in scan order: big-endian
index u32, region x/y/z/width/height as five u32s, and the 32 raw SHA-256 bytes of
its native observation. The final `witness` hashes
`dfmcp-mining-approach-selection/1` plus NUL and canonical ASCII JSON of the
selection object before adding `witness` (sorted keys and compact separators).
A change to a nonwinning observation therefore changes the selection proof even
when the selected target and path remain identical. These commitments establish
identity, not authentication or effect authority.

The minimum describes eligible candidates **observed during this complete
bounded scan**. Independent native reads are not a simultaneous snapshot:
nonwinning Dig-only fields can change between reads, and the final target read
revalidates only the chosen target and halo. `atomic_snapshot_proven` and
`continuous_stability_proven` stay false. Unsupported or unobserved cells cannot
become route vertices or eligible targets; a negative scan proves neither
global game unreachability nor the absence of mineable terrain elsewhere.

## What the command checks

1. Validate the complete geometry, budgets, environment and optional host scope
   before opening a native connection.
2. Read one complete Map/1.5 capture, close its connection and validate the
   staging tile. An excluded root stops here.
3. Build one bounded route graph. Reuse its shortest paths across the existing
   multi-window Dig/1.16 search on one separately owned connection.
4. Join both profiles' software, world folder, site, dimensions, paused state
   and exact game tick. Their generation counters remain independent. Decode
   the original Dig bytes again and compare every cell shared with the Map
   observation before considering candidates, including otherwise empty windows.
5. Skip ineligible or disconnected candidates. A candidate's target cells must
   also be visible walls in the map observation. The default stops at the first
   passing target; `shortest_approach` ranks the complete requested scan.
6. Re-read the selected exact designation target and halo through the ordinary
   locator, checking its native fields against the discovery window.
7. Close the Dig connection, acquire a second Map/1.5 capture on the same
   endpoint, and require identical raw map bytes and manifest.
8. Publish the complete result only after the bracket, current environment,
   deadline and output allowance still pass.

Both map endpoints are checked for negative pages too. Changed terrain,
source incarnation, software, fortress, clock, authority or exhausted work
cannot be returned as a successful empty search.

### Shared cell consistency

Every overlapping cell must agree on missing, hidden or visible presence. For
visible cells, raw tile type, dig designation and both temperatures must match.
Dig's liquid hazard must equal the presence of Map liquid depth, and its
temperature hazard must agree with the observed temperatures and native 10080
threshold. A reported natural wall must have Map's wall shape. Map building or
unit occupancy must also appear in Dig's occupied classification.

These last two implications are deliberately one-way: constructed walls need
not be naturally mineable, and Dig's occupied flag also includes items that Map
does not expose. A magma type bit with zero liquid depth does not imply Dig's
liquid hazard. The join never guesses masks for opaque native designation or
occupancy words, compares unrelated generation counters, or invents fields for
hidden cells. Native halo cells outside the requested Map region retain the
ordinary Dig eligibility checks without expanding Map read scope.

Any contradiction refuses the entire command. It cannot become an empty page,
a skipped candidate or a route based on conflicting observations. The exact
winner reread goes through the same comparison before its witness is returned.
Equal Map endpoints remain a bounded acquisition bracket, not an atomic
cross-profile snapshot or continuous-stability proof.

All native connections and local route work share one absolute 1..60,000 ms
deadline, default 10,000 ms. Socket timeouts shrink against that original
deadline during connection, binding, handshake and fragmented reads. The
whole command admits at most 96 MiB of native wire traffic and emits at most
128 KiB of complete JSON.

## Route and result semantics

The graph reuses the existing cardinal floor/stair model and stable flattened
tile-index ordering. Vertical edges require complementary up/down stairs.
Hidden or missing cells, unknown walkability, unit/building occupancy, liquids,
magma, active dig designations, temperatures above 10080 and unsupported
shapes are excluded. It does not infer walkability from Dig's raw tile type.

With `selection=first`, the first eligible rectangle follows the locator's
existing z/window/origin order. For either selection policy, the chosen
rectangle's stance minimizes `(steps, y, x)`. The full path
runs from the root to the stance, with exactly `steps + 1` vertices.
`approach.path_witness` commits to that path, its policies, target, scope when
present, and exact map identity. The parent `approach_source` records both
matching map endpoints and the number of designation reads.

`window_budget_exhausted` retains `next_window`. An empty page establishes only
that no eligible target with a modeled approach was found among its examined
origins. `entire_domain_examined` and `global_unreachability_proven` remain
distinct. The default does not compare all target distances; the opt-in minimum
is limited to eligible candidates observed in its complete requested scan.

Equal paused endpoints bracket the independent designation reads; they do not
make a cross-profile atomic snapshot or prove uninterrupted stability.
The model omits diagonals, doors, ramps, unit abilities, job assignments and
changes after observation. A route is neither unit-specific pathfinding nor a
mining-safety certificate. Ordinary native/MCP execution must revalidate its
own source, authority and effect preconditions.

## Verification

Run the actual Python model, workflow and legacy locator suites:

~~~sh
python3 -m unittest discover -s scripts -p 'test_dig_target_approach.py' -v
python3 -m unittest discover -s scripts -p 'test_locate_mining_approach.py' -v
python3 -m unittest discover -s scripts -p 'test_mining_approach_boundaries.py' -v
python3 -m unittest discover -s scripts -p 'test_dig_target_locator.py' -v
python3 -m unittest discover -s scripts -p 'test_dig_locator_scope.py' -v
python3 -m unittest discover -s scripts -p 'test_mining_selection_oracle.py' -v
~~~

The workflow suite includes a joined loopback peer serving both unchanged
native profiles on one endpoint and an actual child CLI. Such test peers are
not DFHack. Native SDK compilation, actual excavation, live-game qualification
and compatibility admission remain separate.

Shared-cell regressions cover contradictory visibility, tile type, designation,
temperatures and derived flags, including an empty window's halo; legitimate
item-only occupancy and dry magma-type bits; matching unavailable cells; native
projection substitution; the original deadline guard; and a fragmented TCP/CLI
refusal that publishes no target or path. The temperature regression reproduced
a successful target from conflicting Map and Dig temperatures before the fix.

The independent selection oracle covers 512 exhaustive small-grid cases,
rectangular footprints, native window seams, maximum-size targets, real detour
distances, paired stairs, level and coordinate ties, existing jobs, exact origin
coverage and late source/winner failure. Workflow tests independently rebuild
the all-window and final selection hashes, bind nonwinning observations, retain
semantic scheduling-block restrictions, refuse partial domains before contact,
discard earlier candidates after late failures, and exercise shortest selection
and final-bracket refusal through the actual CLI and fragmented TCP readers.
