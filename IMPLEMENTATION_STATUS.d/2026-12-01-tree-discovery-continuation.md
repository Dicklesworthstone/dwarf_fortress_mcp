# Continue Tree discovery against the exact observed source

The bounded Tree locator now requires the preceding discovery anchor whenever
`--start-index` is greater than zero. Missing or malformed anchors refuse before
loading read credentials or opening a connection; the direct `locate` API also
refuses before observing. Existing anchor checks bind source/version, clock,
item horizon, native registry retention, endpoint, search policy and host-file
identity across pages.

Readiness reporting distinguishes a visibly empty root from a visible mature
tree with incomplete body/halo evidence or clipped worker/tool census.
`unknown_eligibility_roots` counts those unresolved cases as well as missing or
hidden roots; `page_eligibility_complete` describes the current page only.
Neither full coordinate coverage nor equal paused headers proves global tree
absence or an atomic snapshot. Earlier unknown evidence remains visible when
a later candidate is independently confirmed.

When no effect ceiling is supplied, suggested host configuration now uses the
selected tree's complete computed effect scope, including the scheduling block.
The required complete-map native read scope remains separate. Explicit host
or command-line effect ceilings are preserved. This output remains an input
to ordinary host preparation, with no effect authority created by discovery.

## Verification

All 33 focused CPython tests passed on the final candidate in 8.764 seconds:
10 decoder tests, 15 existing locator tests and 8 new continuation/readiness
regressions. The unchanged upstream decoder and native fixture were retained.
The suite uses actual child CLI processes and joined loopback peers, including
a full 64-root page of maximum-halo replies, malformed winner wire types,
source/registry drift, escaped maximum source text, pre-contact anchor refusal,
and both derived and explicit effect scopes. Independent source review found
no correctness blocker.

These are Python protocol/CLI fixture results, not DFHack, Rust/MCP transport,
live harvest, native SDK or production-chain qualification. No protocol/tool
expansion or production admission is claimed. The broader workshop prerequisite
bead remains in progress. See [usage](../docs/TREE_HARVEST_DISCOVERY.md).
