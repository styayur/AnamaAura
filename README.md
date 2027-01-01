# AnamaAura

**Perceive the machine.** Give an agent local context about your projects. Search for a symbol, locate its declaration and check the project history before making a change.

[简体中文](README.zh-CN.md) · [Guide](docs/README.md) · [Windows downloads](https://github.com/styayur/AnamaAura/releases/latest) · [Project site](https://styayur.github.io/AnamaAura/)

**[v0.4.0 Cognition](https://github.com/styayur/AnamaAura/releases/tag/v0.4.0) · Windows x64 portable**. The [desktop preview](https://github.com/styayur/AnamaAura/releases/tag/desktop-v0.4.0-preview.1) requires an installed WebView2 runtime. Older [v0.2.0](https://github.com/styayur/AnamaAura/releases/tag/v0.2.0) clients scan all fixed drives when the drive list is empty. Review grants before rollback.

The v0.4.0 continuous run recorded 66,933 seconds with zero failed samples. The remaining 19,467 seconds of the 24-hour target were [WAIVED](docs/RELEASE_PREPARATION.md).

## Try the portable CLI

Download the ZIP and `SHA256SUMS.txt` from the same release. In PowerShell, open the download folder and run

```powershell
Get-FileHash .\anamaaura-windows-x64-v0.4.0.zip -Algorithm SHA256
```

Compare the hash with the ZIP entry in `SHA256SUMS.txt`. If they match, extract to a new directory. Open PowerShell there and run `.\anamaaura.exe --capabilities` to see the available tools and settings.

After [granting access](#give-access-deliberately) to a project, call `search_symbols` with `{"query":"FileProvider","detail":"location"}` for declaration locations. Reference candidates only match syntax and spelling.

Both `projectHistory` and `sourceLocations` default to off. The first retains observed paths and runtime metadata locally on request. The second allows declaration locations in some sources excluded by text filters. Read the [access boundaries](docs/SECURITY.md) before opting in. Once you have enabled `projectHistory`, selected `contentRoots` and restarted MCP, call `get_project_changes` without arguments and pass the returned `cursor` back on subsequent calls until `more` is false.

For a strict offline workflow, use the portable CLI and stdio MCP. The desktop preview depends on WebView2, whose child processes can connect externally. [Privacy details](docs/SECURITY.md) · [Release history](https://github.com/styayur/AnamaAura/releases)

For case-sensitive text on a single line, use `search_content` with `{"query":"FileProvider","mode":"literal","extension":"rs"}`. Check coverage before interpreting an empty page. Restart MCP to add access. Removed grants invalidate observations on the next request.

## Build v0.4.0 on Windows x64

Install current stable Rust MSVC and Visual Studio C++ Build Tools. From PowerShell run

```powershell
git clone https://github.com/styayur/AnamaAura
cd AnamaAura
git switch --detach v0.4.0
cargo build --release --locked
.\target\release\anamaaura.exe --index-status
.\target\release\anamaaura.exe --json "type:process cargo"
```

The CLI supports the [DSL](docs/DSL.md), English and Chinese rule-based queries, and legacy `localsearch.exe` syntax. Exit codes are 0 for hits, 1 for no matches and 2 for failure. For the desktop use Node 22, npm and WebView2. Run `npm ci --prefix apps/desktop` and `npm run tauri:dev --prefix apps/desktop`.

## Give access deliberately

Both file scopes start empty since v0.3. Close clients, back up existing settings and edit only the relevant fields in `%LOCALAPPDATA%\LocalContextEngine\settings.json` (UTF-8). You can also use Desktop → Settings → Index. For example

```json
{"indexedDrives":[],"contentRoots":["D:\\Projects\\example"],"indexBackend":"scan"}
```

- `contentRoots` authorizes project metadata **and matching text snippets**. Use dedicated working folders safe to share with your MCP client. AnamaAura runs no shell or model for a search. A client can forward results to an external model. Read [privacy limits](docs/SECURITY.md).
- `indexedDrives` enables traditional drive-wide name and path indexing. Use explicit drive letters, restart and run `.\anamaaura.exe --backend scan --rebuild-index` from the portable directory. Path filters only restrict results. Elevated [MFT/USN](docs/INDEXING.md) can reveal otherwise hidden names.
- Legacy settings and usage files stay in place. Rebuild scope-specific metadata caches. Read [migration and acceptance](docs/RELEASE_PREPARATION.md) before upgrading or rolling back.

## Connect an agent

Use an absolute path in your client's local stdio configuration.

```json
{"mcpServers":{"anamaaura":{"command":"C:\\tools\\anamaaura-mcp.exe"}}}
```

Try `search` with `{"kind":"port","query":"3000"}` for TCP ownership. Search for `{"kind":"workspace"}`, then pass a returned ID to `get_project_context`. Use `search_content` with `{"query":"compile","extension":"rs"}` to find a source line. The [MCP reference](docs/MCP.md) explains budgets, observation cursors, evidence and legacy client support.

The graph and text catalog are experimental. Git markers and observed file writes cannot establish uncommitted changes. Build tools may have no visible workspace. Text search is lexical. Model-backed semantic search is unavailable. [Benchmarks](docs/BENCHMARKS.md) cover synthetic workloads and retain unsuccessful results.

[Architecture](docs/ARCHITECTURE.md) · [Development](docs/DEVELOPMENT.md) · [Windows CI](.github/workflows/ci.yml) · [Contributing](CONTRIBUTING.md) · [Security reporting](SECURITY.md) · [MPL-2.0](LICENSE) · [Third-party notices](THIRD_PARTY_LICENSES.md)
