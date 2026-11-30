# Find mining targets with an observed approach

Use scripts/locate_mining_approach.py with an explicit empty staging tile to
discover native mining rectangles across bounded windows and levels. The command
skips disconnected targets and returns the complete modeled floor/stair path
to the nearest side-adjacent stance of its first eligible target.

Two matching paused Map/1.5 captures bracket ordinary Dig/1.16 discovery and its
exact-target recheck. Optional semantic-host scope, protected areas, source pins,
an absolute deadline and complete-output bounds stay enforced. Existing locator
behavior and native/MCP mutation authority are unchanged.

See [usage](../docs/MINING_APPROACH_DISCOVERY.md) and
[verification scope](../IMPLEMENTATION_STATUS.d/2026-11-30-mining-approaches.md).
