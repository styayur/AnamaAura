# Architecture

AnamaAura separates query meaning, operating-system access, candidate planning and
ranking. The same SearchService composes these parts for CLI, Desktop and MCP.

## Data flow

```text
Input → query-dsl → SearchQuery → SearchService / Search Core
                                    ├─ file provider → planner → accelerators
                                    │                    ↓          ↓
                                    │              authoritative candidate verification
                                    └─ app / process / service / window snapshots
                                                       ↓
                                      ranking → stable tie-breaking → results
```

A candidate index is a conservative filter, not the definition of a match.
Unindexable conjuncts remain in verification. The same query, snapshot, settings
and usage state produce the same ordered results; live state and relative time
are explicit inputs. Result and candidate budgets bound work, so a capped result
is not a claim that every matching record was returned.

## Responsibilities

| Module | Owns |
|---|---|
| `search-core` | Entity, query, result, matcher and provider/ranker interfaces |
| `query-dsl` | Explicit DSL and rule-based English/Chinese compilation |
| `ranking` | Named score components and local usage weighting |
| `windows-files` | Store, planner, accelerators, scan/MFT/USN, persistence |
| Other `windows-*` providers | Domain-specific Windows snapshots |
| `search-daemon` | Composition, settings and user actions; not a required background daemon |
| `index-protocol`, `index-client`, `index-service` | Optional privileged process boundary |
| CLI, MCP and Desktop | Presentation and transport |

See [Query Engine](QUERY_ENGINE.md), [Indexing](INDEXING.md) and
[Providers](PROVIDERS.md) for the implemented interfaces and constraints.

## Reliability boundaries

Per-volume identity and journal cursors prevent one volume's failure from
invalidating another. Store and accelerators mutate together under a write lock;
journal I/O and parsing occur outside that critical section. Persisted state is
versioned, and unsupported caches are rebuilt. Health/degraded states are visible
to callers rather than being represented as proof of freshness.

The optional index service answers typed requests over a local named pipe.
Search is read-only; activation and confirmed process termination remain in the
user process. [Security](SECURITY.md) documents what that boundary does and does
not protect.

## Machine context layers

| Layer | Implementation |
|---|---|
| 1 Native providers | Existing Windows providers plus GetExtendedTcpTable for IPv4 and IPv6 listeners |
| 2 Machine entities | LocalEntity and typed graph entities with evidence, attributes and observation times |
| 3 Storage | Versioned file metadata, bounded in-memory text catalog and four process-local graph observations |
| 4 Retrieval | Existing planner and ranker, term overlap and exact text deduplication |
| 5 Orchestration | search-daemon context, typed incoming and outgoing edges, scoped changes and item budgets |
| 6 Gateway | Read-only local stdio tools with schema validation and legacy negotiation |

Workspace recognition uses authorized roots and manifests. Git markers, observed writes and
TCP ownership are separate facts. Toolchain and language links are inferences.
Executable containment is a weak association, and missing evidence stays unknown.
By default only drive metadata persists across sessions. Text and session graph observations expire on restart. The opt-in journal below retains project metadata separately.

## Cognition · opt-in project journal

The host owns %LOCALAPPDATA%\LocalContextEngine\Cognition\projects.sqlite3.
Only a local projectHistory setting and explicit contentRoots enable it. Keep
that profile private. A tool cannot choose a database path, add a grant or
change settings. With history disabled the session graph stays in memory.
The existing four-observation cursor continues to work independently.

A project history request records the current metadata snapshot. Nodes and
typed relations carry path, time and evidence. Process images must also appear
as artifacts in the authorized snapshot. TCP ownership comes from the listener
table. SCM PID joins and build executable names are inferences. Neither proves
a build was requested, succeeded or belonged to a project. No document text,
process command lines or service credentials are written to this journal.

SQLite serializes node updates and events in one transaction with full sync.
A competing observation invalidates a stale writer. Nodes have a 16 MiB JSON
budget. The database is capped at 16,384 pages of 4 KiB plus temporary recovery
files. The newest 4,096 changes are retained. Dates describe observations,
not the exact moment of a file operation. A move can appear as a new path and
an old path no longer observed. An incomplete observation never proves removal.
A cursor outside retention requires a new baseline. Schema 1 rejects unknown
databases. Host startup, settings changes and live MCP revocations reconcile
the retained grant. If the database is unavailable, cleanup can be delayed
until it is accessible. Logical deletion cannot erase separate backups.

~~~powershell
cargo test --locked -p search-daemon journal::
python -X utf8 scripts/journal-smoke.py target/release/anamaaura-mcp.exe
~~~

### Source parsing

Each host caches Tree-sitter syntax trees for verified Rust, Python, JavaScript,
TypeScript, TSX, C and C++ files. Exact body comparison permits reuse. A change
produces a UTF-8 edit range from the shared prefix and suffix. Only that file
is reparsed, with the edited old tree. Identifiers are bounded to 150,000 and
source input to 6 MiB per ordinary syntax snapshot. At most 4,096 results are
collected before pagination. Syntax damage and unsupported files are labeled.
Supplemental declaration-only probes have a separate 6 MiB input ceiling within
the original 16 MiB total read budget and never populate the text index.

### Windows change tracking

The volume provider uses the NTFS journal and its own per-volume cursors.
Session metadata uses one recursive Windows change notification per granted
root. Each pending signal coalesces any number of changes. No file-name queue
is replayed, so a burst always causes complete enumeration of that root.
An expired snapshot (two seconds), changed root file ID, failed watch or
uncertain state also requires resynchronization. Directory handles are closed
when grants shrink. A serialized host observes a consistent extracted view,
not a filesystem transaction. Concurrent changes mark it unstable and prevent
the journal from inferring removals. Text and syntax requests still walk
their current grants and check each file handle anew. Use coverage fields
`reused_roots`, `rescanned_roots`, `watch_unavailable`, `unstable` and
`snapshot_age_ms` to decide whether to retry.
