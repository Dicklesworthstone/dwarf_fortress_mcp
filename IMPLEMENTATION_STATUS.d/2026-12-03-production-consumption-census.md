# Qualified production population and stock census

Ordinary consumption-aware production, explicit reserves, resource acquisition
stages, reserve continuation demand, and original stock-ledger custody now share
one bounded structural census. Every entity must have its own non-NIL lookup
identity and positive generation. Physical kind aliases such as
`Other("unit")` are refused: those aliases can have the same historical canonical
bytes as a typed unit while disappearing from a typed population scan. Every
edge must also retain its own nonzero lookup identity, and exactly one stock
ledger must exist before inventory or metabolism contributes to planning.

This closes a concrete underproduction case. Hiding one of the seven starter
consumers behind the canonical unit alias could previously reduce a DRINK 59
quota's target from 66 to 65 and omit a complete brewing batch without changing
the source anchor. Duplicate ledgers could similarly select an incidental stock
count or metabolism clock according to entity order. These sources now refuse
before a consumption or reserve prediction is published.

The inspection checks the existing 65,536-record bound separately for entities,
edges, chunks, and events before any complete census. It does not add dependencies,
change the canonical source format, introduce a planner generation, alter valid
quota arithmetic, or upgrade historical stock-only requests. Instant output-goal
truth and ledger custody require qualified structural identities but do not
acquire an unrelated requirement to know every unit's alive status. Consumption
predictions continue to require qualified alive and metabolism facts.

Eight regression groups in `production_consumption_census_tests.rs` exercise
same-hash population aliases, both duplicate-ledger orderings, NIL identities and
zero generations, lookup and physical-kind aliases, resource-stage and reserve
continuation callers, valid later generations with exact source/seal replay,
instant stock truth without unrelated population facts, and the complete-source
bound. Existing production and reserve behavior remains covered by its original
tests.

Validation at this checkpoint: the changed Rust files were formatted and
`git diff --check` passed. Test execution has not yet completed. The full MCP
attempt was interrupted in the upstream `rustix` dependency by SIGKILL before
project source compilation; the execution host then disconnected. A separate
component harness with exact production source, actual owned crate dependencies,
and the repository's pinned external package identities was prepared for focused
execution after recovery. That harness excludes the unrelated transport and
three facade test owners and cannot establish a full MCP, bridge, live game, or
release gate.

Relevant existing work remains under `df-lab-conditional-production-c4p`,
`df-lab-shared-workforce-8n4`, `df-lab-resource-harvest-h2m.3`,
`df-lab-resource-harvest-h2m.4`, and
`df-production-reserve-continuation-r6p`. This change does not expand live
admission or claim those broader work packages are complete.
