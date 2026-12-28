"""Replay all AMCB v2 definitions over a real stdio connection."""
import hashlib
import io
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import time

exe, rg, oracle, output = map(Path, sys.argv[1:])
baseline = json.loads(oracle.read_bytes())
assert not output.exists()
report = dict(source=subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip(),
              sha256=hashlib.sha256(exe.read_bytes()).hexdigest(), samples=[])


def query(name, mode="definition"):
    frame = dict(jsonrpc="2.0", id=1, method="tools/call",
                 params=dict(name="search_symbols", arguments=dict(query=name, mode=mode, limit=10)))
    child.stdin.write(json.dumps(frame).encode()+b"\n")
    child.stdin.flush()
    answer = json.loads(child.stdout.readline())["result"]
    assert not answer.get("isError"), answer
    return answer["structuredContent"]


with tempfile.TemporaryDirectory(prefix="aav2") as tmp:
    home = Path(tmp)
    root = home/"工作区"
    files = {}
    for label,path,rev,dirs in [
        ("aura",Path("."),"50544e8f22e0207933bd6de47ea523dc366a7319",["crates","apps/desktop/src","scripts"]),
        ("ripgrep",rg,"4649aa9700619f94cf9c66876e9549d83420e16c",["crates"])]:
        archive=subprocess.check_output(["git","-C",path,"archive",rev,"--",*dirs])
        with tarfile.open(fileobj=io.BytesIO(archive)) as stream:
            for item in stream:
                if item.isfile() and Path(item.name).suffix in {".rs",".ts",".tsx",".py",".js",".mjs",".c",".cpp"}:
                    name=label+"/"+item.name
                    target=root/name
                    assert target.resolve().is_relative_to(root.resolve())
                    target.parent.mkdir(exist_ok=True,parents=True)
                    files[name]=stream.extractfile(item).read()
                    target.write_bytes(files[name])
    report["corpus_sha256"]=hashlib.sha256(b"".join(p.encode()+b"\0"+hashlib.sha256(b).digest()
                                                    for p,b in sorted(files.items()))).hexdigest()
    assert len(files)==191 and report["corpus_sha256"]==baseline["corpus_sha256"]
    cfg=home/"LocalContextEngine"
    cfg.mkdir()
    (cfg/"settings.json").write_text(json.dumps({"contentRoots":[str(root)],"sourceLocations":True}))
    child=subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,env=dict(os.environ,LOCALAPPDATA=tmp))
    try:
        for sample in baseline["samples"]:
            name=sample["query"]
            start=time.perf_counter()
            result=query(name)
            ms=round((time.perf_counter()-start)*1000,4)
            hits=[]
            for h in result["results"]:
                assert h["name"]==name and h["source"] in ("Tree-sitter","Tree-sitter declaration location only")
                if h["source"]!="Tree-sitter":
                    assert "snippet" not in h
                path=Path(h["path"]).relative_to(root).as_posix()
                line=files[path].split(b"\n")[h["line"]-1]
                assert line[h["column_utf8"]-1:].startswith(name.encode())
                hits.append([path,h["line"]])
            rank=next((i for i,h in enumerate(hits,1) if h in sample["expected"]),None)
            report["samples"].append(dict(query=name,expected=sample["expected"],hits=hits,rank=rank,ms=ms))
            if len(report["samples"]) in (1,2,450):
                report[str(len(report["samples"]))]=dict(coverage=result["coverage"],parsing=result["parsing"])
        added=root/"跨目录.rs"
        added.write_text("fn demo_added() {}")
        assert query("demo_added")["results"]
        added.write_text("// 中文\nfn demo_edited() { demo_edited(); }",encoding="utf-8")
        changed=query("demo_edited","all")
        assert changed["parsing"]["incremental"]==1 and changed["results"][0]["kind"]=="function"
        assert changed["results"][1]["kind"]=="reference_candidate"
        assert not query("demo_added")["results"]
        added.unlink()
        assert not query("demo_edited")["results"]
        report["edit_and_remove"]=True
    finally:
        child.stdin.close()
        child.wait(timeout=15)
        rows=[r for r in report["samples"] if r["expected"]]
        times=sorted(r["ms"] for r in rows)
        report["summary"]=dict(positive=len(rows),top1=sum(r["rank"]==1 for r in rows),
            top10=sum(r["rank"] is not None for r in rows),
            abstained=sum(not r["hits"] for r in report["samples"] if not r["expected"]),
            p95_ms=times[math.ceil(.95*len(times))-1] if times else None)
        with output.open("x",encoding="utf-8") as f:
            json.dump(report,f,indent=2,ensure_ascii=False)
        print(report["summary"])
assert len(rows)==448 and len(report["samples"])==450
assert report["summary"]["top10"]==448 and report["summary"]["abstained"]==2
