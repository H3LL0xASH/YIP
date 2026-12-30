# Download Error Codes

End-user error cards display only a concise explanation and an **Error ID** (e.g., `ID: YIP-DL-101`). Raw `yt-dlp` and OS diagnostics are written to a rotating single-line developer log capped at 64 KB (trimmed to the newest 32 KB):

- **Windows:** `%LOCALAPPDATA%\YIP\downloader-errors.log`
- **macOS:** `~/Library/Application Support/YIP/downloader-errors.log`
- **Linux:** `$XDG_DATA_HOME/yip/downloader-errors.log`

Format:

```text
[<unix_seconds>] [<error_id>] [<quality>] [vid=<video_id>] <sanitized_raw_error>
```

## Reference table

Classification rules live in `src/download/diagnose.rs`.

| Error ID | UI title | Match patterns | Retries fallbacks | Root cause |
| --- | --- | --- | :---: | --- |
| `YIP-DL-101` | `Offline or DNS error` | `getaddrinfo`, `failed to resolve`, `name or service not known`, `temporary failure in name resolution`, `nodename nor servname`, `network is unreachable` | No | Connectivity outage, DNS resolution failure, or VPN/firewall blocking YouTube or `googlevideo.com`. Evaluated before generic terms to prevent false matches (e.g., `"age"` in `"API page"`). |
| `YIP-DL-102` | `Connection lost` | `timed out`, `timeout`, `connection`, `network`, `ssl`, `eof`, `incomplete read`, `reset by peer` | Yes | Mid-stream timeout, TLS failure, or dropped connection. |
| `YIP-DL-103` | `YouTube blocked download` | `403`, `forbidden` | Yes | Stream URL rejected (`HTTP 403`) across all strategies; typically resolved by updating `yt-dlp`. |
| `YIP-DL-104` | `Too many requests` | `429`, `too many requests`, `confirm you're not a bot`, `not a bot` | Yes | Upstream rate limit or anti-bot challenge. |
| `YIP-DL-105` | `Downloader needs update` | `signature`, `nsig`, `unable to extract`, `extractor`, `po token`, `http error 400` | Yes | Player JS/API change incompatible with the installed `yt-dlp` version. |
| `YIP-DL-106` | `Quality unavailable` | `requested format` | Yes | Format selector matched no stream after fallback strategies. |
| `YIP-DL-107` | `Restricted video` | `age-restricted`, `age restricted`, `age gate`, `confirm your age`, `verify your age`, `inappropriate for some users`, `sign in to confirm` | No | Requires an authenticated or age-verified session. Matched strictly on full phrases. |
| `YIP-DL-108` | `Private or members-only` | `private video`, `members-only`, `join this channel` | No | Video requires account membership or owner access. |
| `YIP-DL-109` | `Video unavailable` | `video unavailable`, `has been removed`, `copyright`, `video is no longer available` | No | Deleted, region-blocked, or copyright-removed video. |
| `YIP-DL-110` | `Not enough disk space` | `no space left`, `disk full` | No | Target drive ran out of free space. |
| `YIP-DL-111` | `Folder permission denied` | `permission denied`, `access is denied` | No | Insufficient write permissions on destination directory. |
| `YIP-DL-112` | `Invalid file path` | `errno 22`, `invalid argument`, `file name too long` | Yes | OS rejected path/filename after all safe-filename fallbacks. |
| `YIP-DL-113` | `Cannot open folder` / `Cannot use this folder` | Directory creation failure in `src/commands/downloads.rs` | N/A | Chosen download folder could not be created or accessed. |
| `YIP-DL-199` | `Download failed` | Fallback for unmatched errors | Yes | Inspect `downloader-errors.log` to determine whether a dedicated code is warranted. |
