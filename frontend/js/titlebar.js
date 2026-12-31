(() => {
  'use strict';

  const UI = window.YipUI;
  const { $, VIEW, MODE_META, invoke, compactCount, formatNum, applyTheme, tauri } = UI;

  const renderTitleBar = (s) => {
    applyTheme(s.effectiveDark);
    document.documentElement.dataset.pip = s.pipActive ? 'true' : 'false';

    $('btn-back').disabled = !s.canGoBack;
    $('btn-forward').disabled = !s.canGoForward;

    const status = $('status-text');
    const shownStatus = s.pipActive ? (s.videoTitle || 'Mini player') : (s.status || '');
    status.textContent = shownStatus;
    $('status-area').title = s.pipActive ? (s.videoTitle || 'Drag to move mini player') : (s.status || '');

    const adsPill = $('btn-ads');
    adsPill.classList.toggle('off', s.blockingMode === 'off');
    adsPill.classList.toggle('active', s.panel === 'ads');
    $('ads-count').textContent = compactCount(s.blocked);
    adsPill.title = s.blockingMode === 'off'
      ? 'Ad blocking · Off'
      : `Ad blocking · ${MODE_META[s.blockingMode]?.label || s.blockingMode} · ${formatNum(s.blocked)} blocked`;

    $('btn-downloads').classList.toggle('active', s.panel === 'downloads');
    $('btn-settings').classList.toggle('active', s.panel === 'settings');

    const pipBtn = $('btn-pip');
    pipBtn.disabled = !s.pipActive && !s.canPip;
    pipBtn.classList.toggle('active', !!s.pipActive);
    pipBtn.classList.toggle('pip-ready', !s.pipActive && !!s.canPip && !!s.videoPlaying);

    const shortsPip = !!(s.pipActive && s.isShorts);
    $('icon-prev-vid').toggleAttribute('hidden', shortsPip);
    $('icon-prev-short').toggleAttribute('hidden', !shortsPip);
    $('icon-next-vid').toggleAttribute('hidden', shortsPip);
    $('icon-next-short').toggleAttribute('hidden', !shortsPip);
    const prevBtn = $('btn-prev-video');
    const nextBtn = $('btn-next-video');
    const prevLabel = shortsPip ? 'Previous Short' : 'Previous video';
    const nextLabel = shortsPip ? 'Next Short' : 'Next video';
    prevBtn.title = prevLabel;
    prevBtn.setAttribute('aria-label', prevLabel);
    nextBtn.title = nextLabel;
    nextBtn.setAttribute('aria-label', nextLabel);

    const activeJobs = Array.isArray(s.downloadsActive) ? s.downloadsActive : [];
    const runningJobs = activeJobs.filter((j) => !j.paused);
    const pausedCount = activeJobs.length - runningJobs.length;
    const progress = $('title-progress');
    const loadingLine = $('title-loading');
    const reloadIcon = $('icon-reload');

    reloadIcon.classList.toggle('spin', !!s.isLoading);

    if (runningJobs.length > 0) {
      const batchTotal = Math.max(s.batchTotal || 0, runningJobs.length);
      const batchDone = s.batchDone || 0;
      const hasPercent = batchDone > 0 || runningJobs.some((j) => j.percent !== null && j.percent !== undefined);
      const runningSum = runningJobs.reduce((acc, j) => acc + (j.percent ?? 0), 0);
      const overallPct = batchTotal > 1
        ? ((batchDone * 100) + runningSum) / batchTotal
        : runningSum / runningJobs.length;
      progress.hidden = false;
      progress.classList.toggle('indeterminate', !hasPercent);
      progress.style.width = hasPercent ? `${Math.max(2, Math.min(100, overallPct))}%` : '';
      loadingLine.hidden = true;
      $('btn-downloads').title = hasPercent
        ? (batchTotal > 1
          ? `Downloads · ${batchDone}/${batchTotal} · ${Math.round(overallPct)}% (Ctrl+D)`
          : `Downloads · ${Math.round(overallPct)}% (Ctrl+D)`)
        : (batchTotal > 1
          ? `Downloads · ${batchDone}/${batchTotal} · starting… (Ctrl+D)`
          : 'Downloads · starting… (Ctrl+D)');
    } else {
      progress.hidden = true;
      progress.classList.remove('indeterminate');
      loadingLine.hidden = !s.isLoading || s.pipActive;
      $('btn-downloads').title = pausedCount > 0
        ? `Downloads · ${pausedCount} paused (Ctrl+D)`
        : 'Downloads (Ctrl+D)';
    }

    const loadingScreen = $('loading-screen');
    if (loadingScreen) loadingScreen.hidden = true;

    $('icon-max').toggleAttribute('hidden', s.pipActive ? false : s.maximized);
    $('icon-restore').toggleAttribute('hidden', s.pipActive ? true : !s.maximized);
    $('btn-max').title = s.pipActive ? 'Maximize (exit mini player)' : (s.maximized ? 'Restore' : 'Maximize');
    pipBtn.title = s.pipActive
      ? 'Back to full window (Esc)'
      : (s.videoPlaying
        ? 'Mini player (Ctrl+Shift+P)'
        : (s.canPip ? 'Mini player (video paused)' : 'Mini player (play a video first)'));
  };

  const bindTitleBarEvents = () => {
    const triggerReloadSpin = () => {
      const icon = $('icon-reload');
      if (!icon) return;
      icon.classList.remove('spin-once');
      void icon.offsetWidth;
      icon.classList.add('spin-once');
    };
    const optimisticPanelToggle = (target) => {
      const s = UI.state;
      if (!s || s.pipActive) return;
      const willOpen = s.panel !== target;
      $('btn-ads').classList.toggle('active', willOpen && target === 'ads');
      $('btn-downloads').classList.toggle('active', willOpen && target === 'downloads');
      $('btn-settings').classList.toggle('active', willOpen && target === 'settings');
    };

    $('btn-back').addEventListener('click', () => invoke('nav_back'));
    $('btn-forward').addEventListener('click', () => invoke('nav_forward'));
    $('btn-prev-video').addEventListener('click', () => invoke('pip_prev_video'));
    $('btn-next-video').addEventListener('click', () => invoke('pip_next_video'));
    $('btn-reload').addEventListener('click', () => {
      triggerReloadSpin();
      invoke('nav_reload');
    });
    $('btn-home').addEventListener('click', () => invoke('nav_home'));
    $('btn-theme').addEventListener('click', () => {
      if (UI.state) applyTheme(!UI.state.effectiveDark);
      invoke('toggle_theme');
    });
    $('btn-ads').addEventListener('click', () => {
      optimisticPanelToggle('ads');
      invoke('toggle_panel', { panel: 'ads' });
    });
    $('btn-pip').addEventListener('click', () => {
      if (UI.state && (UI.state.pipActive || UI.state.canPip)) {
        $('btn-pip').classList.toggle('active', !UI.state.pipActive);
        invoke('toggle_pip');
      }
    });
    $('btn-downloads').addEventListener('click', () => {
      optimisticPanelToggle('downloads');
      invoke('toggle_panel', { panel: 'downloads' });
    });
    $('btn-settings').addEventListener('click', () => {
      optimisticPanelToggle('settings');
      invoke('toggle_panel', { panel: 'settings' });
    });
    $('btn-drawer-close').addEventListener('click', () => invoke('set_panel', { panel: null }));

    const win = tauri.window.getCurrentWindow();
    $('btn-min').addEventListener('click', () => invoke('window_minimize'));
    $('btn-max').addEventListener('click', () => {
      if (UI.state && UI.state.pipActive) invoke('pip_maximize');
      else invoke('window_toggle_maximize');
    });
    $('btn-close').addEventListener('click', () => win.close());

    const titlebar = $('titlebar');
    if (titlebar) {
      let lastMaxToggle = 0;
      let dragStart = null;
      const toggleMaxNow = () => {
        const now = Date.now();
        if (now - lastMaxToggle < 350) return;
        lastMaxToggle = now;
        dragStart = null;
        if (UI.state && UI.state.pipActive) invoke('pip_maximize');
        else invoke('window_toggle_maximize');
      };
      // PointerEvent.detail is always 0, so use mousedown and start drag after 3px.
      titlebar.addEventListener('mousedown', (e) => {
        if (e.button !== 0 || e.target.closest('button, .win-controls, .ads-pill')) return;
        if (typeof window.__yipIsResizeEdge === 'function' && window.__yipIsResizeEdge(e)) return;
        if (e.detail === 2) {
          e.preventDefault();
          e.stopPropagation();
          toggleMaxNow();
          return;
        }
        dragStart = { x: e.screenX, y: e.screenY };
      });
      window.addEventListener('mousemove', (e) => {
        if (!dragStart) return;
        if ((e.buttons & 1) === 0) {
          dragStart = null;
          return;
        }
        if (Math.hypot(e.screenX - dragStart.x, e.screenY - dragStart.y) >= 3) {
          dragStart = null;
          invoke('start_drag').catch(() => {});
        }
      });
      window.addEventListener('mouseup', () => {
        dragStart = null;
      });
      window.addEventListener('blur', () => {
        dragStart = null;
      });
      titlebar.addEventListener('pointerdown', (e) => {
        if (e.pointerType === 'mouse') return;
        if (e.target.closest('button, .win-controls, .ads-pill')) return;
        if (typeof window.__yipIsResizeEdge === 'function' && window.__yipIsResizeEdge(e)) return;
        invoke('start_drag').catch(() => {});
      });
      titlebar.addEventListener('dblclick', (e) => {
        if (e.target.closest('button, .win-controls, .ads-pill')) return;
        e.preventDefault();
        e.stopPropagation();
        toggleMaxNow();
      });
    }

    window.addEventListener('keydown', (e) => {
      if (UI.state && UI.state.pipActive && !e.ctrlKey && !e.altKey && !e.metaKey) {
        if (e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
          e.preventDefault();
          invoke('pip_key', { key: e.key });
          return;
        }
        if (e.key === ' ' || e.code === 'Space') {
          e.preventDefault();
          invoke('pip_key', { key: 'Space' });
          return;
        }
      }
      if (e.key === 'Escape' && UI.state && UI.state.panel) {
        e.preventDefault();
        invoke('set_panel', { panel: null });
      } else if (e.altKey && e.key === 'ArrowLeft') {
        e.preventDefault();
        invoke('nav_back');
      } else if (e.altKey && e.key === 'ArrowRight') {
        e.preventDefault();
        invoke('nav_forward');
      } else if ((e.ctrlKey && e.key.toLowerCase() === 'r') || e.key === 'F5') {
        e.preventDefault();
        invoke('nav_reload');
      } else if (e.ctrlKey && e.key.toLowerCase() === 'd') {
        e.preventDefault();
        invoke('toggle_panel', { panel: 'downloads' });
      } else if (e.ctrlKey && e.key === ',') {
        e.preventDefault();
        invoke('toggle_panel', { panel: 'settings' });
      } else if (e.key === 'F11') {
        e.preventDefault();
        invoke('toggle_fullscreen');
      } else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'p') {
        e.preventDefault();
        invoke('toggle_pip');
      }
    });

    if (VIEW === 'chrome') {
      const EDGE = 5;
      const TOP_EDGE = 3;
      const CORNER = 10;
      const detectEdge = (e) => {
        if (e.target && typeof e.target.closest === 'function' &&
            e.target.closest('button, .ads-pill, .win-controls')) {
          return null;
        }
        const w = window.innerWidth;
        const left = e.clientX <= EDGE;
        const right = e.clientX >= w - EDGE;
        const top = e.clientY <= TOP_EDGE;
        if (e.clientX <= CORNER && top) return 'NorthWest';
        if (e.clientX >= w - CORNER && top) return 'NorthEast';
        if (top) return 'North';
        if (left) return 'West';
        if (right) return 'East';
        return null;
      };
      const EDGE_CURSORS = {
        North: 'ns-resize',
        East: 'ew-resize',
        West: 'ew-resize',
        NorthWest: 'nwse-resize',
        NorthEast: 'nesw-resize',
      };
      window.__yipIsResizeEdge = (e) => !(UI.state && UI.state.maximized) && !!detectEdge(e);
      document.addEventListener('pointermove', (e) => {
        if (UI.state && UI.state.maximized) {
          document.body.style.cursor = '';
          return;
        }
        const dir = detectEdge(e);
        document.body.style.cursor = dir ? EDGE_CURSORS[dir] : '';
      });
      document.addEventListener('pointerdown', (e) => {
        if (e.button !== 0 || (UI.state && UI.state.maximized)) return;
        const dir = detectEdge(e);
        if (dir) {
          e.preventDefault();
          e.stopPropagation();
          invoke('start_resize', { direction: dir }).catch(() => {});
        }
      }, true);
    }
  };

  UI.renderTitleBar = renderTitleBar;
  bindTitleBarEvents();
})();
