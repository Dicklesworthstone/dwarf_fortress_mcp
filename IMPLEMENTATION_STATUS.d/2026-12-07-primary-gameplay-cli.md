# Original mining and furnishing through the primary CLI

Owning beads: `df-dfhack-bridge-plane-c-pic.3` and `df-dfhack-bridge-plane-c-pic.4`.

## Functional increment

The standard executable now selects the existing original-goal runtimes with
`serve-gameplay-dev mine` and `serve-gameplay-dev furniture`. Each calls its
existing exact-opt-in and closed-environment validator before starting stdio,
then delegates to the existing server. Original mining and furniture goals,
including shortest-approach and shortest-delivery discovery, are accessible
through the same startup command as the other gameplay profiles.

Selection grants no source, effect, clock or recovery authority. Extra arguments
and production or other-profile state refuse before stdio. Mining retains its
dotted tool names; furniture retains its underscore names. Help, the printed
contract, README and operator instructions document these choices.

The actual-binary regression suite includes both profiles and a fourth test
group for invalid opt-ins, effect/clock switches and forbidden environment
state. Discovery requires each profile's exact eleven tools and sends the
returned name unchanged. Reconstructed assertions now check the actual stable
refusal code and reason; effect/clock diagnostics do not contain the profile's
name. Existing positive Tree and Workshop suites remain.

Two furniture runtime test expectations are also corrected. Identical source
observations are heartbeats and preserve usable seals. A genuine retained
temperature change advances the source and invalidates old continuations.
Changing operator policy outside winning routes preserves the selected choices
and distances but intentionally changes route and selection witnesses; all
other candidate data is still compared exactly. Production behavior is unchanged.

## Verification and limits

Scoped December 7 nightly formatting, whitespace, Python syntax, exact case-count
checks and the workshop static contract checker pass. Its machine-readable
inventory and Rust wrapper both require four CLI test groups. Independent source
review found no remaining dispatch or namespace defect. The full CLI executable
and actual stdio suite have not executed in this session.

The restored furniture component suite passes all 90 tests on the December 7
nightly: 57 runtime/native-owner/clock, 23 presentation, four exact parser and
six Agent Turn tests. This is a fresh run of the current source, with 542 bound
source records and 23 byte-identical copies verified before and after execution.
The compiler is `rustc 1.102.0-nightly (d25cb0721 2026-12-06)`; execution took
25.06 seconds, with no failures or ignored tests. Source manifest SHA-256:
`dd46f987edcc1955f6a7b506a06d1cbbb6554109811725cd5ef91262e78e5912`.

The harness compiles the actual core, world, intent and full adapter libraries,
runtime and presentation modules, and exact parser/admission excerpts. It does
not compile the complete FastMCP transport or primary executable. The raw test
log SHA-256 is `a5d6aace2a78a9d49defd8e4bd12986677b08933ba5d1011b27cdfda8e48d8fe`.
The actual Python schema suite also passes 162 cases (35 accepted, 127 rejected).
No fresh baseline red/green comparison is claimed. Full-workspace, CLI/transport,
native, live-fortress and compatibility/admission qualification remain open.
No owning bead is closed by this increment.
