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

    def add(manager, package, version, license_id, folder, url, supplements=()):
        key = f"{package}@{version}"
        files = {SUPPLEMENT / f: url for f in supplements}
        for path in sorted(folder.iterdir()) if folder else ():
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

    loader_verified = False
    for pkg in metadata["packages"]:
        key = pkg["name"], "v" + pkg["version"]
        if key not in resolved:
            continue
        resolved.remove(key)
        if desktop and key[0] == "webview2-com-sys":
            loader = Path(pkg["manifest_path"]).parent / "x64/WebView2LoaderStatic.lib"
            expected = "89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8"
            if hashlib.sha256(loader.read_bytes()).hexdigest() != expected:
                raise ValueError("Reconcile WebView2Loader notices against the new SDK")
            loader_verified = True
        if pkg["source"]:
            add("cargo", pkg["name"], pkg["version"], pkg["license"],
                Path(pkg["manifest_path"]).parent,
                f"https://crates.io/api/v1/crates/{pkg['name']}/{pkg['version']}/download")
    if resolved:
        raise ValueError(f"Missing dependency metadata {resolved}")
    if desktop:
        if not loader_verified:
            raise ValueError("Missing WebView2 loader")
        native = [
            ("WebView2LoaderStatic.lib", "1.0.3800.47", "BSD-3-Clause",
             "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47",
             ["WebView2Loader-LICENSE.txt", "WebView2Loader-NOTICE.txt"]),
            ("NSIS", "3.13", "Zlib, bzip2, CPL-1.0 with LZMA exception",
             "https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip",
             ["nsis-COPYING.txt"]),
            ("nsis_tauri_utils.dll", "0.5.3", "Apache-2.0 OR MIT",
             "https://github.com/tauri-apps/nsis-tauri-utils/tree/13d9edd27b69310e108d6fbd49f90992f8a05390",
             ["nsis-tauri-utils-LICENSE_APACHE-2.0.txt", "nsis-tauri-utils-LICENSE_MIT.txt"]),
        ]
        for component, version, license_id, url, files in native:
            add("native", component, version, license_id, None, url, files)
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
               f"{compiler}. See rust-COPYRIGHT-library.html for the Rust standard library.",
               json.dumps(manifest, ensure_ascii=False, indent=2)]
    for digest, body in sorted(texts.items()):
        content.extend([digest, body])
    output = Path("target") / f"{name}-NOTICES.txt"
    output.parent.mkdir(exist_ok=True)
    output.write_text("\n\n".join(content), encoding="utf-8", newline="\n")
    print(output, len(manifest), "components", len(texts), "distinct texts")


compiler = subprocess.check_output(["rustc", "-V"], text=True).strip()
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
copyrights = sysroot / "share/doc/rust/COPYRIGHT-library.html"
Path("target").mkdir(exist_ok=True)
Path("target/rust-COPYRIGHT-library.html").write_bytes(copyrights.read_bytes())
metadata = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
inventory("portable", ["search-cli", "search-mcp", "index-service"])
inventory("desktop", ["anamaaura-desktop"], desktop=True)
