# Production predicate and stock-quantity inspection

The combined production owner now accepts `condition_evaluation` and
`item_quantity` in its existing closed `dfmcp.query/1` inspector. Both operate
on the exact retained pre-plan Operations capture or selected original-goal
projection. The native resource parent forwards the same requests after its
ordinary source and portfolio selection checks.

The shared native-policy engines preserve conservative quantity bounds,
unknown membership and provenance. No new capture, watch registration,
reservation, mutation or goal-completion claim is created by inspection.
The public production anchor retains its existing `tick` representation;
`evidence_anchor` preserves the canonical `game_tick` preimage so evidence
digests remain independently verifiable. Complete output, including that
additional anchor, is charged before publication.

Seven focused Rust regression tests were added for dispatch, uncertainty,
provenance, exact evidence hashes, source/generation checks, closed grammar and
budgets. The existing native Runtime/TCP preflight case now exercises both
queries against retained stock after the native peer changes, and the parent
forwarding case covers both new kinds. Direct rustfmt checks, diff whitespace
checks, example JSON parsing and exact query-kind inventory checks passed.
At this commit these new Rust tests have not executed: the execution host
reset during dependency/code generation. Source review and formatting are not
full Rust, MCP transport, native-game or latest-nightly qualification.

Owning bead `df-production-preplan-inspection-7hd` remains in progress for its
broader acceptance criteria. The eleven tools, native protocols, authority
model and development-only admission status are unchanged.

## Later bounded validation in this session

The separately reduced actual Operations adapter compiled successfully using
the retained exact dependencies. The inspection test root included the actual
existing event-history module, then reached its explicit 450 MiB memory guard.
It was terminated safely, and its seven focused tests did not execute. The
runtime/native-peer and parent cases remain authored, not newly proven here.
