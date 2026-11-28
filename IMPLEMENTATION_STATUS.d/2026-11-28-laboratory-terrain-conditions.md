# Laboratory terrain conditions

The closed laboratory condition grammar now accepts
`laboratory_terrain_count`: an explicit mask of disjoint signed-coordinate
cuboids, a named canonical tile type, a comparison and an unsigned target
count. It uses the existing query tool for stateless preflight, foreground
watch registration and polling, selected watch waits, and retained-history
condition replay. It adds no top-level tool or native terrain capability.

The evaluator reads the canonical chunk decoder from one owner-supplied,
hash-validated laboratory snapshot. Missing, malformed and explicitly unknown
cells contribute possible matches, yielding a sound lower/upper count interval.
A comparison is established only when every count in that interval agrees.
Evidence retains the complete selected mask, exact source hash, count bounds,
bounded examples and explicit laboratory scope.

Success and failure conditions share at most 64 cuboids and 16,384 requested
cells. Overlapping masks are refused within each condition. Every requested
cell and the decoder's bounded run scans consume the existing work allowance.
The original authority, source, wall-time, output, stability, cadence, atomic
publication and restore-epoch rules remain binding. Native registration,
preflight, historical replay and durable checkpoint ingestion reject this
laboratory-only condition, including nested and failure-condition forms.

Regression sources include an independent exhaustive four-cell interval
oracle, signed-coordinate extremes, missing and malformed chunks, combined
bounds, authorization and publication refusal, native-policy isolation, and
real reference-effect excavation followed by stable watch completion and the
same historical replay. Grammar and native-checkpoint regressions are also
registered. Independent source review found no blocking issue in the
production implementation or these fixtures.

Scoped Rust formatting and `git diff --check` passed. The composed watch,
preflight and replay schemas passed 168 accepted and 39 rejected packet cases,
including the shared schema references and the existing unsigned count limit.
The actual complete laboratory implementation also compiled against its
unchanged adapter API in an isolated component build; no repository manifests
or dependencies were altered.

The new terrain Rust suite started compiling its unchanged dependencies, but
the execution host became unavailable before the new modules compiled or their
tests ran. These tests, including the public facade excavation/checkpoint,
scalar/set wait and historical replay regression, therefore remain unexecuted.
Independent source review found no blocking issue in that facade regression.

Earlier in this continuation, 62 existing codec/publication module tests and
two exact facade-function components passed at source revision
`fca03f590ac7101867fd67b87ffa6c48836fa5e4`. Those checks validate the earlier
review-sharing work, not this terrain condition. See
[that verification record](2026-11-28-shared-plan-preconditions.md).

Public MCP transport, selected-wait authorization, full qualification,
native/live execution and admission remain unestablished for this increment.
The owning bead `df-lab-structured-query-f7q.3` remains in progress.
