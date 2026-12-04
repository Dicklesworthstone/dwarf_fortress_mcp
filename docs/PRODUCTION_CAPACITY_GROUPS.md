# Declared shared capacity in production portfolios

The existing `production_portfolio` query can constrain the number of selected
tasks sharing a declared workshop, team or work area. This closes a gap in a
worker/material-only allocation: enough citizens and wood do not establish that
two furniture tasks may use the same single-slot workshop simultaneously.

Capacity limits remain explicit **assumptions**. A group label is not a native
building handle, and this query does not infer workshop capacity from the current
observation. Worker and material eligibility still comes from one exact coherent
source, with the existing conservative filters and per-task candidate routes.
The result creates no reservation, job, executable plan or effect authority.

## Request

Add `capacity_groups` to the existing `production_portfolio` query object:

```json
{
  "kind": "production_portfolio",
  "origin": [0, 0, 5],
  "quantity_unit": "stack_units",
  "tasks": [
    {
      "key": "bed",
      "priority": 3,
      "workers": 1,
      "skill_key": "CARPENTRY",
      "materials": [{"key": "wood", "units": 1, "item_types": ["WOOD"]}]
    },
    {
      "key": "door",
      "priority": 2,
      "workers": 1,
      "skill_key": "CARPENTRY",
      "materials": [{"key": "wood", "units": 1, "item_types": ["WOOD"]}]
    }
  ],
  "capacity_groups": [
    {"key": "carpenters", "capacity": 1, "tasks": ["bed", "door"]}
  ]
}
```

Supply this object as `query` inside the usual `dfmcp.query/1` envelope to
`fortress.query`. Coordinates, skills and item keys above are illustrative;
the existing source must actually contain the corresponding resource candidates.

Each selected member uses one slot in **every** group containing that task.
An unselected member uses none. The capacity is independent of the task's worker
count and material quantities. With adequate eligible supply, the example chooses
the higher-priority bed task. If the bed lacks a required input but the door is
fully supported, the door can still win. The solver does not first choose a
worker/material optimum and then discard conflicts.

Groups may overlap. For example, `carpenters` can limit bed and door work while
`work-area` limits door and hauling work. Every constraint applies to the same
selected set. A task may be omitted from all groups. Capacity zero explicitly
excludes all members of that group; it is not a missing or default value.

## Bounds and canonical meaning

One query permits at most eight groups. Each group requires:

- A unique ASCII `key` of 1 to 32 letters, digits, dots, underscores or hyphens.
- An integer `capacity` from zero through eight.
- One through eight distinct `tasks`, each naming an existing requested task key.

Keys are exact and case sensitive. Unknown task names, duplicate members,
duplicate group keys, unsupported properties and oversized raw arrays refuse
before any subset selection. Repeated members are not silently deduplicated.
All resource models and task sites are also validated, including tasks excluded
by a zero-capacity group.

Groups normalize by key and their member lists normalize by task key. Reordering
equivalent tasks, groups or members does not change the modeled constraints or
result identity. Distinct group labels remain distinct declarations even when
they contain the same members. All groups share the existing source, operation,
wall-time and output budgets; each per-subset group check consumes work.

Omitted, null and empty `capacity_groups` preserve the old normalized request,
selection, operation counts, policy, model digest and response shape. Nonempty
groups select policy `joint-complete-tasks-declared-capacity-groups/1`; the complete
normalized groups enter the model digest. The `pp1` continuation binds that model,
the full observation, current session and work allowance. Changing a group name,
capacity or membership invalidates an old page token.

## Exact selection and evidence

The objective remains highest total priority, then greatest complete-task count,
then lexicographically smallest selected task-key list. At most 255 nonempty sets
are considered. The first set satisfying all groups, complete worker and material
requirements, and every hard distinct reserve is selected.

Before subset search, reserve-only infeasibility still excludes every set.
An empty selected set can satisfy every capacity group while the separate reserve
constraint is infeasible; `selected_set_model_feasible` reports the combined
answer. A valid empty set is not successful production.

`capacity_constraints` reports each normalized group, selected members, used and
remaining slots. It explicitly carries `epistemic_state: "assumed"`,
`native_capacity_proven: false` and `reservations_created: false`. This summary
describes the selected modeled set and remains present on every page.

Every combination ranked ahead of the winner retains one exclusion witness.
For a capacity failure, the first exceeded group in canonical key order supplies
the witness. These rows use the existing `rejected_combination` row kind with
`domain: "declared_capacity"` and include:

- The full rejected task set.
- The exact group key and complete member list.
- The selected members contributing to the violation.
- Required slots, declared capacity and the positive excess.
- Explicit assumed evidence and lack of native capacity proof.

Resource failures retain their original Hall-deficient worker/material cuts.
Both kinds appear in the original objective order, after assignment rows, with
no skipped or duplicated higher-ranked combination. The complete ordered
exclusion list enters the evidence digest and pagination. A truncated page never
means the optimization searched only part of the task domain.

## History, authority and compatibility

Current, exact-record historical and offline archive queries use the same model.
Historical reads keep their selected source, routes and record digest while
checking the current session's Query grants. No query acquires another native
observation, samples a watch, changes the current anchor or writes either journal.
Source-health, source-custody and whole-response checks remain with the existing
spatial owner.

The typed adapter API adds `PortfolioConstraints` and `plan_with_constraints`.
Its previous `plan`, `plan_with_reserves` and `plan_at_sites` calls retain the
empty-group behavior. No native field, method, protocol generation, dependency,
production runner or admission permission is added.

## Validation scope

The actual allocator and selector source modules passed 21 latest-nightly Rust
tests with warnings denied in a standalone standard-library harness. The six
new tests include 1,792 small capacity/worker/material models checked against an
independent exhaustive assignment oracle, overlapping and zero-capacity groups,
canonical rejection witnesses, malformed hidden losing models, legacy equality,
shared work exhaustion and reserve-only failure. All prior allocator and selector
tests also passed, including the 4,096-model resource oracle.

The exact query schema passed 135 Python cases: 33 accepted and 102 rejected.
Scoped latest-nightly formatting and whitespace checks passed. Four coherent
adapter integration cases and four actual current/history/archive MCP cases are
registered; their execution is reported separately in implementation status.
These checks do not establish native workshop capacities, live-game performance,
full workspace qualification or production admission.

Focused commands:

```bash
cargo test --locked -p dfmcp-adapter workforce_analysis::portfolio::selection::tests
cargo test --locked -p dfmcp-adapter --test production_portfolio_tests
cargo test --locked -p dfmcp-mcp production::portfolio_tests -- --test-threads=1
python scripts/test_production_portfolio_contract.py
```
