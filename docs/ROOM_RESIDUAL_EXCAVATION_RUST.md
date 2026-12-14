# Retain a complete room while planning its remaining excavation

`dfmcp_adapter::room_excavation` assesses an original `RoomIntent` against one
published spatial map and derives the exact remaining floor excavation. It does
not require furniture stock to exist. Already matching floors remain in the
original goal, while only observed remaining wall cells can become dig targets.
Every required wall, furnishing constraint, dependency and optional entrance is
retained. This is unadmitted development functionality owned by
`df-room-native-handoff-6e3`.

## One original, one observed source

Call `assess_with_check(state, context, room, expected_map_digest, maximum_work,
check)` with the current Query authority and original foreground deadline. The
shared room preflight verifies the published anchor, map digest, fortress,
clock, dimensions and complete room bounds. Its existing terrain classifier
supplies the floor and wall condition, including unknown cells. Any original
entrance is assessed using the existing declared-floor access model.

The result contains the complete terrain counts, current access assessment,
original room and furniture request digests, exact map/source identity, a full
residual bit mask, bounded blocker diagnostics with complete counts, and an
optional existing `dig_blueprint::Layout`. Its canonical assessment digest
binds the entire original, source, residual, status, counts and layout.
The mask uses the original room region, x-fastest order and least-significant
bit first. Diagnostic truncation never truncates the selected mask or original.

Only visible, dry, undesignated wall cells without observed building or unit
occupancy are residual candidates. Unknown requirements, wrong terrain other
than a remaining wall, or a lost required wall withhold the entire layout.
The full three-dimensional one-cell halo must be observed and free of known
liquid, designation and heat hazards. The heat threshold is the existing
observed-map threshold of 10080, shared with semantic digging discovery.
An unpaused source also withholds the proposal. All already-correct floors and
required walls remain excluded from dig targets.

A successful proposal is not native eligibility. The map projection lacks
some native material, hazard, occupancy and intervention information. Each
actual designation still needs the existing fresh dig/1.16 observation,
policy, scoped grants, explicit review and one-attempt native coordinator.
No source binding, prepare token, receipt or dispatch permission is imported
from this read-only assessment.

## Complete or refused work

| Status | Meaning |
| --- | --- |
| `excavation_proposed` | The complete residual fits the observed-map checks and existing native layout limits. |
| `terrain_shapes_satisfied_at_sample` | Every original terrain shape condition matches at this sample and there is no residual. No empty dig batch is created. |
| `blocked` | At least one original condition, observed context or capacity requirement prevents a complete proposal. |

Floor shape satisfaction does not establish furniture readiness or room
completion. Occupied matching floors are counted separately; current access
may still be excluded or disconnected. Access is not predicted through walls
that have yet to be excavated. Historical designation, subsequent excavation,
and the final joint terrain/furniture/access condition remain distinct.

The planner uses a deterministic z/y/x, width-first exact cover and then the
existing native partition. It does not claim to minimize rectangle count.
The existing limits remain 32 input parts, 512 residual targets, a 1024-cell
residual enclosure, 128 native regions and complete one-cell native halos.
Oversized, sparse or boundary layouts refuse as a whole. An original room may
be larger than its residual, within the unchanged 4096-cell, single-level
RoomIntent limit.

One maximum of 1,000,000 work units covers admission, the original preflight,
classification, halo enumeration, both exact covers and canonical identity.
The supplied live check, current capability/cancellation checks and shrinking
wall deadline remain active throughout. Source, scratch and complete output
allowances are separate; no helper renews an authority or a deadline.

## Keep the original room in native dig custody

`Layout::validate_room` proves that every dig target belongs to the original
required floor set. `BatchDefinition::new_for_room(layout, binding, journal_id,
bootstrap, room)` additionally verifies the complete room's fortress, map
extent and operator scope. It retains the entire canonical RoomIntent in the
new `DFMDBD02` definition and uses the separate
`dfmcp-dig-blueprint-batch-rust/2` digest domain. Every deterministic native
child key therefore binds the full room as well as the residual excavation.

The legacy constructor and `DFMDBD01` bytes, digest domain and keys are
unchanged. New decoding rejects trailing, truncated or substituted originals.
The existing 32 KiB definition and 64 KiB private-store bounds are sufficient;
no outer store, native journal, monitoring or clock format changes. Existing
stop markers, external recovery pins, full prefix audits and no-retry behavior
apply to both generations. Reopening restores the original room, never a
review seal or a native dispatch permit.

The retained residual is the caller's explicit selected excavation. Importing
it does not prove that a particular historical survey was acquired, that every
remaining wall was selected, or that any already-correct floor stayed correct.
The complete retained room must be reassessed after excavation and evaluated
again by the final joint completion monitor. Finishing only the residual
cannot discharge the larger original condition.

Focused tests include exhaustive small residual masks, missing or hazardous
context, exact work and cancellation boundaries, changed source identities,
legacy golden bytes, goal-only identity changes, full map/scope refusal,
maximum native capture plus original room, and stopped private-parent reopening.
Exact executed results are recorded in [implementation status](../IMPLEMENTATION_STATUS.md).
Native DFHack, live fortress and production qualification remain separate.
