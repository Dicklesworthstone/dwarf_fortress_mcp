# Observed approaches for original Mine discovery

Bead: `dfmcp-reality-wiring-proof-4bf.5`.

The retained Spatial/1.8 discovery query can use the existing bounded
floor/stair reachability model from a selected staging coordinate. The
projection excludes protected and out-of-scope cells, observed job positions,
active dig designations, hot terrain and magma. The flood runs once per page
and all candidate rectangles use the same distance map. Each match reports
the shortest modeled distance to a side-adjacent stance, with deterministic
y/x ties. An invalid root refuses the query. The unfiltered query continues
to support exploration of enclosed wall rectangles.

Regression coverage includes a disconnected stance, an already adjacent
staging tile, interrupted paths, protected cells outside the target footprint,
bounded paging and invalid query arguments. This scope covers retained
terrain analysis. Native miner behavior and live Mine2x2 completion still
require independent game observations.
