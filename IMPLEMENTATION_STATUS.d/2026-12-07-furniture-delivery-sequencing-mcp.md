# Furniture delivery sequencing: current spatial MCP query

## Functional scope

The closed `dfmcp.query/1` furniture route query now accepts the optional
boolean `sequence_deliveries`, defaulting to false. The adapter implementation
is described in [its status record](2026-12-07-furniture-delivery-sequencing-adapter.md).

Opt-in queries keep the initial distinct-item allocation and all hard
constraints. A feasible canonical order preserves the placement artifact.
A repaired order adds dependencies and returns a complete effective request
and exact-item plan. Every delivered route names its placement prefix, path
witness and route-step cost. Initial allocation cost and actual-prefix delivery
cost remain separate. The original and effective request/plan identities are
bound into the sequence and analysis evidence.

A blocked fixed assignment produces `delivery_order_blocked` with no ordinary
executable plan, no plan digest and no partial delivery certificate. Its
diagnostic assignments describe the initial candidate model. It is not an
inventory-shortage claim or proof that no alternative item selection works.
Initial shortages and unestablished targets skip sequencing and retain their
own explanation.

The presenter uses the same source admission allowance, cumulative work owner
and nonrenewing deadline as the adapter and reserves output independently.
Oversized complete results are refused. No additional top-level MCP tool,
native method, protocol generation, effect capability or admission is added.

## Exact handoff

Use the returned `furniture_plan` to retain selected item IDs and effective
dependencies in the existing native furniture workflow. The Python batch
runner's `--plan` provides the corresponding exact-plan handoff. Supplying a
`furniture_request` or `room_request` runs a fresh geometric allocation and can
choose different items, so it does not retain this sequence's fixed assignment.

The plan artifact retains IDs, targets and dependencies. It does not carry
material, distance or route constraints as future native preconditions.
Retain the effective request, observation and witnesses for review and require
the ordinary fresh native plan/revalidation path. Captured candidate routes
do not establish native hauling, future accessibility, custody or effects.

## Executed component evidence

The focused original-source Rust run passed **177 tests**, with zero failures,
ignored tests or filtered cases: 90 runtime/presentation/parser/AgentTurn groups,
63 adapter groups and 23 shipping spatial query groups, plus one independent
predecessor compatibility group. The adapter portion includes all 13 original
sequencing groups and their 500-instance independent ordering oracle. The query
portion includes all 11 new sequencing groups.

The compatibility group compares complete serialized omitted/false results
with the exact predecessor presenter from
`e42da05241ed61c68ea89e3fe68dfe5ef27ea014`. Safe allocation, a corridor,
shortage and an unknown target all retained every output byte.

The run used the original surviving formatted files, not temporary source
reconstructions. Before/after verification preserved all 556 current source
records, 41 exact source/fixture copies, 13 generated/harness records and two
exact historical predecessor sources. No source mismatch or mutation occurred.

The harness compiles the actual full core, world, intent and adapter libraries,
complete runtime/presentation modules, and actual current and predecessor query
implementations. Private allocator tests use exact module copies;
parser/admission/anchor dependencies use documented exact excerpts. It does not
qualify the complete original adapter unit-test target, FastMCP transport or
executable, full workspace, native plugin or live game.

Commands, from the repository root:

```bash
python3 -B target/furniture-component-harness/refresh_sequence.py --scope combined
python3 -B target/furniture-component-harness/run_sequence.py --scope combined
```

The runner uses locked/offline Cargo, one compiler job and disabled debug and
incremental compilation. The December 7 nightly reports:

```text
rustc 1.102.0-nightly (d25cb0721 2026-12-06)
rustc commit: d25cb07212941b71917f49611ea55e2472ac2f40
cargo 1.102.0-nightly (17f7fa48a 2026-12-05)
host: x86_64-unknown-linux-gnu
```

Execution exited 0 in 30.830611408 seconds, including compilation. Evidence is
retained in `target/furniture-component-harness/` as
`sequence-combined-results.json`, `sequence-combined-tests.log` and
`sequence-combined-source-manifest.json`.

- Manifest SHA-256:
  `6198e8431b9f753609b6ba932f4b92cebaf9e7c8c84975bc2f4e0488c8f06634`
- Raw log SHA-256:
  `a4b1a044df39d5b2409a97abf420b27b9453647e3bd841ee7806f7cfca435c3b`
- Results JSON SHA-256:
  `fa536fb0ab64d990b7c70ff9ab1c24005e385ce4d0639d5520ebff083e4abc82`

The unchanged Python sequence/reference/review/CLI suite also passed all 33
tests before the temporary host outage. Those tests establish reference
component behavior separately from the executed Rust component evidence above.

Full workspace, transport, native SDK, live fortress and admission qualification
remain open. Owning beads are `df-dfhack-bridge-plane-c-pic.3`,
`df-dfhack-bridge-plane-c-pic.4` and `df-franken-storage-mvcc-54h.4`.
No bead is closed; the compatibility registry remains empty.
