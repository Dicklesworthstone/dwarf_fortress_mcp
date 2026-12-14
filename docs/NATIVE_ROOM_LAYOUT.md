# Native room recipe lowering

The `dfmcp_adapter::room_layout` compiler turns a bounded recipe into a complete
original room intention. It reuses the existing blueprint geometry and produces
an ordinary access-bearing `RoomIntent`. Existing exact-item selection,
placement, joint monitoring and recovery semantics apply to that intention.

## Recipes

| Recipe | Bounds | Furnishings and required terrain |
| --- | --- | --- |
| `BedroomCluster` | 1–24 rooms; each interior at least 2 by 2 | One bed per private room, full interior floors, south doorways, connecting corridors, west entrance spine, and complete one-cell room wall perimeters |
| `OfficeCluster` | 1–24 rooms; each interior at least 2 by 2 | One chair per private room with the same complete enclosure and corridor requirements |
| `Dormitory` | 1–16 beds; 1–8 columns | Shared rectangle of required floors, beds in alternating rows, open northern approaches and a west aisle |
| `DiningPairs` | 1–8 pairs; 1–4 columns | One chair and table per pair, shared rectangle of required floors and connecting aisles |

The origin is the first room's northwest interior tile. Private-room clusters
extend west and north of that origin for their walls and entrance. All geometry
must remain within native coordinates and a single region of at most 4,096
cells, with at most 128 cells per axis and 32 furnishing slots. Larger individual
room dimensions are accepted only if the complete hull and existing blueprint
bounds fit. One-cell private interiors refuse because they cannot retain a
furnishing approach under the declared target-removal model.

Bedroom and office walls include corners, share exact separator cells and omit
only each original south doorway. Shared dormitory and dining templates have no
enclosing-wall predicate. Their required floors and approaches are complete,
but an enclosing shell is not implied. These are the existing Rust blueprint
patterns, not the separately versioned Python `RoomPlan` format. No native room
assignment, zone, ownership or bedroom designation is created.

## Complete immutable output

`compile_with_check(&Request, maximum_work, check)` returns a `Layout` containing
the complete original room and charged work. The request retains fortress
identity, origin, recipe, uniform optional material/subtype/distance constraints
and excluded item IDs. Every generated slot retains those hard constraints.
Slots have stable lexical names such as `bed_0001` and `chair_0001`; input order
of exclusions cannot change the canonical room identity.

The original includes the generated non-target entrance. Before publication,
the compiler removes every furnishing target and checks that every remaining
intended floor and every target's cardinal approach connects to that entrance.
This prevents a recipe from declaring access that its own finished geometry
would block. The check is over intended floors, not an invented game map.

Success uses the existing room version 2 codec. Floors, walls, targets, constraints
and entrance are bound into its identity. There is no new batch, placement,
monitor or recovery encoding. Existing delivery sequencing can strengthen
slot dependencies before the final exact-item room handoff; both artifacts must
use those same effective dependencies.

## Observation and effects

Compilation reads no game state, reserves no item and creates no custody. The
result is an objective, not evidence that floors, walls, inventory or routes
already exist. Observed route allocation, whole-room preflight and later
receipt-linked completion must each establish their own predicates. Missing
observations remain unknown. Existing development native effect profiles
still require fresh review and explicit effect confirmation.

The narrowing callback is checked at entry, through bounded geometry and flood
work, and after canonical codec construction. Work includes prepaid bounded
blueprint construction, masks, connectivity, normalization and encoding. On
cancellation or exhaustion, no partial room or smaller furnishing set escapes.
The local compiler ceiling is one million units; enclosing workflows must
charge compilation against their own shared allowance.

Owning work is `df-native-room-recipes-h3n`, within the observation/dispatcher
beads and WP-PLN-01. Execution evidence is recorded in `IMPLEMENTATION_STATUS.md`;
source presence alone does not establish full workspace or live qualification.
