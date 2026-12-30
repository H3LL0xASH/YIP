# Acknowledgements

YIP is built on top of the following open-source libraries, filter lists, and optional runtime tools. Each remains subject to its respective license.

## Core Libraries

| Project | Purpose | License |
| --- | --- | --- |
| [Tauri](https://tauri.app/) (`tauri`, `tauri-build`, `tauri-runtime`) | Desktop app framework and IPC | MIT OR Apache-2.0 |
| [wry](https://github.com/tauri-apps/wry) & [tao](https://github.com/tauri-apps/tao) | Native webview and window management (via Tauri) | MIT OR Apache-2.0 |
| [adblock-rust](https://github.com/brave/adblock-rust) | Network and cosmetic ad-blocking engine | MPL-2.0 |
| [webview2-com](https://github.com/tauri-apps/webview2-rs) & [windows-rs](https://github.com/microsoft/windows-rs) | Windows WebView2 COM and Win32 bindings | MIT OR Apache-2.0 |
| [ureq](https://github.com/algesten/ureq) | HTTP client for filter lists and tool downloads | MIT OR Apache-2.0 |
| [serde](https://serde.rs/) & [serde_json](https://github.com/serde-rs/json) | Serialization and JSON parsing | MIT OR Apache-2.0 |
| [url](https://github.com/servo/rust-url) | URL parsing and navigation allowlist | MIT OR Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd) | Native folder picker dialog | MIT |

## System Runtime

| Component | Purpose | License |
| --- | --- | --- |
| [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) | Embedded browser engine on Windows | Proprietary (Microsoft) |

## Filter Lists (fetched at runtime, not bundled)

| List | Source | License |
| --- | --- | --- |
| [EasyList & EasyPrivacy](https://easylist.to/) | Everyday ad and tracker blocking rules | CC BY-SA 3.0 / GPL-3.0 |
| [uBlock Origin uAssets](https://github.com/uBlockOrigin/uAssets) (`filters`, `quick-fixes`, `unbreak`) | Additional ad-blocking and breakage-fix rules | GPL-3.0 |

## Optional Runtime Tools (downloaded only on user request, not bundled)

| Tool | Purpose | License |
| --- | --- | --- |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Video and audio downloading | The Unlicense |
| [FFmpeg](https://ffmpeg.org/) (Windows essentials build via [gyan.dev](https://www.gyan.dev/ffmpeg/builds/)) | Merging 1080p+ video and audio streams | GPL-3.0 (build variant) / LGPL-2.1+ |
