pub mod downloads;

use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use crate::app_data;
use crate::blocker::BlockingMode;
use crate::browser::{self, policy};
use crate::pip;
use crate::platform;
use crate::shell::{
    apply_theme_mode, exit_pip_internal, mark_window_action, relayout, schedule_relayout_settle,
    set_panel_internal, spawn_filter_refresh, toggle_fullscreen_internal, toggle_pip_internal,
};
use crate::state::{Panel, UiSnapshot, DRAWER_WINDOW_LABEL, WINDOW_LABEL, YOUTUBE_LABEL};
use crate::theme::ThemeMode;
use crate::ManagedState;

#[tauri::command]
pub fn get_state(state: State<'_, ManagedState>) -> UiSnapshot {
    state.snapshot()
}

#[tauri::command]
pub fn nav_back(app: AppHandle) {
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::go_back(&yt);
    }
}

#[tauri::command]
pub fn nav_forward(app: AppHandle) {
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::go_forward(&yt);
    }
}

#[tauri::command]
pub fn nav_reload(app: AppHandle, state: State<'_, ManagedState>) {
    set_panel_internal(&app, &state, None);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.is_loading = true;
    }
    state.emit_state(&app);
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::reload(&yt);
    }
}

#[tauri::command]
pub fn nav_home(app: AppHandle, state: State<'_, ManagedState>) {
    set_panel_internal(&app, &state, None);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.is_loading = true;
    }
    state.set_persistent_status(&app, "Loading YouTube…");
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::go_home(&yt);
    }
}

#[tauri::command]
pub fn set_panel(app: AppHandle, state: State<'_, ManagedState>, panel: Option<String>) {
    let parsed = panel.as_deref().and_then(Panel::from_key);
    set_panel_internal(&app, &state, parsed);
}

#[tauri::command]
pub fn toggle_panel(app: AppHandle, state: State<'_, ManagedState>, panel: String) {
    let Some(target) = Panel::from_key(&panel) else {
        return;
    };
    let drawer_visible = app
        .get_window(DRAWER_WINDOW_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    let (next, force_reopen) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.panel.as_ref() == Some(&target) && drawer_visible {
            (None, false)
        } else if g.panel.as_ref() == Some(&target) {
            (Some(target), true)
        } else {
            (Some(target), false)
        }
    };
    if force_reopen {
        // Recover if the floating window was hidden or buried while `g.panel` stayed set.
        if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
            *state.last_drawer_rect.lock().unwrap_or_else(|e| e.into_inner()) = None;
            crate::shell::position_drawer(&app);
            platform::show_window_top(&drawer_win);
            let _ = drawer_win.set_focus();
        }
        state.emit_state(&app);
        return;
    }
    set_panel_internal(&app, &state, next);
}

#[tauri::command]
pub fn toggle_theme(app: AppHandle, state: State<'_, ManagedState>) {
    let current_dark = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.effective_dark
    };
    let next_mode = if current_dark {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    apply_theme_mode(&app, &state, next_mode);
}

#[tauri::command]
pub fn set_theme_mode(app: AppHandle, state: State<'_, ManagedState>, mode: ThemeMode) {
    apply_theme_mode(&app, &state, mode);
}

#[tauri::command]
pub fn set_blocking_mode(app: AppHandle, state: State<'_, ManagedState>, mode: BlockingMode) {
    state.adblock.set_mode(mode);
    let url = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.current_url.clone()
    };
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::push_ad_mode(&yt, mode);
        browser::inject_cosmetic_css(&yt, mode, &url);
    }
    let msg = match mode {
        BlockingMode::Off => "Ad blocking off",
        BlockingMode::Standard => "Ad blocking · Standard",
        BlockingMode::Aggressive => "Ad blocking · Aggressive",
    };
    state.notify(&app, msg);
}

#[tauri::command]
pub fn refresh_filters(app: AppHandle, state: State<'_, ManagedState>) {
    spawn_filter_refresh(&app, &state, true);
}

#[tauri::command]
pub fn toggle_pip(app: AppHandle, state: State<'_, ManagedState>) {
    toggle_pip_internal(&app, &state);
}

#[tauri::command]
pub fn set_auto_pip(app: AppHandle, state: State<'_, ManagedState>, enabled: bool) {
    pip::save_auto_pip(enabled);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.auto_pip = enabled;
    }
    state.notify(
        &app,
        if enabled {
            "Auto mini player · On"
        } else {
            "Auto mini player · Off"
        },
    );
}

#[tauri::command]
pub fn pip_maximize(app: AppHandle, state: State<'_, ManagedState>) {
    exit_pip_internal(&app, &state, true);
}

#[tauri::command]
pub fn pip_prev_video(app: AppHandle) {
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::prev_video(&yt);
    }
}

#[tauri::command]
pub fn pip_next_video(app: AppHandle) {
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::next_video(&yt);
    }
}

#[tauri::command]
pub fn pip_key(app: AppHandle, key: String) {
    let script = match key.as_str() {
        "ArrowUp" => "window.__yipPipKey?.('ArrowUp')",
        "ArrowDown" => "window.__yipPipKey?.('ArrowDown')",
        "ArrowLeft" => "window.__yipPipKey?.('ArrowLeft')",
        "ArrowRight" => "window.__yipPipKey?.('ArrowRight')",
        "Space" => "window.__yipPipKey?.('Space')",
        _ => return,
    };
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        platform::eval_fast(&yt, script);
    }
}

#[tauri::command]
pub fn start_drag(app: AppHandle, state: State<'_, ManagedState>) {
    mark_window_action(&state);
    if state.inner.lock().unwrap_or_else(|e| e.into_inner()).fullscreen {
        return;
    }
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        platform::start_dragging(&window);
    }
}

#[tauri::command]
pub fn start_resize(app: AppHandle, state: State<'_, ManagedState>, direction: String) {
    mark_window_action(&state);
    if state.inner.lock().unwrap_or_else(|e| e.into_inner()).fullscreen {
        return;
    }
    let Some(dir) = platform::parse_resize_direction(&direction) else {
        return;
    };
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        platform::start_resize_dragging(&window, dir);
    }
}

#[tauri::command]
pub fn toggle_fullscreen(app: AppHandle, state: State<'_, ManagedState>) {
    toggle_fullscreen_internal(&app, &state);
}

#[tauri::command]
pub fn window_minimize(app: AppHandle, state: State<'_, ManagedState>) {
    mark_window_action(&state);
    set_panel_internal(&app, &state, None);
    if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
        platform::hide_window(&drawer_win);
    }
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        let _ = window.minimize();
    }
}

#[tauri::command]
pub fn window_toggle_maximize(app: AppHandle, state: State<'_, ManagedState>) {
    mark_window_action(&state);
    set_panel_internal(&app, &state, None);
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        let is_max = window.is_maximized().unwrap_or(false);
        if is_max {
            // Guard against Win32 remembering a tiny PiP rectangle as `rcNormalPosition`.
            let scale = window.scale_factor().unwrap_or(1.0);
            let min_w = (crate::layout::MIN_NORMAL_W * scale).round() as i32;
            let min_h = (crate::layout::MIN_NORMAL_H * scale).round() as i32;
            if let Some(nr) = platform::get_normal_rect(&window) {
                if (nr.2 - nr.0) < min_w || (nr.3 - nr.1) < min_h {
                    let sane = platform::default_normal_rect(&window, 1280.0, 780.0);
                    platform::set_normal_rect(&window, sane);
                }
            }
            platform::unmaximize_window_sync(&window);
        } else {
            platform::maximize_window_sync(&window);
        }
        {
            let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.maximized = !is_max;
        }
        let _ = window.set_focus();
        relayout(&app, true);
        schedule_relayout_settle(&app);
        state.emit_state(&app);
    }
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle, state: State<'_, ManagedState>) {
    let dir = app_data::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    match platform::open_path(&dir) {
        Ok(()) => state.notify(&app, "Opened app data folder"),
        Err(err) => state.set_persistent_status(&app, format!("Could not open folder · {err}")),
    }
}

#[tauri::command]
pub fn clear_youtube_data(app: AppHandle, state: State<'_, ManagedState>) {
    let Some(yt) = app.get_webview(YOUTUBE_LABEL) else {
        return;
    };
    set_panel_internal(&app, &state, None);
    state.set_persistent_status(&app, "Clearing YouTube data…");

    let handle = app.clone();
    let st = Arc::clone(&state);
    platform::clear_browsing_data(
        &yt,
        Box::new(move |result| {
            let h = handle.clone();
            let s = Arc::clone(&st);
            let _ = handle.run_on_main_thread(move || match result {
                Ok(()) => {
                    {
                        let mut g = s.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.current_url.clear();
                        g.page_title.clear();
                        g.video_playing = false;
                        g.can_go_back = false;
                        g.can_go_forward = false;
                    }
                    if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                        browser::go_home(&yt);
                    }
                    s.notify(&h, "Fresh YouTube session started");
                }
                Err(err) => {
                    s.set_persistent_status(&h, format!("Could not clear data · {err}"));
                }
            });
        }),
    );
}

#[tauri::command]
pub fn open_external_link(app: AppHandle, state: State<'_, ManagedState>) {
    let url = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        match g.panel.take() {
            Some(Panel::ExternalLink(url)) => Some(url),
            other => {
                g.panel = other;
                None
            }
        }
    };
    if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
        platform::hide_window(&drawer_win);
    }
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::set_panel_open(&yt, false);
    }
    state.emit_state_all(&app);
    if let Some(url) = url {
        match platform::open_external(&url) {
            Ok(()) => state.notify(
                &app,
                format!("Opened in browser · {}", policy::display(&url, 48)),
            ),
            Err(err) => state.set_persistent_status(&app, format!("Could not open link · {err}")),
        }
    }
}

#[tauri::command]
pub fn stay_in_app(app: AppHandle, state: State<'_, ManagedState>) {
    set_panel_internal(&app, &state, None);
    state.notify(&app, "Stayed in YIP · link not opened");
}
