#!/usr/bin/env python3
"""Exercise the laboratory replay and handoff export consumer with the public wire shapes."""
import copy
import hashlib
import json
from pathlib import Path
import tempfile
import subprocess
import sys
import unittest
from unittest.mock import patch

import lab_replay_roundtrip as client


SESSION = "42"


def fixture(view):
    root = f"df://session/{SESSION}/{view}"
    value = {"note": "é😀", "schema": "dfmcp.replay.bundle/3", "calls": []}
    owner = {}
    if view == "handoff":
        owner = {"ok": True, "session_id": SESSION, "work_catalog": f"df://session/{SESSION}/work"}
        value.update(owner, schema="dfmcp.lab-handoff/1", resource=root)
    text = json.dumps(value, ensure_ascii=False)
    cut = text.index("😀") + 1
    digest = hashlib.sha256(text.encode()).hexdigest()
    offset = len(text[:cut].encode())
    next_uri = f"{root}-{digest}~{offset}"
    envelope = dict(owner, schema=f"dfmcp.{view}.page/1", encoding="json_utf8",
                    digest=digest, total_bytes=len(text.encode()))
    return root, text, {
        root: dict(envelope, part=text[:cut], offset=0, complete=False, next=next_uri),
        next_uri: dict(envelope, part=text[cut:], offset=offset, complete=True, next=None),
    }


class ExportTests(unittest.TestCase):
    def test_inline_and_paged_exact_bytes(self):
        for view in ("handoff", "replay"):
            root, expected, pages = fixture(view)
            self.assertEqual(client.read_document({root: expected}.__getitem__, SESSION, view), expected.encode())
            reads = []
            def read(uri):
                reads.append(uri)
                return json.dumps(pages[uri])
            self.assertEqual(client.read_document(read, SESSION, view), expected.encode())
            self.assertEqual(reads, list(pages))

    def test_reject_foreign_or_noncanonical_next_before_reading(self):
        for view in ("replay", "handoff"):
            root, _, pages = fixture(view)
            first = pages[root]
            alternate = "handoff" if view == "replay" else "replay"
            next_uri = first["next"]
            for bad in (next_uri.replace("/42/", "/7/"), next_uri.replace(view, alternate),
                        next_uri.replace("~", "~0"), root, next_uri + "?page=2", None):
                with self.subTest(view=view, uri=bad):
                    response = json.dumps(dict(first, next=bad))
                    # Unexpected reads fail the test through KeyError.
                    with self.assertRaises(ValueError):
                        client.read_document({root: response}.__getitem__, SESSION, view)

    def test_malformed_and_corrupt_pages_fail_closed(self):
        for view in ("replay", "handoff"):
            root, _, pages = fixture(view)
            for idx, changes in [
                (0, {"complete": 0}), (0, {"total_bytes": True}), (0, {"offset": False}),
                (0, {"total_bytes": client.MAX_DOCUMENT_BYTES + 1}), (0, {"digest": "A" * 64}),
                (0, {"encoding": "latin1"}), (0, {"part": ""}), (0, {"part": "\ud800"}),
                (0, {"complete": True}), (1, {"digest": "f" * 64}), (1, {"offset": 1}),
                (1, {"total_bytes": 2}), (1, {"complete": False}), (1, {"next": root}),
                (1, {"schema": "wrong"}), (1, {"part": pages[list(pages)[1]]["part"].replace("schema", "sChEma")}),
            ]:
                with self.subTest(view=view, idx=idx, changes=changes):
                    p = copy.deepcopy(pages)
                    p[list(p)[idx]].update(changes)
                    with self.assertRaises(ValueError):
                        client.read_document(lambda uri: json.dumps(p[uri]), SESSION, view)

    def test_require_complete_handoff_identity(self):
        root, text, pages = fixture("handoff")
        for key, value in (("schema", "wrong"), ("ok", 1), ("session_id", "7"),
                           ("resource", root + "-wrong"), ("work_catalog", "df://session/7/work")):
            doc = json.loads(text)
            doc[key] = value
            with self.subTest(field=key), self.assertRaises(ValueError):
                client.read_document({root: json.dumps(doc)}.__getitem__, SESSION, "handoff")
        for idx in (0, 1):
            for key in ("session_id", "work_catalog", "ok"):
                p = copy.deepcopy(pages)
                del p[list(p)[idx]][key]
                with self.subTest(page=idx, field=key), self.assertRaises(ValueError):
                    client.read_document(lambda uri: json.dumps(p[uri]), SESSION, "handoff")

    def test_roundtrip_cli_exports_requested_documents(self):
        # Drive the actual client process and its stdio protocol. The fixture
        # supplies deterministic replay reports, not a simulated game engine.
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            peer = folder / "fixture-server"
            root, _, handoff_pages = fixture("handoff")
            replay_root, _, _ = fixture("replay")
            bundle = {"schema": "dfmcp.replay.bundle/3", "replayable": True,
                      "calls": [{"tool": "fortress.query", "arguments": {"mode": '{"limit":5}'},
                                 "result_commitment": {"profile": "dfmcp.replay.tool-payload/1"}},
                                {"tool": "fortress.wait", "arguments": {"max_game_ticks": 60}}]}
            replay_text = json.dumps(bundle)
            resources = {uri: json.dumps(page) for uri, page in handoff_pages.items()}
            resources[replay_root] = replay_text
            manifest = folder / "resources.json"
            manifest.write_text(json.dumps(resources))
            peer.write_text("#!" + sys.executable + "\n" + r'''
import json, sys
from pathlib import Path

if sys.argv[1] == "serve":
    for line in sys.stdin:
        req = json.loads(line)
        params = req["params"]
        result = {}
        if req["method"] == "tools/call":
            result = {"content": [{"text": json.dumps({"session_id": "42", "plan_digest": "plan"})}]}
        elif req["method"] == "resources/read":
            uri = params["uri"]
            resources = json.loads(Path(__file__).with_name("resources.json").read_text())
            result = {"contents": [{"uri": uri, "text": resources[uri]}]}
        print(json.dumps({"jsonrpc": "2.0", "id": req["id"], "result": result}), flush=True)
else:
    calls = json.loads(Path(sys.argv[2]).read_bytes())["calls"]
    for seq, (changed, field) in enumerate([
        (json.loads(calls[0]["arguments"]["mode"])["limit"] == 1, "result_commitment"),
        (calls[1]["arguments"]["max_game_ticks"] == 59, "anchor_after"),
    ]):
        if changed:
            print(json.dumps({"ok": False, "first_divergence": {
                "seq": seq, "tool": calls[seq]["tool"], "field": field}}))
            sys.exit(1)
    print(json.dumps({"ok": True, "replayed": len(calls), "verification": {
        "mode": "semantic_tool_results", "semantic_result_calls": 1}}))
''')
            peer.chmod(0o700)
            replay, handoff = folder / "bundle", folder / "handoff"
            command = [sys.executable, client.__file__, str(peer), "--output", str(replay)]
            subprocess.run(command + ["--handoff-output", str(handoff)], check=True, capture_output=True, timeout=60)
            self.assertEqual(replay.read_text(), replay_text)
            self.assertEqual(handoff.read_text(), fixture("handoff")[1])
            # A bad handoff cannot publish a good replay from the same invocation.
            resources[root] = json.dumps(dict(handoff_pages[root], next=replay_root))
            manifest.write_text(json.dumps(resources))
            replay.write_text("previous replay")
            handoff.write_text("previous handoff")
            bad = subprocess.run(command + ["--handoff-output", str(handoff)], capture_output=True, timeout=60)
            self.assertNotEqual(bad.returncode, 0)
            self.assertIn(b"invalid handoff continuation", bad.stderr)
            self.assertEqual((replay.read_text(), handoff.read_text()), ("previous replay", "previous handoff"))
            subprocess.run(command, check=True, capture_output=True, timeout=60)
            self.assertEqual(replay.read_text(), replay_text)

    def test_aliases_rejected_and_staging_is_per_complete_file(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            replay, handoff = folder / "replay", folder / "handoff"
            replay.write_bytes(b"original")
            symlink = folder / "symlink"
            symlink.symlink_to(replay)
            hardlink = folder / "hardlink"
            hardlink.hardlink_to(replay)
            for alias in (replay, symlink, hardlink):
                with self.assertRaises(ValueError):
                    client.validate_destinations([replay, alias])
            client.validate_destinations([replay, handoff])
            original_write = Path.write_bytes
            def fail_second(path, data):
                if data == b"second":
                    raise OSError("no space for handoff")
                return original_write(path, data)
            with patch.object(Path, "write_bytes", fail_second), self.assertRaises(OSError):
                client.save_documents([(replay, b"first"), (handoff, b"second")])
            self.assertEqual(replay.read_bytes(), b"original")
            self.assertFalse(handoff.exists())
            client.save_documents([(replay, b"first"), (handoff, b"second")])
            self.assertEqual((replay.read_bytes(), handoff.read_bytes()), (b"first", b"second"))


if __name__ == "__main__":
    unittest.main()
