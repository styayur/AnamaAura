"""Verify the installed EXE against the bundle input without modifying either."""
from hashlib import sha256
from pathlib import Path
import sys


def verify(built, installed):
    # Tauri replaces the first marker before makensis, then restores the input.
    # https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.12.6/crates/tauri-bundler/src/bundle.rs
    unknown = b"__TAURI_BUNDLE_TYPE_VAR_UNK"
    nsis = b"__TAURI_BUNDLE_TYPE_VAR_NSS"
    if unknown not in built:
        raise ValueError("Missing Tauri bundle marker")
    expected = built.replace(unknown, nsis, 1)
    print("Tauri input SHA256", sha256(built).hexdigest())
    print("Expected NSIS payload SHA256", sha256(expected).hexdigest())
    print("Installed desktop SHA256", sha256(installed).hexdigest())
    if installed != expected:
        raise ValueError("Installed EXE differs from NSIS payload")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).read_bytes(), Path(sys.argv[2]).read_bytes())
