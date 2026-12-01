# Tree root discovery inside the MCP owner

Date: 2026-12-01
Owning bead: `dfmcp-reality-wiring-proof-4bf.14` (in progress)

## Implemented

The actual Tree MCP owner accepts the separate closed
`dfmcp.tree-harvest-search-mcp-development/1` configuration. `root` and
`root_extent` define an immutable domain of at most 32 candidates inside the
pinned map and host effect ceiling. Fresh Control opening prepays the complete
bounded scan, uses one connection and one shrinking deadline, and selects the
first eligible root in deterministic z/y/x order. Discovery uses only
`ReadTreeHarvest` after the existing handshake, checks the full effect and
protected-region policy, and requires a shared paused source/registry frontier.
An exact second capture confirms the winner before existing journal and ACK
custody can be created. A changed winner refuses without choosing a substitute.

Reports distinguish complete bounded negatives from unknown native evidence.
The selected root and native witness are retained; failures after selection
identify possible partial custody. Every entered search failure and later
opening failure retains the maximum consumed native tick. Recovery requires
`selected_root` inside the original domain and matching the retained original,
including recovery before the first operation frames. Observe, Plan, Commit,
Wait, and recovery never repeat discovery. Legacy fixed-root behavior stays
unchanged. Search-only opening receives the existing public 512 MiB maximum as
its default logical work ceiling; the legacy no-clock default remains 256 MiB.

This increment deliberately refuses search configurations in the native
resource-project parent until its exact selected-donor handoff is integrated.
See [operator configuration](../docs/TREE_HARVEST_MCP.md).

## Validation and limits

- Eleven focused Rust regression cases were authored: ten search/configuration/
  budget/frontier/report cases and one selected-root recovery case.
- Six actual-server stdio scenarios were added, taking the Tree suite to 13.
  Both the Rust driver and the standard gameplay CLI wrapper expect the new
  count; the latter also preserves the existing nine-case Workshop suite.
- Four Python fixture checks passed, including strict canonical decoding and a
  joined loopback TCP handshake, empty root, winning root, and exact reread.
  This validates the Python peer and fixtures, not execution of the Rust owner.
- All 14 Tree/Workshop source-inventory regressions passed. The required static
  checks passed over 65 Tree and 95 Workshop source inputs.
- Independent review of the final source, native fixture offsets, budgets,
  custody ordering, recovery binding, and error-clock retention found no blocker.

Rust compilation, Rust tests, rustfmt, the complete modern stdio suites, native
SDK execution, a live fortress, and full repository qualification were not run:
this environment has no Rust toolchain. No production compatibility or admission
is claimed, and the broader live-prerequisite bead remains in progress.
