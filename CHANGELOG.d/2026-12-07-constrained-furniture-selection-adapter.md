# Retain constraints around an exact furniture selection

Add fixed-plan handoff construction alongside the existing request allocator.
A caller can retain the exact items and dependency order chosen by a global or
route-aware planner while preserving material, subtype, exclusions and distance
constraints through the existing durable placement workflow.

The pure pair validator requires identical normalized slot names, kinds,
targets and dependencies and rejects excluded selections before native contact.
The constructor checks every selected item against one complete fresh operations
capture, without matching again, substituting items or manufacturing a shortage.

Successful selection uses the existing handoff and allocation-backed batch
formats. Fresh placement captures and restart continue to enforce the retained
item attributes, source binding, clock/ID horizons and request constraints.
The fresh inventory becomes the handoff evidence; an earlier spatial route
witness remains historical and is not native placement authority.

See [the adapter contract](../docs/FURNITURE_HANDOFF_RUST.md) and
[implementation status](../IMPLEMENTATION_STATUS.d/2026-12-07-constrained-furniture-selection-adapter.md).
