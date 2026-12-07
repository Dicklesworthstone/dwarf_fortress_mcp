# Furniture discovery continuation and ownership

Owning beads: `df-dfhack-bridge-plane-c-pic.3` and `df-dfhack-bridge-plane-c-pic.4`.

## Functional increment

The ranked query implementation on main at `f1b6986` is preserved. Candidate
continuations now use the same availability condition for Agent Turn guidance
and coverage: the response must be verified, the session must be in control or
reconcile mode, effects must be determinate, and no original goal may already
own the runtime. Failed, stale, offline and closed responses cannot advertise
a usable candidate page. Ranked recommendation identity and exact query bytes
retain their existing semantics.

This restriction is specific to furniture candidate discovery. Raw item pages
retain their existing verified-state read contract, including inspection after
an original plan is retained and the existing uncertain-effect read path.

Legacy pair-order candidate pages now receive an executable next-query
recommendation. It copies the complete returned query, including observation,
filters, route limits, pair offset and page/work bounds. An empty nonterminal
page continues the search without claiming absence in the remaining domain.
Terminal pages offer no invented continuation. Guidance creates no deadline,
plan, item reservation or authority.

## Current verification and limits

Four additional Rust regression groups cover exact legacy and ranked queries,
control/reconcile modes, raw inventory compatibility, stale/offline/uncertain/
closed/original-owned candidate withdrawal, empty and terminal pages, and atomic
response-budget refusal. Existing ranked-query tests remain present.

The actual Python schema suite passes all 162 cases: 35 accepted and 127
rejected. Scoped formatting passes with the December 7 nightly, whitespace
validation passes, and the agent contract checker passes. Current Rust test
execution is pending at this source checkpoint. An earlier unpublished local
checkpoint passed 90 diagnostic component groups, but its workspace was lost;
that historical run is not transferred to these reconstructed source bytes.

No full-workspace, CLI/transport, native, live-fortress or compatibility/admission
qualification is established here. The registry remains empty and the broader
owning beads remain in progress.

## Fresh current-source validation

The follow-up December 7 run passes all 90 actual-source component tests on
`rustc 1.102.0-nightly (d25cb0721 2026-12-06)`, including all 23 presentation
tests and all four new continuation groups. All 542 bound source records and
23 byte-identical copies remained unchanged during execution. This supersedes
the pending execution state above for these exact source bytes; see the
[complete evidence scope](2026-12-07-primary-gameplay-cli.md#verification-and-limits).
