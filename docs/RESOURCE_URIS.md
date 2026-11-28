# Resource URI consumers

The laboratory `dwarf-fortress-mcp serve` runtime exposes capability-checked
resources through the same modern MCP connection as its eleven tools. This
document records the implemented consumer surface for
`dfmcp-reality-wiring-proof-4bf.11`; the broader resource roadmap remains open.
These resources describe the laboratory reference world. They do not establish
live DFHack compatibility or authorize game mutations.

## Discovery and authority

Call `resources/templates/list` to discover
`df://session/{session_id}/{view}` and `df://doctor/{session_id}`. The session
template dispatches all views: the pinned transport router cannot register
multiple templates with overlapping `df://session/` prefixes. `resources/list`
alone is therefore not an enumeration of every instantiated view.

Open a session with `fortress_open_session`, then supply its exact returned
identifier in resource URIs. Possession of a URI is not authority. State reads
resolve a currently valid session, check its durable-owner fence, and authorize
the negotiated `observe` grant before resolving any world version. Historical
reads check expiry at the **current** world tick. Revoked, expired, or narrowly
scoped grants cannot gain whole-world access through an old hash. The resource
handler runs under the same session/shared-world lock as the semantic tools.

Resource inspection does not advance objective history, record adapter
observation events, consume semantic request IDs, retain another world version,
or publish durable custody. Replay and capabilities inspection use the same
current shared-world view and durable-owner fence. State pages use one wall
deadline through projection and escaped-response size accounting. Task resources
fetch their retained candidate without world/session locks, then reauthorize
Observe and render under the current owner-fenced view. Expiry or owner
replacement during the fetch refuses publication, including candidate errors.

Session views explicitly return private `ttlMs: 0` cache hints. This overrides
the pinned transport's default one-hour legacy promotion: current aliases,
grants, active work and historical/current continuity must be checked afresh.
Immutable source records do not make the surrounding authorization and
continuity metadata immutable.

## Implemented views

| URI after `df://session/{session_id}/` | Contents |
| --- | --- |
| `summary` | Bounded current snapshot summary |
| `capabilities` | The session's negotiated grants and version record; self-description only |
| `handoff` | Current resume packet with pending plan, open actions, obligations and resume protocol, inline when it fits or as the first bounded UTF-8 page |
| `handoff-{digest}~{offset}` | Next bytes of the exact resume packet under current Observe authority |
| `replay` | Exact CLI replay bundle, or its first bounded UTF-8 page when the whole response exceeds the negotiated output allowance |
| `replay-{digest}~{offset}` | Byte continuation for the exact SHA-256 replay document, checked against the current session transcript |
| `anchor` | Current source anchor and complete version tuple |
| `entity-{id}~{generation}~{anchor_digest}` | One Query-authorized entity at the exact current complete anchor, discovered through entity query rows |
| `tasks`, `tasks-{offset}` | Bounded modern task discovery |
| `task-{task_id}` | Original plan progress, cancellation drain, and final evidence |
| `task-{task_id}~evidence-{offset}` | Digest-checked UTF-8 pages of retained task evidence |
| `work` | Bounded live-action, carried-step and verified archived-disposition progress, independent of MCP Task opt-in |
| `work-{catalog_digest}~{offset}` | Continuation pinned to the complete retained progress catalog and current anchor |
| `action-{progress_digest}` | Exact retained action receipt or recovered original-step progress, with separate physical-work state |
| `obligation-{progress_digest}` | That step's original temporal requirements, last retained monitor status and next eligible observation tick |
| `state` | Current immutable-world manifest, including section counts and exact-version page URIs |
| `state-{state_hash}` | Manifest of precisely that retained world version |
| `state-{state_hash}~{section}~{offset}` | Bounded canonical records from precisely that retained version |
| `checkpoints` | Retained checkpoint IDs, exact retained labels, source anchors and inspection links |
| `checkpoints-{catalog_digest}~{offset}` | Bounded continuation of the exact checkpoint catalog |
| `checkpoint-{checkpoint_id}` | One exact retained checkpoint and a separately authorized restore request |
| `plans` | Pending and retained original prepared-plan catalog |
| `plans-{catalog_digest}~{offset}` | Continuation bound to the same complete catalog and current anchor |
| `plan-{plan_digest}~{object_digest}` | Exact original prepared-plan manifest |
| `plan-{plan_digest}~{object_digest}~steps~{offset}` | Bounded readable projections of original steps and proof requirements |
| `plan-{plan_digest}~{object_digest}~archive~{offset}` | Lossless bounded pages of the original typed plan archive |
| `goal-{plan_digest}` | Resolve one retained original goal to its exact source-pinned manifest |
| `goal-{plan_digest}~{source_digest}` | Original source identity, sealed anchor and retained historical achievement/restore custody |
| `goal-{plan_digest}~{source_digest}~source~{offset}` | Lossless bounded original request, summary and terminal-condition source pages |

When a handoff returns `dfmcp.handoff.page/1`, concatenate `part` from each
page in byte-offset order, following `next` until `complete` is true. The
SHA-256 `digest` covers the exact reassembled UTF-8 JSON, including its root
resource URI. A changed plan, grant, task or other change to the document can
invalidate outstanding links even at the same game tick. On `cursor_gap`,
restart at `handoff`. Every page checks current authority and the session
owner. The source must fit the session's byte allowance and each response must
fit the negotiated output allowance, including JSON escaping and envelope
overhead.

`df://doctor/{session_id}` returns the session's diagnostic bundle under its
negotiated `doctor` capability. State pages require `observe`, as do the existing
summary, anchor, handoff and replay reads. The capabilities view describes its
own valid session and grants no additional authority. Task views retain their
task/session ownership and capability checks.

Entity references require the current anchor, matching entity generation and
current negotiated `query` authority. Retained `state` pages instead use the
source hash and `observe` authority described below; they explicitly mark
historical continuity and cannot supply fresh mutation preconditions.

Replay resource reads leave the call log untouched. For a `dfmcp.replay.page/1`
response, follow `next`, concatenate `part` values in byte-offset order,
and check `total_bytes` and the SHA-256 `digest` of the UTF-8 bytes. The
result is the exact `dfmcp.replay.bundle/3` document for new recordings, or the
original `/1` or `/2` document for replayed legacy archives. All are accepted by
the replay CLI. Version 3 adds [explicit semantic result coverage](LAB_REPLAY_RESULTS.md).
The same read authority is required for each page. A changed
transcript gives `cursor_gap` and requires a fresh read of `replay`.
The full source still has to fit the session's record, byte and time budgets.

## Inspecting work without MCP Tasks

Read `df://session/{session_id}/work` to discover retained live receipts and
recovered original steps. The handoff resource also supplies this address as
`work_catalog`. Ordinary commits need no MCP Task opt-in to appear here. A
fresh agent can inspect ongoing excavation, deferred dependencies, historical
terminal receipts and recovered work without finding old action IDs in the
conversation or starting a background task.

The `dfmcp.lab-work-catalog/1` response orders rows by original plan digest,
step ID and exact progress digest. A row carries its original semantic plan
digest and typed archive object digest when available, the original step ID,
source kind, action kind, receipt/proof state and proof anchor, and a separate
`physical_work` record. Its `action` link resolves to
`dfmcp.lab-action-progress/1`. Temporal steps also have an `obligation` link
to `dfmcp.lab-obligation-progress/1`. Missing original custody remains explicit
as `original_unavailable`; the resource does not infer a missing obligation
specification from current game state. Contradictory retained originals refuse
with `corrupt_ledger`.

Read these distinct facts together:

| Field | Meaning |
| --- | --- |
| `proof_state`, `proof_terminal`, `proof_anchor` | Last retained action or recovered-step proof, at its own observation frontier |
| `physical_work.state`, `physical_work.observed_anchor`, `physical_work.current` | Physical work inspection, with explicit freshness relative to `current_anchor` |
| `physical_work.quiescent` | True or false when known; null when physical state is unknown |
| `obligation.monitor` | Last retained reference-runtime status, including stability streak, failure or fulfillment evidence |
| `obligation.next_observation_tick` | Next eligible sample of an active retained monitor; a scheduling hint, never a clock grant |
| `owner_session_id`, `owned_by_current_session` | Original goal ownership when known; shared-world visibility does not transfer ownership |
| `current_goal_truth` | Always `not_evaluated` by these resources |

A failed or verified proof can coexist with running physical work. A cancelled
deferred step can be terminal without ever having dispatched. Inspection does
not turn either situation into proof of current goal achievement or complete
fortress quiescence. Detail responses link the exact original plan and original
goal source for further inspection; effectful wait, cancellation and continuation
remain separately authorized semantic tool calls.

Recovered rows use `source: "recovered_original_step"` and `action_id: null`.
Their identity remains the original plan and step; recovery does not create a
replacement ActionId. Details distinguish retained proof, recovery, last monitor
observation and physical-work anchors. An unfinished obligation begins with its
post-recovery stability streak, preserving the original absolute deadline and
cadence. The archived frontier is not a positive observation. Reads neither
register nor observe monitors and never reset or advance their streaks.
Historical physical state remains explicitly noncurrent when the world has
advanced beyond its retained inspection anchor.

Completed recovered originals also retain independently readable action history
after their live handles and carried monitors are gone. Rows with
`source: "recovered_archived_disposition"` expose the already-verified atomic
step map, including terminal maps retained through compaction and repeated
reopening. `historical_only: true`, original proof anchors, recovery anchor and
custody digest identify that history. The consumer additionally matches the
exact typed original object captured during verification. Live receipts and
carried steps take precedence for the same original plan and step; an older
archived disposition cannot overwrite later recovered progress.

Archived physical work is always `not_resampled`, with null quiescence and
`current: false`, including historical `not_dispatched` records. Archived
temporal requirements remain inspectable, but no current monitor or eligible
sample tick is invented. The typed original-goal Explain step pages use the
same historical fallback. These reads never run a zero-tick wait to manufacture
proof or renew pursuit eligibility.

The ordinary recovery verifier does not capture a fresh action map for an
original that was already withdrawn or restore-abandoned before reopening.
Previously captured history can remain readable through a later in-memory
restore, while that original remains ineligible for selected waiting. On a
subsequent reopen, absent captured history is explicit: a
`recovered_archive_unavailable` row reports unavailable or unverifiable custody
and its error code, with unknown proof and no physical-quiescence claim. Legacy
missing atomic receipt maps remain unavailable as well; original goal
achievement cannot reconstruct them.

Catalog pages contain at most eight intact rows and shrink to the complete
escaped response allowance. Follow `next` until null; `complete` means the end
of this retained catalog, while `complete_catalog` additionally requires offset
zero. Continuation hashes bind every progress record, the inspecting session
and the complete current anchor. Detail hashes additionally bind all retained
receipt, monitor, recovery and physical-progress fields and the exact original
typed object. Cancelling a deferred step invalidates its old handle even if
the world anchor does not change. Any changed source or current anchor returns
`cursor_gap`; refresh `work` instead of joining two generations. Handles pin no
retention and confer no dispatch authority.

Every page and detail rechecks the durable-owner fence and current
whole-fortress Observe **and** Query grants before inspecting existence. Reads
charge the complete current world, retained source index, original typed plans,
steps, receipt evidence and monitor metadata even when returning a small page.
The negotiated record and byte budgets, a 16 MiB complete-source ceiling, and
one wall deadline apply through projection and full escaped-response accounting.
Oversized indivisible rows or details refuse instead of dropping evidence.
Resource reads create no observations, requests, task handles, goal achievements,
replay events or durable writes.

Coverage is limited to retained work visible in the authorized session view,
including peer-owned originals in a shared world. Uncommitted pending reviews,
untracked fortress work, collected receipts and current goal truth are outside
that boundary. An empty catalog does not prove absence of work in the fortress.

## Reading an immutable world

Read `df://session/{session_id}/state` first. Its
`dfmcp.lab-state-manifest/1` result supplies the exact source hash, source anchor,
complete `anchor_v2` tuple, and these four section links:

| Section | Records | Completeness boundary |
| --- | --- | --- |
| `entities` | Entities and their typed fields/presence states | Entity record membership in the retained laboratory snapshot |
| `relations` | Directed edges, endpoints, kind and typed fields/presence | Relation record membership in that same snapshot |
| `chunks` | Chunk coordinates, dimensions, terrain runs, overlays and hashes | Retained map chunks, not unseen map coverage |
| `events` | Event identity, tick, subject, summary and fields/presence | Retained event records, not an exhaustive history of the game |

For example, a manifest can point to
`df://session/{session_id}/state-{state_hash}~entities~0`. Read that URI and
follow the returned `next` URI until it is null. Every continuation carries
the **source** hash and the next record offset. Never substitute the current
hash partway through a traversal. The projected profile has its own
`profile_digest` and `projected_anchor`; neither is a history address.

The state page schema is `dfmcp.lab-state-page/1`. Pages reuse the existing
`research-full` canonical observation projection rather than introduce a
second record renderer. Unknown, unsupported, omitted, redacted and stale
fields retain explicit presence states. A retained compatibility value in an
unknown fact is not exposed as established evidence. Binary values retain the
projection's explicit length/omission representation.

Read `complete`, `complete_domain`, `absence_proven`, `truncated` and
`observation_coverage` together. `complete: true` means this page reached the
end of the section. `complete_domain: true` means this one page covers the
entire section from offset zero. A final nonzero-offset page cannot by itself
prove full-domain absence. A zero-record complete section proves absence only
within its named retained record domain. Manifest counts are navigation
metadata, not field-completeness or live-game proofs.

Each success includes an `agent_turn` anchored to the source version. If the
world has changed, `historical` is true, the current anchor is separate, and
continuity is `stale`. The records still come from the exact requested version;
they are not fresh action preconditions. Re-read current state before planning
an effect. Active-work coverage is explicitly omitted from a state page; use
the handoff reference to inspect it. Neither an empty active-work collection
nor a state page constitutes proof that no work is pending.

## Discovering and inspecting recovery points

A new or resumed laboratory session returns `checkpoint_catalog`, pointing to
`df://session/{session_id}/checkpoints`. Checkpoint creation also returns its
exact `resource_uri`. A fresh agent can therefore discover old checkpoint IDs
and retained labels without recovering them from the previous conversation.

The `dfmcp.lab-checkpoint-catalog/1` result lists retained checkpoints in
identifier order. Each row contains the exact 32-digit lowercase hexadecimal
`checkpoint_id`, original `label` when known, `content_digest`, original
`source_anchor` and complete source version tuple, detail `uri`, and immutable
`state` URI. An older unlabeled import reports a null label and
`label_status: "unavailable"`; it does not invent a historical name. An exact
empty label in the existing durable format remains a known empty label.
Imported labels describe the exact retained durable record; resource inspection
does not establish an independent history of metadata changes.

Follow `next` until it is null. Pages contain at most 25 intact rows and shrink
to the complete escaped response allowance. Their digest binds all checkpoint
metadata, the inspecting session and the current complete anchor. Creating
another checkpoint or changing the current world invalidates a continuation
with `cursor_gap`; restart from `checkpoints` instead of joining generations.
The complete catalog record and metadata-byte work must fit the source
allowance even when the returned page is small. Snapshot contents are not
scanned or copied by catalog discovery.

Read a row's detail URI for `dfmcp.lab-checkpoint/1`. It reports the checkpoint's
original world anchor separately from the current authorized anchor and marks
historical continuity explicitly. The `state` link uses the existing immutable
state manifest and pages, including when durable reopening restored checkpoint
custody without ever observing its old epoch in this session. Exact checkpoint
lookup does not clone old worlds into recent history or turn historical facts
into current mutation preconditions. Resolving a saved-world hash that is absent
from recent history bounds the checkpoint-index scan by the session's record
allowance; existing state-page source and output limits still apply.

Both catalog and detail require current whole-fortress Observe authority and a
valid durable-owner fence before disclosing even checkpoint existence. Reads
are passive: no clock, restore, request identity, action, objective history,
replay or persistence changes. References retain the existing private zero-TTL
cache behavior. Catalog completeness and empty-catalog absence apply only to
the current fortress's retained **laboratory checkpoint metadata**, never to
native game saves, unfinished work or complete world coverage.

The detail includes a structured `restore` request with the exact session and
checkpoint ID. This is navigation, not authorization. Calling the existing
`fortress.restore` still requires current guarded Restore authority and all
ordinary ownership, shared-member and recovery checks. Restoration creates a
new observation epoch and invalidates prior live handles. Inspect the source
world and current handoff before making that explicit choice.

`durability.durable` remains null with
`status: "not_verified_by_resource"`. Retained adapter metadata alone cannot
prove that a particular checkpoint publication reached durable storage. This
resource does not open, repair or certify the persistent store. Original
checkpoint receipts and durable recovery remain separate evidence.

## Inspecting an original prepared plan

Read `df://session/{session_id}/plans` to discover normal prepared plans,
including the current pending plan and original plans retained by the objective
book after commit. This does not require creating an MCP Task. The catalog
returns `dfmcp.lab-plan-catalog/1`, with each plan's summary, compiler source
kind, retention class, semantic digest, exact object digest, manifest URI,
`step_details` URI and direct archive URI. A retained objective whose exact
verified plan is unavailable
has `status: "exact_plan_unavailable"` and null links; the consumer does not
reconstruct a replacement from the current world.

All plan views require current, whole-fortress `observe` **and** `query`
grants. Both are checked under the authoritative session/shared-world view and
durable-owner fence before revealing plan existence. Historical plan expiry
does not block inspection, but an expired current capability does. Resources
never acquire commit authority, authorize a new pursuit, or revive old handles.

A plan manifest (`dfmcp.lab-plan-manifest/1`) reports its original IDs,
summary, terminal condition, step count, required capabilities, risk, checkpoint
requirement and expiry. Its `inspection_projection: true` fields are readable
summaries, not an exact typed reconstruction. Its source anchor remains separate
from `current_anchor`; historical reads carry stale continuity. Current goal
truth is explicitly `not_evaluated`. Active work is explicitly omitted and
points to the handoff resource. Neither a plan seal nor a completed byte download
proves a goal, action effect, lack of work, or live-game compatibility.

Follow `step_details` for readable `dfmcp.lab-plan-steps-page/1` pages. These
reuse the laboratory's existing step renderer for action summaries, dependency
and capability requirements, planned postconditions and obligation details.
Each page contains at most 25 whole rows and shrinks to fit the escaped output
budget. `offset`, `returned`, `total` and `next` describe the traversal;
`complete_projection` is true only when one page covers all rows from zero.
Every page retains both exact identities and the original anchor, even after
the current world or pending plan changes.

These rows explicitly identify their omitted contract fields, including full
typed action and predicate representations, preconditions, compensation action, obligation failure
predicate and idempotency key. Rendered predicates are sealed requirements,
and created entity IDs are predictions from the sealed steps; neither is
current dispatch evidence. The page links the exact archive for complete typed
inspection. Step pages never evaluate predicates, dispatch work or advance
semantic request IDs.

The exact prepared plan is available as the existing **DFMPAR01** archive
documented in [PLAN_ARCHIVE.md](PLAN_ARCHIVE.md). Follow the manifest's archive
link, or the catalog's direct archive link if manifest metadata exceeds the
output allowance. Each `dfmcp.lab-plan-archive-page/1` response carries:

- The original semantic `plan_digest` and exact typed `object_digest`.
- `format: "DFMPAR01"`, `encoding: "hex"`, and `data_hex`.
- An original-byte `offset`, `returned_bytes`, and `total_bytes`.
- The SHA-256 of the complete framed archive and the next exact-object URI.
- `complete` when the page reaches the object's end, and `complete_object`
  only when this one page covers the entire object from offset zero.

Concatenate decoded hex bytes at their declared offsets, verify the complete
archive SHA-256, then use the checked archive decoder with **both** externally
selected digests. The semantic plan digest alone can alias typed Other/Custom
variants; it is insufficient to select an exact object. The manifest's object
digest uses the archive codec's domain-separated identity; it differs from the
plain SHA-256 of the complete framed bytes. Pages never substitute a new pending
plan, rebase an old plan, rewrite expiry, or regenerate idempotency keys.

The archive contains every original `PreparedPlan` field, including the full
typed actions, preconditions, postconditions, compensation, dependency and
obligation contracts. `source_kind` classifies the compiler request; this
resource does not export the separate original `PlanSource` request. The goal
resource below supplies that request and its retained historical custody without
requiring a complete handoff. Readable manifests and step pages do not
replace this complete typed contract.

The catalog has at most 25 rows per page. Its continuation binds the entire
sorted retained catalog, session identity and current anchor. Pending
replacement, commit, collection or a world change returns `cursor_gap`; refresh
`plans` instead of joining different catalog generations. A catalog with zero
rows describes only the retained plan book, not the absence of fortress work.
Exact plan links do not pin retention: replaced uncommitted plans and collected
original objectives return `stale_anchor`. Neither failure falls back to a
similar digest or the current pending plan.

Plan inspection charges the retained-record scan plus every encoded step and
the complete archive bytes before publishing a page. Catalog discovery encodes
the available original plans to obtain their exact object identities; their
**cumulative** bytes must fit the negotiated allowance. A large catalog can
therefore return `budget_exceeded`, even when the requested output page is
small. Selected-plan reads encode only matching semantic-digest candidates.
The existing codec additionally bounds each object to 4 MiB, 256 steps, 65,536
nodes and nesting depth 64. One wall deadline covers lookup, checked encoding,
projection and escaped publication.

Archive pages begin with at most 4,096 original bytes and reduce their byte
count until the complete escaped resource response fits the session byte/token
budget and 60,000-byte transport ceiling. The shared maximum numeric JSON-RPC
ID reserve is counted once. Catalog rows, projected step rows and manifest
fields are indivisible;
a metadata or source-budget refusal does not return a partial trusted object.
All addresses require lowercase 64-digit hashes and canonical decimal offsets,
with no query strings, extra segments, signs or leading zeroes.

## Inspecting one retained original goal

Compact plan responses can link an earlier objective to
`df://session/{session_id}/goal-{plan_digest}`. This discovery read resolves
only a committed original still retained by the objective book. An uncommitted
pending plan, collected goal or unknown digest returns `stale_anchor`; the
consumer never invents an original request from an action receipt.

The `dfmcp.lab-goal-manifest/1` response supplies a `canonical_uri` that also
names `source_digest`. Follow that pinned detail URI and its `source.uri`
instead of substituting another discovery result midway through a download.
The source digest covers the exact original request text, summary, owner,
original world seal, readable terminal condition and the distinct typed-plan
object digest. Another source or typed-plan representation under the same
semantic plan digest cannot satisfy an older pinned reference.

The manifest exposes `sealed_anchor`, `first_satisfied_anchor`,
`recorded_first_satisfied_anchor`, `historical_achievement`,
`restore_abandoned_anchor` and pending abandonment publication separately.
Only eligible verified retained proof populates `first_satisfied_anchor`;
an unverifiable recorded claim remains explicitly unverifiable. The history
scope is the original sealed terminal condition. A resource-acquisition stage's
achievement does not establish its parent room or production project's success.
Current goal truth, semantic project truth and physical quiescence are not
evaluated by this resource, and no continuation or effect authority is granted.

Explicitly withdrawn originals remain inspectable through these same exact
resources. The manifest adds `archived` and the immutable `withdrawal` anchor,
requester, proof digest and positive nondispatch step set. This disposition does
not change the source digest or historical achievement. Plan catalogs label
these records `withdrawn_objective`. Typed Explain includes the separate
withdrawal affordance and any retained historical reserve endpoint; it does not
reopen pursuit. See [goal withdrawal](LAB_GOAL_WITHDRAWAL.md).

The source pin identifies the immutable original, **not** a frozen history
report. Achievement and abandonment custody may change after ordinary tools
publish progress. Each manifest reports the current authorized anchor and
retained history under one owner-fenced immutable read. Exact source pages
remain the same across world progress, restore and verified durable recovery,
while surrounding anchor and authority metadata can change. Private zero-TTL
cache hints still apply. Pages do not pin retention.

`source.uri` starts a `dfmcp.lab-goal-source-page/1` traversal. Decode each
`data_hex` slice at its `offset`, follow `next`, verify the assembled byte
length and SHA-256 against the manifest, then decode the UTF-8 JSON artifact.
The artifact uses `schema: "dfmcp.original-goal-source/1"` and contains the
complete summary, original source and readable terminal condition, including
when those fields cannot fit in a compact tool response. For a JSON-backed
compiler source, `original_source.request_json` preserves the original UTF-8
request exactly, including whitespace; parse that string to inspect its
request object. Pause sources carry `paused_target` instead. The readable
terminal condition remains a sealed requirement, with the exact typed plan
separately available through the manifest's plan/archive links. Unavailable
verified plan custody is explicit and never reconstructed from the current world.

All goal routes require current whole-fortress Observe and Query authority
before inspecting even digest existence. Source admission checks borrowed raw
string lengths before cloning or hashing, validates the complete typed archive
with its existing node/depth/step limits, and charges retained-record scanning,
original input, archive and complete escaped source-object bytes. Inspection
does not parse arbitrary raw request nesting. A small page cannot bypass this
complete-source allowance. Source work is capped by the negotiated byte budget
and 16 MiB; one elapsed-time limit covers the entire read.

Pages start with at most 4,096 source bytes and shrink to fit the complete
escaped resource result, maximum numeric request ID reserve, negotiated byte
and token budgets and 60,000-byte transport ceiling. Manifest metadata is
indivisible. Very small budgets refuse explicitly. A malformed address,
capability denial, missing exact original or budget refusal includes a structured
resource error and Agent Turn; unauthorized errors disclose no current anchor
or goal existence. Successful and failed inspections preserve semantic request
IDs, pending plans, replay, proof history and durable files.

## Explaining current original-goal truth

The source/history resources above preserve an original without evaluating its
current goal. For a current read-only explanation, call the existing
`fortress.explain` tool with `entity_id="goal:<plan_digest>"`. Use
`entity_id="plan:<plan_digest>"` to inspect a pending plan as well. This adds
no resource URI family or tool name.

The `dfmcp.lab-goal-explanation/1` response evaluates the complete retained
original through the existing goal oracle and reports true, false or unknown
current requirements. Its goal projection preserves semantic room/output truth,
resource and ordinary production reserve horizons, continuation eligibility,
historical proof and physical quiescence separately. Step pages expose the
exact retained receipt or recovery evidence and distinguish it from current
physical work. A missing receipt cannot prove work is absent. A pending plan
has no committed original-goal history.

Follow the structured `original_requirements`, `original_steps` and `next`
tool calls. Unlike immutable source bytes, these pages also pin the complete
selected current goal and step evidence, the full world anchor and the
inspecting session. A historical-proof publication at an unchanged world
anchor invalidates older explanation pages. `cursor_gap` requires a new
unpaged typed selector; a different exact typed object returns `stale_anchor`.
No continuation pins retention or restores dispatch authority.

Every typed explanation reacquires the owner-fenced immutable read and current
whole-fortress Observe and Query authority. Complete world/source admission,
exact archive verification, bounded diagnostic work, full response byte/token
limits and one elapsed-time budget apply before publication. Inspection does
not change request identity, replay, proof history, durable custody or the clock.
The returned lossless original source and typed-plan archive links retain the
resource semantics described above.

## Bounds, retention, and refusals

A state, plan or checkpoint page starts with at most 25 records; a work page
starts with at most eight. Each reduces its row count to fit the
minimum of the session byte budget, four bytes per output token, and a 60,000
byte resource transport ceiling. Measurement includes the escaped inner JSON,
resource wrapper, and reserved JSON-RPC envelope space, including the pinned
protocol's largest 4,096-byte exact integer request ID. The resource context
does not expose that original ID, so this allowance is conservative even for
ordinary short IDs. Very small output budgets can therefore refuse metadata
before returning a page. Rows are indivisible;
if metadata or one record cannot fit, the consumer returns `budget_exceeded`
instead of dropping fields or returning a malformed fragment. Whenever row
clipping occurs, offsets, continuations and coverage claims are recomputed.

The reused canonical projection verifies the entire source. Its total source
record count and canonical byte size must fit the session's work budget before
projection; a small requested output page does not bypass that work bound.
These source costs are reported in `source_work`.

Bounded entity, task and state consumers share the same complete numeric-ID
reserve. State pages do not add it twice. The entity boundary regression checks
refusal below the actual escaped maximum-ID response and acceptance with the
complete reserve. This regression passed on exact qualified `4ed1091`.

Resource reads do not pin history. The normal retention rules apply: recent
session versions and versions retained by active roots such as pending plans
or checkpoints. A collected or never-observed hash returns `stale_anchor`,
with the reason and an Agent Turn gap. It never resolves to a newer snapshot
or another session's private history. References may therefore expire even
while a client is traversing them. Start a fresh traversal from `state` when
that occurs; do not concatenate pages from different source hashes.

Addresses use a closed grammar: exactly 64 lowercase hexadecimal hash digits,
one of the four section names, and a canonical nonnegative decimal record
offset (no leading zeroes except `0`, signs, query strings or extra segments).
Out-of-range offsets are refused. State-resource errors include
`dfmcp.resource-error/1` in JSON-RPC error data, the semantic error code,
`effect_may_have_occurred: false`, and an Agent Turn with no claimed complete
domains. Authorization refusals do not disclose a current anchor.

## Planned resource families that remain unavailable

The family inventory in `MCP_SURFACE.md` also names fortress-scoped entities,
map chunks, events, objectives, plans, actions, obligations, checkpoints,
attention, surprises and compatibility, plus knowledge and memory resources.
Those literal URI families are not registered by the laboratory resource
router. Fortress-only URIs lack an explicit session authority binding;
registering them without that design would introduce ambient authority.

Session `state` pages now provide the canonical entity/relation/chunk/event
consumer path. Session `plans` now supplies exact original prepared-plan discovery and archive
retrieval. Session `goal` detail/source pages provide independently bounded
original requests and historical custody. Session `anchor`, `handoff`, and task evidence provide useful views of
identity and active work, but do not claim implementation of
every planned independently addressable receipt or cognition resource.
Session `work`, `action` and `obligation` now provide independently bounded
retained progress without MCP Task opt-in; fortress-only action and obligation
URIs remain unregistered.
Session checkpoint catalog/detail now supplies passive recovery-point discovery;
fortress-only checkpoint URIs remain unregistered. Knowledge and memory URIs still have no registered resource consumer.
The `.11` roadmap bead consequently remains open.

## Verification

The work-resource tests use the actual planning/commit/wait/cancel facade and
registered resource handler. They cover active, deferred, terminal and recovered
progress, unchanged monitor/custody state on reads, failed proof with continuing
physical work, same-anchor cancellation, stale anchor and foreign-session pins,
lossless catalog traversal, current full-grant denial before existence, complete
source/output limits and a late wall deadline. Execution results are recorded
separately in the implementation status; the older qualification receipt below
does not cover this consumer.

The goal-resource tests exercise the actual public planning/commit facade and
registered session resource handler, including lossless default-budget source
reassembly, exact pins, current grants, complete-work/output/deadline bounds,
restore/restart and side-effect-free durable inspection. Execution results are
recorded separately in the implementation status; the older qualification
receipt below does not cover this new consumer.

The original-plan resource slice adds focused tests for exact codec round trips,
immutable traversal, catalog gaps, current capability scopes and expiry, source
and output budgets, and inspection side effects. Execution results for this
slice are recorded separately in the current implementation status; the older
qualification receipt below does not cover these new files.

**Execution status:** exact clean `4ed1091` passed 26 resource tests and all
11 objective-lifecycle tests, including the 30 process/durable allowed/denied
resource-read cases. The five-case actual modern-handshake subprocess suite
also passed. Both mandatory scripts and all 43 qualification gates passed,
with 5255 tests in each debug/release profile. Receipt SHA-256:
`6e2da780f6e02faa460888324f0e24b01820305f894b58f5ad36ae3bf3898e0d`.
These are laboratory consumer results, not live DFHack qualification or admission.
Earlier container OOM and refused intermediate builds remain historical failed
attempts. A later documentation commit does not inherit the source receipt.

`resources::state::tests` exercises canonical grammar, source projection reuse,
every section, immutable traversal across state changes, escaped byte budgets,
unknown field handling, empty-domain proofs, retention collection, foreign
hashes, revoked/expired/narrow grants and insufficient source/output budgets.

`test_immutable_world_resource_pages_over_modern_stdio` in
`modern_handshake_golden.rs` drives the real `serve` binary through discovery,
template listing, current and retained resources, all four paginated sections,
an intervening semantic plan/commit, malformed/unknown addresses, and
capability denial. Its assertions check actual JSON-RPC response sizes,
maximum-length string/integer request IDs, private zero-TTL cache hints, and
Agent Turn identity. The passing run establishes this laboratory consumer
contract; it is not live bridge admission evidence.
