# Find fallback routes around selected graph objects

`weighted_routes` can now search around explicitly excluded vertices and edges.
An agent can request an alternate supply or dependency route after learning
which exact relationship or entity to avoid, using generation/revision-bound
handles from the selected observation. Parallel relationships and reversed
traversal keep their original identities.

The response includes the effective constraints and separates excluded vertices
from unreachable ones. Stale or unavailable constraints are refused. Every
selected original edge cost still needs valid evidence, and exclusions do not
claim a game object is dangerous or an alternative is physically walkable.
Existing queries without exclusions keep their previous behavior.

See [examples and bounded API](../docs/WEIGHTED_ROUTES.md) and
[verification scope](../IMPLEMENTATION_STATUS.d/2026-12-01-weighted-route-exclusions.md).
