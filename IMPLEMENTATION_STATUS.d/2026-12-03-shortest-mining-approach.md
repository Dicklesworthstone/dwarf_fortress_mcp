# Complete-domain mining approach selection

Owning beads: `df-dfhack-bridge-plane-c-pic.3`,
`df-dfhack-bridge-plane-c-pic.4`, `dfmcp-reality-wiring-proof-4bf.5`.

`locate_mining_approach.py` now supports explicit
`--selection shortest_approach`. One immutable observed route graph supplies
actual unit-step distances for every eligible rectangle in the complete
requested domain. Selection minimizes `(steps, target_z, target_y, target_x)`
after ordinary native, semantic-scope and protected-block restrictions. It
requires a zero start window and a complete window budget before any Map or
Dig contact. Default first-eligible behavior remains available without a new
selection field.

The scan retains only the best native window bytes and rechecks the exact
winner after all windows. A versioned selection witness binds request geometry,
budget, complete window/origin counts, eligible count, every discovery-window
witness, exact Dig source, Map model/source/staging/scope and selected rank,
window, native observation and path. Late source drift, contradiction, budget
exhaustion, authority revocation, winner drift or final Map-bracket failure
refuses the complete result without falling back to a previous candidate.

This minimum concerns eligible candidates observed during the bounded scan.
Nonwinning native fields are not continuously revalidated. Atomic-snapshot,
continuous-stability, unit-specific pathfinding, global unreachability and
excavation-safety claims remain false. No new native protocol or effect
permission is introduced; the selected target uses the existing ordinary Mine
preparation and review.

## Executed verification

All 65 focused Python tests pass: 47 preceding mining model/workflow/boundary
tests, seven new selection workflow tests and eleven independently authored
oracle groups. The oracle includes 512 exhaustive small-grid cases, exact
origin partitioning, detours, multiwindow ties/seams, maximum 8x8 targets,
paired stairs, z-level ties, jobs and late source/winner failures. New real
fragmented TCP/child-CLI checks exercise both complete shortest selection and
withdrawal after the final Map bracket changes.

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -m unittest \
  test_locate_mining_approach test_dig_target_approach \
  test_mining_approach_boundaries test_dig_target_locator test_dig_locator_scope \
  test_mining_selection_oracle
```

Five complete default-mode results were executed against the actual three
production modules from published predecessor
`fa9281f0bc77f9ad981488f7a761a102440eee5b` and the new modules. Connected and
isolated targets, partial empty pages, resumed discovery and semantic handoff
were byte-identical, including path/witness commitments. An independent reviewer
also reconstructed all-window and final proof hashes, and verified that changing
a valid nonwinning Dig-only priority changes both selection commitments while
leaving the target, path and exact winner unchanged.

One new oracle fixture initially tried to construct a nine-wide terrain patch
through the native eight-wide target helper. Replacing that fixture with an
independent coordinate set fixed the fixture; no production behavior or bound
was changed. No Rust installation or build was attempted for this increment.

The executable checks use actual Python production code and explicit native
test peers. They do not establish real DFHack SDK/ABI, game behavior, Rust/MCP
transport, full-workspace qualification or compatibility admission. The broader
beads remain in progress.
