//! On-demand `yt-dlp` binary resolver, updater, and stream download runner.

use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::diagnose::{download_error, is_invalid_filename_error, should_try_next_strategy};
use super::metadata::{cleanup_sidecars, find_output, video_id};
use super::process::{command_works, command_works_cancelable, hide_console, kill_process_tree};
use super::quality::DownloadQuality;
use super::{DownloadUpdate, ToolSetupUpdate};
use crate::app_data;

#[cfg(target_os = "windows")]
pub const YTDLP_FILE: &str = "yt-dlp.exe";
#[cfg(not(target_os = "windows"))]
pub const YTDLP_FILE: &str = "yt-dlp";

#[cfg(target_os = "windows")]
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
#[cfg(target_os = "macos")]
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const YTDLP_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64";
#[cfg(all(target_os = "linux", target_arch = "arm"))]
const YTDLP_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_armv7l";
#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "macos"),
    not(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "arm")
    ))
))]
const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp";

const MIN_BINARY_BYTES: u64 = 1_500_000;

pub(crate) fn resolve() -> Result<PathBuf, String> {
    let cancel = AtomicBool::new(false);
    let pause = AtomicBool::new(false);
    resolve_cancelable(&cancel, &pause)
}

pub(crate) fn resolve_cancelable(
    cancel: &AtomicBool,
    pause: &AtomicBool,
) -> Result<PathBuf, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled".to_owned());
    }
    if pause.load(Ordering::Relaxed) {
        return Err("Download paused".to_owned());
    }
    let dest = app_data::bin_dir().join(YTDLP_FILE);
    if dest.is_file() && command_works_cancelable(&dest, "--version", cancel, pause) {
        super::guard::lock_tool_file(&dest);
        return Ok(dest);
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled".to_owned());
    }
    if pause.load(Ordering::Relaxed) {
        return Err("Download paused".to_owned());
    }
    if command_works_cancelable(Path::new("yt-dlp"), "--version", cancel, pause) {
        return Ok(PathBuf::from("yt-dlp"));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled".to_owned());
    }
    if pause.load(Ordering::Relaxed) {
        return Err("Download paused".to_owned());
    }
    Err("Downloader not installed yet".to_owned())
}

pub(crate) fn install_or_update(on_update: impl Fn(ToolSetupUpdate)) -> Result<PathBuf, String> {
    let bin = app_data::bin_dir();
    fs::create_dir_all(&bin)
        .map_err(|err| format!("Could not prepare downloader folder: {err}"))?;

    let dest = bin.join(YTDLP_FILE);
    let partial = bin.join(format!("{YTDLP_FILE}.part"));
    let _ = fs::remove_file(&partial);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .timeout_write(Duration::from_secs(60))
        .build();
    let response = agent
        .get(YTDLP_URL)
        .set("Cache-Control", "no-cache")
        .set("Pragma", "no-cache")
        .call()
        .map_err(|err| format!("Could not download yt-dlp: {err}"))?;
    let total = response
        .header("Content-Length")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| *v > 0);
    let mut reader = response.into_reader();
    let mut file =
        fs::File::create(&partial).map_err(|err| format!("Could not save yt-dlp: {err}"))?;

    let mut buffer = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    let mut last_report = Instant::now() - Duration::from_secs(1);
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("Download interrupted: {err}"))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|err| format!("Could not write yt-dlp: {err}"))?;
        received += read as u64;
        if last_report.elapsed() >= Duration::from_millis(150) {
            let percent = total.map(|t| ((received.min(t) as f64 / t as f64) * 100.0) as f32);
            on_update(ToolSetupUpdate::Progress { percent, received });
            last_report = Instant::now();
        }
    }
    file.flush()
        .map_err(|err| format!("Could not finish yt-dlp download: {err}"))?;
    drop(file);

    if received < MIN_BINARY_BYTES {
        let _ = fs::remove_file(&partial);
        return Err("Downloaded file was incomplete. Try again.".to_owned());
    }
    if let Some(expected) = total {
        if received != expected {
            let _ = fs::remove_file(&partial);
            return Err("Download was incomplete. Check your connection.".to_owned());
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&partial) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&partial, perms);
        }
    }

    super::guard::unlock_tool_file(&dest);
    let _ = fs::remove_file(&dest);
    fs::rename(&partial, &dest).map_err(|err| {
        let _ = fs::remove_file(&partial);
        if dest.is_file() {
            super::guard::lock_tool_file(&dest);
        }
        format!("Could not install yt-dlp: {err}")
    })?;

    on_update(ToolSetupUpdate::Verifying);
    if !command_works(&dest, "--version") {
        let _ = fs::remove_file(&dest);
        return Err("yt-dlp failed verification after download. Please retry.".to_owned());
    }
    super::guard::lock_tool_file(&dest);
    super::save_downloader_updated_now();
    on_update(ToolSetupUpdate::Done);
    Ok(dest)
}

#[derive(Clone, Copy, Debug)]
enum OutputMode {
    Readable,
    Restricted,
    IdOnly,
}

impl OutputMode {
    fn apply(self, command: &mut Command, quality_tag: &str) {
        match self {
            OutputMode::Readable => {
                #[cfg(target_os = "windows")]
                command.arg("--windows-filenames");
                command
                    .arg("--trim-filenames")
                    .arg("96")
                    .arg("-o")
                    .arg(format!("%(title).72s [%(id)s] [{quality_tag}].%(ext)s"));
            }
            OutputMode::Restricted => {
                command
                    .arg("--restrict-filenames")
                    .arg("--trim-filenames")
                    .arg("70")
                    .arg("-o")
                    .arg(format!("%(title).46s [%(id)s] [{quality_tag}].%(ext)s"));
            }
            OutputMode::IdOnly => {
                command
                    .arg("-o")
                    .arg(format!("%(id)s [{quality_tag}].%(ext)s"));
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DownloadStrategy {
    status: &'static str,
    no_cache: bool,
    extractor_args: Option<&'static str>,
    concurrent_fragments: &'static str,
    http_chunk_size: Option<&'static str>,
    force_ipv4: bool,
    force_progressive: bool,
}

const DOWNLOAD_STRATEGIES: &[DownloadStrategy] = &[
    DownloadStrategy {
        status: "Starting…",
        no_cache: false,
        extractor_args: None,
        concurrent_fragments: "8",
        http_chunk_size: Some("10M"),
        force_ipv4: false,
        force_progressive: false,
    },
    DownloadStrategy {
        status: "Trying alternate method (2/3)…",
        // `--no-cache-dir` avoids races between parallel yt-dlp processes.
        no_cache: true,
        extractor_args: Some("youtube:player_client=android,mweb,web"),
        concurrent_fragments: "4",
        http_chunk_size: None,
        force_ipv4: false,
        force_progressive: false,
    },
    DownloadStrategy {
        status: "Trying backup method (3/3)…",
        no_cache: true,
        extractor_args: Some("youtube:player_client=default,-tv"),
        concurrent_fragments: "1",
        http_chunk_size: None,
        force_ipv4: true,
        force_progressive: true,
    },
];

pub(crate) fn download(
    url: &str,
    quality: DownloadQuality,
    folder: &Path,
    cancel: &Arc<AtomicBool>,
    pause: &Arc<AtomicBool>,
    initial_pct: f32,
    on_update: impl Fn(DownloadUpdate),
) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|err| format!("Could not open the download folder: {err}"))?;

    let tool = match resolve_cancelable(cancel, pause) {
        Ok(path) => path,
        Err(err) if err == "Download cancelled" || err == "Download paused" => return Err(err),
        Err(_) => {
            on_update(DownloadUpdate::Preparing(
                "Setting up downloader (one-time)…".to_owned(),
            ));
            install_or_update(|update| match update {
                ToolSetupUpdate::Progress { percent, received } => {
                    let msg = match percent {
                        Some(p) => format!("Setting up downloader… {p:.0}%"),
                        None => format!(
                            "Setting up downloader… {:.1} MB",
                            received as f64 / (1024.0 * 1024.0)
                        ),
                    };
                    on_update(DownloadUpdate::Preparing(msg));
                }
                ToolSetupUpdate::Verifying => {
                    on_update(DownloadUpdate::Preparing("Checking downloader…".to_owned()));
                }
                _ => {}
            })?
        }
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled".to_owned());
    }
    if pause.load(Ordering::Relaxed) {
        return Err("Download paused".to_owned());
    }

    let hd_tool = super::ffmpeg::resolve().ok();
    let quality_tag = quality.file_tag();
    let started = SystemTime::now();
    let mut embed_thumb = hd_tool.is_some();

    let filename_modes = [
        OutputMode::Readable,
        OutputMode::Restricted,
        OutputMode::IdOnly,
    ];
    let mut primary_err = String::new();
    let mut last_err = String::new();

    for (strat_idx, strategy) in DOWNLOAD_STRATEGIES.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Download cancelled".to_owned());
        }
        if pause.load(Ordering::Relaxed) {
            return Err("Download paused".to_owned());
        }
        if strat_idx > 0 {
            on_update(DownloadUpdate::Preparing(strategy.status.to_owned()));
        }

        let mut advance_strategy = false;
        for (mode_idx, mode) in filename_modes.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err("Download cancelled".to_owned());
            }
            if pause.load(Ordering::Relaxed) {
                return Err("Download paused".to_owned());
            }
            let res = run_attempt(
                &tool,
                url,
                quality,
                folder,
                hd_tool.as_deref(),
                *mode,
                quality_tag,
                *strategy,
                embed_thumb,
                initial_pct,
                cancel,
                pause,
                &on_update,
            );
            match res {
                Ok(()) => {
                    let id = video_id(url);
                    let audio_only = quality == DownloadQuality::Audio;
                    let path = find_output(folder, id.as_deref(), quality_tag, started, audio_only);
                    if !audio_only && path.is_none() && !strategy.force_progressive {
                        primary_err = "Video merge did not produce a playable video file.".to_owned();
                        advance_strategy = true;
                        break;
                    }
                    if let Some(vid_id) = id.as_deref() {
                        cleanup_sidecars(folder, vid_id, quality_tag);
                    }
                    on_update(DownloadUpdate::Finished { path, video_id: id });
                    return Ok(());
                }
                Err(err) => {
                    if err == "Download cancelled" || err == "Download paused" {
                        return Err(err);
                    }
                    let lower = err.to_ascii_lowercase();
                    if embed_thumb
                        && (lower.contains("embedthumbnail")
                            || lower.contains("thumbnail")
                            || lower.contains("postprocessing")
                            || lower.contains("ffprobe")
                            || lower.contains("ffmpeg")
                            || lower.contains("merger"))
                    {
                        embed_thumb = false;
                        match run_attempt(
                            &tool,
                            url,
                            quality,
                            folder,
                            hd_tool.as_deref(),
                            *mode,
                            quality_tag,
                            *strategy,
                            false,
                            initial_pct,
                            cancel,
                            pause,
                            &on_update,
                        ) {
                            Ok(()) => {
                                let id = video_id(url);
                                let audio_only = quality == DownloadQuality::Audio;
                                let path = find_output(
                                    folder,
                                    id.as_deref(),
                                    quality_tag,
                                    started,
                                    audio_only,
                                );
                                if !audio_only && path.is_none() && !strategy.force_progressive {
                                    primary_err =
                                        "Video merge did not produce a playable video file."
                                            .to_owned();
                                    advance_strategy = true;
                                    break;
                                }
                                if let Some(vid_id) = id.as_deref() {
                                    cleanup_sidecars(folder, vid_id, quality_tag);
                                }
                                on_update(DownloadUpdate::Finished { path, video_id: id });
                                return Ok(());
                            }
                            Err(retry_err) => {
                                if retry_err == "Download cancelled"
                                    || retry_err == "Download paused"
                                {
                                    return Err(retry_err);
                                }
                                let rl = retry_err.to_ascii_lowercase();
                                if primary_err.is_empty() && !rl.contains("requested format") {
                                    primary_err = retry_err.clone();
                                }
                                last_err = retry_err;
                                if is_invalid_filename_error(&rl)
                                    && mode_idx + 1 < filename_modes.len()
                                {
                                    on_update(DownloadUpdate::Preparing(
                                        "Retrying with safer filename…".to_owned(),
                                    ));
                                    continue;
                                }
                                advance_strategy = should_try_next_strategy(&rl);
                                break;
                            }
                        }
                    }

                    if primary_err.is_empty() && !lower.contains("requested format") {
                        primary_err = err.clone();
                    }
                    last_err = err;
                    if is_invalid_filename_error(&lower) && mode_idx + 1 < filename_modes.len() {
                        on_update(DownloadUpdate::Preparing(
                            "Retrying with safer filename…".to_owned(),
                        ));
                        continue;
                    }
                    advance_strategy = should_try_next_strategy(&lower);
                    break;
                }
            }
        }

        if !advance_strategy {
            break;
        }
    }

    if !primary_err.is_empty() {
        Err(primary_err)
    } else {
        Err(last_err)
    }
}

#[allow(clippy::too_many_arguments)]
fn run_attempt(
    tool: &Path,
    url: &str,
    quality: DownloadQuality,
    folder: &Path,
    hd_tool: Option<&Path>,
    output_mode: OutputMode,
    quality_tag: &str,
    strategy: DownloadStrategy,
    embed_thumb: bool,
    initial_pct: f32,
    cancel: &Arc<AtomicBool>,
    pause: &Arc<AtomicBool>,
    on_update: &impl Fn(DownloadUpdate),
) -> Result<(), String> {
    let mut command = Command::new(tool);
    command
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg("--ignore-config")
        .arg("--continue")
        .arg("--newline")
        .arg("--no-playlist")
        .arg("--no-colors")
        .arg("--no-warnings")
        .arg("--no-mtime")
        .arg("--encoding")
        .arg("utf-8")
        .arg("--concurrent-fragments")
        .arg(strategy.concurrent_fragments)
        .arg("--retries")
        .arg("6")
        .arg("--fragment-retries")
        .arg("6")
        .arg("--file-access-retries")
        .arg("5")
        .arg("--retry-sleep")
        .arg("1")
        .arg("--progress-template")
        .arg(
            "download:YIP_PROGRESS %(progress._percent_str)s|%(progress._speed_str)s|\
             %(progress._eta_str)s",
        )
        .arg("-P")
        .arg(folder);
    if strategy.no_cache {
        command.arg("--no-cache-dir");
    }
    if let Some(ext_args) = strategy.extractor_args {
        command.arg("--extractor-args").arg(ext_args);
    }
    if let Some(chunk) = strategy.http_chunk_size {
        command.arg("--http-chunk-size").arg(chunk);
    }
    if strategy.force_ipv4 {
        command.arg("--force-ipv4");
    }
    output_mode.apply(&mut command, quality_tag);
    let use_merge = hd_tool.is_some()
        && !strategy.force_progressive
        && quality != DownloadQuality::Audio;
    command
        .arg("--format-sort")
        .arg("res,ext:mp4:m4a")
        .arg("-f")
        .arg(format_selector(quality, use_merge));
    if use_merge {
        command.arg("--merge-output-format").arg("mp4");
    }
    if let Some(hd_tool) = hd_tool {
        let loc = hd_tool
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(hd_tool);
        command.arg("--ffmpeg-location").arg(loc);
        if embed_thumb && !strategy.force_progressive {
            command
                .arg("--embed-thumbnail")
                .arg("--convert-thumbnails")
                .arg("jpg");
        }
    }
    command
        .arg(url)
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_console(&mut command);

    let mut child = command
        .spawn()
        .map_err(|err| format!("Could not start the download: {err}"))?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "The downloader did not start correctly.".to_owned())?;
    let stderr_thread = std::thread::spawn(move || read_tail(stderr));

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "The downloader did not start correctly.".to_owned())?;
    let child_pid = child.id();
    let watch_done = Arc::new(AtomicBool::new(false));
    let wd = Arc::clone(&watch_done);
    let wc = Arc::clone(cancel);
    let wp = Arc::clone(pause);
    // Kill the full process tree within ~40ms even while stdout is blocked on Working/Merging.
    let watcher = std::thread::Builder::new()
        .name("yip-dl-kill-watch".into())
        .spawn(move || {
            while !wd.load(Ordering::Acquire) {
                if wc.load(Ordering::Relaxed) || wp.load(Ordering::Relaxed) {
                    kill_process_tree(child_pid);
                    break;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        })
        .ok();

    let expect_merge = use_merge;
    let mut stream_idx: u32 = 0;
    let mut max_pct: f32 = initial_pct.clamp(0.0, 97.0);
    let mut last_stage = String::new();
    let mut last_report = Instant::now() - Duration::from_secs(1);
    let mut cancelled = false;
    let mut paused = false;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if cancel.load(Ordering::Relaxed) {
            kill_process_tree(child_pid);
            let _ = child.kill();
            cancelled = true;
            break;
        }
        if pause.load(Ordering::Relaxed) {
            kill_process_tree(child_pid);
            let _ = child.kill();
            paused = true;
            break;
        }
        if let Some(stage) = processing_stage(&line) {
            if last_stage != stage {
                last_stage = stage.to_owned();
                on_update(DownloadUpdate::Processing(last_stage.clone()));
            }
            continue;
        }
        if line.starts_with("[download] Destination:") {
            stream_idx += 1;
            continue;
        }
        let Some(rest) = line.strip_prefix("YIP_PROGRESS ") else {
            continue;
        };
        let Some((raw_pct, speed, eta)) = parse_progress(rest) else {
            continue;
        };
        let (percent, stage_label) =
            map_stream_progress(raw_pct, expect_merge, stream_idx, max_pct);
        max_pct = percent;
        if last_report.elapsed() >= Duration::from_millis(250) || raw_pct >= 100.0 {
            on_update(DownloadUpdate::Progress {
                percent,
                speed,
                eta,
                status: stage_label.to_owned(),
            });
            last_report = Instant::now();
        }
    }

    watch_done.store(true, Ordering::Release);
    if let Some(t) = watcher {
        let _ = t.join();
    }
    let status = child
        .wait()
        .map_err(|err| format!("The download was interrupted: {err}"))?;
    let stderr_text = stderr_thread.join().unwrap_or_default();

    if cancelled || cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled".to_owned());
    }
    if paused || pause.load(Ordering::Relaxed) {
        return Err("Download paused".to_owned());
    }
    if !status.success() {
        return Err(download_error(&stderr_text));
    }
    Ok(())
}

pub(crate) fn format_selector(quality: DownloadQuality, hd_merge: bool) -> &'static str {
    match quality {
        DownloadQuality::Best => {
            if hd_merge {
                "bv*+ba/b"
            } else {
                "b"
            }
        }
        DownloadQuality::P1080 => {
            if hd_merge {
                "bv*[height<=1080]+ba/b[height<=1080]"
            } else {
                "b[height<=1080]/b"
            }
        }
        DownloadQuality::P720 => {
            if hd_merge {
                "bv*[height<=720]+ba/b[height<=720]"
            } else {
                "b[height<=720]/b"
            }
        }
        DownloadQuality::P480 => {
            if hd_merge {
                "bv*[height<=480]+ba/b[height<=480]"
            } else {
                "b[height<=480]/b"
            }
        }
        DownloadQuality::Audio => "ba[ext=m4a]/ba/b",
    }
}

fn map_stream_progress(
    raw_pct: f32,
    expect_merge: bool,
    stream_idx: u32,
    prev_max: f32,
) -> (f32, &'static str) {
    let clamped = raw_pct.clamp(0.0, 100.0);
    let (mapped, label) = if expect_merge {
        if stream_idx <= 1 {
            (clamped * 0.85, "Downloading video…")
        } else {
            (85.0 + clamped * 0.12, "Downloading audio…")
        }
    } else {
        (clamped * 0.96, "Downloading…")
    };
    (mapped.max(prev_max).min(98.0), label)
}

fn processing_stage(line: &str) -> Option<&'static str> {
    if line.starts_with("[Merger]") {
        Some("Merging video & audio…")
    } else if line.starts_with("[EmbedThumbnail]") {
        Some("Adding video banner…")
    } else if line.starts_with("[VideoConvertor]")
        || line.starts_with("[ExtractAudio]")
        || line.starts_with("[Fixup")
        || line.starts_with("[Metadata]")
    {
        Some("Compiling file…")
    } else {
        None
    }
}

fn parse_progress(text: &str) -> Option<(f32, String, String)> {
    let mut parts = text.splitn(3, '|');
    let percent = parts
        .next()?
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f32>()
        .ok()?;
    let speed = parts.next().unwrap_or_default().trim().to_owned();
    let eta = parts.next().unwrap_or_default().trim().to_owned();
    Some((percent.clamp(0.0, 100.0), speed, eta))
}

fn read_tail(stderr: ChildStderr) -> String {
    let mut lines = VecDeque::new();
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        lines.push_back(line);
        if lines.len() > 12 {
            lines.pop_front();
        }
    }
    lines.into_iter().collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_match_hd_capability() {
        assert_eq!(format_selector(DownloadQuality::Best, true), "bv*+ba/b");
        assert_eq!(format_selector(DownloadQuality::Best, false), "b");
        assert_eq!(
            format_selector(DownloadQuality::P1080, true),
            "bv*[height<=1080]+ba/b[height<=1080]"
        );
        assert_eq!(
            format_selector(DownloadQuality::Audio, false),
            "ba[ext=m4a]/ba/b"
        );
    }

    #[test]
    fn progress_parses_cleanly() {
        assert_eq!(
            parse_progress(" 42.5%| 1.2MiB/s|00:12"),
            Some((42.5, "1.2MiB/s".to_owned(), "00:12".to_owned()))
        );
    }

    #[test]
    fn maps_multi_stream_progress_monotonically_and_detects_postprocess() {
        let (v_end, v_label) = map_stream_progress(100.0, true, 1, 0.0);
        assert_eq!(v_end, 85.0);
        assert_eq!(v_label, "Downloading video…");

        let (a_start, a_label) = map_stream_progress(0.0, true, 2, v_end);
        assert_eq!(a_start, 85.0);
        assert_eq!(a_label, "Downloading audio…");

        let (a_mid, _) = map_stream_progress(50.0, true, 2, a_start);
        assert!(a_mid > 85.0 && a_mid < 97.0);

        assert_eq!(
            processing_stage("[Merger] Merging formats into \"out.mkv\""),
            Some("Merging video & audio…")
        );
        assert_eq!(
            processing_stage("[EmbedThumbnail] ffmpeg: Adding thumbnail"),
            Some("Adding video banner…")
        );
        assert_eq!(
            processing_stage("[FixupM3u8] Fixing MPEG-TS"),
            Some("Compiling file…")
        );
    }
}
