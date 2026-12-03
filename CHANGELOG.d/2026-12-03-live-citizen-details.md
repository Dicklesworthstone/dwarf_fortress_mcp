## Added

- Protocol-1.0 `fortress_query(mode: "citizen_details")` pages typed basic
  citizen identity, profession, position and status from the existing published
  observation. Shared exact provenance and explicit unavailable fields retain
  the distinction between an omitted name and an observed value.
- Detailed citizen pages use current read authority, complete-row output
  fitting and projection-bound continuations. Existing query modes keep their
  row and cursor formats; no native read, game effect, new tool or admission
  capability is added.

Scoped formatting and the static live MCP/read-stack checks pass. New Rust
regressions are authored but not yet executed; see the matching implementation
status fragment for the evidence boundary.
