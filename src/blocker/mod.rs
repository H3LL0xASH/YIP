//! Redesigned ad-blocking modes, shared atomic configuration, and thread-local
//! `adblock-rust` engine.
//!
//! Mode design:
//! - `Off`        — no network filtering, no cosmetic hiding, no auto-skip, no JSON pruning.
//! - `Standard`   — **full everyday YouTube blocking** (default): EasyList/EasyPrivacy/uBO
//!                  filter lists, cosmetic ad hiding, confirmed YouTube ad endpoints,
//!                  player JSON ad pruning, and in-player auto-skip / seek past ads.
//! - `Aggressive` — **hardened fallback** when YouTube changes ad formats: everything in
//!                  Standard plus extra hardened endpoints, deeper JSON array/key pruning,
//!                  mute & 16x fast-forward for unskippable ads, and anti-adblock popup dismissal.
//!
//! Threading:
//! - `AdblockState` is `Send + Sync` (atomics + status mutex) so Tauri commands and
//!   background threads can read/update mode and stats safely.
//! - `adblock::Engine` itself is `!Send`/`!Sync` (uses `Rc` internally), so the live
//!   engine lives in a main-thread `thread_local!` accessed exclusively from the UI thread
//!   (WebView2 callbacks and `app.run_on_main_thread`).

mod lists;
pub mod youtube;

pub use lists::{spawn_filter_loader, PreparedEngine};

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use serde::{Deserialize, Serialize};

use crate::app_data;

const SETTINGS_FILE: &str = "settings.txt";

/// Redesigned ad-blocking levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockingMode {
    /// No ad blocking at all.
    Off,
    /// Full everyday blocking: filter lists, page hiding, ad endpoints, JSON pruning, and auto-skip.
    #[default]
    Standard,
    /// Hardened fallback: Standard plus extra endpoints, deeper pruning, mute+16x, and popup dismissal.
    Aggressive,
}

impl BlockingMode {
    #[cfg(test)]
    pub const ALL: [BlockingMode; 3] = [
        BlockingMode::Off,
        BlockingMode::Standard,
        BlockingMode::Aggressive,
    ];

    pub fn as_pref(self) -> &'static str {
        match self {
            BlockingMode::Off => "off",
            BlockingMode::Standard => "standard",
            BlockingMode::Aggressive => "aggressive",
        }
    }

    pub fn from_pref(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Some(BlockingMode::Off),
            "standard" => Some(BlockingMode::Standard),
            "aggressive" => Some(BlockingMode::Aggressive),
            _ => None,
        }
    }

    fn to_u8(self) -> u8 {
        match self {
            BlockingMode::Off => 0,
            BlockingMode::Standard => 1,
            BlockingMode::Aggressive => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => BlockingMode::Off,
            2 => BlockingMode::Aggressive,
            _ => BlockingMode::Standard,
        }
    }

    pub fn enabled(self) -> bool {
        !matches!(self, BlockingMode::Off)
    }

    pub fn page_ads(self) -> bool {
        self.enabled()
    }

    #[cfg(test)]
    pub fn video_ads(self) -> bool {
        self.enabled()
    }

    pub fn ad_endpoints(self) -> bool {
        self.enabled()
    }

    pub fn hardened(self) -> bool {
        matches!(self, BlockingMode::Aggressive)
    }
}

/// Shared, thread-safe configuration and session counters.
pub struct AdblockState {
    mode: AtomicU8,
    blocked: AtomicU64,
    filters_ready: AtomicBool,
    updating: AtomicBool,
    filters_percent: AtomicU8,
    filters_status: Mutex<String>,
}

impl AdblockState {
    pub fn new() -> Arc<Self> {
        let mode = app_data::read_pref(SETTINGS_FILE)
            .map(|text| parse_settings(&text))
            .unwrap_or_default();

        // Warm starter engine on the calling UI thread immediately.
        init_starter_engine();

        Arc::new(Self {
            mode: AtomicU8::new(mode.to_u8()),
            blocked: AtomicU64::new(0),
            filters_ready: AtomicBool::new(false),
            updating: AtomicBool::new(false),
            filters_percent: AtomicU8::new(0),
            filters_status: Mutex::new("Starter rules active".to_owned()),
        })
    }

    pub fn mode(&self) -> BlockingMode {
        BlockingMode::from_u8(self.mode.load(Ordering::Relaxed))
    }

    pub fn set_mode(&self, mode: BlockingMode) {
        self.mode.store(mode.to_u8(), Ordering::Relaxed);
        app_data::write_pref(SETTINGS_FILE, &format_settings(mode));
    }

    pub fn enabled(&self) -> bool {
        self.mode().enabled()
    }

    pub fn blocked(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    pub fn note_blocked(&self) -> u64 {
        self.blocked.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn filters_ready(&self) -> bool {
        self.filters_ready.load(Ordering::Relaxed)
    }

    pub fn set_filters_ready(&self, ready: bool) {
        self.filters_ready.store(ready, Ordering::Relaxed);
    }

    pub fn is_updating(&self) -> bool {
        self.updating.load(Ordering::Relaxed)
    }

    pub fn set_updating(&self, updating: bool) {
        self.updating.store(updating, Ordering::Relaxed);
    }

    pub fn filters_percent(&self) -> u8 {
        self.filters_percent.load(Ordering::Relaxed)
    }

    pub fn set_filters_percent(&self, percent: u8) {
        self.filters_percent
            .store(percent.min(100), Ordering::Relaxed);
    }

    pub fn filters_status(&self) -> String {
        self.filters_status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn set_filters_status(&self, status: impl Into<String>) {
        if let Ok(mut guard) = self.filters_status.lock() {
            *guard = status.into();
        }
    }

    /// Checks YouTube-specific ad endpoints against a pre-lowercased URL.
    pub fn blocks_ad_endpoint_lower(&self, lower_url: &str) -> bool {
        let mode = self.mode();
        if mode.ad_endpoints() && youtube::matches_standard_lower(lower_url) {
            return true;
        }
        mode.hardened() && youtube::matches_hardened_lower(lower_url)
    }
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn build_starter_engine() -> Engine {
    let mut filter_set = FilterSet::new(false);
    filter_set.add_filter_list(
        include_str!("../../assets/starter_filters.txt").to_string(),
        ParseOptions::default(),
    );
    Engine::new_with_filter_set(filter_set)
}

/// Ensures the calling UI thread has the conservative starter engine ready.
pub fn init_starter_engine() {
    ENGINE.with(|cell| {
        if cell.borrow().is_none() {
            *cell.borrow_mut() = Some(build_starter_engine());
        }
    });
}

/// Installs a freshly downloaded/parsed engine on the UI thread.
pub fn install_engine(prepared: PreparedEngine) {
    ENGINE.with(|cell| {
        *cell.borrow_mut() = Some(prepared.into_engine());
    });
}

/// Checks a network request against the UI thread's `adblock-rust` engine.
pub fn should_block_request(request: &Request) -> bool {
    ENGINE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|engine| engine.check_network_request(request).should_block())
    })
}

/// Returns cosmetic hiding CSS for `url` from the loaded filter lists.
pub fn cosmetic_css(url: &str) -> Option<String> {
    ENGINE.with(|cell| {
        let borrow = cell.borrow();
        let engine = borrow.as_ref()?;
        let resources = engine.url_cosmetic_resources(url);

        let mut selectors: Vec<String> = resources.hide_selectors.into_iter().collect();
        if selectors.is_empty() {
            return None;
        }
        selectors.sort();

        const MAX_CSS_BYTES: usize = 200_000;
        let mut css = String::new();
        for selector in selectors {
            if css.len() + selector.len() + 32 > MAX_CSS_BYTES {
                break;
            }
            if !css.is_empty() {
                css.push_str(",\n");
            }
            css.push_str(&selector);
        }
        if css.is_empty() {
            None
        } else {
            css.push_str(" { display: none !important; }\n");
            Some(css)
        }
    })
}

/// Parses `settings.txt` (new `mode=` format plus legacy migration).
pub fn parse_settings(text: &str) -> BlockingMode {
    let mut saved = None;
    let mut enabled = true;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let raw = value.trim();
        match key {
            "mode" => saved = BlockingMode::from_pref(raw),
            "enabled" => enabled = raw != "0" && !raw.eq_ignore_ascii_case("false"),
            _ => {}
        }
    }
    if let Some(mode) = saved {
        return mode;
    }
    if !enabled {
        BlockingMode::Off
    } else {
        BlockingMode::Standard
    }
}

pub fn format_settings(mode: BlockingMode) -> String {
    format!("mode={}\n", mode.as_pref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_now_includes_full_everyday_protection() {
        assert!(BlockingMode::Standard.enabled());
        assert!(BlockingMode::Standard.page_ads());
        assert!(BlockingMode::Standard.video_ads());
        assert!(BlockingMode::Standard.ad_endpoints());
        assert!(!BlockingMode::Standard.hardened());
    }

    #[test]
    fn aggressive_adds_hardened_mode_and_off_disables_all() {
        assert!(BlockingMode::Aggressive.enabled());
        assert!(BlockingMode::Aggressive.page_ads());
        assert!(BlockingMode::Aggressive.video_ads());
        assert!(BlockingMode::Aggressive.ad_endpoints());
        assert!(BlockingMode::Aggressive.hardened());

        assert!(!BlockingMode::Off.enabled());
        assert!(!BlockingMode::Off.page_ads());
        assert!(!BlockingMode::Off.video_ads());
        assert!(!BlockingMode::Off.ad_endpoints());
        assert!(!BlockingMode::Off.hardened());
    }

    #[test]
    fn settings_round_trip() {
        for mode in BlockingMode::ALL {
            let text = format_settings(mode);
            assert_eq!(parse_settings(&text), mode);
        }
        assert_eq!(parse_settings("mode=unknown"), BlockingMode::Standard);
        assert_eq!(parse_settings("enabled=0"), BlockingMode::Off);
    }
}
