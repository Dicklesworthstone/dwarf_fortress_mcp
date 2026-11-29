# Laboratory defense membership identity — 2026-11-28

Work item: `df-predicate-evidence-authority-r7m` (remains in progress).

## Implemented behavior

The civilian census and reference combat share
`dfmcp_world::laboratory_civilian::laboratory_entity_identity`. Resolution requires
a current entity whose lookup key matches its nonzero record ID, a nonzero
generation and the requested canonical kind name. This preserves existing
canonical Squad/Burrow aliases while refusing dangling or mismatched references.

For each living unit, combat accepts an omitted squad field, qualified Null, or
a qualified entity reference to a current Squad. A true `burrow.<id>` requires a
canonical nonzero decimal ID and a current Burrow. Qualified false memberships
remain nonprotective even when the referenced burrow no longer exists. Dead
units do not require or contribute defense memberships. Existing laboratory
fact provenance and observation-time qualification remains mandatory.

Validation runs before combat arrivals, damage and deaths. Earlier phases may
have changed the caller's transaction shadow; the established advancement
contract requires that shadow to be discarded on refusal. No refused shadow is
published as a canonical world. Additional identity lookup work is charged to
the existing bounded effect timeline. No action encoding, native capability or
combat damage/cadence rule changes.

## Regression coverage and evidence

`crates/dfmcp-intent/tests/combat_membership_identity.rs` adds seven integration
tests through the public advancement and civilian-census APIs. They cover
unresolved/wrong-kind/zero-generation references, malformed true membership
keys, valid later generations and canonical aliases, actual burrow protection,
partitioned advancement, false dangling memberships, absent squad defaults and
dead units.

Both changed production sources and all seven test sources were independently
reviewed against their current callers and constructors. The execution service
became unavailable before these final Rust sources could be compiled, formatted
or tested. These are authored regressions, not passing execution results.

Earlier checks on baseline `28386a0a95d82c4f14bb8d9a6aa6e36e284906e3`
passed 28 core tests, compiled the world library with warnings denied, checked
34 dependency declarations and checked coverage of 22 work packages. The world
test-binary build was killed with exit 137. Those results do not qualify this
change. Full Cargo resolution was separately blocked by the uncached exact
`fastmcp_rust` pin and missing locked registry packages. No dependency pins were
changed. Full `scripts/verify.sh` and `scripts/qualify_local.sh`, final-source Rust
execution and latest-nightly qualification remain pending. No native/live or
production admission is claimed.
