# Bounded native Map reader and Tree staging model

Owner: `dfmcp-reality-wiring-proof-4bf.14` (remains in progress).

The Rust adapter now provides a foreground, read-only Map/1.5 acquisition path
for Tree staging selection and a source-qualified route model. The reader uses
the existing bounded native link with a closed two-method profile, one original
wall deadline, current cancellation/permission checks, a 2 MiB wire-work ceiling
and a 128 KiB payload ceiling. Map generation is pinned independently of Tree.
Every fully decoded clock is retained as a conservative consumed-tick floor even
when a later source or authority check refuses the observation. Connections
fence and close before returning; no retry or native mutation is introduced.

The model accepts at most 4,096 map cells and 32 protected boxes. It computes one
staging-rooted reachability flood, requires exact paused Map/Tree source and
overlapping-cell agreement, and chooses a canonical cardinal stance beside the
actual chopping designation. Unknown, occupied, hazardous and protected cells
cannot become route vertices. The complete route and source witnesses are
returned under one cumulative model-work ceiling. The model neither proves game
unit pathfinding nor authorizes designation.

Validation on the final adapter source:
- Complete production adapter metadata compiled against the actual internal
  core, world and intent libraries using the installed dated nightly.
- A focused executable passed 22 tests: 10 route-model cases, 9 Map RPC cases
  including real loopback exchanges, and 3 existing native-vector decoder cases.
- The focused build preserved all production bodies and exact selected test
  sources. It disabled 175 unrelated test-module gates in an isolated temporary
  copy after monolithic adapter test compilation was killed by the host.
- The exact intermediate Tree and Workshop source inventories passed their
  static gates with 72 and 102 sources respectively.
- Whitespace validation passed. The already-committed Workshop change also
  passed its static gate and all 11 source-inventory tests.

This is component/source evidence. Full repository, MCP transport, native SDK
and live-game qualification are not established. MCP host integration is the
next increment; the original owning bead and production admission remain open.
