# Staged room terrain progression

The original staged room planner passed full already-completed excavation
regions back to the phase selector when no installed furniture created holes.
A fully dug room could consequently choose excavation again instead of reaching
furnishing. Explicit staged v2 now validates the original terrain and plans
only cells whose observed terrain differs from the exact dig target.

Identical horizontal runs on consecutive rows are merged into deterministic
rectangles, preserving every completed hole. The search remains within the
existing single-level blueprint and 64-action bounds. Unknown, unavailable or
invalid terrain refuses. Retained furniture remains untouched; original full
terrain, furnishing and access goals remain in the complete project truth.
Factory action programs and their capacity/deadline constraints stay intact.

The corrected planners are `provisioned_room_staged_resources_v2`,
`connected_room_staged_resources_v2` and
`connected_room_stairs_staged_resources_v2`. Their source/continuation
identities use generation /4 and their nested staged workflow uses /2.
Fresh guidance and current workflow regressions use v2. Existing explicit v1
source, canonical bytes, lowering and /3 continuations remain unchanged;
recovery never silently upgrades a retained pursuit. Cross-generation connected
wrappers and continuation envelopes reject. Omitted older defaults also retain
their original behavior.

## Verification

New regression sources cover exact partial terrain, complete original goals,
repair after partial furnishing, bounded fragmented masks, unknown terrain,
legacy action programs and archived v1/v2 continuation identity. Existing
four-phase, factory, forecast and facade regressions now exercise explicit v2.
Two independent source reviews found no blocker. Scoped current-nightly
formatting and whitespace checks passed; both JSON contracts parse, and actual
schema validation accepts matching v1/v2 room and connected requests while
rejecting crossed generations.

The five complete underlying core/world/intent/adapter/lab libraries compiled
on current nightly with 516 stable source hashes, but that result does not
validate these MCP compiler modules. New room component execution and the full
public runtime remain outstanding at this checkpoint after execution-host
interruptions. Full local qualification and real-fortress admission are not
claimed. The complete-room bead remains in progress.
