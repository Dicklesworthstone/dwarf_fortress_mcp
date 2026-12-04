# Available furniture stock targets

Owner: `df-native-stock-target-3m9`.

The finite stock planner supports an explicit available-furniture quantity
policy. It answers how many observed beds, chairs or tables belong to the same
conservative supply set used by the furniture allocator. Installed furniture,
items held by buildings, job attachments and otherwise unavailable furniture
cannot satisfy this policy merely because an Item record exists.

## Shared supply meaning

`InventoryQuantityPolicy::AvailableFurniture` uses the existing
`direct-ground-unattached-singleton-furniture/1` classifier. A counted item must:

- Have exactly type `BED`, `CHAIR` or `TABLE`.
- Have only the observed ground flag, with no other projected flag set.
- Have no container, building holder, observed contained item or actual job
  attachment anywhere in the complete census.
- Be one singleton item, with known material and bounded ground coordinates.

Each qualifying item contributes one unit; every other item contributes zero.
The default `AllObservedTypeStackUnits` policy still sums every matching
observed stack, with its previous semantics and exact canonical bytes. The
available policy rejects the door recipe because the furniture supply and
placement path does not support doors.

The shared supply policy does not include a particular room's location, material
or subtype constraints, requested exclusions, route or distinct-slot matching.
A stone table may satisfy a generic TABLE stock target even when the finite
order recipe is wooden_table. A final furniture allocation must still establish
that the complete requested set of slots can be filled. Stock is not reserved,
and current availability is not native placement eligibility or attribution to
the order that was inserted.

## MCP requests and fixed project goals

The combined `serve-gameplay-dev labor-order` consumer accepts the optional
closed `quantity_policy` field in both `stock_target` and `stock_targets`:

```json
{
  "kind": "stock_target",
  "quantity_policy": "available_furniture",
  "expected_observation": "<latest observation.seal>",
  "units": ["<observed canonical citizen ID>"],
  "labor": "CARPENTER",
  "recipe": "wooden_bed",
  "minimum_stack_units": 7,
  "max_order_amount": 10,
  "deadline_tick": 12000,
  "poll_interval_ticks": 10,
  "stable_samples": 2
}
```

Omitting the field or supplying `"all_observed_type_stack_units"` preserves
the existing count and canonical request bytes. `"available_furniture"`
selects the supply rules above. Null, unknown values and per-target policy
overrides refuse. The established `minimum_stack_units` field name remains;
with this policy its units are qualifying singleton furniture items. The same
policy governs every target in a portfolio. Only `wooden_bed`, `wooden_chair`
and `wooden_table` are supported; an available-furniture door target refuses
the whole request.

For example, ten observed beds of which six are installed and four meet the
available supply rules produce a deficit of three for the request above.
Already met goals use the ordinary read-only stock watch; positive goals use
the existing finite-order executor, with optional `assign_labor=true` and
separate confirmation of each step. Current reports, retained summaries and
watch identities expose `inventory_semantics="available_furniture"` so the
count cannot silently regain the legacy meaning.

A native resource project's immutable scalar or portfolio `goal` accepts the
same optional `quantity_policy`. Recommended child Plan requests retain that
field. Changing it after the parent goal or child original is fixed refuses,
including after a no-work result, stock-goal continuation or recovery. Both
all-met portfolios and initially met targets in a mixed portfolio keep the
availability requirement.

Scalar originals seal the policy in the typed inventory predicate and exact
assessment witness while retaining their existing `Stock target/1` or `/2`
layout. Available portfolio originals use `Inventory targets/3` for existing
workers and `/4` for explicit labor assignment, with separate identity domains.
Legacy portfolio `/1` and `/2` bytes and meanings remain unchanged. Recovery
checks the marker, every original assessment and all retained minimum predicates
against the same policy; it never substitutes a new count or target.

## Source-qualified adapter API

Create `InventoryBaselineProjection::new_with_quantity_policy` using the exact
original canonical anchor, complete native Operations capture, selected
quantity policy and current operation context. The existing `new` constructor
retains the legacy policy.

The available projection adds one private local quantity field,
`available_ground_furniture_units_v1`. Its certified derivation names the
existing supply policy and binds the digest of the entire validated Operations
capture, including unrelated rows, item relationships, attachments and native
source identity. It does not add a native wire field or change a globally
published Operations snapshot.

An independent source owner must check the exact world, site, software,
incarnation, paused tick and complete census before issuing the matching
`EvidenceSource::CertifiedDerived` grant. The projection's
`certified_sources()` reports constructed provenance; it is not an authority
issuer. Even a complete empty available-furniture census requires that exact
grant. Missing, substituted or unqualified evidence refuses initial sizing and
withdraws a watch sample instead of becoming zero stock.

`stock_target` then calculates the same bounded deficit:

```text
amount = max(requested minimum - qualified available count, 0)
```

A met goal has no order; an over-limit deficit refuses the whole proposal.
Positive deficits retain the existing competing-production-job checks. The
resulting typed inventory increase carries the available quantity field and
the exact original baseline/source frontier. Planning, revalidation and later
proof cannot substitute a count of all stacks.

## Stable proof and recovery

The selected quantity policy is immutable original goal data. Available
assessments use a separate version-two domain and policy tag; the established
version-one assessment bytes remain unchanged. Equal numeric counts under
different policies have different witnesses and predicates.

Both scalar and complete-portfolio no-work watches retain the policy through
fresh samples and authenticated historical checkpoints. All targets in a
portfolio use one policy and one complete census. Losing availability resets
an unfinished stability interval just as losing inventory does. A repeated
tick cannot add a sample, an old achievement is not current truth, and recovery
restores no current sample or unfinished streak.

The original order-goal projection and complete-parent minima also recognize
the policy. A mixed-policy original is refused. Initially met portfolio targets
remain availability requirements even though they create no order. Their
independently qualified current findings report the selected policy alongside
the count and truth.

The adapter preserves deadlines, cadence, source fences, exact native keys,
separate confirmation and ordinary reconciliation. It adds no native protocol,
public MCP tool, clock permission, maintenance loop or production admission.

See [finite stock targets](NATIVE_STOCK_TARGET.md) for the complete original
custody model. Exact execution scope is recorded in `IMPLEMENTATION_STATUS.md`.
