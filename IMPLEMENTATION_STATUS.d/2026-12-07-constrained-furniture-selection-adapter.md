# Constraint-preserving exact furniture selection

Owning beads: `df-dfhack-bridge-plane-c-pic.3`,
`df-dfhack-bridge-plane-c-pic.4` and `df-dfhack-bridge-plane-c-pic.5`.

## Functional increment

The existing inventory-request path retains constraints but chooses items again.
The existing exact-plan path retains item IDs and dependency order without that
inventory handoff. The new adapter API connects these behaviors: an exact plan
can be validated against its matching request and one complete fresh inventory,
then retained through the existing constrained placement batch.

`Handoff::validate_fixed_plan` is a bounded pure check of normalized slot names,
kinds, targets, dependency sets and exclusions. It is available to an effect
owner before any source acquisition. `Handoff::from_fixed_plan` and
`from_fixed_plan_with_check` validate the fixed IDs against the complete
operations/1.4 source and existing furniture availability policy. They never
invoke matching or substitute another item. An invalid or unavailable selection
is an error, not a complete-model inventory-shortage claim.

The constructor retains the normalized request, exact plan, fresh operations
source, selected native types and attributes, canonical handles, positions and
request distances. Existing `DFMFHA01` and `DFMFBD02` custody is reused; its
ordinary decode, restart, audit and next-placement checks remain in force.
Those formats encode a valid assignment and source evidence, not a proof that
the assignment is globally optimal.

The standalone allocator retains its current semantics. Complete-source
admission, bounded work, one shrinking deadline, current Query authority and
the owner's cancellation callback also govern fixed-plan construction.

## Evidence boundary

All 75 focused actual-source adapter tests passed with zero failures, ignored
or filtered cases. The suite includes nine new fixed-selection groups, existing
handoff/request codecs, durable batch/store checks and joined TCP acquisition
tests. It verifies deliberately non-optimal selections, refusal without
substitution, complete source binding, exact budgets, every foreground callback
refusal, all 32 slots, private batch restart and fresh per-placement guards.

The run used official `nightly-2026-12-08`, reporting
`rustc 1.102.0-nightly (0d885462f 2026-12-07)` at full compiler commit
`0d885462f476c44cfe99dc52f7f32d10210c6d97`. Compilation took 22.95 seconds;
the tests took 34.30 seconds. Latest-nightly formatting and whitespace checks
also passed.

The ignored component harness compiles actual core, world, intent and adapter
production implementations with exact selected private test modules. It omits
179 unrelated adapter test-module declarations in ephemeral copies; those
omissions are recorded rather than counted as executed tests. Its independent
adapter closure verified all 530 original source records and 400 copied records
before and after execution, without relying on concurrently changing MCP files.
Manifest SHA-256:
`392b79e841cec81afdb4add223d8ecbb7e8fc979bfb4256ae3d8f60831c60534`.
Raw log `target/furniture-component-harness/evidence/adapter-initial/tests.log`
has SHA-256
`95a73fc4c8e86bed8646d98b14715d068be1ae3aa382c7feb52c2be549500c09`.
These are focused component results, not full workspace, MCP process, native
plugin or live-game qualification. Prior results retain their original scope.

The fresh inventory becomes the original source retained by this handoff.
Accepting a plan/request pair does not transfer or recertify an older spatial
query's map, route witness or canonical generation. Native furniture captures
retain their separate generation namespace and limited target observations.
Fresh native review, eligibility, operator scope, lease, checkpoint policy and
the original preparation connection remain required for every effect.

No native wire method, effect capability, top-level MCP tool or production
protocol admission is added. Full workspace, native plugin and live fortress
qualification remain separate; the compatibility registry remains empty.
