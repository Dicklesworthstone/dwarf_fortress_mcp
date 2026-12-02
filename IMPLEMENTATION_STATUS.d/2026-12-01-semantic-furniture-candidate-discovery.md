# Semantic furniture candidate discovery

The original furniture MCP owner now exposes a closed `furniture_candidates`
Query mode. An agent can ask for bed, chair or table choices without manually
pairing opaque item identities with guessed tiles. Optional canonical-item and
exact-target filters narrow the same retained observation. Each candidate
provides a `plan_selection` for the existing ordinary planning path after the
caller supplies its intended deadline.

The scanner validates the complete observed item census and Map region, filters
unsuitable or unavailable items, and inspects a deterministic target-z/y/x then
item-ID pair domain without materializing that product. It checks host scope and
protected regions, visible dry terrain and target halo, observed occupancy/jobs,
clear floor and an adjacent clear floor stance. Pages inspect at most 4,096
pairs and return at most 32 candidates. Empty pages still carry a complete
source-bound continuation retaining every filter and the exact observation seal.

Current Query/Observe authority, the canonical anchor and native evidence policy
are checked before scanning, at bounded checkpoints and before publication.
Discovery creates no native read, preparation, reservation or mutation. It is
unavailable after an original goal is retained. Candidates remain explicitly
`requires_fresh_native_capture`; native placement, hauling, worker availability
and current conditions still require their independent evidence. Existing
Items queries and the eleven-tool surface retain their behavior.

The complete response uses the existing 128 KiB packet bound. Overflow omits
the observation as a whole, never a partial candidate page or continuation.
The report is assembled from small JSON objects without increasing the crate's
macro recursion limit. Source, coverage and interpretation fields are unchanged
by that assembly.

## Verification

All eight new adapter discovery tests executed and passed against the actual
new implementation, actual LiveJobs/LiveOperations sources and the existing
production BuildPlacement/Map dependencies. They cover cancellation, authority,
budgets, deterministic and empty paging, exact filters, unsuitable items,
attachments, jobs, hidden/missing/hazardous context and host restrictions.
The new JSON Schema passes Draft 2020-12 validation and 27 positive/negative
cases. Direct nightly rustfmt and whitespace checks pass on the final sources.
An independent source review verified the exact final scanner, runtime and
facade blob hashes and found no concrete defect requiring a change.

Three new runtime cases and one tool-facade grammar case are authored and
registered but unexecuted. The runtime metadata attempt needed 46 adapter roots
and stopped at the explicit 600 MiB memory guard. This was not a passing runtime
compile. The complete MCP executable, transport, native-game and admission
qualification remain open.

Production predicate inspection received a separate bounded follow-up: its
actual reduced Operations adapter compiled, but the inspection test compilation
stopped at a 450 MiB guard. Its seven new focused tests remain unexecuted.
No runtime or query success is inferred from the passing furniture scanner.

Primary owning bead `df-dfhack-bridge-plane-c-pic.3` and the related native-plan
integration bead `df-dfhack-bridge-plane-c-pic.4` remain in progress for their
broader acceptance. This feature enables candidate selection for the existing
single-original-goal workflow; route-aware batch allocation and a multi-step
furnishing dispatcher remain separate work.
