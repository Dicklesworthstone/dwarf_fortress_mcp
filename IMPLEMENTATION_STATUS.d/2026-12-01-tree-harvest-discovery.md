# Bounded native Tree harvest discovery

Source now includes a strict Tree/1.21 capture decoder and a read-only native
locator for the root coordinate required by the existing original harvest
workflow. The locator retains complete-map read scope, optional narrower effect
scope, protected regions, exact source pins and one request deadline. Candidate
selection requires complete geometry and readiness plus an independent exact
native reread. It publishes the capture witness and configuration fields without
opening a mutation owner.

## Verification

All 25 focused CPython tests passed: 10 capture-decoder tests and 15 locator
tests. The suite exercises the checked-in native golden capture, every
truncation, malformed geometry and visibility, readiness blockers, complete
affected scheduling blocks, source/policy drift, continuation, lost replies and
request/output budgets. Joined loopback peers exercise fragmented DFHack
framing and actual child CLI processes, including a capture larger than 64 KiB,
while checking that only Handshake and ReadTreeHarvest are bound or called.

Command:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts \
  python3 -m unittest test_tree_harvest_capture test_locate_tree_harvest -v
```

The suite ran against the final locator, decoder and test sources. An initial
golden-fixture worker-ID assertion was corrected to match the checked-in native
capture before the passing run.

## Evidence boundary

This is a development discovery tool. Fixture and loopback execution does not
qualify the actual DFHack SDK, a live fortress harvest, native completion,
compatibility registry admission, or a production MCP runner. The existing
production registry and protocol map are unchanged.

Owner: `dfmcp-reality-wiring-proof-4bf.14`.
