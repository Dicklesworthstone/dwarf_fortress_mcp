# Complete-domain observed mining ranking in Rust

Owning beads: `dfmcp-reality-wiring-proof-4bf.5`,
`df-dfhack-bridge-plane-c-pic.3`, `df-dfhack-bridge-plane-c-pic.4`.

The adapter's additive `RankedDiscoveryRequest`, `required_ranked_bytes` and
`discover_ranked` APIs compare every legal origin in the complete retained
spatial domain. Selection uses actual modeled floor/stair distance and
`(steps,z,y,x)` target ordering; the chosen stance retains `(steps,y,x)` ties.
The distinct `rank_offset` counts eligible results, preserving the original
`DiscoveryRequest` and origin-page behavior.

The complete origin count must fit `max_origins` before source collections or
route work. One checked route flood serves all candidates. A max-heap retains
at most `rank_offset + limit`, bounded by 4096; only the requested page needs
at most 32 pops and a reverse. No per-candidate route is materialized. The
budget prepays input validation, policy checks, full halos, route work, heap
work, proof hashing and returned results. Late control errors preserve their
original error and cannot return a retained early winner.

A versioned scan seed commits to region, root, rectangle geometry, scope and
canonically sorted protected cuboids. Every origin contributes a fixed 73-byte
hash-chain record for its first blocker or eligible stance/distance. A final
footer binds complete origin and eligible counts. The scan witness is stable
across page offsets and page sizes; the MCP owner must additionally bind exact
qualified source, session and request bounds in its continuation.

## Executed verification

On `rustc 1.102.0-nightly (5989b83b1 2026-12-03)`, all 19 actual-workspace
mining discovery test groups passed:

- Eight existing discovery and approach groups.
- Seven independently authored oracle groups, including all 512 small-grid
  wall-pattern/rectangle-size cases at page sizes 1, 2, 5 and 32, full page
  concatenation and empty terminal pages; detours; coordinate and level ties;
  paired stairs; maximum 8x8 rectangles; shared blocks; jobs; source immutability;
  no-op and nonwinning changes; complete admission; and late control failures.
- Four focused groups independently reconstructing proof framing, binding
  unchanged-result policy changes, proving exact work admission before callbacks,
  and injecting errors at every checkpoint without publishing a prefix.

The explicit independent fixture's first origin requires 17 approach steps;
later eligible targets require zero. The final run completed 19 tests in 0.75s.
Scoped nightly rustfmt, whitespace and independent source review passed.

```sh
cargo test --locked -p dfmcp-adapter --lib semantic_dig::discovery::
```

The final run used offline locked dependencies, two build jobs, no incremental
compilation and zero debug information. An earlier 15-group run passed before
the four focused tests and final fixed-record/accounting changes.

The full MCP executable test build was attempted but its compiler process was
killed by SIGKILL while building the pinned `asupersync 0.6.2` dependency.
No compiler diagnostic against these mining sources was produced by that run.
This is Rust adapter component evidence, not full-workspace qualification,
MCP transport execution, real DFHack/game pathfinding, native SDK qualification,
compatibility admission or closure of original Mine acceptance. Candidate
suggestions continue to require ordinary fresh native Mine qualification.
