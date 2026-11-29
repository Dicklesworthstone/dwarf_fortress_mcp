# Search Workshop sites without restarting at every blocked center

Use `dfmcp.workshop-site-search-mcp-development/1` with the existing pinned
log `item_id`, `center` as the first candidate, and `center_extent` as
the count in each axis. The bounded search checks at most 64 centers and returns
the first eligible 3x3 site only after an exact second read at the same paused
source frontier.

Observe and Plan use the selected capture in the normal original Workshop
workflow. A complete negative result explains observed blockers. Recovery keeps
the original site instead of searching for another. Existing fixed-center and
Tree-material configurations retain their behavior.

See [Workshop configuration](../docs/WORKSHOP_CONSTRUCTION_MCP.md) and the
[verification scope](../IMPLEMENTATION_STATUS.d/2026-11-28-mcp-workshop-site-search.md).
