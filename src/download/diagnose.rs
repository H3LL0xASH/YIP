//! Download error classification and fallback-strategy guards.

use super::DownloadDiagnosis;

pub(crate) fn is_invalid_filename_error(lower: &str) -> bool {
    lower.contains("errno 22") || lower.contains("invalid argument")
}

pub(crate) fn should_try_next_strategy(lower: &str) -> bool {
    let stop = [
        "private video",
        "video unavailable",
        "has been removed",
        "copyright",
        "no space left",
        "disk full",
        "permission denied",
        "access is denied",
        "members-only",
        "join this channel",
        "age-restricted",
        "age restricted",
        "confirm your age",
        "sign in to confirm",
        "getaddrinfo",
        "failed to resolve",
        "name or service not known",
        "nodename nor servname",
        "temporary failure in name resolution",
        "network is unreachable",
    ];
    !stop.iter().any(|p| lower.contains(p))
}

pub(crate) fn download_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|line| line.contains("ERROR:"))
        .or_else(|| stderr.lines().rev().find(|line| !line.trim().is_empty()))
        .map(str::trim)
        .unwrap_or("The download failed.");
    let line = line.strip_prefix("ERROR:").unwrap_or(line).trim();
    if line.chars().count() > 280 {
        let mut short: String = line.chars().take(279).collect();
        short.push('…');
        short
    } else {
        line.to_owned()
    }
}

pub(crate) fn diagnose_error(raw: &str) -> DownloadDiagnosis {
    let lower = raw.to_ascii_lowercase();

    // Match DNS/network errors before generic words like "page" or "sign in".
    if lower.contains("getaddrinfo")
        || lower.contains("failed to resolve")
        || lower.contains("name or service not known")
        || lower.contains("temporary failure in name resolution")
        || lower.contains("nodename nor servname")
        || lower.contains("network is unreachable")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-101",
            reason: "Offline or DNS error".to_owned(),
            suggestion: "Check your internet connection and retry.".to_owned(),
            suggest_update: false,
            can_retry: true,
        };
    }
    if lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connection")
        || lower.contains("network")
        || lower.contains("ssl")
        || lower.contains("eof")
        || lower.contains("incomplete read")
        || lower.contains("reset by peer")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-102",
            reason: "Connection lost".to_owned(),
            suggestion: "Check your internet and retry.".to_owned(),
            suggest_update: false,
            can_retry: true,
        };
    }
    if lower.contains("403") || lower.contains("forbidden") {
        return DownloadDiagnosis {
            code: "YIP-DL-103",
            reason: "YouTube blocked download".to_owned(),
            suggestion: "Update the downloader or try another quality.".to_owned(),
            suggest_update: true,
            can_retry: true,
        };
    }
    if lower.contains("429")
        || lower.contains("too many requests")
        || lower.contains("confirm you're not a bot")
        || lower.contains("not a bot")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-104",
            reason: "Too many requests".to_owned(),
            suggestion: "Wait a minute, then retry.".to_owned(),
            suggest_update: true,
            can_retry: true,
        };
    }
    if lower.contains("signature")
        || lower.contains("nsig")
        || lower.contains("unable to extract")
        || lower.contains("extractor")
        || lower.contains("po token")
        || lower.contains("http error 400")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-105",
            reason: "Downloader needs update".to_owned(),
            suggestion: "Update the downloader and retry.".to_owned(),
            suggest_update: true,
            can_retry: true,
        };
    }
    if lower.contains("requested format") {
        return DownloadDiagnosis {
            code: "YIP-DL-106",
            reason: "Quality unavailable".to_owned(),
            suggestion: "Pick another quality or update the downloader.".to_owned(),
            suggest_update: true,
            can_retry: true,
        };
    }
    if lower.contains("age-restricted")
        || lower.contains("age restricted")
        || lower.contains("age gate")
        || lower.contains("confirm your age")
        || lower.contains("verify your age")
        || lower.contains("inappropriate for some users")
        || lower.contains("sign in to confirm")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-107",
            reason: "Restricted video".to_owned(),
            suggestion: "This video needs sign-in or age verification.".to_owned(),
            suggest_update: false,
            can_retry: false,
        };
    }
    if lower.contains("private video")
        || lower.contains("members-only")
        || lower.contains("join this channel")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-108",
            reason: "Private or members-only".to_owned(),
            suggestion: "Cannot download without access.".to_owned(),
            suggest_update: false,
            can_retry: false,
        };
    }
    if lower.contains("video unavailable")
        || lower.contains("has been removed")
        || lower.contains("copyright")
        || lower.contains("video is no longer available")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-109",
            reason: "Video unavailable".to_owned(),
            suggestion: "Check if it still plays on YouTube.".to_owned(),
            suggest_update: false,
            can_retry: false,
        };
    }
    if lower.contains("no space left") || lower.contains("disk full") {
        return DownloadDiagnosis {
            code: "YIP-DL-110",
            reason: "Not enough disk space".to_owned(),
            suggestion: "Free up space or pick another folder.".to_owned(),
            suggest_update: false,
            can_retry: true,
        };
    }
    if lower.contains("permission denied") || lower.contains("access is denied") {
        return DownloadDiagnosis {
            code: "YIP-DL-111",
            reason: "Folder permission denied".to_owned(),
            suggestion: "Pick a different download folder.".to_owned(),
            suggest_update: false,
            can_retry: true,
        };
    }
    if lower.contains("errno 22")
        || lower.contains("invalid argument")
        || lower.contains("file name too long")
    {
        return DownloadDiagnosis {
            code: "YIP-DL-112",
            reason: "Invalid file path".to_owned(),
            suggestion: "Try a shorter folder path and retry.".to_owned(),
            suggest_update: true,
            can_retry: true,
        };
    }
    DownloadDiagnosis {
        code: "YIP-DL-199",
        reason: "Download failed".to_owned(),
        suggestion: "Update the downloader or retry shortly.".to_owned(),
        suggest_update: true,
        can_retry: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnoses_common_download_failures() {
        let dns = diagnose_error(
            "[youtube] A2VEnUUEB8c: Unable to download API page: HTTPSConnection(host='www.youtube.com', port=443): Failed to resolve 'www.youtube.com' ([Errno 11001] getaddrinfo failed)",
        );
        assert_eq!(dns.code, "YIP-DL-101");
        assert!(!dns.suggest_update);
        assert!(dns.can_retry);
        assert!(!should_try_next_strategy(
            "failed to resolve 'www.youtube.com' ([errno 11001] getaddrinfo failed)"
        ));

        let conn = diagnose_error("HTTPSConnection timed out reading stream");
        assert_eq!(conn.code, "YIP-DL-102");

        let d403 = diagnose_error("unable to download video data: HTTP Error 403: Forbidden");
        assert_eq!(d403.code, "YIP-DL-103");
        assert!(d403.suggest_update);
        assert!(d403.can_retry);
        assert!(should_try_next_strategy("http error 403: forbidden"));

        let age = diagnose_error(
            "Sign in to confirm your age. This video may be inappropriate for some users.",
        );
        assert_eq!(age.code, "YIP-DL-107");
        assert!(!age.can_retry);
        assert!(!age.suggest_update);

        let dpriv = diagnose_error("Private video. Sign in if you've been granted access");
        assert_eq!(dpriv.code, "YIP-DL-108");
        assert!(!dpriv.can_retry);
        assert!(!dpriv.suggest_update);
        assert!(!should_try_next_strategy("private video"));

        let path_err = diagnose_error("[Errno 22] Invalid argument: 'bad'");
        assert_eq!(path_err.code, "YIP-DL-112");

        let unknown = diagnose_error("something completely unexpected happened");
        assert_eq!(unknown.code, "YIP-DL-199");
    }
}
