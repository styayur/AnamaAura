"""Exercise the one-shot context client using a temporary Windows profile."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve(strict=True)


def run(*args, error=None):
    proc = subprocess.run([exe, *args], capture_output=True, timeout=15,
                          env=dict(os.environ, LOCALAPPDATA=str(home)))
    assert proc.returncode == (2 if error else 0), (proc.stdout, proc.stderr)
    value = json.loads(proc.stdout)
    if error:
        assert value["error"]["code"] == error and value["error"]["recovery"]
    return value


def call(name, error=None, **args):
    return run("--context", name, "--arguments", json.dumps(args), error=error)


with tempfile.TemporaryDirectory(prefix="aa-cli-") as tmp:
    home = Path(tmp)
    project = home / "示例"
    project.mkdir()
    settings = home / "LocalContextEngine" / "settings.json"
    settings.parent.mkdir()
    settings.write_text(json.dumps(dict(indexedDrives=[], contentRoots=[str(project)], projectHistory=True)))
    (project / "sample.rs").write_text("fn probe_cli() {}")
    caps = run("--capabilities")
    names = {t["name"] for t in caps["tools"]}
    assert {"search_symbols", "search_content", "get_project_changes"} <= names
    assert "get_changes_since" not in names and caps["contentRoots"] == 1
    for method in ("search_symbols", "search_content"):
        full = call(method, query="probe_cli")
        short = call(method, query="probe_cli", detail="location")
        assert len(full["results"]) == len(short["results"]) == 1
        assert "probe_cli" in full["results"][0].pop("snippet")
        assert "snippet" not in short["results"][0]
        assert full["results"][0]["path"] == short["results"][0]["path"]
    call("search_symbols", query="probe_cli", detail="unknown", error="invalid-params")
    call("search", limit=101, error="invalid-params")
    old = call("get_project_changes")
    (project / "event.rs").write_text("fn changed() {}")
    page = call("get_project_changes", cursor=old["cursor"])
    assert any("event.rs" in row["id"] for row in page["results"])
    settings.write_text("{}")
    call("get_project_changes", error="history-disabled")
    assert not call("search_symbols", query="probe_cli")["results"]
    print(json.dumps(dict(version=caps["version"], tools=sorted(names), compact=True, resumed=True,
                          revoked=True, sha256=hashlib.sha256(exe.read_bytes()).hexdigest())))
