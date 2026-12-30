//! Filter list sources, 24-hour on-disk cache, and background loader thread.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;

use super::AdblockState;
use crate::app_data;

const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

const FILTER_LISTS: &[(&str, &str)] = &[
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
    (
        "ublock-filters.txt",
        "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/filters.txt",
    ),
    (
        "ublock-quick-fixes.txt",
        "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/quick-fixes.txt",
    ),
    (
        "ublock-unbreak.txt",
        "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/unbreak.txt",
    ),
];

/// Owns a freshly built `adblock::Engine` ready to move once onto the UI thread.
pub struct PreparedEngine {
    engine: Engine,
    pub loaded_count: usize,
}

impl PreparedEngine {
    pub fn into_engine(self) -> Engine {
        self.engine
    }
}

// SAFETY: `Engine` is built completely on the loader thread, no clone or
// reference escapes before the move, and ownership transfers once to the UI
// thread before any lookup occurs.
unsafe impl Send for PreparedEngine {}

/// Fetches (or loads from cache) filter lists and parses them on a background
/// thread, invoking `on_progress` after each step and `on_complete` when finished.
pub fn spawn_filter_loader(
    state: Arc<AdblockState>,
    force_refresh: bool,
    on_progress: impl Fn() + Send + Sync + 'static,
    on_complete: impl FnOnce(Result<PreparedEngine, String>) + Send + 'static,
) {
    if state.is_updating() {
        return;
    }
    state.set_updating(true);
    state.set_filters_percent(0);
    state.set_filters_status(if force_refresh {
        "Downloading fresh filter lists…"
    } else {
        "Loading filter lists…"
    });

    let state_clone = Arc::clone(&state);
    let spawned = std::thread::Builder::new()
        .name("yip-filter-loader".into())
        .spawn(move || {
            let result = build_engine(&state_clone, force_refresh, &on_progress);
            state_clone.set_updating(false);
            match &result {
                Ok(prepared) => {
                    state_clone.set_filters_ready(true);
                    state_clone.set_filters_percent(100);
                    state_clone.set_filters_status(format!(
                        "{} of {} lists active · cached 24h",
                        prepared.loaded_count,
                        FILTER_LISTS.len()
                    ));
                }
                Err(msg) => {
                    state_clone.set_filters_percent(0);
                    state_clone.set_filters_status(msg.clone());
                }
            }
            on_complete(result);
        });

    if let Err(err) = spawned {
        state.set_updating(false);
        state.set_filters_percent(0);
        state.set_filters_status(format!("Could not start filter loader: {err}"));
    }
}

fn build_engine(
    state: &AdblockState,
    force_refresh: bool,
    on_progress: &impl Fn(),
) -> Result<PreparedEngine, String> {
    let cache = app_data::filter_cache_dir();
    let _ = std::fs::create_dir_all(&cache);

    let total = FILTER_LISTS.len();
    let mut lists = Vec::new();
    for (idx, (file, url)) in FILTER_LISTS.iter().enumerate() {
        let done = idx + 1;
        state.set_filters_status(if force_refresh {
            format!("Updating lists… ({done}/{total})")
        } else {
            format!("Loading lists… ({done}/{total})")
        });
        if let Some(text) = load_list(&cache, file, url, force_refresh) {
            lists.push(text);
        }
        state.set_filters_percent(((done * 85) / total) as u8);
        on_progress();
    }

    if lists.is_empty() {
        return Err("Filter lists unavailable (offline) — starter rules active".to_owned());
    }

    state.set_filters_percent(92);
    state.set_filters_status("Compiling filter rules…");
    on_progress();

    let loaded_count = lists.len();
    let mut filter_set = FilterSet::new(false);
    // Keep starter rules included so high-confidence YouTube rules always remain.
    filter_set.add_filter_list(
        include_str!("../../assets/starter_filters.txt").to_string(),
        ParseOptions::default(),
    );
    for text in lists {
        filter_set.add_filter_list(text, ParseOptions::default());
    }
    let engine = Engine::new_with_filter_set(filter_set);
    Ok(PreparedEngine {
        engine,
        loaded_count,
    })
}

fn load_list(cache: &Path, file: &str, url: &str, force_refresh: bool) -> Option<String> {
    let path = cache.join(file);
    if !force_refresh && is_fresh(&path) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            return Some(text);
        }
    }

    match download(url, force_refresh) {
        Ok(text) => {
            if let Err(err) = std::fs::write(&path, text.as_bytes()) {
                eprintln!("failed to cache {file}: {err}");
            }
            Some(text)
        }
        Err(err) => {
            eprintln!("failed to download {url}: {err}");
            std::fs::read_to_string(&path).ok()
        }
    }
}

fn is_fresh(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .map(|modified| {
            SystemTime::now()
                .duration_since(modified)
                .unwrap_or_default()
                < CACHE_TTL
        })
        .unwrap_or(false)
}

fn download(url: &str, no_cache: bool) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(45))
        .build();
    let mut req = agent.get(url);
    if no_cache {
        req = req
            .set("Cache-Control", "no-cache")
            .set("Pragma", "no-cache");
    }
    req.call()
        .map_err(|err| err.to_string())?
        .into_string()
        .map_err(|err| err.to_string())
}
