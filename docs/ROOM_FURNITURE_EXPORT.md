# Whole-room terrain completion to native room construction

`export_room_furniture.py` connects the persisted whole-room terrain goal to the
existing native furniture and room consumers. The explicit `room-request`
export carries every original required floor and private-room wall, the complete
furniture request and any original entrance into
`dfmcp.room-construction-request/1` or `/2`. It removes the need to reconstruct
those conditions after excavation. The existing `request` export retains its
exact furniture-only bytes and behavior.
It is an isolated, read-only development CLI, not a new MCP tool, an automatic
furnishing controller or an admitted runtime.

Beads `df-dfhack-bridge-plane-c-pic.3/.4/.5`, WP-05 and WP-10 remain open.

## Use the original whole-room journal

The input must be the private journal created by `track_excavation.py
start-rooms` and subsequently brought to `satisfied` by its normal sampling
workflow. A dig batch receipt, residual-blueprint monitor or generic floor goal
cannot substitute. Native designations being verified is not mining completion.

Use only the existing isolated map-read environment. Remove other `DFMCP_*`
configuration rather than mixing read and mutation credentials:

```sh
export DFMCP_ALLOW_UNADMITTED_EXCAVATION_V1_5=1
export DFMCP_MAP_TOKEN='<matching map plugin credential>'
export DFMCP_MAP_ENDPOINT=127.0.0.1:5000

python3 scripts/export_room_furniture.py \
  --journal "$HOME/room-work/terrain.journal" \
  --emit room-request > room-request.json
```

Check the exit status before consuming the file. Exit zero returns the complete
canonical request, with no trailing newline. Exit two returns a refusal object,
with no partial room or furniture request. Broken or short
stdout is not retried and never causes a second object or native read.

Supply that JSON text unchanged as `open_session.room_request` to the
[native room intake](ROOM_CONSTRUCTION_MCP.md). The separate consumer performs
its own fresh inventory allocation and its existing per-step
prepare/revalidate/commit/recovery protocol. Its operator configuration and
credentials remain separate. This command allocates and reserves **no items**.
It creates **no batch, preparation, effect key, designation or building**.

The four explicit output modes are:

| `--emit` | Complete output | Downstream use |
| --- | --- | --- |
| `room-request` | Native room request version 1, or version 2 with the original entrance | `open_session.room_request` |
| `room-report` | Version 2 audit report with the same complete room request and its canonical JSON SHA-256 | Inspect the evidence, then pass `room_request` to native intake |
| `request` | Unchanged `dfmcp.furniture-request/1` | `open_session.furniture_request`; does not carry room terrain or entrance |
| `report` (default) | Unchanged version 1 furniture export report | Inspect the original terrain goal and furniture request |

Both audit reports retain the entire original room goal, exact furniture request
and digest, original journal identity/head, completion sample reference, and
the newly captured raw map bytes, manifest, diagnosis and report digest. The
explicit room report uses `dfmcp.room-furniture-export/2` and
`dfmcp.completed-room-fresh-room-handoff/2`. Its `origin.room_request_sha256`
hashes the complete canonical request JSON; it is separate from the native
server's eventual binary room-intent identity. The report does not contain
credentials. Neither its hash nor a narrow request is a signature or an
acquisition attestation; retaining the original journal is still necessary to
independently replay the claimed historical stability. A bare request does not
carry this evidence or grant downstream authority.

## Preserve the complete original room condition

The pure `room_construction_request.from_plan` converter regenerates the
canonical `RoomPlan` and reuses the whole-room terrain selector. Every floor
from the complete excavation mask, every required bedroom or office boundary
wall, and every furniture slot survives. Item exclusions, material and subtype
selectors, distance limits and dependency edges remain unchanged. Rotated
layouts and connector cells retain their exact original coordinates.

The native room region is the tight single-level hull of **all required floors
and walls**. Required walls outside the excavation hull remain included. The
Python map capture's vertical halo is observation context, so it does not become
an extra room level or new terrain requirement. The larger original routing
domain likewise does not become a floor mask. Unselected cells impose no
completion condition.

An original `intent.access.point` selects version 2 and becomes its required
`entrance`. It remains a declared non-target floor inside the complete original
floor mask. A plan without an explicit point exports version 1; no room-local
entry is invented as a replacement. The request retains this access condition
for later native joint monitoring. The exporter does not evaluate circulation:
`room_access_observed_at_export_sample` remains false, including when a
non-target entrance is occupied in the fresh map sample.

The native intake currently supports one required level, region sides at most
128 and region volume at most 4,096 cells, with 1..32 furnishings. A valid Python
plan may exceed that native contract. Both room export modes refuse before
native contact when required cells span levels or a furniture slot has a
nonzero `max_vertical_distance`. They never flatten the layout, select a subset,
or remove the unsupported constraint. Explicit zero retains the ordinary
same-level request. Existing furniture-only export modes retain their prior
acceptance and bytes.

The original `RoomPlan`, layout-search choices and routing witnesses remain in
the audit report. The native request transfers the complete declared terrain,
furnishing and optional entrance conditions; it does not import Python journal
custody, historical completion credit, native reviews or timing authority. The
native server separately seals its original batch and subsequently configures
its joint monitor and reviewed clock intervals.

## Conditions for export

The existing private journal owner opens the exact absolute path read-only,
locks it, checks ownership/0700-directory/0600-single-link-file custody, and
replays the bounded complete history. The goal must be the whole-original-room
profile, terminal `satisfied`, with no unfinished read. Pending, unknown,
stabilizing, cancelled, expired and invalidated histories refuse before any
connection. No goal is rewritten, repaired, extended or silently restarted.

Under the original shrinking wall/work allowance, the command binds the saved
endpoint and existing map query authority. It performs at most one map capture
using the unchanged four native calls: two bindings, handshake and observation.
The connection closes before local re-decoding and projection. There is no
reconnect or cached-request fallback after a failed read.

The fresh raw bytes are decoded again. The map generation, software, fortress,
dimensions and selected region must agree with the retained source. Its tick
cannot regress, and the completion-to-export gap cannot exceed the original
goal's maximum sample gap. The original goal deadline remains a historical
completion deadline, not a new lease renewed by export.

Every original floor and required private-room wall must hold together in that one
fresh capture. Each original furnishing target must also be visible, a dry
floor, undesignated and free of buildings and units. An occupied **non-target**
floor does not invent a placement blocker. Missing a single target or required
wall rejects the whole export; it never drops a room or emits a partial request.

The exact original request constructor preserves all slots, targets, ordering,
dependency edges, material/subtype/distance constraints and excluded item IDs.
Complete report serialization is reserved even for the narrow request export.
Both reports are bounded to 256 KiB, the unchanged furniture request to 16 KiB,
and the native room request to 128 KiB. Room-request export also reserves the
complete version 2 report, including the whole source and converted request;
it refuses if that combined report cannot fit. Existing
whole-history work/deadline bounds, four native calls and 4 MiB of network bytes
are shared, not renewed by helpers. Journal byte/path custody and live authority
are checked again after the capture and final serialization.

## What success does not prove

Success establishes sampled conditions, not current or continuous terrain,
structural safety, pathfinding, furniture availability, placement eligibility,
construction completion or room assignment. Matching map selectors cannot
identify an unseen same-tick restore. Other protocol generations are independent
namespaces, not evidence of a shared incarnation.

This command does not reconcile native effects. It cannot clear unknown digging
or furnishing work, authorize a replacement batch/key, or replace the existing
sealed allocation and placement origins. Resolve uncertain effects through their
original journals. A later furnishing step must still revalidate its own current
native preconditions. Production admission and the frozen MCP catalog are unchanged.

## Validation scope

The focused suite exercises actual room regeneration and terrain selection,
source/clock/stability guards, canonical output and complete report bounds.
Its private-journal cases use the actual journal/reducer, a joined fragmented
map/1.5 peer, raw native-format fixtures and real CLI subprocesses. New cases
cover exact private walls and connectors, entrance retention, unsupported
multi-level and cross-level constraints, rehashed geometry substitutions,
current authority after serialization, refusal before contact and unchanged
journal bytes. The existing 32-slot, 646-exclusion and recovery cases remain.

Exact executed results are recorded in [implementation status](../IMPLEMENTATION_STATUS.md).
These tests use synthetic map sources. They do not qualify a native DFHack
plugin, live fortress, inventory allocation, furniture placement, full MCP
transport or repository-wide execution. Native room intake and its joint
monitor retain their independent Rust and runtime qualification requirements.

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts:tests \
  python3 -W error -m unittest test_room_construction_request \
  test_room_furniture_export_unit test_room_furniture_export -v
```
