# Observe laboratory excavation through retained conditions

Add `laboratory_terrain_count` to the laboratory condition grammar so an agent
can monitor an exact excavation mask without retaining a specific action
handle. The same condition supports preflight, foreground watches, selected
watch waits and retained-history replay.

Canonical terrain decoding, interval counts and shared mask/work bounds keep
missing cells unknown. The native watch policy rejects this separate
laboratory condition. Full scope and execution limits are recorded in
[implementation status](../IMPLEMENTATION_STATUS.d/2026-11-28-laboratory-terrain-conditions.md).
