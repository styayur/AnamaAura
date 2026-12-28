"""Two real, simultaneous Rust builds and listeners in separate granted trees."""
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time

exe = Path(sys.argv[1]).resolve(strict=True)
state = {"binary_sha256": hashlib.sha256(exe.read_bytes()).hexdigest(), "queries": 0}
source = """
use std::net::TcpListener;
fn main() {
    let listener = TcpListener::bind(("127.0.0.1",0)).unwrap();
    println!("{}", listener.local_addr().unwrap().port());
    std::io::stdin().read_line(&mut String::new()).unwrap();
}
"""


def call(name="search", **args):
    state["queries"] += 1
    if name == "search":
        args.setdefault("kind", "workspace")
    frame = dict(jsonrpc="2.0", method="tools/call", id=state["queries"],
                 params=dict(name=name, arguments=args))
    host.stdin.write(json.dumps(frame).encode() + b"\n")
    host.stdin.flush()
    result = json.loads(host.stdout.readline())["result"]
    assert not result.get("isError"), result["structuredContent"].get("code")
    return result["structuredContent"]


with tempfile.TemporaryDirectory(prefix="aaevents") as temp:
    base = Path(temp)
    roots = [base / "工程甲", base / "工程乙"]
    for n, root in enumerate(roots):
        root.mkdir()
        (root / "Cargo.toml").write_text(f'[package]\nname="probe{n}"\nversion="1.0.0"\n')
        (root / "main.rs").write_text(source)
    cfg = base / "LocalContextEngine" / "settings.json"
    cfg.parent.mkdir()
    cfg.write_text(json.dumps(dict(projectHistory=True, contentRoots=list(map(str,roots)))))
    host = sp.Popen([exe],stdin=sp.PIPE,stdout=sp.PIPE,env=dict(os.environ,LOCALAPPDATA=temp))
    workers = []
    builds = []
    try:
        cold = call()
        warm = call()
        assert len(cold["results"]) == 2 and warm["coverage"]["reused_roots"] == 2
        state["first_ms"], state["repeat_ms"] = cold["elapsed_ms"], warm["elapsed_ms"]
        old = roots[0]/"trace.log"
        old.write_text("building")
        changed = call()
        assert changed["coverage"]["rescanned_roots"] == changed["coverage"]["reused_roots"] == 1
        old.rename(roots[1]/"renamed.log")
        moved = call(kind="log")
        assert len(moved["results"]) == 1 and moved["results"][0]["name"] == "renamed.log"
        assert moved["coverage"]["rescanned_roots"] == 2
        initial = call("get_project_changes")
        for n, root in enumerate(roots):
            builds.append(sp.Popen(["rustc","--edition=2021","main.rs","-o",f"probe{n}.exe"],cwd=root))
        while any(b.poll() is None for b in builds):
            result = call()
            assert len(result["results"]) == 2
            time.sleep(.05)
        assert all(b.wait(timeout=15)==0 for b in builds)
        for n, root in enumerate(roots):
            workers.append(sp.Popen([root/f"probe{n}.exe"],stdin=sp.PIPE,stdout=sp.PIPE))
        ports = [int(w.stdout.readline()) for w in workers]
        events = call("get_project_changes", cursor=initial["cursor"],limit=100)
        assert not events["more"]
        linked = []
        for worker, port in zip(workers,ports):
            matches = [r["id"] for r in events["results"] if r["id"].startswith(f"process:{worker.pid}:")]
            assert len(matches) == 1
            links = call("get_related_entities", id=matches[0], kind="port")["results"]
            assert any(l["entity"]["attributes"]["port"]==port and not l["edge"]["inferred"] for l in links)
            linked.extend(matches)
        for w in workers:
            w.stdin.close()
            assert w.wait(timeout=15) == 0
        delta = call("get_project_changes",cursor=events["cursor"],limit=100)
        missing = [r["id"] for r in delta["results"] if r["change"]=="no_longer_observed"]
        assert set(linked) <= set(missing)
        state.update(observed=len(linked), stopped=len(linked), cross_root=True)
        cfg.write_text("{}")
        assert not call()["results"]
    finally:
        for p in workers+builds:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=15)
        host.stdin.close()
        host.wait(timeout=15)
print(json.dumps(state))
