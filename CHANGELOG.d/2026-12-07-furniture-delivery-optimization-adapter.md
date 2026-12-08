# Joint complete-delivery optimization in the Rust adapter

Add opt-in bounded search over exact furniture item choices and their
dependency-respecting delivery order. It can recover layouts blocked by the
initial item selection and minimize complete prefix-route cost while preserving
every original hard constraint. Initial evidence remains immutable; only a
complete forward-verified selection can be exported. Search-node limits expose
cost gaps, and strict mode withholds unproved plans. Work/deadline/cancellation
limits still fail without an incumbent export.

Regression source and independent source review are included. New Rust
compilation/test/format execution and native/live qualification are unestablished.
