# Scoped laboratory lexical ranking

Bead `dfmcp-reality-wiring-proof-4bf.9` remains open. The laboratory
`fortress.query` search mode now passes the selected corpus to the in-memory
lexical index before it computes document frequencies and scores. The complete
source is still admitted under the existing query bounds. Results report
indexed and matching document counts within the projection, bind continuations
to the source, session, text and selection, and grant no mutation evidence.

A direct warning-denied build of the actual core and world crates with rustc
1.100.0-nightly (908501772) passed all 13 tests in the world search integration
suite. The new scoped test compares scores with an independently indexed
selection and checks boundary ticks, kind filters and cursor mismatches.
A public-facade regression covers JSON scope decoding, continuation and evidence
semantics. Owned FrankenSearch ingestion, durable publication, live runtime
admission and full workspace qualification remain outside this evidence.
