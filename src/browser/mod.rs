//! Embedded YouTube webview helpers (navigation, helper injection, theme sync).

pub mod helper;
pub mod policy;

use tauri::Webview;

use crate::blocker::BlockingMode;
use crate::platform;
use crate::theme;

/// Start page: always YouTube home.
pub const HOME_URL: &str = "https://www.youtube.com/";

pub fn load_url(webview: &Webview, raw: &str) {
    if !policy::allows_in_app(raw) {
        return;
    }
    if let Ok(url) = raw.parse() {
        let _ = webview.navigate(url);
    }
}

pub fn go_home(webview: &Webview) {
    load_url(webview, HOME_URL);
}

pub fn reload(webview: &Webview) {
    let _ = webview.reload();
}

pub fn go_back(webview: &Webview) {
    platform::go_back(webview);
}

pub fn go_forward(webview: &Webview) {
    platform::go_forward(webview);
}

pub fn prev_video(webview: &Webview) {
    platform::eval_fast(webview, "window.__yipPrevVideo?.()");
}

pub fn next_video(webview: &Webview) {
    platform::eval_fast(webview, "window.__yipNextVideo?.()");
}

pub fn set_panel_open(webview: &Webview, open: bool) {
    let script = if open {
        "window.__yipSetPanelOpen?.(true)"
    } else {
        "window.__yipSetPanelOpen?.(false)"
    };
    platform::eval_fast(webview, script);
}

pub fn push_ad_mode(webview: &Webview, mode: BlockingMode) {
    let _ = webview.eval(&helper::ad_mode_script(mode));
}

pub fn push_window_flags(webview: &Webview, maximized: bool, panel_open: bool) {
    let script = format!(
        "(() => {{ \
         try {{ window.__yipSetMaximized?.({maximized}); }} catch (e) {{}} \
         try {{ window.__yipSetPanelOpen?.({panel_open}); }} catch (e) {{}} \
         }})();"
    );
    let _ = webview.eval(&script);
}

pub fn push_page_state(webview: &Webview, maximized: bool, panel_open: bool, pip_active: bool) {
    let _ = webview.eval(&helper::sync_flags_script(maximized, panel_open, pip_active));
}

pub fn apply_theme(webview: &Webview, dark: bool) {
    let (r, g, b) = theme::page_bg_rgb(dark);
    let _ = webview.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
    platform::set_preferred_color_scheme(webview, dark);
    let _ = webview.eval(&helper::theme_script(dark));
}

pub fn inject_cosmetic_css(webview: &Webview, mode: BlockingMode, url: &str) {
    if policy::is_youtube_page(url) {
        helper::inject_cosmetic_css(webview, mode, url);
    }
}
