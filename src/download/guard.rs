//! Keeps on-demand runtime tool binaries in `<app_data>/bin/` protected against
//! accidental deletion while YIP is running on Windows.
//!
//! Uses a read-only handle with `FILE_SHARE_READ` (no `FILE_SHARE_WRITE` or
//! `FILE_SHARE_DELETE`), which allows execution by `CreateProcessW` while making
//! Windows Explorer / shell deletes fail cleanly while YIP is open. The updater
//! temporarily unlocks the target path right before replacing it and re-locks
//! immediately afterward.

use std::path::Path;

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::fs::{File, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    const FILE_SHARE_READ: u32 = 1;

    fn locks() -> &'static Mutex<HashMap<String, File>> {
        static LOCKS: OnceLock<Mutex<HashMap<String, File>>> = OnceLock::new();
        LOCKS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn key(path: &Path) -> String {
        path.as_os_str().to_string_lossy().to_ascii_lowercase()
    }

    pub fn lock(path: &Path) {
        if !path.is_file() {
            return;
        }
        let k = key(path);
        let mut guard = locks().lock().unwrap_or_else(|e| e.into_inner());
        if guard.contains_key(&k) {
            return;
        }
        if let Ok(file) = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
        {
            guard.insert(k, file);
        }
    }

    pub fn unlock(path: &Path) {
        let k = key(path);
        let mut guard = locks().lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&k);
    }

    pub fn lock_all_in(dir: &Path, names: &[&str]) {
        for name in names {
            let p: PathBuf = dir.join(name);
            lock(&p);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn lock(_path: &Path) {}
    pub fn unlock(_path: &Path) {}
    pub fn lock_all_in(_dir: &Path, _names: &[&str]) {}
}

pub fn lock_tool_file(path: &Path) {
    imp::lock(path);
}

pub fn unlock_tool_file(path: &Path) {
    imp::unlock(path);
}

pub fn lock_all_in(dir: &Path, names: &[&str]) {
    imp::lock_all_in(dir, names);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn locked_file_blocks_delete_and_allows_unlock() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("yip_guard_{nanos}.tmp"));
        std::fs::write(&path, b"tool").unwrap();

        lock_tool_file(&path);
        assert!(std::fs::remove_file(&path).is_err());

        unlock_tool_file(&path);
        assert!(std::fs::remove_file(&path).is_ok());
    }
}
