# Workshop material approach adapter

Owner: `dfmcp-reality-wiring-proof-4bf.14` (remains in progress).

`workshop_construction::approach::Model` joins one canonical paused Map/1.5
observation to exact native Workshop captures and authenticated manifests.
Map and Workshop generations remain independent. Fortress, software,
dimensions, tick, native footprint order and all shared tile fields must agree.
Only an already native-ready capture can become a route candidate.

Each candidate's entire future 3×3 footprint is removed before the
material-rooted search. The model chooses the shortest route to one of twelve
cardinal outside stances, using stable map-index ordering for ties. Unknown,
blocked, occupied, hazardous, designated, protected and out-of-scope cells are
excluded. Compatible stairs permit vertical travel. A complete path carries
its raw Map payload/source, native capture/manifest, normalized policy and path
witnesses. One cumulative work allowance covers the retained model, every
candidate verification, all floods, and complete path/witness extraction.

Validation of the exact formatted adapter sources:

- All **20 focused Rust tests passed**, with no failed or ignored cases and
  `-D warnings`. They exercise the actual public API and production native
  decoder, including an independent shortest-path oracle over 64 obstacle
  layouts, all unsafe/unknown barrier classes, full footprint exclusion,
  scope/protected restrictions, stairs, exact step/work boundaries, source
  disagreement, witness identity, cache invalidation and interruption during
  projection, joins, flood expansion, path extraction and witness generation.
- The support build compiled the complete production bodies of ten relevant
  adapter roots: bounded Run, Build Placement, control-effect journal, live
  jobs, live Map, live Operations, order Run, owned-file lock, Tree harvest and
  Workshop construction. It used the complete core and the actual world
  canonical/model/map-region/reachability modules. An unrelated Manager
  dependency was limited to its exact source protocol enum/methods, and the
  actual loopback-parser source was retained. Dependencies were compiled as
  libraries so unrelated test modules did not enter this focused executable.
- The exact **106-source Workshop inventory** passed its static contract, and
  all **11 inventory regressions** passed against an isolated view containing
  the preceding main commit plus this adapter increment. Ongoing MCP edits
  were excluded from that view.
- The three adapter files passed focused rustfmt validation. The support
  compiler peaked below the imposed 400 MiB RSS ceiling.

These are component and source-contract results. They do not establish a
complete workspace/MCP build, native SDK qualification, live game operation,
native hauling, worker assignment or construction completion. The new model
grants no write authority or production admission. The MCP owner integration
is a separate following increment.
