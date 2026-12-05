# Complete-domain shortest furniture delivery selection

Owning beads: `df-dfhack-bridge-plane-c-pic.3` and `df-dfhack-bridge-plane-c-pic.4`.

## Functional increment

The Rust furniture discovery adapter can select a page of the complete
`(route steps, target z, target y, target x, native item ID)` ranking through
`RankedDiscoveryRequest`, `required_ranked_bytes` and `discover_ranked`.
The existing `DiscoveryRequest` and pair-order scanner remain unchanged.

The caller supplies a furniture kind, optional exact item/target filters,
mandatory observed-route limits, a ranked offset, a page limit of 1–32 and a
complete-domain bound of 1–4096 pairs. After the complete prepaid item census,
the exact eligible-item/target domain must fit that bound before route
projection or flooding begins. Every page evaluates the entire domain under
one shared route-work allowance. An interrupted or over-budget late pair
withdraws the complete result.

A target-rooted checked flood serves each contiguous item range. The bounded
heap retains only the prefix needed for the requested page. Existing route
eligibility, complementary stairs, protected geometry, unknown terrain and
fresh-native-review requirements still apply.

The selection witness binds the complete map and Operations source, operator
policy, item/target filters, census and every ordered accepted or rejected
pair. It is independent of page position and size. Result metadata separates
complete scan coverage from result-page completion. No item is reserved,
native method invoked, original plan created or game effect authorized.

## Validation and limits

Nine new regression groups are authored, including an independent 512-terrain
oracle at three page sizes, legacy-order versus late closest winner,
cross-level stairs, complete-domain admission, exact budget boundaries,
interruption at every callback, source/policy changes and independent witness
reconstruction. Scoped latest-nightly formatting and whitespace checks passed.

New Rust test execution is **not established**. The offline component run
stopped at an unavailable exact dependency cache; the online retry lost the
execution host before producing a result. The authored tests and implementation
were independently source-reviewed and preserved through GitHub. No full
workspace, MCP transport, native DFHack, live-game or admission qualification is
claimed. MCP exposure is a separate functional increment.
