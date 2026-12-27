"""Emit a conservative per-package Windows dependency inventory and full notices."""
import hashlib
import json
import subprocess
from pathlib import Path

TARGET = "x86_64-pc-windows-msvc"
SUPPLEMENT = Path("security/notices")
SOURCES = json.loads((SUPPLEMENT / "sources.json").read_bytes())


def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--locked"], encoding="utf-8")


def inventory(name, packages, desktop=False):
    tree = cargo("tree", "--target", TARGET, "--prefix", "none", "--edges", "normal,build",
                 "--format", "{p}", *(arg for pkg in packages for arg in ("-p", pkg)))
    resolved = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    manifest = []
    texts = {}

    def add(manager, package, version, license_id, folder, url):
        key = f"{package}@{version}"
        files = {}
        for path in sorted(folder.iterdir()):
            if path.is_file() and path.name.lower().startswith(
                    ("license", "licence", "copying", "notice", "copyright", "unlicense")):
                files[path] = url
        for filename, source in SOURCES.get(key, {}).items():
            files[Path("LICENSE") if filename == "LICENSE" else SUPPLEMENT / filename] = source
        if not files or not license_id:
            raise ValueError(f"Missing {manager} notice for {key}")
        references = []
        for path, source in files.items():
            data = path.read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            texts[digest] = data.decode("utf-8")
            references.append(dict(file=path.name, sha256=digest, source=source))
        manifest.append(dict(manager=manager, package=key, license=license_id, source=url, notices=references))

    for pkg in metadata["packages"]:
        key = pkg["name"], "v" + pkg["version"]
        if key not in resolved:
            continue
        resolved.remove(key)
        if pkg["source"]:
            add("cargo", pkg["name"], pkg["version"], pkg["license"],
                Path(pkg["manifest_path"]).parent,
                f"https://crates.io/api/v1/crates/{pkg['name']}/{pkg['version']}/download")
    if resolved:
        raise ValueError(f"Missing dependency metadata {resolved}")
    if desktop:
        root = Path("apps/desktop")
        lock = json.loads((root / "package-lock.json").read_bytes())
        for key, pkg in lock["packages"].items():
            if key and not pkg.get("dev"):
                add("npm", key.split("node_modules/")[-1], pkg["version"], pkg.get("license"),
                    root / key, pkg["resolved"])
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    content = [Path("THIRD_PARTY_LICENSES.md").read_text(encoding="utf-8"),
               f"Source https://github.com/styayur/AnamaAura/tree/{source}",
               f"{name} Windows x64, including build dependencies. Notice references use SHA-256.",
               json.dumps(manifest, ensure_ascii=False, indent=2)]
    for digest, body in sorted(texts.items()):
        content.extend([digest, body])
    output = Path("target") / f"{name}-NOTICES.txt"
    output.parent.mkdir(exist_ok=True)
    output.write_text("\n\n".join(content), encoding="utf-8", newline="\n")
    print(output, len(manifest), "components", len(texts), "distinct texts")


metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
inventory("portable", ["search-cli", "search-mcp", "index-service"])
inventory("desktop", ["anamaaura-desktop"], desktop=True)
