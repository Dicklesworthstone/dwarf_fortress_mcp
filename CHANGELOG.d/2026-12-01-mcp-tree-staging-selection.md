# Discover a reachable Tree prerequisite inside MCP

The Tree owner and native resource project can now select an original Tree root
with an observed route from a host-chosen staging tile. Use the new
`dfmcp.tree-harvest-staging-mcp-development/1` schema with the closed `staging`
object (`map_generation`, `region_origin`, `region_size`, `from`), its independent
opt-in and Map read token. See
[configuration and report behavior](../docs/TREE_HARVEST_MCP.md#discover-a-root-connected-to-an-observed-staging-tile)
and [project use](../docs/NATIVE_RESOURCE_PROJECT_MCP.md).

The owner reads Map, scans native Tree candidates, confirms a reachable winner,
and re-reads Map before opening original custody. Complete path and source
evidence must fit the bounded result; contradictory sources, changed endpoints,
exhausted work and oversized reports refuse opening. Unknown terrain cannot
become a route or a global absence claim.

Recovery keeps the original staging policy and selected root without Map
contact or replacement discovery. Later Tree, Workshop and production effects
continue through their existing explicit reviews and native checks.

Final focused Rust execution passed 44 adapter/MCP cases and 7 independent
parent-policy cases. The Python suite passed 44 tests. Full repository
qualification remains blocked by missing `br` and uncompleted full
latest-nightly/transport/native/live checks.
