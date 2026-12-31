# Security

YIP restricts its embedded browser view to YouTube and minimal Google authentication hosts while isolating all privileged desktop APIs inside local UI surfaces.

## URL classification (`src/browser/policy.rs`)

URLs are parsed with the WHATWG-compliant `url` crate and assigned one of four outcomes:

| Classification | Allowed hosts / schemes | Handling |
| --- | --- | --- |
| `Internal` | `youtube.com`, `*.youtube.com`, `youtu.be`, `youtube-nocookie.com`, `*.youtube-nocookie.com`, `about:blank` | Load in embedded view |
| `GoogleSignIn` | `accounts.google.com`, `accounts.google.<ccTLD>`, `myaccount.google.com`, `gds.google.com`, `consent.google.com`, `ogs.google.com`, `apis.google.com` | Load in embedded view for auth/2FA |
| `External` | Other `http(s)` URLs with a valid host | Blocked in-app; confirmation panel offers system browser |
| `Rejected` | Non-`http(s)` schemes, malformed URLs, embedded credentials (`user@host`) | Blocked silently with sanitized notice |

Suffix lookalikes (e.g., `youtube.com.example.com`) always resolve to `External`.

## Defense-in-depth controls

1. **Capability isolation (`capabilities/chrome.json`)** — Only local `chrome` and `drawer` webviews hold Tauri IPC permissions. The `youtube` webview has none.
2. **Content Security Policy (`tauri.conf.json`)** — Restricts scripts to `'self'`, limits images to `'self'`, `data:`, and `ytimg.com`, and limits IPC connections to local endpoints.
3. **Origin-checked host messaging** — `assets/js/helper/` posts plain JSON objects over the native host channel; Windows verifies `args.Source()` with `policy::is_youtube_page` and accepts only allowlisted event names (`ready`, `nav`, `playback`, `drag`, `resize`, `closePanel`, `pipExit`, `pipMinimize`, `pipMaximize`, `shortcut`).
4. **Navigation and popup guards** — `on_navigation` and `on_new_window` block non-allowlisted destinations; popups always return `Deny` and redirect valid internal links into the existing view.
5. **Permission denial** — Browser permission requests (camera, microphone, geolocation, notifications) are denied unconditionally.
6. **Subdocument enforcement** — On Windows, `WebResourceRequested` answers non-allowlisted `DOCUMENT` requests (including iframes) with synthetic `403 Forbidden`, even when ad blocking is `Off`.
7. **Display sanitization** — `policy::display` strips credentials, control characters, and Unicode bidi overrides and truncates URLs before rendering.
8. **OS-boundary validation** — `platform::open_external` re-validates URLs via `policy::external_url` before delegating to the OS shell.
9. **Restricted local file IPC** — `open_path`, `reveal_path`, and `delete_downloaded_file` require canonical/exact matches against `downloads.json`. On Windows, `reveal_path` rejects quotes and control characters before invoking `explorer.exe`.
10. **Safe DOM rendering & opt-in DevTools** — Dynamic strings are inserted with `textContent`, never `innerHTML`. DevTools compile only with `--features devtools`.
11. **Poison-safe synchronization** — Mutex locks recover instead of panicking under `panic = "abort"`.
12. **Bounded in-page PiP locks** — During a Shorts PiP transition only (2200 ms max), the helper temporarily wraps page-origin scroll/history APIs to pin the locked Short and restores the originals afterward; this affects only the unprivileged YouTube page context and never grants host capabilities.

## Scope and limitations

- YouTube subresource CDNs (`googlevideo.com`, `ytimg.com`, `gstatic.com`) are not host-allowlisted; they pass through ad-block filtering only.
- YIP runs with standard user privileges and is not an OS sandbox.
- `yt-dlp` and optional `ffmpeg` are downloaded over HTTPS from official upstream endpoints on explicit user action without pinned checksums; executables are verified with `--version` / `-version` after download (25s timeout for PyInstaller first launch). On Windows, installed binaries in `<app_data>/bin/` are held with a share-read lock while YIP runs to prevent accidental deletion mid-session.
