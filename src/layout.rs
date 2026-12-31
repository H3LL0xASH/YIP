//! Pure geometry calculations for the multi-webview + floating panel layout.
//!
//! Layout rules:
//! - `chrome` webview: never overlaps `youtube`.
//!   - Normal mode: slim 32 px top bar `(0, 0, w, TITLE_BAR_H)`.
//!   - PiP mode:    compact 28 px mini title bar `(0, 0, w, PIP_TITLE_BAR_H)`.
//! - `youtube` webview: always fills the entire stage edge-to-edge below `chrome`.
//!   Opening a floating panel **never** shrinks, hides, or reloads YouTube.
//! - `drawer` floating window: owned borderless card anchored to the top-right
//!   below the title bar, floating directly above YouTube.

/// Logical height of the normal mode title bar.
pub const TITLE_BAR_H: f64 = 32.0;

/// Logical height of the compact always-visible PiP mini title bar.
pub const PIP_TITLE_BAR_H: f64 = 28.0;

/// Default logical width and max height of the floating panel.
pub const DRAWER_W: f64 = 348.0;
pub const DRAWER_MAX_H: f64 = 620.0;
pub const DRAWER_MARGIN: f64 = 8.0;

/// Minimum window inner size in normal mode.
pub const MIN_NORMAL_W: f64 = 860.0;
pub const MIN_NORMAL_H: f64 = 520.0;

/// Minimum window inner size in picture-in-picture mode (compact enough for portrait Shorts).
pub const MIN_PIP_W: f64 = 220.0;
pub const MIN_PIP_H: f64 = 120.0 + PIP_TITLE_BAR_H;

/// Logical rectangle `(x, y, width, height)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub const NORMAL_BORDER: f64 = 4.0;
pub const PIP_BORDER: f64 = 3.0;

pub fn frame_inset(maximized: bool, fullscreen: bool, pip_active: bool) -> f64 {
    if maximized || fullscreen {
        0.0
    } else if pip_active {
        PIP_BORDER
    } else {
        NORMAL_BORDER
    }
}

pub fn chrome_rect(window_w: f64, pip_active: bool, inset: f64) -> LogicalRect {
    let b = inset.max(0.0);
    LogicalRect {
        x: b,
        y: b,
        w: (window_w - b * 2.0).max(1.0),
        h: if pip_active {
            PIP_TITLE_BAR_H
        } else {
            TITLE_BAR_H
        },
    }
}

pub fn youtube_rect(window_w: f64, window_h: f64, pip_active: bool, inset: f64) -> LogicalRect {
    let b = inset.max(0.0);
    let bar_h = if pip_active {
        PIP_TITLE_BAR_H
    } else {
        TITLE_BAR_H
    };
    LogicalRect {
        x: b,
        y: b + bar_h,
        w: (window_w - b * 2.0).max(1.0),
        h: (window_h - bar_h - b * 2.0).max(1.0),
    }
}

/// Computes the floating drawer window rectangle in desktop logical coordinates,
/// given the main window's inner origin `(origin_x, origin_y)` and inner size.
pub fn drawer_rect(origin_x: f64, origin_y: f64, window_w: f64, window_h: f64) -> LogicalRect {
    let w = DRAWER_W.min((window_w - 32.0).max(260.0));
    let avail_h = (window_h - TITLE_BAR_H - DRAWER_MARGIN * 2.0).max(160.0);
    let h = DRAWER_MAX_H.min(avail_h);
    let x = origin_x + (window_w - w - DRAWER_MARGIN).max(0.0);
    let y = origin_y + TITLE_BAR_H + DRAWER_MARGIN;
    LogicalRect { x, y, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_always_fills_below_titlebar() {
        assert_eq!(
            youtube_rect(1280.0, 720.0, false, 0.0),
            LogicalRect { x: 0.0, y: 32.0, w: 1280.0, h: 688.0 }
        );
        assert_eq!(
            chrome_rect(1280.0, false, 0.0),
            LogicalRect { x: 0.0, y: 0.0, w: 1280.0, h: 32.0 }
        );
        assert_eq!(
            youtube_rect(1280.0, 720.0, false, 4.0),
            LogicalRect { x: 4.0, y: 36.0, w: 1272.0, h: 680.0 }
        );
        assert_eq!(frame_inset(true, false, false), 0.0);
        assert_eq!(frame_inset(false, true, false), 0.0);
        assert_eq!(frame_inset(false, false, false), NORMAL_BORDER);
        assert_eq!(frame_inset(false, false, true), PIP_BORDER);
    }

    #[test]
    fn floating_drawer_anchors_top_right_below_titlebar() {
        assert_eq!(
            drawer_rect(100.0, 50.0, 1280.0, 720.0),
            LogicalRect { x: 1024.0, y: 90.0, w: 348.0, h: 620.0 }
        );
        let short = drawer_rect(0.0, 0.0, 900.0, 520.0);
        assert_eq!(short.h, 472.0);
        assert_eq!(short.x, 544.0);
        assert_eq!(short.y, 40.0);
    }

    #[test]
    fn pip_keeps_compact_title_bar_above_video() {
        assert_eq!(
            chrome_rect(384.0, true, 0.0),
            LogicalRect { x: 0.0, y: 0.0, w: 384.0, h: 28.0 }
        );
        assert_eq!(
            youtube_rect(384.0, 244.0, true, 0.0),
            LogicalRect { x: 0.0, y: 28.0, w: 384.0, h: 216.0 }
        );
    }
}
