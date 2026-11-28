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

Independent source review found no remaining blocker. The precondition codec
and its unit-test source passed current-nightly Rustfmt during a brief executor
recovery. Intermediate publisher versions were also formatted; final small
publisher/cache refinements were source-reviewed but not re-formatted. The
execution host disconnected again before any new Rust test could compile or
run. Earlier current-nightly baseline execution passed 494 unchanged
core/world/intent library tests (28/158/308); that result does not validate this
MCP change. Baseline verification reached the missing `br` gate.

Complete two-bedroom reviews and the subsequent public lifecycle at 4,096
tokens remain unestablished. No full workspace, release, native/live
qualification, admission or goal-completion claim is added. The broader owning
beads `df-lab-resource-harvest-h2m.4` and
`df-lab-resource-harvest-h2m.5` remain in progress.
