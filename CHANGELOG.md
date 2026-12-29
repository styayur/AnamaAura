# Changelog

## [v0.4.0 Cognition](https://github.com/styayur/AnamaAura/releases/tag/v0.4.0)

- Find declarations and reference candidates with local Tree-sitter parsers. Inspect syntax errors, text fallback and query coverage.
- Enable bounded SQLite project history per host. Resume with an opaque cursor. Disabling access or changing scope invalidates earlier observations.
- Reuse project metadata between Windows directory changes. Read text and source files under current authorization.
- Query the same context schemas from the CLI and stdio MCP. Use location-only responses to omit excerpts.
- The [desktop preview](https://github.com/styayur/AnamaAura/releases/tag/desktop-v0.4.0-preview.1) includes source and change views, evidence and scope controls. WebView2 can initiate external traffic.

## [v0.3.0 Anamorphosis](https://github.com/styayur/AnamaAura/releases/tag/v0.3.0)

- Published Windows x64 portable tools. The [desktop preview](https://github.com/styayur/AnamaAura/releases/tag/desktop-v0.3.0-preview.1) uses WebView2 and may generate external network traffic.
- Bounded cold text reads, shared repeated bodies and added literal matching. Check coverage for truncation or a deadline.
- Revoking a grant invalidates cached observations. Restart the client to load new grants.
- Corrected NTFS root identification and isolated journal updates across volumes.
- Renamed the project to AnamaAura with new CLI and MCP commands and legacy executable aliases.
- Added experimental project, Git, build, TCP and text evidence, typed relations and observation deltas.
- Added structured read-only MCP tools, content budgets, cancellation and desktop project inspection.
- Empty drive lists now disable collection. Text retrieval requires separate, explicit folder authorization.
- Retired the unpublished [v1.0.0 proposal](docs/releases/v1.0.0.md). See [upgrade instructions](docs/RELEASE_PREPARATION.md).

## v0.2.0 — 2026-10-13

Published Windows release with extension/prefix/trigram accelerators,
cost-aware candidate planning, `prefix:` queries, per-volume MFT/USN state,
optional privileged indexing service and differential/index consistency tests.
Long-prefix and combined-filter correctness is verified against linear search.
Peak construction memory is lower in the paired probe; broad queries can still
scan. Existing schema-3 caches and explicit service permissions remain the
documented boundaries. See [benchmarks](docs/BENCHMARKS.md) and
[indexing](docs/INDEXING.md) for limitations.

## v0.1.0 — 2026-10-01

Initial Windows preview: local query DSL, bilingual rule-based compilation,
deterministic ranking, file/application/process/service/window providers,
CLI, stdio MCP and desktop shell. Optional usage history and explicit process
termination confirmation were included.

Detailed historical notes are retained in the
[original changelog](docs/archive/development-notes/changelog-before-v1.md).
