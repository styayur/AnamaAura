# Development

## Environment

Use Windows x64, current stable Rust MSVC, Visual Studio C++ Build Tools, Node 22
(the CI version) and npm. Desktop requires WebView2. Cargo declares Rust 1.82,
but the locked SQLite bindings require at least 1.89 and the desktop dependencies require at least 1.90. Use the stable toolchain tested in CI. Linux is not a supported runtime backend.

## Build and existing gates

Run the [Windows CI](../.github/workflows/ci.yml) workspace checks from the repository root. Build the embedded desktop assets before testing the whole workspace.

```powershell
npm ci --prefix apps/desktop
npm run build --prefix apps/desktop
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --release --locked
```

For the desktop, run these additional checks after installing the dependencies above.

```powershell
npm run check:toolchain --prefix apps/desktop
npm audit --audit-level=moderate --prefix apps/desktop
npm run lint --prefix apps/desktop
npm run typecheck --prefix apps/desktop
cargo check -p anamaaura-desktop
npm run tauri:build --prefix apps/desktop
```

Workspace output is under `target/release/`, including CLI, MCP and optional
index-service binaries. Installer output is under `target/release/bundle/`.
A plain `cargo test` skips the desktop crate. Use `--workspace` for CI coverage.
Native Windows checks also exercise the installed application, upgrades, the
service and disposable NTFS volumes.

## Documentation and contribution

Keep English and Chinese README capability/version statements aligned. Run the
[documentation checks](DOCUMENTATION_CHECKS.md) and verify CLI examples against
`--help`. Release descriptions must distinguish Stable, Experimental and Future.
Follow [Contributing](../CONTRIBUTING.md) for provider and translation changes.
Historical architecture, delivery notes and raw benchmark captures are retained
in the [archive](archive/README.md); they are not current installation guidance.

## Release readiness

See [Release preparation](RELEASE_PREPARATION.md) for migration steps, publication gates and the results for each published build.
