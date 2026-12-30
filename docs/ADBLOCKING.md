# Ad Blocking

YIP layers network filtering (`adblock-rust` with EasyList, EasyPrivacy, and uBlock Origin lists), YouTube-specific endpoint matching, and an event-driven in-page helper (`assets/js/helper/01-adblock.js`).

## Filtering pipeline

```mermaid
flowchart LR
    Req["WebView2 Request"] --> Doc{"Document request?"}
    Doc -- "Outside allowlist" --> Deny["403 Forbidden (policy)"]
    Doc -- "Allowed" --> Mode{"Mode == Off?"}
    Mode -- "Yes" --> Allow["Allow"]
    Mode -- "No" --> Fast{"Clean media segment?"}
    Fast -- "Yes" --> Allow
    Fast -- "No" --> Auth{"Google/YouTube auth?"}
    Auth -- "Yes" --> Allow
    Auth -- "No" --> Core{"Core playback endpoint?"}
    Core -- "Yes" --> Allow
    Core -- "No" --> Check{"adblock-rust or endpoint rule"}
    Check -- "Match" --> Block["Benign 200/204 response & count"]
    Check -- "No match" --> Allow
```

Blocked ad subresources return benign empty responses (`200 OK` empty script/stylesheet/`{}`, or `204 No Content`) rather than `403`, preventing YouTube player retry storms and false interruption prompts. Non-allowlisted document navigations continue to receive `403 Forbidden`. Core playback endpoints (`api/stats/playback`, `watchtime`, `atr`, clean `qoe`, `generate_24`, `s/player/`, non-ad `youtubei/v1/player`, `log_event`) bypass third-party filter lists to avoid false-positive stalls.

## Protection modes

`Standard` provides complete day-to-day blocking. `Aggressive` adds hardened rules for cases where YouTube changes ad enforcement.

| Layer | `Off` | `Standard` (default) | `Aggressive` |
| --- | :---: | :---: | :---: |
| EasyList, EasyPrivacy, and uBlock Origin lists | — | Yes | Yes |
| Built-in starter rules (`assets/starter_filters.txt`) | — | Yes | Yes |
| Cosmetic ad and promo hiding | — | Yes | Yes |
| Confirmed YouTube ad endpoints | — | Yes | Yes |
| Player JSON ad-placement pruning | — | Yes | Yes |
| In-player auto-skip and overlay cleanup | — | Yes | Yes |
| Hardened endpoints (`ad_break`, `pcs/activeview`, `oad=`, `qoe` with `adformat=`) | — | — | Yes |
| Deep JSON pruning & enforcement node removal | — | — | Yes |
| Mute & accelerate unskippable ads (restores prior state) | — | — | Yes |
| Anti-adblock popup dismissal | — | — | Yes |

Mode switches propagate immediately without reloading the page via atomic mode updates and `window.__yipSetAdMode(mode)`.

## In-page helper design

- Avoids persistent subtree-wide `MutationObserver` instances on `document.documentElement`.
- Observes only `#movie_player`'s `class` attribute to detect `.ad-showing` transitions immediately.
- Runs fast skip timers only during active ads and stops once playback resumes.
- Hooks YouTube SPA events (`yt-navigate-finish`, `yt-page-data-updated`, `popstate`) rather than aggressive global polling.

## Filter lists and updates

Managed by `src/blocker/lists.rs` and cached under `<app_data>/filter-cache/` with a 24-hour TTL:

- `easylist.txt`
- `easyprivacy.txt`
- `ublock-filters.txt`
- `ublock-quick-fixes.txt`
- `ublock-unbreak.txt`

Built-in starter rules (`assets/starter_filters.txt`) remain active immediately at startup while remote lists load on `yip-filter-loader`. Updates emit live progress percentages (`0–85%` across lists, `92%` rule compilation, `100%` complete). Manual refreshes bypass HTTP caching via `Cache-Control: no-cache` and `Pragma: no-cache`.

## Maintaining rules

- **Request endpoints:** update `STANDARD_AD_ENDPOINTS` or `HARDENED_AD_ENDPOINTS` in `src/blocker/youtube.rs` with unit tests.
- **JSON keys, cosmetic CSS, and skip selectors:** update `assets/js/helper/01-adblock.js`.

## Limitations

Ad blocking is best-effort and not a security boundary. Server-side ad experiments may require clicking **Update** in the Ad blocking panel or switching temporarily to `Aggressive`.
