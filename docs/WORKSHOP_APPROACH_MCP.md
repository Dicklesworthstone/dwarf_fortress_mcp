# Observed construction approaches in Workshop MCP

The Workshop MCP owner can require a source-bound observed route from its
selected ground log to a construction stance outside the future Carpenter
workshop. This option works in standalone Workshop, staged Workshop-to-production,
and native resource project sessions. The existing eleven tools and native
Workshop/1.20 construction protocol are unchanged.

This is an opt-in, unadmitted development feature. A successful route qualifies
the bounded material/site selection. Native hauling, worker assignment,
construction completion and continuous route availability remain separate.

## Configure the material policy and Map reader

Select one closed schema in `DFMCP_WORKSHOP_MCP_CONFIG`:

| Configuration schema | Material selection |
| --- | --- |
| `dfmcp.workshop-site-approach-mcp-development/1` | One operator-pinned `item_id`, searched over the configured centers |
| `dfmcp.workshop-tree-material-pair-approach-mcp-development/1` | The existing acknowledged `tree_material_source`, searched jointly with the centers; omit `item_id` |
| `dfmcp.workshop-project-tree-material-pair-approach-mcp-development/1` | The native resource project's own completed Tree handoff; omit both `item_id` and `tree_material_source` |

Every approach schema requires `center_extent` and the complete `approach`
object below. The older schemas reject `approach`, including a null placeholder.
The project Tree schema is a deferred parent template and cannot open as an
independent standalone Workshop configuration.

Enable `DFMCP_ALLOW_UNADMITTED_WORKSHOP_APPROACH=1` in addition to the existing
Workshop and, where applicable, Tree material and parent profile opt-ins. Fresh
discovery uses the independently authorized `DFMCP_MAP_TOKEN`, as well as the
normal Workshop credential. The Map reader uses the existing numeric loopback
Workshop endpoint and the same fortress/software pins. Its generation is pinned
separately. It accepts no new endpoint, arbitrary native command, path or token
selector through an MCP tool argument.

For example, this is a complete pinned-log host configuration. Replace the
illustrative source pins, coordinates, item, deadline and private directory with
the actual operator policy before starting the existing Workshop server:

```json
{
  "schema": "dfmcp.workshop-site-approach-mcp-development/1",
  "directory": "/absolute/private/workshop",
  "endpoint": "127.0.0.1:5000",
  "initialize": true,
  "acknowledged": null,
  "world_folder": "region1",
  "site_id": 1,
  "df_version": "53.16",
  "dfhack_version": "53.16-r1",
  "generation": 7,
  "map_dimensions": [64, 64, 8],
  "item_id": 42,
  "center": [15, 15, 2],
  "center_extent": [2, 1, 1],
  "scope": [0, 0, 0, 63, 63, 7],
  "protected": [],
  "authority_expires_tick": 1000000,
  "lease_ticks": 1200,
  "checkpoint": "disposable-fortress-no-checkpoint",
  "approach": {
    "map_generation": 9,
    "region_origin": [0, 0, 2],
    "region_size": [32, 32, 1],
    "max_route_steps": 256,
    "max_model_work": 2000000
  }
}
```

`center` is the inclusive center-domain origin and `center_extent` gives positive
x/y/z counts. The existing limit is 64 centers; joint Tree discovery permits at
most 64 material IDs and **128 total material/center pairs**. Oversized products
are refused before scanning. The Map region must contain every candidate's
complete 3×3 footprint. Include the expected material locations and useful
outside stances as well: a log outside the observation cannot supply a modeled
route.

The route policy accepts at most **4,096 Map tiles**, **4,095 route steps**, and
**20,000,000 cumulative model-work units**. `max_model_work` is positive and is
shared by model validation, all native joins, candidate floods and complete
path/witness extraction. It is never renewed for each candidate. A zero-step
route is valid when the log already lies on a qualifying outside stance.

The reader prepays both Map acquisitions and the complete model allowance,
adding 36 MiB of logical byte work to the existing Workshop profile allowance.
The standalone default is 164 MiB for an unclocked pinned-log approach and
548 MiB for joint Tree material approaches. A configured approach raises the
standalone observed-entity allowance to 4,096 tiles; native pair and action
limits remain separate. The staged and native resource parents reserve the
same additional Workshop work. All phases retain the original request deadline,
cancellation and output limits.

## Discovery and planning

Opening a new control session and `fortress_observe` follow this sequence while
no immutable Workshop original exists:

1. Read the complete configured Map region with its independent generation.
2. Read and qualify the bounded Workshop material/site candidates using the
   existing native readiness and host-scope checks.
3. Join every candidate to the Map's fortress, software, dimensions and paused
   tick, including all shared footprint and material-ground fields.
4. For each native-ready pair, exclude the entire future footprint and search
   from the material to one of the twelve cardinal outside construction stances.
5. Read the selected complete native capture again and require an exact match.
6. Close the Workshop reader, read the Map again, and require the complete Map
   observation to equal the first one before publishing the selection.

Only visible, cool, dry, undesignated, unoccupied floor and compatible stairs
inside host scope and outside protected regions can be used. The chosen stance
minimizes steps; stable map-index ordering resolves ties. Unknown cells remain
unknown and cannot be used as a detour. The native log, footprint and worker
readiness requirements remain mandatory.

The native source frontier and both Map endpoints are checked, but equal
endpoints do not establish an atomic snapshot or continuous stability between
reads. Map and Workshop generations keep their own meanings; one is never
compared numerically with the other.

Use the existing `carpenters` Plan request for a pinned log, or
`carpenters_from_tree_supply` for an acknowledged Tree material handle. Planning
performs a **fresh complete Map/Workshop/Map check before native preparation**.
For an explicitly selected pinned-log offer it rechecks that exact pair and
refuses native-capture drift, without substituting another site. Tree material
planning preserves its existing selected-item, bounded-center search and donor
qualification. A blocked route can return a useful negative search report with
no new original or preparation. Normal native revalidation, current review and
explicit Commit confirmation still control construction.

The Map and Workshop search performs no game mutation and grants no build or
clock permission. Session opening can create its normal private custody before
discovery; a failed opening does not authorize reinitializing that custody.
Preserve the returned recovery references as required by the existing owner.

## Read the result

The existing `site_search` report retains its native candidate and coverage
fields and adds:

- `approach_source`: Map source/payload digests, independent generation, the
  policy, equal-endpoint verification, observed/hidden/missing/excluded tile
  counts and cumulative model work.
- `approach_rejected_pair_counts`: route-specific blockers, including material
  outside the observation, an unestablished start/stance, and no observed route
  within the step limit.
- `material_approach`: the exact material position, center, stance, step count,
  Map and Workshop source witnesses, policy digest and complete-path witness.

The model always verifies and hashes the **entire** selected path. MCP returns
at most 256 vertices in `path_prefix`, the full `path_vertex_count`,
`path_output_complete`, and `complete_route_verified: true`. Longer routes
therefore remain usable within the bounded response without pretending that
the preview is the whole path. The Rust adapter API retains the complete path.

Route filtering never upgrades a negative to native or fortress-wide
unreachability. `complete_negative` remains false for these route-qualified
searches; native eligibility completeness, bounded route rejections and unknown
Map coverage are reported separately. A previously returned route is historical
evidence. Later inspection or recovery does not claim it is still traversable.

## Recover the original policy

An approach original's native key is derived from its journal ID and complete
normalized host policy. The policy includes its Map generation, region, route
and work bounds, center domain, source/material policy, host scope/protected
areas, and any parent deadline. Choosing a later in-domain center does not
change this identity.

Reopen with the same policy, `initialize: false`, the exact acknowledged custody
and the existing explicit recovery selectors. Changing or removing the approach
requirement, or attaching it to an older original, is rejected. Recognized
Workshop/clock restart selectors do not change the original policy. The Map
generation remains the original policy pin even if Map is currently unavailable.

Recovery uses the retained exact material and center. It does not scan again,
contact Map, replace a native key or restore planning permission from empty
custody. A recovered route remains historical; there is no new Map observation
or hauling claim. The new key format does not change native wire, journal,
acknowledgement or recovery schemas, and legacy original keys remain unchanged.

Every fully decoded later Map or Workshop tick narrows subsequent authority,
including when a later source or permission check rejects the read. The native
resource parent retains the greatest `consumed_tree_tick` or
`consumed_workshop_tick` in its failure/recovery floor. These are rejection
floors, not canonical observations or proof of successful discovery.

See [Workshop construction](WORKSHOP_CONSTRUCTION_MCP.md),
[staged production](WORKSHOP_PRODUCTION_MCP.md), and
[the native resource project](NATIVE_RESOURCE_PROJECT_MCP.md) for the unchanged
custody, donor, review, confirmation and completion workflows.
