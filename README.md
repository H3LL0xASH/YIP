<div align="center">

<img src="icons/icon.png" alt="YIP logo" width="112" height="112" />

<h1>YIP</h1>

<p>
  <strong>A fast, lightweight YouTube desktop client for Windows.</strong><br />
  Built-in ad blocking, resizable Watch &amp; Shorts Picture-in-Picture, and media downloads.<br />
  Open source and free of telemetry.
</p>

<p>
  <img alt="Built with Rust and Tauri 2" src="https://img.shields.io/badge/Tauri_2-Rust-ce422b?style=flat-square" />
  <img alt="Platform: Windows x64 and ARM64" src="https://img.shields.io/badge/Windows-x64_%C2%B7_ARM64-0078d4?style=flat-square" />
  <img alt="App size: ~6 MB" src="https://img.shields.io/badge/size-~6_MB-6e7781?style=flat-square" />
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-2ea44f?style=flat-square" /></a>
  <img alt="Status: Alpha" src="https://img.shields.io/badge/status-alpha-d97706?style=flat-square" />
</p>

<p>
  <a href="https://github.com/H3LL0xASH/YIP/releases">
    <img alt="Download Releases" src="https://img.shields.io/badge/Download-GitHub_Releases-ff0000?style=for-the-badge&logo=github&logoColor=white" />
  </a>
</p>

<p>
  <a href="https://github.com/H3LL0xASH/YIP/releases">Releases</a> ·
  <a href="https://github.com/H3LL0xASH/YIP/issues">Report a Bug</a> ·
  <a href="SECURITY.md">Security &amp; Privacy</a> ·
  <a href="docs/ACKNOWLEDGEMENT.md">Acknowledgements</a>
</p>

</div>

---

<table>
  <tr>
    <td width="50%" valign="top">
      <p align="center">
        <img src="docs/screenshots/home.png" alt="YIP main YouTube window with custom title bar and ad counter" width="100%" />
      </p>
      <p><sub><em>Main YouTube window in light theme with the custom title bar and live blocked-request counter.</em></sub></p>
      <h3>Distraction-free YouTube, your way</h3>
      <p>
        Built as a native Windows desktop app with <strong>Tauri 2</strong>, <strong>Rust</strong>, and <strong>WebView2</strong>.
        <strong>Light</strong>, <strong>Dark</strong>, and <strong>System</strong> themes stay synced across the title bar, panels, and YouTube.
      </p>
      <p>
        Navigation stays focused on YouTube and Google sign-in, asks before opening external links in your browser, and lets you wipe cookies, sessions, and cache anytime with one-click <strong>Clear YouTube data</strong>.
      </p>
    </td>
    <td width="50%" valign="top">
      <p align="center">
        <img src="docs/screenshots/pip.png" alt="Watch and Shorts Picture-in-Picture windows on the desktop" width="100%" />
      </p>
      <p><sub><em>Resizable Shorts and Watch mini players floating side by side on the desktop.</em></sub></p>
      <h3>Watch &amp; Shorts Picture-in-Picture</h3>
      <p>
        Pop out any playing video or Short into a compact, always-on-top mini window with smooth corner resizing and quick previous/next controls tailored to Watch and Shorts.
      </p>
      <p>
        Shorts stay locked to the exact slot when switching between the main window and mini player, and optional <strong>Auto PiP</strong> shrinks your video automatically whenever you switch to another app.
      </p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center">
        <img src="docs/screenshots/adblock-panel.png" alt="Ad blocking floating panel" width="300" />
      </p>
      <p><sub><em>Floating ad-blocking panel opened directly over YouTube without pausing playback.</em></sub></p>
      <h3>Layered, built-in ad blocking</h3>
      <p>
        Powered by Brave's <strong><code>adblock-rust</code></strong> engine with three modes: <strong>Off</strong>, <strong>Standard</strong> (blocks ads and auto-skips video ads out of the box), and <strong>Aggressive</strong> (extra hardened rules if YouTube changes ad behavior).
      </p>
      <p>
        Filter lists from EasyList and uBlock Origin update directly inside the app with live progress and local caching.
      </p>
    </td>
    <td width="50%" valign="top">
      <p align="center">
        <img src="docs/screenshots/downloads-panel.png" alt="Downloads floating panel" width="300" />
      </p>
      <p><sub><em>Video preview banner with available qualities and on-demand file size estimates.</em></sub></p>
      <h3>Fast, resumable media downloads</h3>
      <p>
        Save videos and audio with up to <strong>4 parallel downloads</strong>, live monotonic progress, <strong>Pause / Resume / Cancel</strong>, and automatic retry fallbacks when a quality fails.
      </p>
      <p>
        Quality sizes stay manual by default for faster browsing (or toggle auto-fetch in Settings), with recent history controls to open, reveal, or delete files. Optional <strong><code>yt-dlp</code></strong> and <strong><code>ffmpeg</code></strong> tools are fetched on demand — never bundled.
      </p>
    </td>
  </tr>
</table>

## Downloads & Requirements

Download the latest Windows build from **[GitHub Releases](https://github.com/H3LL0xASH/YIP/releases)**.

> **Windows SmartScreen:** Builds are currently unsigned, so Windows may display *"More info → Run anyway"* on first launch.

| Package | Type | Recommended for |
| :--- | :--- | :--- |
| `*-setup.exe` | Installer (NSIS) | Most Windows 10/11 users (**recommended**) |
| `*.msi` | Installer (MSI) | Managed or silent installs |
| `*.exe` | Portable | Running without installing (requires WebView2 Runtime) |

Choose **`windows-x64`** for standard Intel/AMD PCs, or **`windows-arm64`** for Windows on ARM PCs (such as Snapdragon).

> **Alpha notice:** YIP is in early alpha testing — expect occasional bugs or UI changes as features stabilize.
>
> **Requirements:** Windows 10 / 11 with Microsoft Edge WebView2 Runtime (already installed on Windows 11 and most updated Windows 10 PCs; the installer fetches it automatically if needed).

## FAQ

<details>
<summary><strong>Can I watch YouTube without signing in?</strong></summary>

Yes. You can browse and watch videos without an account, or sign in through Google whenever you want your subscriptions and playlists.
</details>

<details>
<summary><strong>Is it ad-free?</strong></summary>

Yes. `Standard` mode is enabled by default to block ads and auto-skip video ads. You can switch to `Aggressive` if YouTube changes its ad delivery, or turn it `Off` anytime.
</details>

<details>
<summary><strong>How do downloads work?</strong></summary>

Open the Downloads panel on any video to pick a quality or audio-only option. `yt-dlp` and optional `ffmpeg` (for 1080p+ merging) are **not bundled** — if they are missing, YIP prompts you to download them once from their official sources into its local data folder.
</details>

<details>
<summary><strong>Why does Windows SmartScreen show a warning?</strong></summary>

Release binaries are currently not code-signed. You can verify the file matches the SHA-256 hash shown on the release page, or build YIP from source.
</details>

<details>
<summary><strong>Where is my data stored, and how do I clear it?</strong></summary>

Everything stays locally on your PC (`%LOCALAPPDATA%\YIP` on Windows). Open it via **Settings → Open data folder**, or wipe cookies, sessions, storage, and cache via **Settings → Clear YouTube data**.
</details>

<details>
<summary><strong>Are macOS or Linux builds available?</strong></summary>

Not yet — current builds target Windows (`x64` and `ARM64`). See [`EXPERIMENTAL.md`](EXPERIMENTAL.md) for cross-platform status and roadmap.
</details>

## Privacy & Legal Disclaimer

- **Privacy:** YIP collects **no** personal data, analytics, or telemetry and operates no backend servers. Whether you are signed in or signed out, all network traffic and data go directly to YouTube, Google, filter-list hosts, or official tool download sources under their respective policies.
- **Disclaimer:** YIP is an independent, unofficial client and is **not affiliated with, endorsed by, or sponsored by YouTube or Google LLC**. YouTube and related marks are trademarks of Google LLC.
## Contributing

Contributions, bug fixes, and pull requests are welcome. Please base changes on the **`dev`** branch (`master` tracks tested releases).

Developer documentation — architecture, ad blocking, downloader design, error codes, and build instructions — lives in [`docs/`](docs/) and [`docs/AGENTS.md`](docs/AGENTS.md). Third-party credits and licenses are listed in [`docs/ACKNOWLEDGEMENT.md`](docs/ACKNOWLEDGEMENT.md). Security reporting details are in [`SECURITY.md`](SECURITY.md).

## License

Licensed under the **GNU General Public License v3.0** — see [`LICENSE`](LICENSE). Third-party libraries and optional on-demand tools (`yt-dlp`, `ffmpeg`) remain subject to their respective upstream licenses.
