# Live DFHack read path

## Status

This document describes the first game-facing implementation slice. The source now contains:

- a genuine DFHack plugin built with `dfhack_plugin(... PROTOBUFS ...)`;
- exactly two plugin RPC methods, `Handshake` and `ReadObservation`;
- loopback bearer authentication and per-client nonce binding;
- a safe-Rust client for DFHack's native remote protocol;
- dependency-free protobuf-Lite encoding/decoding for the exact admitted messages;
- bounded citizen pagination;
- a canonical `LiveObservationCapsule` whose identity is independent of pagination;
- static gates that reject mutation paths, remote enablement, custom framing, and contract drift.

None of that proves that the plugin has compiled against the current local DFHack checkout or run
against a disposable fortress. Until those acceptance runs produce evidence for the exact source
revision, `IMPLEMENTATION_STATUS.md` remains authoritative: this is unqualified source, not a
supported live adapter.

## Why this path

DFHack already supplies the correct extension mechanism. A plugin may export
`plugin_rpcconnect`, return an `RPCService`, and register typed protobuf functions. The DFHack
remote server performs transport negotiation, method binding, request framing, core suspension,
protobuf parsing, and result framing. Replacing that with a parallel socket daemon would create a
second lifecycle, authentication, framing, compatibility, and suspension protocol without buying
anything useful.

The live path is therefore:

```text
Rust process
  → loopback TCP connection to DFHack remote server
  → DFHack native handshake (DFHack? / DFHack!, protocol 1)
  → CoreService.BindMethod for dfmcp_bridge.Handshake
  → CoreService.BindMethod for dfmcp_bridge.ReadObservation
  → authenticated plugin Handshake
  → one or more authenticated ReadObservation pages
  → strict Rust validation
  → ObservationAssembler
  → immutable LiveObservationCapsule
  → canonical world projection
  → Agent Turn Packet
```

A transport result is never itself an observation. Publication occurs only after the complete
capsule validates.

## Native plugin

Location:

```text
bridge/dfhack-plugin/
├── CMakeLists.txt
├── proto/DfmcpBridge.proto
└── src/dfmcp_bridge.cpp
```

Protocol V1 registers only:

```text
Handshake
ReadObservation
```

There is deliberately no pause, resume, dig, teleport, Lua, command forwarding, keyboard input,
or arbitrary memory mutation method. Mutation will be a separate protocol generation and a
separate acceptance gate. A read-only plugin is much easier to reason about, fuzz, deploy, and
withdraw.

### Data returned

Handshake returns:

- exact bridge protocol and implementation versions;
- exact DFHack and Dwarf Fortress versions;
- bridge process generation;
- world-loaded and fortress-mode posture;
- the exact supported method set;
- the echoed client nonce.

Observation returns:

- bridge generation and nonce;
- world-loaded and fortress-mode posture;
- pause state;
- world year and year tick;
- world name and save folder;
- site ID;
- total citizen count;
- canonical page offset and completeness;
- bounded citizen records sorted by stable unit ID.

The first roster intentionally avoids direct reads through unstable generated military/squad
fields. It uses supported `World`, `Units`, and `Translation` module APIs plus stable unit basics.

## Authentication and threat model

The plugin reads `DFMCP_BRIDGE_TOKEN` from the Dwarf Fortress/DFHack process environment. The
client presents the same 32–256 byte value with every method. Comparison is length-padded and
constant-time with respect to token contents. The token is never returned, logged, formatted by
Rust `Debug`, or included in a capsule.

The client also supplies a 16–64 byte nonce. The bridge echoes it in every response, and the Rust
client rejects any mismatch. The nonce prevents a response for one negotiated client context from
being silently accepted by another.

This is a loopback bearer boundary, not a host-compromise boundary. It protects against accidental
or unauthenticated callers that can reach the local DFHack remote port. It does not protect against
a process that can inspect the DF process environment or memory, attach a debugger, read the
client's memory, or replace either binary. Host isolation and process ownership remain deployment
responsibilities.

The plugin does not request `SF_ALLOW_REMOTE`. The supported posture is loopback only.

## Rust wire client

`crates/dfmcp-adapter/src/dfhack_rpc.rs` implements:

- the 12-byte DFHack handshake header;
- the native-layout 8-byte message header (`i16 id`, two padding bytes, `i32 size`);
- `BindMethod` request/reply messages;
- bounded protobuf varints, ZigZag integers, booleans, strings, bytes, nested messages, and unknown
  field skipping;
- duplicate required-field rejection;
- exact version, method-set, nonce, generation, offset, ordering, and completeness checks;
- 8 MiB ordinary reply ceiling and 64 KiB text-notification ceiling;
- token-redacted credential formatting;
- graceful DFHack quit framing.

The module accepts an already connected `Read + Write` stream. It does not create a socket, spawn a
thread, select a runtime, or hide deadline/cancellation policy. The caller must supply those under
the project's structured-concurrency context.

## Pagination and canonical identity

Citizen pages are transport artifacts. `ObservationAssembler` requires:

- one bridge generation;
- identical summary fields on every page;
- contiguous offsets from zero;
- stable total count;
- strict unit-ID order inside and across pages;
- no empty nonterminal page;
- no page after completion;
- complete final coverage.

Canonical bytes contain a domain separator, bridge manifests, summary fields, ordered method set,
and every citizen field in fixed order with little-endian integers and length-prefixed UTF-8.
They do not contain token, nonce, TCP details, method IDs, page size, page boundaries, or response
arrival timing.

Therefore:

```text
same semantic observation + different valid pagination
    ⇒ identical canonical bytes
    ⇒ identical SHA-256 capsule digest
```

That property is tested directly.

## Installation into a DFHack source build

The plugin is intended to be copied or symlinked into a compatible DFHack source tree under its
`plugins/` directory, then built by DFHack's own CMake configuration. A qualified integration
script must eventually automate this without modifying an existing user installation in place.
The required shape is:

```text
<dfhack-source>/plugins/dfmcp_bridge/CMakeLists.txt
<dfhack-source>/plugins/dfmcp_bridge/proto/DfmcpBridge.proto
<dfhack-source>/plugins/dfmcp_bridge/src/dfmcp_bridge.cpp
```

Before starting Dwarf Fortress/DFHack, provision a high-entropy token in the process environment:

```bash
export DFMCP_BRIDGE_TOKEN='<at least 32 random bytes>'
```

Do not place the token in repository configuration, command history, logs, MCP arguments, or a
capsule. The future installer should accept a protected token file or process supervisor secret
and inject it without printing it.

The DFHack remote server must be running on loopback. The project assumes the standard DFHack
remote handshake and default port 5000 unless an explicit local configuration says otherwise.

## Acceptance ladder

Source shape is Gate R0, not live evidence.

### R0: static contract

`python3 scripts/check_dfhack_bridge.py` proves only that:

- the registry, proto, C++, Rust client, and capsule remain aligned;
- exactly two RPC methods are registered;
- both are authenticated and read-only;
- no remote flag or known mutation/command route appears;
- the obsolete socket header is absent;
- bounds and canonical capsule laws remain represented.

### R1: native build

Build the plugin inside the pinned DFHack source tree on Linux. Record:

- DFHack source commit;
- Dwarf Fortress version;
- CMake generator and compiler versions;
- generated protobuf sources;
- plugin binary SHA-256;
- complete compiler output;
- symbol inventory proving the two RPC registrations and absence of mutation exports.

### R2: handshake matrix

Against a disposable DF process, prove:

- missing token rejected;
- configured token shorter than 32 or longer than 256 rejected;
- presented short, long, and wrong token rejected;
- correct token accepted;
- short, long, and mismatched nonce rejected;
- protocol mismatch rejected;
- exact method and version manifests returned;
- no token bytes appear in stdout, stderr, structured logs, doctor bundle, or crashpack.

### R3: read determinism

Pause an unchanged disposable fortress and run:

- two identical one-page reads;
- the same roster using page sizes 1, 2, 7, 64, 256, and 4096;
- reads with names included and omitted as distinct declared projections;
- offset-at-total and offset-beyond-total requests;
- hostile oversize requests.

For identical projections, canonical capsule bytes and digests must match exactly. Page
concatenation must equal a single sufficiently large page.

### R4: restart and drift

Prove that:

- plugin/process restart changes `bridge_generation`;
- an old client rejects new-generation pages;
- world unload and non-fortress modes fail explicitly;
- fortress summary drift between pages aborts the capsule;
- no partial capsule is published;
- a new clean handshake can resume.

### R5: agent orientation

Project one capsule through the semantic world model and verify that a cold agent receives:

- exact live provenance and versions;
- one canonical anchor;
- pause/year/site/citizen summary;
- complete versus partial coverage semantics;
- bounded citizen drill-down references;
- no mutation affordance unless a separately qualified mutation adapter exists;
- explicit uncertainty for every unobserved domain.

Only after R1–R5 pass for named versions may the read-only live adapter become `experimental`.
`Supported` requires the wider compatibility, recovery, security, and release gates in the master
plan.

## Page the published citizen roster

The protocol-1.0 `fortress_query` tool accepts `mode: "summary"`, `"citizens"`,
`"citizen_details"` or `"all"`, with optional `limit` and `continuation`. The default page limit is
32, bounded by the session entity allowance; an explicit limit is 1–256 within
that allowance. Querying reads the current published capsule and does not take
another native observation.

```json
{"session_id":"<opened-session>","mode":"citizens","limit":20}
```

Copy a non-null `continuation` into the next call with the same session and mode,
or follow the returned complete `next_query.arguments`. The page size may change.
The continuation binds the session, complete source anchor (including state hash
and game tick), selection, fixed row projection and exact next offset. A changed
observation, session or mode requires restarting the query; raw adapter offsets
are not accepted. Current Query authority is checked for every page.

Rows remain in canonical entity-ID order and include generation, revision,
label/kind fields and source evidence. `matched` is the complete selected count;
`returned` and `offset` identify this page. `complete_domain` is true only when
one response contains the entire selection. Partial pages retain their source
coverage and mark `query.result` partial in the Agent Turn. A final continuation
is null even when that last page alone is only a suffix of the full result.

The server first runs one bounded canonical adapter query, then fits whole rows
with the complete Agent Turn. If presentation needs fewer rows than the adapter
returned, the next continuation starts after the last row actually published.
It never skips an unreturned row or emits an empty advancing page. Successful
packets fit the negotiated output-token allowance, the modern text-block ceiling
and the escaped wire-byte allowance, including room for a maximum-size request
ID. If one complete row and required context cannot fit, the request returns a
budget error. A larger response allowance can be requested on a new session.

Tactical pages retain the relevant query/observe affordances in compact form.
One explicit unknown-domain uncertainty lists all seven omitted domains; their
individual reasons remain complete in source coverage, and mutation
unavailability remains a separate warning. The full admitted budget is retained
with `requested_equals_admitted: true`. This removes repetitive metadata so a
normal citizen page or summary fits the existing 1,500-token default, including
the admission provenance; immutable context that is itself too large still
returns an explicit budget error.

This is a Rust query/presentation capability over protocol 1.0. It changes no
native method, bridge observation field, production runner or admission status.
The scripted-source regression tests exercise the real canonical adapter and
page renderer; they are not disposable-fort or native compatibility evidence.

### Inspect basic citizen facts in bounded pages

Use `citizen_details` to inspect the existing complete basic citizen projection
in batches instead of issuing a separate forensic explanation for each dwarf:

```json
{"session_id":"<opened-session>","mode":"citizen_details","limit":20}
```

Each row retains its canonical identity, generation, revision, label/kind and
evidence. `observed_fields` contains typed values for the native unit ID, name,
race, numeric profession, position, and the nine basic flags: alive, sane,
active, visible, citizen, resident, baby, child and adult. This view does not
infer labor eligibility, detailed health, stress, skills or current jobs from
those flags.

The page's `projection` has schema `dfmcp.live-citizen-details/1` and binds all
rows to the exact capsule digest, bridge generation and observation tick.
`observed_fields_semantics` states that the included values have `known`
presence and `observed` epistemic status. Their exact native source path is
`source_field_prefix` plus the field name, except for entries in
`source_field_overrides` (`raw_unit_id` maps to `unit_id`). The reader checks
each canonical fact's source path, digest, tick and fixed type before publishing
the page.

Unavailable fields appear in `unavailable_fields` with their explicit presence,
epistemic state and reason or stale anchor; their compatibility value is never
rendered as an observation. In particular, a session opened without names
returns `name` as `omitted` and `unknown`, with no observed name value. A complete
roster page therefore does not establish an omitted name or any of the
unobserved domains in the Agent Turn.

The detailed view uses the same complete-row fitting, current authority checks,
source fencing, deadlines, modern wire limits and exact continuation progress
as the compact views. Its cursors bind the versioned detail projection and
cannot be reused with `citizens` or another mode. No bridge refresh occurs;
ordinary observe remains the explicit way to acquire a newer source anchor.
The existing three modes retain their row shapes and cursor identities.

## Release a process session

`fortress_cancel` accepts the explicit selector `scope: "session"` to release
an opened citizen session, drop its connection and return its registry capacity.
Omit both `mode` and the legacy `_mode`. Ordinary game-effect cancellation remains
unavailable. Close performs no bridge observation or mutation and can clean up
expired, fenced or exhausted sessions. The complete acknowledgement must fit
before release; retained handles cannot query old state afterwards. A fresh
open uses normal authentication and bootstrap. See
[LIVE_SESSION_RELEASE.md](LIVE_SESSION_RELEASE.md) for repeat receipts, custody
and the other read profiles.

## Non-goals of V1

- mutation of any kind;
- arbitrary DFHack command execution;
- Lua execution;
- remote network access;
- encryption inside the loopback protocol;
- full unit thoughts, needs, skills, inventory, jobs, military, map, economy, or history;
- claiming absence outside the complete citizen-roster domain;
- treating a transport reply as durable evidence before capsule publication.
