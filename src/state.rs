//! Shared application state and serializable UI snapshot pushed to the `chrome` webview.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::blocker::{AdblockState, BlockingMode};
use crate::browser::policy;
use crate::download::{self, DownloadRecord, VideoSizes};
use crate::pip;
use crate::theme::{self, ThemeMode};

pub const CHROME_LABEL: &str = "chrome";
pub const DRAWER_LABEL: &str = "drawer";
pub const DRAWER_WINDOW_LABEL: &str = "drawer_window";
pub const YOUTUBE_LABEL: &str = "youtube";
pub const WINDOW_LABEL: &str = "main";
pub const STATE_EVENT: &str = "yip://state";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Panel {
    Ads,
    Downloads,
    Settings,
    ExternalLink(String),
}

impl Panel {
    pub fn key(&self) -> &'static str {
        match self {
            Panel::Ads => "ads",
            Panel::Downloads => "downloads",
            Panel::Settings => "settings",
            Panel::ExternalLink(_) => "external",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "ads" => Some(Panel::Ads),
            "downloads" => Some(Panel::Downloads),
            "settings" => Some(Panel::Settings),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJobView {
    pub id: u64,
    pub video_id: String,
    pub url: String,
    pub quality_id: String,
    pub folder: PathBuf,
    pub thumbnail: String,
    pub title: String,
    pub quality: String,
    pub percent: Option<f32>,
    pub speed: String,
    pub eta: String,
    pub status: String,
    pub paused: bool,
    pub processing: bool,
}

#[derive(Clone)]
pub struct JobControl {
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSetupView {
    pub installing: bool,
    pub percent: Option<f32>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadErrorView {
    pub id: u64,
    pub code: String,
    pub title: String,
    pub quality_label: String,
    pub reason: String,
    pub suggestion: String,
    pub suggest_update: bool,
    pub can_retry: bool,
    pub retry_url: String,
    pub retry_quality: String,
    pub alt_quality: Option<String>,
    pub alt_quality_label: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadHistoryItem {
    pub path: PathBuf,
    pub title: String,
    pub quality: String,
    pub video_id: String,
    pub thumbnail: String,
    pub exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSnapshot {
    pub theme_mode: ThemeMode,
    pub effective_dark: bool,
    pub blocking_mode: BlockingMode,
    pub blocked: u64,
    pub filters_ready: bool,
    pub filters_updating: bool,
    pub filters_percent: u8,
    pub filters_status: String,
    pub panel: Option<String>,
    pub external_link_display: Option<String>,
    pub status: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub initial_loading: bool,
    pub maximized: bool,
    pub pip_active: bool,
    pub is_shorts: bool,
    pub can_pip: bool,
    pub video_playing: bool,
    pub auto_pip: bool,
    pub auto_fetch_sizes: bool,
    pub video_id: Option<String>,
    pub video_title: Option<String>,
    pub video_thumbnail: Option<String>,
    pub video_sizes: Option<VideoSizes>,
    pub sizes_loading: bool,
    pub downloads_active: Vec<DownloadJobView>,
    pub batch_done: u32,
    pub batch_total: u32,
    pub download_notice: Option<String>,
    pub download_errors: Vec<DownloadErrorView>,
    pub download_folder: String,
    pub downloader_available: bool,
    pub downloader_updated_at: Option<u64>,
    pub downloader_setup: ToolSetupView,
    pub hd_available: bool,
    pub hd_setup: ToolSetupView,
    pub history: Vec<DownloadHistoryItem>,
    pub version: String,
}

pub struct InnerState {
    pub theme_mode: ThemeMode,
    pub effective_dark: bool,
    pub panel: Option<Panel>,
    pub status: String,
    pub status_gen: u64,
    pub current_url: String,
    pub page_title: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub initial_loading: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub pip_saved: Option<pip::SavedWindow>,
    pub video_playing: bool,
    pub video_aspect: f64,
    pub auto_pip: bool,
    pub auto_fetch_sizes: bool,
    pub downloads_active: Vec<DownloadJobView>,
    pub batch_done: u32,
    pub batch_total: u32,
    pub download_controls: HashMap<u64, JobControl>,
    pub download_notice: Option<String>,
    pub download_notice_gen: u64,
    pub download_errors: Vec<DownloadErrorView>,
    pub size_cache: HashMap<String, VideoSizes>,
    pub size_inflight: HashSet<String>,
    pub download_folder: PathBuf,
    pub downloader_available: bool,
    pub downloader_system: bool,
    pub downloader_updated_at: Option<u64>,
    pub downloader_setup: ToolSetupView,
    pub hd_available: bool,
    pub hd_system: bool,
    pub hd_setup: ToolSetupView,
    pub history: Vec<DownloadRecord>,
}

pub struct AppState {
    pub adblock: Arc<AdblockState>,
    pub inner: Mutex<InnerState>,
    pub status_gen_atomic: AtomicU64,
    pub notice_gen_atomic: AtomicU64,
    pub next_job_id: AtomicU64,
    pub last_window_action_ms: AtomicU64,
    pub startup_retries: AtomicU8,
    pub relayout_gen: AtomicU64,
    pub last_layout: Mutex<Option<(u32, u32, bool, bool, bool)>>,
    pub last_drawer_rect: Mutex<Option<(i32, i32, i32, i32)>>,
}

impl AppState {
    pub fn new(initial_system_dark: bool) -> Arc<Self> {
        let theme_mode = theme::load_theme();
        let effective_dark = theme_mode.resolve_dark(initial_system_dark);
        let folder = download::load_folder();
        let _ = std::fs::create_dir_all(&folder);

        let mut next_id = 1u64;
        let restored_paused: Vec<DownloadJobView> = download::load_paused()
            .into_iter()
            .filter_map(|p| {
                let q = download::DownloadQuality::from_id(&p.quality_id)?;
                let id = next_id;
                next_id += 1;
                Some(DownloadJobView {
                    id,
                    video_id: p.video_id,
                    url: p.url,
                    quality_id: p.quality_id,
                    folder: p.folder,
                    thumbnail: p.thumbnail,
                    title: p.title,
                    quality: q.label().to_owned(),
                    percent: p.percent,
                    speed: String::new(),
                    eta: String::new(),
                    status: "Paused".to_owned(),
                    paused: true,
                    processing: false,
                })
            })
            .collect();

        Arc::new(Self {
            adblock: AdblockState::new(),
            status_gen_atomic: AtomicU64::new(0),
            notice_gen_atomic: AtomicU64::new(0),
            next_job_id: AtomicU64::new(next_id),
            last_window_action_ms: AtomicU64::new(0),
            startup_retries: AtomicU8::new(0),
            relayout_gen: AtomicU64::new(0),
            last_layout: Mutex::new(None),
            last_drawer_rect: Mutex::new(None),
            inner: Mutex::new(InnerState {
                theme_mode,
                effective_dark,
                panel: None,
                status: "Loading YouTube…".to_owned(),
                status_gen: 0,
                current_url: String::new(),
                page_title: String::new(),
                can_go_back: false,
                can_go_forward: false,
                is_loading: true,
                initial_loading: true,
                maximized: false,
                fullscreen: false,
                pip_saved: None,
                video_playing: false,
                video_aspect: pip::DEFAULT_ASPECT,
                auto_pip: pip::load_auto_pip(),
                auto_fetch_sizes: download::load_auto_fetch_sizes(),
                downloads_active: restored_paused,
                batch_done: 0,
                batch_total: 0,
                download_controls: HashMap::new(),
                download_notice: None,
                download_notice_gen: 0,
                download_errors: Vec::new(),
                size_cache: HashMap::new(),
                size_inflight: HashSet::new(),
                download_folder: folder,
                downloader_available: download::downloader_exists_fast(),
                downloader_system: false,
                downloader_updated_at: download::load_downloader_updated_at(),
                downloader_setup: ToolSetupView::default(),
                hd_available: download::hd_exists_fast(),
                hd_system: false,
                hd_setup: ToolSetupView::default(),
                history: download::load_history(),
            }),
        })
    }

    pub fn snapshot(&self) -> UiSnapshot {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let is_video = policy::is_video_url(&g.current_url);
        let vid = is_video.then(|| download::video_id(&g.current_url)).flatten();
        let video_thumbnail = vid.as_deref().map(download::thumbnail_url);
        let video_sizes = vid.as_deref().and_then(|id| g.size_cache.get(id).cloned());
        let sizes_loading = vid
            .as_deref()
            .is_some_and(|id| g.size_inflight.contains(id));
        let video_title = is_video.then(|| {
            let cleaned = clean_video_title(&g.page_title);
            if cleaned.is_empty() {
                "Current video".to_owned()
            } else {
                cleaned
            }
        });
        let external_link_display = match &g.panel {
            Some(Panel::ExternalLink(url)) => Some(policy::display(url, 180)),
            _ => None,
        };
        UiSnapshot {
            theme_mode: g.theme_mode,
            effective_dark: g.effective_dark,
            blocking_mode: self.adblock.mode(),
            blocked: self.adblock.blocked(),
            filters_ready: self.adblock.filters_ready(),
            filters_updating: self.adblock.is_updating(),
            filters_percent: self.adblock.filters_percent(),
            filters_status: self.adblock.filters_status(),
            panel: g.panel.as_ref().map(|p| p.key().to_owned()),
            external_link_display,
            status: g.status.clone(),
            can_go_back: g.can_go_back,
            can_go_forward: g.can_go_forward,
            is_loading: g.is_loading,
            initial_loading: g.initial_loading,
            maximized: g.maximized,
            pip_active: g.pip_saved.is_some(),
            is_shorts: g.current_url.contains("/shorts/"),
            can_pip: is_video,
            video_playing: is_video && g.video_playing,
            auto_pip: g.auto_pip,
            auto_fetch_sizes: g.auto_fetch_sizes,
            video_id: vid,
            video_title,
            video_thumbnail,
            video_sizes,
            sizes_loading,
            downloads_active: g.downloads_active.clone(),
            batch_done: g.batch_done,
            batch_total: g.batch_total,
            download_notice: g.download_notice.clone(),
            download_errors: g.download_errors.clone(),
            download_folder: g.download_folder.display().to_string(),
            downloader_available: {
                let check_bin = matches!(g.panel, Some(Panel::Downloads | Panel::Settings))
                    && !g.downloader_system
                    && !g.downloader_setup.installing;
                if check_bin {
                    g.downloader_available && download::downloader_exists_fast()
                } else {
                    g.downloader_available
                }
            },
            downloader_updated_at: g.downloader_updated_at,
            downloader_setup: g.downloader_setup.clone(),
            hd_available: {
                let check_bin = matches!(g.panel, Some(Panel::Downloads | Panel::Settings))
                    && !g.hd_system
                    && !g.hd_setup.installing;
                if check_bin {
                    g.hd_available && download::hd_exists_fast()
                } else {
                    g.hd_available
                }
            },
            hd_setup: g.hd_setup.clone(),
            // Avoid up to 30 disk `stat` calls on every ad-block tick while Downloads is closed.
            history: {
                let check_disk = g.panel == Some(Panel::Downloads);
                g.history
                    .iter()
                    .map(|r| DownloadHistoryItem {
                        path: r.path.clone(),
                        title: r.title.clone(),
                        quality: r.quality.clone(),
                        video_id: r.video_id.clone(),
                        thumbnail: r.thumbnail.clone(),
                        exists: if check_disk { r.path.is_file() } else { true },
                    })
                    .collect()
            },
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }

    pub fn emit_state(&self, app: &AppHandle) {
        let snap = self.snapshot();
        if snap.panel.is_some() {
            let _ = app.emit_to(DRAWER_LABEL, STATE_EVENT, &snap);
        }
        let _ = app.emit_to(CHROME_LABEL, STATE_EVENT, &snap);
    }

    /// Always pushes the latest snapshot to both `chrome` and `drawer` (used when
    /// closing/hiding the panel or entering PiP so stale HTML never stays painted).
    pub fn emit_state_all(&self, app: &AppHandle) {
        let snap = self.snapshot();
        let _ = app.emit_to(DRAWER_LABEL, STATE_EVENT, &snap);
        let _ = app.emit_to(CHROME_LABEL, STATE_EVENT, &snap);
    }

    /// Shows a short transient message in the title bar; clears itself after 4s
    /// via a single one-shot timer (zero idle polling).
    pub fn notify(self: &Arc<Self>, app: &AppHandle, text: impl Into<String>) {
        let gen = self.status_gen_atomic.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.status = text.into();
            g.status_gen = gen;
        }
        self.emit_state(app);

        let me = Arc::clone(self);
        let handle = app.clone();
        let _ = std::thread::Builder::new()
            .name("yip-status-ttl".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                let cleared = {
                    let mut g = me.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if g.status_gen == gen {
                        g.status.clear();
                        true
                    } else {
                        false
                    }
                };
                if cleared {
                    me.emit_state(&handle);
                }
            });
    }

    pub fn notify_download(self: &Arc<Self>, app: &AppHandle, text: impl Into<String>) {
        let msg = text.into();
        let gen = self.notice_gen_atomic.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.download_notice = Some(msg.clone());
            g.download_notice_gen = gen;
        }
        self.notify(app, msg);

        let me = Arc::clone(self);
        let handle = app.clone();
        let _ = std::thread::Builder::new()
            .name("yip-dl-notice-ttl".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                let cleared = {
                    let mut g = me.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if g.download_notice_gen == gen {
                        g.download_notice = None;
                        true
                    } else {
                        false
                    }
                };
                if cleared {
                    me.emit_state(&handle);
                }
            });
    }

    pub fn set_persistent_status(&self, app: &AppHandle, text: impl Into<String>) {
        let gen = self.status_gen_atomic.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.status = text.into();
            g.status_gen = gen;
        }
        self.emit_state(app);
    }
}

pub fn clean_video_title(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_suffix(" - YouTube")
        .or_else(|| trimmed.strip_suffix(" - YouTube Music"))
        .unwrap_or(trimmed)
        .trim();
    if stripped.eq_ignore_ascii_case("YouTube") {
        String::new()
    } else {
        stripped.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_title_suffixes() {
        assert_eq!(clean_video_title("Song - YouTube"), "Song");
        assert_eq!(clean_video_title("Live - YouTube Music"), "Live");
        assert_eq!(clean_video_title("YouTube"), "");
        assert_eq!(clean_video_title(" Plain "), "Plain");
    }
}
