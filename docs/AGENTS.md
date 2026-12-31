# AGENTS.md
guide for contributors and coding agents working in this repository.

## Project overview

YIP is a cross-platform-ready desktop YouTube client built with **Tauri 2**, **Rust**, native OS webviews (WebView2 on Windows), and **`adblock-rust`**. UI chrome uses plain HTML, CSS, and JavaScript bundled directly from `frontend/` with no Node.js build step. External download binaries (`yt-dlp`, optional `ffmpeg`) are downloaded on demand at runtime and are never committed or embedded.

## Repository layout

```text
.github/workflows/          Multi-platform CI test and Tauri release build workflow
assets/
  starter_filters.txt       Built-in startup rules active before remote lists load
  js/helper/                In-page YouTube helper slices concatenated at compile time
capabilities/               Tauri ACL restricting privileged IPC to chrome and drawer
docs/                       Architecture, ad blocking, downloader, error codes, security, screenshots, AGENTS, ACKNOWLEDGEMENT
frontend/
  index.html                Document shell for both chrome and drawer views
  app.js                    Drawer routing, signature diffing, toast & confirm overlays
  css/                      base.css, drawer.css, downloads.css
  js/                       core.js, titlebar.js, panels/{ads,downloads,settings,external}.js
icons/                      PNG, ICO, and ICNS application icons
src/
  main.rs                   Binary entry point calling yip_lib::run()
  lib.rs                    Module declarations, IPC handler registration, Tauri startup
  setup.rs                  Window creation, YouTube webview callbacks, watchdogs, events
  shell.rs                  Layout sync, theme, panel state, PiP transitions, host events
  state.rs                  AppState, UiSnapshot, transient status and notice timers
  layout.rs                 Pure geometry calculations for chrome, YouTube, drawer, PiP
  theme.rs                  ThemeMode persistence and system resolution
  pip.rs                    PiP geometry persistence and Auto PiP preference
  app_data.rs               OS data directory paths and preference file helpers
  commands/                 mod.rs (core IPC) and downloads.rs (jobs, installers, file IPC)
  blocker/                  mod.rs (AdblockState/Engine), lists.rs, youtube.rs
  browser/                  mod.rs, policy.rs (URL allowlist), helper.rs (JS bridge)
  download/                 mod.rs, ytdlp.rs, metadata.rs, diagnose.rs, ffmpeg.rs, guard.rs, process.rs, quality.rs
  platform/                 mod.rs, windows.rs (WebView2/Win32), macos.rs & linux.rs stubs
EXPERIMENTAL.md             Platform preview status, limitations, and parity roadmap
LICENSE                     GNU General Public License v3.0
SECURITY.md                 User-facing security, privacy, and issue-reporting policy
```

## Build & verification commands

On Windows PowerShell, ensure MSVC (`vcvars64.bat`) is initialized when running Cargo if `link.exe` is not on `PATH`:

```powershell
# Unit tests
cargo test --offline

# Debug run with webview DevTools enabled
cargo run --features devtools

# Optimized release build
cargo build --release --offline

# Frontend syntax check (optional, if Node.js is installed)
node --check frontend/app.js
```

## Conventions

- **Keep files focused and modular.** Target roughly <= 1,000 lines per file; split new features into feature-specific modules under `src/commands/`, `src/download/`, `frontend/js/panels/`, or `assets/js/helper/`.
- **Keep comments concise.** Explain non-obvious constraints (threading, Win32 behavior, security invariants) rather than restating code.
- **Zero idle polling.** Push state changes from Rust via `UiSnapshot` on `yip://state`. Use event listeners and one-shot timers instead of polling loops.
- **Lock recovery.** Use `.lock().unwrap_or_else(|e| e.into_inner())` instead of `.expect(...)` on mutexes; release builds use `panic = "abort"`.
- **No Node bundler required.** Any new JS/CSS file under `frontend/` must be linked directly in `frontend/index.html` and match the CSP (`default-src 'self'`).
- **Keep `assets/js/helper/*.js` in a single IIFE.** `src/browser/helper.rs` joins those files with `concat!`; preserve statement boundaries and opening/closing IIFE braces in `01-adblock.js` and `04-shell.js`.

## Security invariants

1. **IPC isolation:** Never grant Tauri capabilities to the `youtube` webview (`capabilities/chrome.json`).
2. **Helper origin check:** Validate helper messages via `policy::is_youtube_page` and `platform::parse_helper_message`.
3. **YouTube-only navigation:** All navigation, new-window, and subdocument checks must route through `browser::policy`. Keep Google sign-in allowances restricted to auth hosts.
4. **History-restricted file IPC:** `open_path`, `reveal_path`, and `delete_downloaded_file` must verify target paths against `downloads.json` history before touching the filesystem or OS shell.
5. **Safe DOM rendering:** Render dynamic strings in `frontend/` via `textContent`, never `innerHTML`.
6. **Sanitized errors:** Never surface raw `yt-dlp` tracebacks or OS errors in UI error cards; classify through `src/download/diagnose.rs` with an Error ID documented in `docs/ERROR_CODES.md`, and log raw details to `<app_data>/downloader-errors.log`.

## Platform boundaries

Isolate OS-specific APIs inside `src/platform/`. When adding a function to `src/platform/mod.rs`, add matching implementations or stubs in `windows.rs`, `macos.rs`, and `linux.rs`.

## Git & workspace hygiene

Submit commits and pull requests to the **`dev`** branch (`master` tracks tested releases). Do not commit downloaded media, local tool binaries, logs, IDE settings, or agent directories (`.freebuff/`, `.vscode/`, `.cursor/`, `.claude/`, `.codex/`, `.cloud-attachments/`, `yt links/`, `vendor/`, `target/`, `gen/`). Keep `.gitignore` updated when introducing new local tooling.
