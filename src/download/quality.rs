//! Download quality presets.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadQuality {
    Best,
    P1080,
    P720,
    P480,
    Audio,
}

impl DownloadQuality {
    pub fn as_id(self) -> &'static str {
        match self {
            DownloadQuality::Best => "best",
            DownloadQuality::P1080 => "p1080",
            DownloadQuality::P720 => "p720",
            DownloadQuality::P480 => "p480",
            DownloadQuality::Audio => "audio",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "best" => Some(DownloadQuality::Best),
            "p1080" => Some(DownloadQuality::P1080),
            "p720" => Some(DownloadQuality::P720),
            "p480" => Some(DownloadQuality::P480),
            "audio" => Some(DownloadQuality::Audio),
            _ => None,
        }
    }

    pub fn file_tag(self) -> &'static str {
        match self {
            DownloadQuality::Best => "best",
            DownloadQuality::P1080 => "1080p",
            DownloadQuality::P720 => "720p",
            DownloadQuality::P480 => "480p",
            DownloadQuality::Audio => "audio",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DownloadQuality::Best => "Best available",
            DownloadQuality::P1080 => "1080p",
            DownloadQuality::P720 => "720p",
            DownloadQuality::P480 => "480p",
            DownloadQuality::Audio => "Audio only",
        }
    }
}
