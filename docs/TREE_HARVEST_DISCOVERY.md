# Discover a visible tree for a new harvest original

The read-only command [locate_tree_harvest.py](../scripts/locate_tree_harvest.py)
finds the root coordinate needed by the existing
[Tree harvest MCP profile](TREE_HARVEST_MCP.md) and the optional Tree stage of a
[native resource project](NATIVE_RESOURCE_PROJECT_MCP.md). It searches a bounded
coordinate domain, checks native readiness and host spatial policy, then
independently reads the exact winning root again.

Only Handshake and ReadTreeHarvest in the unchanged Tree/1.21 protocol are
bound. The command does not designate a tree, acquire an axe, assign a dwarf,
advance game time, create custody or replace an existing original. Its result
is a discovery observation for subsequent ordinary MCP preparation and review.

## Configure read access

The game must expose dfmcp_tree_harvest_v1_21. Use a numeric IPv4 loopback
endpoint with the plugin's existing development read opt-in and credential.
The client accepts exactly these DFMCP environment variables:

| Variable | Meaning |
|---|---|
| DFMCP_ALLOW_UNADMITTED_TREE_HARVEST_V1_21 | Must equal 1. |
| DFMCP_TREE_HARVEST_TOKEN | Existing native read credential, 32..256 UTF-8 bytes. |
| DFMCP_TREE_HARVEST_ENDPOINT | Defaults to 127.0.0.1:5000. |

The client refuses designation gates, clock credentials, production admission
state and unrelated profile variables. Credentials and native error payloads
are never emitted. No write permission is required.

## Search a known map domain

For an illustrative 64×64×8 loaded map:

~~~sh
python3 scripts/locate_tree_harvest.py \
  --x 8 --y 8 --z 2 --width 16 --height 16 --levels 1 \
  --read-scope 0 0 0 63 63 7 \
  --scope 0 0 0 31 31 7 \
  --protected 24 24 0 31 31 7 \
  --max-roots 64 --timeout-ms 10000
~~~

The root domain visits x first, then y, then z. Each side has 1..128 positions,
with at most 65,536 positions in the complete domain. One call examines at most
256 roots; the default is 64. These coordinates are illustrative and grant no
authority over an actual fortress.

The explicit --read-scope must be the **entire loaded map**, with zero lower
corners and upper corners equal to the observed dimensions minus one. Although
the candidate root domain is small, Tree/1.21 inspects bounded whole-map plant,
job, citizen and visible-tool registries. A narrow root search is not a narrow
native read grant. Every capture must agree with the supplied map dimensions.

The optional --scope is a direct-effect ceiling, distinct from the native read
scope. Repeat --protected for up to 32 excluded cuboids. A candidate's entire
body/halo **and complete touched 16×16 scheduling block** must fit the ceiling
and avoid every protected cuboid. A protected scheduling tile outside the
visible tree body still excludes that candidate. When --scope is omitted, the
suggested config_fields.scope is exactly the selected tree's computed effect
scope, including that scheduling block. The complete loaded-map read scope
remains a separate read requirement. An explicit --scope or configured host
effect scope is preserved unchanged. These suggestions still require ordinary
host preparation and review before any effect authority is granted.

Optional --world-folder, --site-id, --generation, --df-version and
--dfhack-version pins reject a different observed source. A read refusal,
malformed capsule, unsupported native geometry or source change refuses the
whole command rather than being counted as an absent or unusable tree.

## Preserve host policy before opening new custody

Instead of supplying source and spatial arguments, point to a UTF-8 JSON copy
of the intended new Tree host configuration:

~~~sh
python3 scripts/locate_tree_harvest.py \
  --x 8 --y 8 --z 2 --width 16 --height 16 \
  --tree-config /path/to/new-tree-config.json
~~~

This requires the existing dfmcp.tree-harvest-mcp-development/1 schema,
initialize set to true, and an absent or null acknowledgement. Discovery
cannot substitute a root into recovered original custody. It preserves the
exact configured endpoint, fortress, software, generation, map dimensions,
complete read scope, effect scope, protected regions and authority expiry.
Source or scope command-line overrides are rejected in this mode.

The file must be a bounded regular non-symlink file; reading uses stable
descriptor checks. Duplicate JSON fields and nonfinite values are rejected.
Its exact SHA-256 enters the search identity and its bytes are checked again
before publication. The locator does not modify this file or access its
private journal directory. This is a read/effect-policy projection; the server
must still validate custody, optional clocks, leases and checkpoint policy
when it opens the actual session.

## Interpret the result

A tree_found result includes:

- The root predicate, species, body size and computed southeast chopping tile.
- The complete direct-effect scope, eligible observed workers and offered axes.
- The independently rechecked canonical capsule, its SHA-256 and byte length.
- Configuration fields containing observed source pins and the selected root
  for a **new** Tree host configuration.
- Exact page bounds, rejected-root blocker counts and an observation digest.

The strict decoder checks the complete ordered body/halo geometry, all
presence and Boolean values, actor ordering, finite native bounds and the
computed designation coordinate. Hidden or missing halo cells never expose
tree body data. A tool offer retains the native reciprocal TEMP Wagon and
unclaimed-flag policy; a permanent Wagon component cannot become an axe offer.

Worker availability and an axe offer are observed readiness, not assignments,
equipment acquisition, felling safety, timber yield or scheduling guarantees.
The root is a coordinate/species predicate, not a stable plant ID. A discovery
witness is not an MCP review seal. Open the configured session, obtain its own
fresh observation, then use its original Plan/review/confirmed Commit workflow.

A root_budget_exhausted result includes next_index. Every continuation with
--start-index greater than zero **requires** the preceding anchor_sha256 as
--expect-anchor. A missing or malformed continuation anchor is rejected before
loading read credentials or opening a native connection. Keep the same source
pins, root domain, read/effect scopes, protected regions and host configuration.
The anchor covers the exact source, clock and high-water counters, native
registry retention and complete search policy. Changed source or policy refuses
the old anchor. Each page reads fresh evidence; an anchor does not retain a
native snapshot or establish cumulative absence.

A no_eligible_tree_observed result is a bounded readiness result.
unobserved_roots counts missing or hidden root cells. unknown_eligibility_roots
also includes visible mature trees whose body/halo evidence or worker/axe census
is incomplete. A visibly empty root remains observed negative evidence even
though its native complete flag is false. page_eligibility_complete is true
only when no examined root in this page has unknown readiness; it describes
these individual reads and does not certify earlier pages or untouched roots.

Even entire_domain_examined set to true does not establish global tree absence.
Equal paused source headers and the final exact candidate read do not make all
individual captures an atomic snapshot or prove unchanged state between
observations. A later confirmed candidate preserves earlier unknown counts.

All connection, binding, handshake, fragmented-read, decoding and final-output
work share one 1..60,000 ms deadline. Native traffic is capped at 40 MiB and the
complete JSON output is capped at 384 KiB. Native capsules up to 128 KiB have
a Tree-specific frame allowance; the shared Operations pager's smaller limit
is unchanged. No reconnect or read retry is automatic.

## Require a route from a staging tile

For harvest supply connected to an explicitly chosen fortress entrance,
stockpile district or workshop area, use
[Tree discovery with a staging approach](TREE_HARVEST_APPROACH.md).
The joined reader searches native-ready roots against a bounded Map/1.5
cardinal floor-and-stair model, returns the complete path to a neighboring
chopping stance, and rechecks the map after confirming the selected Tree.

This adds a staging constraint to the native worker/tool readiness checks.
It preserves host effect restrictions and requires ordinary fresh MCP
preparation and review before any effect. Its route is observed model evidence,
not a unit-specific pathfinding, hauling or harvest-completion certificate.

## Verification

~~~sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts \
  python3 -m unittest test_tree_harvest_capture test_locate_tree_harvest \
    test_tree_harvest_discovery_continuation -v
~~~

The focused tests exercise checked-in native capture vectors,
every truncation of the golden capsule, malformed geometry/visibility,
readiness blockers, source and policy continuity, scoped/protected blocks,
mandatory continuation anchors before connection, incomplete census/body/halo
classification, exact derived effect-scope handoff, bounded pages, lost replies,
64 maximum-halo captures, malformed winner wire types and escaped source text.
Joined loopback peers exercise
fragmented DFHack framing and actual child CLI processes while asserting that
no effect method is bound or called.

These peers are not DFHack or a live fortress. Native SDK, actual harvest and
full production-chain qualification remain separate acceptance work under
dfmcp-reality-wiring-proof-4bf.14.
