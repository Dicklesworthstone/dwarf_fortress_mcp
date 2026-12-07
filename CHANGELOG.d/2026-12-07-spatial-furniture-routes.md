# Allocate complete furniture layouts using observed routes

- Add `furniture_route_allocation` to the existing current spatial/1.8
  `fortress.query`, including schema discovery and operator instructions.
- Minimize total observed floor/stair route steps across a complete layout,
  then break ties by item IDs in lexical slot-name order. Preserve material,
  subtype, exclusions, dependency order and same-level Manhattan constraints.
- Return complete exact-item furniture-plan artifacts with source-bound path
  witnesses, or a complete shortage within the observed candidate graph.
  Unsupported targets remain explicitly unestablished and produce no plan.
- Admit the full enclosing source and charge one cancellable work allowance
  across inventory, routes, matching and witnesses. Keep source admission
  separate from the remaining Agent Turn response allowance.
- Reuse the exact global matcher without changing the existing geometric
  query. Historical and operations-only query profiles remain unchanged.

See [usage and placement handoff](../docs/FURNITURE_ROUTE_ALLOCATION_MCP.md) and
[implementation and evidence scope](../IMPLEMENTATION_STATUS.d/2026-12-07-spatial-furniture-routes.md).
