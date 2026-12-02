# Select an original Tree root connected to a staging tile

Owner: `dfmcp-reality-wiring-proof-4bf.14` (remains in progress).

The Tree MCP owner now accepts the closed opt-in schema
`dfmcp.tree-harvest-staging-mcp-development/1`. Its original host policy pins
an independent Map generation, a region of at most 4,096 cells and a staging
tile, alongside the existing domain of at most 32 roots. Fixed-root and ordinary
search configurations reject staging selectors. Fresh selection requires
`DFMCP_ALLOW_UNADMITTED_TREE_STAGING=1` and `DFMCP_MAP_TOKEN`; the existing
native-resource-project parent accepts those names only for a configured Tree
staging stage.

Opening prepays the complete bounded workflow, acquires Map, scans Tree roots
with one shared route model, confirms the first native-ready reachable root,
then re-reads Map. Both positive and negative results require identical complete
paused Map endpoints. Exact shared source and overlapping-cell fields must
agree. The Tree connection closes before the final Map read, and both close
before root-bound custody opens. Context, cancellation, original authority and
the shrinking foreground deadline are checked around reads and pure route work.
Later decoded ticks remain rejection floors on failure.

The report includes the entire canonical route to a cardinal neighbor of the
actual chopping designation, Map/Tree/policy/path witnesses and explicit
coverage. Reports exceeding 16 KiB fail before custody; paths are not truncated.
Staged negative results are scoped to the observed route model. Equal endpoints
do not establish atomicity, native unit pathfinding, hauling, future route
survival or harvest completion.

The original staging policy and selected root survive normal recovery and
project identity checks. Recovery never contacts Map or searches for a
replacement. The opening route remains historical evidence; ordinary later
Tree operations retain the existing native revalidation and effect reviews.
The existing Tree-to-Workshop-to-production handoff accepts this configuration.

Validation on the final implementation:
- The complete adapter production metadata compiled against actual internal
  dependencies using installed nightly Rust 1.100.0 (2026-08-30), not the latest
  nightly qualification toolchain.
- MCP component library/test metadata passed against that complete adapter and
  the exact root-lock serde/serde_json dependency closure.
- A focused executable passed all 44 tests: 22 adapter cases (10 route model,
  9 native Map wire, 3 native vectors), 16 root-search cases (10 existing and
  6 new staged), and 6 staging configuration/bracket cases.
- An independent exact-excerpt native-parent policy executable passed all 7
  tests, including configured-stage-only Map credentials.
- The focused executable retained exact selected production/test files from
  16 adapter module roots. It omitted 68 unrelated adapter roots and 175
  unrelated test gates in a temporary copy after monolithic builds were killed.
  Its unexercised supervisor runtime-I/O seam refuses unconditionally; transport,
  admission and full custody-owner execution are not qualified.
- The parent policy check excludes ambient environment scanning, full child
  orchestration and separate stock-clock tests.
- The combined focused Python suite passed 44 tests; final static Tree/Workshop
  inventories passed with 76/104 sources. Repository validation passed 6,417
  checks across 3,523 files. Whitespace validation passed.
- The first full verify attempt exposed prohibited wildcard macros in the new
  Map test fixture. They were replaced with explicit Result errors, and the
  final adapter tests and repository validator passed.
- The subsequent `./scripts/verify.sh` passed preceding static/source/contract
  and closed-dependency checks, then stopped at missing `br` in bead coverage.

These are component and source results. Full latest-nightly repository, MCP
stdio, native SDK and live-game qualification remain outstanding; no production
admission or closure of the original live workshop/output criteria is claimed.
