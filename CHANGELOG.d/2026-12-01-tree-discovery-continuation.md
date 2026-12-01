# Resume Tree searches with exact source identity and useful handoff scope

Paged Tree discovery now requires the previous anchor before continuing at a
nonzero start index. This prevents independent searches against different game
states from being presented as one continued search.

Results explicitly report roots whose eligibility is still unknown because
visibility, body/halo evidence or worker/tool census is incomplete. A fully
scanned coordinate domain no longer leaves this uncertainty implicit.

Without an explicit effect ceiling, the proposed new host configuration uses
the selected tree's actual complete effect scope, including its scheduling
block. The native complete-map read scope remains distinct; supplied host
restrictions are preserved.

See [command usage](../docs/TREE_HARVEST_DISCOVERY.md) and
[33-test verification scope](../IMPLEMENTATION_STATUS.d/2026-12-01-tree-discovery-continuation.md).
