# Mining approach source consistency

Owning beads: `df-dfhack-bridge-plane-c-pic.3`,
`df-dfhack-bridge-plane-c-pic.4`, `dfmcp-reality-wiring-proof-4bf.5`.

The existing read-only mining approach workflow now compares the actual decoded
Dig capsule with its Map source for every overlapping discovery-window and
winner-reread cell. Presence, raw tile type, dig designation and temperatures
must agree. Liquid/temperature hazards and the sound natural-wall/occupancy
implications follow the checked-in native producer formulas. Native opaque
bitfields are not decoded into invented shared facts, and item-only occupancy,
constructed walls and zero-depth liquid-type bits keep their distinct meanings.

A contradiction aborts the complete request before it can publish a target,
path or successful empty page. Checks use the original request guard and bounded
route-work owner. The ordinary Dig-only locator is unchanged; matching Map/Dig
results retain their existing output shape and path commitments.

The new actual-workflow temperature regression failed on the previous source
(`Rejected not raised`) before implementation: Map reported 10015 while Dig
reported 10016 at the chosen target, and discovery still returned success.
All 47 focused Python tests pass, including eight new workflow regressions and
the 39 existing model, locator, scope and acquisition-boundary tests. The new
cases cover every shared-field mismatch, empty-window halo contradictions,
sound one-way classifications, unavailable cells, forged projections, the
original deadline guard and actual child-CLI refusal over fragmented loopback
TCP. The final run used:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 -m unittest \
  test_locate_mining_approach test_dig_target_approach \
  test_mining_approach_boundaries test_dig_target_locator test_dig_locator_scope
```

Independent source review checked every compared field against both native
producer formulas. An initial new guard test assumed one deadline callback per
cell; it was corrected to exercise the existing 128-work-unit callback cadence.
No production bound or guard was weakened.

No native protocol generation, game effect, SDK build, live fortress, Rust/MCP
qualification or compatibility admission is added. The loopback native peers
and their child CLI exercise the actual Python acquisition and decision code;
they are explicit test peers rather than DFHack.
