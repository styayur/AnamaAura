//! Session-only index. Source authorization is provided by the host, never by a tool.
mod watch;
use crate::tokenize;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::File,
    io::Read,
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    sync::Arc,
};
pub use watch::Observations;
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFinalPathNameByHandleW, GetLongPathNameW,
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

const FILE_LIMIT: u64 = 512 * 1024;
const BYTE_LIMIT: u64 = 16 * 1024 * 1024;
const VISITS: usize = 8192;
const DOC_LIMIT: usize = 4096;
const TOKEN_LIMIT: usize = 500_000;

#[derive(Debug, Default, Serialize)]
pub struct Coverage {
    pub visited: usize,
    pub reused_roots: usize,
    pub rescanned_roots: usize,
    pub snapshot_age_ms: u64,
    pub watch_unavailable: usize,
    pub unstable: bool,
    pub excluded: usize,
    pub unreadable: usize,
    pub bytes: u64,
    pub tokens: usize,
    pub deadline: bool,
    pub truncated: bool,
    pub filtered: usize,
    pub deduplicated: usize,
    pub updated: usize,
    pub removed: usize,
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
    pub git: bool,
    pub modified_ms: u64,
    pub bytes: u64,
}
#[derive(Debug, Default)]
pub struct Snapshot {
    pub roots: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub report: Coverage,
}
#[derive(Debug)]
struct Text {
    body: Arc<str>,
    terms: BTreeSet<String>,
    count: usize,
}
#[derive(Default, Debug)]
pub struct Catalog {
    docs: BTreeMap<PathBuf, Arc<Text>>,
}
#[derive(Debug, Serialize)]
pub struct Match<'a> {
    pub path: &'a Path,
    pub line: usize,
    pub snippet: String,
    pub verified: bool,
    pub score: usize,
}

fn private(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.')
        || n.ends_with([' ', '.'])
        || n.chars().any(char::is_control)
        || [
            "password",
            "passwd",
            "secret",
            "credential",
            "token",
            "session",
            "cookie",
            "private",
            "id_rsa",
            "id_ed25519",
            "login data",
            "history",
            "keychain",
            "wallet",
            "apikey",
            "api_key",
            "oauth",
            "bearer",
        ]
        .iter()
        .any(|s| n.contains(s))
        || matches!(
            n.as_str(),
            "node_modules"
                | "vendor"
                | "appdata"
                | "user data"
                | "profiles"
                | "keyrings"
                | "ssh"
                | "keys"
                | "chrome"
                | "firefox"
                | "edge"
                | "brave"
                | "local storage"
                | "indexeddb"
                | "proc"
                | "windows"
                | "programdata"
                | "users"
        )
}
fn safe_root(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    let Component::Prefix(pre) = parts.next()? else {
        return None;
    };
    let Prefix::Disk(letter) = pre.kind() else {
        return None;
    };
    if parts.next() != Some(Component::RootDir) || path.parent().is_none() {
        return None;
    }
    let drive = [letter as u16, 58, 92, 0];
    // SAFETY: a NUL-terminated drive root.
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
        return None;
    }
    let mut cursor = PathBuf::from(format!("{}:\\", letter as char));
    for part in parts {
        let Component::Normal(name) = part else {
            return None;
        };
        let name = name.to_str()?;
        if name.contains(':')
            || (private(name) && !["users", "appdata"].contains(&name.to_lowercase().as_str()))
        {
            return None;
        }
        cursor.push(name);
        let meta = cursor.symlink_metadata().ok()?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return None;
        }
    }
    if cursor.components().count() < 3 || private(cursor.file_name()?.to_str()?) {
        return None;
    }
    let canonical = cursor.canonicalize().ok()?;
    let raw = canonical.to_str()?.strip_prefix(r"\\?\")?;
    // Windows may supply an 8.3 alias for TEMP. Resolve only that spelling,
    // retaining the original path's reparse checks and rejecting redirected paths.
    if !raw.eq_ignore_ascii_case(cursor.to_str()?) {
        let wide: Vec<_> = cursor.as_os_str().encode_wide().chain([0]).collect();
        let mut out = vec![0u16; 32768];
        // SAFETY: wide is terminated and out provides the full indicated capacity.
        let len =
            unsafe { GetLongPathNameW(wide.as_ptr(), out.as_mut_ptr(), out.len() as u32) } as usize;
        if len == 0
            || len >= out.len()
            || !raw.eq_ignore_ascii_case(&String::from_utf16(&out[..len]).ok()?)
        {
            return None;
        }
        for part in Path::new(raw).components() {
            if let Component::Normal(name) = part {
                let name = name.to_str()?;
                if private(name) && !["users", "appdata"].contains(&name.to_lowercase().as_str()) {
                    return None;
                }
            }
        }
        if private(canonical.file_name()?.to_str()?) {
            return None;
        }
    }
    Some(canonical)
}

// Verify the opened handle, including the final path and hardlink count, before reading.
// Re-opening after this check would let a rename redirect a verified read.
/// Keep a canonical local Windows path pinned against replacement. Callers
/// must check their own grant before opening any handle.
pub fn verified(path: &Path, directory: bool) -> Option<File> {
    let mut options = File::options();
    options
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    let file = options.open(path).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut name = vec![0u16; path.as_os_str().len().min(32767) + 2];
    let h = file.as_raw_handle();
    // SAFETY: file owns a live handle; both outputs point to writable storage.
    let len = unsafe {
        if GetFileInformationByHandle(h, &mut info) == 0
            || (!directory && info.nNumberOfLinks != 1)
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            return None;
        }
        GetFinalPathNameByHandleW(h, name.as_mut_ptr(), name.len() as u32, 0) as usize
    };
    if len == 0 || len >= name.len() || Path::new(&String::from_utf16(&name[..len]).ok()?) != path {
        return None;
    }
    Some(file)
}
fn read(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = verified(path, false)?;
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}
fn decode(bytes: &[u8]) -> Option<String> {
    let text = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        if bytes.len() % 2 != 0 {
            return None;
        }
        let units = bytes[2..]
            .chunks_exact(2)
            .map(|c| {
                if bytes[0] == 255 {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect::<Vec<_>>();
        String::from_utf16(&units).ok()?
    } else {
        std::str::from_utf8(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes))
            .ok()?
            .to_owned()
    };
    (!text.contains('\0')).then_some(text)
}
pub(crate) fn sensitive(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    [
        "private key-----",
        "authorization:",
        "password",
        "passwd",
        "api_key",
        "api-key",
        "apikey",
        "secret",
        "access_token",
        "refresh_token",
        "ghp_",
        "github_pat_",
        "sk-proj-",
        "bearer ",
        "cookie:",
        "set-cookie",
        "aws_access_key_id",
    ]
    .iter()
    .any(|s| lower.contains(s))
}
fn rules(dir: &Path) -> Option<Gitignore> {
    let p = dir.join(".gitignore");
    let mut builder = GitignoreBuilder::new(dir);
    match p.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(m) if m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => {
            for line in decode(&read(&p, 32 * 1024)?)?.lines() {
                builder.add_line(None, line).ok()?;
            }
        }
        _ => return None,
    }
    builder.build().ok()
}
fn eligible(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "md" | "txt"
            | "log"
            | "rs"
            | "ts"
            | "tsx"
            | "mjs"
            | "js"
            | "jsx"
            | "py"
            | "java"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "hpp"
            | "cs"
            | "go"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
            | "sh"
            | "ps1"
            | "sql"
            | "html"
            | "css"
            | "vue"
            | "kt"
            | "swift"
            | "xml"
            | "ini"
            | "rb"
            | "zig"
            | "lua"
            | "gradle"
    )
}
fn matches_extension(path: &Path, extension: Option<&str>) -> bool {
    extension.is_none_or(|e| {
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(e.trim_start_matches('.')))
    })
}

// Reserve the byte budget before issuing reads. Finish a bounded batch in
// parallel, then admit documents in walk order regardless of completion order.
fn load_batch(entries: &[&Entry]) -> Vec<Option<Vec<u8>>> {
    let mut loaded = vec![None; entries.len()];
    let width = if entries.len() < 16 { 1 } else { 8 };
    let chunk = entries.len().div_ceil(width);
    std::thread::scope(|scope| {
        for (n, group) in loaded.chunks_mut(chunk).enumerate() {
            let fill = move || {
                for (slot, e) in group.iter_mut().zip(&entries[n * chunk..]) {
                    *slot = read(&e.path, e.bytes);
                }
            };
            if width == 1 {
                let mut fill = fill;
                fill();
            } else {
                // A failed spawn leaves its group unreadable.
                let _ = std::thread::Builder::new().spawn_scoped(scope, fill);
            }
        }
    });
    loaded
}

impl Catalog {
    pub fn refresh(&mut self, roots: &[PathBuf], stop: &dyn Fn() -> bool) -> Snapshot {
        self.refresh_filtered(roots, None, stop)
    }
    pub fn refresh_filtered(
        &mut self,
        roots: &[PathBuf],
        extension: Option<&str>,
        stop: &dyn Fn() -> bool,
    ) -> Snapshot {
        self.refresh_source(roots, extension, stop, None)
    }

    pub fn refresh_source(
        &mut self,
        roots: &[PathBuf],
        extension: Option<&str>,
        stop: &dyn Fn() -> bool,
        mut locations: Option<&mut crate::symbols::Locations>,
    ) -> Snapshot {
        let mut snap = Self::scan(roots, stop, locations.is_some());
        let mut keep = HashSet::new();
        let mut shared = HashMap::<Arc<str>, Arc<Text>>::new();
        let report = &mut snap.report;
        let mut candidates = snap.entries.iter().filter(|e| !e.directory && !e.git);
        loop {
            let mut batch = Vec::new();
            let mut reserved = report.bytes;
            for e in candidates.by_ref() {
                if stop() || keep.len() >= DOC_LIMIT || report.tokens >= TOKEN_LIMIT {
                    report.truncated = true;
                    break;
                }
                if !eligible(&e.path) || e.bytes > FILE_LIMIT {
                    report.excluded += 1;
                } else if !matches_extension(&e.path, extension) {
                    report.filtered += 1;
                } else if reserved + e.bytes > BYTE_LIMIT {
                    report.truncated = true;
                } else {
                    batch.push(e);
                    reserved += e.bytes;
                    if batch.len() == 64 || reserved - report.bytes >= 1024 * 1024 {
                        break;
                    }
                }
            }
            if batch.is_empty() || stop() {
                break;
            }
            let loaded = load_batch(&batch);
            for (e, bytes) in batch.into_iter().zip(loaded) {
                let Some(bytes) = bytes else {
                    report.unreadable += 1;
                    continue;
                };
                report.bytes += bytes.len() as u64;
                if stop() || keep.len() >= DOC_LIMIT || report.tokens >= TOKEN_LIMIT {
                    report.truncated = true;
                    continue;
                }
                let Some(body) = decode(&bytes) else {
                    report.excluded += 1;
                    continue;
                };
                // Supplemental declaration lookup is host-authorized. Do not
                // admit these documents into the text or syntax tree caches.
                if locations.is_some()
                    && (private(e.path.file_name().and_then(|v| v.to_str()).unwrap_or(""))
                        || sensitive(&body))
                {
                    if let Some(index) = locations.as_deref_mut() {
                        index.extract(&e.path, body, stop);
                    }
                    report.excluded += 1;
                    continue;
                }
                // Never reuse by path, timestamp or hash alone. Every path
                // must still pass the handle check and exact decoded text comparison.
                let previous = self.docs.get(&e.path).filter(|d| *d.body == body);
                let doc = if let Some(doc) = shared.get(body.as_str()) {
                    report.deduplicated += 1;
                    doc.clone()
                } else if let Some(doc) = previous {
                    doc.clone()
                } else {
                    if sensitive(&body) {
                        report.excluded += 1;
                        continue;
                    }
                    let Some(tokens) =
                        crate::token::tokenize_with_limit(&body, TOKEN_LIMIT - report.tokens)
                    else {
                        report.truncated = true;
                        continue;
                    };
                    Arc::new(Text {
                        body: body.into(),
                        count: tokens.len(),
                        terms: tokens.into_iter().collect(),
                    })
                };
                if report.tokens + doc.count > TOKEN_LIMIT {
                    report.truncated = true;
                    continue;
                }
                report.tokens += doc.count;
                report.updated += usize::from(previous.is_none());
                shared.insert(doc.body.clone(), doc.clone());
                self.docs.insert(e.path.clone(), doc);
                keep.insert(e.path.clone());
            }
        }
        report.truncated |= stop();
        report.removed = self.docs.len().saturating_sub(keep.len());
        self.docs.retain(|k, _| keep.contains(k));
        snap
    }
    pub fn metadata(roots: &[PathBuf], stop: &dyn Fn() -> bool) -> Snapshot {
        Self::scan(roots, stop, false)
    }
    fn scan(roots: &[PathBuf], stop: &dyn Fn() -> bool, locations: bool) -> Snapshot {
        let mut snap = Snapshot::default();
        for root in roots.iter().take(16) {
            if stop() {
                snap.report.truncated = true;
                break;
            }
            let Some(root) = safe_root(root) else {
                snap.report.unreadable += 1;
                continue;
            };
            if snap
                .roots
                .iter()
                .any(|other| root.starts_with(other) || other.starts_with(&root))
            {
                snap.report.excluded += 1;
                continue;
            }
            snap.roots.push(root.clone());
            snap.report.rescanned_roots += 1;
            Self::walk(&root, &mut Vec::new(), &mut snap, stop, locations);
        }
        snap.report.truncated |= roots.len() > 16;
        snap
    }
    fn walk(
        dir: &Path,
        stack: &mut Vec<Gitignore>,
        snap: &mut Snapshot,
        stop: &dyn Fn() -> bool,
        locations: bool,
    ) {
        if stack.len() >= 24 || stop() {
            snap.report.truncated = true;
            return;
        }
        // Keep this directory pinned against replacement during enumeration.
        let Some(_guard) = verified(dir, true) else {
            snap.report.unreadable += 1;
            return;
        };
        let Some(ignore) = rules(dir) else {
            snap.report.unreadable += 1;
            return;
        };
        let Ok(iter) = dir.read_dir() else {
            snap.report.unreadable += 1;
            return;
        };
        stack.push(ignore);
        let mut paths = Vec::new();
        for item in iter {
            if snap.report.visited >= VISITS || stop() {
                snap.report.truncated = true;
                break;
            }
            snap.report.visited += 1;
            match item {
                Ok(e) => paths.push((e.path(), e)),
                Err(_) => snap.report.unreadable += 1,
            }
        }
        paths.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, entry) in paths {
            if stop() {
                snap.report.truncated = true;
                break;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let git = name == ".git";
            // A token-related identifier is common in parsers. All other
            // protected names and every directory exclusion still apply.
            let location_only = locations
                && crate::symbols::supported(&path)
                && !private(&name.to_lowercase().replace("token", "symbol"))
                && entry.file_type().is_ok_and(|t| t.is_file());
            if !git && private(name) && !location_only {
                snap.report.excluded += 1;
                continue;
            }
            let Ok(m) = entry.metadata() else {
                snap.report.unreadable += 1;
                continue;
            };
            if (!git && private(name) && !m.is_file())
                || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
                || stack
                    .iter()
                    .rev()
                    .map(|g| g.matched(&path, m.is_dir()))
                    .find(|m| !m.is_none())
                    .is_some_and(|m| m.is_ignore())
            {
                snap.report.excluded += 1;
                continue;
            }
            let modified_ms = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            snap.entries.push(Entry {
                path: path.clone(),
                directory: m.is_dir(),
                git,
                modified_ms,
                bytes: m.len(),
            });
            if git {
                continue;
            }
            if m.is_dir() {
                Self::walk(&path, stack, snap, stop, locations);
            }
        }
        stack.pop();
    }
    pub(crate) fn sources(&self) -> impl Iterator<Item = (&Path, &Arc<str>)> {
        self.docs.iter().map(|(p, d)| (p.as_path(), &d.body))
    }
    pub fn documents(&self) -> usize {
        self.docs.len()
    }
    pub fn search(
        &self,
        query: &str,
        extension: Option<&str>,
        stop: &dyn Fn() -> bool,
    ) -> Vec<Match<'_>> {
        self.find(query, extension, stop, false)
    }

    /// Case-sensitive substring within one line of an authorized document.
    pub fn search_literal(
        &self,
        query: &str,
        extension: Option<&str>,
        stop: &dyn Fn() -> bool,
    ) -> Vec<Match<'_>> {
        if query.trim().is_empty() || query.contains(['\r', '\n']) {
            return Vec::new();
        }
        self.find(query, extension, stop, true)
    }

    fn find(
        &self,
        query: &str,
        extension: Option<&str>,
        stop: &dyn Fn() -> bool,
        literal: bool,
    ) -> Vec<Match<'_>> {
        let terms: BTreeSet<_> = tokenize(query).into_iter().collect();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for (path, doc) in &self.docs {
            if stop() {
                break;
            }
            if !matches_extension(path, extension) {
                continue;
            }
            let score = if literal {
                usize::from(doc.body.contains(query))
            } else {
                terms
                    .iter()
                    .filter(|term| doc.terms.contains(*term))
                    .count()
            };
            if score == 0 || !seen.insert(&doc.body) {
                continue;
            }
            for (n, line) in doc.body.lines().enumerate() {
                let position = if literal {
                    line.find(query).map(|i| line[..i].chars().count())
                } else {
                    tokenize(line)
                        .into_iter()
                        .find(|t| terms.contains(t))
                        .map(|word| {
                            let lower = line.to_lowercase();
                            lower.find(&word).map_or(0, |i| lower[..i].chars().count())
                        })
                };
                if let Some(pos) = position {
                    out.push(Match {
                        path,
                        line: n + 1,
                        snippet: line
                            .chars()
                            .skip(pos.saturating_sub(60))
                            .take(220)
                            .collect(),
                        verified: true,
                        score,
                    });
                    break;
                }
            }
        }
        out.sort_by_key(|m| std::cmp::Reverse(m.score));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn literal_queries_require_the_entire_string_on_one_line() {
        let mut catalog = Catalog::default();
        let body = format!("file provider\n{}FileProvider::new()", "索".repeat(100));
        let tokens = tokenize(&body);
        let text = Text {
            body: body.into(),
            count: tokens.len(),
            terms: tokens.into_iter().collect(),
        };
        catalog
            .docs
            .insert(PathBuf::from("example.rs"), Arc::new(text));
        let stop = || false;
        assert_eq!(catalog.search("FileProvider", None, &stop)[0].line, 1);
        let hits = catalog.search_literal("FileProvider::new", Some("rs"), &stop);
        assert_eq!(hits[0].line, 2);
        assert!(hits[0].snippet.contains("FileProvider::new"));
        for q in ["fileProvider", "ProviderX", "provider\n索", ""] {
            assert!(catalog.search_literal(q, None, &stop).is_empty());
        }
        assert!(catalog.search_literal("::", Some("py"), &stop).is_empty());
        assert!(catalog.search_literal("::", None, &|| true).is_empty());
        assert_eq!(catalog.search_literal("::", None, &stop).len(), 1);
    }
    #[test]
    fn scoped_updates_are_verified_and_revocable() {
        let base = std::env::temp_dir().join(format!("aura-catalog-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let root = base.join("src");
        fs::create_dir(&root).unwrap();
        let external = base.join("outside.txt");
        fs::write(&external, "outside").unwrap();
        fs::hard_link(&external, root.join("copy.txt")).unwrap();
        fs::write(root.join(".gitignore"), "omit*\n").unwrap();
        fs::write(root.join("omitted.txt"), "outside").unwrap();
        fs::write(root.join("password.txt"), "outside").unwrap();
        fs::write(root.join("notes.txt"), "password=outside").unwrap();
        fs::write(root.join("long.txt"), vec![b'a'; FILE_LIMIT as usize + 1]).unwrap();
        let text = root.join("mod.rs");
        fs::write(&text, "one\nfn describeIndex() {}").unwrap();
        fs::write(
            root.join("wide.md"),
            "\u{feff}搜索"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let mut idx = Catalog::default();
        let stop = || false;
        assert!(idx.refresh(&[], &stop).roots.is_empty());
        let roots = [root.clone()];
        let first = idx.refresh(&roots, &stop);
        assert_eq!(first.report.updated, 2, "{:?}", first.report);
        assert_eq!(idx.search("搜索", None, &stop).len(), 1);
        assert_eq!(idx.search("index", Some("rs"), &stop)[0].line, 2);
        assert!(idx.search("index", Some("py"), &stop).is_empty());
        assert!(idx.search("outside", None, &stop).is_empty());
        assert!(idx.search_literal("outside", None, &stop).is_empty());
        assert_eq!(idx.refresh(&roots, &stop).report.updated, 0);
        let alias = base.join("now-linked.rs");
        fs::hard_link(&text, &alias).unwrap();
        assert!(idx.refresh(&roots, &stop).report.unreadable > 0);
        assert!(idx.search_literal("describeIndex", None, &stop).is_empty());
        fs::remove_file(&alias).unwrap();
        assert_eq!(idx.refresh(&roots, &stop).report.updated, 1);
        fs::write(&text, "one\nfn describeOther() {}").unwrap();
        assert_eq!(idx.refresh(&roots, &stop).report.updated, 1);
        assert!(idx.search("index", None, &stop).is_empty());
        let duplicate = root.join("second.rs");
        fs::copy(&text, &duplicate).unwrap();
        let subset = idx.refresh_filtered(&roots, Some(".RS"), &stop);
        assert_eq!(subset.report.deduplicated, 1);
        assert_eq!(subset.report.filtered, 3);
        assert_eq!(idx.documents(), 2);
        assert_eq!(idx.search_literal("describeOther", None, &stop).len(), 1);
        fs::remove_file(duplicate).unwrap();
        assert_eq!(idx.refresh(&roots, &stop).report.removed, 1);
        fs::remove_file(text).unwrap();
        assert_eq!(idx.refresh(&roots, &stop).report.removed, 1);
        assert_eq!(idx.refresh(&[], &stop).report.removed, 1);
        assert_eq!(idx.documents(), 0);
        assert!(safe_root(&root.join("..")).is_none());
        assert!(safe_root(Path::new(r"\\invalid\share")).is_none());
        fs::remove_dir_all(base).unwrap();
    }
}
