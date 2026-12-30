//! YouTube-only navigation policy.
//!
//! Every URL that could be loaded *inside* the embedded webview — a clicked
//! link, a redirect, `window.open`, a script navigation — is classified here
//! before it reaches WebView2. The rules are deliberately an allowlist:
//!
//! | Destination | Examples | What YIP does |
//! | --- | --- | --- |
//! | [`Destination::Internal`] | `youtube.com`, `*.youtube.com`, `youtu.be`, `youtube-nocookie.com`, `about:blank` | loads in the app |
//! | [`Destination::GoogleSignIn`] | `accounts.google.com` (only) | loads in the app so YouTube sign-in works |
//! | [`Destination::External`] | any other `http(s)` URL | blocked; warning dialog offers the default browser |
//! | [`Destination::Rejected`] | `file:`, `javascript:`, `data:`, credentials in URL, malformed URLs | blocked, never handed to the OS |
//!
//! Host matching is exact on labels, so suffix tricks such as
//! `youtube.com.evil.example` or `evil-youtube.com` are external. URLs that
//! embed credentials (`https://youtube.com@evil.example/`) are always
//! rejected so they can never be displayed as a trusted host.
//!
//! Keep this file dependency-light: it only uses the `url` crate (WHATWG URL
//! parsing) and has unit tests at the bottom. It is used by
//! `browser/mod.rs` (navigation/window handlers), `browser/request_filter.rs`
//! (defense in depth) and `platform.rs` (default-browser hand-off).

use url::{Host, Url};

/// What YIP should do with a URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// YouTube page: allowed to load in the app.
    Internal,
    /// The narrow Google sign-in exception: allowed to load in the app.
    GoogleSignIn,
    /// Any other http(s) page: never loaded in-app; offered to the default
    /// browser through the warning dialog.
    External,
    /// Anything not safe to load or hand off (non-http schemes, embedded
    /// credentials, malformed URLs).
    Rejected,
}

impl Destination {
    /// True when the URL may load inside the embedded webview.
    pub fn is_in_app(self) -> bool {
        matches!(self, Destination::Internal | Destination::GoogleSignIn)
    }
}

/// YouTube domains that are allowed to load in-app, including subdomains.
const YOUTUBE_DOMAINS: &[&str] = &["youtube.com", "youtube-nocookie.com"];
/// Bare YouTube hosts that never have meaningful subdomains.
const YOUTUBE_BARE_HOSTS: &[&str] = &["youtu.be"];
/// Exact Google hosts needed solely for YouTube's sign-in / 2FA / account setup flows.
/// Search (`www.google.com`), Gmail, Drive, etc. remain strictly outside the allowlist.
const SIGN_IN_EXACT_HOSTS: &[&str] = &[
    "accounts.google.com",
    "myaccount.google.com",
    "gds.google.com",
    "consent.google.com",
    "ogs.google.com",
    "apis.google.com",
];

/// Returns true for regional Google sign-in hosts such as `accounts.google.co.in`,
/// `accounts.google.co.uk`, or `accounts.google.de`, while rejecting lookalikes like
/// `accounts.google.com.evil.example` or `www.google.co.in`.
fn is_accounts_google_domain(domain: &str) -> bool {
    let Some(tld) = domain.strip_prefix("accounts.google.") else {
        return false;
    };
    let parts: Vec<&str> = tld.split('.').collect();
    match parts.as_slice() {
        ["com"] => true,
        [cc] => cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_lowercase()),
        [sld, cc] => {
            matches!(*sld, "co" | "com" | "org" | "net" | "ac")
                && cc.len() == 2
                && cc.bytes().all(|b| b.is_ascii_lowercase())
        }
        _ => false,
    }
}

/// True when `domain` is one of the narrow Google sign-in/auth hosts.
fn is_sign_in_domain(domain: &str) -> bool {
    SIGN_IN_EXACT_HOSTS.contains(&domain) || is_accounts_google_domain(domain)
}

/// True when `raw` is a Google or YouTube authentication / cookie-rotation host
/// that must never be blocked by ad-blocking filters.
pub fn is_auth_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let domain = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    is_sign_in_domain(&domain) || domain == "accounts.youtube.com"
}

/// Classifies `raw` according to the YouTube-only browsing policy.
pub fn classify(raw: &str) -> Destination {
    let Ok(url) = Url::parse(raw.trim()) else {
        return Destination::Rejected;
    };

    // Credentials in a URL are a classic phishing device; refuse them even
    // when the host itself would otherwise be allowed.
    if !url.username().is_empty() || url.password().is_some() {
        return Destination::Rejected;
    }

    match url.scheme() {
        // Internal blank page used while the webview starts up.
        "about" if raw.trim().eq_ignore_ascii_case("about:blank") => Destination::Internal,
        "about" => Destination::Rejected,
        "http" | "https" => classify_host(&url),
        // file:, data:, javascript:, mailto:, ms-settings:, ... are never
        // loaded in-app and never handed to the OS by default-browser opening.
        _ => Destination::Rejected,
    }
}

fn classify_host(url: &Url) -> Destination {
    let Some(host) = url.host() else {
        return Destination::Rejected;
    };
    let domain = match host {
        Host::Domain(domain) => {
            // A trailing dot is the valid FQDN spelling of the same host.
            let domain = domain.strip_suffix('.').unwrap_or(domain);
            if domain.is_empty() {
                return Destination::Rejected;
            }
            domain.to_ascii_lowercase()
        }
        // Raw IP addresses never belong to YouTube and must not be treated
        // as a trusted host.
        Host::Ipv4(_) | Host::Ipv6(_) => return Destination::External,
    };

    if is_sign_in_domain(&domain) {
        return Destination::GoogleSignIn;
    }
    if YOUTUBE_BARE_HOSTS.contains(&domain.as_str()) {
        return Destination::Internal;
    }
    if YOUTUBE_DOMAINS
        .iter()
        .any(|base| domain == *base || domain.ends_with(&format!(".{base}")))
    {
        return Destination::Internal;
    }
    Destination::External
}

/// True when `raw` may be loaded in the embedded webview.
pub fn allows_in_app(raw: &str) -> bool {
    classify(raw).is_in_app()
}

/// Returns the canonical URL string when `raw` is a plain external http(s)
/// link that the warning dialog may hand to the default browser.
///
/// The returned string is re-serialized by the `url` crate, so it contains no
/// whitespace, control characters or credentials. Callers must still pass the
/// result through this function again right before handing it to the OS.
pub fn external_url(raw: &str) -> Option<String> {
    if classify(raw) != Destination::External {
        return None;
    }
    let url = Url::parse(raw.trim()).ok()?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    Some(url.to_string())
}

/// True for a YouTube page that represents one video (watch, Shorts, live
/// stream or embed), which is what the downloader accepts.
pub fn is_video_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else {
        return false;
    };
    if classify(raw) != Destination::Internal {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let path = url.path();

    if host == "youtu.be" {
        return path
            .trim_start_matches('/')
            .split('/')
            .next()
            .is_some_and(|id| !id.is_empty());
    }

    let is_youtube = host == "youtube.com" || host.ends_with(".youtube.com");
    if !is_youtube {
        return false;
    }

    if path == "/watch" {
        return url
            .query_pairs()
            .any(|(key, value)| key == "v" && !value.is_empty());
    }
    ["/shorts/", "/live/", "/embed/"].iter().any(|prefix| {
        path.strip_prefix(prefix)
            .and_then(|rest| rest.split('/').next())
            .is_some_and(|id| !id.is_empty())
    })
}

/// True when `raw` is a YouTube page (not the Google sign-in host), which is
/// where theme sync and cosmetic filters make sense.
pub fn is_youtube_page(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    host == "youtu.be"
        || host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com")
}

/// Shortens untrusted text to at most `max_chars` characters.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut short: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    short.push('…');
    short
}

/// Produces a safe, human-readable form of an untrusted URL for dialogs and
/// status messages. Credentials are stripped, bidi/control characters are
/// removed (so the text cannot visually reorder or forge the rest of the UI)
/// and the result is truncated to `max_chars`.
pub fn display(raw: &str, max_chars: usize) -> String {
    let cleaned: String = match Url::parse(raw.trim()) {
        Ok(mut url) => {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.to_string()
        }
        Err(_) => raw.to_string(),
    };
    let safe: String = cleaned.chars().filter(|ch| is_display_safe(*ch)).collect();
    truncate(safe.trim(), max_chars)
}

fn is_display_safe(ch: char) -> bool {
    if ch.is_control() {
        return false;
    }
    // Unicode bidirectional overrides/isolates and zero-width direction marks.
    !matches!(
        ch,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_hosts_are_internal() {
        for url in [
            "https://www.youtube.com/",
            "https://youtube.com/watch?v=abc",
            "http://m.youtube.com/shorts/xyz",
            "https://music.youtube.com/",
            "https://www.youtube.com./feed",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube-nocookie.com/embed/abc",
            "about:blank",
        ] {
            assert_eq!(classify(url), Destination::Internal, "{url}");
            assert!(allows_in_app(url), "{url}");
        }
    }

    #[test]
    fn only_google_auth_hosts_are_allowed() {
        for url in [
            "https://accounts.google.com/ServiceLogin?continue=https://www.youtube.com",
            "https://accounts.google.co.in/accounts/SetSID",
            "https://accounts.google.co.uk/CheckCookie",
            "https://accounts.google.de/",
            "https://myaccount.google.com/signinoptions/two-step-verification",
            "https://gds.google.com/web/homeaddress",
            "https://consent.google.com/m",
            "https://ogs.google.com/widget/account",
            "https://apis.google.com/js/api.js",
        ] {
            assert_eq!(classify(url), Destination::GoogleSignIn, "{url}");
            assert!(allows_in_app(url), "{url}");
            assert!(is_auth_url(url), "{url}");
        }
        assert!(is_auth_url("https://accounts.youtube.com/accounts/SetSID"));
        for url in [
            "https://www.google.com/",
            "https://www.google.co.in/",
            "https://mail.google.com/",
            "https://accounts.google.com.evil.example/",
            "https://accounts.google.evil.com/",
            "https://evil-accounts.google.com/",
        ] {
            assert_eq!(classify(url), Destination::External, "{url}");
            assert!(!is_auth_url(url), "{url}");
        }
    }

    #[test]
    fn lookalike_hosts_are_external() {
        for url in [
            "https://youtube.com.evil.example/",
            "https://evil-youtube.com/",
            "https://notyoutube.com/",
            "https://youtu.be.evil.example/x",
            "https://127.0.0.1/",
            "https://[::1]/",
        ] {
            assert_eq!(classify(url), Destination::External, "{url}");
        }
    }

    #[test]
    fn credentials_are_always_rejected() {
        for url in [
            "https://user@youtube.com/watch?v=x",
            "https://user:pass@youtube.com/",
            "http://youtube.com:pass@evil.example/",
            "https://youtube.com@evil.example/",
            "https://user@example.com/",
        ] {
            assert_eq!(classify(url), Destination::Rejected, "{url}");
            assert_eq!(external_url(url), None, "{url}");
        }
    }

    #[test]
    fn non_http_schemes_are_rejected() {
        for url in [
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com/file",
            "mailto:someone@example.com",
            "ms-settings:privacy",
            "about:srcdoc",
            "not a url at all",
            "",
        ] {
            assert_eq!(classify(url), Destination::Rejected, "{url}");
            assert_eq!(external_url(url), None, "{url}");
        }
    }

    #[test]
    fn external_links_are_canonicalized() {
        assert_eq!(
            external_url("  https://Example.COM:443/path?q=1#top  ").as_deref(),
            Some("https://example.com/path?q=1#top")
        );
        assert_eq!(external_url("https://www.youtube.com/"), None);
        assert_eq!(external_url("https://accounts.google.com/"), None);
    }

    #[test]
    fn ports_do_not_change_host_trust() {
        assert_eq!(
            classify("https://www.youtube.com:8443/watch?v=abc"),
            Destination::Internal
        );
        assert_eq!(
            classify("https://example.com:8443/"),
            Destination::External
        );
    }

    #[test]
    fn video_urls_are_recognized() {
        for url in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=abc&t=10s",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/abc123",
            "https://www.youtube.com/live/abc123?feature=share",
            "https://www.youtube.com/embed/abc123",
        ] {
            assert!(is_video_url(url), "{url}");
        }
        for url in [
            "https://www.youtube.com/",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/watch?v=",
            "https://www.youtube.com/feed/subscriptions",
            "https://www.youtube.com/shorts/",
            "https://youtu.be/",
            "https://example.com/watch?v=abc",
            "https://accounts.google.com/",
            "https://www.youtube.com.evil.example/watch?v=abc",
        ] {
            assert!(!is_video_url(url), "{url}");
        }
    }

    #[test]
    fn display_strips_credentials_and_control_characters() {
        let shown = display(
            "https://user:secret@evil.example/\u{202E}gnp.exe\u{0007}?x=1",
            120,
        );
        assert!(!shown.contains("user"), "{shown}");
        assert!(!shown.contains("secret"), "{shown}");
        assert!(!shown.contains('\u{202E}'), "{shown}");
        assert!(!shown.contains('\u{0007}'), "{shown}");
        assert!(shown.starts_with("https://evil.example/"), "{shown}");

        let long = format!("https://example.com/{}", "a".repeat(200));
        let shown = display(&long, 40);
        assert_eq!(shown.chars().count(), 40);
        assert!(shown.ends_with('…'));
    }
}
