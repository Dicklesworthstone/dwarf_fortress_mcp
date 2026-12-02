# Source-bound Workshop discovery continuation

Owner: `dfmcp-reality-wiring-proof-4bf.14` (remains in progress).

Workshop site discovery now requires the previous canonical search anchor before
a nonzero page can contact native services. The anchor binds the ordered log
inventory, source, and search policy, so a continued page cannot silently change
the meaning of its site/material indices. Both the API and command line validate
the continuation before I/O.

Reports count incomplete readiness separately from examined blockers. A final
page by itself is not a complete negative for the whole search domain, and an
empty eligible-log inventory is not native Workshop readiness evidence. The full
canonical JSON result, including its trailing newline, must fit 64 KiB; oversized
results fail instead of publishing a truncated selection.

Validation on the exact changed source:
- `PYTHONPATH=scripts python3 -m unittest test_locate_workshop_site test_workshop_log_inventory test_workshop_site_capture`: 30 passed, no skips.
- `git diff --check` passed for the four implementation/documentation files.
- Independent source review found no blocking issue.

These checks cover the bounded Python reader and fixtures. They do not establish
a full repository qualification, native SDK/game execution, production admission,
or completion of the owning bead's live workshop/finished-output criteria.
