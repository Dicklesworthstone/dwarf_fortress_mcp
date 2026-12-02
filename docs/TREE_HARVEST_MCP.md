# One visible tree development supply path

Tree-harvest/1.21 belongs to original `dfmcp-reality-wiring-proof-4bf.14`.
It is an isolated, unadmitted development profile. It adds one supported
`DFHack::Designations::markPlant` designation, followed by foreground observation
of a root-coordinate predicate and eligible ground WOOD. It does not establish
live felling, tool acquisition, scheduling, a workshop, a bed or admission.

Fresh-embark scouts found the three logs were reciprocal PERM materials of the
Wagon. Imported flags and operator permission do not make structural materials
free. This route neither borrows them nor changes workshop/1.20's ground-only
policy. It does not detach items, change flags or force jobs/equipment.

`dfmcp-tree-harvest-v1-21-dev-server` preserves the existing eleven modern MCP
tool names. Directly callable names use underscores; dotted operation tags in
Agent Turns remain semantic labels. No client argument chooses a root, protocol,
source, native address, path, endpoint, arbitrary command or Lua.

## Scope and evidence

The host pins world/site, software versions, generation and map dimensions.
The default profile also pins one visible mature-root coordinate. The optional
bounded-search profile selects that coordinate from a closed host domain before
creating the same root-bound original custody. There is no stable plant ID in this SDK. Root and
species continuity are coordinate predicates, never original entity identity.
Capture validates bounded tree dimensions and every cell of the body cuboid plus
a horizontal halo for visibility before serializing body data. Belowground roots
remain unobserved. The exact supported southeast-trunk designation coordinate is
computed by `getPlantDesignationTile`, and may differ from the root. Worker and
tool approach facts refer to that computed target.

The complete loaded-map read scope is explicit because this slice scans bounded
plant, job, citizen and visible-tool/item registries. Hidden-domain absence is
not inferred. Direct designation authority and the process-local exclusive lease
cover the observed tree/body/halo plus the entire touched 16x16 scheduling block.
The host effect ceiling must contain that derived cuboid, and protected regions
must not intersect it. Exact scoped grants are supported; a global mutation
grant is not required. The local lease does not globally fence controllers.

An eligible CUTWOOD worker is living, active, adult, sane, visible, a citizen,
labor-enabled, unit-specifically labor-valid, job-available and observed connected
to a target approach. An axe offer has bounded exact unclaimed flags/references
and a reciprocal TEMP Wagon relation. This is an observed offer, not equipment,
reservation, acquisition, assignment or a scheduling guarantee. PERM roles fail.

`markPlant` changes the normal Default chop designation and block designated bit.
The insertion receipt independently double-captures that exact poststate. The
internal shared engine's phase `Placed` means designation acknowledged here;
it never means a felled tree or produced wood. Ordinary mine generations 1.15
and 1.16 continue to exclude TREE.

## Closed host launch

Without the optional original-bound clock, the accepted DFMCP environment names are:

```text
DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_V1_21=1
DFMCP_TREE_HARVEST_MCP_CONFIG=<closed JSON>
DFMCP_TREE_HARVEST_TOKEN=<operator-held 32..256-byte native credential>
DFMCP_TREE_HARVEST_ALLOW_DESIGNATE=1
```

Any present production launch/protocol state or another DFMCP profile refuses
before stdio starts, with nonzero process status. The native plugin has its own
1.21 opt-in, credential and write gate. The dedicated process uses the existing
process-scoped family 31; this number is also used by other isolated development
profiles, so process isolation and closed launch state are required. No core ID
format is enlarged and no production ticket is consumed. The optional clock adds
only `DFMCP_ALLOW_UNADMITTED_TREE_CLOCK`, `DFMCP_RUN_TOKEN` and
`DFMCP_RUN_ALLOW_CLOCK` under its independently configured policy; see
[the original Tree clock](TREE_HARVEST_CLOCK.md).

The configuration is environment JSON, not an externally mutable config file:

```json
{
  "schema": "dfmcp.tree-harvest-mcp-development/1",
  "directory": "/private/tree-harvest",
  "endpoint": "127.0.0.1:5000",
  "initialize": true,
  "acknowledged": null,
  "world_folder": "<accepted source folder>",
  "site_id": 0,
  "df_version": "<observed exact version>",
  "dfhack_version": "<observed exact version>",
  "generation": 1,
  "recovery_generation": null,
  "map_dimensions": [64, 64, 8],
  "root": [15, 15, 2],
  "read_scope": [0, 0, 0, 63, 63, 7],
  "scope": [0, 0, 0, 63, 63, 7],
  "protected": [],
  "authority_expires_tick": 20000,
  "lease_ticks": 1200,
  "checkpoint": "disposable-fortress-no-checkpoint"
}
```

Example numbers grant nothing; replace them with independently accepted facts.
The existing absolute owner-private 0700 directory must already exist. New
custody exclusively creates regular single-link 0600 `tree-harvest.journal` and
`tree-harvest.ack`; missing, corrupt, empty or rolled-back recovery files refuse.
There is no checkpoint provider or automatic rollback.

## Discover the original root inside MCP

For a new standalone or project-owned Tree session, use the closed host schema
`dfmcp.tree-harvest-search-mcp-development/1` to discover a harvest candidate
during opening. Keep the source, read/effect scopes, protected regions,
authority, private directory and optional clock configuration above. Replace
the schema and add a bounded extent:

```json
{
  "schema": "dfmcp.tree-harvest-search-mcp-development/1",
  "root": [13, 13, 2],
  "root_extent": [8, 4, 1]
}
```

This is a fragment of the complete host configuration. In this schema, `root`
is the inclusive search origin and `root_extent` contains positive x/y/z counts.
The product must be at most **32 roots**, and the complete domain must fit the
pinned map and the host effect ceiling. The existing fixed-root schema rejects search and selection fields.
A fresh search rejects `selected_root`; the caller cannot supply a preferred
winner through either configuration or an MCP request.

Opening reads candidates in deterministic z, then y, then x order. It requires
one paused source and registry frontier throughout, skips candidates without
complete native tree/worker/tool readiness or whose derived effect scope
violates the host policy, and independently rereads the first eligible winner.
The winning canonical capture must match exactly. A changed winner or source
refuses the opening; it does not continue to another candidate.

The scan uses only `ReadTreeHarvest` after the normal handshake. It neither
prepares a designation nor advances time. Only after selection succeeds does
the owner create the ordinary journal and independent acknowledgement, both
bound to the selected root. A search refusal before selection creates no Tree
custody. Hidden roots and incomplete native coverage remain explicit unknown
evidence; a negative search describes only the inspected host domain and policy
at that observed frontier.

If selection succeeds but later private-custody opening fails, the error retains
the selected-root report and explicitly says custody creation may have started.
Keep that selector and inspect the existing files; the failed opening does not
authorize a new root, repair or another initialization attempt.

The `root_search` result describes the domain, deterministic selection,
examined/unknown counts and selected witness. The selected root also appears
in the retained custody reference. Treat the search report as opening evidence,
not as a newly sampled claim on later Query or recovery calls. Later Observe,
Plan, Commit and Wait use the same selected root and the existing original
review, confirmation, lease and proof rules.

Search sessions default to **512 MiB of logical byte-work**, within the
unchanged public maximum. The owner reserves the complete worst-case scan,
winning reread and remaining opening work before native contact. Each read
uses the same shrinking foreground wall deadline; unused search allowance
cannot be recycled into more candidates. Ordinary fixed-root defaults remain
256 MiB without a clock and 512 MiB with a clock.

On reopening, preserve the original search origin and extent and supply
`selected_root` from the retained reference, alongside `initialize: false`
and the exact existing acknowledgement. The selected coordinate must belong
to the domain and match the actual root-bound journal. Recovery never rescans,
selects another root, initializes missing files or restores preparation.
Offline recovery needs neither a native token nor a connection.

The [native resource project](NATIVE_RESOURCE_PROJECT_MCP.md#optional-tree-stage)
accepts this search schema with `harvest_tree: true`. Its original policy fixes
the complete root domain before Tree opens. The first acknowledged Tree
checkpoint retains the actual `selected_root`, including before any original
designation has been planned. A fixed-center or bounded-site Workshop template
can then import only that selection: the typed handoff must match the parent's
exact Tree acknowledgement, original key, plan digest, deadline and resolved
dispatch history. The importer still independently verifies the original files
Offline and freshly qualifies the wood and Workshop candidate. Fixed-root
projects retain their existing behavior.

A refused search or later opening failure can consume a newer Tree tick before
a child owner exists. The parent retains the greatest such tick in the returned
`parent_acknowledged.authority_tick_floor`. Preserve that complete failure
reference for recovery. When no new parent frame was appended, this floor is
external rejection evidence; it does not invent a durable observation or a
different selected root. Recovery keeps the original domain and exact selector
and never repeats the root search.

### Discover a root connected to an observed staging tile

The third explicit host schema,
`dfmcp.tree-harvest-staging-mcp-development/1`, adds a bounded Map/1.5 route
requirement to the same original-root search. It needs the independent
`DFMCP_ALLOW_UNADMITTED_TREE_STAGING=1` opt-in and `DFMCP_MAP_TOKEN`, alongside
the existing Tree configuration and permissions. Both profiles use the Tree
configuration's numeric loopback endpoint; there is no separate Map endpoint
or caller-selected MCP route. The fixed-root and ordinary search schemas
reject `staging` fields.

Keep the complete existing host configuration and replace its search fields
with this illustrative fragment:

```json
{
  "schema": "dfmcp.tree-harvest-staging-mcp-development/1",
  "root": [13, 13, 2],
  "root_extent": [8, 4, 1],
  "staging": {
    "map_generation": 91,
    "region_origin": [10, 10, 2],
    "region_size": [20, 12, 1],
    "from": [28, 15, 2]
  }
}
```

The explicit region must fit the pinned loaded map, contain the staging tile
and all roots, and have at most **4,096 tiles**. The existing root domain still
contains at most **32 roots**. Map generation is independently pinned; it need
not equal the Tree generation. The staging tile must be an observed empty,
dry floor or supported stair. Protected cuboids exclude route tiles as well
as retaining their existing effect restrictions. The Tree effect ceiling
continues to constrain the complete body/halo and scheduling block; it does
not restrict the separate read-only staging path.

Opening acquires one complete paused Map capture, closes that connection,
performs the bounded Tree scan and exact winning reread, closes Tree, and
acquires a second Map capture. Both Map endpoints must agree completely,
including their manifest. This bracket is required for both successful
selection and a successful negative search. Every Tree capture must agree
with the Map source's software, fortress, site, dimensions and tick, and with
all overlapping shared cell fields and visibility. Source disagreement,
changed authority or exhausted work refuses opening before Tree custody is
created. All three acquisitions retain one shrinking foreground deadline;
their complete allowance is reserved before the first connection.

One shared cardinal floor/paired-stair flood skips native-ready trees without
a modeled approach. Hidden, missing, occupied, wet, hot, designated, protected
and unsupported route cells are excluded. The selected stance is a cardinal
same-level neighbor of the **actual southeast chopping designation**, which
can differ from the root. Distance and then flattened tile index break ties.
The `root_search.staging_approach` report includes the complete path, step
count and Map, Tree, policy and path commitments. The complete search report
must fit **16 KiB**: a longer route or report refuses opening instead of being
truncated. The route model has one cumulative one-million-unit work ceiling
across the whole scan.

`complete_observed_model_negative` describes only the fully examined native
root domain under this bounded observed route model. Hidden or unsupported
terrain cannot prove a game route absent; `complete_negative` remains false
for staging searches. Equal endpoints do not prove an atomic combined
snapshot, uninterrupted stability, unit-specific game pathfinding, hauling,
future felling safety or completed harvest. The path is historical opening
evidence, not a current route precondition on later Observe, Plan or Commit.

On recovery, retain the original schema, complete `staging` policy, search
domain and exact `selected_root` with the existing acknowledgement. Recovery
does not contact Map, rebuild a route or select a replacement root. Offline
recovery may omit the Map credential; the configured staging opt-in remains
required. The same schema is supported by an original project-owned Tree
stage without changing the later Workshop handoff or effect confirmations.

## One original attempt and foreground proof

Open control (default wall budget 60000ms), observe the original selected offer, and call `fortress_plan` with a JSON
`request` containing only `kind="fell_one_visible_tree"`, exact
`expected_observation`, and `deadline_tick`. Review root/species/body, computed
target, source, worker/tool offers, effects, lease and the exact review seal.
Preparation does not change the game. The original horizon is at most 12000
ticks and cannot be renewed. A monitoring horizon advances no clock.

Confirm exactly that seal with `fortress_commit(..., confirmed=true)` on the
original prepared connection. The held connection is preflighted before any Dispatched record; an already
expired deadline returns `budget_exceeded` with original custody intact and no
writer frame. This consumes local permission and never renews the connection.
A deadline race after durable dispatch remains indeterminate. The journal
synchronizes Dispatched, then the
independently retained acknowledgement, then rechecks authority/lease/guard
before one native dispatch. Dispatch consumes local permission before any
fallible entry check. Failed budgets, cancellation, revoked grants or transport
errors cannot revive it when a valid context returns. Query-cleared and other
connections cannot borrow preparation. Each operation shares one shrinking wall
deadline and charged byte allowance across I/O, guard, ACK and writer.

`fortress_wait` reconciles the same native key or takes one fresh progress sample.
The journal acknowledges a sample-start latch before reading; lost publication
cannot silently become a new goal. Full-history generation/tick/sequence/item
high-water and sticky original-continuity loss survive reopen. Indeterminate
native history can become only indeterminate or verified designation; negative
receipts cannot erase uncertainty. Post-writer custody failure reports the exact
original key as indeterminate and never grants another writer.

The foreground goal requires a paused fresh same-source/epoch observation:
the root mature-tree predicate is absent, no nearby felling job is observed, and
new eligible ground WOOD exists above the original item-ID horizon. Item rows
are sorted by ID. Spatial coincidence does not establish causal item provenance.
The workshop/1.20 native read must independently qualify a selected fresh log
and its exact nine-floor candidate before constructing the original workshop.
Repeated Wait retains historical achievement without relabeling it fresh.

Keep both custody files and the externally acknowledged `{journal_id,head,frames}`
pin. Recover and offline modes use `initialize=false`; checked descendants may
resume evidence but never restore dispatch permission. Offline performs no
native calls or custody writes. A valid-prefix journal rollback is rejected by
the independent ACK even after a lost MCP reply. This is local crash custody,
not protection against rollback of both stores and every external pin.

Every error and overflow keeps the canonical Agent Turn spine. Canonical world
anchor is null and continuity explicitly unestablished. Native references and
verified local custody are separate. A pre-effect invalid request has no invented
indeterminate effect or null reference. Actual dispatch uncertainty retains its
original key, seal and no-retry requirement.

## Bounded modern result evidence

Each tool returns a typed modern complete result. `content[0]` is a complete
Agent Turn packet with its session, original key, independent ACK and recovery
references. Native capsule bytes occupy subsequent text content blocks, each
at most 48000 lowercase hex characters (24000 decoded bytes). They are separate
MCP blocks, never chunks hidden inside a single oversized text value.

Every `native_capture_hex` occurrence, including the retained original source,
is replaced with an explicit descriptor. For example:

```json
{
  "schema": "dfmcp.tree-native-capture/1",
  "field_path": "/result/observation/native_capture_hex",
  "encoding": "hex",
  "byte_length": 30489,
  "sha256": "<SHA256 of the complete canonical native bytes>",
  "blocks": [
    {"content_index": 1, "offset_bytes": 0, "byte_length": 24000,
     "sha256": "<SHA256 of this decoded block>"},
    {"content_index": 2, "offset_bytes": 24000, "byte_length": 6489,
     "sha256": "<SHA256 of this decoded block>"}
  ]
}
```

`field_path` uses JSON Pointer escaping. Indices address this response's content
array and are allocated in serialized field traversal order. A consumer must
verify the path, strict ordered indices, contiguous offsets, exact lengths,
lowercase hex, per-block hashes and complete hash before exposing reassembled
canonical bytes. Missing, reordered, duplicated, unreferenced or tampered blocks
fail verification. These descriptors supply evidence, never mutation authority.
Small-packet consumers retain the Agent Turn and ACK in `content[0]`, but must
explicitly resolve descriptors when full native evidence is needed.

The pinned transport's 65536-byte string and 1MiB complete-result guards remain
unchanged. The producer serializes the complete typed result with empty ordinary
tool-result metadata, matching the pinned dispatch and retained actual wire data.
It reserves the larger admitted ID representation: a 4096-byte integer lexeme
(string IDs allow 256 encoded bytes), plus framing and newline, inside the
existing 512KiB product ceiling. If remaining metadata cannot fit, the bounded AgentTurnBuilder fallback
keeps original custody/ACK and uncertainty and explicitly omits full evidence.
It does not report an effect completed or grant retry permission. The exact
encoded publication boundary is checked while the session owner is still held;
a review that cannot be published loses its local permit before another request
can acquire the owner.

Live I's rejected result and its initial custody remain untouched. Independent
old-cfcc replay of unchanged J's 30489-byte native capsule reproduces `-32603`;
its 60978 hex characters fit individually, while the complete packet does not.
A separate valid 67676-byte protocol-double capsule also reproduces the old
failure; this is component replay, not a recovered I response or another game
run. Repaired-source Rust/stdio execution and new J replay remain pending until
their exact-source receipts exist. Neither replay proves felling or wood supply.

## Clock and qualification boundaries

Broader world evolution and future falling-tree consequences require separately
authorized clock exposure; visible body checks do not certify falling safety.
The Tree server can now optionally own original-bound Run/1.13 intervals through
its existing tools. Explicit `max_game_ticks` defaults to zero; `kind="run_tree"`
and separate `scope="clock"` review/commit/Wait/Cancel preserve the same original
Tree target and inherited deadline. Each interval remains at most 1200 game ticks
and 60000 wall milliseconds. Both durable Run boundaries require fresh Tree
progress and independent ACK, and complete sample/frame/byte capacity is admitted
before control. A settled clock is followed by fresh Tree supply evidence.

The native protocols and separate generic Run server are unchanged. The new
consumer removes manual cross-server coordination without granting designation
permission, proving causal wood output, or renewing the horizon. Keep the Tree
ACK and `tree-harvest.clock.journal` recovery ID/head through failure, close and
reopening. Recover/Offline restore no clock control. The full configuration,
review sequence, capacity limits and executed evidence are in
[TREE_HARVEST_CLOCK.md](TREE_HARVEST_CLOCK.md).

Both mandatory full commands retain all 43 gate IDs and add Tree checks inside
existing gates. The machine contract and static checker bind exact source/test
names, original vectors and native mutants. Cargo registers the actual seven-case
modern stdio subprocess suite in debug and release. Native component tests use
SDK/protobuf doubles, not DF. Matching real-SDK builds of both Tree and workshop
are required because they share the extracted one-attempt engine. Source/focused
execution, full Rust qualification, native R1, live proof, cleanup and admission
remain distinct. Original `.14` workshop and finite-bed criteria stay open until
their independent real acceptance evidence exists.

## Supply handoff to workshop construction

The opt-in `dfmcp.workshop-tree-material-mcp-development/1` workshop profile
can import a resolved, independently acknowledged original Tree designation and
read fresh ground-WOOD supply through Tree/1.21. Close the Tree session first so
the importer can hold its existing private journal and ACK exclusively. It
opens both files in Offline mode and never appends a Tree sample, changes the
original deadline, designates another tree or grants Tree writer permission.

The workshop exposes bounded witness-bound material handles and independently
requalifies the selected log, footprint and workers through Workshop/1.20.
Current supply readiness does not prove causal tree provenance or timely
completion of the original harvest goal. After the workshop Intent retains the
selected capture, its recovery requires only the original workshop custody and
never rediscovers or replaces material. See
[WORKSHOP_CONSTRUCTION_MCP.md](WORKSHOP_CONSTRUCTION_MCP.md#discover-material-from-an-acknowledged-tree-original)
for operator configuration, authority limits and the closed planning request.
