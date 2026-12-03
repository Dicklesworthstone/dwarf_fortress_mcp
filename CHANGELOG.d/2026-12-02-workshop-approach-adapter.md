# Observed Workshop construction routes in Rust

The Workshop adapter can now require a complete observed route from an exact
plant-WOOD log to one of the twelve cardinal construction stances outside a
proposed 3×3 Carpenter workshop. It excludes the whole future footprint, keeps
the shortest stance with deterministic ties, and returns the entire path with
its Map, native Workshop, policy and path witnesses.

The model joins the independent Map and Workshop generations through their
shared fortress, software, dimensions and paused tick. Every shared footprint
and material tile must agree. Unknown, occupied, hot, wet, designated,
out-of-scope and protected cells cannot become route vertices; vertical travel
requires compatible stairs. A native-ready material/site pair remains required.

One model accepts at most 4,096 observed tiles, 32 protected cuboids, 4,095 route
steps and 20,000,000 cumulative work units across all candidate joins and paths.
Cancellation and changing caller authority interrupt the checked model without
publishing a partial route. Witnesses describe the bounded observed model;
native hauling, worker assignment and construction completion remain separate.

This adapter supports the MCP integration owned by
`dfmcp-reality-wiring-proof-4bf.14`. It adds no native writer, tool name or
production admission.
