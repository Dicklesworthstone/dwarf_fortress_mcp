# Observed delivery routes for furniture discovery

The existing `fortress.query` furniture-candidate mode accepts optional
`route: {max_steps, max_work}` requirements. Returned pairs have a complete
modeled path from the exact furniture item to the selected target. Each path
has a deterministic witness bound to the complete Operations source, map,
operator scope, protected areas, jobs and route policy. Continuations preserve
the route bounds; hidden terrain, exclusions and work are reported explicitly.

The query remains read-only and retains legacy behavior without `route`.
Candidate paths do not reserve items or authorize native placement. The ordinary
fresh native planning and confirmation workflow remains necessary.

Owners: `df-dfhack-bridge-plane-c-pic.3` and `.4`.
