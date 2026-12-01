# Find harvest supply connected to a chosen staging tile

The new `locate_tree_harvest_approach.py` command can search beyond a native-ready
tree that lacks a modeled route from an explicit staging tile. It combines
existing native Map and Tree reads, independently confirms the first passing
root, and returns the complete cardinal floor/paired-stair path to a neighboring
chopping stance.

The bounded search preserves host source pins, effect ceilings and protected
regions. It checks overlapping terrain facts and obtains an identical final
Map observation before publication. Source drift, changed policy, malformed
evidence and exhausted shared budgets return refusal. Unknown routes do not
become claims that the game cannot reach a tree.

Native Tree's worker/tool checks remain in force. Discovery performs no
designation, assignment, tool reservation or game advancement, and its output
feeds the ordinary fresh MCP preparation/review flow.

See [usage and limits](../docs/TREE_HARVEST_APPROACH.md) and
[50-test verification scope](../IMPLEMENTATION_STATUS.d/2026-12-01-tree-staging-approach.md).
