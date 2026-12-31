use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::window::Color;
use tauri::{AppHandle, LogicalSize, Manager, Theme};

use crate::blocker;
use crate::browser::{self, policy};
use crate::commands::downloads::maybe_probe_video_sizes;
use crate::download;
use crate::layout;
use crate::pip;
use crate::platform::{self, HostEvent};
use crate::state::{
    AppState, Panel, CHROME_LABEL, DRAWER_LABEL, DRAWER_WINDOW_LABEL, WINDOW_LABEL, YOUTUBE_LABEL,
};
use crate::theme::{self, ThemeMode};
use crate::ManagedState;

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned())
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn mark_window_action(state: &AppState) {
    state
        .last_window_action_ms
        .store(now_epoch_ms(), Ordering::Relaxed);
}

static LAST_CHROME_VISIBLE: AtomicBool = AtomicBool::new(true);

pub fn relayout(app: &AppHandle, force: bool) {
    let Some(window) = app.get_window(WINDOW_LABEL) else {
        return;
    };
    // Prefer native client rect so async window transitions never leave stale child bounds.
    let (pw_client, ph_client) = match platform::get_client_size(&window) {
        Some(sz) => sz,
        None => match window.inner_size() {
            Ok(s) => (s.width, s.height),
            Err(_) => return,
        },
    };
    if pw_client == 0 || ph_client == 0 {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let win_w = pw_client as f64 / scale;
    let win_h = ph_client as f64 / scale;

    let state = app.state::<ManagedState>();
    let (pip_active, pip_aspect, fullscreen, maximized) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (
            g.pip_saved.is_some(),
            g.video_aspect,
            g.fullscreen,
            window.is_maximized().unwrap_or(g.maximized),
        )
    };
    let inset = layout::frame_inset(maximized, fullscreen, pip_active);

    platform::set_pip_window_state(
        pip_active && !fullscreen,
        (layout::PIP_TITLE_BAR_H * scale).round().max(20.0) as u32,
        (layout::MIN_PIP_W * scale).round().max(layout::MIN_PIP_W) as u32,
        pip_aspect,
    );

    let key = (pw_client, ph_client, pip_active, fullscreen, maximized);
    if !force {
        let mut last = state.last_layout.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(key) {
            return;
        }
        *last = Some(key);
    } else {
        *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = Some(key);
    }

    if let Some(chrome) = app.get_webview(CHROME_LABEL) {
        let want_vis = !fullscreen;
        if LAST_CHROME_VISIBLE.swap(want_vis, Ordering::Relaxed) != want_vis || force {
            platform::set_webview_visible(&chrome, want_vis);
        }
        if want_vis {
            let r = layout::chrome_rect(win_w, pip_active, inset);
            let cx = (r.x * scale).round() as i32;
            let cy = (r.y * scale).round() as i32;
            let cw = (r.w * scale).round().max(1.0) as u32;
            let ch = (r.h * scale).round().max(1.0) as u32;
            platform::sync_webview_bounds(&chrome, cx, cy, cw, ch);
        }
    }
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        if fullscreen {
            platform::sync_webview_bounds(&yt, 0, 0, pw_client, ph_client);
        } else {
            let r = layout::youtube_rect(win_w, win_h, pip_active, inset);
            let px = (r.x * scale).round() as i32;
            let py = (r.y * scale).round() as i32;
            let pw = (r.w * scale)
                .round()
                .max(1.0)
                .min(pw_client.saturating_sub(px.max(0) as u32).max(1) as f64)
                as u32;
            let ph = (r.h * scale)
                .round()
                .max(1.0)
                .min(ph_client.saturating_sub(py.max(0) as u32).max(1) as f64)
                as u32;
            platform::sync_webview_bounds(&yt, px, py, pw, ph);
        }
    }
}

pub fn schedule_relayout_settle(app: &AppHandle) {
    schedule_relayout_settle_internal(app, false);
}

/// Like `schedule_relayout_settle`, but forces WebView2 surface repairs while a PiP exit into
/// a maximized window settles (hard compositor rebuild at ~180ms, redraw checks afterward).
pub fn schedule_relayout_settle_repair(app: &AppHandle) {
    schedule_relayout_settle_internal(app, true);
}

fn schedule_relayout_settle_internal(app: &AppHandle, repair_surface: bool) {
    let state = app.state::<ManagedState>();
    let gen = state.relayout_gen.fetch_add(1, Ordering::Relaxed) + 1;
    let handle = app.clone();
    let _ = std::thread::Builder::new()
        .name("yip-relayout-settle".into())
        .spawn(move || {
            let delays = [40u64, 100, 180, 300, 480, 700, 950];
            for (idx, delay) in delays.iter().enumerate() {
                std::thread::sleep(Duration::from_millis(*delay));
                let is_last = idx + 1 == delays.len();
                let h = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    let st = h.state::<ManagedState>();
                    if st.relayout_gen.load(Ordering::Relaxed) != gen {
                        return;
                    }
                    relayout(&h, true);
                    if repair_surface && matches!(idx, 1 | 2 | 4 | 6) {
                        if let (Some(window), Some(yt)) =
                            (h.get_window(WINDOW_LABEL), h.get_webview(YOUTUBE_LABEL))
                        {
                            if let Some((pw_client, ph_client)) = platform::get_client_size(&window)
                            {
                                let scale = window.scale_factor().unwrap_or(1.0);
                                let inset = layout::frame_inset(
                                    window.is_maximized().unwrap_or(false),
                                    false,
                                    false,
                                );
                                let rect = layout::youtube_rect(
                                    pw_client as f64 / scale,
                                    ph_client as f64 / scale,
                                    false,
                                    inset,
                                );
                                let px = (rect.x * scale).round() as i32;
                                let py = (rect.y * scale).round() as i32;
                                let pw = (rect.w * scale).round().max(1.0) as u32;
                                let ph = (rect.h * scale).round().max(1.0) as u32;
                                if idx == 1 {
                                    // Separate hide+shrink (100ms) from show+expand (180ms) across
                                    // Chromium's IPC loop so WebView2 rebuilds the DComp surface.
                                    platform::set_webview_hidden_bounce(&yt, px, py, pw, ph);
                                } else {
                                    platform::settle_webview_surface(
                                        &yt,
                                        px,
                                        py,
                                        pw,
                                        ph,
                                        false,
                                    );
                                    if idx == 2 {
                                        let _ = yt.set_focus();
                                    }
                                }
                            }
                        }
                    }
                    if is_last {
                        if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                            platform::set_webview_visible(&yt, true);
                            platform::eval_fast(&yt, "window.dispatchEvent(new Event('resize'))");
                        }
                    }
                });
            }
        });
}

pub fn finish_initial_loading(app: &AppHandle, state: &Arc<AppState>) {
    let was_initial = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.initial_loading {
            g.initial_loading = false;
            clear_loading_status(&mut g);
            true
        } else {
            false
        }
    };
    if was_initial {
        state.emit_state(app);
    }
}

pub fn clear_loading_status(g: &mut crate::state::InnerState) -> bool {
    if matches!(
        g.status.as_str(),
        "Loading YouTube…" | "Starting…" | "Loading YouTube sign-in…"
    ) {
        g.status.clear();
        true
    } else {
        false
    }
}

pub fn position_drawer(app: &AppHandle) {
    let (Some(main), Some(drawer_win)) = (
        app.get_window(WINDOW_LABEL),
        app.get_window(DRAWER_WINDOW_LABEL),
    ) else {
        return;
    };
    let (Ok(origin), Ok(size)) = (main.inner_position(), main.inner_size()) else {
        return;
    };
    let scale = main.scale_factor().unwrap_or(1.0);
    let r = layout::drawer_rect(
        origin.x as f64 / scale,
        origin.y as f64 / scale,
        size.width as f64 / scale,
        size.height as f64 / scale,
    );
    let rect = (
        (r.x * scale).round() as i32,
        (r.y * scale).round() as i32,
        (r.w * scale).round().max(1.0) as i32,
        (r.h * scale).round().max(1.0) as i32,
    );
    let state = app.state::<ManagedState>();
    {
        let mut last = state.last_drawer_rect.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(rect) {
            return;
        }
        *last = Some(rect);
    }
    platform::set_window_rect_fast(&drawer_win, rect.0, rect.1, rect.2, rect.3);
}

pub fn sync_window_flags(app: &AppHandle) {
    let state = app.state::<ManagedState>();
    let (maximized, panel_open) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.maximized, g.panel.is_some())
    };
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::push_window_flags(&yt, maximized, panel_open);
    }
}

pub fn sync_page_flags(app: &AppHandle) {
    let state = app.state::<ManagedState>();
    let (maximized, panel_open, pip_active) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.maximized, g.panel.is_some(), g.pip_saved.is_some())
    };
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::push_page_state(&yt, maximized, panel_open, pip_active);
    }
}

pub fn set_panel_internal(app: &AppHandle, state: &Arc<AppState>, panel: Option<Panel>) {
    mark_window_action(state);
    let (changed, now_open, is_downloads) = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if (g.pip_saved.is_some() || g.fullscreen) && panel.is_some() {
            return;
        }
        let open = panel.is_some();
        let is_dl = panel == Some(Panel::Downloads);
        if g.panel == panel {
            (false, open, is_dl)
        } else {
            g.panel = panel;
            (true, open, is_dl)
        }
    };
    if changed {
        if now_open {
            // Emit before showing so the warm drawer swaps content without flashing stale UI.
            state.emit_state(app);
            if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
                *state.last_drawer_rect.lock().unwrap_or_else(|e| e.into_inner()) = None;
                position_drawer(app);
                platform::show_window_top(&drawer_win);
                let _ = drawer_win.set_focus();
            }
            if is_downloads {
                maybe_probe_video_sizes(app, state, false);
            }
        } else {
            if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
                platform::hide_window(&drawer_win);
            }
            state.emit_state_all(app);
        }
        if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
            browser::set_panel_open(&yt, now_open);
        }
    }
}

pub fn apply_theme_mode(app: &AppHandle, state: &Arc<AppState>, mode: ThemeMode) {
    // Apply window theme BEFORE reading `window.theme()` so switching from Light/Dark
    // back to System resolves the actual OS theme instead of the stale forced value.
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        let _ = window.set_theme(mode.to_tauri_theme());
    }
    let system_dark = app
        .get_window(WINDOW_LABEL)
        .and_then(|w| w.theme().ok())
        .map(|t| matches!(t, Theme::Dark))
        .unwrap_or(true);
    let dark = mode.resolve_dark(system_dark);

    theme::save_theme(mode);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.theme_mode = mode;
        g.effective_dark = dark;
    }

    let (r, g, b) = theme::page_bg_rgb(dark);
    let in_pip = {
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pip_saved
            .is_some()
    };
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        if !in_pip {
            let _ = window.set_background_color(Some(Color(r, g, b, 255)));
        }
    }
    if let Some(chrome) = app.get_webview(CHROME_LABEL) {
        let _ = chrome.set_background_color(Some(Color(r, g, b, 255)));
    }
    if let Some(drawer) = app.get_webview(DRAWER_LABEL) {
        let _ = drawer.set_background_color(Some(Color(r, g, b, 255)));
    }
    if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
        let _ = drawer_win.set_theme(mode.to_tauri_theme());
        platform::style_floating_panel(&drawer_win, theme::border_rgb(dark));
    }
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        browser::apply_theme(&yt, dark);
        if in_pip {
            let _ = yt.set_background_color(Some(Color(0, 0, 0, 255)));
        }
    }
    state.emit_state_all(app);
}

pub fn exit_pip_internal(app: &AppHandle, state: &Arc<AppState>, maximize: bool) {
    mark_window_action(state);
    let Some(window) = app.get_window(WINDOW_LABEL) else {
        return;
    };
    let (saved, dark) = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.pip_saved.take(), g.effective_dark)
    };
    let Some(saved) = saved else {
        return;
    };
    *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
    platform::set_pip_window_state(false, 28, 240, pip::DEFAULT_ASPECT);
    let (r, g, b) = theme::page_bg_rgb(dark);
    let _ = window.set_background_color(Some(Color(r, g, b, 255)));

    let app_done = app.clone();
    let st_done = Arc::clone(state);
    let finish = Box::new(move || {
        let h = app_done.clone();
        let s = Arc::clone(&st_done);
        let _ = app_done.run_on_main_thread(move || {
            let Some(window) = h.get_window(WINDOW_LABEL) else {
                return;
            };
            if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                browser::apply_theme(&yt, dark);
                platform::set_webview_visible(&yt, true);
            }
            let _ = window.set_min_size(Some(LogicalSize::new(
                layout::MIN_NORMAL_W,
                layout::MIN_NORMAL_H,
            )));
            if maximize || saved.maximized {
                let _ = window.set_always_on_top(false);
                platform::set_window_corners(&window, false);
                platform::maximize_window_sync(&window);
                let scale = window.scale_factor().unwrap_or(1.0);
                let min_w = (layout::MIN_NORMAL_W * scale).round() as i32;
                let min_h = (layout::MIN_NORMAL_H * scale).round() as i32;
                let restore_rect = saved
                    .normal_rect
                    .filter(|r| (r.2 - r.0) >= min_w && (r.3 - r.1) >= min_h)
                    .unwrap_or_else(|| platform::default_normal_rect(&window, 1280.0, 780.0));
                platform::set_normal_rect(&window, restore_rect);
                let mut g = s.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.maximized = true;
            } else if let (Some(pos), Some(size)) = (saved.position, saved.size) {
                platform::set_pip_transition(
                    &window,
                    pos.x,
                    pos.y,
                    size.width.max(1) as i32,
                    size.height.max(1) as i32,
                    false,
                    false,
                    true,
                );
            } else {
                let _ = window.set_always_on_top(false);
                platform::set_window_corners(&window, false);
            }
            relayout(&h, true);
            if let (Some(yt), Some((pw_client, ph_client))) = (
                h.get_webview(YOUTUBE_LABEL),
                platform::get_client_size(&window),
            ) {
                let scale = window.scale_factor().unwrap_or(1.0);
                let inset = layout::frame_inset(
                    window.is_maximized().unwrap_or(maximize || saved.maximized),
                    false,
                    false,
                );
                let rect = layout::youtube_rect(
                    pw_client as f64 / scale,
                    ph_client as f64 / scale,
                    false,
                    inset,
                );
                let px = (rect.x * scale).round() as i32;
                let py = (rect.y * scale).round() as i32;
                let pw = (rect.w * scale).round().max(1.0) as u32;
                let ph = (rect.h * scale).round().max(1.0) as u32;
                platform::reset_webview_surface(&yt, px, py, pw, ph, (r, g, b));
            }
            schedule_relayout_settle_repair(&h);
            sync_window_flags(&h);
            if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                platform::eval_fast(&yt, "window.__yipFinishPip?.(false)");
                let _ = yt.set_focus();
            }
            s.notify(&h, "Back to the full window");
        });
    });

    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        platform::eval_then(&yt, "window.__yipPreparePip?.(false)", finish);
    } else {
        finish();
    }
}

pub fn enter_pip_internal(app: &AppHandle, state: &Arc<AppState>, steal_focus: bool) {
    mark_window_action(state);
    let Some(window) = app.get_window(WINDOW_LABEL) else {
        return;
    };
    let (already_pip, is_fs) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.pip_saved.is_some(), g.fullscreen)
    };
    if already_pip {
        return;
    }
    if is_fs {
        exit_fullscreen_internal(app, state, true);
    }

    let on_video = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        policy::is_video_url(&g.current_url)
    };
    if !on_video {
        if steal_focus {
            state.notify(app, "Open a YouTube video first");
        }
        return;
    }

    let saved = pip::remember(&window);
    *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.panel = None;
        g.maximized = false;
        g.initial_loading = false;
        g.pip_saved = Some(saved);
    }
    if let Some(drawer_win) = app.get_window(DRAWER_WINDOW_LABEL) {
        platform::hide_window(&drawer_win);
    }

    let app_done = app.clone();
    let st_done = Arc::clone(state);
    let finish = Box::new(move || {
        let h = app_done.clone();
        let s = Arc::clone(&st_done);
        let _ = app_done.run_on_main_thread(move || {
            let Some(window) = h.get_window(WINDOW_LABEL) else {
                return;
            };
            let still_pip = {
                s.inner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .pip_saved
                    .is_some()
            };
            if !still_pip {
                return;
            }
            if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                browser::set_panel_open(&yt, false);
                platform::set_webview_visible(&yt, true);
                let _ = yt.set_background_color(Some(Color(0, 0, 0, 255)));
            }
            let _ = window.set_background_color(Some(Color(15, 15, 15, 255)));
            if saved.maximized {
                platform::unmaximize_window_sync(&window);
            }
            let aspect = {
                let mut g = s.inner.lock().unwrap_or_else(|e| e.into_inner());
                if g.current_url.contains("/shorts/") && g.video_aspect > 0.9 {
                    g.video_aspect = 9.0 / 16.0;
                }
                g.video_aspect
            };
            let scale = window.scale_factor().unwrap_or(1.0);
            let (px, py, pw, ph) = pip::target_physical_rect(&window, aspect);
            let _ = window.set_min_size(Some(LogicalSize::new(layout::MIN_PIP_W, layout::MIN_PIP_H)));
            platform::set_pip_window_state(
                true,
                (layout::PIP_TITLE_BAR_H * scale).round().max(20.0) as u32,
                (layout::MIN_PIP_W * scale).round().max(layout::MIN_PIP_W) as u32,
                aspect,
            );
            platform::set_pip_transition(&window, px, py, pw, ph, true, true, true);
            relayout(&h, true);
            schedule_relayout_settle(&h);
            sync_window_flags(&h);
            if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                platform::eval_fast(&yt, "window.__yipFinishPip?.(true)");
                if steal_focus {
                    let _ = yt.set_focus();
                }
            }
            s.emit_state_all(&h);
        });
    });

    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        platform::eval_then(&yt, "window.__yipPreparePip?.(true)", finish);
    } else {
        finish();
    }
}

pub fn enter_fullscreen_internal(app: &AppHandle, state: &Arc<AppState>) {
    mark_window_action(state);
    let (already_fs, in_pip) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.fullscreen, g.pip_saved.is_some())
    };
    if already_fs {
        return;
    }
    if in_pip {
        exit_pip_internal(app, state, false);
    }
    set_panel_internal(app, state, None);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.fullscreen = true;
    }
    *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        let _ = window.set_always_on_top(false);
        platform::set_pip_window_state(false, 28, 220, pip::DEFAULT_ASPECT);
        platform::set_borderless_fullscreen(&window, true);
    }
    relayout(app, true);
    schedule_relayout_settle(app);
    if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
        platform::set_webview_visible(&yt, true);
        let _ = yt.set_focus();
    }
}

pub fn exit_fullscreen_internal(app: &AppHandle, state: &Arc<AppState>, exit_dom_fs: bool) {
    mark_window_action(state);
    let was_fs = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let prev = g.fullscreen;
        g.fullscreen = false;
        prev
    };
    if !was_fs {
        return;
    }
    *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if exit_dom_fs {
        if let Some(yt) = app.get_webview(YOUTUBE_LABEL) {
            platform::eval_fast(
                &yt,
                "if (document.fullscreenElement) document.exitFullscreen?.().catch(() => {});",
            );
        }
    }
    if let Some(window) = app.get_window(WINDOW_LABEL) {
        platform::set_borderless_fullscreen(&window, false);
        let max = window.is_maximized().unwrap_or(false);
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.maximized = max;
    }
    relayout(app, true);
    schedule_relayout_settle(app);
    sync_page_flags(app);
    state.emit_state(app);
}

pub fn toggle_fullscreen_internal(app: &AppHandle, state: &Arc<AppState>) {
    let is_fs = {
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fullscreen
    };
    if is_fs {
        exit_fullscreen_internal(app, state, true);
    } else {
        enter_fullscreen_internal(app, state);
    }
}

pub fn toggle_pip_internal(app: &AppHandle, state: &Arc<AppState>) {
    let already_pip = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.pip_saved.is_some()
    };
    if already_pip {
        exit_pip_internal(app, state, false);
    } else {
        enter_pip_internal(app, state, true);
    }
}

pub fn spawn_filter_refresh(app: &AppHandle, state: &Arc<AppState>, force: bool) {
    let handle = app.clone();
    let st = Arc::clone(state);
    let prog_handle = app.clone();
    let prog_state = Arc::clone(state);
    let handle_start = app.clone();
    let st_start = Arc::clone(state);
    blocker::spawn_filter_loader(
        Arc::clone(&state.adblock),
        force,
        move || {
            prog_state.emit_state(&prog_handle);
        },
        move |result| {
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                if let Ok(prepared) = result {
                    blocker::install_engine(prepared);
                    let url = {
                        let g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.current_url.clone()
                    };
                    if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                        browser::inject_cosmetic_css(&yt, st.adblock.mode(), &url);
                    }
                }
                st.emit_state(&h);
            });
        },
    );
    st_start.emit_state(&handle_start);
}

pub fn handle_host_event(app: &AppHandle, state: &Arc<AppState>, event: HostEvent) {
    match event {
        HostEvent::Ready => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                let (dark, url) = {
                    let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    clear_loading_status(&mut g);
                    g.is_loading = false;
                    (g.effective_dark, g.current_url.clone())
                };
                if let Some(yt) = handle.get_webview(YOUTUBE_LABEL) {
                    let mode = st.adblock.mode();
                    browser::push_ad_mode(&yt, mode);
                    browser::inject_cosmetic_css(&yt, mode, &url);
                    browser::apply_theme(&yt, dark);
                }
                finish_initial_loading(&handle, &st);
                sync_page_flags(&handle);
                st.emit_state(&handle);
            });
        }
        HostEvent::LoadingChanged {
            loading,
            success,
            url,
        } => {
            let is_http = url.starts_with("http://") || url.starts_with("https://");
            let should_retry = {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.is_loading = loading;
                if is_http && !loading {
                    clear_loading_status(&mut g);
                }
                g.initial_loading && !loading && (!success || !is_http)
            };
            if should_retry {
                let tries = state.startup_retries.fetch_add(1, Ordering::Relaxed);
                let backoff_ms = match tries {
                    0 => Some(500u64),
                    1 => Some(1500),
                    2 => Some(3000),
                    _ => None,
                };
                if let Some(delay) = backoff_ms {
                    let h = app.clone();
                    let _ = std::thread::Builder::new()
                        .name("yip-startup-retry".into())
                        .spawn(move || {
                            std::thread::sleep(Duration::from_millis(delay));
                            let h2 = h.clone();
                            let _ = h.run_on_main_thread(move || {
                                if let Some(yt) = h2.get_webview(YOUTUBE_LABEL) {
                                    browser::go_home(&yt);
                                }
                            });
                        });
                    state.emit_state(app);
                    return;
                }
            }
            if !loading && is_http {
                let h = app.clone();
                let s = Arc::clone(state);
                let _ = app.run_on_main_thread(move || {
                    let was_initial = s.inner.lock().unwrap_or_else(|e| e.into_inner()).initial_loading;
                    finish_initial_loading(&h, &s);
                    if was_initial {
                        if let (Some(win), Some(yt)) =
                            (h.get_window(WINDOW_LABEL), h.get_webview(YOUTUBE_LABEL))
                        {
                            if let Some((pw_client, ph_client)) = platform::get_client_size(&win) {
                                let scale = win.scale_factor().unwrap_or(1.0);
                                let inset = layout::frame_inset(
                                    win.is_maximized().unwrap_or(false),
                                    false,
                                    false,
                                );
                                let r = layout::youtube_rect(
                                    pw_client as f64 / scale,
                                    ph_client as f64 / scale,
                                    false,
                                    inset,
                                );
                                platform::settle_webview_surface(
                                    &yt,
                                    (r.x * scale).round() as i32,
                                    (r.y * scale).round() as i32,
                                    (r.w * scale).round().max(1.0) as u32,
                                    (r.h * scale).round().max(1.0) as u32,
                                    false,
                                );
                            }
                        }
                    }
                });
            } else {
                state.emit_state(app);
            }
        }
        HostEvent::UrlChanged(url) => {
            let clear_loading = url.starts_with("http://") || url.starts_with("https://");
            let (should_exit_pip, dl_open, resize_pip_to) = {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                let prev_aspect = g.video_aspect;
                if download::video_id(&g.current_url) != download::video_id(&url) {
                    g.page_title.clear();
                    g.video_playing = false;
                    g.video_aspect = if url.contains("/shorts/") {
                        9.0 / 16.0
                    } else {
                        pip::DEFAULT_ASPECT
                    };
                }
                if !policy::is_video_url(&url) {
                    g.video_playing = false;
                }
                g.current_url = url.clone();
                if clear_loading {
                    clear_loading_status(&mut g);
                }
                let exit = g.pip_saved.is_some()
                    && policy::is_youtube_page(&url)
                    && !policy::is_video_url(&url);
                let resize_to = if g.pip_saved.is_some()
                    && !exit
                    && (g.video_aspect - prev_aspect).abs() >= 0.03
                {
                    Some(g.video_aspect)
                } else {
                    None
                };
                (exit, g.panel == Some(Panel::Downloads), resize_to)
            };
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                if should_exit_pip {
                    exit_pip_internal(&handle, &st, false);
                } else if let Some(aspect) = resize_pip_to {
                    resize_pip_window(&handle, &st, aspect);
                }
                if let Some(yt) = handle.get_webview(YOUTUBE_LABEL) {
                    let mode = st.adblock.mode();
                    browser::push_ad_mode(&yt, mode);
                    browser::inject_cosmetic_css(&yt, mode, &url);
                }
                st.emit_state(&handle);
                if dl_open {
                    maybe_probe_video_sizes(&handle, &st, false);
                }
            });
        }
        HostEvent::NavTitle { url, title } => {
            let (changed, dl_probe, resize_pip_to) = {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                let cleared = clear_loading_status(&mut g);
                let vid_changed = download::video_id(&g.current_url) != download::video_id(&url);
                let prev_aspect = g.video_aspect;
                let is_video = policy::is_video_url(&url);
                let cleared_playing = if !is_video && g.video_playing {
                    g.video_playing = false;
                    true
                } else {
                    false
                };
                if vid_changed {
                    if title.is_empty() {
                        g.page_title.clear();
                    }
                    g.video_aspect = if url.contains("/shorts/") {
                        9.0 / 16.0
                    } else {
                        pip::DEFAULT_ASPECT
                    };
                }
                let c = cleared || cleared_playing || g.current_url != url || g.page_title != title;
                g.current_url = url.clone();
                if !title.is_empty() {
                    g.page_title = title;
                }
                let probe = vid_changed && g.panel == Some(Panel::Downloads) && g.auto_fetch_sizes;
                let resize_to = if g.pip_saved.is_some()
                    && is_video
                    && (g.video_aspect - prev_aspect).abs() >= 0.03
                {
                    Some(g.video_aspect)
                } else {
                    None
                };
                (c, probe, resize_to)
            };
            if changed {
                state.emit_state(app);
            }
            if let Some(aspect) = resize_pip_to {
                let handle = app.clone();
                let st = Arc::clone(state);
                let _ = app.run_on_main_thread(move || {
                    resize_pip_window(&handle, &st, aspect);
                });
            }
            if dl_probe {
                let handle = app.clone();
                let st = Arc::clone(state);
                let _ = app.run_on_main_thread(move || {
                    maybe_probe_video_sizes(&handle, &st, false);
                });
            }
        }
        HostEvent::PipAspectChanged(ratio) => {
            let clamped = pip::clamp_aspect(ratio);
            let resize_pip = {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                let diff = (g.video_aspect - clamped).abs();
                if diff < 0.03 {
                    false
                } else {
                    g.video_aspect = clamped;
                    g.pip_saved.is_some()
                }
            };
            if resize_pip {
                let handle = app.clone();
                let st = Arc::clone(state);
                let _ = app.run_on_main_thread(move || {
                    resize_pip_window(&handle, &st, clamped);
                });
            }
        }
        HostEvent::FullscreenChanged(active) => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                if active {
                    enter_fullscreen_internal(&handle, &st);
                } else {
                    exit_fullscreen_internal(&handle, &st, false);
                }
            });
        }
        HostEvent::ToggleFullscreen => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                toggle_fullscreen_internal(&handle, &st);
            });
        }
        HostEvent::PlaybackChanged { playing } => {
            let changed = {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                let next = playing && policy::is_video_url(&g.current_url);
                if g.video_playing != next {
                    g.video_playing = next;
                    true
                } else {
                    false
                }
            };
            if changed {
                state.emit_state(app);
            }
        }
        HostEvent::HistoryChanged {
            can_go_back,
            can_go_forward,
        } => {
            {
                let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.can_go_back = can_go_back;
                g.can_go_forward = can_go_forward;
            }
            state.emit_state(app);
        }
        HostEvent::BlockedCountChanged => {
            state.emit_state(app);
        }
        HostEvent::RendererFailed => {
            let h = app.clone();
            let s = Arc::clone(state);
            let _ = std::thread::Builder::new()
                .name("yip-renderer-recover".into())
                .spawn(move || {
                    std::thread::sleep(Duration::from_millis(350));
                    let h2 = h.clone();
                    let s2 = Arc::clone(&s);
                    let _ = h.run_on_main_thread(move || {
                        if let Some(yt) = h2.get_webview(YOUTUBE_LABEL) {
                            let url = yt.url().map(|u| u.to_string()).unwrap_or_default();
                            if url.starts_with("http://") || url.starts_with("https://") {
                                browser::reload(&yt);
                            } else {
                                browser::go_home(&yt);
                            }
                            s2.notify(&h2, "Recovered YouTube view");
                        }
                    });
                });
        }
        HostEvent::Drag => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                if st.inner.lock().unwrap_or_else(|e| e.into_inner()).fullscreen {
                    return;
                }
                if let Some(window) = handle.get_window(WINDOW_LABEL) {
                    platform::start_dragging(&window);
                }
            });
        }
        HostEvent::Resize(direction) => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                if st.inner.lock().unwrap_or_else(|e| e.into_inner()).fullscreen {
                    return;
                }
                if let Some(window) = handle.get_window(WINDOW_LABEL) {
                    platform::start_resize_dragging(&window, direction);
                }
            });
        }
        HostEvent::ClosePanel => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                set_panel_internal(&handle, &st, None);
            });
        }
        HostEvent::PipExit => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                exit_pip_internal(&handle, &st, false);
            });
        }
        HostEvent::PipMinimize => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(window) = handle.get_window(WINDOW_LABEL) {
                    let _ = window.minimize();
                }
            });
        }
        HostEvent::PipMaximize => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || {
                exit_pip_internal(&handle, &st, true);
            });
        }
        HostEvent::Shortcut(name) => {
            let handle = app.clone();
            let st = Arc::clone(state);
            let _ = app.run_on_main_thread(move || match name.as_str() {
                "downloads" => toggle_shortcut_panel(&handle, &st, Panel::Downloads),
                "settings" => toggle_shortcut_panel(&handle, &st, Panel::Settings),
                "pip" => toggle_pip_internal(&handle, &st),
                "reload" => {
                    if let Some(yt) = handle.get_webview(YOUTUBE_LABEL) {
                        browser::reload(&yt);
                    }
                }
                _ => {}
            });
        }
    }
}

fn resize_pip_window(app: &AppHandle, state: &Arc<AppState>, aspect: f64) {
    if platform::is_in_sizemove() {
        return;
    }
    let still_pip = {
        state
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pip_saved
            .is_some()
    };
    if !still_pip {
        return;
    }
    let Some(window) = app.get_window(WINDOW_LABEL) else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let (px, py, pw, ph) = pip::resize_anchored_rect(&window, aspect);
    platform::set_pip_window_state(
        true,
        (layout::PIP_TITLE_BAR_H * scale).round().max(20.0) as u32,
        (layout::MIN_PIP_W * scale).round().max(layout::MIN_PIP_W) as u32,
        aspect,
    );
    *state.last_layout.lock().unwrap_or_else(|e| e.into_inner()) = None;
    platform::set_pip_transition(&window, px, py, pw, ph, true, true, false);
    relayout(app, true);
}

fn toggle_shortcut_panel(app: &AppHandle, state: &Arc<AppState>, target: Panel) {
    let next = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.panel.as_ref() == Some(&target) {
            None
        } else {
            Some(target)
        }
    };
    set_panel_internal(app, state, next);
}
