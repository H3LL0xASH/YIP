//! Picture-in-picture mode: shrinks the main window into a compact
//! always-on-top 16:9 mini player while the same YouTube video keeps playing.
//!
//! Multi-monitor aware: computes the bottom-right anchor from the active
//! monitor's origin and size instead of assuming `(0, 0)`.

use tauri::{PhysicalPosition, PhysicalSize, Window};

use crate::app_data;
use crate::layout;

const AUTO_PIP_PREF: &str = "auto-pip.txt";

pub fn load_auto_pip() -> bool {
    app_data::read_pref(AUTO_PIP_PREF)
        .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1"))
        .unwrap_or(false)
}

pub fn save_auto_pip(enabled: bool) {
    app_data::write_pref(AUTO_PIP_PREF, if enabled { "on" } else { "off" });
}

/// Default mini player video aspect ratio (16:9).
pub const DEFAULT_ASPECT: f64 = 16.0 / 9.0;

/// Default mini player logical width (compact 16:9 384x216 video + 28px bar, edge-to-edge).
pub const WIDTH: f64 = 384.0;

const PORTRAIT_WIDTH: f64 = 248.0;
const SQUARE_WIDTH: f64 = 300.0;
const MAX_VIDEO_HEIGHT: f64 = 480.0;
const MIN_VIDEO_HEIGHT: f64 = 120.0;

const SCREEN_MARGIN: f64 = 24.0;
const TASKBAR: f64 = 56.0;

/// Main-window geometry remembered before entering PiP.
#[derive(Clone, Copy, Debug)]
pub struct SavedWindow {
    pub position: Option<PhysicalPosition<i32>>,
    pub size: Option<PhysicalSize<u32>>,
    pub normal_rect: Option<(i32, i32, i32, i32)>,
    pub maximized: bool,
}

/// Clamps video aspect ratio (`width / height`) to sensible PiP bounds.
pub fn clamp_aspect(aspect: f64) -> f64 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.45, 2.4)
    } else {
        DEFAULT_ASPECT
    }
}

/// Computes the logical `(w, h)` outer PiP size for a given video aspect ratio.
/// Portrait Shorts use a compact vertical frame; landscape videos keep 16:9 sizing.
pub fn mini_size(aspect: f64) -> (f64, f64) {
    let a = clamp_aspect(aspect);
    let base_w = if a < 0.85 {
        PORTRAIT_WIDTH
    } else if a < 1.15 {
        SQUARE_WIDTH
    } else {
        WIDTH
    };
    let mut vw = base_w;
    let mut vh = (vw / a).round();
    if vh > MAX_VIDEO_HEIGHT {
        vh = MAX_VIDEO_HEIGHT;
        vw = (vh * a).round().max(layout::MIN_PIP_W);
    } else if vh < MIN_VIDEO_HEIGHT {
        vh = MIN_VIDEO_HEIGHT;
        vw = (vh * a).round().max(layout::MIN_PIP_W);
    }
    (vw, vh + layout::PIP_TITLE_BAR_H)
}

/// Computes the bottom-right logical position of a `w x h` mini player within a
/// monitor rectangle starting at `(origin_x, origin_y)`.
pub fn mini_position_for(
    origin_x: f64,
    origin_y: f64,
    monitor_w: f64,
    monitor_h: f64,
    w: f64,
    h: f64,
) -> (f64, f64) {
    let x = origin_x + (monitor_w - w - SCREEN_MARGIN).max(0.0);
    let y = origin_y + (monitor_h - h - TASKBAR - SCREEN_MARGIN).max(0.0);
    (x, y)
}

pub fn remember(window: &Window) -> SavedWindow {
    SavedWindow {
        position: window.outer_position().ok(),
        size: window.inner_size().ok(),
        normal_rect: crate::platform::get_normal_rect(window),
        maximized: window.is_maximized().unwrap_or(false),
    }
}

fn active_monitor_logical(window: &Window) -> (f64, f64, f64, f64, f64) {
    let scale = window.scale_factor().unwrap_or(1.0);
    window
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let s = m.scale_factor();
            let p = m.position();
            let sz = m.size();
            (
                p.x as f64 / s,
                p.y as f64 / s,
                sz.width as f64 / s,
                sz.height as f64 / s,
                s,
            )
        })
        .unwrap_or((0.0, 0.0, 1280.0, 720.0, scale))
}

fn fit_size_to_monitor(aspect: f64, mon_w: f64, mon_h: f64) -> (f64, f64) {
    let a = clamp_aspect(aspect);
    let (mut lw, mut lh) = mini_size(a);
    let max_h = (mon_h - TASKBAR - SCREEN_MARGIN).max(MIN_VIDEO_HEIGHT + layout::PIP_TITLE_BAR_H);
    let max_w = (mon_w - SCREEN_MARGIN).max(layout::MIN_PIP_W);
    if lh > max_h {
        let vh = (max_h - layout::PIP_TITLE_BAR_H).max(MIN_VIDEO_HEIGHT);
        lw = (vh * a).round().max(layout::MIN_PIP_W);
        lh = vh + layout::PIP_TITLE_BAR_H;
    }
    if lw > max_w {
        lw = max_w;
        lh = (lw / a).round().max(MIN_VIDEO_HEIGHT) + layout::PIP_TITLE_BAR_H;
    }
    (lw, lh)
}

/// Computes the physical `(x, y, w, h)` rectangle for entering PiP on the active monitor.
pub fn target_physical_rect(window: &Window, aspect: f64) -> (i32, i32, i32, i32) {
    let (ox, oy, mon_w, mon_h, mon_scale) = active_monitor_logical(window);
    let (lw, lh) = fit_size_to_monitor(aspect, mon_w, mon_h);
    let (lx, ly) = mini_position_for(ox, oy, mon_w, mon_h, lw, lh);
    (
        (lx * mon_scale).round() as i32,
        (ly * mon_scale).round() as i32,
        (lw * mon_scale).round() as i32,
        (lh * mon_scale).round() as i32,
    )
}

/// Resizes an already-open PiP window to match a new video aspect ratio while
/// anchoring its bottom-right corner inside the active monitor.
pub fn resize_anchored_rect(window: &Window, aspect: f64) -> (i32, i32, i32, i32) {
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return target_physical_rect(window, aspect);
    };
    let (ox, oy, mon_w, mon_h, mon_scale) = active_monitor_logical(window);
    let (lw, lh) = fit_size_to_monitor(aspect, mon_w, mon_h);
    let pw = (lw * mon_scale).round() as i32;
    let ph = (lh * mon_scale).round() as i32;
    let right = pos.x + size.width as i32;
    let bottom = pos.y + size.height as i32;
    let min_x = (ox * mon_scale).round() as i32;
    let min_y = (oy * mon_scale).round() as i32;
    let max_x = ((ox + mon_w) * mon_scale).round() as i32 - pw;
    let max_y = ((oy + mon_h - TASKBAR) * mon_scale).round() as i32 - ph;
    let x = (right - pw).clamp(min_x, max_x.max(min_x));
    let y = (bottom - ph).clamp(min_y, max_y.max(min_y));
    (x, y, pw, ph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_window_stays_inside_monitor() {
        let h = 216.0 + layout::PIP_TITLE_BAR_H;
        assert_eq!(mini_position_for(0.0, 0.0, 1920.0, 1080.0, WIDTH, h), (1512.0, 756.0));
        assert_eq!(mini_position_for(1920.0, 0.0, 1920.0, 1080.0, WIDTH, h), (3432.0, 756.0));
        assert_eq!(mini_position_for(0.0, 0.0, 200.0, 200.0, WIDTH, h), (0.0, 0.0));
    }

    #[test]
    fn mini_size_adapts_for_shorts_and_landscape() {
        assert_eq!(mini_size(16.0 / 9.0), (384.0, 244.0));
        let (sw, sh) = mini_size(9.0 / 16.0);
        assert_eq!(sw, 248.0);
        assert_eq!(sh, 441.0 + layout::PIP_TITLE_BAR_H);
        assert_eq!(mini_size(1.0), (300.0, 300.0 + layout::PIP_TITLE_BAR_H));
        assert!(mini_size(0.45).1 <= MAX_VIDEO_HEIGHT + layout::PIP_TITLE_BAR_H);
        assert!(mini_size(2.4).0 >= layout::MIN_PIP_W);
    }
}
