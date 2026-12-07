# Expose furniture delivery sequencing through MCP

The existing `furniture_route_allocation` query can now opt into whole-layout
delivery sequencing with `sequence_deliveries: true`. The closed schema accepts
only a boolean; omitted and false inputs retain the existing allocation path
and result contract.

Successful opt-in results retain the initial global item assignment and route
objective, publish the complete effective request and placement plan, and
report every delivery's route in the graph remaining after earlier placements.
The original request and plan identities remain available for comparison.
A separate delivered-route total describes prefix-dependent detours without
claiming that the initial route-cost objective was optimized again.

When the fixed assignment cannot be sequenced under its dependencies and route
limit, the result reports `delivery_order_blocked`, clears the ordinary
executable plan and plan digest, and provides blockage diagnostics. Genuine
initial shortages and unestablished targets remain distinct outcomes for which
sequencing is not attempted.

The sequence witness and analysis identity bind the original and effective
artifacts, original source, policies, limit, order, complete route witnesses
and work allowance. Source and presentation budgets remain separate; an
incomplete result is never substituted for a complete bounded result.

Operator documentation explains exact-item handoff: import the returned
`furniture_plan` (or the batch CLI's `--plan`) to retain selected IDs and
dependencies. Passing `furniture_request` or `room_request` invokes a fresh
geometric allocator and can change those selections. A plain imported plan
does not carry material or route constraints forward as native preconditions;
fresh native review remains necessary.

See [query usage](../docs/FURNITURE_ROUTE_ALLOCATION_MCP.md) and
[validation limits](../IMPLEMENTATION_STATUS.d/2026-12-07-furniture-delivery-sequencing-mcp.md).
