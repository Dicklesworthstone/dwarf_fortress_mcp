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

Four Python schema tests pass, including 648 bounded grid/version combinations.
Scoped latest-nightly Rust formatting and whitespace checks pass for the initial
feature files. Regression source covers ordinary execution, version-one parity,
route/y/x ties, overlapping excavation, paired stairs, resource-stage complete
costs, late hard/budget failures, corrupted cost inputs and public recovery.

Rust compilation/test execution remains unverified: repeated execution-host
disconnections interrupted the bounded component while compiling dependencies.
No full workspace, native SDK, live-game or production-admission result is
claimed. Added facade regression and final formatting must be checked after
host recovery. See `docs/LAB_CONNECTED_ROOM_ACCESS.md`.
