# Joint furniture delivery optimization through the existing MCP query

Owning beads: df-franken-storage-mvcc-54h.4 and
df-dfhack-bridge-plane-c-pic.3/.4.

## Reachable behavior

The current spatial furniture_route_allocation query now accepts explicit
minimize_delivery_cost, delivery_search_nodes and require_optimal_delivery
options. Minimization requires sequence_deliveries=true. Search nodes are
bounded to 1..4096; invalid combinations and null/nonboolean flags refuse before
source access. Default initial matching and fixed-item sequencing remain on
their original code paths with unchanged artifact identities.

The complete output distinguishes an optimal selected plan, a complete feasible
unproved incumbent, incomplete search, complete joint infeasibility, static
inventory shortage and unestablished targets. Strict mode removes plan/digest,
assignments, selected route total, order and prefix-route certificates if
optimality is unproved. It does not leak the initial feasible baseline through
the shared presenter.

New analysis evidence binds original and effective requests/plans, complete
source identity, sequence and optimization witnesses, node/work limits and
strictness. The original plan/request artifact codecs and already implemented
constrained native batch intake remain unchanged. No live native method,
mutation authority, retained-review substitution or production admission is added.

## Verification performed

- Independent review of the new parser, presenter, schema and integration tests.
- Hosted JavaScript validation of 5,120 combinations against the actual edited
  schema and an independent closed-mode grammar: all agree (21 accepted,
  5,099 refused). Existing request bounds and defaults are unchanged. This exercises the
  JSON schema and mode rules, not the Rust parser or a Python validator.

Ten new Rust MCP regression groups are authored and registered. They cover
alternative-item rescue with exact native plan/request decode, 9-to-7 delivery
cost, strict/non-strict/no-incumbent node cutoffs, distinct complete infeasibility,
source and option identity, schema/closed parsing, legacy mode equality, initial
unknown/shortage outcomes, shared work, authority/cancellation and exact whole
response limits. The adapter suite adds eighteen regression groups, including
independent small-domain cost oracles.

No execution computer is attached to this turn. Rust compilation, rustfmt,
Clippy, the new Rust tests and full transport execution have not run. No current
qualification receipt is produced. Full workspace, SDK/native, live-game and
production-admission evidence remain open. Existing broader beads remain open
or in progress.
