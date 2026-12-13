# Retain furniture constraints and exact selections through MCP

The furniture development server accepts `furniture_request` in
`fortress.open_session`. It acquires one complete operations/1.4 inventory,
selects a globally valid set of distinct items, and retains the resulting
exact batch with the original request and source evidence.

Supplying a matching `furniture_plan` together with the request keeps every
selected item and dependency fixed. One fresh inventory capture validates that
complete selection without running the allocator. The same durable handoff then
enforces the request during later placement and restart.

This is an unadmitted development workflow. Component checks and process tests
have different scopes; current executed evidence is recorded in
[implementation status](../IMPLEMENTATION_STATUS.md).

## Operator configuration

Use the [existing furniture/1.19 development configuration](BUILD_PLACEMENT_MCP.md), private journal and
batch paths, fortress identity, scope, and placement/checkpoint policy. The
request path additionally requires `DFMCP_OPERATIONS_PAGED_TOKEN` for the
existing operations/1.4 plugin on the same configured loopback endpoint.
`DFMCP_BUILD_TOKEN` authenticates the separate furniture source.

No client-selected paths, endpoints, credentials or policy exceptions are
accepted. New intent requires Control mode and current Plan authority. Recovery
and offline modes reopen original evidence without importing another request.

Run the dedicated batch host with that configuration and existing private
directories:

```sh
export DFMCP_BUILD_BATCH=/private/furniture/batch
export DFMCP_OPERATIONS_PAGED_TOKEN='<matching operations/1.4 credential>'
cargo run --locked -p dfmcp-mcp --bin dfmcp-build-placement-dev-server
```

The build guide supplies the other required `DFMCP_BUILD_*` settings and explicit
development opt-in. This executable owns the batch intake and its review loop.

## Request, selection and placement

Supply a JSON string containing the existing bounded request format:

```json
{
  "schema": "dfmcp.furniture-request/1",
  "world_folder": "region1",
  "site": 2,
  "excluded_items": [],
  "slots": [
    {
      "name": "bedroom-bed",
      "kind": "bed",
      "target": [15, 15, 2],
      "max_distance": 30
    },
    {
      "name": "dining-chair",
      "kind": "chair",
      "target": [18, 15, 2],
      "after": ["bedroom-bed"]
    }
  ]
}
```

A complete request has at most 32 slots and 16 KiB of JSON. Optional per-slot
constraints include `material: [type, index]`, `subtype` and same-level
`max_distance`. Each exact plan has its separate existing 16 KiB bound.

| Intent arguments | Intake behavior |
| --- | --- |
| `furniture_request` | Allocate a complete layout from the fresh inventory |
| `furniture_plan` | Import the exact items and dependencies with the legacy plan-only behavior |
| Both matching furniture arguments | Validate the fixed selected items and retain the request constraints without reallocation |
| `selection` | Existing single-selection control, with no batch configuration |
| `room_request` | Allocate the complete declared room |
| `furniture_plan` and `room_request` | Validate the fixed items under the room’s nested request and retain terrain for joint monitoring |
| None | Reopen original custody without new intent or native bootstrap |

Pair a plan with at most one request. A [room request](ROOM_CONSTRUCTION_MCP.md)
already contains its full furniture request. Supply `selection` alone. Recovery
and existing batch custody refuse all new intent inputs.

## Keep the exact output of a spatial allocation

For an allocated `furniture_route_allocation` result, pass its complete `plan`
and top-level `request` as the two JSON-string tool arguments. For example, a
client serializing the result would supply:

```python
arguments = {
    "furniture_plan": json.dumps(allocation["plan"]),
    "furniture_request": json.dumps(allocation["request"]),
}
```

Use the **effective** top-level request when delivery sequencing strengthened
dependencies. `delivery_sequence.original_request` describes the earlier input
and may no longer match the executable order. Preserve that original request
and the route evidence for inspection alongside the effective pair.

Before any native contact, the pair must have identical complete slot names,
kinds, targets and normalized dependencies. No selected ID may appear in the
request's exclusion list. Intake then checks every exact ID against the complete
fresh supply policy and its material, subtype, same-level and distance
constraints. A valid fixed assignment is accepted even when a different item
would be nearer. The exact normalized plan bytes and digest remain unchanged.

A missing, busy, changed or out-of-range selected item returns an error without
substituting another item, creating a partial batch, or claiming that no other
assignment exists. There is no automatic fallback to request-only allocation.

The retained item attributes and handles come from this **fresh operations
capture**. It does not authenticate continuity with the spatial allocator's
canonical generations. Historical routes and delivery-sequence witnesses remain
inspection evidence: this path does not revalidate the observed route graph or
turn `max_route_steps` into a native placement precondition.

## Fresh binding and the placement loop

The source path performs one complete inventory acquisition and release, then
an independent furniture bootstrap observation for the first chosen selection.
Endpoint, fortress, software, clocks, ID horizons and selected-item attributes
must agree before original custody is created. The two plugin generations are
preserved separately.

A successful opening returns `session_opened: true` and the complete original
plan under `result.batch`. Its allocation summary retains the request,
handoff, source and capture digests, original operations generation and tick,
and the number of fixed items.

Continue through the existing explicit review loop:

1. Inspect `query: {"mode":"batch"}` and its next original step/key.
2. Call `fortress.observe` with `selection: "next"`.
3. Plan that exact key using the returned observation witness.
4. Review the resulting plan and confirm its exact digest and review seal.
5. Commit once. Recover the original key after uncertainty.

Every fresh capture must preserve the selected item's native type, material
and subtype and remain within the original level/distance constraint. Items
are never automatically substituted. Native eligibility, current authority,
operator scope, protected regions, host lease and checkpoint policy still
apply. Dependencies unlock on retained terminal Placed outcomes.

## Shortage and inspection

An infeasible request returns `ok: true`,
`status: "furniture_shortage"`, and `session_opened: false`. Its full
shortage witness names the deficient slots, candidate items and missing count.
There is no partial batch, placement bootstrap, local placement file creation,
native preparation or placement dispatch. The request can be revised explicitly
after inspecting that result.

Inspect original retained evidence without a native call:

```json
{"mode":"allocation","view":"request"}
{"mode":"allocation","view":"items"}
```

The default view is `request`. The item view includes every chosen item's
original handle, material, subtype, position and allocation distance. These
views remain separate so the full batch and completion inventories can also
fit in the bounded response.

## Restart and completion

Reopening performs no inventory read or reallocation and restores no dispatch
permission. The retained parent is verified before the new session and host
lease are constructed. Its original allocation tick initializes the clock
floor even when the child journal is still empty; otherwise a legitimate
late-game restart would create an already-expired tick-zero lease.

After every original step is Placed, use the existing fixed-goal
`completion_start`, explicit `observe` selection `completion`, and
inspection/cancellation modes described in
[the completion workflow](FURNITURE_COMPLETION_MCP.md). The completion origin
retains the complete allocation-backed batch definition.

Monitor-only recovery can inspect the retained request and item evidence from
its verified monitor copy after the original files are lost. It marks original
allocation custody unverified and cannot allocate, prepare or place anything.

## Tests and limits

The process suite has 13 methods covering constrained global assignment,
shortage without partial effects, malformed and unauthorized requests,
restart without another read, item/source drift, allowed movement, source and
paging disagreements, a full 32-slot multi-page batch, and empty-child restart
at game tick 806500. Four fixed-selection methods additionally cover a valid
non-optimal plan, strengthened ordering and exact restart identity, pair and
exclusion mismatches before native work, unavailable fixed items despite valid
alternatives, and fresh attribute/distance checks before preparation.

Python syntax/import and independent fixture checks pass. The new fixed fixture
selects IDs 43 then 42 in lexical slot order and executes dependency order
`b, a`; its distance cost is 11, while the geometric allocator would choose
42 then 43 with cost 9. This establishes a valid fixture that requires fixed
selection, rather than accidentally accepting the allocator's preferred result.

**The 13 process methods have not executed in this increment.** Four pure MCP
intake tests passed against the actual fixed/automatic constructor choice,
unchanged legacy outcomes, exact plan/request identity, refusal without fallback,
and shared work and cancellation. See implementation status for their executed
scope. Full MCP process, placement and completion regression coverage requires
the complete native host executable; component results do not establish it.

The compatibility registry remains empty and the production protocol map
remains protocol 1.0 only. This workflow grants no live admission and does not
establish completed construction or current building usability from allocation
or placement alone.
