"""Run against a packaged MCP host with disposable, explicit grants."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve(strict=True)
serial = 0


def launch():
    return subprocess.Popen([exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            env=dict(os.environ, LOCALAPPDATA=str(home)))


def call(child, error=None, **args):
    global serial
    serial += 1
    payload = dict(jsonrpc="2.0", id=serial, method="tools/call",
                   params=dict(name="get_project_changes", arguments=args))
    child.stdin.write(json.dumps(payload).encode() + b"\n")
    child.stdin.flush()
    reply = json.loads(child.stdout.readline())["result"]
    body = reply["structuredContent"]
    if error:
        assert reply["isError"] and body["code"] == error, body
    else:
        assert not reply.get("isError"), body
    return body


def finish(child):
    child.stdin.close()
    assert child.wait(timeout=10) == 0


with tempfile.TemporaryDirectory(prefix="aa-probe") as tmp:
    home = Path(tmp)
    profile = home / "LocalContextEngine"
    profile.mkdir()
    cfg = profile / "settings.json"
    db = profile / "Cognition" / "projects.sqlite3"
    a, b = home / "工程甲", home / "工程乙"
    for root in (a, b):
        root.mkdir()
        (root / "Cargo.toml").write_text("[package]")
    content = "do_not_retain_contents"
    original = a / "lib.rs"
    original.write_text(content)
    (b / ".env").write_text("test-only")
    grant = json.dumps(dict(projectHistory=True, contentRoots=[str(a), str(b)]))
    cfg.write_text("{}")
    child = launch()
    call(child, "history-disabled")
    finish(child)
    assert not db.exists()

    cfg.write_text(grant)
    child = launch()
    first = call(child)
    assert first["entities"] >= 5 and not first["results"]
    original.rename(b / "moved.rs")
    child.kill()
    child.wait(timeout=10)

    # A writer dies after dirty pages have spilled to its rollback journal.
    script = """import sqlite3,os,sys
conn=sqlite3.connect(sys.argv[1])
conn.execute('PRAGMA cache_size=1')
conn.execute('BEGIN IMMEDIATE')
conn.execute('DELETE FROM nodes')
conn.execute('DELETE FROM scope')
conn.execute('INSERT INTO events VALUES(888888,1,?,?)',('crash','not-committed'))
os._exit(23)
"""
    assert subprocess.run([sys.executable, "-c", script, db], timeout=15).returncode == 23
    assert db.with_name(db.name + "-journal").is_file()
    child = launch()
    cursor = first["cursor"]
    rows = []
    for _ in range(32):
        page = call(child, limit=1, cursor=cursor)
        cursor = page["cursor"]
        rows.extend(page["results"])
        if not page["more"]:
            break
    assert not page["more"]
    seq = [r["sequence"] for r in rows]
    assert seq == sorted(set(seq)) and all(r["historical"] for r in rows)
    assert any(r["change"] == "observed" and r["id"].endswith("moved.rs") for r in rows)
    assert any(r["change"] == "no_longer_observed" and r["id"].endswith("lib.rs") for r in rows)
    assert not call(child, cursor=cursor)["results"]
    (b / "moved.rs").unlink()
    gone = call(child, cursor=cursor)
    assert any(r["change"] == "no_longer_observed" and r["id"].endswith("moved.rs") for r in gone["results"])
    assert content.encode() not in db.read_bytes() and b".env" not in db.read_bytes()

    cfg.write_text("{}")
    call(child, "history-disabled")
    cfg.write_text(grant)
    call(child, "history-disabled")
    finish(child)
    conn = sqlite3.connect(db)
    assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    for table in ("scope", "events", "nodes"):
        assert conn.execute("SELECT count(*) FROM " + table).fetchone()[0] == 0
    conn.close()
    child = launch()
    call(child, "invalid-cursor", cursor=cursor)
    finish(child)

    duplicate = home / "duplicate.db"
    os.link(db, duplicate)
    child = launch()
    call(child, "storage-unavailable")
    finish(child)
    duplicate.unlink()
    cfg.write_text("{}")
    child = launch()
    call(child, "history-disabled")
    finish(child)
    assert b"Cargo.toml" not in db.read_bytes()
    print(json.dumps(dict(sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),
                          calls=serial, replayed=len(rows), integrity="ok", revoked=True)))
