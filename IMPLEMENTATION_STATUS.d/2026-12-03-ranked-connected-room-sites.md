# Cost-ranked complete connected-room sites

Owner: `df-lab-connected-room-access-7c2`; broader gameplay and facade
qualification remain in progress.

The existing Plan tool now accepts opt-in `site_connected_room/2`. It evaluates
the entire one-to-sixteen-origin domain through ordinary connected-room
compilation and laboratory preparation. Eligible candidates rank by distinct
observed wall tiles in the union of the original room excavation and complete
access route, then route edges, then canonical y/x. Complete room geometry is
costed even when the immediate plan only acquires resources or produces
furniture. Shared route/room cells and paired stair cells count once.

The response exposes every feasible candidate's cost, selected source, bounded
work, complete-domain claim and explicit unmodeled costs. Source scans are
prepaid across all candidates; time, authority and hard work failures refuse
the whole selection rather than publishing a partial optimum. Commit,
continuation and recovery retain the ordinary exact selected source.
Version one keeps its first-feasible policy and existing format. Both versions
now retain their pending-plan orientation through the agent facade.

## Validation scope

The final focused Rust component passes **11/11 tests**, with zero ignored or
filtered cases, against the current repository's production source bodies.
It uses the real core/world/intent/laboratory crates, complete unchanged
adapter API, and actual room/compiler/helper bodies. The wrapper disables unrelated test
registrations and excludes native adapter families. Production source hashes were
compared with `8db9f53` after the concurrent upstream changes were incorporated.

An initial run passed ten cases and exposed a mistaken straight-line route
expectation in the eleventh. The legal entrance approach must detour around
reserved room floor. The corrected regression asserts all three candidate
route lengths (12, 11 and 10 edges), exact endpoints and no reserved-floor
crossing before the entrance; the complete suite then passed.

The executed cases cover ordinary selected-goal execution, version-one parity,
route/y/x ties, overlapping excavation, paired stairs, resource-stage complete
costs, late hard/budget failures and corrupted cost inputs. Four Python schema
tests also pass, including 648 bounded grid/version combinations. Scoped
latest-nightly formatting and whitespace checks pass.

The two public lifecycle/recovery regressions and facade orientation regression
are authored and formatted but unexecuted. This focused component excludes full
MCP transport/presentation and native runtime/SDK behavior; no full workspace,
live-game or production-admission result is claimed. See
`docs/LAB_CONNECTED_ROOM_ACCESS.md`.
