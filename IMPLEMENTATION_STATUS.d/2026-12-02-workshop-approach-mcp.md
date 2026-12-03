# Workshop approach integration across MCP owners

Owner: `dfmcp-reality-wiring-proof-4bf.14`; the broader work remains in progress.

## Implemented behavior

The existing Workshop runtime accepts three closed, independently opted-in
approach schemas for pinned material/site discovery, acknowledged Tree pair
discovery and a native resource project's deferred Tree material template.
The new route configuration is also accepted by the staged
Workshop-to-production owner. No MCP tool or native protocol is added.

One production discovery path prepays the complete bounded candidate product,
both Map observations and the cumulative model work. It acquires Map, checks
all native readiness and source joins, verifies the complete material-to-stance
route, rereads the exact winning native capture, fences the Workshop connection,
and requires complete equal Map endpoints before publication. Planning repeats
that fresh bracket. Pinned-log planning rechecks only the exact offered pair;
Tree planning retains the selected material and its authorized center domain.
Recovery and legacy discovery do not contact Map.

The adapter still returns the complete path. MCP reports retain its full
witness, source digests and full vertex count while returning at most 256
preview vertices with explicit output completeness. This permits long valid
routes within the existing report/output ceiling. Unknown coverage, native
eligibility and route blockers remain distinct; route-qualified searches never
claim a complete native or fortress-wide negative.

Approach original keys bind the journal ID and complete normalized host policy.
Ordinary restart selectors are excluded from that stable policy, while route
configuration, material/source policy, center domain, host restrictions and
parent deadline remain bound. Changed, omitted or retroactively attached
approach policies are rejected. Reopening preserves the exact original without
new discovery or restored planning permission.

The standalone request reserves 36 MiB of additional logical work and permits
4,096 observed tiles only when approach is configured. The staged and native
resource parents reserve the same addition. Tree staging and Workshop approach
share only the configured Map read credential; their opt-ins remain independent.

Review also found and corrected two native rejection seams: the Workshop RPC
reader could discard a decoded later tick after source/authority rejection, and
the journal's immediate fresh-preparation check could discard it after guard or
witness rejection. Both preserve the tick and original error now. The runtime
consumes these error floors before withdrawing offers, and the resource parent
retains their maximum through opening/transition failures and recovery.

## Validation

All Rust compilations used the installed dated nightly with `-D warnings` and a
400 MiB RSS ceiling. These are component checks with their exact scope recorded
below, rather than a workspace build or release qualification.

| Executed suite | Result | Scope |
| --- | --- | --- |
| Workshop approach model | 20/20 | Unchanged model from the preceding adapter commit; actual public APIs, native vectors and independent maze oracle |
| Workshop RPC | 11/11 | Actual RPC implementation with real loopback peers; decoded-tick rejection, connection fencing and malformed-input regressions |
| Workshop journal | 10/10 | Actual journal; post-read freshness, guard and expiry failures preserve the tick before intent, preparation or dispatch |
| Tree/Workshop runtime and facade components | 42/42 | 11 approach-policy cases, 12 actual production discovery-flow cases, 17 existing site/material regressions and two actual facade budget cases |
| Native resource parent helpers | 8/8 | Exact `Features` and child error-floor source/tests, including shared Map credential selection and canonical maximum tick retention |
| Staged environment slices | 2/2 | Exact optional-feature, credential-key and digest logic, real delegated production allowlist and actual Workshop parser; all 64 feature-flag combinations |
| Workshop source inventory | 11/11 | Exact 114-source contract and inventory/mutation regressions |
| Tree source inventory | 3/3 | Exact 76-source contract and inventory/mutation regressions |

The final MCP executable passed all 44 of its included tests unfiltered: the
42 runtime/facade cases plus the two staged slices. Its complete source manifest
matched compilation with no drift; aggregate digest:
`a29b43d8106a5ba61ca7f36bfd8ce740db72aa5677ed3ea7f9e69eb552eab6c1`.

The focused build compiled the complete actual Tree and Workshop runtime
production module bodies against the actual adapter closure and pinned serde
dependencies. External asynchronous capability/admission boundaries were left
unavailable; behavioral tests use explicit source ports. The final adapter
support rebuild peaked at 403,284 KiB and the MCP build at 370,780 KiB. Focused
format checks and `git diff --check` passed.

The full staged Environment's 11-case suite was updated but **not
executed as a whole**: its combined-production, workforce, order, Manager and
archive dependencies fall outside this focused build. Complete staged and
native resource owner lifecycle, FastMCP startup/transport, native SDK and live
Dwarf Fortress qualification are not established by these checks.

`scripts/verify.sh` passed repository integrity/contracts, the relevant static
admission boundaries and dependency policy, then stopped at bead coverage
because the `br` executable is absent. A bounded development run of
`scripts/qualify_local.sh` passed its preceding static gates but was terminated
at 50 seconds during repository-integrity tests. Neither run establishes full
qualification or supplies production admission. The new route is observed
selection evidence, not native hauling, worker assignment or completion proof.
