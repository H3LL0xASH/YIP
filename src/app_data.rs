//! Cross-platform application data paths and small preference files.
//!
//! Locations:
//! - Windows: `%LOCALAPPDATA%\YIP`
//! - macOS: `~/Library/Application Support/YIP`
//! - Linux: `$XDG_DATA_HOME/yip` (or `~/.local/share/yip`)
//!
//! Contents:
//! - `settings.txt`: ad-blocking mode (`mode=off|standard|aggressive`)
//! - `theme.txt`: appearance mode (`light` | `dark` | `system`)
//! - `download-folder.txt`: last folder chosen for downloads
//! - `downloads.json`: recent download history
//! - `filter-cache/`: cached EasyList / EasyPrivacy / uBlock Origin lists
//! - `bin/`: on-demand `yt-dlp` and optional `ffmpeg` binaries
//! - `webview/`: persistent browser profile (cookies, logins, cache)

use std::path::PathBuf;

/// Root folder for all persistent YIP data.
pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("YIP")
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        home.join("Library").join("Application Support").join("YIP")
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
            PathBuf::from(xdg).join("yip")
        } else {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            home.join(".local").join("share").join("yip")
        }
    }
}

/// Cache folder for downloaded filter lists.
pub fn filter_cache_dir() -> PathBuf {
    app_data_dir().join("filter-cache")
}

/// Dedicated browser profile directory (cookies, logins, YouTube prefs).
///
/// Reuses the legacy `webview2/` directory on Windows when present so existing
/// sign-ins are preserved seamlessly after upgrading from 0.1.x.
pub fn webview_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        app_data_dir().join("webview2")
    }
    #[cfg(not(target_os = "windows"))]
    {
        app_data_dir().join("webview")
    }
}

/// Folder where on-demand tools (`yt-dlp`, `ffmpeg`) live.
pub fn bin_dir() -> PathBuf {
    app_data_dir().join("bin")
}

/// Reads a small UTF-8 preference file from the app data folder.
pub fn read_pref(name: &str) -> Option<String> {
    std::fs::read_to_string(app_data_dir().join(name)).ok()
}

/// Writes a small UTF-8 preference file, creating the folder if necessary.
pub fn write_pref(name: &str, value: &str) {
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Err(err) = std::fs::write(dir.join(name), value) {
        eprintln!("could not save {name}: {err}");
    }
}
