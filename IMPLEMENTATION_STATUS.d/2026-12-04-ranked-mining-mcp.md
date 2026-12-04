# Complete-domain mining ranking through the original Mine MCP owner

Owning beads: `dfmcp-reality-wiring-proof-4bf.5`,
`df-dfhack-bridge-plane-c-pic.3`, `df-dfhack-bridge-plane-c-pic.4`.

The existing semantic Mine development server accepts the closed
`selection="shortest_approach"` candidate query. It requires an explicit
`approach_from` and uses the adapter's complete-domain comparison before
publishing any candidate. Returned targets use modeled route distance followed
by z/y/x ties; every successful page reports the full origin/eligible counts
and a complete origin-outcome witness. `rank_offset` counts eligible results,
while the omitted-selection origin API and its schema remain unchanged.

The schema-2 selection pin binds the complete scan, exact native source digest,
observation seal, inspecting session, staging root, rectangle geometry, page
size and maximum-origin allowance. The scan additionally binds operator scope
and protected cuboids, even when changed protection leaves all candidates
unchanged. Every nonzero ranked continuation requires this pin. Replay against
a changed source, session, root, request or operator policy refuses. The source
and current policy are rechecked before publication; later failure returns no
partial minimum. Page completion and complete-domain comparison are separate
fields. Empty results never claim a minimum.

Discovery performs no native calls, writes no durable state, retains no
original and prepares no designation. A returned candidate still requires the
ordinary fresh Mine Plan, paired review and confirmed Commit. The existing
eleven-tool surface, native protocols and effect authority are unchanged.
The public query schema and development workflow document the complete mode
and exact continuation semantics.

## Executed verification

On `rustc 1.102.0-nightly (5989b83b1 2026-12-03)`, an isolated component harness
compiled unchanged actual semantic Dig runtime modules against the actual
`dfmcp-core`, `dfmcp-world`, `dfmcp-intent` and `dfmcp-adapter` crates and the
repository's pinned serde dependencies. The first run passed all 75 included
groups:

- 72 actual runtime groups, including nine discovery groups. They cover all
  ranked pages and empty terminals; exact source/session/root/geometry/page
  size/budget/operator-policy binding; unchanged winners after nonwinning raw
  source changes; insufficient complete-domain and authority budgets; zero
  discovery native effects; and a globally ranked candidate through the
  ordinary fresh Mine Plan and confirmed Commit.
- Three parser groups copied byte-for-byte from the actual facade. They cover
  legacy defaults, closed fields, bounds, nulls and duplicates; distinct origin
  versus ranked offsets; exact continuation-pin requirements; and read-only
  action classification.

The test fixture now derives native effect records from its exact selected
capture, allowing consistent floor-halo Map and Dig observations. An explicit
regression proves byte equality against all three original native golden
prepared/designated/cancelled effects. The original runtime lifecycle groups
also passed with this helper.

All 22 copied harness inputs matched their repository bytes. All 538 source
records were unchanged before and after execution; their aggregate SHA-256 was
`d2c318326f0e5de9f98de10f03b6ddfe3bbe398db0470aa902c1fb0d70788f8a`.
The component compile took 4.16 seconds and tests 6.99 seconds. The adapter's
separate actual-workspace 19-group run is documented in
`2026-12-04-ranked-mining-adapter.md`.

A second component run compiled the actual presentation, clock-presentation and
Agent Turn source, together with a byte-exact excerpt of the existing admission
storage/type/getter for its normal unadmitted state. All 26 presentation groups
passed, including exact ranked-continuation guidance and withdrawal on failure,
plus existing complete-response overflow, clock and recovery cases. The
128-KiB complete-response gate wraps the ranked result. This run took 3.65
seconds to compile and 0.05 seconds to execute. Its 26 source copies and 543
source-file records were unchanged before and after execution; aggregate
SHA-256:
`e469832f94843eabf924c6cdbdf8d5bc8cc0f827b1c1b1c4d97c7da9b133489a`.
The two component runs cover 101 unique runtime/parser/presentation groups;
the six generic Agent Turn tests compiled in the second harness were filtered
and are not counted as executed.

The four public-schema Python groups passed. Scoped nightly rustfmt and
`git diff --check` passed.

The required `scripts/verify.sh` run passed its preceding repository integrity,
source/receipt/status checks, 6,540 repository validation checks over 3,596
files, agent/native/live static contracts and the 34-declaration dependency
policy check. It stopped at bead coverage because the `br` executable is
unavailable; this was not a complete verification pass.

The full MCP executable test build was attempted, but its compiler process was
killed by SIGKILL while building pinned `asupersync 0.6.2`, without a diagnostic
against these mining sources. The isolated component result excludes FastMCP
transport/derive registration, server startup and the admission workflow.
It is not full-workspace qualification, native SDK/game execution,
dwarf-specific pathfinding, compatibility admission or completion of the live
Mine acceptance campaign. The owning work remains open.
