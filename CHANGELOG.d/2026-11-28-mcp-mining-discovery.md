# Mining candidates in the semantic MCP host

After observing, use `fortress.query` with `mode=mine_candidates`, the exact
`expected_observation`, and desired `width`/`height`. Optional `offset`,
`limit` and `max_origins` provide bounded deterministic paging, including
continuations from pages with no candidates.

The report includes target coordinates, the complete halo, shared scheduling
blocks and first-rejection counts. Existing next-step guidance offers the query
and its continuation. Candidates are provisional: the ordinary Mine planner
still performs a fresh native capture before reviewed commit.

Six focused algorithm/geometry tests passed; MCP/runtime regression execution
and real-fortress qualification remain open. See the detailed
[verification scope](../IMPLEMENTATION_STATUS.d/2026-11-28-mcp-mining-discovery.md).
