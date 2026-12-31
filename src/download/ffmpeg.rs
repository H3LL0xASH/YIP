//! Optional on-demand `ffmpeg` installer for merging 1080p+ video and audio streams.

use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::fs;
#[cfg(target_os = "windows")]
use std::io::{Read, Write};
#[cfg(target_os = "windows")]
use std::path::Path;
#[cfg(target_os = "windows")]
use std::process::{Command, Stdio};
#[cfg(target_os = "windows")]
use std::time::{Duration, Instant};

use super::process::command_works;
#[cfg(target_os = "windows")]
use super::process::hide_console;
use super::ToolSetupUpdate;
use crate::app_data;

#[cfg(target_os = "windows")]
const FFMPEG_ZIP_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
#[cfg(target_os = "windows")]
pub const FFMPEG_FILE: &str = "ffmpeg.exe";
#[cfg(target_os = "windows")]
const FFPROBE_FILE: &str = "ffprobe.exe";
#[cfg(not(target_os = "windows"))]
pub const FFMPEG_FILE: &str = "ffmpeg";

#[cfg(target_os = "windows")]
const MIN_ZIP_BYTES: u64 = 10_000_000;

pub(crate) fn resolve() -> Result<PathBuf, String> {
    let dest = app_data::bin_dir().join(FFMPEG_FILE);
    if dest.is_file() && command_works(&dest, "-version") {
        super::guard::lock_tool_file(&dest);
        return Ok(dest);
    }
    if command_works(Path::new("ffmpeg"), "-version") {
        return Ok(PathBuf::from("ffmpeg"));
    }
    Err("HD downloads are not set up".to_owned())
}

pub(crate) fn install(on_update: impl Fn(ToolSetupUpdate)) -> Result<PathBuf, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = on_update;
        return Err("Install ffmpeg via your package manager (e.g. brew install ffmpeg or apt install ffmpeg).".to_owned());
    }
    #[cfg(target_os = "windows")]
    {
        let bin = app_data::bin_dir();
        fs::create_dir_all(&bin)
            .map_err(|err| format!("Could not prepare the download folder: {err}"))?;

        let zip = bin.join("ffmpeg-download.zip");
        let extract = bin.join("ffmpeg-extract");
        let _ = fs::remove_file(&zip);
        let _ = fs::remove_dir_all(&extract);

        if let Err(err) = download_zip(&zip, &on_update) {
            let _ = fs::remove_file(&zip);
            return Err(err);
        }

        on_update(ToolSetupUpdate::Extracting);
        let prepared = unpack(&zip, &extract).and_then(|()| {
            let found = find_ffmpeg(&extract, 0)
                .ok_or_else(|| "The download did not contain the expected files.".to_owned())?;
            let dest = bin.join(FFMPEG_FILE);
            super::guard::unlock_tool_file(&dest);
            if let Err(err) = place_binary(&found, &dest) {
                if dest.is_file() {
                    super::guard::lock_tool_file(&dest);
                }
                return Err(err);
            }
            if let Some(probe_src) = find_named(&extract, FFPROBE_FILE, 0) {
                let probe_dest = bin.join(FFPROBE_FILE);
                super::guard::unlock_tool_file(&probe_dest);
                if place_binary(&probe_src, &probe_dest).is_ok() {
                    super::guard::lock_tool_file(&probe_dest);
                }
            }
            Ok(dest)
        });
        let _ = fs::remove_file(&zip);
        let _ = fs::remove_dir_all(&extract);
        let dest = prepared?;

        on_update(ToolSetupUpdate::Verifying);
        if !command_works(&dest, "-version") {
            let _ = fs::remove_file(&dest);
            return Err("ffmpeg failed verification after download. Please retry.".to_owned());
        }
        super::guard::lock_tool_file(&dest);
        on_update(ToolSetupUpdate::Done);
        Ok(dest)
    }
}

#[cfg(target_os = "windows")]
fn download_zip(dest: &Path, on_update: &impl Fn(ToolSetupUpdate)) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .timeout_write(Duration::from_secs(60))
        .build();
    let response = agent
        .get(FFMPEG_ZIP_URL)
        .call()
        .map_err(|err| format!("Could not download HD support: {err}"))?;
    let total = response
        .header("Content-Length")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| *v > 0);
    let mut reader = response.into_reader();
    let mut file =
        fs::File::create(dest).map_err(|err| format!("Could not start the download: {err}"))?;

    let mut buffer = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    let mut last_report = Instant::now() - Duration::from_secs(1);
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("The download was interrupted: {err}"))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|err| format!("Could not save the download: {err}"))?;
        received += read as u64;
        if last_report.elapsed() >= Duration::from_millis(150) {
            on_update(ToolSetupUpdate::Progress {
                percent: progress_percent(received, total),
                received,
            });
            last_report = Instant::now();
        }
    }
    file.flush()
        .map_err(|err| format!("Could not finish the download: {err}"))?;
    drop(file);

    if received < MIN_ZIP_BYTES {
        return Err("The download was incomplete. Try again.".to_owned());
    }
    if let Some(expected) = total {
        if received != expected {
            return Err("The download was incomplete. Check your connection.".to_owned());
        }
    }
    on_update(ToolSetupUpdate::Progress {
        percent: Some(100.0),
        received,
    });
    Ok(())
}

#[cfg(target_os = "windows")]
fn unpack(zip: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|err| format!("Could not unpack the download: {err}"))?;
    let tar_ok = run_hidden(Command::new("tar.exe").arg("-xf").arg(zip).arg("-C").arg(dest));
    if tar_ok && find_ffmpeg(dest, 0).is_some() {
        return Ok(());
    }
    let script = format!(
        "$ProgressPreference = 'SilentlyContinue'; Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        zip.display().to_string().replace('\'', "''"),
        dest.display().to_string().replace('\'', "''"),
    );
    let ps_ok = run_hidden(
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(&script),
    );
    if ps_ok && find_ffmpeg(dest, 0).is_some() {
        Ok(())
    } else {
        Err("Could not unpack the download.".to_owned())
    }
}

#[cfg(target_os = "windows")]
fn run_hidden(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_console(command);
    command.status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn find_ffmpeg(dir: &Path, depth: usize) -> Option<PathBuf> {
    find_named(dir, FFMPEG_FILE, depth)
}

#[cfg(target_os = "windows")]
fn find_named(dir: &Path, target: &str, depth: usize) -> Option<PathBuf> {
    if depth > 6 {
        return None;
    }
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_dir() {
            subdirs.push(path);
        } else if ft.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target))
        {
            return Some(path);
        }
    }
    subdirs.into_iter().find_map(|d| find_named(&d, target, depth + 1))
}

#[cfg(target_os = "windows")]
fn place_binary(found: &Path, dest: &Path) -> Result<(), String> {
    let partial = dest.with_extension("exe.part");
    let _ = fs::remove_file(&partial);
    fs::copy(found, &partial).map_err(|err| format!("Could not install the download: {err}"))?;
    let _ = fs::remove_file(dest);
    fs::rename(&partial, dest).map_err(|err| {
        let _ = fs::remove_file(&partial);
        format!("Could not install the download: {err}")
    })
}

pub fn progress_percent(received: u64, total: Option<u64>) -> Option<f32> {
    total
        .filter(|t| *t > 0)
        .map(|t| ((received.min(t) as f64 / t as f64) * 100.0) as f32)
}
