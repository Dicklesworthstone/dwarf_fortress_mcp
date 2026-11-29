# Finish room phases without re-digging completed terrain

Opt into `provisioned_room_staged_resources_v2` or its connected/cardinal
and paired-stair counterparts. After excavation completes, a fresh continuation
can review the exact furniture-installation phase. Partially completed terrain
is split into deterministic bounded remaining regions; existing installations
and all complete original room/access goals remain intact.

Archived staged v1 plans retain their original lowering and continuation
generation. The new behavior is explicit and is not a silent recovery upgrade.
Schema, formatting and source reviews passed; execution scope is recorded in
[implementation status](../IMPLEMENTATION_STATUS.d/2026-11-28-room-phase-progression.md).
