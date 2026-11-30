# Harvested logs and bounded Workshop site discovery

The standalone Workshop consumer and its parent-project template can now combine
fresh Tree material discovery with the existing bounded Workshop site search.
The two closed configuration schemas are
`dfmcp.workshop-tree-material-site-search-mcp-development/1` and
`dfmcp.workshop-project-tree-material-site-search-mcp-development/1`.

Operators provide a `center` origin and `center_extent` instead of choosing one
exact center and guessing a usable log's item ID. The consumer selects the first
host-compatible observed material and scans up to 64 centers in deterministic
z/y/x order. Every inspected candidate and the confirmed winner must retain the
exact Tree material and paused source. Site-dependent blockers may vary.

A complete negative result applies to the selected material and configured
domain. The observed material handles remain available for an explicit choice
of another log. The consumer does not claim that every log/site pairing was
searched. A successful search enters ordinary preparation with the confirmed
center and item; recovery retains that immutable original and does not discover
a replacement site or material.

The optional Tree + site search + Workshop clock combination now has a 384 MiB
default request-byte budget so the maximum 64-center domain fits. Existing
defaults for other combinations and explicit operator byte caps are preserved.

The native wire protocols, eleven MCP tools, write-authority boundaries and
production admission rules remain unchanged. Configuration examples and the
parent handoff behavior are documented in `docs/WORKSHOP_CONSTRUCTION_MCP.md`
and `docs/NATIVE_RESOURCE_PROJECT_MCP.md`.
