# Tree material for bounded Workshop site discovery

`WorkshopMaterialDiscovery::for_site_search` creates material offers for one
closed domain of up to 64 candidate centers. The complete domain is part of
each opaque offer's identity, together with the original Tree custody, fresh
canonical supply and session. Fixed-center offers keep their existing digest
domain and bytes; the two offer kinds cannot be substituted for one another.

`qualify_material` independently checks a candidate's source, paused tick and
exact visible ground-WOOD material. Footprint and reachability blockers may
differ by center. A moved, missing, hidden, reassigned or otherwise changed log
refuses the join instead of becoming a false negative site-search result.
`qualify` additionally requires complete Workshop eligibility for the winner.

These read-only adapter operations grant no build authority and change no
native protocol. The existing prepare, review, commit and original-custody
mechanisms still own construction. MCP composition is a separate increment.

The ordinary food-production test oracle also now includes the output-ledger
custody fields already required by production code. Its complete canonical-byte
comparison remains independent of the implementation's field builder.
