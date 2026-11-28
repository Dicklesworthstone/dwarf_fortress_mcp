#!/usr/bin/env python3
"""Record a laboratory session over real stdio, export its replay bundle from
df://session/{id}/replay, and re-execute it with `dwarf-fortress-mcp replay`.
Then change a read result without changing the world, and separately change a
wait, showing the replayer localizing both kinds of divergence.

Usage: python3 scripts/lab_replay_roundtrip.py [path/to/dwarf-fortress-mcp] [--output bundle.json] [--handoff-output handoff.json]
"""
import argparse
from contextlib import ExitStack
import copy
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

# Client-side bound on each complete export, including direct documents.
MAX_DOCUMENT_BYTES = 32 * 1024 * 1024


def read_document(read_resource, session, view):
    """Read one session resource, following only its exact digest/offset cursor."""
    schema = {"handoff": "dfmcp.lab-handoff/1", "replay": "dfmcp.replay.bundle/3"}[view]
    root = f"df://session/{session}/{view}"
    work = f"df://session/{session}/work"
    page_schema = f"dfmcp.{view}.page/1"
    text = read_resource(root)
    page = json.loads(text)
    if not isinstance(page, dict):
        raise ValueError(f"invalid {view} document")
    if page.get("schema") == page_schema:
        digest, total = page.get("digest"), page.get("total_bytes")
        if (not isinstance(digest, str) or re.fullmatch("[0-9a-f]{64}", digest) is None
                or type(total) is not int or not 0 < total <= MAX_DOCUMENT_BYTES):
            raise ValueError(f"invalid {view} page digest or total length")
        data = bytearray()
        while True:
            if (not isinstance(page, dict) or page.get("schema") != page_schema
                    or page.get("encoding") != "json_utf8" or page.get("digest") != digest
                    or type(page.get("total_bytes")) is not int or page["total_bytes"] != total
                    or type(page.get("offset")) is not int or page["offset"] != len(data)
                    or not isinstance(page.get("part"), str)
                    or type(page.get("complete")) is not bool or "next" not in page):
                raise ValueError(f"inconsistent {view} page")
            if view == "handoff" and (page.get("ok") is not True or page.get("session_id") != session
                                      or page.get("work_catalog") != work):
                raise ValueError("handoff page belongs to a different session")
            part = page["part"].encode("utf-8")
            if not part or len(data) + len(part) > total:
                raise ValueError(f"invalid {view} page length")
            data.extend(part)
            complete = len(data) == total
            next_uri = None if complete else f"{root}-{digest}~{len(data)}"
            if page["complete"] != complete or page["next"] != next_uri:
                raise ValueError(f"invalid {view} continuation")
            if complete:
                break
            page = json.loads(read_resource(next_uri))
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"{view} document digest mismatch")
        document = bytes(data)
        value = json.loads(document.decode("utf-8"))
    else:
        document = text.encode("utf-8")
        value = page
    if (len(document) > MAX_DOCUMENT_BYTES or not isinstance(value, dict)
            or value.get("schema") != schema):
        raise ValueError(f"expected complete {schema} document")
    if view == "handoff" and (value.get("ok") is not True or value.get("session_id") != session
                              or value.get("resource") != root or value.get("work_catalog") != work):
        raise ValueError("handoff document does not identify the originating session")
    return document


def validate_destinations(paths):
    for idx, path in enumerate(paths):
        if not path.parent.is_dir() or (path.exists() and not path.is_file()):
            raise ValueError(f"invalid document destination: {path}")
        for other in paths[:idx]:
            if (path.resolve() == other.resolve()
                    or (path.exists() and other.exists() and path.samefile(other))):
                raise ValueError("replay and handoff outputs must be distinct files")


def save_documents(outputs):
    # Stage every verified document before replacing a destination.
    with ExitStack() as staging:
        prepared = []
        for path, document in outputs:
            directory = staging.enter_context(tempfile.TemporaryDirectory(dir=path.parent))
            staged = Path(directory) / "document"
            staged.write_bytes(document)
            prepared.append((staged, path))
        for staged, path in prepared:
            staged.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", default="target/debug/dwarf-fortress-mcp")
    parser.add_argument("--output", type=Path, help="save the original verified UTF-8 replay bundle")
    parser.add_argument("--handoff-output", type=Path, help="save the complete same-session handoff document")
    args = parser.parse_args()
    validate_destinations([path for path in (args.output, args.handoff_output) if path is not None])
    BINARY = args.binary
    META = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {"tools": {"listChanged": True}},
            "io.modelcontextprotocol/clientInfo": {"name": "replay", "version": "0.0.1"}}
    p = subprocess.Popen([BINARY, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.DEVNULL, text=True)
    n = [0]
    def call(method, params):
        n[0] += 1
        p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n[0], "method": method, "params": dict(params, _meta=META)}) + "\n")
        p.stdin.flush()
        while True:
            line = p.stdout.readline()
            if not line:
                raise SystemExit("eof")
            if line.lstrip().startswith("{"):
                msg = json.loads(line)
                if msg.get("id") == n[0]:
                    return msg
    def tool(name, args):
        return json.loads(call("tools/call", {"name": name, "arguments": args})["result"]["content"][0]["text"])
    def read_resource(uri):
        contents = call("resources/read", {"uri": uri})["result"]["contents"]
        if (len(contents) != 1 or contents[0].get("uri") != uri
                or not isinstance(contents[0].get("text"), str)):
            raise ValueError("resource response does not identify the requested URI")
        return contents[0]["text"]

    try:
        call("server/discover", {})
        caps = [["observe", "read_only"], ["query", "read_only"], ["plan", "reversible"], ["control_clock", "reversible"], ["designate", "guarded"]]
        sid = tool("fortress_open_session", {"paused": False, "scenario": "starter_fortress", "requested_capabilities": caps, "max_game_ticks": 5000})["session_id"]
        tool("fortress_query", {"session_id": sid,
                                 "mode": json.dumps({"mode": "entities", "kind": "unit", "limit": 5})})
        pl = tool("fortress_plan", {"session_id": sid, "actions": json.dumps([{"action": {"kind": "designate_dig", "min": [1, 3, 10], "max": [5, 5, 10], "mode": "mine"}}])})
        tool("fortress_commit", {"session_id": sid, "plan_digest": pl["plan_digest"]})
        for _ in range(3):
            tool("fortress_wait", {"session_id": sid, "max_game_ticks": 60})
        document = read_document(read_resource, sid, "replay")
        handoff = read_document(read_resource, sid, "handoff") if args.handoff_output else None
    finally:
        try:
            p.stdin.close()
        finally:
            try:
                p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
                raise

    bundle = json.loads(document)
    print("recorded calls:", len(bundle["calls"]), "replayable:", bundle["replayable"])

    def reseal(value):
        calls = json.dumps(value["calls"], separators=(",", ":"), sort_keys=True, ensure_ascii=False)
        value["calls_digest"] = hashlib.sha256(b"dfmcp-replay-bundle-calls/3\0" + calls.encode()).hexdigest()

    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "bundle.json"
        path.write_bytes(document)
        out = subprocess.run([BINARY, "replay", path], capture_output=True, text=True, check=True)
        report = json.loads(out.stdout)
        if report["ok"] is not True or report["replayed"] != len(bundle["calls"]):
            raise ValueError(f"replay did not reproduce every recorded call: {report}")
        verification = report.get("verification") or {}
        if (verification.get("mode") != "semantic_tool_results"
                or verification.get("semantic_result_calls", 0) < 1):
            raise ValueError(f"replay did not verify semantic tool results: {report}")
        print("replay:", out.stdout.strip())

        for target, field in [("fortress.query", "result_commitment"), ("fortress.wait", "anchor_after")]:
            changed = copy.deepcopy(bundle)
            seq = next(i for i, entry in enumerate(changed["calls"]) if entry.get("tool") == target)
            entry = changed["calls"][seq]
            if target == "fortress.query":
                if entry["result_commitment"]["profile"] != "dfmcp.replay.tool-payload/1":
                    raise ValueError("entities query was excluded from semantic replay verification")
                query = json.loads(entry["arguments"]["mode"])
                query["limit"] = 1
                entry["arguments"]["mode"] = json.dumps(query)
            else:
                entry["arguments"]["max_game_ticks"] = 59
            # Recompute transport integrity so the verifier must compare execution,
            # rather than merely reject an out-of-date bundle checksum.
            reseal(changed)
            path.write_text(json.dumps(changed), encoding="utf-8")
            out = subprocess.run([BINARY, "replay", path], capture_output=True, text=True)
            report = json.loads(out.stdout)
            divergence = report.get("first_divergence") or {}
            if (out.returncode == 0 or report.get("ok") is not False or divergence.get("seq") != seq
                    or divergence.get("tool") != target or divergence.get("field") != field):
                raise ValueError(f"replayer failed to localize altered {target}: {report}")
            print("tampered replay:", out.stdout.strip())

    outputs = [(path, data) for path, data in ((args.output, document), (args.handoff_output, handoff)) if path]
    save_documents(outputs)
    if args.output:
        print("saved verified replay:", args.output)
    if args.handoff_output:
        print("saved verified handoff:", args.handoff_output)
    print("ok")


if __name__ == "__main__":
    main()
