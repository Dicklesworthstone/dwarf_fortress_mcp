# Shared action preconditions in complete plan reviews

Complete resource-room, resource-production, production-reserve continuation
and room-site reviews can share repeated action preconditions through the
optional same-response `dfmcp.plan-precondition-references/1` encoding. The
publisher tries it only after the existing complete predicate representation
still exceeds the negotiated allowance, and keeps it only when it reduces the
serialized response. Fitting reviews retain their original representation.

Every table entry is a complete literal readable predicate tree. Only declared
step-precondition slots contain indices. The decoder checks exact metadata,
first-use order, unique referenced roots and the combined existing node/byte
allowance before expansion. It restores standalone guards before later-turn
caching. Exact inverse equality preserves all other response data and the
sealed plan/archive. A refused or non-saving conversion leaves the packet
unchanged; pending replacement still follows complete publication.

Pending-step references identify both applicable decoders before output-size
accounting. Existing encoded packets retain their representation and can still
use the established historical-objective detail fallback. Unsupported review
envelopes cannot carry either reserved precondition field into publication or
the orientation cache. Commit and Observe retain standalone sealed step
summaries; these presentation hints grant no authority.

Five codec regression groups cover both existing predicate generations,
literal reference-like data, unchanged archives, absent/empty fields,
malformed metadata/indices, recursive tables, aggregate amplification and
atomic refusal. Three publisher regression groups cover exact byte acceptance
and refusal, unchanged current work and goal truth, encoded historical
fallback, and unsupported envelopes. Two orientation groups cover full
precondition retention through Commit/Observe and malformed-proof rejection.
The presentation-only fixture now registers directly with its internal
presentation helper, leaving public session registration and Close fencing to
the server lifecycle tests.

## Executed component verification

At source revision `fca03f590ac7101867fd67b87ffa6c48836fa5e4`, 62 actual-source
component tests passed, with zero failures or ignored tests. These include all
five new guard codec groups, the three publisher groups, and existing
predicate, current-anchor, observation, Agent Turn and temporal-response tests.
A second filtered run passed two exact facade-function components covering
standalone guards through cache/Commit/Observe and malformed-proof clearing,
with zero failures or ignored tests and the other 62 tests filtered.

The runtime was Rust `1.102.0-nightly`, commit
`c82ce15637153c025d29abbaff6035a177361788` dated 2026-11-27.
The temporary harness compiled the unchanged core/world/intent packages and
exact locked Serde dependencies, complete actual modules and tests, exact
rendering/provenance excerpts, and exact facade functions. It excluded the
server-registration wrapper, MCP transport, live startup and native capture.
The two cache components used their own calls into those actual functions;
they were not full public-lifecycle tests.

The precondition codec and its unit-test source previously passed Rustfmt.
Final publisher/cache formatting and full workspace gates remain unexecuted.
Earlier baseline verification passed 494 unchanged core/world/intent library
tests (28/158/308) and reached the missing `br` gate; those baseline tests are
separate from the 64 focused components above.

## Remaining product qualification

Measured complete-room continuation components still refused the default
4,096-token / 16,384-byte allowance after both predicate and guard sharing:
plain/existing workshop 19,135 bytes, connected/existing 20,877 bytes,
plain/setup 21,612 bytes, and connected/setup 23,355 bytes. These are lower-bound
packets with no prior work and with forecasts/native-routing advisory omitted,
not full MCP lifecycle measurements. Guard sharing removed 568–802 bytes in
those fixtures, but the combined program remained oversized.

Complete two-bedroom reviews and the subsequent public lifecycle at the
default allowance remain unestablished. No full workspace, release,
native/live qualification, admission or goal-completion claim is added. The
broader owning beads `df-lab-resource-harvest-h2m.4` and
`df-lab-resource-harvest-h2m.5` remain in progress.
