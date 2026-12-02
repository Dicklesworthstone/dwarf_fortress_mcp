# Discover furniture items and placement candidates inside MCP

The semantic furniture owner accepts a new closed `furniture_candidates`
Query mode for beds, chairs and tables. It finds conservative item/target choices
from the exact retained paused observation, supports optional canonical-item
and target filters, and returns ready-to-complete `plan_selection` objects.

Deterministic pages inspect at most 4,096 pairs and return at most 32 choices.
Continuation preserves the observation seal and every filter, including after
empty pages. Unsuitable items, unknown or hazardous terrain, protected regions,
occupancy and job conflicts remain explicit blockers. Discovery performs no
native I/O or placement; the existing fresh native Plan and paired review
remain required.

All eight new scanner tests and 27 schema cases pass. Runtime and facade test
execution limits are recorded in [implementation status](../IMPLEMENTATION_STATUS.d/2026-12-01-semantic-furniture-candidate-discovery.md). See the
[operator workflow](../docs/SEMANTIC_FURNITURE_DEVELOPMENT.md#finding-usable-furniture-choices)
and [closed query schema](../schemas/mcp_semantic_furniture_query_v1.json).
