# Original furniture construction development runtime

This isolated runtime connects one original canonical `Build` plan to exact-item
native placement, separately reviewed finite game-time runs, durable recovery
and receipt-linked proof of construction. It
supports a single-tile **bed, chair or table**, one original goal and one private
custody bundle per process session. It retains the frozen eleven-tool MCP surface.

This is an **unadmitted development profile**. Component tests are not a native
DFHack build, a live fortress campaign, a qualified stdio executable or
compatibility admission. See [implementation status](../IMPLEMENTATION_STATUS.md)
for the exact evidence available.

## What the result means

These claims are separate throughout the response and recovery workflow:

| Claim | Evidence and meaning |
| --- | --- |
| Historical placement | The original native key returned a linked building/item/job receipt. Registration alone does not prove construction. |
| Current construction | A fresh, complete, paused operations capture is bracketed by queries for that same receipt. The original building and installed item must agree, construction must reach its final stage, and construction/removal jobs and item-job links must be absent. |
| Original goal achievement | All original postconditions and terminal predicates satisfy the original deadline, cadence and required stable samples under independently issued evidence policy. |
| Historical first achievement | The original goal was satisfied at a retained qualified anchor. A later contradiction or restart does not make that anchor current. |

Unknown completion is reported as unknown. A failed publication, ambiguous native
effect or fenced source cannot become a new current proof. The goal's canonical
building identity is derived from the original action key; no replacement goal,
building identity or renewed deadline is substituted.

## Operator configuration

After supplying the operator environment below, start the runtime through the
standard executable:

```bash
cargo run --locked -p dwarf-fortress-mcp --bin dwarf-fortress-mcp -- serve-gameplay-dev furniture
```

The primary CLI checks the existing exact opt-in and closed environment before
starting stdio. It selects the same original-goal runtime and preserves its
separate placement/clock authority. Profile selection does not create source
acceptance, custody or a control grant. Unknown profiles and extra startup
arguments refuse before stdio.

The dedicated source entry point remains available:

```bash
cargo run --locked -p dfmcp-mcp --bin dfmcp-live-semantic-furniture-dev-server
```

Both commands need the repository's exact pinned dependencies. They identify
entry points, not a claim that the complete FastMCP executable or its transport
has been qualified. The semantic operations below use `fortress.*` notation;
this profile retains its registered underscore wire names such as
`fortress_open_session`. Send the exact names returned by tool discovery.

The process accepts only these `DFMCP_*` environment names:

| Variable | Value |
| --- | --- |
| `DFMCP_ALLOW_UNADMITTED_SEMANTIC_FURNITURE` | Exactly `1`. |
| `DFMCP_SEMANTIC_FURNITURE_CONFIG` | The bounded JSON object below, as the environment value itself, not a filename. |
| `DFMCP_SEMANTIC_FURNITURE_ALLOW_PLACE` | Exactly `1` when the operator enables initial placement. Omit for recovery-only operation. |
| `DFMCP_SEMANTIC_FURNITURE_SPATIAL_TOKEN` | Credential for the independently pinned spatial/1.8 source. |
| `DFMCP_SEMANTIC_FURNITURE_BUILD_TOKEN` | Credential for the furniture/1.19 source. |
| `DFMCP_SEMANTIC_FURNITURE_OPERATIONS_TOKEN` | Credential for the operations/1.4 construction source. |
| `DFMCP_SEMANTIC_FURNITURE_ALLOW_CLOCK` | Exactly `1` to enable independent clock control for a configured clock owner. |
| `DFMCP_SEMANTIC_FURNITURE_CLOCK_TOKEN` | Credential for the separately pinned run/1.13 source when online clock operations are used. |

Tokens must contain 32–256 UTF-8 bytes and no NUL. Supply them through the
operator's secret handling, not tool arguments. Offline reopening does not need
native credentials. Production admission environment and other `DFMCP_*` names
are rejected. Configuration and credential continuity are checked again at
bounded native I/O boundaries.

The following values are **illustrative**, not discovered source identities.
Replace the world, software versions, generation counters, map dimensions and
scope with independently obtained values for the exact running sources:

```json
{
  "schema": "dfmcp.semantic-furniture-development/1",
  "directory": "/absolute/private/furniture-goal",
  "endpoint": "127.0.0.1:5000",
  "initialize": true,
  "sources": {
    "kind": "operator-development-source-acceptance/1",
    "world_folder": "region1",
    "site_id": 1,
    "df_version": "OPERATOR_OBSERVED_DF_VERSION",
    "dfhack_version": "OPERATOR_OBSERVED_DFHACK_VERSION",
    "spatial_generation": 7,
    "furniture_generation": 3,
    "operations_generation": 11,
    "map_dimensions": [96, 96, 32]
  },
  "scope": [8, 8, 5, 23, 23, 5],
  "protected": [[18, 18, 5, 20, 20, 5]],
  "checkpoint": "disposable-fortress-no-checkpoint"
}
```

To configure optional bounded clock control when creating the custody bundle,
add `"clock": {"generation": 40}` at the top level, replacing `40` with the exact
independently observed run/1.13 source incarnation. The clock uses the same
accepted endpoint and software versions; it has its own generation, credential
and authority. Its protocol identifies a source incarnation rather than a named
fortress. Matching ticks are a consistency check, not fortress-lineage proof.

The generation counters belong to independent source namespaces. Their
values need not match. The endpoint must be canonical numeric IPv4 loopback with
a nonzero port. The scope and every protected cuboid must be ordered and inside
the pinned map; at most 32 protected cuboids are accepted. The target's full
3-by-3 placement halo and the original ground item must fit the operator's
retained scope and construction lease without intersecting protected areas.

The custody directory must already be a real, owner-private, exact-mode `0700`
directory. The runtime owns these fixed, regular, single-link, exact-mode
`0600` files; symbolic links are rejected:

- `furniture.journal`: native effect identity and single-attempt coordination.
- `semantic.associations`: immutable original/native association.
- `original.plan`: complete original plan and archive identity.
- `goal.history`: bounded original construction samples and proof history.
- `clock.journal`: optional bounded-run identity, review and single-attempt clock
  coordination when clock control was configured for this bundle.

Fresh initialization requires control mode, explicit placement enablement, the
disposable-fortress checkpoint exception and a paused fortress. It performs a read-only native bootstrap before creating the
journal. Creation and reopening are separate operations; existing custody is
never silently reinitialized.

The default checkpoint setting is `required`. This profile has no checkpoint
provider, so it refuses fresh journal initialization and new planning under that
setting. The explicit
`disposable-fortress-no-checkpoint` option is a trusted operator decision for a
disposable development fortress, made before the original plan is sealed. MCP
input cannot supply that exception or remove a sealed checkpoint requirement.

## Complete tool workflow

1. **Open.** Call `fortress.open_session` with `mode="control"` for a fresh
   operator-enabled goal. The default mode is `offline`. Preserve the returned
   session ID and journal identity.
2. **Observe.** Call `fortress.observe` with that session ID while the fortress is
   paused. This publishes one complete canonical spatial observation and its seal.
3. **Choose furniture and a site.** Use `fortress.query` with
   `{"mode":"furniture_candidates","expected_observation":"<exact seal>","kind":"bed","offset":0,"limit":16,"max_pairs":256}`
   to find conservative item/target choices in the retained observation. Each
   choice includes a `plan_selection` to which you add the intended deadline.
   To compare the complete bounded domain by observed delivery distance, use
   `selection="shortest_delivery"` with explicit route limits and
   `rank_offset` instead of `offset`, as described below.
   For raw inventory, the existing
   `{"mode":"items","expected_observation":"<exact seal>","offset":0,"limit":32}`
   query still pages canonical decimal item identities. A caller cannot submit
   an arbitrary native item ID.
4. **Plan.** Pass the closed JSON request below to `fortress.plan`. Save the
   returned complete recovery object and inspect the paired original/native
   review. Planning prepares the native action but does not place it.
5. **Commit.** Call `fortress.commit` with the exact returned `paired_seal` and
   `confirmed=true`. Current operator authority, original custody and fresh
   spatial evidence are rechecked at the dispatch boundary. A placement receipt
   is historical registration evidence.
6. **Wait explicitly.** Call `fortress.wait` to reconcile an unsettled placement
   or initialize/replay construction history. Those are separate bounded calls;
   a later wait acquires one fresh construction sample.
7. **Continue construction.** If optional clock control is configured, follow the
   separately reviewed finite-run workflow below. Otherwise advance game time
   externally, pause again and call `fortress.wait` at or after the original
   cadence. Inspect current and historical results with `fortress.query` or
   `fortress.explain`.

The plan request below is illustrative. Replace the seal and item with the exact
returned values; this deadline example assumes an observed tick of 500000:

```json
{
  "expected_observation": "<exact observation seal>",
  "kind": "bed",
  "item": "12345",
  "target": [12, 12, 5],
  "deadline_tick": 501200,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

The accepted kinds are exactly `bed`, `chair` and `table`. The deadline is an
absolute future game tick, at most one game year from the original anchor.
Cadence defaults to 10 ticks and stability to one sample; stability accepts
1–64 samples. The requested cadence and sample count must fit the deadline.
Unknown fields, selectors, native identities, paths, credentials, source pins
and policy are not accepted as plan input.

The canonical plan retains its default material selector and original
construction predicates. Exact item choice is additionally sealed into the
request identity and paired native review. Both must still agree when committing.

### Finding usable furniture choices

The closed `furniture_candidates` query accepts `expected_observation`, `kind`,
`offset`, `limit` and `max_pairs`. `kind` is exactly `bed`, `chair` or `table`;
`limit` is 1–32 and `max_pairs` is 1–4096. Optional `item` restricts the search to
one canonical decimal identity from this observation. Optional `target` restricts
the search to one `[x,y,z]` tile with a complete retained same-level 3-by-3 halo.
For example, to find an observed chair for an intended dining position:

```json
{
  "mode": "furniture_candidates",
  "expected_observation": "<exact observation seal>",
  "kind": "chair",
  "target": [12, 12, 5],
  "offset": 0,
  "limit": 16,
  "max_pairs": 256
}
```

The query filters the complete retained item roster for the requested furniture
kind, singleton ground items, known material, observed clear dry floor and the
operator's scope. It excludes observed containment, building holders, item-job
attachments, conflicting flags and protected item positions. It then examines
item/target pairs in deterministic target z/y/x and item-ID order. Targets need
visible dry context, clear undesignated floor, a clear side-adjacent floor tile
and an authorized halo that avoids protected regions. Known heat, magma, liquid,
occupancy and jobs block suggestions.

Every response identifies the exact observation seal, source digest and anchor,
the complete bounded pair-domain size, examined pairs and separate first-reason
counts for excluded items and rejected pairs. `next_query` contains all original
filters and the next offset. Submit that complete query unchanged to continue,
including after an empty page. `complete` means the end of this pair domain;
`entire_pair_domain_examined` additionally requires starting at offset zero.
When no observed item survives filtering, the pair domain is empty and no target
pairs are examined. These results do not establish that furniture or valid sites
are absent elsewhere in the fortress.

Each candidate's `plan_selection` contains `expected_observation`, `kind`, the
canonical `item` and `target`. Add a future absolute `deadline_tick` and optional
cadence/stability values, then submit it to the ordinary `fortress.plan`. Discovery
does not choose a deadline, prepare a native action, reserve an item, create
original custody or perform native I/O. Current source authority and operation
budgets are rechecked throughout the bounded search and before publication;
refreshing or fencing the observation invalidates old pages. Discovery is
unavailable after an original goal has been retained.

### Requiring an observed item-to-target route

Add an explicit `route` object to the candidate query to exclude pairs without
a complete route in the captured map model:

```json
{
  "mode": "furniture_candidates",
  "expected_observation": "<exact observation seal>",
  "kind": "bed",
  "target": [12, 12, 5],
  "route": {"max_steps": 256, "max_work": 1000000},
  "offset": 0,
  "limit": 16,
  "max_pairs": 256
}
```

`max_steps` accepts 0–16383; zero permits only an item already at the target.
`max_work` accepts 1–1000000 and pays for the complete page's route projection,
floods, pair checks and path witnesses. Insufficient work refuses the whole page
without publishing a partial candidate set. Omitting `route`, or supplying
`null`, retains ordinary local-placement discovery. The complete `next_query`
preserves both route limits alongside the original observation and filters.

The projection uses visible, dry, undesignated floor and complementary stairs
from that same observation. It excludes observed heat, occupancy and jobs, tiles
outside the operator scope, and protected tiles. Each target uses a bounded
breadth-first search rooted at the target, with stable flattened-tile neighbor
ordering. The returned item-to-target path is the reverse of that selected
target-rooted path. Without an explicit selection policy, candidate ordering
remains target z/y/x then item ID. The opt-in shortest-delivery query described
below compares delivery distances across the complete bounded pair domain.

Each candidate adds `route.steps` and `route.path_witness`. The witness covers
the complete path, exact item and target, complete Operations source, map and
filtering policy. `route_model` reports the source and policy digests, complete
input tile accounting, route work, limits and tie policy. It returns a path
digest instead of a potentially oversized list of coordinates. Hidden and
unallocated cells remain explicit coverage limits. A rejected pair means this
bounded model did not establish an eligible route; it does not prove that the
game cannot reach the target outside the captured window. The route is advice
at the retained anchor and does not reserve tiles or become a new placement
precondition.

Candidates remain explicitly `requires_fresh_native_capture`. Spatial evidence
does not establish all native item wear, flags and references, construction
support, native hauling routes, worker availability or current conditions after the
capture. The existing native preparation and separate paired review still check
the exact selected item and target before placement.

### Comparing every observed furniture delivery

Add `selection="shortest_delivery"` to the existing query to find the shortest
eligible delivery in the complete bounded pair domain. This mode uses
`rank_offset`, defaulting to zero, and requires a non-null `route` object.
Omit the ordinary pair `offset`:

```json
{
  "mode": "furniture_candidates",
  "selection": "shortest_delivery",
  "expected_observation": "<exact observation seal>",
  "kind": "bed",
  "route": {"max_steps": 256, "max_work": 1000000},
  "rank_offset": 0,
  "limit": 16,
  "max_pairs": 4096
}
```

Optional `item` and `target` retain their ordinary filtering semantics.
`limit` remains 1–32, `max_pairs` remains 1–4096, and `rank_offset` accepts
0–4096 within the actual eligible result domain. Explicit null selection, rank
offset or continuation pin is rejected. The legacy candidate query still
requires `offset` and accepts a null route; the inventory query is unchanged.

The complete filtered item/target pair domain must fit `max_pairs` before
route ranking begins. Every pair is evaluated before any result is published,
including when the first pair has a zero-step route. The one `route.max_work`
allowance pays for the entire route comparison and selected path witnesses; it
is not reset per target or pair. Insufficient work, cancellation, changed
authority or a late source/policy failure withdraws the complete result.
Use an explicit item or target filter when the retained pair domain is too large.

Successful responses use `schema="dfmcp.furniture-candidates/2"`. Eligible
pairs are ordered by `(route_steps, target_z, target_y, target_x, native_item_id)`,
with deterministic path ties under the existing target-rooted route policy.
This compares every eligible pair in the admitted domain, including pairs
outside the returned result page.

| Field | Meaning |
| --- | --- |
| `rank_offset` | Number of eligible ranked candidates preceding this page. |
| `examined_pairs` and `total_pairs` | Complete pair-domain accounting, separate from result-page size. |
| `eligible_pairs` | Total pairs that satisfy local placement and route filtering. |
| `candidates[].rank` | Absolute position in the complete delivery ordering. |
| `complete` | This page reaches the end of the eligible ranked results. |
| `entire_pair_domain_examined` | True after the successful complete-domain comparison, including later pages. |
| `selection.minimum_included` | True only when this page starts at rank zero and the domain has an eligible candidate. |
| `selection.scan_witness` | Binds the adapter's complete source, policy, filters and ordered pair decisions. |
| `selection.witness` | Binds continuation to this session, observation, scan and exact request limits. |

`selection.coverage` is `complete_observed_pair_domain` and
`selection.page_scope` is `eligible_candidate_ranks`. An empty eligible
domain is a complete result with no minimum candidate. These coverage claims
apply only to the captured region and the supplied filters.

For a later page, submit the complete returned `next_query` unchanged. It
preserves `selection`, route limits, optional filters, `limit`, `max_pairs`,
`expected_observation` and the next `rank_offset`, and adds
`expected_selection` equal to the returned `selection.witness`.
The pin must be a nonzero lowercase 64-character hexadecimal digest. It is
required exactly when `rank_offset > 0` and forbidden on the first page.
Changing the session, source, policy, filters or limits invalidates the pin;
an old result cannot authorize continuation after refresh. An offset equal to
the eligible count returns the terminal empty page with the exact existing
pin. A terminal page has no `next_query`.

Agent Turn copies the exact returned next query for both legacy pair-order
(`/1`) and ranked (`/2`) candidate pages, including empty intermediate legacy
pages. Candidate continuation coverage and recommendations require verified
control/reconcile discovery, determinate effects and no retained original goal.
Raw inventory pagination retains its own verified-state read contract and
remains inspectable after original-plan ownership.

Every ranked candidate still carries its ordinary `plan_selection`. Add the
intended future deadline and submit that selection to the existing
`fortress.plan`; the fresh native review and separate confirmed
`fortress.commit` remain the placement workflow. Ranking does not retain an
original goal, reserve an item or perform native I/O. The returned
`native_pathfinding_proven` and `continuous_stability_proven` flags remain
false. Minimum modeled route length does not prove native hauling behavior or
continued eligibility after the retained capture.

### Continuing the original construction goal

`wait` reconciles retained clock work before attempting a paused construction
sample. It does not unpause the fortress, start or extend a clock run, repeat
placement, start a background worker or continuously poll. Repeated reads at one game tick cannot
manufacture stable samples. An initial sample before the next cadence is due
cannot complete a stability requirement. Calling wait also retires the current
opening's permission to commit; finish the intended paired review/commit sequence
before switching to recovery.

The runtime intentionally retains one original goal. A new observation or plan
cannot replace it after publication. `fortress.checkpoint` and
`fortress.restore` return explicit unsupported-operation denials.

## Separately reviewed finite construction runs

Clock control is optional and independent of placement. Configure `clock` when
initializing the private bundle, enable the clock environment gate, provide its
credential for online operations, and explicitly negotiate a nonzero
`max_game_ticks` in `fortress.open_session`. The default remains zero; the maximum
is 1200 ticks per requested interval. Opening, observation and waiting never
start a run.

After the original placement has been verified and a fresh construction sample
is available, call `fortress.plan` with a JSON string of this form:

```json
{
  "kind": "run",
  "original_paired_seal": "<the original furniture review seal>",
  "game_ticks": 10,
  "wall_millis": 5000
}
```

The request binds the unchanged original plan/archive, placement journal, exact
placed building/item/job receipt and original deadline. `game_ticks` must be
1–1200 and fit both the negotiated tick allowance and remaining original
deadline; `wall_millis` must be 1–60000. A client cannot supply another native key,
source, deadline, receipt, checkpoint policy or clock journal path.

The prerequisite construction sample must be independently qualified,
receipt-linked and viable. Known incomplete construction is eligible: its
condition must be `pending`, or `condition_met` while the original stability
requirement is still unfinished. Suspended construction, a missing construction
job, unverified items, removal, changed identity, unknown goal truth or a true
failure predicate blocks a new run. A completed original goal does not need
another run. Recommendations propose a cadence-sized interval within the
remaining deadline and negotiated allowance.

Planning returns a **distinct clock review seal**. Inspect it, then call
`fortress.commit` with `scope="run"`, that clock seal as `paired_seal`, and
`confirmed=true`. The default commit scope remains `goal` for the original
placement. Clock confirmation does not reuse the placement confirmation.

Before the native unpause, the owner rechecks original archive and placement
identity, independent clock authority, fresh receipt-linked construction,
source pins and exact clock state after durable dispatch intent. There is at
most one unsettled run. The native coordinator owns its single unpause attempt;
a missing reply cannot authorize another attempt.

Call `fortress.wait` to reconcile that run. While it may still be running or its
outcome is unresolved, the runtime withholds current goal proof and does not
attempt a paused construction read. Once settled, a subsequent bounded wait can
acquire construction evidence at or after the retained clock tick floor. A run
receipt is historical clock evidence; it does not prove present pause,
construction completion or temporal stability. Native tick/wall limits are stop
triggers evaluated at native callbacks; reported overshoot remains visible.

If further progress is needed, explicitly plan and confirm another interval.
There is no automatic chaining. Repeated reads during one paused tick do not add
stable samples. Up to 64 original-bound run records are retained under the
native journal's unchanged limits.

`fortress.cancel(scope="run")` retires an undispatched run or asks its native
owner for the safety pause. It requires current independent clock authority but
not renewed placement authority, a new original deadline or a fresh successful
construction predicate. It neither removes the building nor abandons the
original construction goal. A stale or otherwise unusable prepared clock review
must be retired before planning another; waiting cannot make that old review
committable.

Configure clock custody at initial bundle creation. An existing bundle without
`clock.journal` remains supported for external progression; reopening cannot
silently create a new clock journal or hide an existing one. A configured clock
with a zero negotiated tick budget can be reopened later with an explicit
nonzero allowance and its exact retained identities.

## Exact restart and lost replies

Keep the **complete returned recovery object** outside the custody directory.
It includes the journal ID, original semantic digest, original archive object
digest, full original anchor and whether goal history is present. When configured,
it also includes `clock_journal_id`; keep that identity even before the first run.
Copy partial publication diagnostics too when returned. Cached packets retain identities
during errors and response overflow; they do not become current proof.

Before restarting, use
`fortress.cancel(session_id, scope="session")` when the old process is available.
This releases its local file locks and sockets. It does not undo a native effect,
remove a building, cancel a construction job, erase history or delete custody.

Keep the same exact operator source configuration and fixed files. Set
`initialize=false`, add the exact top-level `journal_id`, and copy the complete
returned object into `recovery`. A journal with no original plan can reopen
using its exact journal ID alone. A retained original requires its original
recovery object; guessing a seal or anchor is not supported. For clock-enabled
bundles, also set `clock.journal_id` to the exact retained clock identity. It must
match `recovery.clock_journal_id` whenever an original recovery object is present.
The independently pinned clock generation remains unchanged.

Choose the reopening mode according to the work required:

| Mode | Behavior |
| --- | --- |
| `offline` | Opens exact retained custody without native contact. Use query, explain or doctor. Wait is denied. |
| `reconcile` | Can query original placement and clock keys and acquire fresh construction evidence once the clock is settled. Does not acquire control authority. |
| `control` after restart | Cannot restore the lost placement permit. Separately enabled clock control can reconcile/retire its exact runs and prepare newly reviewed finite intervals for the retained original goal. |

Online recovery requires the exact native incarnation and independent source
pins. Native reloads or changed incarnations are not silently accepted. A lost
commit reply is reconciled by its original key; neither Unknown nor an
indeterminate effect permits redispatch.

A recovered native Prepared record may be queried and then explicitly retired
with `fortress.cancel(..., scope="goal")`. Retirement does not remove an already
placed building. A permanently fenced history must remain fenced: preserve the
handoff and release the session instead of repeatedly waiting or replacing the
original goal. An ambiguous archive publication similarly preserves its exact
intended identity for inspection; a diagnostic flag cannot excuse missing or
mismatched bytes.

Recovery clears current construction proof and breaks an unfinished stability
streak. It retains the original cadence, deadline, consumed source floors and
historical first achievement. History is reauthorized independently under the
current authority tick; reading an older original archive cannot rewind an
expired Query grant. The explicit read-only archive authority-floor API retains
the original anchor unchanged while allowing that current authorization check.

## Bounds and implementation

Each call owns its work and has no detached task. Session opening defaults to
5000 ms and 2 GiB of logical byte-work; explicit allowances are capped at 60000 ms
and 64 GiB for longer history replay. The byte-work allowance counts bounded work
and repeated custody checks, not a promise to allocate that much resident memory.
Fresh runtime opening reserves 576 MiB of logical work before custody creation,
including optional clock opening and inspection. Together with facade opening
inspection and the complete response, the minimum negotiable allowance is
832 MiB plus 128 KiB; the 2 GiB default exceeds
that minimum. All of these reservations precede I/O.
The output allowance is 32768 proxy units. Game-tick allowance defaults to zero
and requires explicit negotiation up to 1200.

Goal history is limited to 64 MiB and 1024 events. The event allowance accommodates
fresh construction checks at preparation and dispatch boundaries across a
64-sample original stability goal; the byte and native journal limits remain
unchanged. A poll prepays its possible
records before contacting a source: read intent precedes acquisition, complete
captured evidence precedes policy, and publication precedes acknowledgement.
An interrupted read or failed append cannot be silently replayed as fresh proof.
Exhausted budgets refuse the operation while retaining recoverable identities.
Long histories also require enough logical work to reauthorize every retained
sample. The maximum-stability run workflow is covered by an explicit 64 GiB
replay allowance (68719476736 bytes); 32 GiB refuses safely at that capacity.
This does not allocate 64 GiB of memory or relax the 64 MiB history, source-frame,
event or 60-second call limits. Ordinary short-history operations retain the
2 GiB default.

Source entry points:

- [Original furniture coordinator](../crates/dfmcp-adapter/src/semantic_furniture.rs)
- [Construction proof and history](../crates/dfmcp-adapter/src/semantic_furniture/goal_history.rs)
- [Runtime and recovery](../crates/dfmcp-mcp/src/semantic_furniture_runtime.rs)
- [Operator/native composition](../crates/dfmcp-mcp/src/semantic_furniture_runtime/native.rs)
- [MCP tool facade](../crates/dfmcp-mcp/src/live_semantic_furniture_server.rs)

Automatic chaining of clock runs, a multi-step furnishing dispatcher, a
checkpoint provider, native/live qualification and production admission remain
outside this implemented slice.
