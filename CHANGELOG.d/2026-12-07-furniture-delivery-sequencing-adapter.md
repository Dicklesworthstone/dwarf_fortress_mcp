# Sequence complete furniture deliveries in the observed route model

- Add opt-in `plan_sequenced` and `plan_sequenced_with_check` APIs while retaining
  the existing allocation API and its initial-route objective.
- Preserve selected exact items and all original constraints. Keep an already
  feasible canonical order unchanged; otherwise strengthen dependencies to
  enforce a complete feasible order.
- Model each earlier placement as removing its target from the captured graph,
  including routes to unhauled item sources and route-length limits.
- Use a complete bounded reverse-sink algorithm and independently replay every
  selected delivery prefix. Report fixed-selection blockage separately from
  initial inventory shortage and target uncertainty.
- Bind complete path witnesses to the enclosing source, canonical item identity
  and removed-target prefix under one cumulative work allowance and deadline.

See [API and model](../docs/FURNITURE_DELIVERY_SEQUENCING_RUST.md) and
[implementation and evidence scope](../IMPLEMENTATION_STATUS.d/2026-12-07-furniture-delivery-sequencing-adapter.md).
