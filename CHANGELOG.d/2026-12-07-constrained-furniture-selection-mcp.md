# Carry exact furniture choices and constraints into MCP placement

`fortress.open_session` now accepts a complete `furniture_plan` together with
its matching `furniture_request`. This connects a route planner's chosen items
and delivery order to the existing durable constrained placement workflow.
Sequenced plans use the top-level effective request returned by the planner.

The server validates the pair before native contact, then checks every fixed
item against one complete fresh operations capture. It preserves the exact plan
without invoking the matcher. Missing or incompatible items refuse intake
without replacement, partial batch creation or a global shortage claim.

The retained request and fresh item attributes remain subject to existing batch
restart and per-placement checks. Standalone plan, request, room and selection
intake retain their behavior; reopening original custody omits all intent inputs.

The route and batch guides now describe the paired handoff and its dedicated
development executable. Historical spatial routes and generations remain
inspection evidence rather than native placement preconditions.

See [the workflow](../docs/FURNITURE_HANDOFF_MCP.md) and
[implementation and executed evidence](../IMPLEMENTATION_STATUS.d/2026-12-07-constrained-furniture-selection-mcp.md).
