# Labor and bounded furniture production through MCP

`dwarf-fortress-mcp serve-gameplay-dev labor-order` connects the real
`live_production::Executor` and durable mutation dispatcher to the eleven-tool
MCP surface. One session owns one complete original plan: configure one labor
for selected citizens, then insert one dependent finite furniture order or an
explicit portfolio of up to four distinct furniture recipes.
An explicit `kind="existing_labor"` request instead inserts one finite order
using already enabled workers, with no labor assignment step.
`kind="existing_labor_portfolio"` retains up to four distinct orders under the
same observed worker prerequisite, also without assigning labor.
`kind="stock_target"` derives one finite furniture amount from a fresh complete
inventory census and uses already enabled workers by default. Explicit
`assign_labor=true` instead retains a separately reviewed labor enable before
the dependent order; an already-met target creates neither effect.
The additive `kind="stock_targets"` request sizes up to four distinct furniture
targets together from one census, retaining already-met minima in the original
parent and using the selected existing workers by default. Explicit
`assign_labor=true` adds one reviewed enable before all positive order leaves;
a fully met vector retains one read-only monitor for all original minima and
creates no work.
The source is explicitly unadmitted development work. Current executed checks,
qualification and real-game evidence belong in `IMPLEMENTATION_STATUS.md`.
The private custody implementation supports Linux x86_64/aarch64; unsupported
platforms refuse private-journal opening.

Owner: `df-dfhack-bridge-plane-c-pic.4.1`. The broader dispatcher and recovery
tasks `.4` and `.5` remain open. This host does not supply a complete fortress
controller or proven native material/workshop feasibility. It can diagnose
captured operations and allocate caller-declared inventory within the original
session. An optional acknowledged original Carpenter workshop can also be bound
as a fresh dispatch prerequisite for every original furniture order, as described
below. Separately configured bounded clock
runs can advance an original receipt-linked production order or finish an already
observed inventory stability interval after the order retires. Wait monitors the
original order's completion by default, or an explicitly selected inventory
objective. A separate fresh observation of that goal and current labor can
establish the complete original parent goal at its exact reported anchor.

## Observe an already-satisfied single stock target

A single `stock_target` that needs no order now retains an immutable
`no_work_stock_goal` alongside its historical `already_satisfied` assessment.
`fortress_wait` and default `fortress_observe` take one bounded current sample;
`fortress_query` only inspects the retained result. The first eligible sample
is at least one original cadence after the planning census. Repeated ticks
cannot increase stability, and the original deadline is never renewed.

The separate watch reports qualified count or Unknown, exact anchor and source,
sample count, timely achievement and current proof. The original no-work census
continues to report no current proof. False or missing current evidence cannot
borrow success from historical achievement; later independently qualified True
evidence may restore current proof after a timely achievement.

No native order, labor effect, preparation, clock run or goal-history sidecar is
created by this path. Later game ticks must be observed for the cadence to
advance. Repeat planning with the identical request preserves the watch; cancel
the goal before changing the request. Failure and cancellation withdraw current
proof. Recovery retains no current sample or observation streak.

### Observe an already-satisfied stock portfolio

A wholly met `stock_targets` request retains all one through four original
minima in the same `no_work_stock_goal` field, with schema
`dfmcp.stock-targets-watch/1` and scope `original_no_work_inventory_portfolio`.
The separate `stock_targets` assessment records the original census; it never
becomes current proof. The watch's sorted `targets` bind every original minimum.
Each successful Wait or default Observe acquires one complete census for the
whole set. Its `sample.targets` report each qualified current count or null and
comparison truth under the sample's single anchor and source identity.

All targets must be True together across the one original stability interval.
Separate successes for different targets cannot be combined into portfolio
success. The planning census contributes zero samples; the first eligible
cohort is at least one original cadence later. Same-tick reads do not increase
the count. False, Unknown, a cursor gap or failed acquisition/publication
interrupts unfinished stability. A timely joint achievement remains history;
current proof additionally needs a complete current True cohort. Source or
identity regression fences the whole watch, including floors consumed by a
subsequently refused read.

Query inspects the retained cohort without another read. The identical Plan
preserves all original targets, timing and progress. A changed target, deadline,
cadence or request mode is refused until the original watch is cancelled. Use
the existing Cancel with default scope or `scope="step"`. A replacement request
must name a valid retained observation; Observe again when sampling has consumed
that selection. Cancellation and failures withdraw the complete
current proof. Restart and recovery restore no current cohort, unfinished
streak or joint achievement; a missed original deadline is never renewed.

No-work portfolio sampling creates no original effect plan, insertion key,
native preparation, labor assignment, clock run or goal-history sidecar.
`worker_prerequisite_checked` remains false, even with `assign_labor=true`.
Stock loss is reported against the original goal without automatically sizing
an order. Game-time progression is managed separately. The native
resource-project profile also accepts scalar or complete portfolio goals.

### Continue the unchanged unfinished stock goal

If stock falls before a retained no-work watch has ever achieved its required
stability, the current Control Agent Turn can offer this explicit Plan:

```json
{"kind":"continue_stock_goal","goal_witness":"<retained original watch witness>"}
```

The two-field request keeps the original targets, selected workers, finite
amount caps, assignment choice, deadline, cadence and stability. It reacquires
the original citizen selection and a complete current inventory census and
requires current independent production/labor authority, original prerequisites
and an empty paused native order queue. Fresh positive deficits create the
first finite original; a still all-met census, over-cap deficit, source fence
or completed/cancelled/expired watch refuses. Previous False evidence is only
advice and never supplies the new amount.

The original watch witness is bound into the new plan's identity and preserved
through strict archive recovery as historical predecessor identity. It grants
no authority or restored proof. Prepublication refusal retains the watch and
deadline, withdraws current samples and preserves consumed rejection floors;
partial durable publication fences the owner. Native resource-project parents
retain the same acknowledged-intent-before-child-publication boundary.

Planning performs no native Prepare/Commit and advances no game time. Review
and explicitly confirm each later original effect independently. The prior
watch's elapsed samples are not credited to production stability. See
[the continuation contract](NATIVE_STOCK_TARGET.md#continue-an-unfinished-watch-after-stock-loss)
for source, recovery and failure semantics.

## Operator configuration

For one session that first completes its own Carpenter workshop, use the
[staged Workshop and production profile](WORKSHOP_PRODUCTION_MCP.md). It opens
empty production custody before construction, imports the exact completed
Workshop original and then exposes this host's existing production requests.
Its closed parent configuration supplies the union of child profile state;
the standalone `labor-order` configuration below keeps its existing allowlist.

Set all three opt-ins to exactly `1`:

- `DFMCP_ALLOW_UNADMITTED_COMBINED_PRODUCTION`
- `DFMCP_ALLOW_UNADMITTED_SEMANTIC_WORKFORCE`
- `DFMCP_ALLOW_UNADMITTED_SEMANTIC_WORK_ORDERS`

Supply the existing `DFMCP_SEMANTIC_WORKFORCE_CONFIG` and
`DFMCP_SEMANTIC_WORK_ORDER_CONFIG` described in
[the workforce guide](SEMANTIC_WORKFORCE_MCP.md) and
[the work-order guide](SEMANTIC_WORK_ORDER_MCP.md). Their original single-goal
`recovery` objects and workforce `clock` remain forbidden in this host. The order
`clock` and `inventory_clock` are optional; each must exactly match its separate
combined-parent configuration described below. Each clock's independent authority
is never inferred from permission to assign labor, insert orders or control the
other clock.
Both must use the same numeric loopback endpoint, initialization mode and exact
citizen world/site/DF/DFHack/bridge-version/generation pins. Native family
generations remain independently pinned; they need not equal each other.

`DFMCP_COMBINED_PRODUCTION_CONFIG` is a closed JSON object with schema
`dfmcp.combined-production-development/1`, an absolute normalized `directory`,
Boolean `initialize`, and optional `recovery`, `clock`, `inventory_clock`,
`workshop_prerequisite`, `workshop_prerequisite_checkpoint`,
`manager_prerequisite`, `manager_prerequisite_checkpoint`, `input_supply` and
`input_supply_checkpoint`. All three custody directories
must be separate and nonnested. Existing private-file owners require real
owner-private directories and regular no-follow files with canonical modes;
the host neither repairs nor silently replaces custody.

The optional `workshop_prerequisite` imports one exact independently acknowledged
Workshop original. Its closed `workshop_prerequisite_checkpoint` is permitted
only before complete original recovery exists. The donor directory is a fourth
separate, nonnested private owner; neither object is an MCP argument.

Only the following additional family environment names are accepted:

- `DFMCP_SEMANTIC_WORKFORCE_ALLOW_LABOR`
- `DFMCP_SEMANTIC_WORKFORCE_CITIZEN_TOKEN`
- `DFMCP_SEMANTIC_WORKFORCE_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_ALLOW_PRODUCTION`
- `DFMCP_SEMANTIC_WORK_ORDER_CITIZEN_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_ORDER_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_PROGRESS_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_OPERATIONS_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_ALLOW_CLOCK`
- `DFMCP_SEMANTIC_WORK_ORDER_CLOCK_TOKEN`
- `DFMCP_SEMANTIC_WORK_ORDER_ALLOW_INVENTORY_CLOCK`
- `DFMCP_SEMANTIC_WORK_ORDER_INVENTORY_CLOCK_TOKEN`
- `DFMCP_COMBINED_PRODUCTION_WORKSHOP_TOKEN`
- `DFMCP_COMBINED_PRODUCTION_MANAGER_TOKEN`

Each pair of clock environment names is accepted only when that clock is
explicitly configured in the parent and child. Dropping configuration cannot
hide an existing private clock journal.
The Workshop read credential is accepted only with `workshop_prerequisite`.
Standalone Workshop initialization, construction permission and configuration
variables are not accepted by this host.

Authority flags are absent or exactly `1`. Initializing in Control requires
both write flags. Opening authority can later be reduced; it cannot be
increased within that session. All three exact configuration strings are sealed
at opening and rechecked at native boundaries. A changed string, revoked opt-in,
other `DFMCP_` variable or production launch/admission state refuses execution.
Configuration, paths, credentials, pins and native methods are never MCP inputs.

## Require an exact completed original workshop

A furniture order can depend on the Carpenter workshop built by the separate
[Workshop owner](WORKSHOP_CONSTRUCTION_MCP.md). The operator selects its original
key and plan digest, exact private journal and matching Workshop acknowledgement.
The combined owner imports those files Offline and never modifies them. It can
consume a resolved `Placed` record without a historical completion sample:
current completion must still be established by a fresh native progress read.

Add this closed object to the parent configuration, using the actual donor
source pins and latest externally retained acknowledgement:

```json
{
  "schema": "dfmcp.combined-production-development/1",
  "directory": "/private/combined-production",
  "initialize": true,
  "workshop_prerequisite": {
    "directory": "/private/completed-workshop",
    "endpoint": "127.0.0.1:5001",
    "world_folder": "region1",
    "site_id": 7,
    "df_version": "<exact donor DF version>",
    "dfhack_version": "<exact donor DFHack version>",
    "generation": 30,
    "map_dimensions": [64, 64, 4],
    "acknowledged": {
      "journal_id": "<64 lowercase hexadecimal digits>",
      "head": "<64 lowercase hexadecimal digits>",
      "frames": 7
    },
    "original_key": "original-carpenters.1",
    "original_plan_digest": "<64 lowercase hexadecimal digits>"
  }
}
```

The example values are illustrative. The endpoint must be canonical numeric IPv4
loopback, and the directory must be an absolute normalized owner-private path.
The donor world, site and software must match both production families. Its
native generation, endpoint and map dimensions remain separately pinned; a
workforce or order incarnation cannot substitute for the Workshop incarnation.
The latest retained ACK must name the exact complete donor journal. No building
ID, input item ID, alternate file path, initialization flag or recovery
generation can be supplied inside this object.

Provide `DFMCP_COMBINED_PRODUCTION_WORKSHOP_TOKEN` for native qualification. It
is a separately issued Workshop read credential, 32–256 UTF-8 bytes without NUL.
The combined owner grants it no construction permission and pins it for each
connection. Opening or inspecting retained custody Offline requires no Workshop
token and performs no native contact. No new bridge protocol or public tool is
introduced; the native source remains Workshop/1.20.

### Bind the prerequisite to the complete production plan

The ordinary assignment request, `existing_labor`, `portfolio` and
`existing_labor_portfolio` retain their existing request fields. With the
operator prerequisite configured, original Plan first obtains fresh complete
progress for the exact original inserted building at the current paused citizen
tick. A still unfinished, absent, replaced or differently qualified workshop
cannot publish a production original. A historical completion sample or a
cached successful check cannot authorize planning.

The immutable imported origin witness participates in the complete original
request identity before the IntentId, step keys and retained order identities
are derived. A versioned requirement marker in the sealed original plan also
names that witness. The parent then stores `original.workshop`, a private
immutable association bounded at 64 KiB. Its bytes bind the complete production
plan digest, exact donor directory and complete original Workshop descriptor,
including the acknowledged pin and resolved receipt. Its digest is returned as
`workshop_prerequisite.association_digest` and retained in complete recovery.
An original without this optional prerequisite keeps its existing identity
bytes and custody layout.

Each original order requires another fresh completed-workshop check before
native preparation and after its durable `DispatchStarted` marker before native
insertion. This includes every portfolio leaf and dependency-free existing-labor
orders. The same original donor, its ACK and the immutable parent association are
reverified around each read. A changed donor, lost completion, changed paused
tick, revoked source policy or unavailable qualification prevents insertion.
A refusal after the dispatch marker retains that original frontier for
reconciliation; it cannot authorize a replacement key or automatic redispatch.

This is a host dispatch prerequisite for the original constructed workshop.
It adds no workshop facts to the canonical citizen projection and changes no
labor, inventory, cadence or stability predicate. It does not prove material
supply, path access, productivity, manager feasibility or attribution of an order
to that building. A later original-goal proof still means the exact sealed
labor and production terminal holds at its reported anchor. The workshop's
status does not itself prove that terminal or current whole-world state.

### Preserve source floors and exact recovery custody

`workshop_prerequisite` status reports the original witness, key, plan digest,
receipt and inserted building, together with the association digest, consumed
tick floor and sticky `source_fenced` flag. `last_qualified` is explicitly a
historical check with `fresh_for_current_call=false`; Query does not contact the
source or turn it into fresh dispatch evidence. Failed publication withdraws
that sample while retaining the latest complete checkpoint.

Every decoded native progress read can consume a newer tick, source generation
or building allocator floor even when its final qualification fails. A missing
original building, contradictory identity, source reset or ambiguous native
connection fences the same owner. Fencing cannot be cleared by retry, local
verification or lower-floor restoration within that retained owner. On reopening,
the caller must supply the latest external floors: the new owner rejects values
below the donor's retained seed, invalid generations and any regression it has
itself consumed. The immutable origin descriptor and association bytes remain
stable while these consumed floors advance.
An already decoded handshake generation is retained immediately, before a later
budget, authority or deadline refusal can prevent the progress read.

Before an original plan exists, copy the complete returned
`workshop_prerequisite.checkpoint` into the optional parent field
`workshop_prerequisite_checkpoint` when reopening:

```json
{
  "workshop_prerequisite_checkpoint": {
    "origin_witness": "<the exact returned origin witness>",
    "tick": 13212,
    "generation": 30,
    "next_building_id": 71,
    "fenced": false
  }
}
```

Use every returned value exactly; these numbers only illustrate the shape. The
checkpoint object is closed: missing or unknown fields, explicit null, malformed
witnesses, illegal native bounds or generation rewind refuse. An increased
generation must retain `fenced=true`. Opening verifies the witness against the
newly imported exact donor and restores monotone floors before native contact.
The consumed tick raises the opening authority floor; it does not manufacture a
new canonical observation. This field requires `workshop_prerequisite` and is
mutually exclusive with the complete original `recovery` object.

After original publication, retain the whole returned recovery reference. In
addition to its existing fields it requires
`recovery.workshop_prerequisite_digest` and the closed
`recovery.workshop_prerequisite_floor` containing `tick`, `generation`,
`next_building_id` and `fenced`. The frontier authority floor must cover the
Workshop tick. Reopening checks the marked original, exact donor descriptor,
full `original.workshop` bytes and external digest together. Deleting the donor
configuration or sidecar cannot downgrade that marked original into an
unconstrained legacy plan. An unmarked original also refuses an unexpected
sidecar. Offline recovery needs no Workshop token and restores no current
qualification or confirmation permit; Reconcile resolves original native keys
without another insertion.

These fresh-read floors are externally held recovery custody. The combined
reader does not append them to the donor journal or ACK. Before any original
archive or sidecar exists, local files cannot detect a caller omitting a
previously returned checkpoint on a later opening. Rolling back an entire
externally held checkpoint, or the consumed-source floor inside complete
original recovery, likewise cannot be independently detected when the supplied
values still satisfy the immutable donor seed. After original publication, the
marked plan and sidecar prevent dropping the workshop policy; they do not
durably acknowledge later read floors. Preserve the latest complete external
state across failures and close/reopen. The host does not claim independent
durable acknowledgement or complete native continuity for omitted or rolled-back
externally held state.

## Require the original appointed production manager

The combined host can also require the cache-bearing appointment made by the
[Manager 1.23 owner](MANAGER_APPOINTMENT_V1_23.md). This closes the handoff between
appointing a manager and inserting production orders. The host imports one
complete independently acknowledged original appointment Offline, then reads
that same manager at the current paused production tick. It never appoints a
replacement or changes the responsibility cache.

Add `manager_prerequisite` to the parent configuration. It can be used alone or
alongside `workshop_prerequisite`:

```json
{
  "manager_prerequisite": {
    "directory": "/private/appointed-manager",
    "endpoint": "127.0.0.1:5001",
    "world_folder": "region1",
    "site_id": 7,
    "df_version": "<exact donor DF version>",
    "dfhack_version": "<exact donor DFHack version>",
    "generation": 40,
    "map_dimensions": [64, 64, 4],
    "unit_id": 256,
    "histfig_id": 361,
    "acknowledged": {
      "journal_id": "<64 lowercase hexadecimal digits>",
      "head": "<64 lowercase hexadecimal digits>",
      "frames": 4
    },
    "original_key": "original-manager.1",
    "original_plan_digest": "<64 lowercase hexadecimal digits>"
  }
}
```

These are illustrative values; use the exact donor configuration and latest
externally retained acknowledgement. The source must match the production
world, site and software, with independently pinned manager generation,
dimensions and numeric IPv4 loopback endpoint. Its private directory must be
disjoint from the parent, both child owners and any workshop donor. The closed
configuration admits only Manager 1.23. A 1.22 appointment does not contain the
required responsibility-cache evidence and cannot be substituted.

Online checks use the separate read credential
`DFMCP_COMBINED_PRODUCTION_MANAGER_TOKEN`. The combined host rejects every
manager write through its connection permission closure. The appointment
journal and ACK remain untouched. Local custody inspection and Offline reopening
need no manager token and make no native contact.

### What is freshly checked

Before publishing a positive original plan, and at each protected native order
preparation and insertion boundary, the host reads the original selected
citizen using `ReadManager`. It checks the exact unit, historical figure, group
and assignment; current active citizenship, identity and membership; the
ordinary Manager definition; the original position link; both native role
getters; and the production-responsibility cache containing that assignment.
The source must be the independently pinned Manager 1.23 incarnation at the
same paused fortress tick as the combined operation. Donor journal/ACK custody
and the parent association are checked around the read.

The check allows unrelated roster, history and other assignment changes. The
entire historical appointment poststate is not required to remain frozen.
Native sequence values must not regress; equal sequence values on repeated
reads are valid. Loss of the original identity or source continuity fences the
owner. A missing production cache cannot authorize insertion even when a
historical appointment succeeded.

The immutable manager witness is included before the original IntentId, step
keys and created-order identities are derived. The sealed summary contains a
closed versioned `dfmcp-manager-prerequisite/1` marker, after the workshop marker
when both are configured. Every request family supports this composition,
including both stock-target modes and portfolios with explicit labor assignment.
Existing plans without manager policy retain their previous identity bytes.
Wholly satisfied stock targets still return a no-work observation without
planning labor, creating an original or performing a fresh manager dispatch
check.

The parent retains private `original.manager` association custody. Its compact
immutable descriptor commits to the full canonical donor record digest, exact
original key/plan, source binding and acknowledged journal pin; it does not copy
the potentially large appointment record into the association. Removing the
configuration or association cannot downgrade a marked recovered original.
Both prerequisites can coexist without losing either marker during stock-target
recovery.

### Retain the complete manager checkpoint

The response's `manager_prerequisite` reports original identity, record/receipt
commitments, association digest and `source_fenced`. `last_qualified` is a
historical read, explicitly `fresh_for_current_call=false`. Query, error
compaction and Offline recovery do not turn it into current readiness or an
order-dispatch permission.

Preserve the complete returned checkpoint, including `origin_witness`, `tick`,
`generation`, `sequence`, `next_event`, `history_count`,
`group_next_position`, `group_next_assignment`, `civ_next_position`,
`civ_next_assignment` and `fenced`. Decoded source floors are retained even when
later checks or response publication fail. Before a production original exists,
supply that exact object as `manager_prerequisite_checkpoint` on reopening.
After original publication, retain the full `recovery` object with
`manager_prerequisite_digest` and `manager_prerequisite_floor`, together with
`original.manager` and the donor
`manager-appointment-v1-23.journal`/`manager-appointment-v1-23.ack` pair.
Reopening restores neither current readiness nor a confirmation permit.

The fresh-source checkpoint is caller-held recovery custody. The donor ACK
proves the original appointment; it does not durably acknowledge these later
reads. As with the workshop checkpoint, a new process cannot independently
detect every rollback of an entire external checkpoint beyond the donor seed.
The retained owner rejects regressions it has consumed and never clears its
fence through a lower-floor restore.

This prerequisite establishes the manager facts required by this dispatch
policy. It does not prove office sufficiency, materials, path access, recipe
feasibility, productivity, output attribution or the complete production goal.
The independent native plugins do not provide an atomic fortress transaction.
No bridge method, native writer, public MCP tool or production admission is
added by this handoff.

## Require conserved input supply for the complete original

The optional `input_supply` object requires a fresh conservative WOOD allocation
for all original finite furniture amounts together, plus an optional reserve:

```json
{
  "input_supply": {
    "schema": "dfmcp.furniture-input-supply/1",
    "reserve_wood_stack_units": 4
  }
}
```

Add it to the existing parent operator configuration. The reserve defaults to
zero. No native IDs, alternate source or caller-supplied availability claims are
accepted. The versioned host requirement uses one WOOD stack unit per requested
furniture unit. It is independent of the native recipe-feasibility claim, which
remains unknown.

A bed and door cannot each count the same log. The allocation excludes observed
forbidden, occupied, job-attached, building-held and otherwise excluded items,
including exclusions inherited through containers. All original order amounts
remain required after prefix orders are inserted: a Created receipt is not input
consumption. Positive Plan and every protected order dispatch require fresh
supply at the original paused tick and the exact acknowledged original queue
prefix. Stock sizing and input assessment reuse one raw complete census.

All six request families and both stock-target assignment modes support this
policy together with Manager and Workshop prerequisites. Already-satisfied
stock targets create no original and skip input qualification and its queue read.
Existing no-input identities are unchanged. A failed check keeps the original
keys and full demand; it cannot restore a confirmation or permit redispatch.

Retain `input_supply_checkpoint` before an original exists and the complete
`input_supply_digest`/`input_supply_floor` recovery pair afterward. The marker
resides in the existing original archive; no input sidecar is added. The public
view retains shortage quantities and exclusion counts, while historical success
does not become current supply, a reservation or goal proof. See
[the input-supply guide](FURNITURE_INPUT_SUPPLY.md) for source qualification,
failure behavior, recovery fields and the unchanged public budget.

## Public sequence

Use the exact names returned by `tools/list`. The logical operations below
retain the frozen eleven-tool waist; this profile's wire names are underscores.

1. Open `mode="control"`. Offline and Reconcile modes do not gain write authority.
2. Observe the paused canonical citizen roster. Set `include_production=true`
   in the optional closed `request` to also inspect jobs, buildings and inventory
   before choosing production amounts, as described below. Retain its `observation.seal`
   and canonical citizen `entity_id` values; native unit IDs are not substitutes.
   Current source also returns `observation.workforce_choices`, described below.
   The complete roster is bounded at 200 citizens, acquired in native pages of
   at most 128. Oversized or inconsistent captures refuse as a whole; the
   selected workforce domain remains bounded at 32 citizens.
3. Plan a closed JSON request containing `expected_observation`, `units`,
   `labor`, `enabled`, `recipe`, `amount` and `deadline_tick`. Optional
   `poll_interval_ticks` and `stable_samples` default to 10 and 1. An optional
   explicit `objective` is described below. Select
   1–32 citizens, an existing single-labor detail supported by workforce/1.17,
   and 1–100 units of `wooden_bed`, `wooden_door`, `wooden_table` or
   `wooden_chair`. The future deadline is at most one game year away and must
   contain the requested cadence/stability span. Compilation archives one
   complete original plan; it does not prepare or dispatch either native effect.
4. Plan again with the closed JSON object containing `kind="step"` and the exact
   `original_plan_digest`. This prepares the next eligible original step.
5. Review that response and immediately Commit its exact `paired_seal` with
   `confirmed=true`. Native preparations expire; an extra Explain call is
   unnecessary before confirmation. Explain remains available afterward.
6. Repeat steps 4–5 for each dependent order only after the first step has a
   verified historical labor receipt. The actual original StepIds, keys, anchor,
   deadline and whole plan digest are retained throughout.

Wait performs one original-key reconciliation. Once all original effects are
settled, it can acquire one qualified sample for the original order-completion or
explicit inventory objective, bracketed by matching current selected-labor captures. It never
dispatches, sleeps, polls indefinitely or advances game time. An uncertain effect prohibits a
replacement key or a fresh original plan. Cancel with `scope="step"` retires
a proven preparation; it does not undo an Applied effect. `scope="session"`
releases local ownership while preserving custody and makes no native
cancellation claim. Checkpoint and Restore return explicit capability refusals.

If clocks are configured, Wait first reconciles their retained original run keys.
Either unresolved run blocks paused goal acquisition. Explicit `scope="run"` or
`scope="inventory_run"` cancellation retires that owner's prepared run or requests
its native safety pause;
it does not change the labor assignment or remove the manager order.

## Inspect production before choosing the original plan

Before an original plan exists, the same Observe tool can acquire a complete
operations/1.3 capture alongside the paused citizen and selected-workforce view:

```json
{
  "session_id": "<the current combined session ID>",
  "request": "{\"include_production\":true}"
}
```

`include_production` is a Boolean and defaults to false. It can be combined with
the existing `units`, `option_offset` and `existing_labor_offset` selectors.
`include_operations` is an accepted alias for the same Boolean; supplying both
names is rejected as a duplicate field. Fresh workforce page requests preserve
an explicitly requested production capture using the canonical
`include_production` spelling. Workforce selection witnesses remain unchanged.
Explicit true acquires exactly one complete operations capture. It needs current
Query and Observe authority and the configured operations read credential; it
does not require Plan or grant any production authority. The host independently
checks the operator's world/site, software and operations-generation pins, and
requires the same paused game tick as the complete canonical citizen observation.
Unqualified or incomplete reads refuse the combined publication.

The returned `production_inspection_source` has
`scope="preplan_captured_operations"` and `order_step_id=null`. Its `anchor`
belongs to the operations snapshot; `canonical_anchor` and `parent_anchor` name
the citizen observation used for subsequent planning. These are distinct
source identities, even at the same tick. The source descriptor includes its
digest, ready `diagnosis_request`, `inventory_request` and
`inventory_totals_request` handles, and the supported query kinds.
Use the descriptor's operations `anchor` for query
`expected_anchor`, and the current citizen `observation.seal` for original Plan.
Neither field substitutes for the other.

Call `fortress_query` with the same session ID and the JSON encoding of
`diagnosis_request`, `inventory_request` or `inventory_totals_request` as its
`request` string. No
`order_step_id` is accepted before an original exists. Query uses only the
retained capture, rechecking current read authority and source pins without
native contact. It supports the same `production_diagnosis`, `inventory_plan`, `furniture_allocation`,
`production_chain`, `production_chain_compare`,
`entities`, `inspect`, `traverse`, `dependencies`, `aggregate`,
`condition_evaluation` and `item_quantity` operations described below.
`search` finds captured text; `spatial_entities`, `related_entities` and
`ranked_entities` select bounded pages using observed positions, witnessed
relationships or exact numeric fields. `events` reports the projection's
available event coverage, which is not a complete native event history. Each
route uses the same advertised operations anchor, current read authority and
source-bound continuations. Watches and effect-bearing artifacts are excluded.
The diagnosis can identify observed suspension, worker, holder and attachment
conditions. The inventory query exposes individual item types and stack quantities,
while the totals request groups complete observed stock by item type in one bounded
result. Declared-demand allocation can then show competing demand and conservative
shortage without counting the same stack units twice. Production-chain analysis
adds dependency-ordered stages and retained final-stock reserves; comparison
evaluates bounded declared alternatives over that same captured supply.

Agent Turn guidance offers this explicit read before original planning when
production inspection is missing, preserving the current workforce selectors.
After capture it offers the exact source-bound diagnosis. Recommendations carry
the citizen anchor and, when available, operations anchor and digest. The read
uses zero game ticks; diagnosis also uses zero bridge bytes. These are
information-gathering suggestions. Captured supply does not establish native
recipe costs, workshop suitability, path access, future labor productivity,
reservations or goal completion. The source remains
`attribution="not_order_attributed"` and grants no mutation authority.

Source state retains generation history across explicit refreshes, so a removed
and reappearing native identity cannot reuse its previous canonical generation.
The complete optional capture is reserved before any native source is contacted;
projection admits at most 4096 current entities and 8192 total edges. Accepted
canonical parent cursors remain a floor after failed publication, so a retry
cannot reuse a provisional cursor with a different canonical state.
Every new Observe withdraws the previously exposed inspection; omitting the
flag does not preserve it. A failed call, consumed newer source tick, original
plan creation, session close or restart also withdraws current inspection.
Offline recovery restores no such capture. Native ticks consumed by refused
reads remain an authority floor and cannot revive older read grants.
Continuations and drill-down handles bind the exact source and session; use
new handles after a changed capture.

The normal native preparation and commit paths independently revalidate their
required evidence. In particular, choosing an `observed_inventory_increase`
objective still acquires a fresh complete census during original Plan. It does
not reuse this advisory inspection as the immutable baseline. After planning,
`include_production=true` is refused before native contact; the original-goal
Wait path supplies subsequent production inspection.

## Use workers whose labor is already enabled

The assignment workflow requires a real supported change to a single-labor
work detail. A fortress may already have suitable labor enabled through broad
details or manual labor settings. Use `kind="existing_labor"` for that case:

```json
{
  "kind": "existing_labor",
  "expected_observation": "<latest observation.seal>",
  "units": ["<observed canonical citizen ID>"],
  "labor": "CARPENTER",
  "recipe": "wooden_bed",
  "amount": 4,
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

The labor key and citizen IDs must come from the actual observation. The
request accepts the same finite recipes, amounts, original deadline, cadence,
stability and optional `observed_inventory_minimum` or
`observed_inventory_increase` objective as the existing single-order request. It has no `enabled` flag: every selected citizen must be
currently eligible with that labor positively observed as enabled. Callers
cannot supply historical identities or assert eligibility.

Observe exposes `workforce_choices.existing_labor_options` independently of
assignment candidates. Each option names its labor and `eligible_enabled_ids`.
These options require neither automatic professions nor a uniquely assignable
single-labor detail. They are advisory and do not prove workshop access,
productivity or recipe feasibility. At most eight options are returned in labor
key order. The optional closed Observe selector `existing_labor_offset`, from
zero through 128, pages this list independently of `option_offset`. Explicit
coverage records returned and omitted options. Follow
`next_existing_labor_observation_request` for a fresh observation of the same
citizens and use that new observation seal when planning. A nonzero existing
offset uses a version-three choices witness; the earlier default and assignment
page witnesses retain their bytes.

Compilation uses the retained raw capture and an independently issued workforce
policy. It seals the selected citizens' historical identities, eligibility and
positive labor requirements into the complete original parent terminal. The
original has exactly one `CreateWorkOrder`, StepId 0, with no predecessor. Its
idempotency key is in a separate request identity domain, and its order goal
keeps the original temporal requirement. There is no assignment preparation,
Applied workforce receipt or fabricated dependency.

Plan `kind="step"` with the original digest, review the returned order, then
Commit its paired seal. The executor obtains fresh source-qualified labor
before native preparation and again after the durable dispatch marker before
native insertion. Disabled labor, ineligibility, historical-identity replacement,
source drift or unavailable qualification refuses the effect. The order uses
production authority; checking current workers uses Query and Observe. The
current development host still requires both family write opt-ins when creating
its initial private custodians. That initialization requirement does not create
a labor effect, and a retained owner can reopen without assignment authority.

After the insertion settles, Wait brackets the original selected order or
inventory sample with matching current workforce captures. The full parent
requires both the original production goal and the sealed existing-worker
prerequisite. Later labor loss or ineligibility prevents parent success even
when the order's own goal is fulfilled. Source or identity replacement fences
the original lineage. The optional order and inventory clocks use the same
independent authority, original objective and fresh parent checks as other
single-order plans.

Retain the usual complete recovery reference and all private owners. The
single order uses `goal.history` and the existing single-order clock paths;
the workforce journal remains an empty read custodian. Recovery verifies the
sealed parent and exact source identities, restores no assignment receipt or
current parent proof, and requires a fresh Wait for current evidence. Existing
assignment, single existing-labor and assignment-portfolio request identities
remain unchanged. For several goals using the same existing workers, use the
explicit existing-labor portfolio described below.

## Plan a finite stock target from current inventory

Use `kind="stock_target"` when the desired result is an observed minimum stock
and the server should calculate the finite insertion amount:

```json
{
  "kind": "stock_target",
  "expected_observation": "<latest observation.seal>",
  "units": ["<observed canonical citizen ID>"],
  "labor": "CARPENTER",
  "recipe": "wooden_bed",
  "minimum_stack_units": 7,
  "max_order_amount": 10,
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

Use actual observed citizen IDs and labor keys. The request is closed and
bounded to 4,096 bytes. Its minimum is 1–1,000,000 stack units; the optional
`max_order_amount` is 1–100 and defaults to 100. Recipe, selected-citizen,
future-deadline, cadence and stability bounds are the same as the existing
finite-order path. Optional `assign_labor` is a Boolean and defaults to false;
null, text and numeric substitutes are refused. Clients cannot supply an `amount`, a baseline, a source
witness, an `enabled` flag, an order condition or a native selector.

Optional `quantity_policy` is either `"all_observed_type_stack_units"`
(the unchanged default) or `"available_furniture"`. The latter counts only
direct-ground, unattached singleton BED/CHAIR/TABLE supply; installed furniture
and unavailable items do not satisfy the target. It rejects `wooden_door`.
The same field applies once to a complete `stock_targets` request, including
initially met minima, and is retained through assignment, watches, continuation
and recovery. Null, unknown values and per-target overrides refuse. Reports
name the policy in `inventory_semantics`. The count still uses the existing
`minimum_stack_units` field, interpreted as qualifying singletons when available
furniture is selected. See [the available-stock request and exact supply
rules](AVAILABLE_FURNITURE_STOCK.md).

Plan obtains its own complete operations/1.3 census at the exact paused citizen
tick under independently checked source pins and current read authority. It
does not reuse a previously displayed advisory inventory page. If the census
contains four BED stack units in this example, the one original order has
amount three. The original typed baseline and increase retain the requested
terminal target of seven. The request does not mean "produce seven more".

The successful response includes `stock_target`, with the qualified baseline,
requested target, calculated deficit, finite amount, chosen limit, canonical
anchor, source digest/generation/counters and immutable assessment witness.
The following outcomes are distinct:

- **Already satisfied:** `status="already_satisfied"`, `amount=0`,
  `work_required=false` and `mutation_planned=false`. No original plan, keys,
  archive, frontier or native preparation/insertion is created. The result
  establishes only the stock minimum at its reported source anchor. The separate
  `no_work_stock_goal` monitor retains the original target and timing for fresh
  Wait/default Observe samples, as described above. Since no work is needed,
  existing labor is not qualified and
  `worker_prerequisite_checked=false`; this is not a complete labor/production
  goal proof. Cancel this watch before changing the goal, and Observe again when
  the original selection has been consumed by sampling.
- **Within the limit:** `status="planned"` and the exact positive deficit is
  sealed into one finite order. With the default `assign_labor=false`, this is
  StepId 0. Current selected labor and citizen eligibility are independently
  established before original publication, and `worker_prerequisite_checked=true`.
  There is no labor assignment action. With explicit `assign_labor=true`, the
  original instead retains the two-step assignment workflow below.
- **Above the limit:** Plan refuses the complete proposal before original
  publication. It never silently caps the amount or treats a partial order as
  satisfying the requested target.

For a positive deficit, a matching native furniture job blocks planning even
when suspended or repeating. CustomReaction and nonempty-reaction jobs also
block because their output is unknown to this bounded policy. Future output
is not credited as inventory. A met target needs no insertion and can return
its no-work observation despite outstanding jobs.

### Enable selected labor before the stock-target order

When the desired worker appears in the observed labor option's
`enable_candidates`, add `"assign_labor": true` to the stock-target request.
The server still obtains its own qualified inventory census and calculates the
same complete finite deficit. A positive deficit then compiles:

1. StepId 0: enable exactly the requested labor for the selected canonical citizens.
2. StepId 1: insert the original finite furniture order, dependent on the verified
   historical result of StepId 0.

This requires the ordinary current ConfigureLabor, ConfigureProduction and Plan
authority for the generated plan. The option authorizes only planning an enable;
it does not confirm either effect or grant a capability. Use the existing
`kind="step"` request with the returned original digest, review and confirm the
labor step's paired seal, then request and separately confirm the dependent
order's review. Wait never dispatches the second step. No labor-disable option
is accepted by this stock-target mode.

The selected citizens and supported labor must come from the observed assignment
choices. Planning binds their canonical identities; the existing workforce/1.17
native prepare and commit paths independently recheck the exact supported change,
eligibility, source identity and current authority. A plan is not proof that
labor has already been enabled. For this path, `worker_prerequisite_checked=false`
describes original stock planning; the separate workforce review and receipt
carry the assignment evidence.

The `stock_target` object adds `labor_assignment_requested`,
`labor_assignment_planned` and the actual `order_step_id`. For an assigned
positive target these are true, true and 1. A satisfied target retains the
requested option but returns `labor_assignment_planned=false`,
`order_step_id=null` and `mutation_planned=false`: it does not change labor
merely because the caller opted in, and does not require ConfigureLabor for a
nonexistent effect. Omission and explicit false preserve the existing
single-order request identity.

The two-step original uses the separate `Stock target/2` identity domain.
Its exact enabled assignment and canonical citizen preconditions, original
inventory assessment, finite amount, deadline, cadence and stability participate
before any intent or step key is derived. Recovery checks the complete assignment
and dependent-order shape. The existing `Stock target/1` encoding remains
unchanged. Both modes use the same native protocols, optional original Workshop
prerequisite, private stores, inventory-growth monitor and separately reviewed
clocks.

Enabling labor does not permit a later inventory adjustment: before the order
can be prepared or inserted, its fresh complete operations census and empty
manager queue must still match the original. A job or inventory change caused
by the interval between the two reviews can therefore refuse the order while
retaining the completed labor receipt. The owner does not resize the order,
undo the assignment, renew the deadline or authorize a replacement key.

### Recheck the original amount before native insertion

After a positive Plan, use the ordinary `kind="step"` preparation and confirm
its exact current `paired_seal`. Every protected order-evidence boundary obtains
a new complete inventory census, including the refresh after the durable
`DispatchStarted` marker and the additional checks after existing-worker reads.
The new capture must equal the exact original operations digest and paused tick.
The assessment and typed baseline must also agree with the sealed original.

This is a conservative whole-census witness: unrelated changes to the captured
jobs, buildings, items, attachments or allocator counters can also refuse the
original. The server never recounts into a replacement amount, changes the
target, renews the deadline or substitutes another key. The original must be
retained for reconciliation when any effect may have been attempted.

The protected native manager-order queue must be empty before preparation and
insertion. After each fresh inventory census, an independent ReadOrders capture
must equal the original native queue witness, including its sequence and
allocator. A queue inserted and then removed cannot silently restore that
witness. This check occurs at those real native boundaries, not during the
initial stock-sizing Plan. Protocol 1.10 exposes complete membership but no
recipe or remaining quantities for arbitrary existing rows; therefore even an
unrelated-looking row blocks this first bounded stock-target mode. The server
neither assumes that it is harmless nor subtracts its possible future output.
Existing manual-amount request modes preserve their prior queue behavior.

The optional original Workshop prerequisite composes with these checks. Its
exact donor identity remains part of the original, and fresh completion is
required independently of stock sizing. Worker evidence, inventory evidence,
Workshop evidence and the native queue retain their separate source pins.

### Keep the target through progress and recovery

The stock-target identity domain binds the complete original inventory basis,
worker prerequisite or explicit enabled assignment, selected maximum and temporal
requirements before deriving the intent and step keys. A strict versioned marker in `original.plan` identifies
the policy; the existing archive seal covers it. Recovery rebuilds the required
guard from that original, not from optional presentation fields. It needs no
new sidecar or credentials to recover the stock target Offline. The externally
retained frontier authority floor also constrains the reconstructed owner.

Before insertion, failed reads preserve consumed native ticks and withdraw the
last check. `revalidation_failed` describes the latest attempted check in the
retained process; it is not an independently durable source fence or a claim of
complete source continuity across reopening. A recovered owner still needs the
exact original census at every possible future insertion boundary. An uncertain
original insertion can only reconcile under its original key, without another
insertion or a newly sized plan. Reopening restores no local review permit.

After insertion settles, ordinary Wait observes the sealed inventory-increase
objective and current labor under the original cadence, stability and deadline.
The target remains seven in the example, including after native order
retirement. Configured order and inventory clocks retain their existing separate
review and authority requirements. Goal sampling may observe changed inventory;
the strict original-census guard protects insertion, not later progress reads.

Counts mean all observed stack units of the exact furniture type. They do not
establish wood material, usability, ownership, availability for furnishing,
recipe inputs, workshop access or causal output from this order. An existing
stone table can contribute to a TABLE minimum even when the selected finite
recipe is wooden_table. This is one finite stock goal, with no recurring
maintenance, automatic order renewal or background time advancement.
See [NATIVE_STOCK_TARGET.md](NATIVE_STOCK_TARGET.md) for the qualified adapter.

## Plan several stock targets from one census

Use `kind="stock_targets"` to ask for a complete set of furniture minima in one
original plan. The server sizes only the deficits and retains every requested
minimum throughout progress and recovery:

```json
{
  "kind": "stock_targets",
  "expected_observation": "<latest observation.seal>",
  "units": ["<observed canonical citizen ID>"],
  "labor": "CARPENTER",
  "targets": [
    {"recipe": "wooden_bed", "minimum_stack_units": 7, "max_order_amount": 10},
    {"recipe": "wooden_door", "minimum_stack_units": 2},
    {"recipe": "wooden_table", "minimum_stack_units": 4}
  ],
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

Add `"assign_labor": true` at the top level to enable the selected workers before
the needed orders. Omit it when the chosen labor is already enabled.

The closed request is bounded to 8,192 bytes and accepts one to four distinct
recipes, selected from wooden_bed, wooden_door, wooden_table and wooden_chair. Each minimum is
1–1,000,000 observed stack units; each optional finite order limit is 1–100,
defaulting to 100. It uses one through 32 exact selected citizen IDs and one
observed supported labor. By default the selected workers must already be eligible
with that labor enabled. Optional Boolean `assign_labor=true` instead adds one
reviewed labor-enable step before the dependent orders. Omitted or false keeps
the existing-worker request identity unchanged. The request rejects client amounts,
baselines, source witnesses and unknown fields.

Plan obtains one fresh complete source-qualified operations/1.3 census at the
original paused citizen tick. Every target uses that same census. For example,
observed BED=4, DOOR=2 and TABLE=1 yields two orders: three beds and three tables.
The door target creates no order, but DOOR>=2 remains part of the complete
original goal. If all targets are met, the historical assessment reports
`status="already_satisfied"` with no original effect plan, insertion keys,
archive or native effect, and no workforce-prerequisite proof. A separate
`no_work_stock_goal` retains every original minimum and the shared timing for
the read-only portfolio monitor described above. It starts without a temporal
sample or current proof. This also holds with `assign_labor=true`: an all-met
request neither assigns labor nor requires ConfigureLabor authority. If any positive deficit exceeds its
selected limit or any required sizing evidence is unavailable, the whole proposal
refuses. Matching production jobs and unknown reaction output retain the
single-target policy; no pending output is credited to stock.

### Review each original order without changing the target set

The result's `stock_targets` object has schema `dfmcp.stock-targets/1`, a common
`baseline_anchor`, source digest/generation/counters, assessment witness and a
bounded `targets` array. Every requested row survives, including a row with
`amount=0` and `order_step_id=null`. Positive deficits receive deterministic
original StepIds starting at zero for existing workers, or at one after the
explicit assignment at StepId zero. Each is a finite inventory-increase objective
with the qualified original baseline, while the complete parent separately
retains all requested minima. The strict `Inventory targets/1` archive marker
binds the existing-worker request; `Inventory targets/2` binds the assignment
action and complete original citizen guards as well. Each identity is sealed
before deriving any original intent or step key. Recovery validates the full
original layout and the same version; it cannot reinterpret one mode as the other.

The shared `labor_assignment_requested` flag records the explicit opt-in.
`labor_assignment_planned` is true only when a positive vector includes the
assignment; a met row retains the request flag but never claims its own labor
action or order. The complete request has at most five steps: one assignment
and four orders. Current ConfigureLabor and ConfigureProduction authority and
the full action budget are required for a positive assignment plan.

With `assign_labor=true`, review and confirm the original labor step first.
Its verified receipt releases the order dependencies. It does not supply current
labor truth, certify inventory, or bypass the unchanged census and queue checks.

Prepare and confirm each positive original order through the existing
`kind="step"` and paired-seal workflow. Use the returned actual StepIds rather
than positions in the target array: already-met rows have no action. A native
receipt for one insertion does not confirm the next order, and Wait does not
dispatch it.

Before every insertion, a fresh independently qualified census must still match
the exact original source and paused tick. The native manager queue must contain
all and only the receipt-backed prefix of earlier original insertions.
The first order therefore requires an empty queue; later orders permit only
those exact prior original Created orders. Arbitrary queue rows cannot be treated
as harmless because protocol 1.10 does not classify their recipes or remaining
output. Inspecting prefix receipts preserves the next order's separate native
preparation. The checks repeat at the existing native evidence boundaries,
including after the durable dispatch marker. Drift refuses under the original
identity; it never resizes an amount or substitutes a replacement key.

### Prove the whole requested stock set

For a portfolio with positive deficits, after all insertions settle, Wait
samples the full original portfolio, even when only one target needed an order.
A coherent current parent includes current
labor, every original leaf and every requested inventory minimum under the same
paused source bracket. Its sorted `inventory_requirements` rows contain
`item_type`, `minimum_stack_units`, independently qualified
`observed_stack_units` or null, and `current_truth`. A missing grant or
incomplete census gives Unknown, not zero. The historical planning counts do
not supply current evidence.

The parent also reports `parent_stability`: the original cadence, deadline and
required sample count, accepted samples, first candidate tick, fulfillment tick,
latest cohort tick, status and proof at the current anchor. A new original
all-target streak must meet the unchanged cadence and stability together.
For example, with two required samples, an achieved bed leaf cannot complete
the parent on a single good door sample after doors were missing in the preceding
cohort. Repeated reads at one tick do not advance the streak. False, Unknown,
failed acquisition and failed publication interrupt an unfinished streak.

Once the complete cohort has achieved stability within the original deadline,
that achievement remains process-local history. Current proof still requires
every current requirement to be True. Later stock loss withdraws current proof;
a later coherent True cohort can re-establish it, including after the original
deadline, because the original timed achievement already occurred. Restart
restores neither that complete-parent achievement nor unfinished continuity from
the separate leaf histories. It needs new full-cohort samples within the
unchanged deadline; the source explicitly reports `restored_from_history=false`.

Separately configured and confirmed order/inventory clocks can finish the
remaining parent stability interval when the selected leaf has already
fulfilled. That allowance requires a fresh True complete parent, an unfinished
parent streak and remaining time before the original deadline. It adds no clock
authority or automatic advancement; successful owned runs preserve unfinished
continuity and failures withdraw it. Native clock receipts still do not prove
inventory, parent completion or the current pause state. Preparing a clock can
withdraw the full current cohort while retaining a freshly qualified selected
parent. Its `parent_stability_pending` diagnostic keeps the separate clock review
reachable when more complete-parent samples are required; this Boolean supplies
no whole-goal proof or new authority.

### Retain original recovery and complete target diagnostics

The existing original archive, frontier and per-order histories retain exact
targets, finite amounts and original keys. The stock-vector policy is rebuilt
from the sealed archive; it introduces no private sidecar and requires no native
credential for Offline recovery. An uncertain insertion must reconcile its
original key. Reopening does not create a local review or dispatch permit.

Compact/error/overflow responses retain every requested target and its actual
StepId or no-action status, while withdrawing current proof and reviews. The
Agent Turn briefing reports the complete inventory findings and parent stability
when a coherent current cohort exists. A missing target row, inconsistent minimum
or incomplete temporal proof cannot become a successful whole-goal claim.

These remain finite furniture stock goals. Counts include all observed matching
type/stack units; they do not establish material, usability, availability for
placement, production attribution or native recipe feasibility. Existing
single-target assignment behavior and all other original request identities
remain unchanged.

## Inspect observed production conditions and declared inventory

After an original exists and Wait successfully publishes a joined goal sample, Query and
Explain expose `production_inspection_source`. Its `anchor` and `source_digest`
identify the exact selected operations projection collected with that goal.
This descriptor uses `scope="captured_operations"` and the actual selected
original `order_step_id`, distinct from the pre-plan read described above.
The enclosing labor/order or portfolio anchor remains separately named
`parent_anchor`. Entity IDs, generations and query continuations belong to the
selected projection.

Call `fortress_query` with the session ID and an optional `request` string
containing one closed `dfmcp.query/1` envelope. The descriptor supplies ready
`diagnosis_request` and `inventory_totals_request` handles, including the correct
`expected_anchor`. For a portfolio,
`order_step_id` optionally selects the exact original leaf. A leaf is inspectable
only when its source matches the current selected sample or an exact member of
the current complete portfolio cohort. A different leaf's same-tick observation
is insufficient.

For example, a diagnosis request without the optional expected anchor is:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "production_diagnosis",
    "limit": 4
  }
}
```

The `production_inspection` result reuses the existing complete-row diagnosis
renderer. It can report suspended jobs, absent worker assignments, unfinished
holder buildings, unattached input filters, direct and inherited item flags,
and shared or zero-sized attachments. Job and holder filters use exact canonical
`entity_id` and `generation` handles. Its inspection and relationship requests can
be passed back to the same Query tool.

These are observed conditions in the complete captured operations roster.
operations/1.3 supplies no job-to-manager-order provenance, workshop subtype,
full native recipe requirements, path access or labor-eligibility proof.
The result explicitly carries `attribution="not_order_attributed"`. It neither
identifies a proven causal blocker for the selected order nor changes the
original goal's proof, deadline, plan or clock authority.

### Evaluate stock and production predicates before acting

Both pre-plan and selected-goal inspection accept `condition_evaluation` and
`item_quantity`. They use the exact retained operations capture named by
`production_inspection_source.anchor`, including through the staged Workshop
and native resource-project parents. Copy that complete public anchor into
`expected_anchor` and send the envelope as the existing Query `request` string.
The same current source ownership, read authority and complete-output limits
apply. Query acquires no new native observation and creates no monitor or effect.

For example, inspect whether the selected capture has at least seven BED stack
units, with an observed suspended job as a separate failure condition:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "condition_evaluation",
    "condition": {
      "op": "item_quantity",
      "scope": "observed_projection",
      "quantity_unit": "stack_units",
      "predicate": {
        "op": "field", "field": "type_key", "comparison": "eq",
        "value": {"type": "text", "value": "BED"}
      },
      "comparison": "ge",
      "value": 7
    },
    "failure_condition": {
      "op": "entity_count", "scope": "observed_projection", "kind": "job",
      "predicate": {
        "op": "field", "field": "suspended", "comparison": "eq",
        "value": {"type": "bool", "value": true}
      },
      "comparison": "ge",
      "value": 1
    }
  }
}
```

The failure predicate is optional and caller-defined. The example does not
establish that any suspended job belongs to the original production order.
Conditions share the existing native watch predicate grammar, including exact
generation-bound fields, projected entity counts, item quantities, pause/tick
tests and Boolean composition. This is stateless preflight: `key`, watch IDs,
deadlines, stability requirements and continuation fields are refused.

`evaluation` reports separate success and failure truth values, deciding facts
and one of `condition_met`, `condition_not_met`, `blocked_unknown`,
`failure_condition_met` or `invalidated_reference`. A stale named generation
invalidates the reference even inside a decisive Boolean alternative. A True
failure predicate takes precedence over success; an Unknown success or failure
predicate cannot become an eligible success sample. Missing or unavailable
evidence remains Unknown under negation.

To inspect the quantities behind a predicate, use the same selection separately:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "item_quantity",
    "scope": "observed_projection",
    "quantity_unit": "stack_units",
    "predicate": {
      "op": "field", "field": "type_key", "comparison": "eq",
      "value": {"type": "text", "value": "BED"}
    }
  }
}
```

`quantity.quantity_min` is the established lower bound. `quantity_max` is the
upper bound, or null when a relevant quantity is unavailable. For example, five
known matching units plus nine units with uncertain membership gives bounds
five through fourteen; an additional matching stack of unknown size removes
the established upper bound. `quantity_exact`, unknown membership/quantity
counts and bounded examples explain that distinction. Two item records can
contain fourteen stack units. An unavailable size never becomes zero. A
quantity predicate can establish a threshold already entailed by its lower
bound, while preserving the uncertain quantities in its evidence.

The native evaluator accepts consistently Known DFHack facts with a nonzero
source digest at the selected capture's exact game tick. It does not promote
stale, inferred, replayed or contradictory facts. Counts describe the selected
observed projection; even an exact zero establishes no complete-world absence.
Raw stack quantities prove neither usable supply nor material eligibility,
reservations, production attribution or native recipe feasibility.

Each result retains the host's public `anchor` with `tick` and adds
`evidence_anchor` with the shared evaluator's canonical `game_tick` field.
Both name the same fortress, cursor, tick and state hash. `evidence_digest`
continues to hash the canonical `evidence_anchor` together with the unchanged
predicate/quantity evidence; it is never recomputed against a renamed public
anchor. Native shared-query consumers keep their existing digest contract.
The complete evidence and additional anchor must fit the existing 4096-token
inner allowance and final Agent Turn bounds; no partial predicate or quantity
result is published.

The results explicitly retain `native_captures=0`, `watch_registered=false`
and `watch_evaluated=false`. Condition preflight evaluates no deadline or
stability interval and establishes no watch completion. Even
`eligible_success_sample=true` does not add a sample to a retained goal.
`original_goal_evidence`, `mutation_authority` and `commit_compatible` remain
false. Original Plan, Prepare, Commit and goal Wait independently acquire and
qualify their required evidence. Source withdrawal or restart still requires a
new explicit production Observe before planning, or a successful goal Wait
afterward.

### Assign captured furniture to room slots

Use `furniture_allocation` before planning or after an original-goal Wait
publishes a current operations source. Copy the complete
`production_inspection_source.anchor` into the envelope's `expected_anchor`.
In that envelope, supply the room's slot names, kinds and target coordinates.

```json
{
  "kind": "furniture_allocation",
  "slots": [
    {"name": "bed", "kind": "bed", "target": [20, 22, 4]},
    {"name": "chair", "kind": "chair", "target": [21, 22, 4]}
  ]
}
```

The server reads the world folder and site from the capture. A portable request
can include those fields as additional identity checks. Each assigned slot
receives a distinct eligible ground item on its target level. A successful
response includes the item IDs, assignment evidence and a furniture plan for
separate placement review. If the available furniture cannot cover every slot,
the response names the shortage and omits the plan. Both outcomes describe the
captured inventory. Placement, path access, and attribution to the original
production order require separate evidence.

### Analyze shared inputs and compare declared production models

Both pre-plan and selected-goal inspection accept `production_chain` and
`production_chain_compare` through the existing Query tool. They operate on the
exact advertised captured source and create no native reads or effects.

For example, a caller-declared model can ask for two beds, three doors and four
remaining wood stack units:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "production_chain",
    "quantity_unit": "stack_units",
    "resources": [
      {"key": "wood", "item_types": ["WOOD"]},
      {"key": "bed", "item_types": ["BED"]},
      {"key": "door", "item_types": ["DOOR"]}
    ],
    "quotas": [
      {"resource": "bed", "minimum_stock": 2},
      {"resource": "door", "minimum_stock": 3},
      {"resource": "wood", "minimum_stock": 4}
    ],
    "recipes": [
      {
        "output": "bed", "output_batch_size": 1,
        "inputs": [{"resource": "wood", "units": 1}],
        "job_token": "DeclaredBed",
        "workshop": {"kind": "workshop", "type_key": "DeclaredCarpenters"}
      },
      {
        "output": "door", "output_batch_size": 1,
        "inputs": [{"resource": "wood", "units": 1}],
        "job_token": "DeclaredDoor",
        "workshop": {"kind": "workshop", "type_key": "DeclaredCarpenters"}
      }
    ],
    "limit": 8
  }
}
```

Use the actual `production_inspection_source.anchor` as `expected_anchor` when
binding the request explicitly, and serialize the envelope as Query's `request`
string. This model jointly accounts for eligible captured stock and all declared
consumption. With no eligible beds or doors, it requires nine eligible wood units;
the four-unit wood quota means final stock after the hypothetical consumption.

For comparison, set `kind="production_chain_compare"` and replace `recipes` with
`candidates`, each containing a distinct `key` and its declared `recipes`. All
alternatives share the same resources, quotas and original capture. The result
reports feasible alternatives and nondominated shortage vectors without claiming
that one scalar score proves a globally optimal plan. Both query forms use bounded
whole-row pages; continuations retain the exact source, session and complete model.
Refresh invalidates old continuations even when the caller supplies the new anchor.

These recipes are explicit caller assumptions. The queries do not certify native
ingredient costs, workshop subtype, labor, routes, queue capacity or future
completion. Their conservative eligible-stock model also differs from the native
stock-target mode's established count of all matching observed stack units. A
model result is not an executable original or dispatch permission. Actual Plan,
the optional input-supply prerequisite, Prepare and Commit acquire and qualify
their own required sources.

### Count the complete captured stock

Copy `production_inspection_source.inventory_totals_request` into the Query
request to obtain item records and stack-unit totals by `type_key`. The same
handle is available before original planning and after a successful original-goal
Wait. It names the source's exact public `anchor`, so the result stays attached to
the operations census the caller inspected. Query uses the retained source and
performs the existing current-authority and whole-source budget checks.

The ready request has this query body:

```json
{
  "kind": "aggregate",
  "kinds": ["item"],
  "group_by": {"kind": "field", "field": "type_key"},
  "metrics": [
    {"name": "stack_units", "field": "stack_size", "numeric_type": "u64"}
  ],
  "max_groups": 32
}
```

Each `groups` entry contains its typed `key`, a `count` of matching item records,
and `metrics.stack_units`. The metric reports numeric samples and excluded
values, source categories, exact decimal-string `sum`, `minimum` and `maximum`,
and an exact rational `mean`. Record counts and stack quantities are separate:
three WOOD records with stack sizes 1, 7 and 99 produce `count=3` and `sum="107"`.
If the first record is rotten and the last removed, the conservative inventory
allocator can still expose only seven eligible units from the same source.

The descriptor labels these totals with
`inventory_totals_semantics="observed_stock_not_usable_supply"`. The report repeats
that value as `stock_semantics`, with `eligibility="not_assessed"`,
`reservation_created=false` and `original_goal_evidence=false`. This is an inferred
summary of recorded quantities. Access, usable materials, native recipe
feasibility, and production attribution remain separate questions. A large
captured total cannot establish completion of the original goal or replace the
fresh baseline required by an inventory-increase Plan.

Use the existing typed `where` filter to select a narrower total. For example,
this filter selects BED records:

```json
{
  "op": "compare",
  "field": "type_key",
  "comparison": "eq",
  "value": {"type": "text", "value": "BED"}
}
```

Omit `group_by` to obtain one total for that selection. The `selection` object
distinguishes `matched`, `excluded_false` and `excluded_unknown`; a missing or
unavailable field remains Unknown even under negation. An empty selection still
has one all-group with `count=0`, but its `sum`, `minimum`, `maximum` and `mean`
are null when there are no numeric samples. Check sample and exclusion counts
before interpreting a total. `coverage.absence_proven` remains false.

`max_groups` defaults to 32 and accepts 1–128; at most 16 uniquely named metrics
are accepted. Metric numeric types are `u64`, `i64` or `fixed`; fixed metrics
require an explicit scale, while integer metrics omit it. Exceeding the group
bound refuses the complete result, so raise the bound within its limit or narrow
the filter before requesting a new source. Aggregate has no `limit` or
continuation fields and never publishes partial totals. A refused aggregate
withdraws all current inspection handles: acquire another explicit production
Observe before planning, or another successful original-goal Wait afterward.

The `inventory_plan` query allocates caller-declared stack-unit requirements
against conservatively eligible observed inventory. For example:

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "inventory_plan",
    "quantity_unit": "stack_units",
    "demands": [
      {"key": "first_batch", "units": 4, "item_types": ["WOOD"]},
      {"key": "second_batch", "units": 4, "item_types": ["WOOD"]}
    ],
    "limit": 4
  }
}
```

The existing joint allocation solver prevents the same stack units from serving
both demands and reports a shortage certificate when the joint requirements
cannot be met. Demand names and quantities are supplied by the caller; they are
not inferred native recipe costs. This query creates no reservation, mutation
permit or commit-compatible artifact.

`entities`, `inspect`, `traverse` and `dependencies` provide canonical drilldown
over the same source. Unknown envelope/query fields, unsupported kinds,
mismatched expected anchors, stale generations and continuations from a different
source/session are refused by the existing query engines. The entire source
must fit the entity and byte-work budgets. Inner query output is capped at the
smaller of the negotiated allowance and 4096 tokens; the complete Agent Turn
still has to fit the host's final response bounds. Pages retain complete rows
and their original continuation; an oversized final packet is refused.

Inspection of an original goal performs current authority, operator-pin and private-custody checks
before and after analysis. It does not contact native sources or advance time.
A failed call, new goal observation, owned clock run or restart withdraws the
current inspection source. Offline recovery restores no operations snapshot;
a new successful Wait is required. While an original goal is pending and this
source is available, Agent Turn guidance offers diagnosis before another bounded
run. A diagnostic summary is never goal-completion evidence.

## One original production portfolio

Use `kind="portfolio"` to configure the shared labor once and retain several
independent furniture goals in the same original plan. Use
`kind="existing_labor_portfolio"` when the selected citizens already have the
labor enabled. Both accept one to four distinct recipes and normalize them by
recipe name. The existing single-order requests retain their original identities.
Neither portfolio adds native order conditions, workshop construction or
material procurement.

```json
{
  "kind": "portfolio",
  "expected_observation": "<observation.seal>",
  "units": ["43"],
  "labor": "CARPENTER",
  "enabled": true,
  "orders": [
    {"recipe": "wooden_bed", "amount": 4},
    {"recipe": "wooden_door", "amount": 2},
    {
      "recipe": "wooden_table",
      "amount": 2,
      "objective": {
        "kind": "observed_inventory_minimum",
        "item_type": "TABLE",
        "minimum_stack_units": 2
      }
    }
  ],
  "deadline_tick": 300,
  "poll_interval_ticks": 5,
  "stable_samples": 2
}
```

Use a citizen and supported labor from the actual observation choices. Every
amount is between 1 and 100. An optional objective belongs to its own leaf and
must match that recipe; omitted objectives require that leaf's exact retained
order to finish. The portfolio has a separate request identity. All normalized
orders, objectives, citizens, labor and timing fields bind it; reordering the
input cannot create another original key. The whole parent terminal retains the
labor requirements and every requested production goal.

### Use existing workers for the entire portfolio

An existing-labor portfolio takes the same `orders` array, original timing and
observed citizen selection, with `kind="existing_labor_portfolio"` and no
`enabled` field:

```json
{
  "kind": "existing_labor_portfolio",
  "expected_observation": "<latest observation.seal>",
  "units": ["<eligible_enabled_ids from the observed labor option>"],
  "labor": "CARPENTER",
  "orders": [
    {"recipe": "wooden_bed", "amount": 4},
    {"recipe": "wooden_door", "amount": 2},
    {
      "recipe": "wooden_table",
      "amount": 2,
      "objective": {
        "kind": "observed_inventory_minimum",
        "item_type": "TABLE",
        "minimum_stack_units": 2
      }
    }
  ],
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

The compiler qualifies the selected subset from the latest retained native
workforce capture. One complete positive requirement seals their canonical IDs,
historical figure IDs, eligibility and enabled labor into the parent. Every
order rechecks that requirement before native preparation and after its durable
dispatch marker. A fulfilled earlier order or another order's review cannot
replace those current checks. No labor assignment, assignment receipt or order
dependency is created. The request's separate identity domain binds every
normalized leaf and the complete prerequisite; a one-order portfolio remains
distinct from the existing single `existing_labor` request.

| Original request | Assignment | Actual original order StepIds | First private storage slot |
| --- | --- | --- | --- |
| `portfolio` | StepId 0, with a real verified receipt | 1 through N; each depends on StepId 0 | First order, StepId 1 |
| `existing_labor_portfolio` | None; current observed prerequisite | 0 through N−1; no dependencies | First order, StepId 0 |

The adapter and MCP host share one validated production layout. Original StepIds
remain the selectors and idempotency identities; a separate zero-based order
ordinal chooses the fixed custody slots. The maximum remains four order leaves
and 32 selected citizens. The same coherent cohort, independent clock authority,
original stability and exact recovery rules below apply to both layouts.

Plan `kind="step"` and confirm each returned original review in sequence, as for
the single-order request. An uncertain insertion blocks subsequent work until
Wait reconciles that original key. It never recreates already inserted leaves
or replaces the complete original plan.

### Publish the first portfolio after a pre-plan restart

A standalone `labor-order` owner, or the production child of
`workshop-production`, can reopen its native custodians before any original
effect plan exists and then publish its first multi-order portfolio with either
or both configured clock families. This applies to `portfolio`,
`existing_labor_portfolio` and the positive order leaves of `stock_targets`.
The original StepIds and request identities retain their existing meanings.

Retain the native custody IDs and every configured prerequisite checkpoint.
Reopen all child configurations with `initialize=false`, pin the retained first
clock journal IDs in both combined and order configurations, and leave original
`recovery` absent only when no original has been published. For the staged
profile, also retain the complete workflow checkpoint and exact Workshop
handoff. Obtain a fresh production observation before requesting the first plan.

Before writing the original archive or frontier, the ordinary compiler retains
a process-local publication witness binding the complete original digest and
anchor, compiling session and request, original order StepIds and exact clock
identities. Creating additional clock owners requires Control mode, current
`ControlClock` authority at the retained authority floor, and each configured
family's independent opening and current permission. Permission for one clock
cannot supply permission for the other. Every additional fixed clock path must
still be absent; a pre-existing slot or missing authority refuses before original
publication.

Only that same first publication can exclusively create the additional headers
after the original archive and frontier exist. The existing first clock owners
are retained unchanged. A one-order portfolio reuses them and needs no additional
clock-creation authority. Publishing a portfolio prepares no native effect,
commits no order or labor change and advances no game time; subsequent effects
and clock runs still require their separate reviews and confirmations.

The ordinary witness is never serialized or reconstructed by recovery.
The fixed resource-project profile retains its separate acknowledged production
intent and parent ACK requirement; neither route borrows the other's permission.
If a failure occurs after publication has begun, partial custody is retained and
that owner cannot plan another original. Complete-original recovery still
requires every retained clock ID and file, including inactive slots. Missing,
corrupt, substituted or omitted original custody is refused without recreation
or repair.

The existing Runtime/native-TCP publication campaign contains eleven additional
ordinary-host scenarios for this boundary, including a production child with an
imported Workshop prerequisite. They are authored regression sources and remain
unexecuted for this change; they do not establish full staged-profile execution,
native-plugin qualification or production admission.

### Observe and advance the original leaves

Portfolio Wait initializes or replays at most one missing goal history, then
samples one original order per bounded call. A complete portfolio cohort uses a
single paused all-order progress bracket around those samples. All leaves must
agree on the exact current operations/inventory capture, workforce capture,
source generations and paused tick. A changed leaf or source refuses the whole
join. `portfolio.sampled_orders` reports progress through the current cohort.
`current_parent_goal.scope="complete_original_production_portfolio"` is published
only after all original leaves join. Its `selected_anchors` preserve each leaf's
separately qualified source anchor and original StepId. The top-level and Agent
Turn `original_goal_proven` require every original temporal obligation and
current labor requirement to hold together.

Each exact selected review owns its own sequential source cursor and durable
history. The parent has a separate monotonically increasing publication cursor.
Observing another leaf cannot create a fictitious observation gap or advance
this leaf's stability. A successful bounded clock withdraws every current
certificate while retaining each unfinished streak; a fresh complete cohort at
the next eligible tick can advance all original streaks. Failed observations,
failed response publication and restart still interrupt unfinished stability.
No deadline, cadence or required sample count is renewed. Repeated same-tick
reads cannot supply another temporal sample.

Use Query with `order_step_id` to select an original leaf and inspect its exact
retained clock seals. For portfolios, every Plan `kind="run"` or
`kind="inventory_run"` request and every Commit/Cancel with either clock scope
must include that original `order_step_id`. The first order is StepId 1 for
`portfolio` and StepId 0 for `existing_labor_portfolio`; a native manager-order
ID is not a selector. Non-portfolio single-order sessions reject selectors.
For example, a reviewed order-clock request adds `"order_step_id":2` to the run
request below, and its confirmation adds `order_step_id=2` beside `scope="run"`.
The separate run and inventory authority requirements remain unchanged. Any
pending or uncertain clock in any leaf blocks another clock's dispatch.
Guidance selects an inactive leaf that owns retained prepared work before
suggesting a new run. Clock advancement reports all retained portfolio clocks.

### Retain the complete portfolio recovery

The response adds ordered `recovery.portfolio` entries for every original
StepId, each containing `goal_history_present`, `clock_journal_id` and
`inventory_clock_journal_id`. Preserve the complete array. The legacy top-level
history/clock fields always mirror the first order's storage slot, regardless of
its actual StepId or the current selection.
The first leaf keeps the existing filenames. Further histories are
`goal-2.history` through `goal-4.history` in the parent directory. Additional
clock files are `portfolio-2-clock.journal` and
`portfolio-2-inventory-clock.journal` through the corresponding fourth-slot files
in the order directory. Each initialized slot has its own journal identity.
These are fixed host paths, never tool arguments.
Recovery retains every actual original order StepId in canonical order. The
host compares the full array with the sealed original layout before opening
additional child slots; shifting zero-based IDs into the legacy range refuses.
The old assignment layout keeps every existing private filename and journal
identity. Existing-labor portfolios keep the workforce owner as the same empty
read custodian, including after uncertain order insertion and reopening.

Reopening verifies every original selected association and configured clock
journal under the complete parent custody. Both clock families reuse only the
same immutable selected identity; they retain independent journals, authority
and review. Parent archive/identity reads share one prepaid allowance so the
four-leaf, two-clock-family shape fits the default public byte-work budget.
Missing, replaced, omitted or extra fixed custody refuses. Offline opening
performs no native contact or writes and restores no current proof or review.
Lost replies reconcile the original leaf/run key without another insertion or
unpause. A partial cohort is process-local and never restored from history.

## Advance the original production order with a reviewed clock

Clock control uses the existing `order-run/1.14` native owner and a separate
private `clock.journal` under the order custody directory. It applies after
all original effects settle, for either the default retained-order completion
goal or an explicitly selected inventory objective. The complete parent archive, selected StepId and native
key, paired review, Created receipt, allocation identity and predecessor custody
remain bound to every run. The original deadline, cadence and sampled stability
are unchanged.

To enable it, put the same closed object in the parent combined configuration
and the order child configuration:

```json
{"clock":{"generation":77}}
```

Here `77` is only an example; use the exact operator-pinned native clock
generation. Set `DFMCP_SEMANTIC_WORK_ORDER_ALLOW_CLOCK=1` and supply its separate
`DFMCP_SEMANTIC_WORK_ORDER_CLOCK_TOKEN`. Open Control mode with an explicit
`max_game_ticks` between 1 and 1200. The default is zero. Neither configuring nor
opening a clock advances game time, and a reconcile/offline owner cannot become
a control owner within its session.

After the original order is created, obtain `clock.original_paired_seal` from
the current response. Prepare through the existing Plan tool:

```json
{
  "kind": "run",
  "original_paired_seal": "<clock.original_paired_seal>",
  "game_ticks": 5,
  "wall_millis": 1000
}
```

Preparation acquires fresh joined labor and selected-goal evidence and a paused native
order capture. It refuses a completed original obligation, a retired/unlinked
order, expired original time, unresolved clock, replaced custody or missing
independent clock authority. Both native prepare and commit recheck the exact
original custody after the durable clock marker. A pending finite order can
advance toward completion. A retained validated, inactive order with zero
remaining work can advance the original unfinished sampled stability interval;
unexpected reactivation stops that run and does not prove the goal. For an
explicit inventory objective, the same owner can advance toward the requested
stock or finish sampled stability while the original native order remains eligible.

Review `clock.active_run`, then Commit with `scope="run"`, its `review_seal` in
`paired_seal`, and `confirmed=true`. That confirms only this bounded run. The
clock has at most 32 retained runs; each is limited by the session budget and
the remaining original deadline. A native stopping receipt is historical clock
evidence. Commit withdraws current goal proof, and a subsequent Wait must obtain
fresh coherent labor and selected-goal evidence before reporting success.

Lost replies retain the original run key. Wait queries that key without another
unpause. While the native owner may still be running, goal reads and new runs
remain blocked. A failed response or restart withdraws the process-local clock
review. Inspecting a historical Prepared record does not restore confirmation
authority; an explicit Plan must freshly review the exact retained interval.
`scope="run"` cancellation
uses current Query and clock authority and remains available after the original
goal deadline for the retained native safety pause.

For recovery, retain the returned parent `recovery.clock_journal_id`. Copy that
same identity into `clock.journal_id` in both parent and order child configurations,
set all `initialize` values to false, and supply the complete original parent
recovery reference. Missing, omitted or replaced clock custody refuses; recovery
never creates a replacement journal. Offline opening and inspection perform no
native contact and restore no current goal proof or local clock review.

The order clock requires the original native order to remain eligible. A
retired default-order goal remains unknown, and no clock receipt can turn its
disappearance into completion. The independent inventory clock below handles
unfinished sampled stability after normal engine retirement only when the
original request explicitly selected the inventory objective.

### Source-derived clock recommendations

Current combined-production responses publish `clock_guidance` with schema
`dfmcp.production-clock-guidance/1`. The Runtime derives it from the actual
original, native clock owners, current qualified goal and available authority.
The Agent Turn consumes that closed projection, retaining its exact original
digest, selected StepId, source anchor and request. It cannot reconstruct an
offer from a historical clock record or a compact recovery reference.

A `new_interval` offer supplies the full `run` or `inventory_run` Plan
request. Its positive tick count fits the session allowance, remaining original
deadline and native 1,200-tick limit; an already True goal uses at most the
original stability cadence. The entire interval must fit current independent
clock authority. New wall intervals use at most 5,000 ms within the opening
session ceiling. These are next-call proposals, not an extension of the
operation currently returning the response.

A `review_prepared` offer supplies the same request kind for the exact retained
Prepared interval, including its original seal and unchanged tick/wall bounds.
After lost or declined confirmation, a missing current sample produces a Wait
recommendation first. A later qualified sample can enable that exact re-review.
Explicit cancellation remains available, but the agent is not forced to cancel
a recoverable preparation merely to refresh its evidence. Existing current
reviews retain their separate Commit recommendation.

Both clock families remain independently controlled. A complete portfolio
cohort can cover its selected original leaf while preserving the leaf's
different source cursor. The selected row's complete goal must equal the
top-level selected goal, and every retained clock identity remains bound to its
original owner. Pending work on an inactive leaf directs Query to that actual
original StepId before another interval can be offered. Scalar inspection does
not invent a portfolio selector.

Blockers distinguish reconciliation or fresh sampling from inspection and
operator intervention. Zero tick allowance, missing independent authority,
an expired original, full retained history and an inventory-only False stock
goal cannot become repeated automatic clock plans. A valid source-backed
production diagnosis keeps its existing priority before a new interval.
Failed, offline, closed and overflow packets withdraw clock offers; retained
custody never restores them.

Querying advice performs no native operation or custody mutation. Plan can
prepare or re-review one bounded interval but does not commit it or advance
game time. Every unpause still requires its own current review and explicit
confirmation; current goal proof requires a later qualified observation.

## Finish original inventory stability after order retirement

The separate `run/1.13` owner can advance an already True original inventory goal
through its remaining stability interval. It retains the complete combined plan,
selected StepId/key, verified Created receipt and predecessor custody. It does
not require a present manager-order row or reinterpret inventory as output
attributed to that order. Both original effects must be settled, and fresh
qualified evidence must show the requested labor settings and selected inventory
predicate are True. Fulfilled, failed, cancelled or expired original obligations refuse
new runs; the original deadline and cadence are never renewed.

Configure the same independent source incarnation in the parent and order child:

```json
{"inventory_clock":{"generation":78}}
```

Use the actual operator-pinned generation, set
`DFMCP_SEMANTIC_WORK_ORDER_ALLOW_INVENTORY_CLOCK=1`, and provide
`DFMCP_SEMANTIC_WORK_ORDER_INVENTORY_CLOCK_TOKEN`. Open Control with an explicit
`max_game_ticks` between 1 and 1200. The native Run/1.13 protocol identifies a
source incarnation, not a named fortress lineage. Its native authority is issued
independently; canonical fortress grants are never converted into native scope.

First call Wait to acquire the current original labor-and-inventory sample.
When both are True and the selected stability requirement is unfinished, Plan:

```json
{
  "kind": "inventory_run",
  "original_paired_seal": "<inventory_clock.original_paired_seal>",
  "game_ticks": 5,
  "wall_millis": 1000
}
```

The native observation must match that sample's tick. Before each native prepare
or commit, the host rechecks exact original custody and obtains a complete fresh
joined labor/inventory sample **after** the durable clock marker. Changed labor,
insufficient or unqualified inventory, a changed tick, revoked authority or
failed publication prevents the native effect. Re-reviewing an existing prepared
run also refreshes evidence; reading its journal alone never restores a review.

Review `inventory_clock.active_run`. Commit with `scope="inventory_run"`, that
run's `review_seal` in `paired_seal`, and `confirmed=true`. Each bounded run retains
the original deadline and has one unpause attempt. At most 64 runs are retained
by this owner. Commit immediately withdraws current selected and parent proof;
Wait must obtain fresh evidence after the run has settled before reporting
stability or complete-parent success. A same-tick sample does not advance the
stability count.

Both clock owners remain visible. A pending or unresolved run in either prevents
starting the other, and either unresolved owner blocks paused goal sampling.
Lost replies retain the original key for Wait reconciliation without another
unpause. Cancel with `scope="inventory_run"` requests that owner's safety pause
or retires its preparation; it needs Query and its independent clock authority,
including after the original goal deadline. It does not require current goal
truth or permission to plan another effect.

Retain `recovery.inventory_clock_journal_id` along with the complete original
recovery reference. On reopening, copy that exact ID into
`inventory_clock.journal_id` in both parent and child configurations and set all
`initialize` values to false. The existing order-child `inventory-clock.journal`
must be present and match. Offline opening reads retained custody without native
contact, current proof or restored confirmation. Missing, replaced or omitted
inventory clock custody refuses instead of creating a replacement.

The newer `.4.2` source exposes pre-plan advisory workforce choices; its current
test and live evidence remains explicit in `IMPLEMENTATION_STATUS.md`. BB's
earlier real-game trial used a separate operator scout. That scout does not
count as the MCP agent discovering a valid intent.

Before an original plan exists, Observe reads workforce/1.17 for at most
32 canonical citizens. Its default remains the first 32 in numeric order.
The optional `request` argument is a closed JSON string containing `units`,
`option_offset`, `existing_labor_offset` and/or the Boolean `include_production`.
The latter adds the pre-plan operations read described above; its default false
does not add native operations I/O. `units` selects 1–32 distinct canonical citizen IDs
from `observation.citizens`, encoded as nonzero decimal strings. IDs are
normalized numerically; duplicates, noncanonical spellings, unknown fields
and absent citizens are refused. Explicit selection makes citizens beyond the
default first 32 accessible without widening the native selection limit.

This additionally needs the operator's workforce read credential. It checks
the same paused tick, world, site, source generation and exact selected native
identities against the fresh complete canonical capsule.
`workforce_choices` carries its canonical anchor/seal, native capture witness,
source version/generation/sequence, automatic-professions state, labor schema,
selected citizen identity/eligibility and bounded `options`.

Each option identifies a labor and observed single-labor selected-only detail,
current `member_ids` and `labor_enabled_ids`, and advisory `enable_candidates`
and `disable_candidates`. Copy a canonical ID from the desired candidate list
to the original request's `units`, and the option's `labor` to its `labor` field.
Only eligible citizens needing the corresponding membership/labor change are
suggested. Ambiguous and multi-labor details are omitted; disabling is omitted
when another detail can keep granting that labor. Automatic professions must be
enabled. At most eight options appear, ordered by labor key. `option_offset`
defaults to zero and selects a window after all candidate checks and sorting.
It is bounded at 128 and must not exceed the current eligible option count.
An offset equal to that count returns an explicitly empty final page; a larger
offset is an error. Coverage states the available, returned and omitted option
counts, including omissions before and after the requested window.

For example, using canonical citizen IDs obtained from an earlier observation,
the existing Observe tool accepts:

```json
{
  "session_id": "<the current combined session ID>",
  "request": "{\"units\":[\"43\",\"252\"],\"option_offset\":8}"
}
```

The response records the normalized `selection_request`. When another window
exists, `next_observation_request` contains its offset and the exact resolved
canonical citizens. The Agent Turn also exposes that read as a structured
`fortress_observe` recommendation. Keeping those explicit identities prevents
a changed roster from silently replacing citizens with a new default first 32.

Every window acquires a new full canonical observation and native capture.
These are independent fresh observations: their pages cannot be combined into
one canonical snapshot. Use the latest successful response's observation seal
when planning. The default attachment retains its original version-one witness;
explicit selections or nonzero offsets use a version-two witness that also
binds normalized selectors and offset. `witness_version` makes that distinction
explicit. Neither witness grants mutation authority.

Coverage distinguishes the complete native capture from its partial public
projection and states unrepresented details and omitted citizens/options.
Empty results never establish absence outside the covered selection. With no
citizens, no native request occurs, the native work-detail domain and available
option count remain unknown, and no later-page request is offered.

These are observed attachments and derived candidates, not canonical mutation
preconditions or authority. Other recomputed labor effects remain unknown.
The original compiler still binds canonical identity, and existing native
preparation and commit independently re-observe and validate their full witness.
The citizen observation seal remains a citizen identity seal; the additional
choice witness separately binds that seal and native capture. Choices are
process-local, disappear after original planning, and are not restored from
historical custody. Query inspects them without acquiring another native read.
Any failed call bound to this session withdraws choices; another Observe is
needed to obtain them.
Within the session, consumed authorized observation ticks remain an explicit monotonic floor even
when the combined read fails, so retry cannot publish an older canonical tick.

The returned `frontier.all_applied` means both historical native effects were
proved at their respective boundaries. It does not mean current labor, produced
goods, workshop/material feasibility or the original terminal predicate is true.
`current_state_proven` remains false because the host does not prove the whole
world. `original_goal_proven` requires the separate qualified current-parent
sample described below; native receipts alone always leave it false.
After an original exists, default Observe reports retained original custody.
A nondefault selection, page or production-capture request is refused before native contact; the
host cannot acquire a replacement canonical world or rebase the original
anchor through these selectors.

## Monitor the original finite order's completion

When `objective` is omitted or null, Wait now monitors the completion predicate
already sealed into the original plan. The request identity, original steps,
idempotency keys and terminal predicate remain unchanged. After both native
effects settle, Wait starts the same durable `goal.history` machinery used by
explicit inventory objectives and samples the exact receipt-linked manager
order with the existing qualified progress and operations sources.

The `selected_order_goal` object has `kind="retained_order_completion"` and the
original `step_id`. Its canonical `order_entity_id` is derived from the original
order key; `required_order_state` exposes the exact required fields:

- `amount_total` equals the original requested finite amount.
- `amount_remaining` equals zero.
- `validated` is true and `active` is false.

All four fields must be qualified at the same sample. A still-outstanding order
makes the selected goal false. A missing or retired order leaves completion
unknown: disappearance, a Created receipt, and existing inventory cannot prove
this predicate. `disappearance_proves_completion` is always false. This goal
proves the observed retained order state, without attributing produced goods.

`current_truth`, `anchor`, `proven_at_anchor`, `first_satisfied_anchor` and
`history` have the same current-versus-historical meaning described below for
inventory goals. The original deadline, cadence and sampled stability apply;
repeated reads at one tick cannot complete advancing stability. Agent Turn
recommends Wait for a fresh joined sample and, when the separately authorized
order clock is configured, a bounded `kind="run"` preparation for the original
order. That review and explicit confirmation advance time toward completion or
the remaining stability interval within the unchanged deadline. Without clock
authority or a positive session game-tick budget, game-time progression must be
managed separately. The independent `inventory_run` clock continues to require
an explicitly selected original inventory objective.

The selected object alone keeps `original_goal_proven=false`. A fresh current
labor bracket can establish the whole parent under
`current_parent_goal.scope="complete_original_labor_and_order_goal"`, provided
the selected temporal requirement is also fulfilled. The other selected-goal
field is null: explicit inventory requests use `selected_inventory_goal`, while
default requests use `selected_order_goal`. Query, Explain, failure withdrawal
and offline recovery retain this distinction.

## Select and monitor an original inventory objective

Include an `objective` in the first closed request to ask whether the original
order step's requested inventory minimum is present. This minimum can already be
satisfied by preexisting stock. To require growth from a qualified original
census, select `observed_inventory_increase` as described below. For example:

```json
{
  "expected_observation": "<latest complete citizen observation seal>",
  "units": ["<selected canonical citizen ID>"],
  "labor": "CARPENTER",
  "enabled": true,
  "recipe": "wooden_bed",
  "amount": 1,
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2,
  "objective": {
    "kind": "observed_inventory_minimum",
    "item_type": "BED",
    "minimum_stack_units": 1
  }
}
```

Use the observed supported labor key, exact canonical IDs and a future deadline
for the actual fortress. BED/DOOR/TABLE/CHAIR must match the chosen wooden
furniture recipe, and `minimum_stack_units` must be 1–1,000,000. The minimum is
independent of the finite order amount. Unknown fields and mismatched types
refuse. This request has a distinct version-two identity; omitted or null
objectives preserve the previous request identity and predicates. An existing
plan cannot acquire or change an objective after preparation or retirement.

Compilation retains both original steps, their exact keys and dependency. The
order step's original postconditions and obligation use the inventory predicate.
The whole parent's terminal still contains both labor and inventory requirements.
Wait starts `goal.history` only after both original native effects are settled
and the exact insertion is verified. It reads complete qualified operations
inventory with the original progress source, using the original deadline,
cadence and stable-sample requirement. It does not derive a replacement plan or
an item subset from presentation examples.

The response's `selected_inventory_goal` separates current and historical proof:

| Field | Meaning |
|---|---|
| `scope`, `step_id` | The actual original order step within the complete parent. |
| `current_truth`, `anchor` | The selected inventory predicate at a complete published sample. |
| `proven_at_anchor` | That selected predicate satisfies its original temporal requirement at the sample. |
| `parent_terminal_truth` | Evaluation using only the selected inventory projection; the accompanying `parent_terminal_evidence_scope` states that current labor is not supplied here. |
| `first_satisfied_anchor` | First qualified selected achievement, retained across later consumption, failure and recovery. |
| `history` | Whether exact selected history exists, its retained size and whether it is fenced. |

The selected object keeps its own `original_goal_proven` false. Qualified inventory can be
true after the order retires even while receipt linkage or physical work is
unknown. Preexisting and unrelated matching stock counts. Material, usability,
new production and order attribution remain unproved. Inventory truth cannot
reconcile uncertain insertion, release another mutation or authorize redispatch.

Agent Turn recommends a bounded Wait while the selected temporal requirement is
unfinished. Additional stability
samples need separately managed game-time progress and coherent paused reads;
repeated reads at one tick cannot supply advancing samples. A failed call clears
current proof and unfinished continuity without extra I/O. The next admitted
sample persists that interruption; historical first achievement remains intact.

### Require growth above the original inventory

Every original request shape supports a separate
`observed_inventory_increase` objective: the ordinary assignment/order request,
`existing_labor`, and each leaf of `portfolio` or
`existing_labor_portfolio`. For a bed order, replace its objective with:

```json
{
  "kind": "observed_inventory_increase",
  "item_type": "BED",
  "increase_stack_units": 4
}
```

The increase is 1–1,000,000 observed stack units, independent of the requested
finite order amount. The type must match that leaf's furniture recipe. Baseline
quantities, targets, source witnesses, generations and counters are server-owned
and are rejected as request fields.

Before any original parent custody is published, the host acquires one complete
operations/1.3 census at the same paused tick as the retained canonical citizens.
The order family's independent source acceptance checks the exact world/site,
software and operations incarnation, complete Item coverage, and every required
type/stack source field. It qualifies the whole count, including a complete
empty roster; missing evidence cannot become zero. A portfolio resolves all
growth leaves against this single census. Default and minimum leaves retain
their existing predicates, and an original with no growth objective performs
no new baseline acquisition.

The resulting typed predicates seal each starting quantity and requested
increase together with the exact original canonical anchor, operations digest,
source generation and three allocation floors. A baseline of three beds plus
four requested stack units requires at least seven observed bed stack units.
A source, tick or allocation regression refuses both initial monitoring and
durable replay. The entire original parent still includes every requested
current labor prerequisite and every original production goal.

`selected_inventory_goal.kind` identifies the increase. The selected object
and portfolio leaf retain `baseline_stack_units`, `increase_stack_units`,
`target_stack_units`, `baseline_anchor`,
`baseline_source_digest`, `baseline_source_generation` and
`baseline_source_counters` (next job, building and item IDs, in that order).
The selected source anchor and complete-parent anchor keep their separate
identities. The normal current-truth, temporal proof, first-achievement and
labor-bracket rules apply without changing the original deadline or cadence.

Prepared plan IDs and step keys bind the full baseline; a later request cannot
change it or reinterpret the original as a minimum. Recovery loads its exact
typed predicate from `original.plan` and restores no current inventory or
parent certificate. It does not acquire a replacement baseline, introduce a new
custody file, or independently recount a retained raw baseline census. Existing
request modes keep their original identity bytes.

Both clocks recognize the increase. The order clock can advance its unfinished
goal while the exact original manager order remains eligible. The independent
inventory clock requires current qualified stock at or above the sealed target
and current labor to be True; it can then finish the original stability interval
after retirement. A clock receipt still supplies no inventory or parent proof,
and no run changes the baseline or permits another insertion.

Unchanged preexisting stock cannot satisfy a positive increase. The result
nevertheless measures net stock, including unrelated matching acquisitions and
items of any material or usability. It neither identifies newly created items
nor attributes output to the original order. Consumption can offset production
or reverse current truth after historical achievement. Retired order completion
remains Unknown.

## Prove the complete original parent

Each fresh goal Wait reads the selected citizens' current workforce state,
publishes the original selected order-completion or inventory sample, and reads the same workforce
state again. The workforce captures must agree exactly, including their source
incarnation, sequence, original citizen identities, labor schema and paused tick.
The selected goal and labor observations must also share the same fortress, restore
epoch and tick. Each source receives its own independently checked operator
policy. Historical Applied receipts establish custody and identity only.

`current_parent_goal` is a separate object containing `current_truth`,
`original_goal_proven`, a combined `anchor`, the original `selected_anchor`, and
the composite and workforce source digests. Its truth evaluates the unchanged
complete parent terminal. Its proof additionally requires the selected goal
obligation's original cadence and stability. The top-level `original_goal_proven`
and Agent Turn briefing reflect that same scoped result. The combined anchor has
its own state hash; the selected goal anchor remains distinct and visible.

The object's bounded `labor` array identifies the original selected citizens in
canonical ID order. Each row names `unit_id`, `labor`, `requested_enabled`,
`observed_enabled` and `current_truth`. The observed Boolean is exposed only when
the independent workforce evidence policy qualifies it; otherwise it is null and
the comparison is unknown. These rows share the parent's anchor and workforce
source digest. They do not claim complete-roster coverage or describe unselected
citizens. Agent Turn summarizes comparison counts and at most eight false or
unknown labor blockers, with an explicit omitted count and the full bounded
array available in `active_work.current_parent_goal`.

Current labor reversal makes the parent false even when the selected goal remains proved.
Missing qualified labor leaves it unknown. A changed capture during the bracket,
lost custody, revoked source policy or failed response publication withdraws both
current parent proof and the selected current sample. A proved parent stops
completion polling. If the selected goal is proved but current labor contradicts the
original goal, guidance exposes the contradiction without proposing another
dispatch under the already-used original keys.

Parent evidence is process-local and valid at its reported anchor. Query and
Explain inspect that retained sample without new native reads. Reopening starts
with `current_parent_goal=null` and `original_goal_proven=false`, even when durable
selected goal history records a first achievement. A fresh coherent Wait is required
to obtain parent proof again. No parent achievement is reconstructed from the
selected history. Completion still makes no causal claim that this order
produced any counted items, and no claim about material, usability or workshop
feasibility.

`parent_goal_observation_fenced=true` means a source/identity regression prevents
another parent acquisition in this process. It remains visible in compact error
and recovery output. Retain the original custody, inspect the failure and resolve
the source lineage before reopening; ordinary repeated Wait calls cannot clear
the fence.

## Recovery and failure

Retain all native journals and semantic associations in both child directories,
plus parent `original.plan`, `original.citizens`, `execution.journal` and
`goal.history` if selected goal monitoring has started. A configured original
Workshop prerequisite also retains its immutable parent `original.workshop` and
the exact donor `workshop.journal`/`workshop.ack` pair in their separate directory.
Persist the latest complete `recovery` object outside those files. It includes
the original plan/object/citizen digests and anchor, and frontier journal/head/
authority-tick-floor. The additive Boolean `goal_history_present` records
selected history; older recovery objects default to false. Preserve its latest
value even when opening or publication fails. On reopen set all three configurations to
`initialize=false`, supply that parent object, and retain the original child
native journal identities required by their existing configurations.
Configured workshop originals additionally retain the association digest and
complete consumed-source floor described above. Pre-plan refusals instead
return their separately witnessed `workshop_prerequisite.checkpoint` even when
`recovery` is still null. A restart before the first original can subsequently
publish that first portfolio under the request-bound creation rules above;
this does not permit a recovered original to recreate missing clock custody.

Offline opens retain historical custody without contacting DFHack. Reconcile
mode can consult the original keys under Query authority. Neither reconstructs
a process-local review or native dispatch permit. A resumed Control owner can
prepare an eligible Pending step or explicitly review an undispatched Prepared
original with `kind="review_prepared"` and its exact `original_plan_digest`.
That request freshly rechecks current authority, complete original/predecessor
custody and the original native capture before publishing a new paired seal.
It sends no new native Prepare RPC and changes no original key, native token,
expiry or deadline. An old seal remains unusable, and any possible prior dispatch
requires reconciliation instead. Lost custody, changed source or an inconsistent
native/frontier record refuses rather than inventing success or replacing a
journal. See [prepared recovery](COMBINED_PREPARED_RECOVERY.md).
An uncertain Offline response recommends `fortress_cancel` with
`scope="session"`: retain its recovery object, close that local owner, then reopen
in Reconcile mode with the operator's native configuration. Offline Wait only
inspects custody and cannot resolve live uncertainty. Closing does not cancel
or settle the native effect.

The parent archive and citizen identity are verified before and after each
child evidence refresh, including the order's post-dispatch-marker refresh.
Before first-step labor preparation, a separately prepaid canonical citizen
read primes the resolver under current Query/Observe authority and the same
shrinking deadline. It retains the exact original anchor and roster; it neither
revives a cached routing generation nor replaces the later native-capture checks.
The existing executor also verifies the predecessor's exact historical labor
receipt and native/semantic custody before permitting the dependent order.
Partial initial publication is retained and prevents another plan in that
owner; it is not repaired automatically. No native preparation or mutation has
occurred if initial publication has not reached the executor.

Errors withdraw local reviews. Recovery references preserve the newest known
frontier head and authority floor, but any copied frontier is explicitly stale.
Failure to publish a successful response does not erase a possible effect.
Reconcile the original key before deciding what is safe next.
Successful responses receive a final owned cancellation and wall-deadline check
after rendering. A failed final check discards that success, withdraws the
review and returns a failure with retained recovery; it does not undo a possible
native effect.
Before the original executor and frontier exist, lifecycle refusals cannot
dispatch a native effect. They report no dispatch and do not create a fictional
uncertain key requiring reconciliation. The caller can inspect and acquire its
canonical observation before compiling the original plan.
Query verifies the parent archive/identity and durable frontier. Native family
custody and effects are rechecked through their owners at preparation, commit
and reconciliation boundaries; Query is not a new native effect observation. Selected history replays under
newly reissued exact source policy and retained predecessor custody. Offline
replay retains first achievement and terminal history but restores neither
current inventory/parent proof nor unfinished stability. Recovery never renews the deadline or
reconstructs a native commit permit.

## Bounds and evidence

Each call admits at most 60 seconds, five original actions, zero game ticks by default and 32 GiB of
logical byte-work, defaulting to five seconds and 8 GiB. This accounts for
repeated bounded custody validation; it is not an eager memory allocation or
frame size. One shrinking deadline covers the nested work. Existing-history
replay can use the remaining configured allowance up to the existing 32 GiB
ceiling, so a larger caller allowance is not trapped behind the empty-history
initialization bound. A retried history opening through Wait publishes recovered
history first; the following Wait acquires a fresh sample under its own budget.
History size/event and source limits still apply; a large allowance is not a
promise that every possible sample history will fit. The host reserves
128 KiB for response publication and an additional 512 MiB for opening
inspection. Complete escaped response text is limited to 60,000 bytes; overflow
withdraws the local review and returns bounded recovery/uncertainty instead of
truncating JSON. Smaller output budgets refuse before I/O.

The optional Workshop owner prepays 200 MiB for bounded Offline import, 80 MiB
for each fresh qualification and 32 MiB for local custody verification from the
same shrinking allowance. The complete read reservation is made before token
access or native contact. With this prerequisite configured, read-only original
custody reserves at most 768 MiB per operation; native prepare, commit and cancel
delegation can reserve up to 2 GiB for repeated boundary checks. This distinction
lets a bounded Wait pay for reconciliation, history initialization and fresh
parent sampling from one unchanged public allowance. Owners without the optional
prerequisite keep the existing 512 MiB custody ceiling, and the native frontier
ceiling remains 2 GiB. Stock-target planning reserves 177 MiB for one complete
census, projection and qualification before native contact. Each fresh dispatch
check reserves 182 MiB for that census and a subsequent independent native queue
read. The queue must still match the original native observation and be empty.
A stock-target dispatch reserves up to 3,140 MiB of parent custody, covering six
such checks plus the existing 2 GiB prerequisite ceiling, within the unchanged
8 GiB default public allowance. Read-only goal and Offline custody retain their
earlier ceilings.
The vector `stock_targets` path prepays 225 MiB for its one complete census and
up to four independent target qualifications. Each fresh census/queue guard
reserves 230 MiB; six guards plus the existing 2 GiB parent ceiling require
3,428 MiB. Prior-order receipt inspection separately reserves 512 MiB per earlier
original order, at most three. These reservations share the same default 8 GiB
call allowance and shrinking wall deadline. The prefix must exactly match the
earlier original Created queue readback; arbitrary rows are not classified by
this receipt check. When every target is already met, Plan additionally reserves
64 MiB to retain the typed read-only portfolio watch. Each later foreground
portfolio sample prepays 243 MiB for the complete citizen/operations capture,
projection and qualification of up to four targets, plus 256 MiB for its
publication work. Each sample's full reservation occurs before source contact
and shares the same public allowance and shrinking deadline; sampling performs no effect or
game-tick charge.
When the manager prerequisite is configured, its owner uses the same 200 MiB
import, 80 MiB fresh-read and 32 MiB local-verification reservations. Read custody
can reserve 1,152 MiB and ordinary dispatch 2,304 MiB, accounting for both optional
donors together. With a four-target vector, dispatch custody can reserve
3,684 MiB for repeated prerequisite, census and queue checks. The existing 8 GiB
default public allowance covers this reservation plus the bounded prior-order
receipt inspections and frontier work. Configurations without manager policy
retain their previous ceilings. Receipt-only reconciliation and history opening
or replay reserve their two actual local custody verifications separately:
36 MiB per check for the original archive/identity plus 32 MiB for each configured
donor, at most 200 MiB per phase. The joined parent sample keeps its full allowance.
This lets lost-reply reconciliation open original goal history and publish a
fresh joined sample without repeatedly reserving the ten-check sample allowance.

These are logical work charges, not native frame sizes or eager allocations;
each immutable prerequisite association remains at most 64 KiB.

The machine description is
[`live_production_executor_v1.json`](../architecture/live_production_executor_v1.json),
under `development_mcp_host`. Standard workspace checks compile and exercise the
host. Injected-source and loopback-peer tests are component evidence, even when
they run the actual executable and real private stores. A source-bound actual
DFHack/game trial, clean full-source qualification and production admission
are separate evidence requirements. The registry and production runner map
remain unchanged.

### Selected workforce discovery increment (2026-11-05)

Source now includes canonical citizen selection, option paging, versioned
projection witnesses and fresh-read recommendations. The choices module has
13 component regressions; the actual CLI/stdio suite contains 14 scenarios,
including a two-citizen assignment using the 33rd roster citizen and a labor
option beyond the first eight, followed by its original dependent order.
Malformed selectors, unavailable identities, later-page range checks and
post-plan selection refusal retain the existing no-redispatch behavior.

These new cases and their integration were independently reviewed in source.
They were not executed: this editing session had no usable execution environment.
Compilation, rustfmt, focused and full tests, verification and qualification
remain pending for these bytes. Existing recorded game trials do not qualify
this increment, and bead `df-dfhack-bridge-plane-c-pic.4.2` remains in progress.
