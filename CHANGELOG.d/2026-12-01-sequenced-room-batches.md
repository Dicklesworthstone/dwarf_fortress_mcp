# Preserve sequenced room plans through durable execution

Complete-room handoffs can now retain a route review with additional delivery
dependencies. This lets a furnishing plan move an item before another placement
blocks its source while retaining the complete original room and all original
constraints.

The opt-in v2 parent is checked by its own schema, policy and digest domain.
Existing v1 artifacts and default creation remain byte-compatible. The selected
items and effective order stay fixed through current rechecks and durable batch
reopens.

Room-backed batches preserve this parent while using the existing per-placement
review, native preparation, synchronized dispatch and room gates. Lost replies
recover the original child key; they do not trigger a new selection or placement.

See [the handoff API](../docs/ROOM_ROUTE_HANDOFF.md),
[durable batch usage](../docs/ROOM_ROUTE_BATCH.md) and
[executed evidence](../IMPLEMENTATION_STATUS.d/2026-12-01-sequenced-room-batches.md).
