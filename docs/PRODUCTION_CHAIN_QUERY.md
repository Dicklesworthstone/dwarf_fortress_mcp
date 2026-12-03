# Multi-stage production chains through MCP

The spatial/1.8 `fortress.query` dispatcher now exposes the observed-stock chain
compiler as `production_chain`. This connects the existing joint-quota and
conservative inventory engines to the actual agent-facing runtime; it does not
introduce another planner, a native recipe catalog or a game-effect path.

## Declare a model

```json
{
  "schema": "dfmcp.query/1",
  "query": {
    "kind": "production_chain",
    "quantity_unit": "stack_units",
    "resources": [
      {"key": "raw", "item_types": ["item_type_3"]},
      {"key": "component", "item_types": ["item_type_998"]},
      {"key": "product", "item_types": ["item_type_999"]}
    ],
    "quotas": [
      {"resource": "product", "minimum_stock": 4},
      {"resource": "raw", "minimum_stock": 4}
    ],
    "recipes": [
      {"output": "component", "output_batch_size": 2,
       "inputs": [{"resource": "raw", "units": 2}],
       "job_token": "DeclaredComponent",
       "workshop": {"kind": "workshop", "type_key": "DeclaredWorkshop"}},
      {"output": "product", "output_batch_size": 1,
       "inputs": [{"resource": "component", "units": 1}],
       "job_token": "DeclaredProduct",
       "workshop": {"kind": "furnace", "type_key": "DeclaredFurnace"}}
    ],
    "section": "all",
    "limit": 8
  }
}
```

These are illustrative model keys, not certified DF recipes or item mappings.
Use the exact item-type keys and raw selectors from the captured inventory and
explicitly supply the transformations to investigate. Resource domains must be
pairwise disjoint, including wildcard intersections over possible future items.
Every input, output and quota must name a resource. The adapter normalizes duplicate
minima and duplicate ingredients, but rejects duplicate outputs and resource keys.

Quotas describe minimum *final* stock, not gross production. With seven raw units,
no components/products and the model above, producing four products consumes four
raw units, leaving only three. The result reports a one-unit modeled raw deficit;
it does not credit the same stock to both production and the four-unit reserve.

## Inspect the complete result

`section` selects `all`, `resources`, `recipes`, `steps` or `shortages`.
All-section rows are ordered as resources by key, normalized recipes by output,
steps in dependency order, then shortages by resource. Step dependencies identify
earlier step indices and their outputs, independent of page boundaries.

Resource rows separate observed eligible stock and generation/revision-bearing item
examples from hypothetical consumption, production, reserve and surplus balances.
An unused resource has no modeled balance. Recipe rows expose the normalized
assumptions, including job/workshop labels. Shortage rows report every modeled raw
shortfall. Empty shortage rows do not assert that native production is ready.

The complete summary on every page retains counts and disjoint exclusion categories.
`model_feasible` means the declared model can meet the quotas using conservative
stock and modeled production. `observed_quotas_met` asks whether the initial observed
stock already meets every quota, without counting future production. These are
separate: a feasible production plan can still have no observed finished products.

All results preserve the exact enclosing source identity. They create no prepared
plan, work order, reservation or mutation and prove neither native recipe semantics,
workshop/labor/path eligibility, game-job completion nor a global material shortage.
See `OBSERVED_PRODUCTION_CHAINS.md` for the underlying model and supply policy.

## Bounds and lifecycle

The closed schema is `schemas/mcp_production_chain_v1.json`: 32 resources, 32 recipes,
64 quotas, 32 ingredients per recipe, bounded strings and u32 quantities. The full
request additionally has a 4,096-node, depth-16 and 128-KiB shape allowance. Runtime
UTF-8 byte bounds, reference checks, disjointness and checked arithmetic remain
mandatory even when the JSON Schema accepts a request.

`max_work` is shared across the adapter's inventory and core planner, at most ten
million units. Parsing, analysis and rendering share the caller's cooperative
wall-time allowance. The existing spatial wrapper reserves the complete Agent Turn
and active-watch metadata before whole-row pagination. A complete summary plus one
row must fit or the request fails; empty result summaries are bounded too.

`pc1` continuations bind session, full anchor, source-bound normalized model,
section, query policy and work allowance. Page width may change, but changed
captures or model semantics require restarting. Equivalent normalized declarations
retain model identity. An optional `expected_anchor` rejects stale requests.

The query supports current coherent spatial/1.8 sessions, exact retained
observations through `historical_query`, and archive-only recovery sessions.
Current-source queries refuse a fenced live source; historical queries may still
use an independently verified retained record. Querying neither acquires another
native capture nor registers, evaluates or checkpoints a watch. Current authority,
journal custody, source limits and complete output bounds remain enforced. No
top-level MCP tool, dependency, bridge wire format, production runner or
compatibility entry is added.

## Reconstruct a past production decision

List `history` and choose a returned `record` and `record_digest`. Place the
complete `production_chain` query object inside `historical_query.query`. The
selected record supplies the entire stock, item identities, generation history
and source digest; later live inventory cannot enter the calculation. The response
carries the selected anchor and journal identity, historical coverage and no claim
of current freshness. A live session separately identifies its current anchor and
retains its current watch evidence without sampling those watches.

The outer optional `expected_anchor` still names the current session anchor.
The record and digest select the older analysis basis. Query permission is checked
at the current anchor before replay, so an old capture cannot revive an expired
or exhausted grant. Replay does not replace the session's latest world.

Continue a historical page by retaining the same record and digest and placing
the returned `pc1` token in the inner production query. The token remains bound
to that session, selected capture, normalized model, section and work allowance.
A later current observation does not invalidate an unchanged historical page.
Switching records, changing the model or reopening a new session requires starting
its pagination again.

An [archive-only session](SPATIAL_ARCHIVE_RECOVERY.md) accepts the same query
directly against its latest retained record or inside `historical_query` for an
older one. Both paths use the same compiler and conservative stock rules. They
keep `plan_created`, `reservation_created`, `commit_compatible`,
`mutation_dispatched` and `completion_proven` false.

## Evidence

Eleven Rust tests are added: eight query/serialization/pagination tests and three
actual spatial-handler scenarios with an injected coherent source. They cover joint
reserves, two-stage dependencies, explicit shortages, canonical models, stale
continuations, malformed/overlapping models, current authority and budgets,
unchanged active-watch evidence and source fencing. They have not been compiled
or executed here: `rustc`, Cargo and rustfmt are unavailable.

`python3 scripts/test_production_chain_contract.py` was executed successfully:
26 accepted and 47 rejected JSON Schema cases. This exercises the checked-in
request schema, not the Rust compiler, planner, MCP runtime, native DFHack or
live-game qualification. No full-repository or production qualification is claimed.
