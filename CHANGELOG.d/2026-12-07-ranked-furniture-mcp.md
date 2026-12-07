# Expose shortest-delivery furniture choices through MCP

Date: 2026-12-07

- Add opt-in `selection: "shortest_delivery"` to the existing furniture candidate
  query, with required route bounds and source-bound ranked continuation pins.
- Publish exact continuation guidance and ordinary fresh planning requirements
  through Agent Turn; withdraw guidance after source loss, errors or overflow.
- Extend the closed query schema and regression sources while preserving legacy
  pair-order fields and the eleven-tool surface.
- This checkpoint has independently reviewed Rust sources and a passing
  162-case JavaScript schema evaluation. New runtime/parser/presentation tests,
  final reconstructed Python execution and full runtime/native/live
  qualification remain pending after executor failure.

See `IMPLEMENTATION_STATUS.d/2026-12-07-ranked-furniture-mcp.md` for exact evidence.
