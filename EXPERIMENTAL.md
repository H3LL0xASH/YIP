# Experimental Platforms & Roadmap

YIP is currently developed and tested primarily on **Windows x64**. Because the project uses **Tauri 2** with OS-specific adapters isolated under `src/platform/`, builds are generated automatically for additional platforms as experimental previews while native support is phased in.

## Platform Status

| Platform | Target | CI Status | Release Status |
| --- | --- | --- | --- |
| **Windows x64** | `x86_64-pc-windows-msvc` | Tested & built | **Primary (Alpha)** — published in releases |
| **Windows ARM64** | `aarch64-pc-windows-msvc` | Cross-compiled | **Experimental** — published in releases; needs hardware testing |
| **macOS (Apple Silicon & Intel)** | `aarch64-apple-darwin`, `x86_64-apple-darwin` | Unit-test compile check only | **Not published yet** — native adapter stubbed |
| **Linux x64** | `x86_64-unknown-linux-gnu` | Unit-test compile check only | **Not published yet** — native adapter stubbed |

## Current Limitations Outside Windows x64

### macOS & Linux (`src/platform/macos.rs`, `src/platform/linux.rs`)
- **What should work:** Application window, YouTube page loading, title bar navigation/theme UI, floating panel window, settings persistence, and `yt-dlp` downloading (with `ffmpeg` installed via system package manager).
- **Not yet implemented:**
  - Native network ad blocking (`adblock-rust` is not yet wired to WebKit `WKContentRuleList` or WebKitGTK `UserContentFilterStore`).
  - Native helper message bridge (live playing-state PiP highlight, title sync, in-page keyboard shortcuts, and drag/resize forwarding).
  - Native color-scheme forcing (`prefers-color-scheme`), PiP corner-lock resize hook, Auto PiP foreground suppression, and running-tool file delete protection.
  - Built-in `ffmpeg` installer (`brew install ffmpeg` or `apt install ffmpeg` is used instead).
- **Hardware testing:** macOS and Linux bundles have not yet been verified on physical machines.

### Windows ARM64
- Uses the same native Windows WebView2 adapter as Windows x64.
- Needs real-hardware testing for DPI scaling, PiP transitions, and installer behavior.
- Currently fetches standard Windows `yt-dlp.exe` / `ffmpeg` binaries (Windows 11 ARM64 emulates x64 binaries; native ARM64 asset selection can be added later if needed).

## Installer & Runtime Philosophy

YIP deliberately **avoids bundling** large external runtimes so the application stays small (~6 MiB) and receives upstream security updates automatically:

- **WebView2 (Windows):** Uses Tauri's `downloadBootstrapper` mode (`tauri.conf.json`). Windows 11 and updated Windows 10 PCs already include WebView2; the installer fetches Microsoft's official Evergreen WebView2 Bootstrapper only when missing. macOS uses built-in `WKWebView`; Linux uses system `WebKitGTK`.
- **`yt-dlp` & `ffmpeg`:** Never bundled inside the executable. Detected automatically on `PATH` or in YIP's app data `bin/` folder, and downloaded on demand from their official sources inside the **Downloads** panel.
- **Future enhancement:** An optional NSIS setup checkbox for pre-downloading `yt-dlp` / `ffmpeg` during Windows installation can be added later once tested with `makensis`.

## Roadmap to Full Cross-Platform Parity

1. **Stabilize Windows Alpha**
   - Validate cold launch, PiP ↔ maximize transitions, ad blocking stability, downloads, and installer flows on clean Windows 10/11 machines.
   - Add a Windows single-instance guard so relaunching focuses the running window instead of opening a second WebView2 instance on the same profile.
   - Test Windows ARM64 build on native ARM64 hardware.
2. **macOS Native Adapter (`src/platform/macos.rs`)**
   - Compile `adblock-rust` rules into `WKContentRuleList` via `WKContentRuleListStore`.
   - Register `WKScriptMessageHandler` named `"yip"` so `assets/js/helper/*.js` connects directly.
   - Wire native `goBack` / `goForward` and macOS window vibrancy/corner styling.
3. **Linux Native Adapter (`src/platform/linux.rs`)**
   - Attach `WebKitGTK` `UserContentFilterStore` (or extension-based request interception).
   - Register a `UserContentManager` script message handler named `"yip"`.
   - Wire `webkit_web_view_go_back` / `webkit_web_view_go_forward` and verify Wayland + X11 window behavior.
4. **Release Readiness**
   - Code-signing for Windows/macOS installers to eliminate OS unknown-publisher prompts.
   - Graduate from Alpha → Beta → `1.0` once each target passes real-world testing.

## Alpha Testing Checklist

- Cold start loads YouTube reliably with the centered loading spinner visible and no blank stall.
- Entering and exiting PiP (including maximize from PiP) restores full-size layout cleanly.
- Title-bar PiP button stays dimmed off video pages, neutral when paused, and highlighted while playing.
- `Ads`, `Downloads`, and `Settings` buttons open/close reliably from every pixel, including after resizing or pressing `Alt+F4` on the panel.
- `yt-dlp` downloads, verifies cleanly, pauses/resumes across restarts, and prompts clearly when missing.
- `Light`, `Dark`, and `System` themes stay consistent across the title bar, panel, and YouTube.
- Installer completes cleanly on a machine with no prior YIP data.
