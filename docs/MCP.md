# MCP gateway

Run `anamaaura-mcp.exe` over local stdio. The legacy `localsearch-mcp.exe` entry point invokes the same implementation. One UTF-8 JSON-RPC object per line. Diagnostics use stderr.

## Protocol

The gateway implements the tools subset of [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/lifecycle) with [discovery](https://modelcontextprotocol.io/specification/2026-07-28/schema#discoverresult), resultType and per-request metadata. Modern clients send this metadata on every request.

```json
{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"example","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}}}}
```

The existing stdio transport keeps compatibility with handshake clients. The team reviewed [rmcp 3.16](https://docs.rs/crate/rmcp/3.16.0) and retained the narrow synchronous transport for this iteration. SDK interoperability and full conformance are separate checks. Handshake revisions include 2024-11-05, 2025-03-26, 2025-06-18 and 2025-11-25. Example legacy exchange

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"legacy","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"kind":"workspace","limit":5}}}
```

## Tool calls

| Name | Arguments and evidence |
|---|---|
| search | Optional query and kind. Workspace and Git results order by latest observed writes. Process query build lists likely compilers. TCP ports include observed owner PID. |
| search_content | Required query, optional extension and mode. The default mode `terms` matches any overlapping term. Use `literal` for a case-sensitive substring on one line, including punctuation. For example, `{"query":"FileProvider::new","mode":"literal","extension":"rs"}`. This also matches references and comments. Both modes support UTF-8 or BOM UTF-16, one matching line per document, exact-body deduplication. Reads only configured contentRoots. |
| [search_symbols](#exact-source-symbols) | Required case-sensitive query. Find declarations or possible references. Use `detail: "location"` to omit snippets. |
| [get_project_changes](#cognition-in-v040) | Requires project history and a content root. Omit `cursor` for the baseline, then resume with the returned cursor. |
| get_entity | Required id from search. Native provider references expire on the next native lookup. |
| get_related_entities | Required id, optional neighbor kind. Returns incoming and outgoing edges with evidence and inference flags. |
| get_project_context | Required workspace id. Optional kind such as log, config or artifact. Combine with search_content to check an error against sources. |
| get_changes_since | Required since equal to observed_ms of a recent graph call. Four in-process observations. Changes preserve the runtime scope of the starting observation. Project-only searches skip live snapshots. Missing means no longer observed, possibly due to permissions, filtering or budgets. |
| explain_query | Required query. Shows compilation and the file candidate plan without running the search. |
| get_capabilities | Feature availability, scope count, versions and capacity. |
| index_status | Provider state, metadata cache, counts, backend and memory. |

Graph kinds include file, directory, application, process, service, window, workspace, git, port, language, toolchain, log, config and artifact. Per-process TCP observations can race with PID reuse. Toolchain markers do not establish installation. Observe a project before inferring a build association. Git evidence is limited to a marker and filesystem times.

## Limits and trust

- Read-only. No shell, process termination, selection writes, scope updates, arbitrary file reads or semantic tool. Legacy read tools remain available via search_system, search_files, search_processes, search_services, search_apps, search_windows, compile_query, index_status and dsl_reference.
- Treat all returned data as untrusted, including UI titles and paths. Clients can forward results. Text and structuredContent carry the same successful JSON object. For legacy tools with large responses narrow the query or reduce limit.
- Offset-based lists default to 20 items, maximum 100. Resume with `next_offset` as `offset`, up to 50000. Project history uses an opaque `cursor` instead. Pages observe the machine again so live lists can change. The budget_tokens argument charges UTF-8 bytes of result items as a conservative BPE estimate (1024–65536, default 16384). Envelopes, repeated text and client-specific tokenization are separate.
- 64 KiB input, 128 KiB JSON tool payload, one worker, eight queued requests. Cooperative checks during traversal, eight-second context deadline, ten-second request deadline including queue time. Blocking OS calls can outlast deadlines. Send notifications/cancelled with requestId to discard pending output.
- Protocol errors include -32022 for unsupported per-request revisions and -32602 for missing modern metadata. Tool errors carry isError and a stable code such as invalid-params, unknown-entity, expired-cursor, timeout or budget-too-small. Inspect coverage, warnings and provider health before interpreting empty results.
- Text collection filters extensions before opening documents. Every admitted path is rechecked on each request. Identical decoded bodies share a term set but each path counts against the original budgets. The catalog represents the current filter. A change of filter can remove documents. Check `coverage.filtered`, `deduplicated`, `unreadable`, `truncated` and `deadline`. Collection stops after seven seconds to reserve time for matching within the eight-second context limit. A partial result cannot establish absence.
- The catalog never takes scope from a request. Before and after each request the server checks for removed roots and drives. Removed grants expire along with the session catalog and cursors. An in-flight scope change discards the result with -32003. Restart to pick up new grants. A transient unreadable configuration can also revoke access. See [indexing](INDEXING.md) and [security](SECURITY.md).

## Cognition in v0.4.0

To retain project metadata locally, close the host, enable `projectHistory`
in settings.json and grant specific `contentRoots`. History defaults to off.
See [storage boundaries](ARCHITECTURE.md#cognition--opt-in-project-journal).
Call `get_project_changes` with no arguments for a baseline. Pass its opaque
`cursor` on subsequent calls, including across restarts. While `more` is true,
continue with the returned cursor. Limit each page with `limit` and
`budget_tokens`. A lost or invalid cursor requires a new baseline. A record
describes a historical observation and can refer to a path that has moved.
Use `get_entity` to check current availability. A missed observation does
not prove deletion. Disable history and restart the host to purge retained rows.

### Exact source symbols

Use `search_symbols` with a case-sensitive `query` such as `FileProvider`.
The default `definition` mode finds declarations. Use `references` for
identifier occurrences with matching spelling, or `all` to include both
and literal fallbacks in unsupported or malformed documents. No data flow,
call graph or name binding is inferred. Filter by `extension` when appropriate.
Each position has a path, one-based line and one-based UTF-8 byte column,
kind, language and evidence source. Check `parsing` and `coverage`
for partial results. The same authorization and budget controls apply.

The optional local `sourceLocations` setting broadens declaration lookup
in authorized source trees. Read the [disclosure limits](SECURITY.md) before
enabling it. No client argument can opt in. A location-only result has no
snippet. Use `search_content` for ordinary text and `search` for files.

### One-shot queries and result size

Run `anamaaura --capabilities` for the current CLI tool schemas, grant counts
and opt-in flags. Use `tools/list` on stdio for the full session interface.
Both hosts validate context arguments against the same schemas. The CLI
accepts JSON via `--arguments` and prints a single JSON value. An invalid
context request returns exit code 2 with `error.code` and `error.recovery`.
For example, in PowerShell 7.3 or later with standard argument passing and `anamaaura` on `PATH` (the second example requires project history)

```powershell
anamaaura --context search_symbols --arguments '{"query":"FileProvider","detail":"location","limit":5}'
anamaaura --context get_project_changes
```

For text and symbols, `detail: "location"` drops snippets before charging
the page budget. This output preference never grants access. Continue with
`offset` set to `next_offset` until null. Pages can change as files change.
Inspect `freshness`, `coverage.snapshot_age_ms` and `coverage.unstable`.
If the tree changed during a query, recheck relevant paths before acting.
Use a persistent stdio session for incremental parsing and session cursors.
