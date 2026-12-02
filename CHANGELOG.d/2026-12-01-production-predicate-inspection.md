# Inspect production quantities and predicates before and after planning

Agents can now use `condition_evaluation` and `item_quantity` through the
combined production inspector and the native resource parent. Queries use the
exact retained Operations source, preserve unknown facts and quantity bounds,
and require no new game read or watch registration.

A separate canonical `evidence_anchor` makes predicate and quantity evidence
digests reproducible while retaining the existing public production anchor.
Complete responses must fit the request allowance. The operator guide includes
ready-to-run examples for stock thresholds and current item quantities.

The new unit and native-peer regression coverage is authored; execution limits
are recorded in [implementation status](../IMPLEMENTATION_STATUS.d/2026-12-01-production-predicate-inspection.md).
