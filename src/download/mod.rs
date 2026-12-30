//! Video & audio downloading backed by on-demand `yt-dlp` and optional `ffmpeg`.
//!
//! All long-running operations run on named background threads and report
//! progress directly through callbacks (zero UI polling loop).

mod diagnose;
mod ffmpeg;
mod guard;
mod metadata;
mod process;
mod quality;
mod ytdlp;

pub use quality::DownloadQuality;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::app_data;

const HISTORY_FILE: &str = "downloads.json";
const PAUSED_FILE: &str = "paused-downloads.json";
const AUTO_FETCH_SIZES_FILE: &str = "auto-fetch-sizes.txt";
const DOWNLOADER_UPDATED_FILE: &str = "downloader-updated.txt";
const ERROR_LOG_FILE: &str = "downloader-errors.log";
const ERROR_LOG_MAX_BYTES: usize = 64 * 1024;
const ERROR_LOG_KEEP_BYTES: usize = 32 * 1024;
const HISTORY_LIMIT: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PausedDownload {
    pub video_id: String,
    pub url: String,
    pub quality_id: String,
    pub folder: PathBuf,
    pub title: String,
    pub thumbnail: String,
    pub percent: Option<f32>,
}

pub fn save_downloader_updated_now() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    app_data::write_pref(DOWNLOADER_UPDATED_FILE, &secs.to_string());
}

pub fn load_downloader_updated_at() -> Option<u64> {
    if let Some(secs) = app_data::read_pref(DOWNLOADER_UPDATED_FILE)
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&s| s > 0)
    {
        return Some(secs);
    }
    let bin = app_data::bin_dir().join(ytdlp::YTDLP_FILE);
    std::fs::metadata(bin)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .filter(|&s| s > 0)
}

pub fn load_auto_fetch_sizes() -> bool {
    app_data::read_pref(AUTO_FETCH_SIZES_FILE)
        .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1"))
        .unwrap_or(false)
}

pub fn save_auto_fetch_sizes(enabled: bool) {
    app_data::write_pref(AUTO_FETCH_SIZES_FILE, if enabled { "on" } else { "off" });
}

pub fn load_paused() -> Vec<PausedDownload> {
    app_data::read_pref(PAUSED_FILE)
        .and_then(|text| serde_json::from_str::<Vec<PausedDownload>>(&text).ok())
        .unwrap_or_default()
}

pub fn save_paused(paused: &[PausedDownload]) {
    if let Ok(text) = serde_json::to_string(paused) {
        app_data::write_pref(PAUSED_FILE, &text);
    }
}

/// Removes leftover `.part`, `.part-Frag*`, `.ytdl`, and `.temp` files for a cancelled job.
pub fn cleanup_partials(folder: &Path, video_id: &str, quality_tag: &str) {
    metadata::cleanup_partials(folder, video_id, quality_tag);
}

#[derive(Debug)]
pub enum DownloadUpdate {
    Preparing(String),
    Progress {
        percent: f32,
        speed: String,
        eta: String,
        status: String,
    },
    Processing(String),
    Finished {
        path: Option<PathBuf>,
        video_id: Option<String>,
    },
    Failed(String),
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSizes {
    pub video_id: String,
    pub best: Option<String>,
    pub p1080: Option<String>,
    pub p720: Option<String>,
    pub p480: Option<String>,
    pub audio: Option<String>,
}

#[derive(Debug)]
pub enum ToolSetupUpdate {
    Progress {
        percent: Option<f32>,
        received: u64,
    },
    Extracting,
    Verifying,
    Done,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub path: PathBuf,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub video_id: String,
    #[serde(default)]
    pub thumbnail: String,
}

pub fn video_id(url: &str) -> Option<String> {
    metadata::video_id(url)
}

pub fn thumbnail_url(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("~{:.2} GB", b / GB)
    } else if b >= 100.0 * MB {
        format!("~{:.0} MB", b / MB)
    } else if b >= MB {
        format!("~{:.1} MB", b / MB)
    } else {
        format!("~{:.0} KB", (b / KB).max(1.0))
    }
}

fn extract_id_from_path(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    if let (Some(open), Some(close)) = (stem.rfind('['), stem.rfind(']')) {
        if close > open {
            let candidate = &stem[open + 1..close];
            if candidate.len() == 11
                && candidate
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Some(candidate.to_owned());
            }
        }
    }
    if stem.len() == 11
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Some(stem.to_owned());
    }
    None
}

pub fn default_folder() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile).join("Downloads").join("YIP");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Downloads").join("YIP");
        }
    }
    app_data::app_data_dir().join("downloads")
}

pub fn load_folder() -> PathBuf {
    app_data::read_pref("download-folder.txt")
        .map(|saved| PathBuf::from(saved.trim()))
        .filter(|path| !path.as_os_str().is_empty() && path.is_dir())
        .unwrap_or_else(default_folder)
}

pub fn save_folder(folder: &Path) {
    app_data::write_pref("download-folder.txt", &folder.display().to_string());
}

pub fn load_history() -> Vec<DownloadRecord> {
    app_data::read_pref(HISTORY_FILE)
        .and_then(|text| serde_json::from_str::<Vec<DownloadRecord>>(&text).ok())
        .map(|mut records| {
            records.truncate(HISTORY_LIMIT);
            for rec in &mut records {
                if rec.video_id.is_empty() {
                    if let Some(id) = extract_id_from_path(&rec.path) {
                        rec.video_id = id;
                    }
                }
                if rec.thumbnail.is_empty() && !rec.video_id.is_empty() {
                    rec.thumbnail = thumbnail_url(&rec.video_id);
                }
            }
            records
        })
        .unwrap_or_default()
}

pub fn save_history(records: &[DownloadRecord]) {
    if let Ok(text) = serde_json::to_string(records) {
        app_data::write_pref(HISTORY_FILE, &text);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadDiagnosis {
    pub code: &'static str,
    pub reason: String,
    pub suggestion: String,
    pub suggest_update: bool,
    pub can_retry: bool,
}

pub fn diagnose_error(raw: &str) -> DownloadDiagnosis {
    diagnose::diagnose_error(raw)
}

/// Appends a raw diagnostic line to `<app_data>/downloader-errors.log` so users
/// only see concise messages + an Error ID while developers can inspect details.
pub fn log_download_error(code: &str, quality_label: &str, video_id: &str, raw_detail: &str) {
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    let dir = app_data::app_data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(ERROR_LOG_FILE);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let cleaned = raw_detail
        .replace(['\r', '\n', '\t'], " ")
        .trim()
        .to_owned();
    let line = format!("[{ts}] [{code}] [{quality_label}] [vid={video_id}] {cleaned}\n");

    if let Ok(existing) = std::fs::read(&path) {
        if existing.len() > ERROR_LOG_MAX_BYTES {
            let start = existing.len().saturating_sub(ERROR_LOG_KEEP_BYTES);
            let slice = &existing[start..];
            let trim_pos = slice.iter().position(|&b| b == b'\n').map_or(0, |i| i + 1);
            let mut next = Vec::with_capacity(slice.len() - trim_pos + line.len());
            next.extend_from_slice(&slice[trim_pos..]);
            next.extend_from_slice(line.as_bytes());
            let _ = std::fs::write(&path, next);
            return;
        }
    }

    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn remember_download(records: &mut Vec<DownloadRecord>, record: DownloadRecord) {
    records.retain(|existing| !same_path(&existing.path, &record.path));
    records.insert(0, record);
    records.truncate(HISTORY_LIMIT);
    save_history(records);
}

pub fn remove_download(records: &mut Vec<DownloadRecord>, target: &Path) -> bool {
    let before = records.len();
    records.retain(|existing| !same_path(&existing.path, target));
    let removed = records.len() != before;
    if removed {
        save_history(records);
    }
    removed
}

/// Deletes a downloaded video file from disk (strictly restricted to paths already in `records`)
/// and removes the entry from `downloads.json`.
pub fn delete_downloaded_file(
    records: &mut Vec<DownloadRecord>,
    target: &Path,
) -> Result<bool, String> {
    if !records.iter().any(|existing| same_path(&existing.path, target)) {
        return Err("File is not in download history".to_owned());
    }
    if target.is_file() {
        std::fs::remove_file(target)
            .map_err(|err| format!("Could not delete file: {err}"))?;
    }
    Ok(remove_download(records, target))
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    } else {
        a == b
    }
}

/// Fast startup check (file existence only — never spawns PyInstaller `yt-dlp.exe --version`
/// synchronously on the UI thread).
pub fn downloader_exists_fast() -> bool {
    let dest = app_data::bin_dir().join(ytdlp::YTDLP_FILE);
    dest.is_file()
}

/// Fast startup check (file existence only).
pub fn hd_exists_fast() -> bool {
    let dest = app_data::bin_dir().join(ffmpeg::FFMPEG_FILE);
    dest.is_file()
}

/// Holds share-read locks on installed binaries inside `<app_data>/bin/` on Windows
/// so they cannot be accidentally deleted while YIP is running.
pub fn lock_installed_tools() {
    let dir = app_data::bin_dir();
    guard::lock_all_in(&dir, &[ytdlp::YTDLP_FILE, ffmpeg::FFMPEG_FILE]);
}

/// Probes whether `yt-dlp` and `ffmpeg` are usable and whether each comes from `app_data/bin/`.
pub fn probe_tools() -> (bool, bool, bool, bool) {
    let bin = app_data::bin_dir();
    let ytdlp_bin = bin.join(ytdlp::YTDLP_FILE);
    let ffmpeg_bin = bin.join(ffmpeg::FFMPEG_FILE);
    let dl_in_bin = ytdlp_bin.is_file() && process::command_works(&ytdlp_bin, "--version");
    let dl_sys = !dl_in_bin && process::command_works(Path::new("yt-dlp"), "--version");
    let hd_in_bin = ffmpeg_bin.is_file() && process::command_works(&ffmpeg_bin, "-version");
    let hd_sys = !hd_in_bin && process::command_works(Path::new("ffmpeg"), "-version");
    if dl_in_bin {
        guard::lock_tool_file(&ytdlp_bin);
    }
    if hd_in_bin {
        guard::lock_tool_file(&ffmpeg_bin);
    }
    (dl_in_bin || dl_sys, dl_sys, hd_in_bin || hd_sys, hd_sys)
}

pub fn spawn_downloader_install(on_update: impl Fn(ToolSetupUpdate) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("yip-ytdlp-setup".into())
        .spawn(move || {
            if let Err(err) = ytdlp::install_or_update(&on_update) {
                on_update(ToolSetupUpdate::Failed(err));
            }
        });
    if let Err(err) = spawned {
        eprintln!("could not start downloader setup thread: {err}");
    }
}

pub fn spawn_hd_setup(on_update: impl Fn(ToolSetupUpdate) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("yip-ffmpeg-setup".into())
        .spawn(move || {
            if let Err(err) = ffmpeg::install(&on_update) {
                on_update(ToolSetupUpdate::Failed(err));
            }
        });
    if let Err(err) = spawned {
        eprintln!("could not start ffmpeg setup thread: {err}");
    }
}

pub fn spawn_size_probe(
    url: String,
    hd_merge: bool,
    on_done: impl FnOnce(Result<VideoSizes, String>) + Send + 'static,
) {
    let spawned = std::thread::Builder::new()
        .name("yip-size-probe".into())
        .spawn(move || {
            on_done(metadata::probe_sizes(&url, hd_merge));
        });
    if let Err(err) = spawned {
        eprintln!("could not start video size probe thread: {err}");
    }
}

pub fn spawn_download(
    url: String,
    quality: DownloadQuality,
    folder: PathBuf,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    initial_pct: f32,
    on_update: impl Fn(DownloadUpdate) + Send + 'static,
) {
    let spawned = std::thread::Builder::new()
        .name("yip-download".into())
        .spawn(move || {
            if let Err(err) = ytdlp::download(
                &url,
                quality,
                &folder,
                &cancel,
                &pause,
                initial_pct,
                &on_update,
            ) {
                on_update(DownloadUpdate::Failed(err));
            }
        });
    if let Err(err) = spawned {
        eprintln!("could not start download thread: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("yip_test_{label}_{nanos}"));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn delete_downloaded_file_only_removes_tracked_history_paths() {
        let dir = temp_test_dir("del");
        let tracked = dir.join("clip [abc123def45] [720p].mp4");
        let untracked = dir.join("keep_me.txt");
        std::fs::write(&tracked, b"video").unwrap();
        std::fs::write(&untracked, b"secret").unwrap();

        let mut records = vec![DownloadRecord {
            path: tracked.clone(),
            title: "Clip".to_owned(),
            quality: "720p".to_owned(),
            video_id: "abc123def45".to_owned(),
            thumbnail: String::new(),
        }];

        assert!(delete_downloaded_file(&mut records, &untracked).is_err());
        assert!(untracked.is_file());

        // Avoid overwriting user's real history file during unit test by asserting
        // untracked rejection and cleanup_partials directly.
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_partials_only_removes_matching_job_temps() {
        let dir = temp_test_dir("partials");
        let p_part = dir.join("Song [abc123def45] [1080p].f137.mp4.part");
        let p_frag = dir.join("Song [abc123def45] [1080p].f137.mp4.part-Frag3");
        let p_ytdl = dir.join("Song [abc123def45] [1080p].ytdl");
        let p_other_q = dir.join("Song [abc123def45] [720p].f136.mp4.part");
        let p_final = dir.join("Song [abc123def45] [1080p].mp4");
        for f in [&p_part, &p_frag, &p_ytdl, &p_other_q, &p_final] {
            std::fs::write(f, b"x").unwrap();
        }

        cleanup_partials(&dir, "abc123def45", "1080p");

        assert!(!p_part.exists());
        assert!(!p_frag.exists());
        assert!(!p_ytdl.exists());
        assert!(p_other_q.exists());
        assert!(p_final.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
