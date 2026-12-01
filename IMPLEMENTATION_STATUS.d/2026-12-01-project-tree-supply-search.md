# Discover Tree supply in the native resource project

Date: 2026-12-01
Owning bead: `dfmcp-reality-wiring-proof-4bf.14` (in progress)

## Implemented

The existing native resource-project owner now accepts
`dfmcp.tree-harvest-search-mcp-development/1` for its optional Tree prerequisite.
The original search origin and extent remain part of immutable parent policy;
the actual selected root is retained in the acknowledged Tree checkpoint. The
same bounded search can follow an optional Manager prerequisite and feed either
a fixed Workshop site or the existing bounded Workshop site selection, followed
by the existing production owner. No new MCP tool or native protocol is added.

Workshop activation checks the selected Tree donor against the acknowledged
parent checkpoint: exact selected root, journal identity/head/frame count,
original operation key, plan digest, deadline, and dispatched/resolved state.
A different root inside the permitted domain is insufficient. The existing
handoff order is retained: fresh Tree export, saved child acknowledgement,
acknowledged parent TreeTransition, writer release, then Workshop import.

Recovery validates the same selected root before reopening Tree custody and
when validating the donor from later project stages. Selection continuity is
enforced both during live parent publication and during checksummed journal
replay, including a selected root retained before any original operation
frames. Selection cannot be inserted, replaced, erased, made null, or made
malformed after the first checkpoint. Fixed-root projects retain their previous
policy identity and workflow.

A failed Tree scan or later child opening can consume newer native time before
any child owner exists. The parent now retains every reported consumed Tree
tick, takes the maximum across duplicate details, and fences malformed or
out-of-range clock metadata. Initial opening and Manager-to-Tree transition
failures return that rejection floor in
`parent_acknowledged.authority_tick_floor`. An external recovery pin can narrow
future authority even if no new durable append completed. It does not create a
new canonical observation or claim a journal frame that was never written.

See [project configuration](../docs/NATIVE_RESOURCE_PROJECT_MCP.md),
[Tree discovery](../docs/TREE_HARVEST_MCP.md), and
[Workshop material import](../docs/WORKSHOP_CONSTRUCTION_MCP.md).

## Validation and limits

Ten focused Rust regression cases were authored for exact donor checkpoint
binding, immutable domain bounds, fixed-root compatibility, combined Workshop
site selection, selected-root recovery, checksummed replay attacks, duplicate
or malformed consumed-clock metadata, and external-floor recovery without new
durable frames. Independent reviews of the final source, transfer ordering,
recovery pinning, and error-clock handling found no blocker.

The final combined source passed the required Python static checks over all
65 Tree and 95 Workshop inputs. All 14 Tree/Workshop source-inventory regression
tests passed in 3.766 seconds with no skips. Changed Python sources and all three
architecture contracts parsed successfully, with unique declared source paths.
After a transient execution-host outage, 135 required final source files were
restored and verified against their exact intended Git blob hashes before these
checks ran. The first increment also passed four Python fixture/loopback checks;
those exercise the peer and canonical captures, not the Rust server.

Rust compilation, Rust tests, rustfmt, full modern stdio execution, native SDK
execution, live fortress behavior, and full repository qualification remain
unexecuted because no Rust toolchain is available in this environment. The
Python/static results are not live-project evidence. Production compatibility
and admission remain unchanged; the broader live-prerequisite bead stays in
progress.
