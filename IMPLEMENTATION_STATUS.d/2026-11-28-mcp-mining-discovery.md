# Retained mining candidate discovery

The semantic Mine development host accepts a closed `mine_candidates` variant
of its existing `fortress.query` interface. It searches one exact retained
Spatial/1.8 observation in deterministic z/y/x order. Pages count examined
origins rather than filtered results, so an empty page can still offer an exact
continuation. Width and height are bounded to 1..8, returned candidates to 32,
and examined origins to 4,096 per call.

The search requires complete visible, allocated, dry, non-hot three-dimensional
halos; target walls must have no designation, occupancy or observed job. Both
the halo and complete shared 16x16 scheduling blocks must fit the independent
operator scope, and every touched scheduling block must avoid protected regions.
Source policy, current authority, observation identity, cancellation and a
conservative work/output allowance are checked before publishing the page.
The query makes no native calls, writes no journal and grants no designation
authority. New observations invalidate previous page seals.

Candidates explicitly leave natural-wall material, aquifers, features,
smoothing flags, native eligibility, reachability, structural safety and
post-observation changes unestablished. Selecting a target still requires the
ordinary fresh native capture, paired-seal review and explicit commit. No new
MCP tool, native protocol, registry admission or live support claim is added.

## Verification

Six new algorithm/geometry tests passed on current nightly using the unchanged
discovery and test files, complete actual core/world sources and byte-identical
DigRegion/Reader helpers extracted from the adapter. All 65 input source hashes
matched before and after execution. These tests cover exhaustive origin paging,
multiple levels, block boundaries, every halo hazard position, occupancy/jobs,
protected shared blocks, budgets, authority, cancellation and invalid input.
This is a component result; it excludes MCP transport/runtime and native I/O.

Three runtime regression groups, one closed-parser group and one presentation
group are authored but have not executed in this increment. The public query
schema passed three positive and nine negative vectors. Scoped current-nightly
formatting, whitespace, repository integrity, implementation-status,
agent-contract and dependency-policy checks passed. The bead coverage command
could not run because `br` is unavailable. Full qualification and actual
Mine2x2 live excavation remain outstanding; the owning bead stays open.
