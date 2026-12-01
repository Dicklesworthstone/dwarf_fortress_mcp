# Source-qualified fallback routes

The existing `weighted_routes` query now accepts optional `avoid.vertices`
(exact entity ID and generation) and `avoid.edges` (exact edge ID and revision),
with at most 64 distinct handles in each list. The core exposes matching
`shortest_routes_avoiding` and cancellable APIs without changing existing query
or result structs.

Excluded vertices remove incident traversal; excluded edges remove only that
relationship, preserving parallel alternatives and incoming edge identity.
Roots and explicit targets cannot be excluded. Missing, duplicate, stale or
out-of-projection handles refuse the entire query. The full original source
and every selected edge cost remain qualified, including excluded edges, so
constraints cannot conceal unavailable or contradictory facts.

Canonical constraints bind projection and decision witnesses. Responses report
excluded objects separately from unreachable vertices and identify the result
as a constrained graph model, without claiming native hazards or walkability.
Omitted and empty constraints retain the existing result shape, witnesses and
work accounting. Current/retained source selection, current Query authority,
complete output, wall/work/frontier limits, cancellation and pending plans
remain on their existing paths.

## Verification scope

Fourteen new Rust regression functions cover the core (7), semantic query (5)
and public facade (2), including an independent simple-path oracle over 8,748
small-graph/source/direction/exclusion cases. They are authored and independently
source-reviewed; compilation and test execution remain pending because the
execution host repeatedly became unavailable and has no usable Rust toolchain.
The final schema passed Draft 2020-12 schema validation and all 48 focused
validation cases (12 accepted, 36 rejected), including exact unsigned-64
revision limits. Rust compilation, test execution and formatting remain
unexecuted; schema validation is not Rust execution.

This is an advisory read-only graph feature. No native cost collector, movement,
protocol/tool expansion, live-game qualification or admission is established.
The weighted-route bead remains in progress under its existing acceptance
criteria. See [usage and source contract](../docs/WEIGHTED_ROUTES.md).
