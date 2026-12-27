//! Explicit offline transition. Never launch the old client with a missing,
//! invalid or empty drive selection. Its fallback includes every fixed drive.
use search_daemon::Settings;
use std::{fs, io::Write, path::Path};

const IO: &str = "Close all clients and check the settings directory and backup.";
const CONFLICT: &str = "Settings changed. Review settings.json and settings.pre-v02.json manually.";

fn temporary(original: &[u8]) -> Result<Vec<u8>, &'static str> {
    let settings: Settings = serde_json::from_slice(original).map_err(|_| "Invalid settings.")?;
    if settings.indexed_drives.is_empty()
        || !settings
            .indexed_drives
            .iter()
            .all(char::is_ascii_alphabetic)
    {
        return Err("v0.2 requires an explicit, nonempty list of drive letters.");
    }
    let mut value: serde_json::Value =
        serde_json::from_slice(original).map_err(|_| "Invalid profile.")?;
    value["language"] = "system".into();
    serde_json::to_vec_pretty(&value).map_err(|_| IO)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), &'static str> {
    let mut file = fs::File::create_new(path).map_err(|_| IO)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| IO)?;
    if fs::read(path).map_err(|_| IO)? != bytes {
        return Err(IO);
    }
    Ok(())
}

pub(super) fn change(path: &Path, restore: bool) -> Result<(), &'static str> {
    let backup = path.with_file_name("settings.pre-v02.json");
    let stage = path.with_file_name("settings.v02.tmp");
    let current = fs::read(path).map_err(|_| IO)?;
    let replacement = if restore {
        let original = fs::read(&backup).map_err(|_| IO)?;
        if current != temporary(&original)? && current != original {
            return Err(CONFLICT);
        }
        original
    } else {
        let prepared = temporary(&current)?;
        write_new(&backup, &current)?;
        prepared
    };
    if current != replacement {
        write_new(&stage, &replacement)?;
        if fs::read(path).map_err(|_| IO)? != current {
            return Err(CONFLICT);
        }
        fs::rename(&stage, path).map_err(|_| IO)?;
        if fs::read(path).map_err(|_| IO)? != replacement {
            return Err(IO);
        }
    }
    if restore {
        fs::remove_file(backup).map_err(|_| IO)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_expand_legacy_scope() {
        for s in [
            "{}",
            r#"{"indexedDrives":[]}"#,
            r#"{"indexedDrives":["!"]}"#,
            r#"{"indexedDrives":["Z"],"language":"wrong"}"#,
        ] {
            assert!(temporary(s.as_bytes()).is_err());
        }
    }
    #[test]
    fn reversible_without_overwriting_later_edits() {
        let dir = std::env::temp_dir().join(format!("rollback-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let p = dir.join("settings.json");
        let orig = r#"{"language":"zh-cn", "indexedDrives":["Z"],"contentRoots":["D:\\工程"],"extra":123}"#;
        fs::write(&p, orig).unwrap();
        change(&p, false).unwrap();
        assert!(change(&p, false).is_err());
        let prepared = fs::read(&p).unwrap();
        let mut expected: serde_json::Value = serde_json::from_str(orig).unwrap();
        expected["language"] = "system".into();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&prepared).unwrap(),
            expected
        );
        fs::write(&p, b"{}").unwrap();
        assert!(change(&p, true).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"{}");
        fs::write(&p, prepared).unwrap();
        change(&p, true).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), orig);
        fs::remove_dir_all(dir).unwrap();
    }
}
