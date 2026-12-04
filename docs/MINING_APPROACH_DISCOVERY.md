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
`--max-windows` is 1..256, default 64. `--start-window` resumes origin coverage
from a previous result's `next_window`, using a fresh map bracket and new
source evidence. The route and its source are never resumed from an old page.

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
   also be visible walls in the map observation.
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

The first eligible rectangle follows the locator's existing z/window/origin
order. For that rectangle, the stance minimizes `(steps, y, x)`. The full path
runs from the root to the stance, with exactly `steps + 1` vertices.
`approach.path_witness` commits to that path, its policies, target, scope when
present, and exact map identity. The parent `approach_source` records both
matching map endpoints and the number of designation reads.

`window_budget_exhausted` retains `next_window`. An empty page establishes only
that no eligible target with a modeled approach was found among its examined
origins. `entire_domain_examined` and `global_unreachability_proven` remain
distinct. The command does not find a globally nearest target.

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
