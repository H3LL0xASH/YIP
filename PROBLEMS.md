# Known Problems & Handoff Notes

Latest live-verified fixes (Windows 11 / WebView2 debug probes `task-2531` and `task-2550`):

1. **Shorts switching main window <-> PiP — FIXED (live-verified):**
   - Root cause: resizing `#shorts-container` while sibling `.reel-video-in-sequence-new` slots remained in layout changed `scrollTop / slotHeight` and triggered native `scroll` events, moving `#shorts-player` to an adjacent slot (`2 -> 1` on enter, `2 -> 3` on exit) even when `history.replaceState` and `scrollTop` setters were blocked.
   - Fix in [03-pip.js](assets/js/helper/03-pip.js): `html.yip-pip-locking` now hides all sibling slots (`display: none !important`) and sets `overflow: hidden` during enter/exit resize, suppresses capture-phase `scroll`/`scrollend` events (`blockLockedScrollEvent`), spoofs `scroller.scrollTop` getter to `lockedSlotIdx * clientHeight` while isolated, and atomically restores `scrollTop` in the same JS turn sibling slots reappear (`releaseShortsIsolation`).
   - Verified across enter PiP, exit normal, and exit maximized: exact same `spSlotId`, video ID, and `blob:` `currentSrc` held (`bKY372gwZB8` slot `2` in `task-2531`; `LohSq3RTJq0` slot `13` in `task-2550`).
   - Follow-up note: inside `task-2550`, clicking YouTube's `#navigation-button-down` inside PiP once skipped `slot 1 -> slot 13` (separate YouTube feed behavior, though exit still preserved `slot 13` cleanly).

2. **Title-bar Shorts `^`/`v` arrows (and SVG sun/moon/restore icons) — FIXED (live-verified):**
   - Root cause: assigning `svgEl.hidden = false` in JS does **not** remove the `hidden` attribute on `SVGElement` in WebView2, so `[hidden] { display: none !important; }` kept `icon-prev-short` at `display: none` (`prevShortHidden: false, prevShortDisplay: "none"` in `task-2495`).
   - Fix in [titlebar.js](frontend/js/titlebar.js) & [core.js](frontend/js/core.js): switched all `<svg>` toggles to `toggleAttribute('hidden', ...)`. Live probe verified `prevShortDisplay: "block"`, `btnPrevDisplay: "flex"`, `btnPrevTitle: "Previous Short"`.

3. **Unmaximized window not resizable — FIXED (live-verified geometry):**
   - Root cause: `chrome` and `youtube` covered 100% of the borderless client area, so Windows never delivered `WM_NCHITTEST` to the main HWND.
   - Fix in [layout.rs](src/layout.rs), [shell.rs](src/shell.rs), [setup.rs](src/setup.rs), and [windows.rs](src/platform/windows.rs): added `frame_inset` (`4px` normal, `3px` PiP, `0px` maximized/fullscreen) and handled `WM_NCHITTEST` directly in `pip_wndproc` (`7px` edge / `14px` corner). Live probe verified exact `5px` physical inset on normal, `4px` on PiP, and `0px` on maximized.

4. **PiP -> full window `~384x216` viewport glitch:**
   - Mitigated by `settle_webview_surface` (`SetBounds` bounce, `SetIsVisible(false -> true)` with focus preservation, `RedrawWindow` without `RDW_ERASE` on container), `SWP_FRAMECHANGED` after `ShowWindow(SW_MAXIMIZE)`, `g.maximized = true`, and `sync_window_flags` on `WindowEvent::Resized`.
   - Live probes showed clean `1920x980` maximized bounds every run; if it ever recurs intermittently, follow the diagnostic checks in section 2 below.

Original notes follow for context.

Two intermittent issues remain unverified in live GUI usage after the latest mitigations and need direct reproduction/confirmation on Windows 10/11 with WebView2.

## 1. Shorts changing video when switching main window <-> PiP

- **Symptoms:** Entering PiP from Shorts or returning to the main window occasionally advances or reverts to an adjacent Short (reported as changing on enter and exit).
- **Root cause context (2026 YouTube Shorts DOM):**
  - YouTube no longer sets `[is-active]` on `ytd-reel-video-renderer`. One reused `#reel-video-renderer` (holding `#shorts-player video`) moves across `.reel-video-in-sequence-new` slots inside `div#shorts-container` (`overflow-y: scroll`).
  - At `1280x748` full window, `#shorts-container` is `~692px` tall (`slot = 652px`, `gap = 16px`, `stride = 668px`). In PiP (`248x442`), `100vh` CSS makes `stride = 442px`. Below `~600px` width, YouTube collapses `.navigation-container` and `#navigation-button-up/down` to `0x0`.
  - Earlier automated WebView2 probe history:
    - `task-2207`: slot `2` (`scrollTop=1336`) entered PiP on slot `1` (`scrollTop=952`, `_5iuLViOnP4`).
    - `task-2279`: `innerHTML` SVG creation threw a Trusted Types `TypeError` (fixed via `createElementNS`), blocking wheel/drag listeners; direct exit drifted slot `3 -> 5`.
    - `task-2293` / `task-2304`: wheel `2 -> 3` and drag `3 -> 4` worked, but CSS `overflow-anchor` + resize jumped `scrollTop` to `5236`/`7308`, overwriting `lockedSlotIdx` to `7` (`4 -> 7`).
    - `task-2315` (after `overflow-anchor: none`, `pinnedSlotIdx`, and scroll pin): wheel `1 -> 2` (`xVp6oVK8nXI`, `scrollTop=884`), drag `2 -> 3` (`dXPWfzIFS5Y`, `scrollTop=1326`), exit `3 -> 3` (`dXPWfzIFS5Y`, `scrollTop=2004`). **One remaining flake:** `SLOT2_FULL` (`spSlot="2"`, `xVp6oVK8nXI`) landed on `IN_PIP` (`spSlot="1"`, `6JIBatupDHA`).
- **Mitigations now in [03-pip.js](assets/js/helper/03-pip.js) & [shell.rs](src/shell.rs):**
  - Ordered two-phase transition via `platform::eval_then` (`__yipPreparePip` completes before native window resize).
  - Removed redundant `window.__yipSetPip` call right before `window.__yipFinishPip` in `enter_pip_internal` / `exit_pip_internal` by switching to `sync_window_flags`.
  - `alignLockedSlot()` now runs immediately inside `__yipPreparePip(true)` as well as `__yipPreparePip(false)` (previously skipped on enter).
  - `shortsFinishTimer` now matches `slotPinUntil` (`PIP_PIN_MS = 2200ms`; previously cleared `pinnedSlotIdx` at `1250ms`).
  - Zeroed `#shorts-inner-container` gap/padding and `ytd-reel-video-renderer` height/margin in `html.yip-pip-shorts` so `stride` matches `100vh`.
  - Recorded `lockedVideoId` from `/shorts/<id>` and blocked `syncPipDom()`/`rememberShortsSlot()` from overwriting lock state during `slotPinUntil` or `shortNavBusyUntil`.
- **Next steps if it still reproduces:**
  1. Log `lockedSlotIdx`, `lockedVideoId`, live `location.pathname`, `scroller.scrollTop`, `scroller.clientHeight`, and slot `0/1` tops on every `resize` and `scroll` event during the first `2500ms` after enter/exit.
  2. Check whether YouTube's `IntersectionObserver` fires during the single frame between `yip-pip-shorts` CSS applying and `set_pip_transition` finishing, causing `history.replaceState` to switch videos before `onShortsScrollPin` runs.
  3. Alternative approaches to evaluate:
     - Temporarily pause YouTube's scroll reactions by guarding `scrollTo`/`scrollBy`/`scrollIntoView` on `#shorts-container` during `yip-pip-locking` (or keeping a hidden non-resizing scroll position snapshot and restoring by `videoId` if `/shorts/<id>` changes unexpectedly during transition).
     - Test native WebView2 / Chromium Document Picture-in-Picture or moving `<video>` to a separate lightweight overlay so `#shorts-container` is never resized.

## 2. PiP -> full window sometimes stuck at ~384x216 in top-left corner

- **Symptoms:** After exiting PiP into a maximized window (`"Back to the full window"` on title bar), the `youtube` webview occasionally renders only in a `~384x216` rectangle at the top-left corner over pure black (`#000000`), with no masthead/sidebar/scrollbar (screenshot `media_1798659224061_bbbcee0e.jpg`). An earlier light-theme screenshot (`media_1798648784095_48fee2de.png`) showed the full masthead and scrollbar compressed into the same `~384x216` box, pointing to a stale WebView2/compositor bounds or swapchain state rather than only CSS.
- **Note on `media_1798659224061_bbbcee0e.jpg`:** A thin strip on the left edge (`x ~ 0..38`, below the title bar) also showed text from the window behind YIP, suggesting an unpainted/stale DWM surface during the `SW_MAXIMIZE` transition from the small borderless PiP window.
- **Mitigations now in [windows.rs](src/platform/windows.rs) & [shell.rs](src/shell.rs):**
  - `reset_webview_surface` now performs a `1px` `controller.SetBounds` dirty-bounce (`wi - 1` -> `wi`) followed by `SetIsVisible(true)` and `NotifyParentWindowPositionChanged()`, because WebView2 can skip swapchain resize when given the exact same `RECT` written immediately before by `relayout`.
  - Removed duplicate `sync_page_flags` (`__yipSetPip(false)`) racing with `eval_fast("window.__yipFinishPip?.(false)")` in `exit_pip_internal`.
- **Next steps if it still reproduces:**
  1. Immediately after `exit_pip_internal` (and at `300ms` / `1000ms`), capture and log:
     - `GetWindowRect` and `GetClientRect` of the main HWND
     - `GetWindowRect` of `wry`'s `container` (`controller.ParentWindow`)
     - `controller.Bounds()`
     - `GetWindowRect` of the `GW_CHILD` Chromium compositor HWND (read-only)
     - `document.documentElement.className`, `window.innerWidth`, `window.innerHeight`, and `#movie_player` bounding rect
  2. If `container` and `controller.Bounds()` are full-size (`1920x1048`) while rendered pixels stay `~384x216`, test toggling `controller.SetIsVisible(false)` then `true` or calling `RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_ALLCHILDREN)` after `SW_MAXIMIZE` settles.
  3. If `document.documentElement.className` still contains `yip-pip-watch`, check whether `eval_then("__yipPreparePip?.(false)")` or an older `eval_fast` script ran out of order.

## 3. Minor visual note

- In `media_1798659224056_d4d2b880.jpg`, light-grey top/bottom bars around the SRK Short appear baked into that reposted video's frame (YIP's PiP background is `#000`). Confirm on a full-bleed 9:16 Short whether any non-black bars appear.

## Verified working (do not regress)

- Trusted-Types-safe DOM creation on YouTube (no `innerHTML` with SVG/HTML strings).
- Shorts PiP mouse wheel (1 Short per gesture/inertia tail), vertical pointer drag, touch swipe, and `ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight`/`Space` keyboard controls.
- Title-bar drag (`mousedown` + `3px` threshold), maximize/restore double-click, 8-edge/corner smooth aspect-locked PiP resize, and true OS borderless fullscreen (`F11` and HTML5 fullscreen).
- Watch PiP Settings gear kept visible/scrollable with Theater mode, info-card (`i`) button, teaser banner, and endscreen overlays hidden.
- Shorts PiP title-bar prev/next buttons switch to Up/Down chevrons while long videos keep `|<` / `>|`; all four rounded overlay buttons are removed.
