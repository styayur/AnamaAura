# Pull request

## What changed

<!-- One paragraph. If it fixes an issue, link it. -->

## How it was verified

Run these commands from the repository root on Windows. List any skipped checks and link the relevant CI results.

- [ ] `npm ci --prefix apps/desktop` and `npm run build --prefix apps/desktop` to embed the frontend
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo test --workspace` and `cargo build --release --locked`
- [ ] [Desktop checks](../docs/DEVELOPMENT.md) for desktop changes

## Checklist

- [ ] No new `unwrap()`/`expect()`/`todo!()` in production code
- [ ] New user-facing strings are in **both** `en-US.json` and `zh-CN.json`
- [ ] New errors carry a stable code and a user-facing hint
- [ ] No search logic was added to a front end — it belongs in `search-daemon`
- [ ] Nothing on the search path reaches the network
