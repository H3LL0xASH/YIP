# Architecture

YIP separates privileged desktop control, floating tool surfaces, and remote web content across three dedicated webview surfaces orchestrated by an event-driven Rust core.

## Component topology

```mermaid
flowchart TB
    subgraph Main["Main Window (frameless)"]
        Chrome["chrome webview (title bar & controls)"]
        YouTube["youtube webview (remote content)"]
    end

    Drawer["drawer_window (owned floating overlay)"]
    State["AppState (single source of truth)"]
    Shell["shell.rs (layout, theme, PiP, events)"]
    Cmds["commands/ (IPC handlers)"]
    Setup["setup.rs (init, watchdogs, window events)"]
    Adblock["blocker/ (adblock-rust + filter loader)"]
    DL["download/ (yt-dlp, metadata, diagnose, ffmpeg, guard)"]
    Platform["platform/ (OS adapter)"]

    Chrome -- "invoke()" --> Cmds
    Drawer -- "invoke()" --> Cmds
    Cmds --> Shell
    Cmds --> DL
    Cmds --> Adblock
    Setup --> Shell
    Shell --> State
    State -- "yip://state" --> Chrome
    State -- "yip://state" --> Drawer
    YouTube -- "WebMessage (origin-checked)" --> Platform
    Platform --> Shell
    Platform --> Adblock
```

## Webview roles

- **`chrome`** — Local navigation, status, batch download indicator, and window controls rendered from `frontend/index.html?view=chrome`. Never overlaps the `youtube` webview.
- **`drawer_window` / `drawer`** — Owned borderless window (`WindowBuilder::parent`) created during startup and kept hidden when inactive. Keeping the WebView2 instance warm eliminates panel-open initialization latency and avoids synchronous window creation deadlocks inside IPC handlers on Windows. Position updates are deduplicated and applied via a single native `SetWindowPos`.
- **`youtube`** — Starts on `about:blank` until WebView2 hooks, color scheme, and bounds are attached, then navigates to YouTube with `IsVisible = true`, backed by startup blank-surface watchdogs. Holds no Tauri IPC capabilities.

All webviews share one browser profile directory with Windows-only Chromium flags (`platform::WEBVIEW_BROWSER_ARGS`) configured to reduce retained renderer memory while preserving hardware video decoding.

## State and event flow

```mermaid
sequenceDiagram
    participant UI as chrome / drawer
    participant Rust as Rust Core (AppState)
    participant Worker as Background Thread
    participant YT as youtube webview

    UI->>Rust: Tauri IPC command
    Rust->>Worker: Spawn job (download / probe / filter load)
    Worker-->>Rust: Progress / completion callback
    Rust->>UI: emit UiSnapshot on yip://state
    YT-->>Rust: Native WebMessage (origin verified)
    Rust->>YT: Main-thread eval / layout / cosmetic CSS
```

- `AppState` holds authoritative application state; snapshots are pushed only when state changes (no UI polling loop).
- Transient title-bar notifications and panel toast notices expire via generation-guarded one-shot timers.
- Blocked-request counters coalesce burst updates (`>= 250 ms` after the first hit).
- Clean media segment requests (`googlevideo.com/videoplayback` without ad query markers) bypass expensive source lookups and filter evaluation.
- Panel updates render into a `DocumentFragment` and swap via `replaceChildren` with `overflow-anchor: none` to avoid scroll resets during live progress updates.

## Threading model

| Subsystem | Thread | Ownership & safety |
| --- | --- | --- |
| Tauri windows & webviews | Main UI thread | Mutated via main thread or `run_on_main_thread` |
| `adblock::Engine` | Main UI thread (`thread_local!`) | `!Send`/`!Sync`; lock-free checks in request filter |
| `AdblockState` | Shared `Arc` | Atomic mode/progress/count flags + status mutex |
| Filter list loader (`blocker/lists.rs`) | `yip-filter-loader` | Parses rules off-thread; moves `PreparedEngine` once to UI thread |
| Tool availability probe (`setup.rs`) | `yip-tool-probe` | Runs version checks off-thread after fast startup existence check |
| Download workers (`download/ytdlp.rs`) | `yip-download` | Cooperative `AtomicBool` pause/cancel signals |
| Tool installers (`ytdlp.rs`, `ffmpeg.rs`) | `yip-ytdlp-setup`, `yip-ffmpeg-setup` | Stream progress callbacks to `AppState` |

All shared mutexes recover from poison via `unwrap_or_else(|e| e.into_inner())` so a worker panic cannot abort release builds compiled with `panic = "abort"`.

## Theme synchronization

On theme change (explicit selection or OS `ThemeChanged` under `System`), `shell::apply_theme_mode` updates:

1. Main and drawer window themes and background colors.
2. Native webview `PreferredColorScheme`.
3. `chrome` and `drawer` via `data-theme="light|dark"`.
4. YouTube's `PREF` cookie `f6` bitmask and root theme state via `window.__yipSetTheme(dark)`.

## Picture-in-Picture transitions

- PiP enter/exit is two-phase: the Rust side awaits `__yipPreparePip` via `eval_then` before resizing the native window, then calls `__yipFinishPip` after layout settles.
- While `yip-pip-locking` / the `PIP_PIN_MS` pin window is active on Shorts, the helper locks the active slot and `/shorts/<id>` identity: it pins the scroller to the locked slot element, blocks competing `scrollTo`/`scrollBy`/`scrollIntoView`/`scrollTop` mutations, rejects conflicting `history.pushState`/`replaceState` changes, and restores/re-aligns the locked short if YouTube still switches it. Deliberate wheel/drag/key navigation clears the pin first.
- The Shorts PiP stylesheet forces black backgrounds across the scroller, slots, player, and active video so a 9:16 video cannot expose non-black page chrome in narrow PiP layouts.
- On Windows, `shell::schedule_relayout_settle_repair` reasserts native child bounds after exit and triggers a hard WebView2 surface repair (`SetBounds` bounce, visibility toggle, `RedrawWindow` on the window tree) once maximize has settled, with follow-up redraws; this addresses stale compositor/swapchain state that can otherwise leave the viewport at PiP dimensions.

## Helper script assembly

`assets/js/helper/` splits the in-page script by concern (`01-adblock.js`, `02-theme-nav.js`, `03-pip.js`, `04-shell.js`) and `src/browser/helper.rs` joins them at compile time with `concat!`. Remote content communicates exclusively over the native host message channel (`window.chrome.webview.postMessage` on Windows; `window.webkit.messageHandlers.yip` on WebKit platforms), strictly validated by origin and message allowlist.

## Release optimization profile

- External downloader binaries are fetched on demand rather than embedded.
- Tauri brotli compression is disabled (`frontend/` assets are small).
- `[profile.release]` configures `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, and `strip = true`.
