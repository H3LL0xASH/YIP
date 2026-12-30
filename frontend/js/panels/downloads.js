(() => {
  'use strict';

  const UI = window.YipUI;
  const { QUALITIES, el, fileName, parentName, invoke, makeThumbBox } = UI;

  const appendProgressBar = (parent, percent) => {
    const track = el('div', 'progress-track');
    const hasPct = percent !== null && percent !== undefined;
    const fill = el('div', `progress-fill${hasPct ? '' : ' indeterminate'}`);
    if (hasPct) fill.style.width = `${Math.max(0, Math.min(100, percent))}%`;
    track.appendChild(fill);
    parent.appendChild(track);
  };

  UI.panels.downloads = (body, s) => {
    const activeJobs = Array.isArray(s.downloadsActive) ? s.downloadsActive : [];
    if (activeJobs.length > 0) {
      const runningCount = activeJobs.filter((j) => !j.paused).length;
      const pausedCount = activeJobs.length - runningCount;
      let heading = 'DOWNLOADING';
      if (activeJobs.length > 1) {
        if (pausedCount > 0 && runningCount > 0) {
          heading = `DOWNLOADS (${runningCount} active · ${pausedCount} paused)`;
        } else if (pausedCount > 0) {
          heading = `DOWNLOADS (${pausedCount} paused)`;
        } else {
          heading = `DOWNLOADING (${runningCount})`;
        }
      } else if (pausedCount === 1) {
        heading = 'PAUSED';
      }
      body.appendChild(el('div', 'section-label', heading));
      for (const job of activeJobs) {
        const card = el('div', 'card card-pad dl-job-card');
        const top = el('div', 'dl-job-top');
        top.appendChild(makeThumbBox(job.thumbnail, 'dl-job-thumb', '▶'));
        const info = el('div', 'row-text');
        info.appendChild(el('div', 'row-title', job.title || 'Downloading…'));
        info.appendChild(el('div', 'row-sub', job.quality || ''));
        top.appendChild(info);
        card.appendChild(top);

        const track = el('div', 'progress-track');
        const hasPct = job.percent !== null && job.percent !== undefined;
        const fillClass = job.paused
          ? 'progress-fill paused'
          : `progress-fill${hasPct ? '' : ' indeterminate'}`;
        const fill = el('div', fillClass);
        if (hasPct) fill.style.width = `${Math.max(0, Math.min(100, job.percent))}%`;
        else if (job.paused) fill.style.width = '0%';
        track.appendChild(fill);
        card.appendChild(track);

        const foot = el('div', 'dl-job-foot');
        const meta = el('div', 'dl-job-meta');
        if (job.paused) {
          meta.appendChild(el('span', 'caption', hasPct ? `${Math.round(job.percent)}% · Paused` : 'Paused'));
        } else {
          const parts = [hasPct ? `${Math.round(job.percent)}%` : 'Working…'];
          if (job.status && (!job.speed || job.status.includes('audio') || job.processing)) {
            parts.push(job.status);
          }
          if (job.speed) parts.push(job.speed);
          if (job.eta && job.eta !== 'N/A') parts.push(`ETA ${job.eta}`);
          meta.appendChild(el('span', 'caption', parts.join(' · ') || job.status || ''));
        }
        foot.appendChild(meta);

        const acts = el('div', 'dl-job-actions');
        if (job.paused) {
          const resumeBtn = el('button', 'pill-btn sm primary', 'Resume');
          resumeBtn.addEventListener('click', () => invoke('resume_download', { jobId: job.id }));
          acts.appendChild(resumeBtn);
        } else {
          const pauseBtn = el('button', 'pill-btn sm', 'Pause');
          pauseBtn.disabled = !!job.processing;
          if (job.processing) pauseBtn.title = 'Cannot pause while compiling file';
          pauseBtn.addEventListener('click', () => invoke('pause_download', { jobId: job.id }));
          acts.appendChild(pauseBtn);
        }
        const cancelBtn = el('button', 'pill-btn sm danger', 'Cancel');
        cancelBtn.addEventListener('click', () => invoke('cancel_download', { jobId: job.id }));
        acts.appendChild(cancelBtn);
        foot.appendChild(acts);
        card.appendChild(foot);
        body.appendChild(card);
      }
    }

    const errors = Array.isArray(s.downloadErrors) ? s.downloadErrors : [];
    for (const err of errors) {
      const box = el('div', 'error-box');
      const head = el('div', 'err-head');
      head.appendChild(el('div', 'confirm-title', err.reason || 'Download failed'));
      const closeErr = el('button', 'err-close', '×');
      closeErr.title = 'Dismiss';
      closeErr.addEventListener('click', () => invoke('dismiss_download_error', { errorId: err.id }));
      head.appendChild(closeErr);
      box.appendChild(head);
      if (err.title) box.appendChild(el('div', 'err-video', err.title));
      if (err.suggestion) box.appendChild(el('div', 'err-suggestion', err.suggestion));
      const foot = el('div', 'err-foot');
      const acts = el('div', 'err-actions');
      if (err.altQuality && err.altQualityLabel) {
        const altBtn = el('button', 'pill-btn sm primary', err.altQualityLabel);
        altBtn.addEventListener('click', () => invoke('retry_download', { errorId: err.id, quality: err.altQuality }));
        acts.appendChild(altBtn);
      }
      if (err.suggestUpdate) {
        const updBtn = el('button', `pill-btn sm${err.altQuality ? '' : ' primary'}`, 'Update');
        updBtn.disabled = !!s.downloaderSetup?.installing;
        updBtn.addEventListener('click', () => invoke('install_downloader'));
        acts.appendChild(updBtn);
      }
      if (err.canRetry) {
        const retryBtn = el('button', 'pill-btn sm', 'Retry');
        retryBtn.addEventListener('click', () => invoke('retry_download', { errorId: err.id, quality: null }));
        acts.appendChild(retryBtn);
      }
      foot.appendChild(acts);
      if (err.code) foot.appendChild(el('span', 'err-code', `ID: ${err.code}`));
      box.appendChild(foot);
      body.appendChild(box);
    }

    const missingYtdlp = !s.downloaderAvailable;
    const missingFfmpeg = !s.hdAvailable;
    if (missingYtdlp || missingFfmpeg) {
      body.appendChild(el('div', 'section-label', 'DOWNLOAD TOOLS'));
      const card = el('div', 'card card-pad');
      let heading = 'Setup required';
      let desc = 'yt-dlp and ffmpeg are not installed. Download them once to save videos (including 1080p+ HD).';
      let btnLabel = 'Download yt-dlp & ffmpeg';
      if (missingYtdlp && !missingFfmpeg) {
        heading = 'yt-dlp not found';
        desc = 'Required to download YouTube videos. One-time setup (~24 MB).';
        btnLabel = 'Download yt-dlp';
      } else if (!missingYtdlp && missingFfmpeg) {
        heading = 'ffmpeg not found';
        desc = 'Optional component required to merge 1080p+ HD video and audio.';
        btnLabel = 'Download ffmpeg';
      }
      card.appendChild(el('div', 'row-title', heading));
      card.appendChild(el('div', 'row-sub wrap', desc));

      const statusList = el('div', 'layer-list');
      statusList.style.marginTop = '8px';
      const yRow = el('div', 'layer-item');
      yRow.appendChild(el('span', 'name', 'yt-dlp (video downloader)'));
      yRow.appendChild(el('span', `state${s.downloaderAvailable ? ' on' : ''}`, s.downloaderSetup?.installing ? 'INSTALLING' : (s.downloaderAvailable ? 'READY' : 'MISSING')));
      statusList.appendChild(yRow);
      const fRow = el('div', 'layer-item');
      fRow.appendChild(el('span', 'name', 'ffmpeg (1080p+ HD merge)'));
      fRow.appendChild(el('span', `state${s.hdAvailable ? ' on' : ''}`, s.hdSetup?.installing ? 'INSTALLING' : (s.hdAvailable ? 'READY' : 'MISSING')));
      statusList.appendChild(fRow);
      card.appendChild(statusList);

      if (s.downloaderSetup?.installing) {
        appendProgressBar(card, s.downloaderSetup.percent);
        card.appendChild(el('div', 'caption', s.downloaderSetup.status || 'Downloading yt-dlp…'));
      }
      if (s.hdSetup?.installing) {
        appendProgressBar(card, s.hdSetup.percent);
        card.appendChild(el('div', 'caption', s.hdSetup.status || 'Downloading ffmpeg…'));
      }
      if (s.downloaderSetup?.error) {
        const err = el('div', 'row-sub err wrap', s.downloaderSetup.error);
        err.style.marginTop = '6px';
        card.appendChild(err);
      }
      if (s.hdSetup?.error) {
        const err = el('div', 'row-sub err wrap', s.hdSetup.error);
        err.style.marginTop = '6px';
        card.appendChild(err);
      }

      const busy = !!(s.downloaderSetup?.installing || s.hdSetup?.installing);
      if (!busy) {
        const hasErr = !!(s.downloaderSetup?.error || s.hdSetup?.error);
        const btn = el('button', 'wide-btn primary', hasErr ? 'Retry download' : btnLabel);
        btn.style.marginTop = '10px';
        btn.addEventListener('click', () => {
          if (missingYtdlp) invoke('install_downloader');
          if (missingFfmpeg) invoke('install_hd');
        });
        card.appendChild(btn);
      }
      body.appendChild(card);
    }

    const sizes = s.videoSizes && s.videoSizes.videoId === s.videoId ? s.videoSizes : null;
    const saveHead = el('div', 'section-head');
    saveHead.appendChild(el('div', 'section-label', 'SAVE VIDEO AS'));
    if (s.videoTitle && !sizes) {
      const checkBtn = el('button', 'pill-btn sm', s.sizesLoading ? 'Checking…' : 'Check sizes');
      checkBtn.disabled = !!s.sizesLoading || !!s.downloaderSetup?.installing;
      checkBtn.title = 'Fetch available qualities and approximate file sizes';
      checkBtn.addEventListener('click', () => invoke('probe_video_sizes'));
      saveHead.appendChild(checkBtn);
    }
    body.appendChild(saveHead);

    if (s.videoTitle) {
      const banner = el('div', 'card dl-video-banner');
      if (s.videoThumbnail) {
        const img = document.createElement('img');
        img.className = 'dl-banner-img';
        img.src = s.videoThumbnail;
        img.alt = '';
        img.addEventListener('error', () => img.remove(), { once: true });
        banner.appendChild(img);
      }
      const bannerBody = el('div', 'dl-banner-body');
      bannerBody.appendChild(el('div', 'dl-banner-title', s.videoTitle));
      banner.appendChild(bannerBody);
      body.appendChild(banner);

      if (UI.activeConfirm && UI.activeConfirm.type === 'redownload' && UI.activeConfirm.videoId !== s.videoId) {
        UI.activeConfirm = null;
        UI.requestConfirmRender(s);
      }
      const visibleQualities = sizes
        ? QUALITIES.filter((q) => sizes[q.id] !== null && sizes[q.id] !== undefined)
        : QUALITIES;
      const list = el('div', 'quality-list');
      if (visibleQualities.length === 0) {
        list.appendChild(el('div', 'caption', 'No downloadable formats were reported for this video.'));
      }
      for (const q of visibleQualities) {
        const alreadyActive = activeJobs.some((j) => s.videoId && j.videoId === s.videoId && j.quality === q.label);
        const isSaved = (s.history || []).some((h) => h.exists && s.videoId && h.videoId === s.videoId && h.quality === q.label);
        const btn = el('button', 'quality-btn');
        btn.disabled = alreadyActive || !!s.downloaderSetup?.installing;
        const left = el('div', 'quality-left');
        left.appendChild(el('div', 'row-title', q.label));
        const sizeLabel = sizes ? sizes[q.id] : null;
        const parts = [q.detail];
        if (sizeLabel) parts.push(sizeLabel);
        else if (s.sizesLoading) parts.push('checking size…');
        if (isSaved && !alreadyActive) parts.push('Saved');
        left.appendChild(el('div', 'row-sub', parts.join(' · ')));
        btn.appendChild(left);
        const badgeLabel = alreadyActive ? 'Active' : (isSaved ? 'Saved' : 'Save');
        btn.appendChild(el('span', `pill-btn${isSaved && !alreadyActive ? ' saved' : ''}`, badgeLabel));
        btn.addEventListener('click', () => {
          if (isSaved) {
            UI.activeConfirm = { type: 'redownload', videoId: s.videoId, qualityId: q.id, label: q.label };
            UI.requestConfirmRender(UI.state || s);
          } else {
            UI.activeConfirm = null;
            UI.requestConfirmRender(UI.state || s);
            invoke('start_download', { quality: q.id });
          }
        });
        list.appendChild(btn);
      }
      body.appendChild(list);
    } else {
      const empty = el('div', 'card empty-row');
      empty.textContent = 'Open a YouTube video to download it.';
      body.appendChild(empty);
    }

    body.appendChild(el('div', 'section-label', 'SAVE TO'));
    const folderCard = el('div', 'card');
    const folderRow = el('button', 'row-btn');
    const ft = el('div', 'row-text');
    ft.appendChild(el('div', 'row-title', 'Download folder'));
    ft.appendChild(el('div', 'row-sub', s.downloadFolder || ''));
    folderRow.appendChild(ft);
    folderRow.appendChild(el('span', 'pill-btn', 'Change'));
    folderRow.addEventListener('click', () => invoke('choose_download_folder'));
    folderCard.appendChild(folderRow);
    body.appendChild(folderCard);

    body.appendChild(el('div', 'section-label', 'RECENT DOWNLOADS'));
    if (!s.history || s.history.length === 0) {
      body.appendChild(el('div', 'caption', 'No downloads yet.'));
      return;
    }
    for (const item of s.history) {
      const deleted = item.exists === false;
      const row = el('div', `history-item${deleted ? ' deleted' : ''}`);
      row.appendChild(makeThumbBox(item.thumbnail, 'history-thumb', '▶'));
      const txt = el('div', 'row-text');
      if (!deleted) {
        txt.style.cursor = 'pointer';
        txt.title = `Open ${item.path}`;
        txt.addEventListener('click', () => invoke('open_path', { path: item.path }));
      } else {
        txt.title = `File deleted or moved: ${item.path}`;
      }
      txt.appendChild(el('div', 'row-title', fileName(item.path)));
      const subParts = deleted ? ['Deleted', item.quality] : [item.quality, parentName(item.path)];
      txt.appendChild(el('div', `row-sub${deleted ? ' err' : ''}`, subParts.filter(Boolean).join(' · ')));
      row.appendChild(txt);

      const acts = el('div', 'history-actions');
      if (!deleted) {
        const openBtn = el('button', 'pill-btn sm', 'Open');
        openBtn.addEventListener('click', () => invoke('open_path', { path: item.path }));
        const dirBtn = el('button', 'pill-btn sm', 'Folder');
        dirBtn.addEventListener('click', () => invoke('reveal_path', { path: item.path }));
        const delBtn = el('button', 'history-delete', '');
        delBtn.title = 'Delete file from disk';
        delBtn.setAttribute('aria-label', 'Delete file from disk');
        delBtn.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h18M8 6V4h8v2m-9 0v14a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V6"/></svg>';
        delBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          UI.activeConfirm = { type: 'delete', path: item.path, name: fileName(item.path) };
          UI.requestConfirmRender(UI.state || s);
        });
        acts.appendChild(openBtn);
        acts.appendChild(dirBtn);
        acts.appendChild(delBtn);
      } else {
        acts.appendChild(el('span', 'deleted-pill', 'Deleted'));
      }
      const rmBtn = el('button', 'history-remove', '×');
      rmBtn.title = 'Remove from recent list';
      rmBtn.setAttribute('aria-label', 'Remove from recent list');
      rmBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        if (UI.activeConfirm && UI.activeConfirm.type === 'delete' && UI.activeConfirm.path === item.path) {
          UI.activeConfirm = null;
          UI.requestConfirmRender(UI.state || s);
        }
        invoke('remove_history_item', { path: item.path });
      });
      acts.appendChild(rmBtn);
      row.appendChild(acts);
      body.appendChild(row);
    }
  };
})();
