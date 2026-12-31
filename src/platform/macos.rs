//! macOS platform adapter (ready for future expansion).
//!
//! Planned native hooks:
//! - Ad blocking: compile `adblock-rust` rules into `WKContentRuleList` via
//!   `WKContentRuleListStore` and attach to `WKUserContentController`.
//! - Helper messages: register `WKScriptMessageHandler` named `"yip"` so
//!   `assets/js/youtube-helper.js` connects automatically.
//! - Back/Forward: call `[wkWebView goBack]` / `[wkWebView goForward]`.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use tauri::{Webview, Window};
use tauri_runtime::ResizeDirection;

use super::HostEvent;
use crate::blocker::AdblockState;

pub fn remove_window_border(_window: &Window) -> bool {
    false
}

pub fn style_floating_panel(_window: &Window, _border_rgb: (u8, u8, u8)) {}

pub fn set_window_corners(_window: &Window, _rounded_small: bool) {}

pub fn install_pip_resize_hook(_window: &Window) {}

pub fn set_pip_window_state(_active: bool, _bar_h_px: u32, _min_w_px: u32, _aspect: f64) {}

pub fn set_borderless_fullscreen(window: &Window, enable: bool) {
    let _ = window.set_fullscreen(enable);
}

pub fn is_in_sizemove() -> bool {
    false
}

pub fn set_pip_transition(
    window: &Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    topmost: bool,
    _rounded_small: bool,
    _frame_changed: bool,
) {
    let _ = window.set_always_on_top(topmost);
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = window.set_size(tauri::PhysicalSize::new(w.max(1) as u32, h.max(1) as u32));
}

pub fn start_resize_dragging(window: &Window, direction: ResizeDirection) {
    let _ = window.start_resize_dragging(direction);
}

pub fn start_dragging(window: &Window) {
    let _ = window.start_dragging();
}

pub fn set_webview_visible(_webview: &Webview, _visible: bool) {}

pub fn set_window_rect_fast(window: &Window, x: i32, y: i32, w: i32, h: i32) {
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = window.set_size(tauri::PhysicalSize::new(w.max(1) as u32, h.max(1) as u32));
}

pub fn eval_fast(webview: &Webview, script: &'static str) {
    let _ = webview.eval(script);
}

pub fn eval_then(webview: &Webview, script: &'static str, on_done: Box<dyn FnOnce() + Send>) {
    let _ = webview.eval(script);
    on_done();
}

pub fn get_client_size(window: &Window) -> Option<(u32, u32)> {
    window.inner_size().ok().map(|s| (s.width, s.height))
}

pub fn sync_webview_bounds(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    let _ = webview.set_bounds(tauri::Rect {
        position: tauri::PhysicalPosition::new(x, y).into(),
        size: tauri::PhysicalSize::new(w.max(1), h.max(1)).into(),
    });
}

pub fn get_normal_rect(_window: &Window) -> Option<(i32, i32, i32, i32)> {
    None
}

pub fn set_normal_rect(_window: &Window, _rect: (i32, i32, i32, i32)) {}

pub fn default_normal_rect(_window: &Window, logical_w: f64, logical_h: f64) -> (i32, i32, i32, i32) {
    (0, 0, logical_w as i32, logical_h as i32)
}

pub fn should_suppress_autopip(_window: &Window) -> bool {
    true
}

pub fn hide_window(window: &Window) {
    let _ = window.hide();
}

pub fn show_window_top(window: &Window) {
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn maximize_window_sync(window: &Window) {
    let _ = window.maximize();
}

pub fn unmaximize_window_sync(window: &Window) {
    let _ = window.unmaximize();
}

pub fn reset_webview_surface(
    webview: &Webview,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    _bg: (u8, u8, u8),
) {
    sync_webview_bounds(webview, x, y, w, h);
}

pub fn settle_webview_surface(webview: &Webview, x: i32, y: i32, w: u32, h: u32, _hard: bool) {
    sync_webview_bounds(webview, x, y, w, h);
}

pub fn set_webview_hidden_bounce(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    sync_webview_bounds(webview, x, y, w, h);
}

pub fn attach_browser_hooks(
    webview: &Webview,
    _adblock: Arc<AdblockState>,
    _on_event: Arc<dyn Fn(HostEvent) + Send + Sync>,
    initial_url: Option<&'static str>,
    _initial_dark: bool,
) {
    // Future: attach WKContentRuleList + WKScriptMessageHandler("yip").
    if let Some(url) = initial_url {
        if let Ok(parsed) = url.parse() {
            let _ = webview.navigate(parsed);
        }
    }
}

pub fn clear_browsing_data(webview: &Webview, on_done: Box<dyn FnOnce(Result<(), String>) + Send>) {
    let res = webview.clear_all_browsing_data().map_err(|e| e.to_string());
    on_done(res);
}

pub fn set_preferred_color_scheme(_webview: &Webview, _dark: bool) {}

pub fn go_back(webview: &Webview) {
    let _ = webview.eval("history.back()");
}

pub fn go_forward(webview: &Webview) {
    let _ = webview.eval("history.forward()");
}

pub fn open_path(path: &Path) -> Result<(), String> {
    Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn reveal_path(path: &Path) -> Result<(), String> {
    Command::new("open")
        .args(["-R"])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn open_external(url: &str) -> Result<(), String> {
    Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
