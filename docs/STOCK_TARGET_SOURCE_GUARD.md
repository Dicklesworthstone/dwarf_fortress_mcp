# Pin stock-target planning to an inspected inventory

The existing combined production request with kind="stock_targets" accepts the
optional expected_inventory_source_digest field. It is a strict precondition on
the complete native operations/1.3 census acquired during the initial Plan.

A preceding analysis may have sized a finite target from a specific inventory.
For example, a room can need two additional compatible beds even when distant or
excluded beds already exist. Silently using another census can change the meaning
of that proposed remedy.

## Request and source identity

Supply the exact native operations/1.3 source digest as 64 lowercase hexadecimal
characters. This identity is distinct from a citizen observation seal, spatial
composite digest, snapshot state hash, or caller-asserted baseline.

The new field is top-level. Existing expected_observation still identifies the
selected citizen observation. Worker selection, quantity_policy, target minima,
finite limits and timing retain their existing meanings. The request remains
bounded to 8192 bytes and one through four closed target rows.

Omission preserves previous serialization and behavior. Explicit null,
nonstrings, malformed or uppercase hexadecimal, the zero digest, duplicate
fields and target-level overrides are rejected. The field grants no authority
and certifies no evidence.

## Cross-plugin census expectation

`stock_targets` also accepts optional `expected_inventory_census_digest` with
the same strict nonzero lowercase 64-character syntax. It is a separate
content precondition for handoffs between spatial and native operations
plugins, which have different process-local bridge generations.

`LiveOperationsObservation::inventory_census_digest()` hashes the complete
canonical operations/1.3 payload and length-framed DF/DFHack versions in the
`dfmcp-operations-census-1.3` domain. It excludes only the producer's bridge
generation. World/site, tick, pause, counters, all jobs/buildings/items and
attachments remain bound. This does not alter `source_digest()`, forge a
generation or substitute for independently qualified native evidence.

Initial Plan checks the fresh census before sizing, preparing input supply or
publishing any no-work watch/effect original. Supplying both optional pins
requires both to match. Omission retains previous serialization and planning
behavior. Later progress and explicit continuation retain their fresh-source
rules; a content expectation never grants authority or proves continuity.

The spatial [room-stock query](ROOM_STOCK_MCP.md) emits this cross-plugin field
and preserves the complete room for later fresh delivery/placement review.
Its embedded plugin-local source digest remains a separate diagnostic.

## Initial planning and later progress

Plan independently acquires and qualifies its complete native census using the
existing authority and operator source pins. It compares the projected source
digest before stock assessments, deficit sizing, input-supply preparation,
all-met watch retention or production-original publication. A mismatch refuses
the whole request without a replacement amount.

A successful comparison adds no source reads or duplicate hashing. The existing
stock binding already seals the accepted original census. Guarded and unguarded
requests accepting the same census therefore retain identical original plan
bytes, archive markers, keys and insertion revalidation. Every native effect
still requires its ordinary current review and confirmation.

The pin constrains the initial Plan, not later observations. No-work watches
must observe changing stock. Authenticated continue_stock_goal retains the
unchanged original targets, workers and timing while qualifying a fresh deficit
under the existing continuation rules. It cannot renew a deadline or reuse
historical authority. Ordinary repeated Plan retains its existing no-work watch.
After cancellation, a new guarded Plan must provide a current digest; explicitly
omitting the optional precondition selects ordinary fresh-census planning.

After a positive original is published, its existing exact-census and
receipt-backed queue checks continue protecting preparation and insertion.
Progress observations can observe changed inventory. Recovery restores original
custody without a current review or permit.

## Verification scope

Two new request/compiler tests cover strict parsing, omitted serialization and
unchanged original archives and identities. A public routing test checks the
field. A Runtime/native TCP campaign contains seven scenarios: accepted
available-furniture dispatch, stale source before sizing, position-only census
drift, legacy omission, guarded no-work sampling/cancellation, stale all-met
refusal, and fresh explicit continuation followed by insertion. Positive cases
also cover Offline recovery.

These cases are authored regression sources, not yet executed for this
increment. The host disconnected before compilation. Toolchain installation,
exact locked dependency resolution and dependency-policy checks completed, but
do not qualify the new behavior. Full Rust, stdio/native, live-fortress and
repository qualification remain separate requirements.

The frozen eleven tools, native protocols, dependency pins and production
admission registry are unchanged.
