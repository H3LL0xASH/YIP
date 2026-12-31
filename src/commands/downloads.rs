use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use crate::browser::policy;
use crate::download::{
    self, DownloadQuality, DownloadRecord, DownloadUpdate, PausedDownload, ToolSetupUpdate,
};
use crate::platform;
use crate::shell::file_name;
use crate::state::{
    self, AppState, DownloadErrorView, DownloadJobView, InnerState, JobControl, Panel,
    WINDOW_LABEL,
};
use crate::ManagedState;

const MAX_PARALLEL_DOWNLOADS: usize = 4;

pub fn maybe_probe_video_sizes(app: &AppHandle, state: &Arc<AppState>, force: bool) {
    let (probe, warn_missing_tool) = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !force && !g.auto_fetch_sizes {
            (None, false)
        } else if !g.downloader_available
            || (!g.downloader_system && !download::downloader_exists_fast())
        {
            g.downloader_available = false;
            (None, force)
        } else if !policy::is_video_url(&g.current_url) {
            (None, false)
        } else if let Some(id) = download::video_id(&g.current_url) {
            if g.size_cache.contains_key(&id) || g.size_inflight.contains(&id) {
                (None, false)
            } else {
                g.size_inflight.insert(id.clone());
                (Some((id, g.current_url.clone(), g.hd_available)), false)
            }
        } else {
            (None, false)
        }
    };
    if warn_missing_tool {
        state.notify_download(app, "Set up the downloader first to check sizes");
        return;
    }
    let Some((id, url, hd_merge)) = probe else {
        return;
    };
    state.emit_state(app);

    let handle = app.clone();
    let st = Arc::clone(state);
    download::spawn_size_probe(url, hd_merge, move |res| {
        {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.size_inflight.remove(&id);
            if let Ok(sizes) = res {
                if g.size_cache.len() > 64 {
                    g.size_cache.clear();
                }
                g.size_cache.insert(id, sizes);
            }
        }
        st.emit_state(&handle);
    });
}

fn batch_avg_percent(g: &InnerState) -> Option<f32> {
    let total = g.batch_total.max(1);
    let mut sum = g.batch_done as f32 * 100.0;
    let mut any_pct = g.batch_done > 0;
    for j in g.downloads_active.iter().filter(|j| !j.paused) {
        if let Some(p) = j.percent {
            sum += p;
            any_pct = true;
        }
    }
    any_pct.then_some((sum / total as f32).clamp(0.0, 100.0))
}

fn note_job_removed(g: &mut InnerState) {
    let running = g.downloads_active.iter().filter(|j| !j.paused).count() as u32;
    if running == 0 {
        g.batch_done = 0;
        g.batch_total = 0;
    } else {
        g.batch_total = (g.batch_done + running).max(g.batch_done + 1);
    }
}

fn suggest_alternate_quality(
    failed: DownloadQuality,
    sizes: Option<&download::VideoSizes>,
) -> Option<DownloadQuality> {
    let sizes = sizes?;
    let is_avail = |q: DownloadQuality| match q {
        DownloadQuality::Best => sizes.best.is_some(),
        DownloadQuality::P1080 => sizes.p1080.is_some(),
        DownloadQuality::P720 => sizes.p720.is_some(),
        DownloadQuality::P480 => sizes.p480.is_some(),
        DownloadQuality::Audio => sizes.audio.is_some(),
    };
    let order = match failed {
        DownloadQuality::Best | DownloadQuality::P1080 => {
            &[DownloadQuality::P720, DownloadQuality::P480, DownloadQuality::Audio][..]
        }
        DownloadQuality::P720 => &[DownloadQuality::P480, DownloadQuality::Audio][..],
        DownloadQuality::P480 => &[DownloadQuality::Audio, DownloadQuality::P720][..],
        DownloadQuality::Audio => &[DownloadQuality::P480, DownloadQuality::P720][..],
    };
    order.iter().copied().find(|q| *q != failed && is_avail(*q))
}

fn push_download_error(g: &mut InnerState, mut err: DownloadErrorView) {
    g.download_errors
        .retain(|e| !(e.retry_url == err.retry_url && e.retry_quality == err.retry_quality));
    if err.id == 0 {
        err.id = 1;
    }
    g.download_errors.insert(0, err);
    g.download_errors.truncate(4);
}

fn persist_paused_jobs(g: &InnerState) {
    let list: Vec<PausedDownload> = g
        .downloads_active
        .iter()
        .filter(|j| j.paused)
        .map(|j| PausedDownload {
            video_id: j.video_id.clone(),
            url: j.url.clone(),
            quality_id: j.quality_id.clone(),
            folder: j.folder.clone(),
            title: j.title.clone(),
            thumbnail: j.thumbnail.clone(),
            percent: j.percent,
        })
        .collect();
    download::save_paused(&list);
}

#[allow(clippy::too_many_arguments)]
fn spawn_job_worker(
    app: &AppHandle,
    state: &Arc<AppState>,
    job_id: u64,
    url: String,
    vid: String,
    thumb: String,
    display_title: String,
    quality: DownloadQuality,
    folder: PathBuf,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    initial_pct: f32,
) {
    let handle = app.clone();
    let st = Arc::clone(state);
    let retry_url = url.clone();
    let retry_quality = quality.as_id().to_owned();
    let job_folder = folder.clone();
    let cancel_cb = Arc::clone(&cancel);
    let pause_cb = Arc::clone(&pause);
    download::spawn_download(
        url,
        quality,
        folder,
        cancel,
        pause,
        initial_pct,
        move |update| match update {
            DownloadUpdate::Preparing(msg) => {
                if cancel_cb.load(Ordering::Relaxed) || pause_cb.load(Ordering::Relaxed) {
                    return;
                }
                {
                    let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(job) = g.downloads_active.iter_mut().find(|j| j.id == job_id) {
                        if job.paused {
                            return;
                        }
                        job.processing = false;
                        job.status = msg.clone();
                        job.speed.clear();
                        job.eta.clear();
                    } else {
                        return;
                    }
                    g.status = msg;
                }
                st.emit_state(&handle);
            }
            DownloadUpdate::Progress {
                percent,
                speed,
                eta,
                status,
            } => {
                if cancel_cb.load(Ordering::Relaxed) || pause_cb.load(Ordering::Relaxed) {
                    return;
                }
                let pct = percent.clamp(0.0, 99.0);
                {
                    let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let shown_pct = if let Some(job) =
                        g.downloads_active.iter_mut().find(|j| j.id == job_id)
                    {
                        if job.paused {
                            return;
                        }
                        let next_pct = pct.max(job.percent.unwrap_or(0.0));
                        job.processing = false;
                        job.percent = Some(next_pct);
                        job.speed = speed.clone();
                        job.eta = eta.clone();
                        job.status = status.clone();
                        next_pct
                    } else {
                        return;
                    };
                    let running_count = g.downloads_active.iter().filter(|j| !j.paused).count();
                    if g.batch_total > 1 {
                        let done = g.batch_done;
                        let total = g.batch_total;
                        g.status = match batch_avg_percent(&g) {
                            Some(avg) => format!("Downloading {done}/{total} · {avg:.0}%"),
                            None => format!("Downloading {done}/{total} · starting…"),
                        };
                    } else if running_count >= 1 {
                        g.status = if speed.is_empty() {
                            format!("{status} {shown_pct:.0}%")
                        } else if eta.is_empty() || eta == "N/A" {
                            format!("{shown_pct:.0}% · {speed}")
                        } else {
                            format!("{shown_pct:.0}% · {speed} · ETA {eta}")
                        };
                    }
                }
                st.emit_state(&handle);
            }
            DownloadUpdate::Processing(msg) => {
                if cancel_cb.load(Ordering::Relaxed) || pause_cb.load(Ordering::Relaxed) {
                    return;
                }
                {
                    let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(job) = g.downloads_active.iter_mut().find(|j| j.id == job_id) {
                        if job.paused {
                            return;
                        }
                        job.processing = true;
                        job.percent = Some(job.percent.unwrap_or(98.0).max(98.0));
                        job.speed.clear();
                        job.eta.clear();
                        job.status = msg.clone();
                    } else {
                        return;
                    }
                    g.status = if g.batch_total > 1 {
                        format!("{msg} · {}/{}", g.batch_done, g.batch_total)
                    } else {
                        msg
                    };
                }
                st.emit_state(&handle);
            }
            DownloadUpdate::Finished { path, video_id } => {
                let msg = {
                    let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.downloads_active.retain(|j| j.id != job_id);
                    g.download_controls.remove(&job_id);
                    g.batch_done = g.batch_done.saturating_add(1);
                    let prev_done = g.batch_done;
                    let prev_total = g.batch_total.max(prev_done);
                    let running_left = g.downloads_active.iter().filter(|j| !j.paused).count();
                    if running_left == 0 {
                        g.batch_done = 0;
                        g.batch_total = 0;
                    } else {
                        g.batch_total = prev_total.max(prev_done + running_left as u32);
                    }
                    persist_paused_jobs(&g);
                    // Avoid spawning PyInstaller `yt-dlp.exe --version` after every finish.
                    g.downloader_available = true;
                    let rec_id = video_id.unwrap_or_else(|| vid.clone());
                    let rec_thumb = if rec_id.is_empty() {
                        thumb.clone()
                    } else {
                        download::thumbnail_url(&rec_id)
                    };
                    if let Some(path) = path {
                        let name = file_name(&path);
                        download::remember_download(
                            &mut g.history,
                            DownloadRecord {
                                path,
                                title: display_title.clone(),
                                quality: quality.label().to_owned(),
                                video_id: rec_id,
                                thumbnail: rec_thumb,
                            },
                        );
                        if prev_total > 1 {
                            format!("Downloaded {prev_done}/{prev_total} · {name}")
                        } else {
                            format!("Downloaded · {name}")
                        }
                    } else if prev_total > 1 {
                        format!("Downloaded {prev_done}/{prev_total}")
                    } else {
                        "Download finished".to_owned()
                    }
                };
                st.notify(&handle, msg);
            }
            DownloadUpdate::Failed(err) => {
                let (was_cancelled, was_paused) = {
                    let g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let cancel_flag = cancel_cb.load(Ordering::Relaxed)
                        || g.download_controls
                            .get(&job_id)
                            .is_some_and(|c| c.cancel.load(Ordering::Relaxed));
                    let pause_flag = pause_cb.load(Ordering::Relaxed)
                        || g.download_controls
                            .get(&job_id)
                            .is_some_and(|c| c.pause.load(Ordering::Relaxed));
                    (err == "Download cancelled" || cancel_flag, err == "Download paused" || pause_flag)
                };
                if was_cancelled {
                    let removed = {
                        let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                        let before = g.downloads_active.len();
                        g.downloads_active.retain(|j| j.id != job_id);
                        g.download_controls.remove(&job_id);
                        if g.downloads_active.len() != before {
                            note_job_removed(&mut g);
                            persist_paused_jobs(&g);
                            true
                        } else {
                            false
                        }
                    };
                    download::cleanup_partials(&job_folder, &vid, quality.file_tag());
                    if removed {
                        st.notify_download(&handle, "Download cancelled");
                    }
                } else if was_paused {
                    let changed = {
                        let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                        let had_ctrl = g.download_controls.remove(&job_id).is_some();
                        let mut updated = false;
                        if let Some(job) = g.downloads_active.iter_mut().find(|j| j.id == job_id) {
                            if !job.paused {
                                job.paused = true;
                                job.processing = false;
                                job.speed.clear();
                                job.eta.clear();
                                job.status = "Paused".to_owned();
                                updated = true;
                            }
                        }
                        if updated || had_ctrl {
                            note_job_removed(&mut g);
                            persist_paused_jobs(&g);
                        }
                        updated
                    };
                    if changed {
                        st.notify_download(&handle, "Download paused");
                    }
                } else {
                    let diag = download::diagnose_error(&err);
                    download::log_download_error(diag.code, quality.label(), &vid, &err);
                    let err_id = st.next_job_id.fetch_add(1, Ordering::Relaxed);
                    {
                        let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                        g.downloads_active.retain(|j| j.id != job_id);
                        g.download_controls.remove(&job_id);
                        note_job_removed(&mut g);
                        persist_paused_jobs(&g);
                        let alt = suggest_alternate_quality(quality, g.size_cache.get(&vid));
                        let suggestion = if let Some(alt_q) = alt {
                            format!("{} Try {} instead.", diag.suggestion, alt_q.label())
                        } else {
                            diag.suggestion
                        };
                        push_download_error(
                            &mut g,
                            DownloadErrorView {
                                id: err_id,
                                code: diag.code.to_owned(),
                                title: display_title.clone(),
                                quality_label: quality.label().to_owned(),
                                reason: format!("{} · {}", quality.label(), diag.reason),
                                suggestion,
                                suggest_update: diag.suggest_update,
                                can_retry: diag.can_retry,
                                retry_url: retry_url.clone(),
                                retry_quality: retry_quality.clone(),
                                alt_quality: alt.map(|q| q.as_id().to_owned()),
                                alt_quality_label: alt.map(|q| format!("Try {}", q.label())),
                            },
                        );
                    }
                    st.set_persistent_status(
                        &handle,
                        format!("{} failed ({}) · {}", quality.label(), diag.code, diag.reason),
                    );
                }
            }
        },
    );
}

fn start_download_for(
    app: &AppHandle,
    state: &Arc<AppState>,
    url: String,
    title: String,
    quality: DownloadQuality,
) {
    let (folder, running_count, dup_state, downloader_ok) = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let vid = download::video_id(&url).unwrap_or_default();
        let q_label = quality.label();
        let dup = (!vid.is_empty())
            .then(|| {
                g.downloads_active
                    .iter()
                    .find(|j| j.video_id == vid && j.quality == q_label)
                    .map(|j| j.paused)
            })
            .flatten();
        let running = g.downloads_active.iter().filter(|j| !j.paused).count();
        let dl_ok = g.downloader_available
            && (g.downloader_system || download::downloader_exists_fast());
        if !dl_ok {
            g.downloader_available = false;
        }
        (g.download_folder.clone(), running, dup, dl_ok)
    };
    if !downloader_ok {
        state.notify_download(
            app,
            "yt-dlp is not installed — download it from Download tools above",
        );
        return;
    }
    if let Some(is_paused) = dup_state {
        if is_paused {
            state.notify_download(
                app,
                format!("Already paused for {} — press Resume", quality.label()),
            );
        } else {
            state.notify_download(app, format!("Already downloading {}", quality.label()));
        }
        return;
    }
    if running_count >= MAX_PARALLEL_DOWNLOADS {
        state.notify_download(
            app,
            format!(
                "Up to {MAX_PARALLEL_DOWNLOADS} downloads can run at once — pause or cancel one first."
            ),
        );
        return;
    }
    if !policy::is_video_url(&url) {
        state.notify_download(app, "Open a YouTube video first");
        return;
    }
    if let Err(err) = std::fs::create_dir_all(&folder) {
        download::log_download_error(
            "YIP-DL-113",
            quality.label(),
            &download::video_id(&url).unwrap_or_default(),
            &format!("create_dir_all {}: {err}", folder.display()),
        );
        let err_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
        {
            let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
            push_download_error(
                &mut g,
                DownloadErrorView {
                    id: err_id,
                    code: "YIP-DL-113".to_owned(),
                    title: title.clone(),
                    quality_label: quality.label().to_owned(),
                    reason: "Cannot open folder".to_owned(),
                    suggestion: "Pick another download folder and retry.".to_owned(),
                    suggest_update: false,
                    can_retry: true,
                    retry_url: url,
                    retry_quality: quality.as_id().to_owned(),
                    alt_quality: None,
                    alt_quality_label: None,
                },
            );
        }
        state.set_persistent_status(app, "Cannot open folder (YIP-DL-113)");
        return;
    }

    let vid = download::video_id(&url).unwrap_or_default();
    let thumb = if vid.is_empty() {
        String::new()
    } else {
        download::thumbnail_url(&vid)
    };
    let display_title = if title.is_empty() {
        "YouTube video".to_owned()
    } else {
        title
    };
    let job_id = state.next_job_id.fetch_add(1, Ordering::Relaxed);
    let cancel = Arc::new(AtomicBool::new(false));
    let pause = Arc::new(AtomicBool::new(false));
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let q_id = quality.as_id();
        g.download_errors
            .retain(|e| !(e.retry_url == url && e.retry_quality == q_id));
        g.download_controls.insert(
            job_id,
            JobControl {
                cancel: Arc::clone(&cancel),
                pause: Arc::clone(&pause),
            },
        );
        if g.batch_total == 0 {
            g.batch_done = 0;
        }
        g.downloads_active.push(DownloadJobView {
            id: job_id,
            video_id: vid.clone(),
            url: url.clone(),
            quality_id: q_id.to_owned(),
            folder: folder.clone(),
            thumbnail: thumb.clone(),
            title: display_title.clone(),
            quality: quality.label().to_owned(),
            percent: None,
            speed: String::new(),
            eta: String::new(),
            status: "Starting…".to_owned(),
            paused: false,
            processing: false,
        });
        let running_now = g.downloads_active.iter().filter(|j| !j.paused).count() as u32;
        g.batch_total = g.batch_done + running_now;
    }
    state.notify(app, format!("Starting {} download…", quality.label()));
    spawn_job_worker(
        app,
        state,
        job_id,
        url,
        vid,
        thumb,
        display_title,
        quality,
        folder,
        cancel,
        pause,
        0.0,
    );
}

#[tauri::command]
pub fn start_download(app: AppHandle, state: State<'_, ManagedState>, quality: DownloadQuality) {
    let (url, title) = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.current_url.clone(), state::clean_video_title(&g.page_title))
    };
    start_download_for(&app, &state, url, title, quality);
}

#[tauri::command]
pub fn retry_download(
    app: AppHandle,
    state: State<'_, ManagedState>,
    error_id: u64,
    quality: Option<DownloadQuality>,
) {
    let req = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.download_errors
            .iter()
            .find(|e| e.id == error_id)
            .and_then(|e| {
                let q = quality.or_else(|| DownloadQuality::from_id(&e.retry_quality))?;
                (!e.retry_url.is_empty()).then(|| (e.retry_url.clone(), e.title.clone(), q))
            })
    };
    if let Some((url, title, q)) = req {
        start_download_for(&app, &state, url, title, q);
    }
}

#[tauri::command]
pub fn dismiss_download_error(app: AppHandle, state: State<'_, ManagedState>, error_id: u64) {
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.download_errors.retain(|e| e.id != error_id);
    }
    state.emit_state(&app);
}

#[tauri::command]
pub fn remove_history_item(app: AppHandle, state: State<'_, ManagedState>, path: String) {
    let changed = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        download::remove_download(&mut g.history, Path::new(&path))
    };
    if changed {
        state.emit_state(&app);
    }
}

#[tauri::command]
pub fn delete_downloaded_file(app: AppHandle, state: State<'_, ManagedState>, path: String) {
    let target = PathBuf::from(&path);
    let res = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        download::delete_downloaded_file(&mut g.history, &target)
    };
    match res {
        Ok(true) => state.notify_download(&app, format!("Deleted · {}", file_name(&target))),
        Ok(false) => {}
        Err(err) => state.notify_download(&app, err),
    }
}

#[tauri::command]
pub fn pause_download(app: AppHandle, state: State<'_, ManagedState>, job_id: u64) {
    let changed = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(pos) = g
            .downloads_active
            .iter()
            .position(|j| j.id == job_id && !j.paused)
        else {
            return;
        };
        if let Some(ctrl) = g.download_controls.remove(&job_id) {
            ctrl.pause.store(true, Ordering::Relaxed);
        }
        let job = &mut g.downloads_active[pos];
        job.paused = true;
        job.processing = false;
        job.speed.clear();
        job.eta.clear();
        job.status = "Paused".to_owned();
        note_job_removed(&mut g);
        persist_paused_jobs(&g);
        true
    };
    if changed {
        state.notify_download(&app, "Download paused");
    }
}

#[tauri::command]
pub fn resume_download(app: AppHandle, state: State<'_, ManagedState>, job_id: u64) {
    let resume_req = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let running_count = g.downloads_active.iter().filter(|j| !j.paused).count();
        let Some(pos) = g
            .downloads_active
            .iter()
            .position(|j| j.id == job_id && j.paused)
        else {
            return;
        };
        if running_count >= MAX_PARALLEL_DOWNLOADS {
            drop(g);
            state.notify_download(
                &app,
                format!(
                    "Up to {MAX_PARALLEL_DOWNLOADS} downloads can run at once — pause or cancel one first."
                ),
            );
            return;
        }
        let Some(quality) = DownloadQuality::from_id(&g.downloads_active[pos].quality_id) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        let job = &mut g.downloads_active[pos];
        job.paused = false;
        job.processing = false;
        job.speed.clear();
        job.eta.clear();
        job.status = "Resuming…".to_owned();
        let req = (
            job.url.clone(),
            job.video_id.clone(),
            job.thumbnail.clone(),
            job.title.clone(),
            quality,
            job.folder.clone(),
            job.percent.unwrap_or(0.0),
            Arc::clone(&cancel),
            Arc::clone(&pause),
        );
        g.download_controls
            .insert(job_id, JobControl { cancel, pause });
        let running_now = g.downloads_active.iter().filter(|j| !j.paused).count() as u32;
        if running_now == 1 && g.batch_total == 0 {
            g.batch_done = 0;
            g.batch_total = 1;
        } else {
            g.batch_total = g.batch_done + running_now;
        }
        persist_paused_jobs(&g);
        req
    };
    let (url, vid, thumb, display_title, quality, folder, initial_pct, cancel, pause) = resume_req;
    state.notify(&app, format!("Resuming {} download…", quality.label()));
    spawn_job_worker(
        &app,
        &state,
        job_id,
        url,
        vid,
        thumb,
        display_title,
        quality,
        folder,
        cancel,
        pause,
        initial_pct,
    );
}

#[tauri::command]
pub fn cancel_download(app: AppHandle, state: State<'_, ManagedState>, job_id: u64) {
    let cleanup = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ctrl) = g.download_controls.remove(&job_id) {
            ctrl.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(pos) = g.downloads_active.iter().position(|j| j.id == job_id) {
            let job = g.downloads_active.remove(pos);
            note_job_removed(&mut g);
            persist_paused_jobs(&g);
            let tag = DownloadQuality::from_id(&job.quality_id).map(|q| q.file_tag());
            Some((job.folder, job.video_id, tag))
        } else {
            None
        }
    };
    if let Some((folder, vid, tag)) = cleanup {
        state.notify_download(&app, "Download cancelled");
        if let Some(tag) = tag {
            let _ = std::thread::Builder::new()
                .name("yip-dl-cancel-clean".into())
                .spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    download::cleanup_partials(&folder, &vid, tag);
                });
        }
    }
}

#[tauri::command]
pub fn probe_video_sizes(app: AppHandle, state: State<'_, ManagedState>) {
    maybe_probe_video_sizes(&app, &state, true);
}

#[tauri::command]
pub fn set_auto_fetch_sizes(app: AppHandle, state: State<'_, ManagedState>, enabled: bool) {
    download::save_auto_fetch_sizes(enabled);
    let should_probe = {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.auto_fetch_sizes = enabled;
        enabled && g.panel == Some(Panel::Downloads)
    };
    state.notify(
        &app,
        if enabled {
            "Auto-fetch quality sizes · On"
        } else {
            "Auto-fetch quality sizes · Off"
        },
    );
    if should_probe {
        maybe_probe_video_sizes(&app, &state, false);
    }
}

#[tauri::command]
pub fn choose_download_folder(app: AppHandle, state: State<'_, ManagedState>) {
    let start_dir = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.download_folder.clone()
    };
    let handle = app.clone();
    let st = Arc::clone(&state);
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Choose a folder for downloads")
            .set_directory(&start_dir);
        if let Some(window) = handle.get_window(WINDOW_LABEL) {
            dialog = dialog.set_parent(&window);
        }
        let Some(folder) = dialog.pick_folder() else {
            return;
        };
        if let Err(err) = std::fs::create_dir_all(&folder) {
            download::log_download_error(
                "YIP-DL-113",
                "folder",
                "",
                &format!("choose_download_folder {}: {err}", folder.display()),
            );
            let err_id = st.next_job_id.fetch_add(1, Ordering::Relaxed);
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                push_download_error(
                    &mut g,
                    DownloadErrorView {
                        id: err_id,
                        code: "YIP-DL-113".to_owned(),
                        title: "Download folder".to_owned(),
                        quality_label: String::new(),
                        reason: "Cannot use this folder".to_owned(),
                        suggestion: "Pick a different folder.".to_owned(),
                        suggest_update: false,
                        can_retry: false,
                        retry_url: String::new(),
                        retry_quality: String::new(),
                        alt_quality: None,
                        alt_quality_label: None,
                    },
                );
            }
            st.set_persistent_status(&handle, "Cannot use folder (YIP-DL-113)");
            return;
        }
        download::save_folder(&folder);
        {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.download_folder = folder.clone();
            g.download_errors.retain(|e| e.title != "Download folder");
        }
        st.notify(&handle, format!("Downloads save to {}", folder.display()));
    });
}

#[tauri::command]
pub fn install_downloader(app: AppHandle, state: State<'_, ManagedState>) {
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.downloader_setup.installing {
            return;
        }
        g.downloader_setup = state::ToolSetupView {
            installing: true,
            percent: None,
            status: "Starting…".to_owned(),
            error: None,
        };
    }
    state.set_persistent_status(&app, "Setting up downloader…");

    let handle = app.clone();
    let st = Arc::clone(&state);
    download::spawn_downloader_install(move |update| match update {
        ToolSetupUpdate::Progress { percent, received } => {
            let msg = match percent {
                Some(p) => format!("Downloading… {p:.0}%"),
                None => format!("Downloading… {:.1} MB", received as f64 / (1024.0 * 1024.0)),
            };
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.downloader_setup.percent = percent;
                g.downloader_setup.status = msg;
            }
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Extracting => {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.downloader_setup.status = "Unpacking…".to_owned();
            drop(g);
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Verifying => {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.downloader_setup.status = "Verifying…".to_owned();
            drop(g);
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Done => {
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.downloader_available = true;
                g.downloader_system = false;
                g.downloader_updated_at = download::load_downloader_updated_at();
                g.downloader_setup = state::ToolSetupView::default();
            }
            st.notify(&handle, "Downloader ready");
        }
        ToolSetupUpdate::Failed(err) => {
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.downloader_setup.installing = false;
                g.downloader_setup.status.clear();
                g.downloader_setup.error = Some(err.clone());
            }
            st.set_persistent_status(&handle, format!("Downloader setup failed · {err}"));
        }
    });
}

#[tauri::command]
pub fn install_hd(app: AppHandle, state: State<'_, ManagedState>) {
    {
        let mut g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.hd_available || g.hd_setup.installing {
            return;
        }
        g.hd_setup = state::ToolSetupView {
            installing: true,
            percent: None,
            status: "Starting…".to_owned(),
            error: None,
        };
    }
    state.set_persistent_status(&app, "Setting up HD downloads…");

    let handle = app.clone();
    let st = Arc::clone(&state);
    download::spawn_hd_setup(move |update| match update {
        ToolSetupUpdate::Progress { percent, received } => {
            let msg = match percent {
                Some(p) => format!("Downloading… {p:.0}%"),
                None => format!("Downloading… {:.0} MB", received as f64 / (1024.0 * 1024.0)),
            };
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.hd_setup.percent = percent;
                g.hd_setup.status = msg;
            }
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Extracting => {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.hd_setup.percent = Some(100.0);
            g.hd_setup.status = "Unpacking…".to_owned();
            drop(g);
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Verifying => {
            let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.hd_setup.status = "Checking…".to_owned();
            drop(g);
            st.emit_state(&handle);
        }
        ToolSetupUpdate::Done => {
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.hd_available = true;
                g.hd_system = false;
                g.hd_setup = state::ToolSetupView::default();
            }
            st.notify(&handle, "HD downloads ready");
        }
        ToolSetupUpdate::Failed(err) => {
            {
                let mut g = st.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.hd_setup.installing = false;
                g.hd_setup.status.clear();
                g.hd_setup.error = Some(err.clone());
            }
            st.set_persistent_status(&handle, format!("HD setup failed · {err}"));
        }
    });
}

/// Restricts IPC file open/reveal actions strictly to tracked download history entries.
fn history_path(history: &[DownloadRecord], target: &Path) -> Option<PathBuf> {
    let target_canon = std::fs::canonicalize(target).ok();
    history.iter().find_map(|rec| {
        if rec.path == target {
            return Some(rec.path.clone());
        }
        let same = match (&target_canon, std::fs::canonicalize(&rec.path).ok()) {
            (Some(a), Some(b)) => *a == b,
            _ => false,
        };
        same.then(|| rec.path.clone())
    })
}

#[tauri::command]
pub fn open_path(app: AppHandle, state: State<'_, ManagedState>, path: String) {
    let p = PathBuf::from(path);
    let p = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        match history_path(&g.history, &p) {
            Some(allowed) => allowed,
            None => {
                drop(g);
                state.set_persistent_status(&app, "Not a downloaded file");
                return;
            }
        }
    };
    match platform::open_path(&p) {
        Ok(()) => state.notify(&app, format!("Opened {}", file_name(&p))),
        Err(err) => state.set_persistent_status(&app, format!("Could not open · {err}")),
    }
}

#[tauri::command]
pub fn reveal_path(app: AppHandle, state: State<'_, ManagedState>, path: String) {
    let p = PathBuf::from(path);
    let p = {
        let g = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        match history_path(&g.history, &p) {
            Some(allowed) => allowed,
            None => {
                drop(g);
                state.set_persistent_status(&app, "Not a downloaded file");
                return;
            }
        }
    };
    match platform::reveal_path(&p) {
        Ok(()) => state.notify(&app, format!("Showing {} in folder", file_name(&p))),
        Err(err) => state.set_persistent_status(&app, format!("Could not reveal · {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(path: PathBuf) -> DownloadRecord {
        DownloadRecord {
            path,
            title: "t".into(),
            quality: "720p".into(),
            video_id: "aaaaaaaaaaa".into(),
            thumbnail: String::new(),
        }
    }

    #[test]
    fn only_download_history_paths_are_allowed() {
        let dir = std::env::temp_dir().join(format!("yip-path-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let allowed = dir.join("video.mp4");
        let denied = dir.join("private.txt");
        let _ = std::fs::write(&allowed, b"x");
        let _ = std::fs::write(&denied, b"x");
        let history = vec![record(allowed.clone())];

        assert_eq!(history_path(&history, &allowed), Some(allowed.clone()));
        assert_eq!(history_path(&history, &denied), None);
        assert_eq!(history_path(&history, &dir.join("missing.mp4")), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
