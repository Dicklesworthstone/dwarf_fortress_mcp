# Constrained exact furniture intake through MCP

Owning beads: `df-dfhack-bridge-plane-c-pic.3`,
`df-dfhack-bridge-plane-c-pic.4` and `df-dfhack-bridge-plane-c-pic.5`.

## Functional increment

The existing durable furniture batch host accepts `furniture_plan` and
`furniture_request` together. The only permitted multiple-intent combination
is this exact pair; selection and declared-room intake remain standalone.
An existing batch still reopens with all intent arguments omitted.

Before any native contact, the server checks the complete normalized slot names,
kinds, targets, dependencies and excluded item IDs. One fresh trusted
operations/1.4 capture then qualifies the selected items through
`Handoff::from_fixed_plan_with_check`. The production intake dispatcher cannot
fall back to allocation when a supplied fixed plan fails. Only the unchanged
request-only path can return a complete-model shortage.

The selected IDs, normalized plan bytes and digest remain exact, including
strengthened delivery dependencies. Route-allocation clients must supply the
top-level effective request; an earlier pre-sequencing request may describe a
different graph and is refused. The existing handoff, batch store, child journal,
source guards, restart behavior and fresh placement review retain the original
request and the newly observed item attributes.

This is implemented in `build_placement_server`, the dedicated durable batch
owner. Run its existing configured development executable with
`cargo run --locked -p dfmcp-mcp --bin dfmcp-build-placement-dev-server`.
The operator setup and exact argument handoff are documented in
[`FURNITURE_HANDOFF_MCP.md`](../docs/FURNITURE_HANDOFF_MCP.md).

## Executed component evidence

All 95 focused MCP component tests passed with zero failed, ignored or filtered
cases. Four new tests compile the unchanged production intake module and cover
non-optimal fixed selections, effective dependency and plan identity, refusal
without fallback, legacy complete/shortage outcomes, shared work and current
owner cancellation. The actual room parser test checks all 16 input masks.
The remaining 90 groups cover existing semantic runtime, clock, discovery,
presentation, parser and Agent Turn components.

Together with the preceding adapter increment, 170 focused Rust tests passed:
75 adapter and 95 MCP component tests. The adapter evidence remains separately
bound in [its status entry](2026-12-07-constrained-furniture-selection-adapter.md).
These counts do not import results from earlier source revisions.

The MCP run used official `nightly-2026-12-08`, reporting
`rustc 1.102.0-nightly (0d885462f 2026-12-07)` at full compiler commit
`0d885462f476c44cfe99dc52f7f32d10210c6d97`. Compilation took 8.90 seconds;
the tests took 13.60 seconds. Scoped latest-nightly formatting and whitespace
checks passed.

The ignored component harness preserves actual production dependencies and
full intake, runtime, presentation and Agent Turn files. Parser and provenance
declarations use recorded exact source excerpts with the required imports.
Unrelated adapter test-module omissions remain confined to ephemeral copies.
All 1,399 original source records, 422 copied records and exact excerpts were
verified before and after execution. Manifest SHA-256:
`00d1af11aae907b4ad34ad87041a8a1803859fd55be52fc76a19e7101f1810e8`.
Raw log `target/furniture-component-harness/evidence/mcp-initial/tests.log`
has SHA-256
`3909de04637c2de731b6c7dd542540870265f232cee7805042e684688c5b7e02`.

Python AST/import and independent fixture checks passed. The fixed fixture
deliberately selects items 43 then 42 in lexical slot order and executes `b, a`:
its geometric cost is 11, while automatic allocation chooses 42 then 43 at cost
9. Request and plan roundtrips preserve their digests. Both machine contracts
agree on all 16 argument-presence masks.

## Remaining evidence and behavior boundaries

The Python native-host process suite now has 13 methods, including four new
fixed-selection regressions, but those process methods have not executed in
this increment. The complete FastMCP server composition, stdio transport and
Asupersync owner-context suite were not compiled or executed by the focused
component harness. Full workspace, native plugin and live-game qualification
remain open; component evidence is not a release or production-admission receipt.

Fresh operations evidence becomes the handoff's retained source. This does not
authenticate continuity with an earlier spatial query's canonical generations,
revalidate historical delivery witnesses, or make `max_route_steps` a native
effect precondition. Inventory is not reserved. Every placement still requires
the existing fresh native observation, scope and source checks, explicit review,
checkpoint policy and original preparation connection.

The frozen 11-tool MCP surface, native wire methods, protocol map and effect
authority are unchanged. The compatibility registry remains empty. No bead is
closed by this bounded increment.

## Final boxed-result correction

A matching-nightly exact-source Clippy check diagnosed a build-blocking
`large_enum_variant` warning in the new intake result: its complete payload was
at least 552 bytes and its shortage payload at least 896 bytes. Both payloads
now use boxes, and the owner unwraps the complete value at the same handoff
boundary. The warning is fixed without suppressing the lint.

The corrected actual `intake.rs` passes the direct Clippy check with warnings
denied against the existing actual core and adapter metadata. Its SHA-256 is
`e71a4c18f977958ee546a80252486a4691d73cc7c4659b699e629af67527fb17`.
This check is scoped to that module, not the complete FastMCP host.

After an executor interruption, a recovered final run passed all 95 MCP
component tests with zero failed, ignored or filtered cases. Compilation took
6.69 seconds and tests took 12.30 seconds. All 1,399 original records and 422
copies were verified after the run. Final manifest SHA-256:
`b86e7a6effc5320a290e827d8497fe3104d1467e80a1cdf0186af3699b6fc68b`.
The final raw log is
`target/furniture-component-harness/evidence/mcp-boxed-recovered/tests.log`,
SHA-256 `c6a83a31e3e9b2e6d82050748eb51e8b78d544dd7a8795ad80077b2f035375ed`.
The interrupted attempt is not counted. The independent 75-test adapter source
closure was reverified unchanged, retaining the combined 170-test scope.

Required broader checks were attempted on clean published commit
`b25683e0678dfa3bee1541581f41ef5d8093b0bd` before this layout correction.
`verify.sh` passed its preceding static and dependency-policy checks, then
stopped because the environment lacked `br` at bead coverage. The bounded
`qualify_local.sh` attempt passed its preceding static and dependency gates
and reached its 60-second limit during repository-integrity tests. It produced
no qualification receipt. These attempts are not final-head qualification;
the final correction retains the component-only evidence boundary above.
