//! YouTube-specific ad-endpoint rules, split into Standard and Aggressive sets.
//!
//! - `Standard` blocks confirmed, everyday YouTube ad-selection and reporting
//!   endpoints alongside EasyList/uBlock Origin filter lists.
//! - `Aggressive` adds hardened endpoints for situations where YouTube shifts
//!   ad delivery or adds new ad-break signals.

/// High-confidence YouTube ad endpoints blocked in both Standard and Aggressive modes.
/// Note: `/api/stats/atr` is intentionally excluded because it is Google's session/attestation
/// check rather than an ad URL, and blocking it can disrupt playback or logged-in sessions.
const STANDARD_AD_ENDPOINTS: &[&str] = &[
    "youtube.com/api/stats/ads",
    "youtube.com/pagead/",
    "youtube.com/ptracking",
    "youtube.com/get_midroll_info",
];

/// Extra hardened fragments blocked only in Aggressive mode.
const HARDENED_AD_ENDPOINTS: &[&str] = &[
    "youtube.com/youtubei/v1/player/ad_break",
    "youtube.com/pcs/activeview",
    "youtube.com/pagead/viewthroughconversion",
    "doubleclick.net/pagead/",
];

/// Returns `true` for high-confidence YouTube ad endpoints (Standard + Aggressive).
#[cfg(test)]
pub fn matches_standard_endpoint(url: &str) -> bool {
    matches_standard_lower(&url.to_ascii_lowercase())
}

/// Zero-allocation version when the caller already lowercased `url`.
pub fn matches_standard_lower(lower: &str) -> bool {
    if STANDARD_AD_ENDPOINTS.iter().any(|frag| lower.contains(frag)) {
        return true;
    }
    if lower.contains("googlevideo.com/videoplayback") && lower.contains("adformat=") {
        return true;
    }
    if lower.contains("youtube.com/get_video_info") && lower.contains("adformat=") {
        return true;
    }
    false
}

/// Returns `true` for extra hardened YouTube ad endpoints (Aggressive only).
#[cfg(test)]
pub fn matches_hardened_endpoint(url: &str) -> bool {
    matches_hardened_lower(&url.to_ascii_lowercase())
}

/// Zero-allocation version when the caller already lowercased `url`.
pub fn matches_hardened_lower(lower: &str) -> bool {
    if HARDENED_AD_ENDPOINTS.iter().any(|frag| lower.contains(frag)) {
        return true;
    }
    if lower.contains("googlevideo.com/videoplayback")
        && (lower.contains("&oad=") || lower.contains("?oad="))
    {
        return true;
    }
    if lower.contains("youtube.com/api/stats/qoe") && lower.contains("adformat=") {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_matches_known_ad_endpoints_without_false_positives() {
        assert!(matches_standard_endpoint(
            "https://www.youtube.com/api/stats/ads?x=1"
        ));
        assert!(matches_standard_endpoint(
            "https://www.youtube.com/get_midroll_info"
        ));
        assert!(matches_standard_endpoint(
            "https://www.youtube.com/PAGEAD/adview"
        ));
        assert!(matches_standard_endpoint(
            "https://rr1---sn.googlevideo.com/videoplayback?expire=1&adformat=15_2"
        ));
        assert!(!matches_standard_endpoint(
            "https://www.youtube.com/watch?v=abc"
        ));
        assert!(!matches_standard_endpoint(
            "https://www.youtube.com/api/stats/watchtime"
        ));
        assert!(!matches_standard_endpoint(
            "https://rr1---sn.googlevideo.com/videoplayback?expire=1&itag=18"
        ));
    }

    #[test]
    fn hardened_matches_extra_endpoints_only() {
        assert!(matches_hardened_endpoint(
            "https://www.youtube.com/youtubei/v1/player/ad_break?prettyPrint=false"
        ));
        assert!(matches_hardened_endpoint(
            "https://rr1---sn.googlevideo.com/videoplayback?expire=1&oad=1234"
        ));
        assert!(!matches_hardened_endpoint(
            "https://www.youtube.com/api/stats/watchtime"
        ));
        assert!(!matches_hardened_endpoint(
            "https://www.youtube.com/youtubei/v1/player"
        ));
    }
}
