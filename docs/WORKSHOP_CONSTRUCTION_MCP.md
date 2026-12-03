# Original Carpenter workshop development slice

Original work item: `dfmcp-reality-wiring-proof-4bf.14`. This distinctly versioned
workshop/1.20 profile is unadmitted development source. It does not inherit R28,
R29, furniture/1.19, native R1, live-game or production qualification.

`dfmcp-workshop-v1-20-dev-server` registers the existing eleven modern MCP tools.
Operations use dotted semantic tags; directly callable MCP tool names use
underscores, for example `fortress_open_session` and `fortress_commit`.
No tool accepts a path, endpoint, native address, arbitrary command or Lua.

The operator pins a fixed 3x3 Carpenter workshop center or a bounded domain of
possible centers. The original and bounded site-search profiles pin a candidate
log; the opt-in Tree material profiles below discover new log candidates from
acknowledged Tree/1.21 custody at a fixed center or within a bounded center domain.
`open_session(mode="control")` and `observe` expose the actual workshop/1.20
source, all nine floor witnesses, exact material, bounded complete worker census,
eligibility blockers and a witness-bound material handle. This is bounded
candidate inspection, not unrestricted inventory discovery. The material must
be outside the footprint. Enabled CARPENTER labor, labor validity, job
availability, visibility, adulthood, sanity and walk-group connectivity are
independent observed worker requirements. They do not promise assignment or
scheduling. A walk-group match is not a full route proof.

Native facts have their own references. No canonical world adapter or join to
operations/1.3/1.4 exists for this profile; Agent Turns keep a null canonical
anchor and explicitly unestablished world continuity. Verified local custody
does not turn historical native facts into current fortress observations.

## Operator configuration

### Find a Carpenter workshop site and a ground log

On a paused fortress, the operator can search a region for the first usable
combination of a 3×3 workshop footprint, an existing log, and an eligible
carpenter. The discovery client reads the same Workshop/1.20 capture used by the
construction profile. With `--discover-logs` it also reads the complete paged
operations/1.4 inventory, so the operator can start without knowing an item ID.

Run the discovery client in its own environment with the Workshop development
opt-in, the operator's `DFMCP_WORKSHOP_TOKEN`, and (for automatic log discovery)
`DFMCP_OPERATIONS_PAGED_TOKEN`. Both plugins must be available at the same
numeric loopback endpoint. `DFMCP_WORKSHOP_ENDPOINT` defaults to
`127.0.0.1:5000`. Provide the scope and protected areas configured for the
intended workshop project. For example, these coordinates search eight by eight
possible **centers**, each with a nine-tile footprint:

```sh
python3 scripts/locate_workshop_site.py --discover-logs \
  --x 12 --y 12 --z 2 --width 8 --height 8 --max-pairs 64 \
  --scope 0 0 0 63 63 3 --world-folder region1 --site-id 1
```

Use `--levels` for additional z-levels and repeat `--protected` for excluded
cuboids. If candidate logs are already known, pass one or more `--item-id`
arguments in place of `--discover-logs`. That mode needs only the Workshop
credential. Coordinates, source names and IDs in these examples are illustrative.

The inventory supplies possible IDs. Each native workshop read checks whether
the selected item is an available plant-WOOD log on visible dry ground,
whether every footprint tile is clear, and whether a currently eligible
carpenter has walk-group connectivity to the center. When using the host scope,
the worker must also lie inside it. The chosen pair is read a second time and
must reproduce the exact capture witness. In inventory mode the clients check
the named fortress, software, paused tick, and selected item's type, position,
and material across both observations. Each plugin has its own generation.

On `site_found`, copy `config_fields` into the host configuration below. It
contains the selected center and item ID plus the observed source pins.
`selection` includes the verified witness, the log's position and the eligible
workers. The Workshop MCP session acquires a fresh observation and reviews the
actual construction goal before any build. Discovery neither reserves the log
nor assigns a worker.

On `pair_budget_exhausted`, repeat the request with `--start-index` set to
`next_index` and `--expect-anchor` set to the returned `anchor_sha256`.
Every nonzero start requires that canonical lowercase SHA-256 before either
native source is contacted. The reusable locator API enforces the same rule
before its first read. The anchor binds the endpoint, Workshop source frontier,
geometry, scope, protected regions, ordered candidate IDs and, when present,
the exact Operations inventory capture and its independent generation. A
changed inventory, even at the same paused tick, cannot silently reinterpret a
pair index. If the anchor no longer matches, make a new search explicitly;
the client never resets or substitutes the continuation.

The default limit is 64 center/log pairs per invocation, up to 256, with one
additional read for a successful pair. Rejection counts show which footprint,
material, worker or scope checks failed during that page.
`unknown_eligibility_pairs` counts each pair once when its footprint or material
is not fully visible, or its worker census is incomplete. Separate counters
identify those domains. A missing material projection can also mean unavailable
ground or an unplaced item, so it does not prove item absence.
`page_eligibility_complete` applies only to the current page. A later successful
selection retains earlier unknown counts rather than erasing them.

`complete_negative` is true only when one invocation examines the entire
configured center/log domain from index zero, every pair's readiness evidence
is complete, and none qualifies. An incomplete scan or the final page of a
continuation never makes that claim. Previous-page uncertainty stays with the
caller; the anchor neither aggregates earlier readiness nor proves an atomic
snapshot or continuous stability. All negatives are limited to the inspected
pairs and host policy; they never prove fortress-wide absence of logs or sites.

An inventory with no candidate logs returns `no_candidate_logs_observed` after
the verified inventory release. It explicitly leaves Workshop readiness and a
Workshop negative unestablished because no Workshop capture was acquired.
Every successful response, including this empty-inventory result, must fit
completely in 64 KiB of escaped JSON including its newline. Output exhaustion
returns refusal after closing any open reader; it never emits a truncated
selection or configuration.

### Let the MCP owner choose a site inside a bounded domain

When a ground log is known but a usable center is not, the MCP owner can perform
the search directly. Use the same source, material and authority fields shown
below, replace the schema with `dfmcp.workshop-site-search-mcp-development/1`, and
add `center_extent`:

```json
{
  "schema": "dfmcp.workshop-site-search-mcp-development/1",
  "center": [12, 12, 2],
  "center_extent": [8, 8, 1],
  "item_id": 42
}
```

This fragment replaces those fields in the complete configuration; it is not a
standalone configuration. `center` is the inclusive origin and `center_extent`
gives positive x/y/z counts. Their product may not exceed **64 centers**. Every
complete 3×3 footprint in the domain must fit the pinned map and host scope.
Protected regions still exclude candidate footprints and the exact material.
An observed eligible carpenter must lie inside the host scope.

Opening a new control session searches centers in z/y/x order, choosing the
first eligible one for the pinned log. A later `fortress_observe` repeats this
bounded search only while no immutable Workshop original exists. Each search
uses one native connection and only `ReadWorkshop` after its handshake. All
captures must agree on the fortress, software, generation, dimensions, paused
tick, intervention sequence, allocator horizons, building/zone counts and
native retention summary. The selected complete capture is read again and must
match exactly. Source drift refuses the search and withdraws the offer.

The response includes `site_search`, with the exact domain and source frontier,
candidate/read counts, rejection counts and selected center/witness. A found
site becomes the ordinary `observation`; the existing `carpenters` Plan request
selects its exact witness and material handle. Normal native preparation then
revalidates that exact capture, and construction still requires the independent
review and Commit. Search itself prepares no native operation, writes no game
state, reserves no log and assigns no worker.

If every configured center is rejected, `observation` remains null. A
`complete_negative` additionally requires fully observed footprints and material
and a complete worker census for every examined pair. Unknown readiness remains
explicit even when every center was visited. This result describes only the
bounded domain and pinned log at the observed frontier. The Agent Turn recommends inspecting the
recorded blockers. A new observation is useful after relevant game state has
changed; repeated calls do not enlarge the domain or discover another material.

The whole search prepays one logical allowance of `(center_count + 2) MiB` for
connection, candidate reads and winner confirmation. Its wall deadline and
remaining allowance only shrink. The normal 128 MiB request default covers the
maximum search and original custody initialization; a smaller explicit budget
can refuse before native contact. Existing output, native capture and worker
bounds remain in force.

Recovery never runs site discovery. The original selection comes from the
retained immutable plan and must still match the pinned log and lie inside the
operator's domain. A center outside that domain cannot be imported, and the
original native key cannot be replaced. Fixed-center schemas reject
`center_extent`, including null. This pinned-log search schema rejects Tree
donor configuration; the separately closed Tree-plus-search schema below
combines acknowledged material discovery with a bounded center domain.

### Open the Workshop profile

To require an observed material route as part of MCP site selection, use the
[Workshop approach schemas and workflow](WORKSHOP_APPROACH_MCP.md). They support
a pinned log or joint Tree material/site discovery in standalone and parent
sessions, with fresh Map/native checks before planning and exact-policy recovery.

The explicit process environment is:

```text
DFMCP_ALLOW_UNADMITTED_WORKSHOP_V1_20=1
DFMCP_WORKSHOP_MCP_CONFIG=<closed JSON below>
DFMCP_WORKSHOP_TOKEN=<operator-held 32..256-byte native credential>
DFMCP_WORKSHOP_ALLOW_BUILD=1
```

Production launch/ticket/protocol state and other DFMCP profiles are refused.
The public wrapper rejects `DFMCP_ADMITTED_BRIDGE_PROTOCOL` with any present
value before entering stdio. It never consumes tickets or supplies production
admission provenance. The workshop session namespace is distinct and process
scoped. Build permission is checked again before native preparation/commit.
Authenticated recovery, retirement and progress do not require build permission.

The config is environment JSON, not a file read by the server:

```json
{
  "schema": "dfmcp.workshop-mcp-development/1",
  "directory": "/private/workshop",
  "endpoint": "127.0.0.1:5000",
  "initialize": true,
  "acknowledged": null,
  "world_folder": "<exact operator-accepted folder>",
  "site_id": 0,
  "df_version": "<exact observed version>",
  "dfhack_version": "<exact observed version>",
  "generation": 1,
  "map_dimensions": [64, 64, 4],
  "item_id": 42,
  "center": [15, 15, 2],
  "scope": [0, 0, 0, 63, 63, 3],
  "protected": [],
  "authority_expires_tick": 20000,
  "lease_ticks": 1200,
  "checkpoint": "required"
}
```

Replace every source, clock and material value with independently accepted
operator facts; these example numbers are not live evidence. Scope and protected
regions use inclusive `[x1,y1,z1,x2,y2,z2]` bounds. The exact log and footprint
must fit the host scope and avoid protected regions. At least one observed
eligible carpenter must lie in scope. An exclusive process-local lease covers
the affected scope; its original lifetime is not renewed by repeated calls.

The existing private-file primitive requires a canonical absolute directory
owned by the effective user, mode `0700`, and regular single-link `0600` files
with descriptor/identity checks and exclusive locks. The server creates neither
the directory nor an alternative path. `initialize=true` requires genuinely new
`workshop.ack` and `workshop.journal` custody. Existing, empty, torn or missing
recovery files are never silently reinitialized.

`checkpoint="required"` refuses preparation because this slice has no checkpoint
provider. The already authorized disposable-fortress experiment may instead set
`"disposable-fortress-no-checkpoint"` before opening. MCP arguments cannot grant
or change this exception. No order activation, manager state or validated flag
is forced by this profile.

## Discover material from an acknowledged Tree original

The opt-in material profile removes the need to know a log ID before harvesting.
It imports one real Tree/1.21 original and its independently acknowledged
history, reads current ground-WOOD supply for that original, and offers at most
64 opaque material handles. It then independently qualifies the selected log
with Workshop/1.20. Both native wire generations, the eleven public MCP tools
and the one-attempt workshop journal remain unchanged.

Finish or reconcile the Tree operation and close its session before importing
its custody. The importer holds the original `tree-harvest.journal` and
`tree-harvest.ack` exclusively in Offline mode. It rechecks both exact files
around native discovery and qualification reads without appending, sampling or
advancing Tree custody. The donor must have an independently acknowledged
original designation receipt, resolved history, no pending sample and intact
original source continuity. An arbitrary progress capsule, caller-provided
native item ID, unacknowledged journal or replacement Tree plan cannot serve as
a donor.

Keep the workshop environment above and add:

```text
DFMCP_ALLOW_UNADMITTED_WORKSHOP_TREE_MATERIAL=1
DFMCP_TREE_HARVEST_TOKEN=<operator-held read-only discovery credential>
```

Use `schema="dfmcp.workshop-tree-material-mcp-development/1"`,
omit `item_id`, and add the following field to the common workshop
configuration:

```json
{
  "tree_material_source": {
    "directory": "/private/tree",
    "endpoint": "127.0.0.1:5001",
    "generation": 7,
    "root": [15, 15, 2],
    "scope": [0, 0, 0, 63, 63, 3],
    "read_scope": [0, 0, 0, 63, 63, 3],
    "acknowledged": {
      "journal_id": "<externally preserved Tree journal digest>",
      "head": "<externally preserved Tree head digest>",
      "frames": 4
    }
  }
}
```

These values are examples, not observed source identities. The Tree directory
must be distinct from workshop custody and satisfy the same private-file rules.
Its root, scope, endpoint and generation must match the retained Tree binding.
The common fortress folder, site, map dimensions, DF version and DFHack version
must agree across the imported history and both independently authenticated
native sources. Tree and Workshop generation numbers are independently pinned;
their numeric values need not match. `read_scope` must explicitly cover the
complete loaded map because the Tree supply RPC inspects that domain. The
workshop's mutation scope and protected regions still constrain the selected
log, footprint and eligible worker.

The additional opt-in permits only the Tree read credential. It does not permit
Tree designation configuration, mutation opt-ins, other development profiles or
production launch state. The original workshop schema continues to require its
fixed item and rejects the donor configuration. The new profile defaults to
256 MiB of bounded request work to cover repeated donor custody verification;
the original profile retains its 128 MiB default. This is a work allowance,
not a native payload or output limit.

1. Open a control session or call `fortress_observe`. The result contains
   `tree_material.witness`, the exact original Tree key/digest and ACK,
   current source facts, original/current item horizons and sorted bounded
   offers. Each offer contains a `material_handle`, observed log ID,
   position and material. IDs are evidence for review; they are not selection
   arguments. The `host_selection_allowed` flag checks only operator scope,
   protected regions and the fixed footprint. The initial capture prefers the
   first such candidate. If that captured log is ineligible, a recommendation
   may select another allowed handle for fresh independent qualification; the
   flag and recommendation do not assert native eligibility.
2. Follow the returned recommendation or call `fortress_plan` with this
   closed JSON request:

```json
{
  "kind": "carpenters_from_tree_supply",
  "expected_observation": "<tree_material.witness>",
  "material": "<one tree_material.offers[].material_handle>"
}
```

3. Planning resolves the exact retained handle, rereads Tree supply, and refuses
   loss or changes in the selected log's identity, position or material. A
   fresh Workshop/1.20 capture must agree on fortress, dimensions and paused
   game tick, and independently prove material, footprint and worker
   eligibility. Source regressions, expired authority or changed donor custody
   withdraw the selection before preparation.
4. Review and commit the resulting original workshop plan through the same
   existing `review_seal` flow below. Its durable Intent embeds the exact
   selected Workshop capture. After preparation the workshop owner releases
   the donor; it cannot replace the selected log or renew the Tree goal.

The discovery is a fresh material-readiness observation. It does not attribute
logs causally to the Tree operation, prove the original harvest goal within its
deadline, reserve a log, establish a canonical world anchor, or claim an atomic
cross-plugin snapshot. Those distinctions are explicit in the response.
Ordinary workshop fresh revalidation still guards the eventual writer.

Recover and offline modes derive selection exclusively from the original
workshop Intent. They do not open Tree files, read the Tree credential, contact
the Tree endpoint or rerun material discovery. Preserve the original workshop
journal, ACK and external pin, keep the chosen material policy in operator
configuration, and set `initialize=false` as described below. Loss of a commit
reply remains attached to the same original key and log.

### Search sites for a harvested log

To start without either a log ID or a known usable footprint, retain the exact
Tree donor configuration above and use
`schema="dfmcp.workshop-tree-material-site-search-mcp-development/1"`.
Keep `item_id` omitted and add a positive `center_extent` to the configured
center origin. For example, this fragment searches 64 possible centers for a
freshly observed donor log:

```json
{
  "schema": "dfmcp.workshop-tree-material-site-search-mcp-development/1",
  "center": [8, 8, 2],
  "center_extent": [8, 8, 1]
}
```

This fragment belongs in the complete Tree material configuration, including
its exact source pins, private donor custody, host scope, protected regions and
independent opt-ins. Every complete footprint must fit the map and host scope.
The fixed-center Tree schema retains its original behavior and rejects
`center_extent`. The new material handles bind the complete domain as well as
the original Tree acknowledgement, current supply witness and session; a
fixed-center or differently scoped handle cannot select a site here.

Opening and Observe first refresh the original Tree's bounded material offers,
then search the configured centers for the first host-allowed offered log.
`host_selection_allowed` means the log fits the operator's spatial policy at
at least one configured center. A log lying on the origin footprint can still
be offered when a later allowed center leaves it outside the footprint. The
flag does not assert native construction eligibility.

Each candidate capture, including a rejected site and the winner's independent
confirmation, must identify the exact donor log at the same paused fortress,
map and game tick as the fresh Tree supply read. Position, material, material
index and visible ground-WOOD predicates must agree. Missing or changed
material refuses the whole search. Site-dependent connectivity, worker and
footprint blockers can reject individual centers. Workshop's own source,
generation, sequence and allocator checks still bind the entire scan; Tree and
Workshop generation numbers remain independent.

Use the unchanged `carpenters_from_tree_supply` Plan request with a published
Tree witness and material handle. Planning refreshes that selected log, repeats
the bounded site search for it, confirms the winning full capture, and prepares
the ordinary immutable Workshop original at the actual selected center. Review
that original before the separate Commit. The domain origin is never a
substitute for the confirmed selection.

The search examines at most 64 centers for **one selected log**. It does not
multiply the center domain by the entire offer list. `site_search` records the
selected material handle and donor witness and sets
`all_tree_materials_examined=false`. If every center is rejected, the response
keeps the complete material offers and reports a bounded negative for that log
only. Plan returns that read result without an original or preparation. The
caller may inspect blockers, choose another already observed material handle,
or refresh observations after the relevant state changes. Other logs have not
been proved unusable.

The default remains 256 MiB of logical work for Tree plus site search. Enabling
the independent Workshop clock with this combination uses a 384 MiB default to
cover maximum-domain scanning and all three custody owners. Explicit request
ceilings remain authoritative. Each per-candidate material join uses 16 KiB
within the search's existing prepaid read allowance, so no extra per-center
projection reserve is needed. Native payload and complete-output limits remain
unchanged.

After preparation, the retained original owns the exact log and center.
Recover and Offline reopen that original selection within its configured
domain; they do not reopen the Tree donor or rediscover a material or site.
The native key, capture, plan digest and reviewed construction identity remain
the same after restart.

### Search the complete bounded log and site domain

Automatic discovery can try every fresh Tree material offer across the configured
centers. Use `schema="dfmcp.workshop-tree-material-pair-search-mcp-development/1"`
with the same exact donor, source, scope and authority configuration above. Keep
`item_id` omitted. For example:

```json
{
  "schema": "dfmcp.workshop-tree-material-pair-search-mcp-development/1",
  "center": [8, 8, 2],
  "center_extent": [2, 1, 1]
}
```

This fragment selects two centers. With three observed logs it defines six
pairs. The complete domain may contain at most **64 centers, 64 materials and
128 pairs**. Opening and Observe refresh the entire acknowledged Tree supply,
then examine pairs in z/y/x order with ascending material IDs at each center.
A log rejected at the first center does not prevent a later log from qualifying
there. The first eligible pair is independently read again and must reproduce
its complete Workshop capture before it becomes the ordinary observation.

The complete product is checked and prepaid before Workshop contact; an oversized
product or insufficient budget refuses instead of silently examining a prefix.
Narrow `center_extent` if the offer inventory makes the product too large. This
profile has a 512 MiB default logical work allowance, including donor and optional
clock custody; the scan itself reserves `(pair_count + 2) MiB`. The existing
wall deadline, entity limit, native payload bounds and complete-output bound
still apply. Each decoded tick refreshes the remaining wall budget and Observe
authority before material qualification or publication.

Every pair joins its exact material to the same fresh Tree observation. All
Workshop captures share one paused source frontier, and any source, item or
confirmation drift aborts without selecting a replacement. Search produces no
original, native preparation or game mutation by itself.

The `site_search` report uses `dfmcp.workshop-material-site-search/1` and includes
`ordered_item_ids`, `total_materials`, `total_pairs`, `pairs_checked`,
`complete_pair_coverage`, `selected_item_id`, the selected center and witness,
and separate footprint, material and worker-census uncertainty counts.
`complete_negative` requires full pair coverage, no winner and zero unknown
readiness. `all_tree_materials_examined` requires both full pair coverage and
exact equality with the entire fresh Tree offer inventory. An early winner
therefore does not imply all remaining logs were examined. These claims cover
only the configured centers, captured offers and host policy; they do not prove
fortress-wide absence or future usability.

Follow the returned `carpenters_from_tree_supply` recommendation to plan the
confirmed material. An explicit material handle always searches only that chosen
log, even with the joint-search schema. Plan refreshes and qualifies its identity
before the usual preparation, review and Commit. It does not replace a selected
log if another candidate becomes more convenient. Recovery still obtains the
exact log and center from the immutable Workshop original and performs no
material or site discovery.

### Receive a parent-selected Tree original

The [native resource project](NATIVE_RESOURCE_PROJECT_MCP.md#optional-tree-stage)
can supply the original Tree donor in the same session. Its deferred Workshop
schemas are `dfmcp.workshop-project-tree-material-mcp-development/1` for a fixed
center and `dfmcp.workshop-project-tree-material-site-search-mcp-development/1`
for a bounded center domain with one selected log. The joint template
`dfmcp.workshop-project-tree-material-pair-search-mcp-development/1` searches
the complete bounded center/material product described above. All three omit
`item_id` and `tree_material_source`
until the parent transfers its actual original. Standalone Workshop launch
cannot activate an unresolved template.

The parent Tree policy may pin one root or search a closed domain of at most
32 roots. A search retains its original origin and extent as host policy and
the actual `selected_root` in the parent's acknowledged Tree checkpoint. Before
activating any Workshop template, the donor must match that selected root,
the complete Tree journal/head/frame ACK, original key, plan digest, absolute
deadline and resolved dispatch history. Another root inside the same domain
cannot replace the acknowledged selection. The parent acknowledges the fresh
Tree export checkpoint before handing it off and releasing the writer.

The ordinary importer still opens the exact Tree files Offline and independently
qualifies fresh wood. A bounded Workshop template then searches its own fixed
center domain using the existing material/source joins. Its explicit schema
selects either one offered log or the full bounded center/material product.
Tree selection does not enlarge either child's scopes, protected regions or
authority and does not select a Workshop center. Recovery preserves the exact
Tree selection; after Workshop preparation, its immutable Intent owns the
selected log and center. Neither recovery path discovers a replacement donor,
material or site.

## Original plan and one attempt

1. Call `fortress_open_session` with `mode="control"`. Review the complete source
   and returned acknowledgement. Default wall work is 60 seconds, the existing
   maximum; it cannot extend that original connection or native TTL afterward.
2. Call `fortress_plan` with the session ID and a closed JSON `request` containing
   `kind="carpenters"`, the exact `expected_observation` and observed `material`
   handle. Preparation is side-effect free with respect to game construction.
3. Review the entire original plan, source, material/worker/footprint evidence and
   `review_seal`. Preserve the returned acknowledgement outside both private
   custody files. The native plan and receipt use separate 1.20 domains.
4. Call `fortress_commit(session_id, review_seal, confirmed=true)`. It uses the
   original prepared connection, repeats source and authority/lease checks, then
   synchronizes `DispatchStarted` in `workshop.journal` and an independent
   acknowledgement in `workshop.ack` before sending the one native writer.
   An expired connection or failed fresh read before that latch returns its
   typed cause with no dispatch record. Local permission remains consumed;
   later post-latch failures remain indeterminate.
5. Inspect the original insertion receipt. `Placed` certifies historical
   stage-zero building/job registration and selected Hauled item/reverse links,
   not completed construction. `building_occupied_at_anchor` is the capture's
   observed nonempty building occupancy; only the insertion oracle independently
   certifies the Planned mask.
6. Call `fortress_wait` for one bounded original-key reconciliation or a fresh
   `ReadWorkshopProgress` sample. The original subtype, geometry, material,
   maximum stage and source/generation/clock continuity must match, stage must
   equal maximum, and no ConstructBuilding job may remain. Completion does not
   require the original log to remain free or a worker to remain idle.

Repeated commit cannot write again. Query/cancel-cleared or different prepared
connections cannot commit. A failed entry check, invalid work budget, source
call or custody operation withdraws retained observation and preparation
permission. Restoring old configuration or a valid context cannot revive it.
Unknown outcomes remain tied to the original key. No new key or replan can make
them green. Cancellation retires unattempted preparation or queries dispatched
work; it never deconstructs a building or erases history.

## Crash recovery and freshness

Preserve both original files and the externally held
`{"journal_id":"...","head":"...","frames":...}` acknowledgement. For a new
process set `initialize=false` and `acknowledged` to that pin. `mode="recover"`
permits original-key query/retirement and sampling; `mode="offline"` only
inspects local historical custody without native calls or credential reads.
Offline inspection does not append an acknowledgement or mutate either file.
`cancel(scope="session")` releases local sockets and locks even after fencing,
without cancelling game effects or deleting custody.

The acknowledgement file is independently synchronized before dispatch. Thus
rolling the journal back to an older valid prefix is rejected even if the MCP
reply was lost and the native retained table has disappeared. A checked
descendant can resume evidence; reopen never restores dispatch permission.
Missing, corrupt or rolled-back acknowledgement custody fails closed. This is
local crash/rollback custody, not distributed consensus or protection against
rolling back both stores and all external acknowledgements together.

The journal preserves consumed clock/generation high-water and a sticky
original-continuity break through full replay. `G -> G+1 -> G`, same-generation
clock regression and new plans below consumed progress cannot prove completion
or obtain a new preparation. Optional `recovery_generation` pins an explicitly
accepted later native incarnation for recovery; it cannot establish continuity
of the original building after restart/restore. Unknown and observed absence
remain distinct.

Only a newly acquired progress sample is labelled fresh. Repeated wait after
immutable historical completion does not relabel its cached result fresh.
Failures withhold current completion. Full and bounded-overflow responses use
the same Agent Turn spine, retain compact original hazards and recovery
references, and never fabricate a canonical world anchor.

## Hand off an original workshop to production

The [staged Workshop and production profile](WORKSHOP_PRODUCTION_MCP.md) keeps
both owners in one process and imports this exact original through a guarded
stage transition. The standalone export below remains useful for separately
configured production sessions.

The adapter exposes `workshop_construction::production_origin` so an importing
production host can require the exact original Carpenter workshop to be complete
before its own effects. The [combined production host](COMBINED_PRODUCTION_MCP.md#require-an-exact-completed-original-workshop)
uses this embedding API for closed operator configuration, an immutable original
plan association and fresh checks at every order preparation and dispatch boundary.
It adds no MCP tool or native method and creates no canonical workshop fact.

A completed workshop owner can now export its exact production prerequisite
without manually reconstructing the original identity or source pins:

```json
{"session_id":"<opened workshop session>","mode":"production_handoff"}
```

Pass this to `fortress_query`. The result's `production_handoff` carries the
operator-derived prerequisite configuration, exact independently acknowledged
original key and plan, the placement receipt, historical completion evidence,
settled clock recovery and a deterministic handoff digest. It requires the
single original to be placed and historically complete, with no unresolved
effects, intact source continuity and no prepared, active or ambiguous clock
interval.

Export is a bounded local custody read. It neither samples the game nor writes
the journal, reads native credentials, creates an order or restores a review.
The consumed authority floor survives the handoff. Historical completion is
explicitly distinct from current readiness: the production importer must still
obtain its own fresh original-building qualification at planning and dispatch.
Omitting `mode` retains ordinary inspection; unknown modes are rejected.

Close the workshop session before importing its exclusive private custody. Open
both `workshop.journal` and `workshop.ack` in Offline mode with the independently
retained acknowledgement, then call `WorkshopJournal::production_origin` with
the exact original key and plan digest. The importer requires the resolved
original `Placed` receipt and rejects an unacknowledged journal, valid prefix
rollback, another protocol's acknowledgement or retained source discontinuity.
A historical completion sample is optional because it cannot establish current
readiness. The original receipt supplies the exact building and material IDs;
the importing request does not select an arbitrary native building.

`WorkshopBinding::from_source_pins` constructs independently accepted endpoint,
fortress, generation, dimensions and software pins without inventing a capture.
These pins do not issue source authority. The host still authenticates and
qualifies the actual native source under its current Query and Observe grants.

The non-cloneable `WorkshopProductionOrigin` retains stable descriptor bytes and
a digest covering the exact binding, acknowledged donor pin, original receipt
and retained floor seed. A host can bind these bytes to its immutable original
production plan. `verify` rechecks local historical custody without credentials,
native contact or donor writes. `refresh` independently checks that custody
around one fresh `ReadWorkshopProgress` for the original building. It requires
the original source incarnation, exact geometry/material/maximum stage, complete
construction with no remaining ConstructBuilding job, and the host's freshly
observed paused tick. It does not call the donor's `sample` method, which may
return already achieved historical completion.

Every decoded tick, generation and building allocator horizon is consumed before
later authority, custody or host-tick checks can fail. Complete retained history
is checked at import, so an older sample's higher allocator horizon cannot be
hidden by the latest sample. Source resets, original absence or identity
contradiction permanently fence fresh qualification. An incomplete current
workshop can be sampled again while preserving its original identity and floors.
The host must retain one origin owner throughout the session. Connection or
handshake uncertainty before `refresh` must call its one-way `fence`; withdrawal
requires no surviving capability grant and cannot be reversed by Query.
Immediately after a successful handshake, the host calls
`retain_source_manifest` before any fallible budget or deadline check. `refresh`
also consumes that already decoded manifest before its local preconditions.
This operation only raises the generation floor or fences a mismatched source;
it performs no I/O and cannot grant authority or fresh completion. A matching
later manifest cannot clear an earlier fence.

Recovery has two distinct inputs. The immutable donor descriptor binds the
original workshop. The separate `retain_recovery_floor` API consumes the
importing host's externally retained tick, native generation, next-building
counter and sticky fence. It rejects lower or invalid values and never clears
a fence. These caller-held recovery floors are rejection evidence, **not a
local durable acknowledgement of fresh progress reads**. The importer does not
append to the donor journal or ACK. A host must preserve those consumed floors
across handoff or recovery, rather than remint an owner from old donor history.
On a new owner, donor custody supplies only its immutable retained seed. It
cannot independently detect rollback of a later externally held fresh-read
floor that still satisfies that seed, including a floor in complete importing
host recovery. An immutable host plan association prevents replacing the donor
policy; it does not durably acknowledge subsequent read floors.

Each operation prepays its complete logical work and keeps one shrinking wall
deadline of at most 60 seconds:

| Operation | Required byte allowance |
| --- | ---: |
| Import complete original custody | 96 MiB |
| Verify exact local custody | 24 MiB |
| Refresh between both custody checks | 64 MiB |

Native connection setup has a separate host-owned reservation before contact.
The narrow `open_private_association_storage` helper lets that host create an
immutable association in at most 64 KiB of the existing private-file custody.
Creation requires Query and Plan; reopening uses Offline mode. It supplies no
association codec, automatic initialization, repair or publication guarantee.

Qualified completion applies to the exact fresh read. Every later effect
boundary must refresh it again. It does not prove manager readiness, available
production material, worker scheduling, cross-plugin atomicity, global restore
continuity, finished furniture or causal production by an order. The original
workshop history and deadlines are unchanged. Current production control and
original-goal proof still belong to their separately authorized owners.

## Separately reviewed game progress

The optional independently authorized [workshop clock](WORKSHOP_CLOCK.md) now
connects finite Run/1.13 intervals to this exact original Carpenter in the same
eleven-tool session. Its default tick allowance is zero. Each interval needs a
separate plan, exact review and confirmed commit, fresh durably acknowledged
original-workshop guards, and its own Run journal/recovery identity. A settled
`fortress_wait(scope="clock")` acquires fresh original-building progress before
reporting completion. Unknown source continuity never grants another interval.

The existing standalone `dfmcp-live-run-dev-server`, documented in
[BOUNDED_SIMULATION_MCP.md](BOUNDED_SIMULATION_MCP.md), remains available as an
independent clock consumer. Both paths retain the native limits of at most
1200 ticks and 60000 wall milliseconds per reviewed run. They do not establish
manager state, activate orders or produce furniture by themselves.

Before gameplay, the exact native artifacts and same-game endpoint/owned process
identity must be independently established. Protocol 1.13 does not name a
fortress or provide cross-plugin atomicity or a global controller fence. A run
receipt alone proves neither workshop completion nor construction causality.
After a separately reviewed interval, take fresh workshop/1.20 evidence of the
original building and retain unknown causality where not independently proved.
No game start, unpause, plugin installation or save/config mutation is authorized
by these source instructions.

The original `.14` also requires untouched real-game workshop proof and finite
furniture output. Manager/activation and finite-bed prerequisites remain explicit
gaps under that original item. Operator UI activity is not MCP capability.

## Evidence gates

`architecture/workshop_construction_v1_20.json` and
`scripts/check_workshop_construction.py` bind the exact registered source and
consumer boundaries. Both mandatory verification commands run the static gate,
required-input negatives and compiled native mutants; Cargo discovers the
workshop Rust and actual stdio integration tests in debug and release. The
material-handoff wrapper runs both actual development binaries against joined
Tree and Workshop protocol doubles, including forged/stale selection,
independent material/source drift, lost reply and credential-free offline
recovery scenarios. The machine contract records these cases separately from
the unchanged native component scenarios.
The native harness uses SDK/protobuf doubles. Its raw compiler/program streams,
exits and reports are component evidence; a passing run is not real SDK or R1.
Historical vectors remain unchanged; a separate continuous-absence vector
distinguishes actual absence from a reset ID horizon.

Real SDK diagnostics, both clean frozen-source qualification commands, final
native artifact review and untouched gameplay are separate evidence classes.
Only the independent verifier may close earned criteria. Source or focused
component execution alone does not close this item or grant admission.
