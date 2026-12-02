# Continue Workshop searches against the original source

A nonzero `locate_workshop_site.py --start-index` now requires the previous
`--expected-anchor`. Malformed or missing anchors are refused before native I/O,
and changed log order, identity, source, or policy refuses a stale continuation.

Search results now expose unknown readiness counts and distinguish a page result
from a complete-domain negative. An empty eligible-log inventory explicitly says
that native Workshop readiness was not examined. Results larger than 64 KiB are
refused in full.

The focused discovery, inventory, and capture suite passes all 30 tests. Existing
native protocols, Workshop effects, and production admission remain unchanged.
