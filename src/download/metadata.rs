//! Video ID extraction, format-size probing, output lookup, and partial cleanup.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use super::process::hide_console;
use super::ytdlp::resolve;
use super::{format_bytes, VideoSizes};

pub(crate) fn video_id(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let path = parsed.path();

    if host == "youtu.be" {
        let id = path.trim_start_matches('/').split('/').next()?;
        return (!id.is_empty()).then(|| id.to_owned());
    }
    if path == "/watch" {
        return parsed
            .query_pairs()
            .find(|(k, v)| k == "v" && !v.is_empty())
            .map(|(_, v)| v.into_owned());
    }
    for prefix in ["/shorts/", "/live/", "/embed/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let id = rest.split('/').next()?;
            return (!id.is_empty()).then(|| id.to_owned());
        }
    }
    None
}

pub(crate) fn probe_sizes(url: &str, hd_merge: bool) -> Result<VideoSizes, String> {
    let tool = resolve()?;
    let id = video_id(url).unwrap_or_default();

    let attempts: &[&[&str]] = &[
        &[],
        &["--no-cache-dir", "--extractor-args", "youtube:player_client=android,mweb,web"],
    ];
    let mut last_err = "Could not read video sizes".to_owned();
    for extra in attempts {
        let mut command = Command::new(&tool);
        command
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .arg("--ignore-config")
            .arg("--no-playlist")
            .arg("--no-warnings")
            .arg("--no-colors")
            .arg("--encoding")
            .arg("utf-8")
            .arg("-J")
            .arg("--no-download");
        for a in *extra {
            command.arg(a);
        }
        command
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_console(&mut command);

        match command.output() {
            Ok(output) if output.status.success() => {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    return Ok(parse_sizes_json(&json, &id, hd_merge));
                }
                last_err = "Invalid video metadata".to_owned();
            }
            Ok(_) => last_err = "Could not read video sizes".to_owned(),
            Err(err) => last_err = format!("Could not read video sizes: {err}"),
        }
    }
    Err(last_err)
}

fn parse_sizes_json(json: &serde_json::Value, id: &str, hd_merge: bool) -> VideoSizes {
    let duration = json.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let Some(formats) = json.get("formats").and_then(|v| v.as_array()) else {
        return VideoSizes {
            video_id: id.to_owned(),
            ..VideoSizes::default()
        };
    };

    let size_of = |f: &serde_json::Value| -> Option<u64> {
        f.get("filesize")
            .and_then(|v| v.as_u64())
            .filter(|b| *b > 0)
            .or_else(|| {
                f.get("filesize_approx")
                    .and_then(|v| v.as_u64())
                    .filter(|b| *b > 0)
            })
            .or_else(|| {
                let tbr = f.get("tbr").and_then(|v| v.as_f64())?;
                if tbr > 0.0 && duration > 0.0 {
                    Some((tbr * 1000.0 / 8.0 * duration) as u64)
                } else {
                    None
                }
            })
    };

    let mut best_m4a: Option<u64> = None;
    let mut best_any_audio: Option<u64> = None;
    for f in formats {
        if f.get("has_drm").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
        let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
        if vcodec == "none" && acodec != "none" {
            if let Some(bytes) = size_of(f) {
                let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("");
                if ext == "m4a" {
                    best_m4a = Some(best_m4a.map_or(bytes, |prev| prev.max(bytes)));
                }
                best_any_audio = Some(best_any_audio.map_or(bytes, |prev| prev.max(bytes)));
            }
        }
    }
    let audio_bytes = best_m4a.or(best_any_audio);

    // Strict resolution bands ensure unavailable qualities return None and stay hidden.
    let pick_video = |min_h: u64, max_h: Option<u64>| -> Option<u64> {
        let mut best: Option<(u64, bool, u64)> = None;
        for f in formats {
            if f.get("has_drm").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            if vcodec == "none" {
                continue;
            }
            let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
            let has_audio = acodec != "none";
            if !hd_merge && !has_audio {
                continue;
            }
            let h = f.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
            if h < min_h || max_h.is_some_and(|cap| h > cap) {
                continue;
            }
            let Some(vbytes) = size_of(f) else { continue };
            let total = if has_audio {
                vbytes
            } else {
                vbytes + audio_bytes.unwrap_or(0)
            };
            let is_mp4 = f
                .get("ext")
                .and_then(|v| v.as_str())
                .is_some_and(|e| e == "mp4");
            let cand = (h, is_mp4, total);
            if best.is_none_or(|prev| cand > prev) {
                best = Some(cand);
            }
        }
        best.map(|(_, _, b)| b)
    };

    VideoSizes {
        video_id: id.to_owned(),
        best: pick_video(1, None).map(format_bytes),
        p1080: pick_video(900, Some(1150)).map(format_bytes),
        p720: pick_video(600, Some(800)).map(format_bytes),
        p480: pick_video(400, Some(560)).map(format_bytes),
        audio: audio_bytes.map(format_bytes),
    }
}

fn is_stream_fragment_name(lower: &str) -> bool {
    let Some(dot_ext) = lower.rfind('.') else {
        return false;
    };
    let stem = &lower[..dot_ext];
    let Some(dot_f) = stem.rfind(".f") else {
        return false;
    };
    let digits = &stem[dot_f + 2..];
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn is_audio_ext(ext: &str) -> bool {
    matches!(
        ext,
        "m4a" | "mp3" | "opus" | "aac" | "flac" | "wav" | "ogg" | "weba"
    )
}

fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mp4" | "mkv" | "webm" | "mov" | "m4v")
}

pub(crate) fn cleanup_partials(folder: &Path, video_id: &str, quality_tag: &str) {
    if video_id.is_empty() {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let exact_frag = format!("[{video_id}] [{quality_tag}]");
    let id_only_frag = format!("{video_id} [{quality_tag}].");
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains(&exact_frag) && !name.starts_with(&id_only_frag) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let is_temp = lower.ends_with(".part")
            || lower.contains(".part-frag")
            || lower.ends_with(".ytdl")
            || lower.ends_with(".temp")
            || lower.ends_with(".webp")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".png")
            || is_stream_fragment_name(&lower);
        if is_temp {
            let _ = fs::remove_file(&path);
        }
    }
}

pub(crate) fn cleanup_sidecars(folder: &Path, video_id: &str, quality_tag: &str) {
    if video_id.is_empty() {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let exact_frag = format!("[{video_id}] [{quality_tag}]");
    let id_only_frag = format!("{video_id} [{quality_tag}].");
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains(&exact_frag) && !name.starts_with(&id_only_frag) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".webp")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".png")
            || is_stream_fragment_name(&lower)
        {
            let _ = fs::remove_file(&path);
        }
    }
}

pub(crate) fn find_output(
    folder: &Path,
    id: Option<&str>,
    quality_tag: &str,
    started: SystemTime,
    audio_only: bool,
) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?;
    let mut exact: Option<(SystemTime, PathBuf)> = None;
    let mut matching: Option<(SystemTime, PathBuf)> = None;
    let mut recent: Option<(SystemTime, PathBuf)> = None;
    let recent_cutoff = started
        .checked_sub(Duration::from_secs(5))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(
            ext.as_str(),
            "part" | "ytdl" | "temp" | "jpg" | "jpeg" | "png" | "webp"
        ) || is_stream_fragment_name(&lower)
        {
            continue;
        }
        if audio_only && !is_audio_ext(&ext) {
            continue;
        }
        if !audio_only && !is_video_ext(&ext) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        if let Some(id) = id {
            let exact_frag = format!("[{id}] [{quality_tag}]");
            let id_only_frag = format!("{id} [{quality_tag}].");
            if (name.contains(&exact_frag) || name.starts_with(&id_only_frag))
                && exact.as_ref().is_none_or(|(prev, _)| modified > *prev)
            {
                exact = Some((modified, path.clone()));
            }
            if (name.contains(&format!("[{id}]")) || name.starts_with(&format!("{id}.")))
                && matching.as_ref().is_none_or(|(prev, _)| modified > *prev)
            {
                matching = Some((modified, path.clone()));
            }
        }
        if modified >= recent_cutoff && recent.as_ref().is_none_or(|(prev, _)| modified > *prev) {
            recent = Some((modified, path));
        }
    }
    exact
        .map(|(_, path)| path)
        .or_else(|| matching.map(|(_, path)| path))
        .or_else(|| recent.map(|(_, path)| path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_parse_from_supported_url_forms() {
        assert_eq!(
            video_id("https://www.youtube.com/watch?v=abc123&t=10").as_deref(),
            Some("abc123")
        );
        assert_eq!(video_id("https://youtu.be/xyz789").as_deref(), Some("xyz789"));
        assert_eq!(
            video_id("https://www.youtube.com/shorts/sh1").as_deref(),
            Some("sh1")
        );
    }

    #[test]
    fn parses_video_sizes_from_formats_json() {
        let sample = serde_json::json!({
            "duration": 100.0,
            "formats": [
                { "vcodec": "none", "acodec": "mp4a.40.2", "ext": "m4a", "filesize": 2_000_000 },
                { "vcodec": "avc1", "acodec": "none", "ext": "mp4", "height": 1080, "filesize": 50_000_000 },
                { "vcodec": "avc1", "acodec": "none", "ext": "mp4", "height": 720, "filesize": 25_000_000 },
                { "vcodec": "avc1", "acodec": "mp4a", "ext": "mp4", "height": 480, "filesize": 12_000_000 }
            ]
        });
        let hd = parse_sizes_json(&sample, "abc123def45", true);
        assert_eq!(hd.p1080.as_deref(), Some("~49.6 MB"));
        assert_eq!(hd.p720.as_deref(), Some("~25.7 MB"));
        assert_eq!(hd.p480.as_deref(), Some("~11.4 MB"));
        assert_eq!(hd.audio.as_deref(), Some("~1.9 MB"));
        assert_eq!(hd.best.as_deref(), Some("~49.6 MB"));

        let no_hd = parse_sizes_json(&sample, "abc123def45", false);
        assert_eq!(no_hd.best.as_deref(), Some("~11.4 MB"));
        assert_eq!(no_hd.p1080, None);
        assert_eq!(no_hd.p720, None);
        assert_eq!(no_hd.p480.as_deref(), Some("~11.4 MB"));

        let only_720 = serde_json::json!({
            "formats": [
                { "vcodec": "none", "acodec": "mp4a.40.2", "ext": "m4a", "filesize": 1_500_000 },
                { "vcodec": "avc1", "acodec": "none", "ext": "mp4", "height": 720, "filesize": 20_000_000 }
            ]
        });
        let s720 = parse_sizes_json(&only_720, "vid720only1", true);
        assert_eq!(s720.p1080, None);
        assert!(s720.p720.is_some());
        assert_eq!(s720.p480, None);
    }

    #[test]
    fn find_output_separates_video_audio_and_fragments() {
        let dir = std::env::temp_dir().join(format!("yip-meta-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("Song [abc123] [1080p].mp4");
        let m4a = dir.join("Song [abc123] [1080p].m4a");
        let frag = dir.join("Song [abc123] [1080p].f137.mp4");
        let webp = dir.join("Song [abc123] [1080p].webp");
        fs::write(&frag, b"f").unwrap();
        fs::write(&mp4, b"v").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&m4a, b"a").unwrap();
        fs::write(&webp, b"w").unwrap();

        let now = SystemTime::now();
        assert_eq!(
            find_output(&dir, Some("abc123"), "1080p", now, false).as_deref(),
            Some(mp4.as_path())
        );
        assert_eq!(
            find_output(&dir, Some("abc123"), "1080p", now, true).as_deref(),
            Some(m4a.as_path())
        );
        cleanup_sidecars(&dir, "abc123", "1080p");
        assert!(!webp.exists());
        assert!(!frag.exists());
        assert!(mp4.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
