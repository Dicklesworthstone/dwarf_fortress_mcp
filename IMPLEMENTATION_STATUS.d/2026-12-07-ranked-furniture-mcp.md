# Ranked furniture discovery through MCP

Date: 2026-12-07  
Owning beads: `df-dfhack-bridge-plane-c-pic.3`, `df-dfhack-bridge-plane-c-pic.4`

## Functional increment

The existing semantic furniture `furniture_candidates` query now accepts
`selection: "shortest_delivery"` and a required observed route bound. It invokes
the original runtime's complete-domain selector, returning choices ordered by
route steps and deterministic target/item ties. Ranked pages use `rank_offset`;
pair-order queries keep their existing `offset` contract. The frozen eleven-tool
surface is unchanged.

A nonzero ranked offset requires the exact `expected_selection` witness. The
witness binds the original session, observation, complete source, host policy,
request and scan/page budgets. Continuations preserve the exact query fields.
Agent Turn only recommends a ranked continuation while its source is current;
errors, closure and output failure withdraw current guidance. Every selected
candidate still needs the ordinary fresh furniture Plan, paired review and
explicit confirmed Commit. Discovery makes no native call or reservation.

The closed JSON schema has a separate ranked branch. The two existing branches
and their 67 schema cases are preserved; 95 cases cover ranked first pages,
continuations, field exclusion, null handling, route limits and required pins.
Parser and presentation regressions cover the same boundary and existing
pair-order behavior.

## Validation and limits

- All 26 actual-source furniture adapter discovery test groups passed before
  this checkpoint, including exhaustive 512-terrain ranking across three page
  sizes. These tests exercise the unchanged adapter consumed by this facade.
- The pre-outage prepared schema passed 162 Python cases (35 accepted,
  127 rejected). The executor then became unavailable. This checkpoint's six
  frontend files were reconstructed from the exact original GitHub baseline
  using guarded single-match replacements; unrelated source was preserved.
- An independent JavaScript closed-schema evaluator passed the reconstructed
  162-case matrix with the same accepted/rejected totals. This is not Python
  execution. The reconstructed schema SHA-256 is
  `4825f2f80aa4be4be2fd19ea23c48fd936b62cdf58a2a6e4bfaa664e7dad99a3`.
- Reconstructed Rust parser/presentation changes received independent source
  review. Their newly authored tests and the previous runtime regressions
  remain unexecuted. Formatting checks on the earlier workspace do not qualify
  reconstructed bytes.
- Full crate/transport, native-game, live-fortress and admission qualification
  remain open. No protocol registry or production admission changes are made.

The broader owning beads remain in progress. The combined feature is documented
in `docs/SEMANTIC_FURNITURE_DEVELOPMENT.md`; original runtime details remain in
`2026-12-07-ranked-furniture-runtime.md`.
