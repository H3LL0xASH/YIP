//! Helpers for running external CLI tools (`yt-dlp`, `ffmpeg`) without console flashes.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
// PyInstaller-bundled `yt-dlp.exe` unpacks on first launch and can take >5s while Defender scans it.
const PROBE_TIMEOUT: Duration = Duration::from_secs(25);

pub(crate) fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    #[cfg(not(windows))]
    let _ = command;
}

pub(crate) fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_console(&mut cmd);
        let _ = cmd.status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

pub(crate) fn command_works(program: &Path, arg: &str) -> bool {
    let cancel = AtomicBool::new(false);
    let pause = AtomicBool::new(false);
    command_works_cancelable(program, arg, &cancel, &pause)
}

pub(crate) fn command_works_cancelable(
    program: &Path,
    arg: &str,
    cancel: &AtomicBool,
    pause: &AtomicBool,
) -> bool {
    let mut command = Command::new(program);
    command
        .arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_console(&mut command);
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let pid = child.id();
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        if cancel.load(Ordering::Relaxed) || pause.load(Ordering::Relaxed) {
            kill_process_tree(pid);
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    kill_process_tree(pid);
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => {
                kill_process_tree(pid);
                let _ = child.kill();
                return false;
            }
        }
    }
}
