# Cross-Platform Guide

Application state, layout calculations, ad-blocking logic, URL policy, downloading, and frontend assets are cross-platform. OS-specific integrations are confined to `src/platform/`.

## Implementation status

| Capability | Windows (`windows.rs`) | macOS (`macos.rs`) | Linux (`linux.rs`) |
| --- | --- | --- | --- |
| Frameless shell & floating panel | Complete (WebView2, Win32/DWM) | Tauri window; native hooks stubbed | Tauri window; native hooks stubbed |
| Native request ad blocking | `WebResourceRequested` + `adblock-rust` | Planned: `WKContentRuleList` | Planned: WebKitGTK `UserContentFilterStore` |
| In-page helper (cosmetic/skip/theme/PiP) | Complete (`add_WebMessageReceived`) | Script runs; native channel stubbed | Script runs; native channel stubbed |
| `yt-dlp` binary download | `yt-dlp.exe` | `yt-dlp_macos` | Arch-specific standalone `yt-dlp_linux*` |
| `ffmpeg` resolution | On-demand archive + `PATH` | System `ffmpeg` on `PATH` | System `ffmpeg` on `PATH` |
| Auto PiP suppression | PID + shell window class filter | Safely disabled (`true`) | Safely disabled (`true`) |

## Platform notes and limitations

- **Windows PiP exit surface repair:** `windows.rs` synchronously positions `WRY_WEBVIEW` containers and repairs WebView2 compositor bounds with visibility toggles plus `RedrawWindow` during the post-PiP settle checkpoints. macOS/Linux use the generic bounds path without WebView2-specific repair, so this defect class is Windows-only.
- **Live GUI verification:** the current development host verifies compilation/unit tests and helper JavaScript syntax; intermittent Shorts slot-selection and WebView2 maximize artifacts still require confirmation on a live Windows 10/11 WebView2 GUI session.

## Existing cross-platform safeguards

- `Cargo.toml` enables Tauri's `x11` and `dbus` features for Linux.
- WebView2 flags (`WEBVIEW_BROWSER_ARGS`) and `--windows-filenames` are gated to Windows.
- `icons/icon.icns` is tracked and bundled in `tauri.conf.json`.
- `assets/js/helper/` stringifies payloads sent to `window.webkit.messageHandlers.yip` to match WebKit handler expectations.
- Non-Windows `ffmpeg` setup reports clear system-installation guidance instead of fetching Windows binaries.

## Porting checklist

### macOS (`src/platform/macos.rs`)
1. Convert filter rules via `adblock-rust` to content-blocking JSON and compile with `WKContentRuleListStore`.
2. Register `WKScriptMessageHandler` named `"yip"` forwarding JSON strings to `platform::parse_helper_message`.
3. Apply `NSWindow` / `WKWebView` appearance for light/dark themes.
4. Wire native back/forward calls and history-change observers.

### Linux (`src/platform/linux.rs`)
1. Attach compiled rules via WebKitGTK `UserContentFilterStore` (or a web extension for per-request interception).
2. Register script message handler `"yip"` on `UserContentManager`.
3. Wire WebKitGTK back/forward, `notify::uri`, and `load-changed` signals.

## Packaging

With `tauri-cli` v2 installed, `cargo tauri build` uses `tauri.conf.json` to emit platform installers (`.msi` / NSIS `.exe`, `.app` / `.dmg`, `.AppImage` / `.deb`).

## Verification scope

Only the `x86_64-pc-windows-msvc` toolchain is verified on the current development host; macOS and Linux implementations are source-verified only. For the user-facing platform status and roadmap, see [EXPERIMENTAL.md](../EXPERIMENTAL.md).
