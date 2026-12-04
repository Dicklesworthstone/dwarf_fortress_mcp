## Choose mining targets by complete observed approach distance

The native mining approach locator accepts `--selection shortest_approach` to
compare the complete bounded target domain and select the shortest eligible
floor/stair approach, with deterministic z/y/x ties. It requires a complete
window budget before native contact, rereads the winner after the whole scan,
and commits to every observed window plus the exact source, model and selected
evidence. Late failure withdraws the whole result. The existing first-eligible
mode and ordinary Mine handoff remain unchanged.
