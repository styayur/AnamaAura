//! Windows signals are invalidations, never a complete event stream. One
//! pending signal per root coalesces bursts without an unbounded name queue.
//! A signal, lost handle, identity change or age bound forces re-enumeration.
use super::{safe_root, verified, Catalog, Entry, Snapshot, VISITS};
use std::{
    collections::BTreeMap,
    fs::File,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_TIMEOUT},
    Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, GetFileInformationByHandle,
        BY_HANDLE_FILE_INFORMATION, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION,
        FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
        FILE_NOTIFY_CHANGE_SECURITY, FILE_NOTIFY_CHANGE_SIZE,
    },
    System::Threading::WaitForSingleObject,
};

const AGE: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct Watch(usize);
impl Watch {
    fn new(dir: &Path) -> Option<Self> {
        let path: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SECURITY
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_CREATION;
        // SAFETY: the canonical path is NUL terminated and valid for the call.
        let h = unsafe { FindFirstChangeNotificationW(path.as_ptr(), 1, flags) };
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then(|| Self(h as usize))
    }
    fn quiet(&self) -> bool {
        // SAFETY: the watch owns this live handle for the entire poll.
        unsafe { WaitForSingleObject(self.0 as _, 0) == WAIT_TIMEOUT }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: only this owner can close this change notification handle.
        unsafe {
            FindCloseChangeNotification(self.0 as _);
        }
    }
}

type Identity = (u32, u32, u32);
fn identity(file: &File) -> Option<Identity> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: file is open and info points to initialized writable storage.
    (unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0).then_some((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

#[derive(Debug)]
struct Root {
    watch: Watch,
    identity: Identity,
    at: Instant,
    visited: usize,
    excluded: usize,
    entries: Vec<Entry>,
}

/// One bounded, host-owned metadata snapshot. Never caches text-read authority.
#[derive(Default, Debug)]
pub struct Observations {
    roots: BTreeMap<PathBuf, Root>,
}
impl Observations {
    /// Validate every grant on every request, including the root's file ID.
    /// A revoked root loses its watch and all its entries on this call.
    pub fn snapshot(&mut self, roots: &[PathBuf], stop: &dyn Fn() -> bool) -> Snapshot {
        let mut previous = std::mem::take(&mut self.roots);
        let mut snap = Snapshot::default();
        for input in roots.iter().take(16) {
            if stop() {
                snap.report.truncated = true;
                break;
            }
            let Some(path) = safe_root(input) else {
                snap.report.unreadable += 1;
                continue;
            };
            if snap
                .roots
                .iter()
                .any(|p| p.starts_with(&path) || path.starts_with(p))
            {
                snap.report.excluded += 1;
                continue;
            }
            let Some(guard) = verified(&path, true) else {
                snap.report.unreadable += 1;
                continue;
            };
            let id = identity(&guard);
            snap.roots.push(path.clone());
            if let Some(root) = previous.remove(&path) {
                let age = root.at.elapsed();
                if age < AGE
                    && Some(root.identity) == id
                    && root.watch.quiet()
                    && root.visited + snap.report.visited <= VISITS
                {
                    snap.report.reused_roots += 1;
                    snap.report.snapshot_age_ms =
                        snap.report.snapshot_age_ms.max(age.as_millis() as u64);
                    snap.report.visited += root.visited;
                    snap.report.excluded += root.excluded;
                    snap.entries.extend_from_slice(&root.entries);
                    self.roots.insert(path, root);
                    continue;
                }
            }
            // Subscribe before traversing so writes during enumeration remain visible.
            let watch = Watch::new(&path);
            let at = Instant::now();
            let (begin, visited, excluded, errors) = (
                snap.entries.len(),
                snap.report.visited,
                snap.report.excluded,
                snap.report.unreadable,
            );
            snap.report.rescanned_roots += 1;
            Catalog::walk(&path, &mut Vec::new(), &mut snap, stop, false);
            if let (Some(watch), Some(identity)) = (watch, id) {
                if !watch.quiet() {
                    snap.report.unstable = true
                } else if !snap.report.truncated && errors == snap.report.unreadable {
                    self.roots.insert(
                        path,
                        Root {
                            watch,
                            identity,
                            at,
                            visited: snap.report.visited - visited,
                            excluded: snap.report.excluded - excluded,
                            entries: snap.entries[begin..].to_owned(),
                        },
                    );
                }
            } else {
                snap.report.watch_unavailable += 1
            }
        }
        snap.report.unstable |= self.changed();
        snap.report.truncated |= snap.report.unstable || roots.len() > 16 || stop();
        snap
    }
    pub fn changed(&self) -> bool {
        self.roots.values().any(|r| !r.watch.quiet())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_rescan_only_affected_grants_and_reconcile_bursts() {
        let home = std::env::temp_dir().join(format!("aawatch-{}", std::process::id()));
        std::fs::create_dir(&home).unwrap();
        let roots = [home.join("工程甲"), home.join("工程乙")];
        for root in &roots {
            std::fs::create_dir(root).unwrap();
        }
        let mut cache = Observations::default();
        assert_eq!(cache.snapshot(&roots, &|| false).report.rescanned_roots, 2);
        assert_eq!(cache.snapshot(&roots, &|| false).report.reused_roots, 2);
        let a = roots[0].join("entry.rs");
        let b = roots[1].join("moved.rs");
        std::fs::write(&a, "one").unwrap();
        let snap = cache.snapshot(&roots, &|| false);
        assert_eq!(snap.entries.len(), 1);
        assert_eq!(snap.report.rescanned_roots, 1);
        assert_eq!(snap.report.reused_roots, 1);
        std::fs::rename(&a, &b).unwrap();
        let snap = cache.snapshot(&roots, &|| false);
        assert_eq!(snap.report.rescanned_roots, 2);
        assert_eq!(snap.entries[0].path, b.canonicalize().unwrap());
        for n in 0..128 {
            std::fs::write(roots[1].join(format!("{n}.rs")), "fn f(){}").unwrap();
        }
        let snap = cache.snapshot(&roots, &|| false);
        assert_eq!(snap.entries.len(), 129);
        assert_eq!(snap.report.rescanned_roots, 1);
        for r in cache.roots.values_mut() {
            r.at -= AGE;
        }
        assert_eq!(cache.snapshot(&roots, &|| false).report.rescanned_roots, 2);
        assert!(cache.snapshot(&roots[..1], &|| false).entries.is_empty());
        assert_eq!(cache.roots.len(), 1);
        assert!(cache.snapshot(&roots, &|| true).report.truncated);
        assert!(cache.roots.is_empty());
        std::fs::remove_dir_all(home).unwrap();
    }
}
