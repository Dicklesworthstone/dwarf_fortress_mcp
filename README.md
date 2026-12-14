# dwarf_fortress_mcp

**A semantic, transactional, replayable control plane for agents operating Dwarf Fortress as a
long-lived civilization rather than a keyboard-and-screen toy.**

> **Current status:** the repository contains an authenticated protocol-1.0 **read-only** DFHack
> stack, canonical live citizen observations, an agent-oriented MCP server, exact compatibility and
> anti-rollback machinery, source-bound executable qualification, a protocol-bound V2 process
> boundary, and an implemented protocol-1.1 retained-announcement development stack. The checked-in
> compatibility registry is **empty**. No live tuple is admitted, protocol 1.1 is not in the
> production runner map, no admitted live mutation RPC exists (pause, dig, build, work-order and
> workforce mutation RPCs exist only as unadmitted development profiles), and the final current
> source generation has no newly checked-in full qualification receipt. Read
> [`IMPLEMENTATION_STATUS.md`](IMPLEMENTATION_STATUS.md) before interpreting target architecture as
> deployed behavior.

For gameplay development on Linux, the standard CLI also offers
[`serve-gameplay-dev labor-order`](docs/COMBINED_PRODUCTION_MCP.md). Its public
observation exposes advisory citizen/labor choices; one original plan can apply
a labor assignment and insert a dependent finite furniture order. A real
Terra/NTM trial exercised that sequence from public choices and recovered both
receipts offline. It is unadmitted development behavior: production, goal
completion and broad fortress competence remain unproved. Exact evidence and
the still-open restart-timeout and qualification issues are recorded in
[`IMPLEMENTATION_STATUS.md`](IMPLEMENTATION_STATUS.md).

For a construction-to-production session, use
[`serve-gameplay-dev workshop-production`](docs/WORKSHOP_PRODUCTION_MCP.md).
It carries the exact completed original workshop into already-open production
custody, then requires fresh workforce observations and separately reviewed
labor and finite-order effects. Recovery retains both originals and their
independent clocks; source availability does not establish live qualification.

For a fixed stock objective with durable parent stage and cancellation custody,
use [`serve-gameplay-dev native-resource-project`](docs/NATIVE_RESOURCE_PROJECT_MCP.md).
It can own Manager appointment, Tree harvesting, Workshop construction and
finite furniture production under one original goal and absolute deadline.
The stock goal can retain one to four furniture minima, including targets that
need no new order. Each native effect keeps its own review, and completion
requires current proof for the whole goal. Configured per-order clocks can
advance production or unfinished inventory stability through separate reviewed
and confirmed intervals. An opt-in parent stock-watch clock also advances
already-satisfied scalar or portfolio goals that have no original order. It
retains separate clock custody and uses fresh joint observations to establish
the original stability requirement. Every interval needs its own review and
confirmation. This development source still requires full MCP/stdio and
live-game qualification.

The motivating problem is not merely “let a model press keys.” Dwarf Fortress is an unusually rich
long-horizon environment, but a naive automation layer would expose incomplete observations,
command acknowledgements mistaken for success, unsafe retries, version drift, unbounded output,
and no durable explanation of why the fortress reached its current state.

`dwarf_fortress_mcp` instead treats the game as a partially observed, continuously evolving typed
world:

```text
observe exact state
→ orient economically
→ formulate semantic intent
→ prepare against witnessed state
→ revalidate authority and conflicts
→ commit idempotently
→ observe authoritative post-state
→ prove the goal or reconcile uncertainty
→ retain evidence for the next agent
```

## Implemented source

### Protocol 1.0: authenticated citizen reads

The production-source bridge exposes exactly:

```text
Handshake
ReadObservation
```

It includes:

- loopback bearer-token authentication;
- bounded nonce, client, token, frame, text, and payload domains;
- exact protocol, bridge, plugin, version, and method-manifest identity;
- stable unit-ID ordering and bounded citizen pagination;
- optional citizen-name projection;
- complete-roster coverage semantics;
- paused-world requirements for coherent multi-page assembly;
- fail-closed restart, generation, nonce, version, ordering, malformed-wire, and budget checks;
- no remote-service flag;
- no command, Lua, keyboard, arbitrary RPC, direct memory-write, filesystem, or mutation route.

The Rust trust domain uses supported out-of-process DFHack RPC. It contains no C/C++ FFI and forbids
unsafe Rust.

### Protocol 1.1: retained-announcement reads

Protocol 1.1 keeps the same two-method native waist and adds bounded announcement fields inside
`ReadObservation`. It has a distinct protobuf package, plugin, bridge version, source contract,
native receipt, A1-A6 acceptance campaign, evidence journal, diagnostic probe, adapter, and
separately named development MCP binary.

The canonical announcement model provides:

- strictly increasing report IDs;
- 512-record and 2,048-byte-per-text ceilings;
- oldest and latest retained report identity;
- explicit `gap_before_window` evidence;
- explicit `complete_through_latest` evidence;
- retained-suffix completeness distinct from complete fortress history;
- deterministic world entities, coverage, briefing, attention, and report-ID changes;
- no text-derived authority and no mutation method.

Citizen pagination and announcement continuation publish transactionally. No combined capsule is
visible until every required page agrees on the same observation instant and both domains are
complete under their declared limits.

Bootstrap uses one complete combined capsule. A primed replay layer supplies fortress identity,
source digest, and adapter initialization without another underlying bridge read, preserving the
full two-dimensional request surface:

```text
citizen pagination × announcement continuation
```

The development runtime is:

```bash
DFMCP_ALLOW_UNADMITTED_LIVE_V1_1=1 \
DFMCP_BRIDGE_TOKEN='<32..256-byte loopback secret>' \
cargo run --locked --bin dfmcp-live-v1-1-dev-server
```

It is explicitly unadmitted. It rejects production admission environment state, uses a distinct
session namespace, cannot consume a production ticket, and cannot appear in admitted Agent Turn
provenance.

See [`docs/LIVE_ANNOUNCEMENT_STREAM.md`](docs/LIVE_ANNOUNCEMENT_STREAM.md) and
[`docs/LIVE_ANNOUNCEMENT_IMPLEMENTATION_STATUS.md`](docs/LIVE_ANNOUNCEMENT_IMPLEMENTATION_STATUS.md).

### Canonical live state

A complete bridge publication becomes an immutable observation capsule. Transport pagination is not
canonical state: equivalent one-page and multi-page reads produce identical canonical bytes and the
same SHA-256 identity.

Current projections include:

- fortress identity, version manifest, clock, pause state, and citizen count;
- one entity per completely covered citizen;
- deterministic citizen-membership edges;
- optional citizen names plus profession, position, and basic status;
- protocol-1.1 announcement event entities and retained-window coverage;
- fact-level provenance tied to the source capsule digest;
- explicit complete, conditional, partial, and omitted domains;
- canonical anchors with observation epoch and sequence.

The live adapters implement heartbeats, ordinary state advancement, restart and clock-regression
resets, world/site/version switch refusal, exact queries, explanations, and read-only health
diagnosis.

### Agent-facing MCP

The public namespace remains the frozen eleven-tool waist:

| Tool | Role |
|---|---|
| `fortress.open_session` | Negotiate capabilities, budgets, fortress identity, and initial anchor. |
| `fortress.observe` | Refresh canonical state or return a heartbeat. |
| `fortress.query` | Run bounded semantic queries. |
| `fortress.plan` | Compile an intent in modes that support planning. |
| `fortress.commit` | Commit a prepared plan in modes that support effects. |
| `fortress.wait` | Poll active work or refresh when useful. |
| `fortress.cancel` | Request and reconcile cancellation in effect-capable modes. |
| `fortress.checkpoint` | Create a recovery point in checkpoint-capable modes. |
| `fortress.restore` | Restore into a new observation epoch. |
| `fortress.explain` | Explain state, provenance, plans, decisions, or failures. |
| `fortress.doctor` | Diagnose compatibility, bridge, state, and recovery posture. |

Live read-only modes grant only:

```text
doctor
observe
query
wait
```

The remaining tools stay registered for protocol stability and fail closed without reaching an
effect path.

Every success and error converges on a canonical Agent Turn Packet:

```text
identity + exact anchor + continuity
briefing + semantic changes + ranked attention
active work + legal affordances + next protocol steps
uncertainty + coverage + budget + typed references
```

After admitted startup, Agent Turns also expose the exact bridge protocol, ticket, compatibility
entry, registry, decision, monotonic floor, server receipt, launch, and executable identities. Those
fields explain authority; they do not create more authority.

### Gameplay development startup

For an operator-configured gameplay development process, the standard executable
also accepts one closed startup profile:

```text
dwarf-fortress-mcp serve-gameplay-dev tree
dwarf-fortress-mcp serve-gameplay-dev workshop
dwarf-fortress-mcp serve-gameplay-dev workshop-production
dwarf-fortress-mcp serve-gameplay-dev native-resource-project
dwarf-fortress-mcp serve-gameplay-dev manager-v1-23
dwarf-fortress-mcp serve-gameplay-dev bounded-clock
dwarf-fortress-mcp serve-gameplay-dev finite-bed
dwarf-fortress-mcp serve-gameplay-dev labor-order
dwarf-fortress-mcp serve-gameplay-dev mine
dwarf-fortress-mcp serve-gameplay-dev furniture
```

These select the existing [Tree 1.21](docs/TREE_HARVEST_MCP.md),
[workshop 1.20](docs/WORKSHOP_CONSTRUCTION_MCP.md),
[staged workshop and production](docs/WORKSHOP_PRODUCTION_MCP.md),
[fixed native resource project](docs/NATIVE_RESOURCE_PROJECT_MCP.md),
[cache-bearing Manager 1.23](docs/MANAGER_APPOINTMENT_V1_23.md),
[standalone clock 1.13](docs/BOUNDED_SIMULATION_MCP.md), or
[finite furniture-order](docs/SEMANTIC_WORK_ORDER_MCP.md) server, or the
[combined labor/order host](docs/COMBINED_PRODUCTION_MCP.md),
[original mining](docs/SEMANTIC_DIG_DEVELOPMENT.md), or
[original furniture construction](docs/SEMANTIC_FURNITURE_DEVELOPMENT.md) runtime
in the same process. Configure the selected profile's existing opt-in, source pins,
credentials, write authority and private recovery custody before startup.
Selection grants no authority. Unknown/missing profiles and extra arguments
refuse; production launch state remains refused. Each runtime preserves its
own eleven modern tools and typed plan/review/confirmation/recovery contract.
`finite-bed` retains the finite-order runtime's existing bounded furniture
recipes; request `wooden_bed` and amount 1 for the original bed objective.

The `mine` and `furniture` profiles expose one original excavation or exact-item
furnishing goal, including retained-source candidate discovery, fresh native
planning, separate confirmation and original completion monitoring. The primary
CLI validates their exact opt-ins and closed environment before starting stdio.
Designation or placement and optional clock advancement retain independent
operator gates. Mine keeps its dotted tool names and furniture keeps its
underscore names; send the exact names returned by tool discovery.

The Tree profile optionally owns [reviewed clock intervals](docs/TREE_HARVEST_CLOCK.md)
for its exact original harvest. With independent clock authority and explicit
session ticks, `kind="run_tree"` and `scope="clock"` advance and reconcile one
finite interval, then acquire fresh original supply evidence. Each interval
keeps the original deadline and remaining sample capacity; a clock receipt
alone never establishes harvested wood.

The native resource project can begin with `appoint_manager: true`, followed by
an optional `harvest_tree: true`, Workshop construction and its fixed furniture
stock goal or portfolio. It retains one original deadline and independently acknowledged
custody for every stage. Manager appointment proves the 1.23 production cache;
later production independently rechecks that exact original. Each native effect
still needs its own current review and explicit confirmation. This remains an
unadmitted development workflow; see the [configuration and recovery
contract](docs/NATIVE_RESOURCE_PROJECT_MCP.md).

The legacy `manager` startup still selects [Manager 1.22](docs/MANAGER_APPOINTMENT_MCP.md).
That generation proves its assignment/HF/history projection but omits the
production-responsibility cache; a completed appointment can therefore leave
work orders asking for a Manager. Use `manager-v1-23` with its distinct host
configuration, credentials and custody when testing production control.

The `labor-order` profile owns one original labor step and a dependent finite
furniture order, or an explicit portfolio of up to four furniture recipes, in a
single session. Before planning, Observe with `include_production=true`
(`include_operations=true` is an alias) captures
source-pinned inventory and job conditions at the same paused citizen tick.
Query can diagnose captured jobs, jointly allocate declared material needs, and
filter, rank or traverse that snapshot without native calls or effects. This
inspection is advisory; original growth baselines and native execution still
revalidate independently. Its per-step confirmations,
strict historical labor receipt and retained original custody control advancement;
insertion does not prove produced goods or original-goal completion.
With an explicit inventory minimum, Wait joins current labor and inventory under
the original deadline and sampled stability. Independently authorized, separately
confirmed clocks can advance the original order or finish inventory stability
after that order retires. Lost replies reconcile their original run keys without
repeating unpause; fresh joined evidence is still required for goal completion.
Portfolio Wait samples each original leaf and proves the complete parent only
when all original goals and current labor join at one coherent paused frontier.
For a desired furniture minimum, `kind="stock_target"` derives one finite order
amount from a fresh qualified inventory census using existing enabled workers.
An already-met target creates no order; an oversized deficit refuses. The
original census and a fresh empty manager queue are checked before insertion,
and monitoring/recovery retain the same target and amount.
Each process selects one runtime. A complete Tree-to-workshop-to-bed controller
remains unfinished. Changing profile requires a
separate configured process and preserves the previous original custody.
Actual gameplay acceptance, full qualification and admission remain separate;
original `.14` stays open. `serve` and `serve-live` keep their existing meanings.

### Deterministic laboratory

`dwarf-fortress-mcp serve` runs the same eleven tools against a deterministic laboratory
(`docs/LAB_SEMANTIC_ACTIONS.md`): every semantic action family with game-time obligations,
scenarios with a drink/food economy (`starter_fortress`) and a scheduled raid
(`besieged_fortress`), shared fortresses with leases and witness-based revalidation, per-turn
observed world changes, exact historical reads, objectives, and live routing of every sealed plan
onto the DFHack development families. With `DFMCP_LAB_STATE_DIR` set, `durable=true` fortresses
survive restarts with their checkpoints and carried obligations. Two operator commands use it:

```text
dwarf-fortress-mcp replay <bundle.json>                  # re-execute df://session/{id}/replay, report the first divergence
dwarf-fortress-mcp evaluate <scenario> <policy> <ticks>  # score idle | follow_recommendations deterministically
```

Laboratory results are semantics and calibration, never Dwarf Fortress evidence.

A resumed agent can [discover and inspect retained checkpoints](docs/RESOURCE_URIS.md#discovering-and-inspecting-recovery-points)
through the session's `checkpoint_catalog` link. Checkpoint IDs, retained labels and
saved-world anchors survive durable reopening, and exact state links let the
agent inspect a recovery point before explicitly requesting restore. Resource
inspection is read-only and requires current Observe authority; it does not
certify storage durability or grant Restore authority.

Structured queries can now model [dependency schedules with shared capacity](docs/DEPENDENCY_SCHEDULING.md)
and [weighted routes over observed relations](docs/WEIGHTED_ROUTES.md). Schedules
report contention delays and slot assignments alongside their dependency-only
lower bound. Weighted routes choose among multiple sources using qualified
integer edge costs and return exact path evidence. Both support current and
retained laboratory sources through the existing query tool, under current
authority and complete input/output bounds.

The same tool exposes [observed network throughput and bottleneck cuts](docs/NETWORK_FLOW.md)
through structured `max_flow`. Qualified finite edge capacities in one common
source-recorded unit produce per-edge flows and an equal-capacity minimum cut.
The certificate proves the optimum within that observed model. Source data must
already contain the capacity and unit facts; the query does not collect native
rates, dispatch work or establish actual game throughput.

Structured `min_cost_flow` adds [allocation at minimum cost](docs/MIN_COST_FLOW.md):
maximize delivery up to an explicit demand, then minimize its total cost.
Qualified capacities, costs per unit of flow and their source-recorded units
produce per-edge allocations, checkable residual potentials and a minimum cut
when demand cannot be met. This advisory analysis requires existing source
facts and creates no native dispatch.

The current spatial query can also [optimize complete furniture deliveries](docs/FURNITURE_ROUTE_ALLOCATION_MCP.md#search-alternative-items-and-minimize-complete-delivery-cost).
With `sequence_deliveries=true` and `minimize_delivery_cost=true`, it searches
alternative exact items and dependency-respecting delivery orders, accounting for
earlier placements that block later routes. Reports distinguish a proved minimum
modeled cost from a complete feasible incumbent with an explicit gap; strict mode
withholds unproved plans. The selected plan and effective request pass together
through the existing constrained furniture-batch intake.
Add [declared room terrain](docs/FURNITURE_ROUTE_ALLOCATION_MCP.md#check-the-room-before-placement)
to check every required floor and wall on that same map. When the room and
delivery checks pass, carry the exact items, order and room requirements into
one durable batch for joint completion monitoring.

Production goals can combine DRINK, FOOD, BED, DOOR, TABLE and CHAIR quotas.
Furniture orders consume finite wood, share finite worker/workshop
capacity, and create inspectable items. The planner budgets all requested
outputs together, includes food/drink consumption during the work, and can add
explicitly authorized labor and workshop setup. See the
[furniture production walkthrough](docs/CARPENTRY_PRODUCTION.md) and
[production reserve planning](docs/PRODUCTION_RESERVE_PLANNING.md).

In `starter_fortress_resources`, a
[resource acquisition goal](docs/LAB_RESOURCE_ACQUISITION.md) accepts
WOOD and PLANT stock minima and selects finite harvest sources automatically.
It can propose explicitly permitted labor enables, retains the original stock
goal, and shares the ordinary comparison, commit, wait and cancellation paths.
After cancellation or recovery, `continue_goal` retains the exact original
targets and labor policy and plans only the observed remainder once related
work is quiet.
Complete acquisition and observe its actual yield before using the inputs in
production, workshop or room plans.

Production requests can also opt into the
[resource-aware production workflow](docs/LAB_RESOURCE_PRODUCTION.md) with
`"acquire_resources":{"assign_labor":false}`. It retains the original output
quotas, proposes finite WOOD/PLANT acquisition when needed, and uses
`continue_goal` to propose production from newly observed stock. Every stage
has a separate review and commit; food/drink sizing includes consumption during
the gathering delay.

Add `reserve_until_tick` to fund those same quotas through an explicit future
tick using the [resource-reserve workflow](docs/LAB_RESOURCE_PRODUCTION_RESERVES.md).
It retains the original absolute tick across acquisition, production,
cancellation and recovery. Current stock minima and future reserve demand stay
separate, so gathering can lead into production while the present minima still
hold; already funded reserves cause no new work.

[Furnished room projects](docs/LAB_RESOURCE_ROOM_PROJECTS.md) can opt into the
same finite-input workflow by adding `acquire_resources` to `provisioned_room`,
including the room nested inside `connected_room`. Missing WOOD first produces
a harvest review; `continue_goal` retains the complete layout, furnishings and
entrance policy and proposes building from observed yield. The goal tracker
keeps acquisition-stage proof separate from full room completion. Both
single-level connections and explicit paired-stair connections are supported.
Open `starter_fortress_multilevel_resources` to combine finite WOOD/PLANT
sources with the observed terrain needed to gather, furnish and connect rooms
across levels through the same reviewed workflow.

The [native room-route workflow](docs/ROOM_ROUTE_WORKFLOW.md) can sequence
furnishings before their sources become blocked and jointly optimize item choice
and delivery cost. Explicit options preserve every original room and furnishing
constraint; subsequent checks retain the exact selected items and order. A
complete handoff can enter the separately reviewed
[durable room-backed batch](docs/ROOM_ROUTE_BATCH.md).

The [original Carpenter workshop workflow](docs/WORKSHOP_CONSTRUCTION_MCP.md)
documents the separate unadmitted workshop/1.20 native, safe-Rust and registered
eleven-tool development consumer. Focused execution and an actual-SDK diagnostic
build do not establish full final-source qualification, native R1, untouched-game
workshop construction or production admission.

The [one visible-tree supply workflow](docs/TREE_HARVEST_MCP.md) documents the
separate unadmitted 1.21 source path for normal chopping designations and fresh
ground-WOOD observations. Designation is not wood, and live proof remains pending.

### Original mining goals

The `serve-gameplay-dev mine` profile, also available as the dedicated
`dfmcp-live-semantic-dig-dev-server`, joins a paused spatial
observation, one original Mine plan, paired native preparation, one confirmed
designation and fresh excavation evidence through the existing eleven tools.
Original action identity, deadline, cadence and stability survive recovery.
Designation receipts and historical achievement stay separate from current
excavation proof, and an uncertain reply never permits another designation.

The workflow supports human review between requests on the original prepared
connection. Failed waits withdraw cached goal proof and interrupt unfinished
stability. Optional independently authorized finite runs advance the exact
original goal through separate plan/review/confirmation steps, preserving its
deadline and cadence. Wait reconciles and samples without starting runs. Pending
dry Mine walls can qualify for advancement while remaining unproven excavation.
See the [finite mining clock workflow](docs/SEMANTIC_DIG_CLOCK.md).
This is an unadmitted development
profile with explicit operator configuration and a pre-seal disposable-fortress
checkpoint exception. See the [mining workflow](docs/SEMANTIC_DIG_DEVELOPMENT.md)
for setup and exact recovery.

### Sparse mining projects

The `dfmcp-dig-control-dev-server` also executes retained floor blueprints with
multiple rooms, corridors and levels. It partitions exactly the selected tiles
into bounded native regions, keeps their original keys and receipts, and exposes
one fresh review and confirmed designation at a time through the eleven tools.
Unknown, refused or cancelled work blocks later regions. Complete project
inspection, exact offline/reconcile/control reopening and permanent stopping
preserve the original history; designation remains separate from excavation
completion. See the [MCP blueprint workflow](docs/DIG_BLUEPRINT_MCP.md) for this
unadmitted development profile and its limits.

After every original region is designated, the same server can monitor the
whole blueprint through an independently pinned map source. One paused capture
checks every selected tile for dry, visible, undesignated floor; all targets
share one fixed sampled stability window. Durable progress, exact restart,
bounded tile diagnostics and monitor-only cancellation preserve the original
receipts and distinguish fresh results from historical achievement. See the
[whole-blueprint monitoring workflow](docs/DIG_BLUEPRINT_MONITOR.md). Dedicated
monitor-only recovery can inspect or stop intact progress history even after
the original native journal or blueprint parent becomes unavailable.

### Complete native room recipes

The spatial furniture query can compile bedroom clusters, office clusters,
dormitories and dining pairs into complete room goals. It derives corridors,
private walls, furnishings and an entrance, then qualifies exact item deliveries
and finished access against one current observation. Successful results export
the existing exact plan and durable version 2 room request. No excavation or
room assignment is implied. See [recipe requests](docs/FURNITURE_ROUTE_ALLOCATION_MCP.md#compile-a-complete-room-recipe)
and [geometry](docs/NATIVE_ROOM_LAYOUT.md). Optional `origin_grid` searches up to
16 nearby origins for the first complete observed handoff, retaining all attempt
outcomes under one total allowance. The selected site and exact items stay
fixed through the existing native workflow. See [bounded site selection](docs/FURNITURE_ROUTE_ALLOCATION_MCP.md#select-the-first-established-site-in-a-bounded-origin-grid).

To start a room that still needs digging or furniture, pass the same fixed
recipe directly to `room_excavation`. It exports the complete original room
and surveys the exact remaining excavation without requiring stock. See
[recipe-to-excavation planning](docs/ROOM_EXCAVATION_MCP.md#start-from-a-room-recipe).
After excavation, submit the saved or recovered original directly to
`furniture_route_allocation`. It retains every constraint and dependency and
exports an exact native room/furniture pair only after delivery, terrain and
final access qualify together. See
[retained-original delivery](docs/FURNITURE_ROUTE_ALLOCATION_MCP.md#continue-a-retained-original-room).

Use `room_stock` with that same original to identify missing furniture and
propose finite native stock targets. It accounts for excluded or distant stock,
retains all room constraints, and can export a separately reviewed production
request pinned to the complete cross-plugin inventory census. Worker selection
and timing are explicit. After production, reassess the unchanged room through
fresh delivery and placement review. See [room shortage production](docs/ROOM_STOCK_MCP.md).

### Durable whole-room readiness

The development room workflow can monitor every original floor, required wall
and placed furnishing in one shared stability window. Start from the original
room-backed placement batch with `scripts/track_room_readiness.py`; `sample`
continues the fixed goal across processes, `wait` supervises bounded consecutive
samples, `inspect` replays its evidence, and `cancel` stops monitoring while
retaining the placement history. Full map and
receipt-linked operations evidence is journaled before success is acknowledged.

This uses the existing unadmitted query profiles and reports historical sampled
readiness. Native room assignments and present usability remain unproven. See
the [room readiness workflow](docs/ROOM_READINESS.md) for commands and limits.

## Exact admission, not “works on my machine”

Source presence is not compatibility evidence. One exact tuple must pass:

```text
R1 native plugin build and binary inventory
R2 authentication and non-disclosure matrix
R3 deterministic complete-read matrix
R4 restart, drift, gap, and partial-publication fencing
R5 cold-agent semantic orientation
```

Protocol 1.1 additionally requires its complete A1-A6 announcement campaign and a re-executed
baseline citizen campaign under protocol 1.1.

Only reviewed evidence may be promoted into:

```text
architecture/live_compatibility_registry_v1.json
```

The registry currently has zero entries. Therefore the repository does not claim a runnable
admitted live configuration.

### Local anti-rollback floor

A deployment host separately maintains an owner-only monotonic floor for the last accepted exact
registry bytes:

```text
architecture/live_compatibility_floor_v1.json
scripts/live_compatibility_floor.py
```

The floor uses exact `0700` directory and `0600` file custody, no-follow reads, compare-and-swap,
atomic fsynced replacement, a monotonic sequence, a digest chain, and preservation of every prior
accepted entry ID. An older but valid registry cannot silently replace the trusted generation.

The floor is local custody. It does not admit a tuple, implement distributed consensus, or defend
against compromise of the owning account or root.

### Authority-free readiness doctor

Before touching a bridge secret or executing a binary:

```bash
python3 scripts/doctor_live_admission.py \
  /path/to/live-deployment-manifest.json \
  --registry architecture/live_compatibility_registry_v1.json \
  --compatibility-floor /private/dfmcp/live-compatibility-floor.json \
  --require-entry-id <64-hex-entry-id>
```

The deterministic doctor checks registry, floor, exact tuple, and optional server artifact. It does
not execute the server, connect to DFHack, read the bearer token, alter custody, or grant
capabilities.

### Protocol-bound V2 process boundary

`architecture/live_admission_ticket_v2.json` closes protocol confusion at the final launch seam. The
exact protocol must agree across:

```text
deployment manifest
→ compatibility decision
→ launch record
→ single-use ticket
→ DFMCP_ADMITTED_BRIDGE_PROTOCOL
→ Rust admission provenance
→ final private runner
```

Both launch and ticket digests cover the protocol. The production map currently contains only:

```text
1.0 → dwarf-fortress-mcp serve-live → private protocol-1.0 server
```

Protocol 1.1, unknown protocols, mismatches, and legacy V1 tickets fail before server startup. A
future protocol-1.1 production runner cannot be added safely until its separate source, native,
live, registry, floor, artifact, and dispatch evidence exists.

The launcher additionally verifies exact registry/floor generation, required entry ID, source-bound
server receipt, loader hygiene, executable owner/mode/device/inode/length/SHA-256, and descriptor
stability. It issues an exact-mode `0600` ticket inside a real exact-mode `0700` directory and
executes only the already-qualified descriptor. The Rust process repeats the process, protocol,
capability, custody, and executable checks, deletes the ticket, and only then starts MCP.

Direct `serve-live` invocation fails closed. No path-based execution fallback exists.

See [`docs/LIVE_COMPATIBILITY_ADMISSION.md`](docs/LIVE_COMPATIBILITY_ADMISSION.md).

## Canonical source custody

Release source is produced from one exact clean Git commit, not copied from an ambient worktree:

```bash
scripts/create_source_bundle.sh
```

The bundle system uses canonical Git archive modes and metadata, an ordered manifest of every
tracked regular blob, hostile tar verification without extraction, create-only verification
receipts, and sibling-directory atomic publication after every check succeeds.

A source bundle proves source and archive identity only. It does not prove compilation, tests,
compatibility, binary reproducibility, or runtime admission.

See [`docs/SOURCE_BUNDLE.md`](docs/SOURCE_BUNDLE.md).

## System architecture

The target is one synthetic system with authoritative, cognition, effect, and deployment-admission
boundaries.

```mermaid
flowchart TB
    A[Agents / MCP clients] --> B[Session, capability, budget, continuity]
    B --> C[Authoritative observations, evidence, intents, witnesses]
    C --> D[Multi-version semantic world]
    D --> E[Derived graph, search, attention, counterfactuals]
    D --> F[Prepared plans and conflict validation]
    F --> G[Typed out-of-process DFHack effect boundary]
    G --> H[Dwarf Fortress + DFHack]
    H --> C
    C --> I[ATP state and evidence movement]
    J[Registry + floor + receipt + V2 ticket] --> B
    J --> G
```

### Authoritative plane

The only source of truth for what was observed, what effect was attempted, and what was proved:

- immutable observation capsules;
- multi-version semantic state;
- positive, negative, range, aggregate, spatial, and epoch witnesses;
- sealed plans and idempotent effects;
- bounded obligations;
- checkpoints, reconciliation, evidence, and compatibility epochs.

### Cognition plane

Discardable, rebuildable, anchor-bound intelligence:

- graph and spatial projections;
- deterministic graph algorithms and decision witnesses;
- search and knowledge generations;
- attention, affordances, recommendations, and counterfactuals;
- evidence-gated memory export.

It may propose an intent. It cannot authorize or dispatch an effect.

### Effect plane

The target mutation protocol is always:

```text
prepare → revalidate → commit → observe → prove
```

A transport acknowledgement is not game success, and game mutation is not goal completion. Unknown
outcomes remain indeterminate until observation and operation lookup reconcile them. The current
live protocols expose no mutation method.

## Franken substrate synthesis

| Project | Accretive role |
|---|---|
| [`asupersync`](https://github.com/Dicklesworthstone/asupersync) | Sole async runtime, structured concurrency, cancellation, deterministic lab, ATP foundation. |
| [`frankensqlite`](https://github.com/Dicklesworthstone/frankensqlite) | MVCC, witnessed reads, negative SSI, deterministic rebase, certified merge. |
| [`frankenfs`](https://github.com/Dicklesworthstone/frankenfs) | Root-last publication, crash matrices, generation fencing, retrievability. |
| [`frankensearch`](https://github.com/Dicklesworthstone/frankensearch) | Progressive bounded cognition, immutable generations, explicit completeness. |
| [`franken_markdown`](https://github.com/Dicklesworthstone/franken_markdown) | Dependency-light semantic extraction, exact spans, transactional sibling publication. |
| [`frankengraphdb`](https://github.com/Dicklesworthstone/frankengraphdb) | One version universe, incremental graph projections, branch-per-agent experiments. |
| [`franken_networkx`](https://github.com/Dicklesworthstone/franken_networkx) | Canonical graph semantics, tie-break policies, complexity and decision witnesses. |
| [`fastmcp_rust`](https://github.com/Dicklesworthstone/fastmcp_rust) | Owned modern-only MCP 2026-07-28 presentation plane. |
| [`eidetic_engine_cli`](https://github.com/Dicklesworthstone/eidetic_engine_cli) | Evidence-linked advisory campaign memory with no authority path. |
| [`doodlestein_self_releaser`](https://github.com/Dicklesworthstone/doodlestein_self_releaser) | Local/self-hosted qualification and exact release asset contracts. |

The production dependency universe is closed. Rust is 2024 edition on the latest nightly, unsafe
code is forbidden, `asupersync` is the sole async runtime, and broad substitute frameworks are not
admitted.

## Build and qualify

The normative local gates are:

```bash
./scripts/verify.sh
./scripts/qualify_local.sh
```

They are intended for controlled local or self-hosted machines. GitHub workflow files are portable
job specifications for `doodlestein_self_releaser`, `act`, or controlled hosts; they are not
correctness authority.

A static-only, dirty-tree, or missing-Rust run is development evidence, never release evidence. Full
local qualification requires exact source integrity, every Python/shell contract, locked/offline
Cargo metadata, rustfmt, warning-denied Clippy, debug and release tests, warning-denied rustdoc, and
executable checks.

Protocol 1.1 has a narrower source-only qualifier:

```bash
scripts/qualify_live_announcement_source.sh
```

It still does not prove a native plugin build, A1-A6, baseline R2-R5, registry admission, or
production runtime admission.

After full local qualification, qualify the protocol-1.0 release server separately:

```bash
scripts/qualify_live_server_binary.sh \
  target/qualification/<run>/qualification-receipt.json \
  target/live-server-binary-qualification/<run>
```

## Immediate roadmap

1. Produce a full latest-nightly clean-head qualification receipt.
2. Qualify the exact protocol-1.0 server binary.
3. Run R1-R5 for one exact current protocol-1.0 tuple.
4. Review and promote it, advance a deployment floor, and launch through the V2 protocol boundary.
5. Separately qualify protocol 1.1 source, native plugin, A1-A6, and baseline R2-R5.
6. Add a protocol-1.1 production runner only after its complete evidence chain exists.
7. Expand read coverage through jobs, items, buildings, and bounded map state.
8. Add pause/resume only as a separately versioned, witnessed, idempotent, reconciled mutation
   generation.

## Documentation map

1. [`IMPLEMENTATION_STATUS.md`](IMPLEMENTATION_STATUS.md) — exact present evidence posture.
2. [`AGENTS.md`](AGENTS.md) — normative engineering rules.
3. [`docs/AGENT_OPERATING_MODEL.md`](docs/AGENT_OPERATING_MODEL.md) — synthetic agent control loop.
4. [`ARCHITECTURE.md`](ARCHITECTURE.md) — compact system map.
5. [`COMPREHENSIVE_PLAN_FOR_DWARF_FORTRESS_MCP.md`](COMPREHENSIVE_PLAN_FOR_DWARF_FORTRESS_MCP.md) — full target plan.
6. [`FRANKENSTACK_DEEP_DIVE.md`](FRANKENSTACK_DEEP_DIVE.md) — source-level substrate synthesis.
7. [`MCP_SURFACE.md`](MCP_SURFACE.md) — frozen protocol waist.
8. [`docs/LIVE_DFHACK_READ_PATH.md`](docs/LIVE_DFHACK_READ_PATH.md) — protocol-1.0 read path.
9. [`docs/LIVE_ANNOUNCEMENT_STREAM.md`](docs/LIVE_ANNOUNCEMENT_STREAM.md) — protocol-1.1 announcement semantics.
10. [`docs/LIVE_COMPATIBILITY_ADMISSION.md`](docs/LIVE_COMPATIBILITY_ADMISSION.md) — exact evidence and V2 launch chain.
11. [`docs/LOCAL_QUALIFICATION_AND_RELEASE.md`](docs/LOCAL_QUALIFICATION_AND_RELEASE.md) — local trust model.
12. [`docs/SOURCE_BUNDLE.md`](docs/SOURCE_BUNDLE.md) — canonical source custody.
13. [`ROADMAP.md`](ROADMAP.md) — gate-based next steps.

## Hard refusals

This project does not accept:

- arbitrary command or Lua execution through the default MCP surface;
- direct memory scraping or C/C++ FFI in the Rust trust domain;
- hidden second async runtimes;
- inference, memory, attention, recommendations, or text as mutation authority;
- absence claims without complete-domain coverage;
- retrying indeterminate effects blindly;
- path-based fallback after qualifying a different executable inode;
- protocol selection that is not covered by the compatibility, launch, and ticket digests;
- treating source presence, development execution, unit tests, old receipts, or a green badge as
  current live evidence.

The standard is not “the command ran.” The standard is exact state, bounded authority,
deterministic behavior, replayable evidence, and honest uncertainty.

### Civilian recovery in the laboratory

After configuring protection with `civilian_protection_v1`, inspect
`fortress.query` mode `civilian_recovery`. The world owner tracks consecutive
qualified clear observations across calls and shared sessions. Once its 100-tick
clear interval is ready, `fortress.plan.blueprint` accepts the JSON string
`{"template":"civilian_release","burrow":"3001"}`. Review and commit its digest
at the same anchor; both dependent release effects recheck current threats and
the complete civilian roster with exact generations. Restore and restart rebuild
clearance. See [the protection and recovery workflow](docs/MCP_CIVILIAN_PROTECTION.md).
