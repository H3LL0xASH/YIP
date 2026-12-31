use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use tauri::webview::{NewWindowResponse, PageLoadEvent, PermissionResponse, WebviewBuilder};
use tauri::window::{Color, WindowBuilder};
use tauri::{App, LogicalPosition, LogicalSize, Manager, Theme, WebviewUrl, WindowEvent};

use crate::app_data;
use crate::browser::{self, policy::{self, Destination}};
use crate::commands::downloads::maybe_probe_video_sizes;
use crate::download;
use crate::layout;
use crate::platform;
use crate::shell::{
    clear_loading_status, enter_pip_internal, finish_initial_loading, handle_host_event,
    now_epoch_ms, position_drawer, relayout, schedule_relayout_settle, set_panel_internal,
    spawn_filter_refresh, sync_page_flags, sync_window_flags,
};
use crate::state::{
    AppState, Panel, CHROME_LABEL, DRAWER_LABEL, DRAWER_WINDOW_LABEL, WINDOW_LABEL, YOUTUBE_LABEL,
};
use crate::theme::{self, ThemeMode};

pub fn setup_app(app: &mut App, state: Arc<AppState>) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let theme_mode = { state.inner.lock().unwrap_or_else(|e| e.into_inner()).theme_mode };

    let window = WindowBuilder::new(app, WINDOW_LABEL)
        .title("YIP")
        .inner_size(1280.0, 780.0)
        .min_inner_size(layout::MIN_NORMAL_W, layout::MIN_NORMAL_H)
        .decorations(false)
        .resizable(true)
        .shadow(false)
        .center()
        .theme(theme_mode.to_tauri_theme())
        .build()?;

    let system_dark = window
        .theme()
        .map(|t| matches!(t, Theme::Dark))
        .unwrap_or(true);
    let effective_dark = theme_mode.resolve_dark(system_dark);
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.effective_dark = effective_dark;
        g.maximized = window.is_maximized().unwrap_or(false);
    }

    let _ = platform::remove_window_border(&window);
    platform::install_pip_resize_hook(&window);

    let (r, g, b) = theme::page_bg_rgb(effective_dark);
    let bg_color = Color(r, g, b, 255);
    let _ = window.set_background_color(Some(bg_color));
    let data_dir = app_data::webview_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);

    let phys = window.inner_size()?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let win_w = phys.width as f64 / scale;
    let win_h = phys.height as f64 / scale;
    let chrome_bounds = layout::chrome_rect(win_w, false, layout::NORMAL_BORDER);
    let yt_bounds = layout::youtube_rect(win_w, win_h, false, layout::NORMAL_BORDER);

    #[allow(unused_mut)]
    let mut chrome_builder =
        WebviewBuilder::new(CHROME_LABEL, WebviewUrl::App("index.html?view=chrome".into()))
            .background_color(bg_color)
            .data_directory(data_dir.clone())
            .additional_browser_args(platform::WEBVIEW_BROWSER_ARGS);
    #[cfg(feature = "devtools")]
    {
        chrome_builder = chrome_builder.devtools(true);
    }
    let _chrome = window.add_child(
        chrome_builder,
        LogicalPosition::new(chrome_bounds.x, chrome_bounds.y),
        LogicalSize::new(chrome_bounds.w, chrome_bounds.h),
    )?;

    // Created once in setup and kept hidden/warm: spawning WebView2 windows inside IPC deadlocks on Windows.
    let origin = window.inner_position()?;
    let init_drawer = layout::drawer_rect(
        origin.x as f64 / scale,
        origin.y as f64 / scale,
        win_w,
        win_h,
    );
    *state.last_drawer_rect.lock().unwrap_or_else(|e| e.into_inner()) = Some((
        (init_drawer.x * scale).round() as i32,
        (init_drawer.y * scale).round() as i32,
        (init_drawer.w * scale).round().max(1.0) as i32,
        (init_drawer.h * scale).round().max(1.0) as i32,
    ));
    let drawer_window = WindowBuilder::new(app, DRAWER_WINDOW_LABEL)
        .parent(&window)?
        .title("YIP Panel")
        .inner_size(init_drawer.w, init_drawer.h)
        .position(init_drawer.x, init_drawer.y)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .shadow(true)
        .focused(false)
        .visible(false)
        .theme(theme_mode.to_tauri_theme())
        .build()?;
    platform::style_floating_panel(&drawer_window, theme::border_rgb(effective_dark));
    let close_drawer_app = handle.clone();
    let close_drawer_state = Arc::clone(&state);
    // Keep the warm floating panel alive if closed via Alt+F4 so tool buttons keep working.
    drawer_window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            set_panel_internal(&close_drawer_app, &close_drawer_state, None);
        }
    });

    #[allow(unused_mut)]
    let mut drawer_wv_builder =
        WebviewBuilder::new(DRAWER_LABEL, WebviewUrl::App("index.html?view=drawer".into()))
            .background_color(bg_color)
            .data_directory(data_dir.clone())
            .additional_browser_args(platform::WEBVIEW_BROWSER_ARGS)
            .auto_resize();
    #[cfg(feature = "devtools")]
    {
        drawer_wv_builder = drawer_wv_builder.devtools(true);
    }
    let _drawer_wv = drawer_window.add_child(
        drawer_wv_builder,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(init_drawer.w, init_drawer.h),
    )?;

    let youtube = attach_youtube_webview(&window, &handle, &state, bg_color, data_dir, yt_bounds)?;
    relayout(&handle, true);
    let ev_app = handle.clone();
    let ev_state = Arc::clone(&state);
    // Attach WebView2 hooks, color scheme, and visibility BEFORE navigating off `about:blank`
    // so the initial YouTube load never races handler registration.
    platform::attach_browser_hooks(
        &youtube,
        Arc::clone(&state.adblock),
        Arc::new(move |event| handle_host_event(&ev_app, &ev_state, event)),
        Some(browser::HOME_URL),
        effective_dark,
    );

    schedule_relayout_settle(&handle);
    spawn_startup_watchdogs(&handle, &state);
    bind_window_events(&window, &handle, &state);
    spawn_tool_probe(&handle, &state);
    spawn_filter_refresh(&handle, &state, false);
    Ok(())
}

fn attach_youtube_webview(
    window: &tauri::Window,
    handle: &tauri::AppHandle,
    state: &Arc<AppState>,
    bg_color: Color,
    data_dir: std::path::PathBuf,
    bounds: layout::LogicalRect,
) -> Result<tauri::Webview, Box<dyn std::error::Error>> {
    let nav_app = handle.clone();
    let nav_state = Arc::clone(state);
    let win_app = handle.clone();
    let win_state = Arc::clone(state);
    let title_app = handle.clone();
    let title_state = Arc::clone(state);
    let load_app = handle.clone();
    let load_state = Arc::clone(state);

    #[allow(unused_mut)]
    let mut yt_builder = WebviewBuilder::new(
        YOUTUBE_LABEL,
        WebviewUrl::External("about:blank".parse()?),
    )
    .background_color(bg_color)
    .data_directory(data_dir)
    .additional_browser_args(platform::WEBVIEW_BROWSER_ARGS)
    .initialization_script(browser::helper::YOUTUBE_HELPER_JS)
    .on_permission_request(|_wv, _kind| PermissionResponse::Deny)
    .on_navigation(move |url| match policy::classify(url.as_str()) {
        Destination::Internal | Destination::GoogleSignIn => true,
        Destination::External => {
            let target = url.to_string();
            let h = nav_app.clone();
            let s = Arc::clone(&nav_state);
            let _ = nav_app.run_on_main_thread(move || {
                set_panel_internal(&h, &s, Some(Panel::ExternalLink(target)));
                s.notify(&h, "Blocked a link that leaves YouTube");
            });
            false
        }
        Destination::Rejected => {
            let shown = policy::display(url.as_str(), 64);
            nav_state.notify(&nav_app, format!("Blocked link · {shown}"));
            false
        }
    })
    .on_new_window(move |url, _features| {
        let raw = url.to_string();
        match policy::classify(&raw) {
            Destination::Internal | Destination::GoogleSignIn => {
                let h = win_app.clone();
                let s = Arc::clone(&win_state);
                let _ = win_app.run_on_main_thread(move || {
                    set_panel_internal(&h, &s, None);
                    if let Some(yt) = h.get_webview(YOUTUBE_LABEL) {
                        browser::load_url(&yt, &raw);
                    }
                });
            }
            Destination::External => {
                let h = win_app.clone();
                let s = Arc::clone(&win_state);
                let _ = win_app.run_on_main_thread(move || {
                    set_panel_internal(&h, &s, Some(Panel::ExternalLink(raw)));
                    s.notify(&h, "Blocked a link that leaves YouTube");
                });
            }
            Destination::Rejected => {
                let shown = policy::display(&raw, 64);
                win_state.notify(&win_app, format!("Blocked link · {shown}"));
            }
        }
        NewWindowResponse::Deny
    })
    .on_document_title_changed(move |_wv, title| {
        let changed = {
            let mut g = title_state.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.page_title != title {
                g.page_title = title;
                true
            } else {
                false
            }
        };
        if changed {
            title_state.emit_state(&title_app);
        }
    })
    .on_page_load(move |wv, payload| {
        if matches!(payload.event(), PageLoadEvent::Finished) {
            let url = payload.url().to_string();
            let is_yt = policy::is_youtube_page(&url);
            if is_yt {
                let (mode, dark) = {
                    let g = load_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (load_state.adblock.mode(), g.effective_dark)
                };
                browser::push_ad_mode(&wv, mode);
                browser::inject_cosmetic_css(&wv, mode, &url);
                browser::apply_theme(&wv, dark);
            }
            if url.starts_with("http://") || url.starts_with("https://") {
                let (changed, dl_probe) = {
                    let mut g = load_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let cleared = clear_loading_status(&mut g);
                    let mut url_changed = false;
                    let mut vid_changed = false;
                    if is_yt && g.current_url != url {
                        vid_changed =
                            download::video_id(&g.current_url) != download::video_id(&url);
                        if vid_changed {
                            g.page_title.clear();
                            g.video_playing = false;
                        }
                        if !policy::is_video_url(&url) {
                            g.video_playing = false;
                        }
                        g.current_url = url;
                        url_changed = true;
                    }
                    let probe =
                        vid_changed && g.panel == Some(Panel::Downloads) && g.auto_fetch_sizes;
                    (cleared || url_changed, probe)
                };
                if changed {
                    load_state.emit_state(&load_app);
                }
                if dl_probe {
                    let h = load_app.clone();
                    let s = Arc::clone(&load_state);
                    let _ = load_app.run_on_main_thread(move || {
                        maybe_probe_video_sizes(&h, &s, false);
                    });
                }
            }
            sync_page_flags(&load_app);
        }
    });
    #[cfg(feature = "devtools")]
    {
        yt_builder = yt_builder.devtools(true);
    }
    Ok(window.add_child(
        yt_builder,
        LogicalPosition::new(bounds.x, bounds.y),
        LogicalSize::new(bounds.w, bounds.h),
    )?)
}

fn spawn_startup_watchdogs(handle: &tauri::AppHandle, state: &Arc<AppState>) {
    for (delay_ms, attempt) in [(900u64, 1u8), (2200u64, 2u8), (4500u64, 3u8), (8000u64, 4u8)] {
        let watch_app = handle.clone();
        let watch_state = Arc::clone(state);
        let _ = std::thread::Builder::new()
            .name(format!("yip-startup-watch-{attempt}"))
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(delay_ms));
                let h = watch_app.clone();
                let s = Arc::clone(&watch_state);
                let _ = watch_app.run_on_main_thread(move || {
                    relayout(&h, true);
                    let still_initial = {
                        let g = s.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.initial_loading
                    };
                    let (Some(win), Some(yt)) = (h.get_window(WINDOW_LABEL), h.get_webview(YOUTUBE_LABEL)) else {
                        return;
                    };
                    platform::set_webview_visible(&yt, true);
                    if still_initial && matches!(attempt, 1 | 2) {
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
                    let current = yt.url().map(|u| u.to_string()).unwrap_or_default();
                    if !current.starts_with("http://") && !current.starts_with("https://") {
                        browser::go_home(&yt);
                        return;
                    }
                    if policy::is_auth_url(&current) {
                        return;
                    }
                    if still_initial || attempt >= 2 {
                        let _ = yt.eval(
                            "(() => { try { \
                             const h = (location.href || '').toLowerCase(); \
                             if (h === '' || h === 'about:blank') { location.replace('https://www.youtube.com/'); return; } \
                             const host = (location.hostname || '').toLowerCase(); \
                             if (!host.includes('youtube.com')) return; \
                             if (document.readyState !== 'complete') return; \
                             const ui = document.querySelector('ytd-masthead, ytm-header-bar, ytd-rich-grid-renderer, ytd-watch-flexy, #movie_player, ytd-browse'); \
                             const visible = !!(ui && ui.offsetHeight > 0); \
                             const textLen = ((document.body && document.body.innerText) || '').trim().length; \
                             if (!visible && textLen < 20) location.replace('https://www.youtube.com/'); \
                             } catch (e) {} })();",
                        );
                    }
                    if attempt == 4 {
                        finish_initial_loading(&h, &s);
                    }
                });
            });
    }
}

fn bind_window_events(
    window: &tauri::Window,
    handle: &tauri::AppHandle,
    state: &Arc<AppState>,
) {
    let resize_app = handle.clone();
    let resize_state = Arc::clone(state);
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => {
            let elapsed = now_epoch_ms()
                .saturating_sub(resize_state.last_window_action_ms.load(Ordering::Relaxed));
            if elapsed < 1500 {
                return;
            }
            let enabled = {
                let g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.auto_pip
                    && !g.fullscreen
                    && g.pip_saved.is_none()
                    && policy::is_video_url(&g.current_url)
            };
            if enabled {
                let h = resize_app.clone();
                let s = Arc::clone(&resize_state);
                let _ = std::thread::Builder::new()
                    .name("yip-autopip-check".into())
                    .spawn(move || {
                        std::thread::sleep(Duration::from_millis(350));
                        let h2 = h.clone();
                        let s2 = Arc::clone(&s);
                        let _ = h.run_on_main_thread(move || {
                            let since = now_epoch_ms()
                                .saturating_sub(s2.last_window_action_ms.load(Ordering::Relaxed));
                            let Some(win) = h2.get_window(WINDOW_LABEL) else {
                                return;
                            };
                            if since < 1500 || platform::should_suppress_autopip(&win) {
                                return;
                            }
                            let should_enter = {
                                let g = s2.inner.lock().unwrap_or_else(|e| e.into_inner());
                                g.auto_pip
                                    && !g.fullscreen
                                    && g.pip_saved.is_none()
                                    && policy::is_video_url(&g.current_url)
                            };
                            if should_enter {
                                enter_pip_internal(&h2, &s2, false);
                            }
                        });
                    });
            }
        }
        WindowEvent::Moved(_) => {
            crate::shell::mark_window_action(&resize_state);
            let (open, in_pip) = {
                let g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                (g.panel.is_some(), g.pip_saved.is_some())
            };
            if in_pip || !open {
                if let Some(drawer_win) = resize_app.get_window(DRAWER_WINDOW_LABEL) {
                    platform::hide_window(&drawer_win);
                }
            } else {
                position_drawer(&resize_app);
            }
        }
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            crate::shell::mark_window_action(&resize_state);
            relayout(&resize_app, false);
            if let Some(win) = resize_app.get_window(WINDOW_LABEL) {
                let is_min = win.is_minimized().unwrap_or(false);
                let (panel_open, in_pip, in_fs) = {
                    let g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    (g.panel.is_some(), g.pip_saved.is_some(), g.fullscreen)
                };
                if let Some(drawer_win) = resize_app.get_window(DRAWER_WINDOW_LABEL) {
                    if is_min || in_pip || in_fs || !panel_open {
                        if drawer_win.is_visible().unwrap_or(false) {
                            platform::hide_window(&drawer_win);
                        }
                    } else {
                        position_drawer(&resize_app);
                        platform::show_window_top(&drawer_win);
                    }
                }
                let max = win.is_maximized().unwrap_or(false);
                let changed = {
                    let mut g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if g.maximized != max {
                        g.maximized = max;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    sync_window_flags(&resize_app);
                    resize_state.emit_state(&resize_app);
                }
            }
        }
        WindowEvent::ThemeChanged(t) => {
            let is_system = {
                let g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.theme_mode == ThemeMode::System
            };
            if is_system {
                let dark = matches!(t, Theme::Dark);
                let in_pip = {
                    let mut g = resize_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.effective_dark = dark;
                    g.pip_saved.is_some()
                };
                let (r, g, b) = theme::page_bg_rgb(dark);
                if !in_pip {
                    if let Some(win) = resize_app.get_window(WINDOW_LABEL) {
                        let _ = win.set_background_color(Some(Color(r, g, b, 255)));
                    }
                }
                if let Some(chrome) = resize_app.get_webview(CHROME_LABEL) {
                    let _ = chrome.set_background_color(Some(Color(r, g, b, 255)));
                }
                if let Some(drawer) = resize_app.get_webview(DRAWER_LABEL) {
                    let _ = drawer.set_background_color(Some(Color(r, g, b, 255)));
                }
                if let Some(drawer_win) = resize_app.get_window(DRAWER_WINDOW_LABEL) {
                    platform::style_floating_panel(&drawer_win, theme::border_rgb(dark));
                }
                if let Some(yt) = resize_app.get_webview(YOUTUBE_LABEL) {
                    browser::apply_theme(&yt, dark);
                    if in_pip {
                        let _ = yt.set_background_color(Some(Color(0, 0, 0, 255)));
                    }
                }
                resize_state.emit_state(&resize_app);
            }
        }
        _ => {}
    });
}

fn spawn_tool_probe(handle: &tauri::AppHandle, state: &Arc<AppState>) {
    download::lock_installed_tools();
    let probe_app = handle.clone();
    let probe_state = Arc::clone(state);
    let _ = std::thread::Builder::new()
        .name("yip-tool-probe".into())
        .spawn(move || {
            let (dl_ok, dl_sys, hd_ok, hd_sys) = download::probe_tools();
            let changed = {
                let mut g = probe_state.inner.lock().unwrap_or_else(|e| e.into_inner());
                let c = g.downloader_available != dl_ok
                    || g.downloader_system != dl_sys
                    || g.hd_available != hd_ok
                    || g.hd_system != hd_sys;
                g.downloader_available = dl_ok;
                g.downloader_system = dl_sys;
                g.hd_available = hd_ok;
                g.hd_system = hd_sys;
                c
            };
            if changed {
                probe_state.emit_state(&probe_app);
            }
        });
}
