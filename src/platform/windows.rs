//! Windows native integration: WebView2 COM ad-block interception, URL/history
//! tracking, isolated helper messaging, preferred color scheme, DWM framing,
//! and Shell open/reveal handlers.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{Webview, Window};
use tauri_runtime::ResizeDirection;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    take_pwstr, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, ExecuteScriptCompletedHandler,
    HistoryChangedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    ProcessFailedEventHandler, SourceChangedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler,
};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, RedrawWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, ReleaseCapture};
use windows::Win32::UI::Shell::{SHCreateMemStream, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow,
    GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, IsChild,
    IsZoomed, PostMessageW, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow,
    GA_ROOT, GWLP_WNDPROC, GWL_STYLE, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT,
    HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST,
    SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_HIDE, SW_MAXIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNA, SW_SHOWNORMAL,
    WINDOWPLACEMENT, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT,
    WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCHITTEST,
    WM_NCLBUTTONDOWN, WM_SIZING, WNDPROC, WS_CAPTION, WS_MAXIMIZE, WS_POPUP, WS_THICKFRAME,
    WS_VISIBLE,
};

use super::{parse_helper_message, HostEvent};
use crate::blocker::{self, AdblockState};
use crate::browser::policy;

pub fn remove_window_border(window: &Window) -> bool {
    const COLOR_NONE: u32 = 0xFFFF_FFFE;
    let Ok(raw_hwnd) = window.hwnd() else {
        return false;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let color = COLOR_NONE;
    let corner = DWMWCP_DONOTROUND;
    let border = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &color as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    let corners = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        )
    };
    border.is_ok() && corners.is_ok()
}

pub fn style_floating_panel(window: &Window, border_rgb: (u8, u8, u8)) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let colorref: u32 =
        (border_rgb.0 as u32) | ((border_rgb.1 as u32) << 8) | ((border_rgb.2 as u32) << 16);
    let corner = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &colorref as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        );
    }
}

static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static PIP_ACTIVE: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_ACTIVE: AtomicBool = AtomicBool::new(false);
static IN_SIZEMOVE: AtomicBool = AtomicBool::new(false);
static PIP_BAR_H_PX: AtomicU32 = AtomicU32::new(28);
static PIP_MIN_W_PX: AtomicU32 = AtomicU32::new(220);
static PIP_ASPECT_X1000: AtomicU32 = AtomicU32::new(1778);
static RESIZE_EDGE_PX: AtomicU32 = AtomicU32::new(7);
static RESIZE_CORNER_PX: AtomicU32 = AtomicU32::new(14);

pub fn is_in_sizemove() -> bool {
    IN_SIZEMOVE.load(Ordering::Relaxed)
}

unsafe fn apply_corner_attrs(hwnd: HWND, rounded_small: bool) {
    let corner = if rounded_small {
        DWMWCP_ROUNDSMALL
    } else {
        DWMWCP_DONOTROUND
    };
    let color: u32 = if rounded_small {
        0x0026_2626
    } else {
        0xFFFF_FFFE
    };
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &color as *const u32 as *const core::ffi::c_void,
        std::mem::size_of::<u32>() as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const core::ffi::c_void,
        std::mem::size_of_val(&corner) as u32,
    );
}

pub fn set_window_corners(window: &Window, rounded_small: bool) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        apply_corner_attrs(hwnd, rounded_small);
    }
}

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
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let z = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = if frame_changed {
        SWP_NOACTIVATE | SWP_FRAMECHANGED
    } else {
        SWP_NOACTIVATE
    };
    unsafe {
        if frame_changed {
            apply_corner_attrs(hwnd, rounded_small);
        }
        let _ = SetWindowPos(hwnd, Some(z), x, y, w.max(1), h.max(1), flags);
    }
}

pub fn set_pip_window_state(active: bool, bar_h_px: u32, min_w_px: u32, aspect: f64) {
    PIP_ACTIVE.store(active, Ordering::Relaxed);
    PIP_BAR_H_PX.store(bar_h_px.max(20), Ordering::Relaxed);
    PIP_MIN_W_PX.store(min_w_px.max(220), Ordering::Relaxed);
    let scale = (bar_h_px.max(20) as f64 / 28.0).clamp(1.0, 2.5);
    RESIZE_EDGE_PX.store((6.0 * scale).round().clamp(6.0, 16.0) as u32, Ordering::Relaxed);
    RESIZE_CORNER_PX.store((12.0 * scale).round().clamp(12.0, 32.0) as u32, Ordering::Relaxed);
    let clamped = if aspect.is_finite() {
        aspect.clamp(0.45, 2.4)
    } else {
        16.0 / 9.0
    };
    PIP_ASPECT_X1000.store((clamped * 1000.0).round() as u32, Ordering::Relaxed);
}

/// Subclasses the main window's `WM_SIZING` so PiP corner drags stay smoothly locked
/// to pure 16:9 video + compact title bar without black bars or squishing.
pub fn install_pip_resize_hook(window: &Window) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    if ORIG_WNDPROC.load(Ordering::Acquire) != 0 {
        return;
    }
    unsafe {
        let prev = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            pip_wndproc as *const () as usize as isize,
        );
        if prev != 0 {
            ORIG_WNDPROC.store(prev, Ordering::Release);
        }
    }
}

/// Pure aspect-locked PiP sizing solver supporting all 8 edges & corners.
/// Corners use orthogonal projection onto the aspect line (zero axis-flipping jitter),
/// and all modes clamp strictly inside the active monitor work area.
fn compute_pip_sizing_rect(
    rc: (i32, i32, i32, i32),
    work: (i32, i32, i32, i32),
    edge: u32,
    bar_h: i32,
    min_w: i32,
    aspect: f64,
) -> Option<(i32, i32, i32, i32)> {
    let a = if aspect.is_finite() {
        aspect.clamp(0.45, 2.4)
    } else {
        16.0 / 9.0
    };
    let min_vh = 60;
    let max_w = (work.2 - work.0).max(min_w);
    let max_h = (work.3 - work.1).max(bar_h + min_vh);
    let max_vh = (max_h - bar_h).max(min_vh);

    let fit_from_width = |raw_w: i32| -> (i32, i32) {
        let mut w = raw_w.clamp(min_w, max_w);
        let mut vh = (w as f64 / a).round() as i32;
        if vh > max_vh {
            vh = max_vh;
            w = ((vh as f64 * a).round() as i32).clamp(min_w, max_w);
        } else if vh < min_vh {
            vh = min_vh;
            w = ((vh as f64 * a).round() as i32).clamp(min_w, max_w);
        }
        (w, vh + bar_h)
    };
    let fit_from_height = |raw_h: i32| -> (i32, i32) {
        let mut vh = (raw_h - bar_h).clamp(min_vh, max_vh);
        let mut w = (vh as f64 * a).round() as i32;
        if w < min_w {
            w = min_w;
            vh = ((w as f64 / a).round() as i32).clamp(min_vh, max_vh);
        } else if w > max_w {
            w = max_w;
            vh = ((w as f64 / a).round() as i32).clamp(min_vh, max_vh);
        }
        (w, vh + bar_h)
    };

    let raw_w = rc.2 - rc.0;
    let raw_h = rc.3 - rc.1;
    let project_corner = || {
        let raw_vh = (raw_h - bar_h).max(1) as f64;
        let vh = ((a * raw_w.max(1) as f64 + raw_vh) / (a * a + 1.0)).round() as i32;
        fit_from_height(vh + bar_h)
    };

    match edge {
        WMSZ_LEFT => {
            let (w, h) = fit_from_width(raw_w);
            Some((rc.2 - w, rc.1, rc.2, rc.1 + h))
        }
        WMSZ_RIGHT => {
            let (w, h) = fit_from_width(raw_w);
            Some((rc.0, rc.1, rc.0 + w, rc.1 + h))
        }
        WMSZ_TOP => {
            let (w, h) = fit_from_height(raw_h);
            Some((rc.0, rc.3 - h, rc.0 + w, rc.3))
        }
        WMSZ_BOTTOM => {
            let (w, h) = fit_from_height(raw_h);
            Some((rc.0, rc.1, rc.0 + w, rc.1 + h))
        }
        WMSZ_BOTTOMRIGHT => {
            let (w, h) = project_corner();
            Some((rc.0, rc.1, rc.0 + w, rc.1 + h))
        }
        WMSZ_BOTTOMLEFT => {
            let (w, h) = project_corner();
            Some((rc.2 - w, rc.1, rc.2, rc.1 + h))
        }
        WMSZ_TOPRIGHT => {
            let (w, h) = project_corner();
            Some((rc.0, rc.3 - h, rc.0 + w, rc.3))
        }
        WMSZ_TOPLEFT => {
            let (w, h) = project_corner();
            Some((rc.2 - w, rc.3 - h, rc.2, rc.3))
        }
        _ => None,
    }
}

unsafe extern "system" fn pip_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_ENTERSIZEMOVE {
        IN_SIZEMOVE.store(true, Ordering::Relaxed);
    } else if msg == WM_EXITSIZEMOVE {
        IN_SIZEMOVE.store(false, Ordering::Relaxed);
    } else if msg == WM_NCHITTEST && !FULLSCREEN_ACTIVE.load(Ordering::Relaxed) && !IsZoomed(hwnd).as_bool() {
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_ok() {
            let x = lparam.0 as i16 as i32;
            let y = (lparam.0 >> 16) as i16 as i32;
            let edge = RESIZE_EDGE_PX.load(Ordering::Relaxed) as i32;
            let corner = RESIZE_CORNER_PX.load(Ordering::Relaxed) as i32;
            let left = x < wr.left + edge;
            let right = x >= wr.right - edge;
            let top = y < wr.top + edge;
            let bottom = y >= wr.bottom - edge;
            let c_left = x < wr.left + corner;
            let c_right = x >= wr.right - corner;
            let c_top = y < wr.top + corner;
            let c_bottom = y >= wr.bottom - corner;
            let hit = if (c_top && left) || (c_left && top) {
                HTTOPLEFT
            } else if (c_top && right) || (c_right && top) {
                HTTOPRIGHT
            } else if (c_bottom && left) || (c_left && bottom) {
                HTBOTTOMLEFT
            } else if (c_bottom && right) || (c_right && bottom) {
                HTBOTTOMRIGHT
            } else if left {
                HTLEFT
            } else if right {
                HTRIGHT
            } else if top {
                HTTOP
            } else if bottom {
                HTBOTTOM
            } else {
                0
            };
            if hit != 0 {
                return LRESULT(hit as isize);
            }
        }
    } else if msg == WM_SIZING && PIP_ACTIVE.load(Ordering::Relaxed) && lparam.0 != 0 {
        let rc = &mut *(lparam.0 as *mut RECT);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let work = if GetMonitorInfoW(mon, &mut mi).as_bool() {
            (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom)
        } else {
            (0, 0, 1920, 1032)
        };
        let bar_h = PIP_BAR_H_PX.load(Ordering::Relaxed) as i32;
        let min_w = PIP_MIN_W_PX.load(Ordering::Relaxed) as i32;
        let aspect = (PIP_ASPECT_X1000.load(Ordering::Relaxed) as f64 / 1000.0).clamp(0.45, 2.4);
        if let Some((l, t, r, b)) = compute_pip_sizing_rect(
            (rc.left, rc.top, rc.right, rc.bottom),
            work,
            wparam.0 as u32,
            bar_h,
            min_w,
            aspect,
        ) {
            rc.left = l;
            rc.top = t;
            rc.right = r;
            rc.bottom = b;
            return LRESULT(1);
        }
    }
    let prev = ORIG_WNDPROC.load(Ordering::Acquire);
    if prev != 0 {
        let orig: WNDPROC = std::mem::transmute(prev);
        CallWindowProcW(orig, hwnd, msg, wparam, lparam)
    } else {
        LRESULT(0)
    }
}

#[derive(Clone, Copy)]
struct SavedFullscreen {
    placement: WINDOWPLACEMENT,
    style: isize,
}

static FS_SAVED: Mutex<Option<SavedFullscreen>> = Mutex::new(None);

/// Enters or exits true OS borderless fullscreen covering the entire monitor
/// (including the taskbar), preserving exact borderless style and maximized state.
pub fn set_borderless_fullscreen(window: &Window, enable: bool) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        FULLSCREEN_ACTIVE.store(enable, Ordering::Relaxed);
        if enable {
            let mut guard = FS_SAVED.lock().unwrap_or_else(|e| e.into_inner());
            if guard.is_none() {
                let mut placement = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowPlacement(hwnd, &mut placement);
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                *guard = Some(SavedFullscreen { placement, style });
                let fs_style = ((style as u32)
                    & !(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MAXIMIZE.0))
                    | WS_POPUP.0
                    | WS_VISIBLE.0;
                let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, fs_style as isize);
            }
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                apply_corner_attrs(hwnd, false);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    r.left,
                    r.top,
                    (r.right - r.left).max(1),
                    (r.bottom - r.top).max(1),
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            }
        } else {
            let saved = FS_SAVED.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(s) = saved {
                let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, s.style);
                let _ = SetWindowPlacement(hwnd, &s.placement);
                apply_corner_attrs(hwnd, false);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
            }
        }
    }
}

/// Native Win32 drag/resize trigger via `PostMessageW` with plain packed screen
/// coordinates so the Tauri IPC call returns immediately with zero re-entrancy deadlock.
pub fn start_resize_dragging(window: &Window, direction: ResizeDirection) {
    let hit = match direction {
        ResizeDirection::North => HTTOP,
        ResizeDirection::South => HTBOTTOM,
        ResizeDirection::East => HTRIGHT,
        ResizeDirection::West => HTLEFT,
        ResizeDirection::NorthEast => HTTOPRIGHT,
        ResizeDirection::NorthWest => HTTOPLEFT,
        ResizeDirection::SouthEast => HTBOTTOMRIGHT,
        ResizeDirection::SouthWest => HTBOTTOMLEFT,
    };
    send_nc_drag(window, hit);
}

pub fn start_dragging(window: &Window) {
    send_nc_drag(window, HTCAPTION);
}

fn send_nc_drag(window: &Window, hit: u32) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = ReleaseCapture();
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let packed =
            ((pt.x as i16 as u16 as usize) | ((pt.y as i16 as u16 as usize) << 16)) as isize;
        let _ = PostMessageW(
            Some(hwnd),
            WM_NCLBUTTONDOWN,
            WPARAM(hit as usize),
            LPARAM(packed),
        );
    }
}

pub fn set_window_rect_fast(window: &Window, x: i32, y: i32, w: i32, h: i32) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            w.max(1),
            h.max(1),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn eval_fast(webview: &Webview, script: &'static str) {
    let _ = webview.with_webview(move |platform_wv| unsafe {
        if let Ok(core) = platform_wv.controller().CoreWebView2() {
            let js = HSTRING::from(script);
            let _ = core.ExecuteScript(&js, None);
        }
    });
}

pub fn eval_then(webview: &Webview, script: &'static str, on_done: Box<dyn FnOnce() + Send>) {
    let done = Arc::new(AtomicBool::new(false));
    let cb = Arc::new(Mutex::new(Some(on_done)));
    let done_fb = Arc::clone(&done);
    let cb_fb = Arc::clone(&cb);
    // Safety fallback so a dropped/navigating webview never stalls a PiP transition.
    let _ = std::thread::Builder::new()
        .name("yip-eval-fallback".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            if !done_fb.swap(true, Ordering::AcqRel) {
                if let Some(f) = cb_fb.lock().ok().and_then(|mut g| g.take()) {
                    f();
                }
            }
        });
    let res = webview.with_webview(move |platform_wv| unsafe {
        let Ok(core) = platform_wv.controller().CoreWebView2() else {
            if !done.swap(true, Ordering::AcqRel) {
                if let Some(f) = cb.lock().ok().and_then(|mut g| g.take()) {
                    f();
                }
            }
            return;
        };
        let js = HSTRING::from(script);
        let done_cb = Arc::clone(&done);
        let cb_cb = Arc::clone(&cb);
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |_hr, _json| {
            if !done_cb.swap(true, Ordering::AcqRel) {
                if let Some(f) = cb_cb.lock().ok().and_then(|mut g| g.take()) {
                    f();
                }
            }
            Ok(())
        }));
        if core.ExecuteScript(&js, &handler).is_err() && !done.swap(true, Ordering::AcqRel) {
            if let Some(f) = cb.lock().ok().and_then(|mut g| g.take()) {
                f();
            }
        }
    });
    if res.is_err() {
        // Fallback thread will fire if not already invoked.
    }
}

pub fn get_client_size(window: &Window) -> Option<(u32, u32)> {
    let raw_hwnd = window.hwnd().ok()?;
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let mut rc = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rc).ok()?;
    }
    let w = (rc.right - rc.left).max(0) as u32;
    let h = (rc.bottom - rc.top).max(0) as u32;
    (w > 0 && h > 0).then_some((w, h))
}

unsafe fn position_webview_container(
    controller: &ICoreWebView2Controller,
    x: i32,
    y: i32,
    wi: i32,
    hi: i32,
    force_frame: bool,
) -> (HWND, HWND) {
    let mut container = HWND::default();
    let mut root = HWND::default();
    if controller.ParentWindow(&mut container).is_ok() && !container.0.is_null() {
        root = GetAncestor(container, GA_ROOT);
        if !root.0.is_null() && root != container {
            let flags = if force_frame {
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
            } else {
                SWP_NOZORDER | SWP_NOACTIVATE
            };
            let _ = SetWindowPos(container, None, x, y, wi, hi, flags);
            if force_frame {
                let _ = ShowWindow(container, SW_SHOWNA);
            }
        }
    }
    (container, root)
}

unsafe fn redraw_surface_tree(container: HWND, root: HWND) {
    // Skip RDW_ERASE on the WebView2 host to avoid flashing its HWND brush over Chromium.
    if !container.0.is_null() {
        let _ = RedrawWindow(
            Some(container),
            None,
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
    }
    if !root.0.is_null() && root != container {
        let _ = RedrawWindow(
            Some(root),
            None,
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_ERASE | RDW_FRAME,
        );
    }
}

// First half of an async IPC-separated bounce so WebView2 cannot coalesce hide+resize+show.
pub fn set_webview_hidden_bounce(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    let wi = w.max(1) as i32;
    let hi = h.max(1) as i32;
    let bounce_w = wi.saturating_sub(1).max(1);
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        let _ = position_webview_container(&controller, x, y, wi, hi, true);
        let _ = controller.SetIsVisible(false);
        let _ = controller.SetBounds(RECT {
            left: 0,
            top: 0,
            right: bounce_w,
            bottom: hi,
        });
    });
}

pub fn settle_webview_surface(webview: &Webview, x: i32, y: i32, w: u32, h: u32, hard: bool) {
    let wi = w.max(1) as i32;
    let hi = h.max(1) as i32;
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        let (container, root) =
            position_webview_container(&controller, x, y, wi, hi, hard);
        let desired = RECT {
            left: 0,
            top: 0,
            right: wi,
            bottom: hi,
        };
        if hard {
            let focus = GetFocus();
            let had_focus = !focus.0.is_null()
                && (focus == container || IsChild(container, focus).as_bool());
            let bounce_w = wi.saturating_sub(1).max(1);
            let _ = controller.SetBounds(RECT {
                left: 0,
                top: 0,
                right: bounce_w,
                bottom: hi,
            });
            let _ = controller.SetIsVisible(false);
            let _ = controller.SetBounds(desired);
            let _ = controller.SetIsVisible(true);
            if had_focus {
                let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        } else {
            let _ = controller.SetBounds(desired);
            let _ = controller.SetIsVisible(true);
        }
        let _ = controller.NotifyParentWindowPositionChanged();
        redraw_surface_tree(container, root);
    });
}

/// Regular layout path: keep it lightweight (no visibility changes or forced redraws) so
/// interactive resize and normal navigation are unaffected.
pub fn sync_webview_bounds(webview: &Webview, x: i32, y: i32, w: u32, h: u32) {
    let wi = w.max(1) as i32;
    let hi = h.max(1) as i32;
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        let _ = position_webview_container(&controller, x, y, wi, hi, false);
        let _ = controller.SetBounds(RECT {
            left: 0,
            top: 0,
            right: wi,
            bottom: hi,
        });
        let _ = controller.NotifyParentWindowPositionChanged();
    });
}

pub fn reset_webview_surface(webview: &Webview, x: i32, y: i32, w: u32, h: u32, bg: (u8, u8, u8)) {
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                R: bg.0,
                G: bg.1,
                B: bg.2,
                A: 255,
            });
        }
    });
    settle_webview_surface(webview, x, y, w, h, true);
}

pub fn show_window_top(window: &Window) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
    }
}

pub fn maximize_window_sync(window: &Window) {
    let Ok(raw_hwnd) = window.hwnd() else {
        let _ = window.maximize();
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn unmaximize_window_sync(window: &Window) {
    let Ok(raw_hwnd) = window.hwnd() else {
        let _ = window.unmaximize();
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
}

pub fn get_normal_rect(window: &Window) -> Option<(i32, i32, i32, i32)> {
    let raw_hwnd = window.hwnd().ok()?;
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowPlacement(hwnd, &mut placement).ok()?;
    }
    let r = placement.rcNormalPosition;
    Some((r.left, r.top, r.right, r.bottom))
}

pub fn set_normal_rect(window: &Window, rect: (i32, i32, i32, i32)) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        if GetWindowPlacement(hwnd, &mut placement).is_ok() {
            placement.rcNormalPosition = RECT {
                left: rect.0,
                top: rect.1,
                right: rect.2,
                bottom: rect.3,
            };
            let _ = SetWindowPlacement(hwnd, &placement);
        }
    }
}

pub fn default_normal_rect(window: &Window, logical_w: f64, logical_h: f64) -> (i32, i32, i32, i32) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let work = window
        .hwnd()
        .ok()
        .and_then(|raw_hwnd| {
            let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            unsafe {
                let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                GetMonitorInfoW(mon, &mut mi)
                    .as_bool()
                    .then_some((mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom))
            }
        })
        .unwrap_or((0, 0, (1920.0 * scale) as i32, (1032.0 * scale) as i32));
    let work_w = (work.2 - work.0).max(400);
    let work_h = (work.3 - work.1).max(300);
    let pw = ((logical_w * scale).round() as i32).min(work_w);
    let ph = ((logical_h * scale).round() as i32).min(work_h);
    let left = work.0 + (work_w - pw) / 2;
    let top = work.1 + (work_h - ph) / 2;
    (left, top, left + pw, top + ph)
}

pub fn should_suppress_autopip(window: &Window) -> bool {
    if is_in_sizemove() || window.is_focused().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return true;
    }
    let our_pid = std::process::id();
    let main_hwnd = window
        .hwnd()
        .ok()
        .map(|h| HWND(h.0 as *mut core::ffi::c_void));
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return true;
        }
        if let Some(mh) = main_hwnd {
            if fg == mh || GetAncestor(fg, GA_ROOT) == mh || IsChild(mh, fg).as_bool() {
                return true;
            }
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut fg_pid));
        if fg_pid == our_pid {
            return true;
        }
        // Ignore taskbar, tray, thumbnail preview, Start, and Alt+Tab shell surfaces
        // so hovering/clicking the taskbar never falsely triggers Auto PiP.
        let mut buf = [0u16; 128];
        let len = GetClassNameW(fg, &mut buf);
        if len > 0 {
            let class = String::from_utf16_lossy(&buf[..len as usize]);
            if matches!(
                class.as_str(),
                "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "TaskListThumbnailWnd"
                    | "XamlExplorerHostIslandWindow"
                    | "MultitaskingViewFrame"
                    | "ForegroundStaging"
                    | "DV2ControlHost"
                    | "NotifyIconOverflowWindow"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return true;
            }
        }
        false
    }
}

pub fn hide_window(window: &Window) {
    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn set_webview_visible(webview: &Webview, visible: bool) {
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        let _ = controller.SetIsVisible(visible);
        if visible {
            let _ = controller.NotifyParentWindowPositionChanged();
        }
    });
}

pub fn attach_browser_hooks(
    webview: &Webview,
    adblock: Arc<AdblockState>,
    on_event: Arc<dyn Fn(HostEvent) + Send + Sync>,
    initial_url: Option<&'static str>,
    initial_dark: bool,
) {
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let controller = platform_wv.controller();
        let environment = platform_wv.environment();
        let Ok(core) = controller.CoreWebView2() else {
            eprintln!("could not access CoreWebView2");
            return;
        };

        // 1. Request interceptor: document allowlist + adblock-rust + YouTube endpoints.
        if let Err(err) = attach_request_filter(&core, &environment, adblock, on_event.clone()) {
            eprintln!("failed to attach WebResourceRequested filter: {err}");
        }

        // 2. SourceChanged: SPA & full navigation URL updates without polling.
        let src_cb = on_event.clone();
        let mut src_token = 0i64;
        let _ = core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(wv) = sender {
                    let mut uri = PWSTR::null();
                    if wv.Source(&mut uri).is_ok() {
                        src_cb(HostEvent::UrlChanged(take_pwstr(uri)));
                    }
                }
                Ok(())
            })),
            &mut src_token,
        );

        // 3. HistoryChanged: live Back / Forward button enabled state.
        let hist_cb = on_event.clone();
        let mut hist_token = 0i64;
        let _ = core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(wv) = sender {
                    let mut can_back = windows::core::BOOL::from(false);
                    let mut can_fwd = windows::core::BOOL::from(false);
                    let _ = wv.CanGoBack(&mut can_back);
                    let _ = wv.CanGoForward(&mut can_fwd);
                    hist_cb(HostEvent::HistoryChanged {
                        can_go_back: can_back.as_bool(),
                        can_go_forward: can_fwd.as_bool(),
                    });
                }
                Ok(())
            })),
            &mut hist_token,
        );

        // 4. Isolated message channel for assets/js/youtube-helper.js (object JSON messages,
        //    strictly origin-checked and completely separate from privileged Tauri IPC).
        let msg_cb = on_event.clone();
        let mut msg_token = 0i64;
        let _ = core.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut source_pw = PWSTR::null();
                if args.Source(&mut source_pw).is_err() {
                    return Ok(());
                }
                let source = take_pwstr(source_pw);
                if !policy::is_youtube_page(&source) {
                    return Ok(());
                }
                let mut json_pw = PWSTR::null();
                if args.WebMessageAsJson(&mut json_pw).is_ok() {
                    let raw = take_pwstr(json_pw);
                    if let Some(event) = parse_helper_message(&raw) {
                        msg_cb(event);
                    }
                }
                Ok(())
            })),
            &mut msg_token,
        );

        // 5. Disable unused WebView2 features to reduce memory and avoid clutter.
        if let Ok(settings) = core.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            if let Ok(settings4) = settings.cast::<ICoreWebView2Settings4>() {
                let _ = settings4.SetIsGeneralAutofillEnabled(false);
                let _ = settings4.SetIsPasswordAutosaveEnabled(false);
            }
        }

        // 6. True OS fullscreen tracking when YouTube enters/exits HTML5 fullscreen.
        let fs_cb = on_event.clone();
        let mut fs_token = 0i64;
        let _ = core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(
                move |sender, _args| {
                    if let Some(wv) = sender {
                        let mut contains = windows::core::BOOL::from(false);
                        if wv.ContainsFullScreenElement(&mut contains).is_ok() {
                            fs_cb(HostEvent::FullscreenChanged(contains.as_bool()));
                        }
                    }
                    Ok(())
                },
            )),
            &mut fs_token,
        );

        // 7. NavigationStarting / NavigationCompleted: drives the 360° Refresh spinner,
        //    startup loading screen, and automatic retry if initial load fails.
        let ns_cb = on_event.clone();
        let mut ns_token = 0i64;
        let _ = core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_sender, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    if args.Uri(&mut uri).is_ok() {
                        let url = take_pwstr(uri);
                        if url.starts_with("http://") || url.starts_with("https://") {
                            ns_cb(HostEvent::LoadingChanged {
                                loading: true,
                                success: true,
                                url,
                            });
                        }
                    }
                }
                Ok(())
            })),
            &mut ns_token,
        );

        let nc_cb = on_event.clone();
        let mut nc_token = 0i64;
        let _ = core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let mut ok = windows::core::BOOL::from(true);
                if let Some(args) = args {
                    let _ = args.IsSuccess(&mut ok);
                }
                let url = sender
                    .as_ref()
                    .and_then(|wv| {
                        let mut uri = PWSTR::null();
                        wv.Source(&mut uri).ok().map(|()| take_pwstr(uri))
                    })
                    .unwrap_or_default();
                nc_cb(HostEvent::LoadingChanged {
                    loading: false,
                    success: ok.as_bool(),
                    url,
                });
                Ok(())
            })),
            &mut nc_token,
        );

        // 7. Preferred color scheme before first page navigation.
        if let Ok(core13) = core.cast::<ICoreWebView2_13>() {
            if let Ok(profile) = core13.Profile() {
                let scheme = if initial_dark {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
                };
                let _ = profile.SetPreferredColorScheme(scheme);
            }
        }

        // 8. Ensure visibility & bounds notification, then navigate if requested.
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            let (r, g, b) = crate::theme::page_bg_rgb(initial_dark);
            let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                R: r,
                G: g,
                B: b,
                A: 255,
            });
        }
        let pf_cb = on_event.clone();
        let mut pf_token = 0i64;
        let _ = core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_sender, _args| {
                pf_cb(HostEvent::RendererFailed);
                Ok(())
            })),
            &mut pf_token,
        );
        let _ = controller.SetIsVisible(true);
        let _ = controller.NotifyParentWindowPositionChanged();
        if let Some(url) = initial_url {
            let target = HSTRING::from(url);
            if let Err(err) = core.Navigate(&target) {
                eprintln!("initial navigation to {url} failed: {err}");
            }
        }
    });
}

pub fn clear_browsing_data(webview: &Webview, on_done: Box<dyn FnOnce(Result<(), String>) + Send>) {
    let cb = Arc::new(std::sync::Mutex::new(Some(on_done)));
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let Ok(core) = platform_wv.controller().CoreWebView2() else {
            if let Some(f) = cb.lock().ok().and_then(|mut g| g.take()) {
                f(Err("Could not access browser engine".to_owned()));
            }
            return;
        };

        // Delete cookies synchronously first as belt-and-suspenders alongside ClearBrowsingDataAll.
        if let Ok(core2) = core.cast::<ICoreWebView2_2>() {
            if let Ok(mgr) = core2.CookieManager() {
                let _ = mgr.DeleteAllCookies();
            }
        }

        let started = core
            .cast::<ICoreWebView2_13>()
            .and_then(|c13| c13.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile2>());
        match started {
            Ok(profile2) => {
                let cb_done = Arc::clone(&cb);
                let res = profile2.ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(
                    Box::new(move |err_code| {
                        let outcome = if err_code.is_ok() {
                            Ok(())
                        } else {
                            Err(format!("Could not clear browser data ({err_code:?})"))
                        };
                        if let Some(f) = cb_done.lock().ok().and_then(|mut g| g.take()) {
                            f(outcome);
                        }
                        Ok(())
                    }),
                ));
                if let Err(err) = res {
                    if let Some(f) = cb.lock().ok().and_then(|mut g| g.take()) {
                        f(Err(format!("Could not clear browser data: {err}")));
                    }
                }
            }
            Err(err) => {
                if let Some(f) = cb.lock().ok().and_then(|mut g| g.take()) {
                    f(Err(format!("Browser profile API unavailable: {err}")));
                }
            }
        }
    });
}

unsafe fn attach_request_filter(
    core: &ICoreWebView2,
    environment: &ICoreWebView2Environment,
    adblock: Arc<AdblockState>,
    on_event: Arc<dyn Fn(HostEvent) + Send + Sync>,
) -> windows::core::Result<()> {
    let filter = HSTRING::from("*");
    match core.cast::<ICoreWebView2_22>() {
        Ok(core22) => {
            core22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &filter,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        }
        Err(_) => {
            core.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        }
    }

    let env = environment.clone();
    let last_emit_ms = Arc::new(AtomicU64::new(0));
    let mut token = 0i64;

    core.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let request = args.Request()?;

            let mut uri = PWSTR::null();
            request.Uri(&mut uri)?;
            let url = take_pwstr(uri);

            let lower = url.to_ascii_lowercase();
            if !(lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("ws://")
                || lower.starts_with("wss://"))
            {
                return Ok(());
            }

            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
            let _ = args.ResourceContext(&mut context);

            // Defense in depth: non-allowlisted documents (top-level or iframe) are always
            // answered with 403 even when ad blocking is Off.
            if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                if !policy::allows_in_app(&url) {
                    args.SetResponse(&forbidden_response(&env)?)?;
                }
                return Ok(());
            }

            if !adblock.enabled() {
                return Ok(());
            }

            // Fast-path clean `googlevideo.com` video/audio segments (hundreds per minute)
            // without COM `Source()` lookups, `adblock::Request` allocations, or regex scans.
            if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA
                && lower.contains("googlevideo.com/videoplayback")
                && !lower.contains("adformat=")
                && !lower.contains("&oad=")
                && !lower.contains("?oad=")
            {
                return Ok(());
            }

            let source = match &sender {
                Some(wv) => {
                    let mut src = PWSTR::null();
                    if wv.Source(&mut src).is_ok() {
                        take_pwstr(src)
                    } else {
                        url.clone()
                    }
                }
                None => url.clone(),
            };

            // Never ad-block Google/YouTube sign-in, cookie-rotation, or core playback
            // endpoints — filter-list false positives stall buffering and trigger
            // YouTube's "Experiencing interruptions?" notice.
            if is_auth_request(&lower, &url, &source) || is_essential_youtube_request(&lower) {
                return Ok(());
            }

            let mut method_pw = PWSTR::null();
            let method = if request.Method(&mut method_pw).is_ok() {
                take_pwstr(method_pw)
            } else {
                "GET".to_owned()
            };

            let parsed = match adblock::request::Request::new(
                &url,
                &source,
                request_type(context),
                &method,
            ) {
                Ok(parsed) => parsed,
                Err(_) => return Ok(()),
            };

            let blocked_by_list = blocker::should_block_request(&parsed);
            let blocked_by_endpoint = adblock.blocks_ad_endpoint_lower(&lower);

            if blocked_by_list || blocked_by_endpoint {
                let count = adblock.note_blocked();
                args.SetResponse(&blocked_subresource_response(&env, context)?)?;

                // Coalesce bursty tracker-block events (<= 4 updates/s) while firing instantly on first hit.
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                let prev = last_emit_ms.load(Ordering::Relaxed);
                if count == 1 || now_ms.saturating_sub(prev) >= 250 {
                    last_emit_ms.store(now_ms, Ordering::Relaxed);
                    on_event(HostEvent::BlockedCountChanged);
                }
            }
            Ok(())
        })),
        &mut token,
    )
}

/// True for Google/YouTube sign-in and session cookie-rotation requests that
/// must never be intercepted by ad-blocking filters.
fn is_auth_request(lower_url: &str, url: &str, source: &str) -> bool {
    policy::is_auth_url(url)
        || policy::is_auth_url(source)
        || lower_url.contains("rotatecookies")
        || lower_url.contains("accounts/checkconnection")
}

/// True for core YouTube playback, player, and non-ad telemetry endpoints that
/// third-party filter lists can falsely match and cause stalls or error popups.
fn is_essential_youtube_request(lower: &str) -> bool {
    if lower.contains("youtube.com/api/stats/playback")
        || lower.contains("youtube.com/api/stats/watchtime")
        || lower.contains("youtube.com/api/stats/atr")
        || lower.contains("youtube.com/generate_204")
        || lower.contains("youtube.com/s/player/")
        || lower.contains("youtube.com/youtubei/v1/log_event")
    {
        return true;
    }
    if lower.contains("youtube.com/api/stats/qoe") && !lower.contains("adformat=") {
        return true;
    }
    if lower.contains("youtube.com/youtubei/v1/player") && !lower.contains("/ad_break") {
        return true;
    }
    false
}

/// Returns benign synthetic responses for ad-blocked subresources so YouTube's
/// player does not enter retry loops or show "Experiencing interruptions?" popups.
/// Non-allowlisted `DOCUMENT` navigations still use [`forbidden_response`] (403).
unsafe fn blocked_subresource_response(
    environment: &ICoreWebView2Environment,
    context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
) -> windows::core::Result<ICoreWebView2WebResourceResponse> {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        let stream = SHCreateMemStream(Some(b"/* yip */"));
        return environment.CreateWebResourceResponse(
            stream.as_ref(),
            200,
            &HSTRING::from("OK"),
            &HSTRING::from("Content-Type: application/javascript; charset=utf-8\r\nCache-Control: no-store"),
        );
    }
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        let stream = SHCreateMemStream(Some(b""));
        return environment.CreateWebResourceResponse(
            stream.as_ref(),
            200,
            &HSTRING::from("OK"),
            &HSTRING::from("Content-Type: text/css; charset=utf-8\r\nCache-Control: no-store"),
        );
    }
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        let stream = SHCreateMemStream(Some(b"{}"));
        return environment.CreateWebResourceResponse(
            stream.as_ref(),
            200,
            &HSTRING::from("OK"),
            &HSTRING::from("Content-Type: application/json; charset=utf-8\r\nCache-Control: no-store"),
        );
    }
    environment.CreateWebResourceResponse(
        None::<&IStream>,
        204,
        &HSTRING::from("No Content"),
        &HSTRING::from("Cache-Control: no-store"),
    )
}

unsafe fn forbidden_response(
    environment: &ICoreWebView2Environment,
) -> windows::core::Result<ICoreWebView2WebResourceResponse> {
    let reason = HSTRING::from("Forbidden");
    let headers = HSTRING::from("Content-Type: text/plain; charset=utf-8");
    environment.CreateWebResourceResponse(None::<&IStream>, 403, &reason, &headers)
}

fn request_type(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        "stylesheet"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        "font"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        || context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH
    {
        "xhr"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET {
        "websocket"
    } else if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING {
        "ping"
    } else {
        "other"
    }
}

pub fn set_preferred_color_scheme(webview: &Webview, dark: bool) {
    let _ = webview.with_webview(move |platform_wv| unsafe {
        let Ok(core) = platform_wv.controller().CoreWebView2() else {
            return;
        };
        let Ok(core13) = core.cast::<ICoreWebView2_13>() else {
            return;
        };
        let Ok(profile) = core13.Profile() else {
            return;
        };
        let scheme = if dark {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
        } else {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
        };
        let _ = profile.SetPreferredColorScheme(scheme);
    });
}

pub fn go_back(webview: &Webview) {
    let _ = webview.with_webview(|platform_wv| unsafe {
        if let Ok(core) = platform_wv.controller().CoreWebView2() {
            let _ = core.GoBack();
        }
    });
}

pub fn go_forward(webview: &Webview) {
    let _ = webview.with_webview(|platform_wv| unsafe {
        if let Ok(core) = platform_wv.controller().CoreWebView2() {
            let _ = core.GoForward();
        }
    });
}

pub fn open_path(path: &Path) -> Result<(), String> {
    shell_open(&path.display().to_string())
}

pub fn reveal_path(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let text = path
        .to_str()
        .ok_or_else(|| "Cannot open this path".to_owned())?;
    // explorer.exe parses its own command line; reject shell metacharacters/quotes
    // rather than allowing argument injection through a crafted filename.
    if text.contains('"') || text.chars().any(|c| c.is_control()) {
        return Err("Cannot open this path".to_owned());
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{text}\""))
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("cannot open File Explorer: {err}"))
}

pub fn open_external(url: &str) -> Result<(), String> {
    shell_open(url)
}

fn shell_open(target: &str) -> Result<(), String> {
    let verb = HSTRING::from("open");
    let target = HSTRING::from(target);
    let result = unsafe {
        ShellExecuteW(
            None,
            &verb,
            &target,
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err("Windows could not open this item".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pip_sizing_handles_all_edges_and_projection() {
        let work = (0, 0, 1920, 1032);
        // Dragging bottom-right vertically on a Short smoothly grows width via projection.
        let br = compute_pip_sizing_rect(
            (1000, 300, 1248, 969),
            work,
            WMSZ_BOTTOMRIGHT,
            28,
            220,
            9.0 / 16.0,
        )
        .unwrap();
        assert_eq!((br.0, br.1), (1000, 300));
        assert!(br.2 - br.0 > 280);
        assert!(br.3 - br.1 <= 1032);

        // Dragging bottom edge straight down keeps top-left anchored and scales width.
        let bot = compute_pip_sizing_rect(
            (1000, 300, 1248, 869),
            work,
            WMSZ_BOTTOM,
            28,
            220,
            9.0 / 16.0,
        )
        .unwrap();
        assert_eq!((bot.0, bot.1), (1000, 300));
        assert!(bot.2 - bot.0 > 248);

        // Dragging right edge clamps height cleanly inside monitor work area.
        let right = compute_pip_sizing_rect(
            (1000, 300, 1900, 769),
            work,
            WMSZ_RIGHT,
            28,
            220,
            9.0 / 16.0,
        )
        .unwrap();
        assert!(right.3 - right.1 <= 1032);
    }
}
