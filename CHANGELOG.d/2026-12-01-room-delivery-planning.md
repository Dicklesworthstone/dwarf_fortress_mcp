# Plan complete rooms with feasible and lower-cost delivery orders

`review_room_routes.py create` can now sequence complete-room furnishings and
jointly optimize item choice and delivery order. This solves a practical gap:
placing an early table can block access to a chair needed later, even though
every individual route initially exists.

Use `--sequence-deliveries` to retain the original room while adding only
delivery dependencies. Add `--minimize-delivery-cost` for the bounded optimizer;
`--require-optimal-delivery` refuses executable output unless the minimum cost
is proved. `--delivery-search-nodes` accepts 1..4096 and does not replenish the
shared work or deadline.

The complete original room, source and furnishing constraints remain binding.
Rechecks preserve the selected items and frozen order. Default fixed-order v1
behavior and bytes remain unchanged. Offline binding can explicitly opt into
the same added-dependency policy with `--allow-added-dependencies`.

The resulting complete handoff can be used by the existing separately reviewed
durable room batch. Creating or checking the plan does not dispatch placement.

See [usage and examples](../docs/ROOM_ROUTE_WORKFLOW.md) and
[executed validation](../IMPLEMENTATION_STATUS.d/2026-12-01-room-delivery-planning.md).
