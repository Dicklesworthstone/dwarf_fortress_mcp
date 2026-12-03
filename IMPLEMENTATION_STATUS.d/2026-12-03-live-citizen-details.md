# Bounded protocol-1.0 citizen detail inspection

Owning beads: `df-dfhack-bridge-plane-c-pic.3` and
`dfmcp-reality-wiring-proof-4bf.4` remain in progress.

## Implemented scope

The existing protocol-1.0 query tool now accepts `mode: "citizen_details"`.
Agents can page the already observed basic citizen facts together instead of
issuing one forensic explanation for every dwarf. The mode returns native unit
identity, name, race, numeric profession, position and nine basic status flags
as typed values, with the existing canonical identity, generation, revision and
evidence on each row.

The versioned `dfmcp.live-citizen-details/1` projection binds the page to the
exact published capsule, bridge generation, observation tick and native field
paths. Every returned fact must agree with that source and its fixed type.
Unavailable fields retain their presence and epistemic class without exposing
their compatibility value; an omitted name remains unknown rather than an
empty observed name or evidence of absence. Jobs, skills, detailed health,
welfare and labor eligibility are not inferred from the basic flags.

The new view uses the existing whole-row page fitter, current Query authority,
source fencing, wall deadline, token allowance and escaped modern wire ceiling.
Its continuation binds the versioned detail projection, exact session and full
anchor. Legacy summary/citizen/all row shapes and cursor bytes stay on their
original branch. The four tool arguments, eleven registered tools, native
protocol, production runner map and admission posture remain unchanged. Query
performs no new bridge read or game effect.

## Validation at this source increment

- Scoped latest-nightly rustfmt passed for all three changed Rust files.
- `scripts/check_live_mcp.py` passed: eleven tools, six read operations and no
  reachable live effect path.
- `scripts/check_live_read_stack.py` passed its static source contracts.
- `git diff --check` passed.
- Eight new Rust regression functions are authored. They cover typed source
  facts, omitted names, incompatible or unbound facts, hidden unavailable
  values, escaped-name output fitting, exact continuation separation, current
  authority/source rejection, and empty or unpublishable results. Two existing
  whole-roster traversal/default-budget tests also exercise the new mode.

Rust compilation and execution of these new tests are still pending in this
record. The execution host was replaced during setup, and exact dependency
retrieval was still in progress at this cut. Formatting and static checks do
not establish passing Rust tests, runtime transport qualification, native
compatibility, live-fortress correctness, or production admission.

See [the read-path contract](../docs/LIVE_DFHACK_READ_PATH.md) for the query and
provenance format.
