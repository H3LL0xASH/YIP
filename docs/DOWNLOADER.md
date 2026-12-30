# Downloader

YIP downloads the active YouTube video via **`yt-dlp`** and optionally merges high-definition separate video and audio streams with **`ffmpeg`**. Neither binary is bundled in the application executable.

## External tools

| Tool | Source | Install directory | Notes |
| --- | --- | --- | --- |
| `yt-dlp` | Official GitHub `releases/latest/download/` (OS/arch matched) | `<app_data>/bin/` or `PATH` | Downloaded on demand with `Cache-Control: no-cache`; last-updated Unix timestamp stored in `downloader-updated.txt` |
| `ffmpeg` (optional) | `gyan.dev` essentials archive on Windows; system package manager on Unix | `<app_data>/bin/` or `PATH` | Enables merged HD streams and embedded thumbnails |

When `ffmpeg` is absent, presets fall back automatically to single-file formats.

## Module layout (`src/download/`)

- `mod.rs` — Public entry points, persistence (`downloads.json`, `paused-downloads.json`, `auto-fetch-sizes.txt`, `downloader-updated.txt`), history-checked file deletion, and developer error logging (`downloader-errors.log`).
- `ytdlp.rs` — Binary resolver, updater, strategy loop, process execution, and monotonic stream progress mapping.
- `metadata.rs` — Video ID parsing, format-size probing (`yt-dlp -J --no-download`), output lookup, and partial cleanup.
- `diagnose.rs` — Failure classification into `YIP-DL-*` Error IDs and fallback termination rules.
- `ffmpeg.rs` — Optional Windows `ffmpeg` installer and cross-platform resolver.
- `guard.rs` — Windows share-read file lock preventing accidental deletion of `bin/` tools while YIP is running.
- `quality.rs` — Quality presets and filename tags.
- `process.rs` — Subprocess verification (25s timeout for first-run PyInstaller unpacking) and console-window suppression on Windows.

## Quality presets

| Preset | With `ffmpeg` | Without `ffmpeg` |
| --- | --- | --- |
| `Best available` | `bv*+ba/b` | `b` |
| `1080p` | `bv*[height<=1080]+ba/b[height<=1080]` | `b[height<=1080]/b` |
| `720p` | `bv*[height<=720]+ba/b[height<=720]` | `b[height<=720]/b` |
| `480p` | `bv*[height<=480]+ba/b[height<=480]` | `b[height<=480]/b` |
| `Audio only` | `ba[ext=m4a]/ba/b` | `ba[ext=m4a]/ba/b` |

## Execution and fallback flow

```mermaid
flowchart TD
    Start["Start / Resume Job"] --> S1["Method 1: Default (8 fragments, 10M chunks)"]
    S1 -- "Success" --> Done["Record in history & notify"]
    S1 -- "Errno 22" --> Safe["Retry safe filename modes"]
    Safe -- "Success" --> Done
    S1 -- "Transient/client error" --> S2["Method 2: --no-cache-dir, android,mweb,web"]
    S2 -- "Success" --> Done
    S2 -- "Transient/client error" --> S3["Method 3: --no-cache-dir, default,-tv, IPv4"]
    S3 -- "Success" --> Done
    S1 -- "Offline/DNS or permanent" --> Err["Classify YIP-DL-xxx & log raw line"]
    S2 -- "Offline/DNS or permanent" --> Err
    S3 -- "Failure" --> Err
```

- Up to **4 concurrent downloads** run with quality-tagged filenames (`[videoId] [1080p]`) to prevent collisions across parallel jobs of the same video.
- **Pause / Resume** passes `--continue`, keeps partial files intact, and persists paused jobs in `paused-downloads.json`. Pausing is disabled during `ffmpeg` post-processing.
- **Cancel** terminates the subprocess and removes matching `.part`, `.part-Frag*`, `.ytdl`, and `.temp` files.
- **Progress mapping** enforces monotonic overall progress (`0→85%` video stream, `85→97%` audio stream, `98%+` merge/embed stages). Multiple active jobs report batch progress (`done/total` and weighted percentage) in the title bar.
- **Format probing** defaults to manual (`Check sizes`) to avoid background `yt-dlp` invocations. Enabling **Settings → Downloads → Auto-fetch quality sizes** probes automatically when opening Downloads. DRM streams are skipped and strict resolution bands hide unavailable presets.

## Error handling & persistence

User-facing cards display only a short explanation, an optional alternate quality action, and an **Error ID** (`YIP-DL-*`). Raw diagnostics append to `<app_data>/downloader-errors.log` (capped at 64 KB). See [ERROR_CODES.md](ERROR_CODES.md).

History tracks up to 30 recent downloads in `<app_data>/downloads.json`. Opening, revealing, or deleting files from IPC requires matching a tracked entry in history. Disk-existence checks run only while the Downloads panel is open.

On Windows, installed binaries in `<app_data>/bin/` are held open with `FILE_SHARE_READ` while YIP runs (unlocked briefly during updates) so they cannot be deleted externally mid-session. If a tool is missing when Downloads or Settings opens, the top setup card prompts to re-download it.

## Licensing

YIP is dual-licensed under MIT OR Apache-2.0. `yt-dlp` (Unlicense) and optional `ffmpeg` (GPL) are fetched directly by the user at runtime and are not redistributed by YIP.
