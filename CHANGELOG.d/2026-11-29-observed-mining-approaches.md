# Mining discovery from an observed staging tile

`fortress.query` in the semantic mining development server accepts an optional
`approach_from` coordinate in `mine_candidates`. Each returned rectangle
has a modeled route to a side-adjacent stance in the retained terrain. The
result includes the stance and distance. Continuations keep the staging tile.
