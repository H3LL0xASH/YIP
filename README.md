# YIP

A fast, lightweight desktop app for watching YouTube without distractions.

> **Status: Alpha** — YIP is currently in early alpha testing. Please report any bugs or layout glitches you run into.

## Features

- **Built-in ad blocking** — Choose between `Off`, `Standard` (blocks ads and auto-skips video ads automatically), and `Aggressive` (extra protection if YouTube changes its ad rules). Filter lists update directly inside the app with live progress.
- **Floating control panels** — Open Ad blocking, Downloads, and Settings in a crisp floating panel over YouTube without pausing or reloading your video.
- **Video downloader** — Download YouTube videos and audio directly from the app:
  - Up to **4 parallel downloads** with **Pause / Resume** saved across restarts.
  - One-click setup when **`yt-dlp`** or **`ffmpeg`** (for 1080p+ HD) isn't detected on your computer.
  - Manual quality size check (or optional auto-fetch in Settings), fallback retry options, and recent download history with open, reveal, and delete controls.
- **Mini player (Picture-in-Picture)** — Pop out any playing video into a compact, always-on-top 16:9 mini window with previous/next video controls, corner resizing, and optional **Auto PiP** when you switch to another app.
- **Theme sync** — `Light`, `Dark`, and `System` modes synced across the app and YouTube.
- **Focused & private** — Stays restricted to YouTube (plus Google sign-in), asks before opening external links in your default browser, and includes a one-click **Clear YouTube data** option in Settings.

## Requirements & Downloads

- **Windows 10 / 11 (x64 or ARM64)** with Microsoft Edge WebView2 (already included on Windows 11 and most updated Windows 10 PCs; the installer fetches it automatically if missing).
- Prebuilt **Alpha** Windows releases are published on the GitHub **Releases** page using clean filenames without stage suffixes (for example: `yip-0.2.0-windows-x64.exe`, `yip-0.2.0-windows-x64-setup.exe`, `yip-0.2.0-windows-x64.msi`, and `windows-arm64` equivalents).
- *macOS and Linux builds are not published yet — see [`EXPERIMENTAL.md`](EXPERIMENTAL.md) for current status and the roadmap.*

> **First-time downloads:** If `yt-dlp` or `ffmpeg` isn't already installed on your PC, the Downloads panel will prompt you to download them into YIP's app data folder once. You can update the downloader anytime in **Settings**.

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt+←` / `Alt+→` | Back / Forward |
| `Ctrl+R` / `F5` | Reload |
| `Ctrl+D` | Toggle Downloads panel |
| `Ctrl+,` | Toggle Settings panel |
| `Ctrl+Shift+P` | Toggle mini player |
| `Esc` | Close active panel or exit mini player |

## FAQ

- **Can I watch YouTube without logging in?** — Yes. You can browse and watch videos without signing in, or sign in safely through Google if you want your account.
- **Is it ad-free?** — Yes. `Standard` ad blocking is enabled by default to block ads and auto-skip video ads. You can switch to `Aggressive` if YouTube changes its ad behavior, or turn it `Off` anytime.
- **Can I download videos?** — Yes. Open the Downloads panel on any video. If `yt-dlp` or `ffmpeg` isn't already installed on your PC, YIP offers a one-click download into its app data folder.
- **Where is my data stored?** — Everything stays locally on your device (`%LOCALAPPDATA%\YIP` on Windows). You can wipe your YouTube session anytime from **Settings → Clear YouTube data**.

## Legal Disclaimer

YIP is an independent, unofficial desktop client and is **not affiliated with, endorsed by, or sponsored by YouTube or Google LLC**. YouTube and related marks are trademarks of Google LLC. Downloaded content is intended solely for personal use where permitted by applicable law and YouTube's Terms of Service. You are responsible for ensuring you have the right to download or use any media you save.

## Privacy & Data

YIP collects **no** personal data, analytics, or telemetry and operates no backend servers. Cookies, sessions, cache, settings, downloaded tools, and history remain locally on your device (`%LOCALAPPDATA%\YIP` on Windows). Network requests go directly to YouTube, Google, filter-list hosts, or official tool download sources and fall under those providers' respective privacy policies. View local files via **Settings → Open data folder** or wipe your session via **Settings → Clear YouTube data**.

## Contributing

Contributions, bug fixes, and pull requests are welcome! Please base your commits and pull requests on the **`dev`** branch (`master` is reserved for tested releases).

## For Developers

Developer architecture notes, security invariants, downloader error codes, and build instructions live in [`docs/`](docs/) and [`docs/AGENTS.md`](docs/AGENTS.md). Third-party credits and licenses are listed in [`docs/ACKNOWLEDGEMENT.md`](docs/ACKNOWLEDGEMENT.md). Security and privacy details (including how to report issues) are in [`SECURITY.md`](SECURITY.md).

## License

Dual-licensed under **MIT OR Apache-2.0**. Optional tools downloaded on request (`yt-dlp`, `ffmpeg`) remain subject to their respective upstream licenses.
