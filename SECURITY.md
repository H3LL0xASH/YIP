# Security & Privacy

YIP is designed to stay focused on YouTube, keep data on your device, and isolate remote web content from desktop privileges.

## Privacy

- **No data collected by YIP:** YIP operates no backend servers and collects no analytics, telemetry, crash reports, or personal information.
- **Local storage:** Sessions, cookies, cache, settings, filter-list cache, optional `yt-dlp` / `ffmpeg` binaries, and download history remain locally on your device (`%LOCALAPPDATA%\YIP` on Windows). Use **Settings → Clear YouTube data** anytime to wipe your browser session.
- **Direct third-party traffic:** Any data transmitted over the network goes directly from your device to the respective third-party providers — YouTube and Google (browsing and sign-in), filter-list hosts (list updates), and official `yt-dlp` / `ffmpeg` release hosts (on explicit user request) — and is governed by those companies' own privacy policies.

## Security Overview

- Remote YouTube pages have **no access** to privileged Tauri desktop commands; only YIP's local title bar and floating panel can invoke them.
- Navigation is restricted to YouTube and minimal Google authentication hosts. Other links are blocked and offered for opening in your default browser.
- Local file open, reveal, and delete actions are restricted strictly to tracked download history entries.
- For technical architecture and security invariants, see [docs/SECURITY.md](docs/SECURITY.md).

## Reporting Bugs & Vulnerabilities

### Issues in YIP
- **General bugs:** Open an issue in this repository's **GitHub Issues** with steps to reproduce, your OS/architecture, and any `YIP-DL-*` Error ID (without pasting private cookies, URLs, or personal data).
- **Security vulnerabilities in YIP:** Please report privately through **GitHub Security Advisories** (if enabled on the repository) or contact the repository maintainer before posting public exploit details.

### Issues in Third-Party Software & Services
YIP relies on external runtimes, libraries, filter lists, and services listed in [docs/ACKNOWLEDGEMENT.md](docs/ACKNOWLEDGEMENT.md). Bugs, outages, or vulnerabilities originating outside YIP should be reported directly to their respective upstream projects:

- **Microsoft Edge WebView2 Runtime:** Microsoft Edge WebView2 Feedback
- **Tauri / `wry` / `tao`:** Tauri GitHub repositories
- **`adblock-rust`:** Brave Software (`brave/adblock-rust`)
- **Filter lists:** EasyList / EasyPrivacy or uBlock Origin (`uAssets`)
- **`yt-dlp` / `FFmpeg`:** Their respective upstream repositories/maintainers
- **YouTube / Google sign-in & playback:** Google / YouTube support

## Disclaimer

YIP is not responsible for bugs, security vulnerabilities, outages, content changes, or policy enforcement in third-party libraries, operating-system runtimes, filter lists, optional downloaded tools, or external services such as YouTube and Google.
