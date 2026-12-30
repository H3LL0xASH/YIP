//! Theme preference (`light` | `dark` | `system`) and persistence.
//!
//! Colors live in `frontend/styles.css` matching YouTube's own light (`#ffffff`)
//! and dark (`#0f0f0f`) surfaces. At runtime the chosen theme is applied to:
//! 1. The Tauri window (`window.set_theme`),
//! 2. WebView2's native `PreferredColorScheme` (`platform::set_preferred_color_scheme`),
//! 3. The chrome/drawer UI via `data-theme`, and
//! 4. The YouTube page's `PREF` cookie & root attributes via `youtube-helper.js`.

use serde::{Deserialize, Serialize};
use tauri::Theme;

use crate::app_data;

const PREF_FILE: &str = "theme.txt";

/// User-selected appearance mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeMode {
    pub fn as_pref(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        }
    }

    pub fn from_pref(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            "system" => Some(ThemeMode::System),
            _ => None,
        }
    }

    /// Resolves `self` to a concrete dark/light boolean given the OS theme.
    pub fn resolve_dark(self, system_dark: bool) -> bool {
        match self {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => system_dark,
        }
    }

    /// Converts to Tauri's optional window theme (`None` follows the OS).
    pub fn to_tauri_theme(self) -> Option<Theme> {
        match self {
            ThemeMode::Light => Some(Theme::Light),
            ThemeMode::Dark => Some(Theme::Dark),
            ThemeMode::System => None,
        }
    }
}

/// RGB surface color matching YouTube's background for the given theme.
pub fn page_bg_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        (0x0F, 0x0F, 0x0F)
    } else {
        (0xFF, 0xFF, 0xFF)
    }
}

/// RGB hairline border color matching the floating panel outline.
pub fn border_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        (0x30, 0x30, 0x30)
    } else {
        (0xE0, 0xE0, 0xE0)
    }
}

pub fn load_theme() -> ThemeMode {
    app_data::read_pref(PREF_FILE)
        .and_then(|saved| ThemeMode::from_pref(&saved))
        .unwrap_or_default()
}

pub fn save_theme(mode: ThemeMode) {
    app_data::write_pref(PREF_FILE, mode.as_pref());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_round_trips_and_resolves() {
        for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
            assert_eq!(ThemeMode::from_pref(mode.as_pref()), Some(mode));
        }
        assert_eq!(ThemeMode::from_pref("invalid"), None);
        assert!(!ThemeMode::Light.resolve_dark(true));
        assert!(ThemeMode::Dark.resolve_dark(false));
        assert!(ThemeMode::System.resolve_dark(true));
        assert!(!ThemeMode::System.resolve_dark(false));
        assert_eq!(ThemeMode::System.to_tauri_theme(), None);
        assert_eq!(page_bg_rgb(false), (0xFF, 0xFF, 0xFF));
        assert_eq!(page_bg_rgb(true), (0x0F, 0x0F, 0x0F));
    }
}
