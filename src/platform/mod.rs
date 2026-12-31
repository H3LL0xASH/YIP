//! Cross-platform OS and native-webview abstraction layer.
//!
//! - `windows.rs`: full WebView2 COM integration (`WebResourceRequested` adblock
//!   + document allowlist, `SourceChanged`, `HistoryChanged`, `WebMessageReceived`,
//!   `SetPreferredColorScheme`), DWM borderless framing, and Shell integration.
//! - `macos.rs` / `linux.rs`: clean stubs with implementation guides so adding
//!   macOS (`WKContentRuleList`) and Linux (`WebKitGTK`) later requires zero
//!   changes to the app logic.

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
mod linux;

#[cfg(target_os = "windows")]
use windows as imp;
#[cfg(target_os = "macos")]
use macos as imp;
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
use linux as imp;

use std::path::Path;
use std::sync::Arc;

use tauri::{Webview, Window};
use tauri_runtime::ResizeDirection;

use crate::blocker::AdblockState;
use crate::browser::policy;

/// Events emitted by the native webview / in-page helper into the app controller.
#[derive(Clone, Debug)]
pub enum HostEvent {
    Ready,
    UrlChanged(String),
    LoadingChanged {
        loading: bool,
        success: bool,
        url: String,
    },
    NavTitle {
        url: String,
        title: String,
    },
    PlaybackChanged {
        playing: bool,
    },
    PipAspectChanged(f64),
    FullscreenChanged(bool),
    ToggleFullscreen,
    HistoryChanged {
        can_go_back: bool,
        can_go_forward: bool,
    },
    BlockedCountChanged,
    RendererFailed,
    Drag,
    Resize(ResizeDirection),
    ClosePanel,
    PipExit,
    PipMinimize,
    PipMaximize,
    Shortcut(String),
}

/// Lean Chromium/WebView2 launch flags shared across all webviews (one browser process).
/// Disables BackForwardCache/Prerender2 (which otherwise keep old 200+ MB YouTube video
/// renderers alive in Task Manager) and unused background/UI subsystems while keeping
/// hardware GPU video decode intact.
#[cfg(target_os = "windows")]
pub const WEBVIEW_BROWSER_ARGS: &str =
    "--process-per-site --disable-features=BackForwardCache,Prerender2,OptimizationHints,MediaRouter,CalculateNativeWinOcclusion,msSmartScreenProtection,msWebOOUI,msPdfOOUI --disable-background-networking --disable-component-update --disable-default-apps --disable-sync";
/// WebView2-only flags; WebKit (macOS/Linux) must not receive Chromium switches.
#[cfg(not(target_os = "windows"))]
pub const WEBVIEW_BROWSER_ARGS: &str = "";

/// Removes the OS frame outline/rounding so chrome and video reach the window edge.
pub fn remove_window_border(window: &Window) -> bool {
    imp::remove_window_border(window)
}

/// Applies rounded corners and a subtle matching hairline border to the floating panel.
pub fn style_floating_panel(window: &Window, border_rgb: (u8, u8, u8)) {
    imp::style_floating_panel(window, border_rgb);
}

/// Toggles subtle native rounded corners (e.g. `DWMWCP_ROUNDSMALL` for PiP on Windows 11).
pub fn set_window_corners(window: &Window, rounded_small: bool) {
    imp::set_window_corners(window, rounded_small);
}

/// Installs a native OS resize hit-test hook so PiP side/corner resizing works smoothly
/// without relying on JavaScript edge strips inside WebView2.
pub fn install_pip_resize_hook(window: &Window) {
    imp::install_pip_resize_hook(window);
}

/// Updates the native resize hook with PiP mode state and DPI-scaled aspect-lock parameters.
pub fn set_pip_window_state(active: bool, bar_h_px: u32, min_w_px: u32, aspect: f64) {
    imp::set_pip_window_state(active, bar_h_px, min_w_px, aspect);
}

/// Returns `true` while the user is actively dragging or resizing the OS window.
pub fn is_in_sizemove() -> bool {
    imp::is_in_sizemove()
}

/// Updates position, size, z-order (`topmost`), and DWM rounded corners in a single call.
/// Pass `frame_changed = false` for in-PiP aspect adjustments to avoid DWM frame flicker.
pub fn set_pip_transition(
    window: &Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    topmost: bool,
    rounded_small: bool,
    frame_changed: bool,
) {
    imp::set_pip_transition(window, x, y, w, h, topmost, rounded_small, frame_changed);
}

/// Enters or exits true OS borderless fullscreen covering the active monitor and taskbar.
pub fn set_borderless_fullscreen(window: &Window, enable: bool) {
    imp::set_borderless_fullscreen(window, enable);
}

/// Starts a smooth native window resize (bypasses `tao` 0.38's buggy async PostMessageW path on Windows).
pub fn start_resize_dragging(window: &Window, direction: ResizeDirection) {
    imp::start_resize_dragging(window, direction);
}

/// Starts a smooth native window drag.
pub fn start_dragging(window: &Window) {
    imp::start_dragging(window);
}

/// Sets native visibility of a child webview (`ICoreWebView2Controller::SetIsVisible` on Windows).
pub fn set_webview_visible(webview: &Webview, visible: bool) {
    imp::set_webview_visible(webview, visible);
}

/// Moves and resizes a window in a single native call (no double repaint flicker).
pub fn set_window_rect_fast(window: &Window, x: i32, y: i32, w: i32, h: i32) {
    imp::set_window_rect_fast(window, x, y, w, h);
}

/// Executes a tiny static script directly on the native webview engine for low latency.
pub fn eval_fast(webview: &Webview, script: &'static str) {
    imp::eval_fast(webview, script);
}

/// Executes a script and invokes `on_done` once WebView2 finishes running it
/// (used to lock the active Shorts slot before resizing the OS window).
pub fn eval_then(webview: &Webview, script: &'static str, on_done: Box<dyn FnOnce() + Send>) {
    imp::eval_then(webview, script, on_done);
}

/// Reads the live native client area `(width, height)` in physical pixels.
/// Avoids stale cached window sizes right after `maximize()` / `unmaximize()` / PiP transitions.
pub fn get_client_size(window: &Window) -> Option<(u32, u32)> {
    imp::get_client_size(window)
}

/// Directly sets a child webview's native bounds and notifies its parent position changed
/// so WebView2 never stays stuck at an old size (e.g., PiP `384x216` inside a maximized window).
pub fn sync_webview_bounds(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    imp::sync_webview_bounds(webview, x, y, w, h);
}

/// Returns `true` if the current foreground OS window belongs to YIP (including
/// child WebView2 surfaces) or is a transient shell/taskbar/window-switcher surface
/// where Auto PiP should not fire.
pub fn should_suppress_autopip(window: &Window) -> bool {
    imp::should_suppress_autopip(window)
}

/// Reads the Win32 normal (unmaximized) outer rectangle `(left, top, right, bottom)`.
pub fn get_normal_rect(window: &Window) -> Option<(i32, i32, i32, i32)> {
    imp::get_normal_rect(window)
}

/// Updates the stored normal (unmaximized) rectangle without disturbing maximized state.
pub fn set_normal_rect(window: &Window, rect: (i32, i32, i32, i32)) {
    imp::set_normal_rect(window, rect);
}

/// Computes a centered default normal rectangle `(left, top, right, bottom)` on the active monitor.
pub fn default_normal_rect(window: &Window, logical_w: f64, logical_h: f64) -> (i32, i32, i32, i32) {
    imp::default_normal_rect(window, logical_w, logical_h)
}

/// Synchronously hides an auxiliary window (used for the floating panel so it never lingers over PiP).
pub fn hide_window(window: &Window) {
    imp::hide_window(window);
}

/// Synchronously shows an auxiliary window and brings it to the top of the z-order.
pub fn show_window_top(window: &Window) {
    imp::show_window_top(window);
}

/// Maximizes the window synchronously on platforms where the runtime wrapper is asynchronous.
pub fn maximize_window_sync(window: &Window) {
    imp::maximize_window_sync(window);
}

/// Restores (unmaximizes) the window synchronously.
pub fn unmaximize_window_sync(window: &Window) {
    imp::unmaximize_window_sync(window);
}

/// Repairs a child webview whose internal widget/surface stayed stuck after a PiP transition.
pub fn reset_webview_surface(webview: &Webview, x: i32, y: i32, w: u32, h: u32, bg: (u8, u8, u8)) {
    imp::reset_webview_surface(webview, x, y, w, h, bg);
}

/// Re-asserts child webview bounds after window transitions and (when `hard`) forces the
/// native compositor surface to rebuild without changing layout geometry.
pub fn settle_webview_surface(webview: &Webview, x: i32, y: i32, w: u32, h: u32, hard: bool) {
    imp::settle_webview_surface(webview, x, y, w, h, hard);
}

pub fn set_webview_hidden_bounce(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    imp::set_webview_hidden_bounce(webview, x, y, w, h);
}

/// Parses a direction string (`North`, `SouthEast`, `e`, `se`, etc.) into `ResizeDirection`.
pub fn parse_resize_direction(name: &str) -> Option<ResizeDirection> {
    match name {
        "n" | "North" => Some(ResizeDirection::North),
        "s" | "South" => Some(ResizeDirection::South),
        "e" | "East" => Some(ResizeDirection::East),
        "w" | "West" => Some(ResizeDirection::West),
        "nw" | "NorthWest" => Some(ResizeDirection::NorthWest),
        "ne" | "NorthEast" => Some(ResizeDirection::NorthEast),
        "sw" | "SouthWest" => Some(ResizeDirection::SouthWest),
        "se" | "SouthEast" => Some(ResizeDirection::SouthEast),
        _ => None,
    }
}

/// Attaches native request interception, URL/history tracking, and the isolated
/// page-helper message channel to the `youtube` webview, applies the initial
/// color scheme, and navigates to `initial_url` right after hooks are registered
/// (preventing the blank-screen startup race).
pub fn attach_browser_hooks(
    webview: &Webview,
    adblock: Arc<AdblockState>,
    on_event: Arc<dyn Fn(HostEvent) + Send + Sync>,
    initial_url: Option<&'static str>,
    initial_dark: bool,
) {
    imp::attach_browser_hooks(webview, adblock, on_event, initial_url, initial_dark);
}

/// Deletes all cookies, sessions, storage, and cache for the YouTube webview,
/// invoking `on_done` once clearing has actually completed.
pub fn clear_browsing_data(webview: &Webview, on_done: Box<dyn FnOnce(Result<(), String>) + Send>) {
    imp::clear_browsing_data(webview, on_done);
}

/// Updates the native webview's preferred color scheme (`prefers-color-scheme`).
pub fn set_preferred_color_scheme(webview: &Webview, dark: bool) {
    imp::set_preferred_color_scheme(webview, dark);
}

pub fn go_back(webview: &Webview) {
    imp::go_back(webview);
}

pub fn go_forward(webview: &Webview) {
    imp::go_forward(webview);
}

/// Opens a local file or folder with the OS default handler.
pub fn open_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} no longer exists", path.display()));
    }
    imp::open_path(path)
}

/// Reveals a downloaded file in the OS file manager (or opens its parent folder).
pub fn reveal_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
            return open_path(parent);
        }
        return Err(format!("{} no longer exists", path.display()));
    }
    imp::reveal_path(path)
}

/// Hands an external `http(s)` link to the user's default browser after
/// re-validating against `browser::policy::external_url`.
pub fn open_external(raw: &str) -> Result<(), String> {
    let url = policy::external_url(raw)
        .ok_or_else(|| "Only external http(s) links can be opened in the browser".to_owned())?;
    imp::open_external(&url)
}

/// Strictly parses a JSON message posted by `assets/js/youtube-helper.js`.
/// Any unrecognized message is dropped.
pub fn parse_helper_message(json_text: &str) -> Option<HostEvent> {
    let value: serde_json::Value = serde_json::from_str(json_text).ok()?;
    let obj = value.as_object()?;
    let kind = obj.get("yip")?.as_str()?;

    match kind {
        "ready" => Some(HostEvent::Ready),
        "drag" => Some(HostEvent::Drag),
        "closePanel" => Some(HostEvent::ClosePanel),
        "pipExit" => Some(HostEvent::PipExit),
        "pipMinimize" => Some(HostEvent::PipMinimize),
        "pipMaximize" => Some(HostEvent::PipMaximize),
        "toggleFullscreen" => Some(HostEvent::ToggleFullscreen),
        "playback" => Some(HostEvent::PlaybackChanged {
            playing: obj.get("playing")?.as_bool()?,
        }),
        "pipAspect" => {
            let ratio = obj.get("ratio")?.as_f64()?;
            if ratio.is_finite() && ratio > 0.3 && ratio < 3.5 {
                Some(HostEvent::PipAspectChanged(ratio))
            } else {
                None
            }
        }
        "nav" => {
            let url = obj.get("url")?.as_str()?.to_owned();
            if !policy::is_youtube_page(&url) {
                return None;
            }
            let title = obj
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .chars()
                .take(200)
                .collect();
            Some(HostEvent::NavTitle { url, title })
        }
        "resize" => {
            let edge = obj.get("edge")?.as_str()?;
            Some(HostEvent::Resize(parse_resize_direction(edge)?))
        }
        "shortcut" => {
            let name = obj.get("name")?.as_str()?;
            match name {
                "downloads" | "settings" | "pip" | "reload" => {
                    Some(HostEvent::Shortcut(name.to_owned()))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_helper_messages_only() {
        assert!(matches!(
            parse_helper_message(r#"{"yip":"ready"}"#),
            Some(HostEvent::Ready)
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"drag"}"#),
            Some(HostEvent::Drag)
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"pipMinimize"}"#),
            Some(HostEvent::PipMinimize)
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"pipMaximize"}"#),
            Some(HostEvent::PipMaximize)
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"toggleFullscreen"}"#),
            Some(HostEvent::ToggleFullscreen)
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"playback","playing":true}"#),
            Some(HostEvent::PlaybackChanged { playing: true })
        ));
        assert!(parse_helper_message(r#"{"yip":"playback","playing":"yes"}"#).is_none());
        assert!(matches!(
            parse_helper_message(r#"{"yip":"pipAspect","ratio":0.5625}"#),
            Some(HostEvent::PipAspectChanged(_))
        ));
        assert!(parse_helper_message(r#"{"yip":"pipAspect","ratio":99}"#).is_none());
        assert!(matches!(
            parse_helper_message(r#"{"yip":"resize","edge":"se"}"#),
            Some(HostEvent::Resize(ResizeDirection::SouthEast))
        ));
        assert!(matches!(
            parse_helper_message(r#"{"yip":"nav","url":"https://www.youtube.com/watch?v=1","title":"Hi"}"#),
            Some(HostEvent::NavTitle { .. })
        ));
        assert!(parse_helper_message(r#"{"yip":"nav","url":"https://evil.example/","title":"No"}"#).is_none());
        assert!(parse_helper_message(r#"{"yip":"eval","code":"alert(1)"}"#).is_none());
        assert!(parse_helper_message(r#"{"yip":"shortcut","name":"rm"}"#).is_none());
    }
}
