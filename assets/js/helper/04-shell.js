  // --- Edge resize strips (all edges + corners work in normal & PiP) -----
  let maximized = false;
  let panelOpen = false;

  const syncEdgeLayer = () => {
    const layer = document.getElementById('yip-edge-layer');
    if (!layer) return;
    const hidden = maximized || !!document.fullscreenElement;
    layer.style.display = hidden ? 'none' : 'block';
    if (hidden) return;
    for (const strip of layer.children) {
      const edge = strip.getAttribute('data-yip-edge');
      strip.style.display = 'block';
      if (edge === 'se') {
        strip.style.opacity = pipActive ? '0.65' : '0';
      }
    }
  };

  const ensureEdgeLayer = () => {
    if (!document.body) return;
    if (!document.getElementById('yip-edge-layer')) {
      const layer = document.createElement('div');
      layer.id = 'yip-edge-layer';
      layer.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:2147483647;';
      // Top corners & top edge are owned by the always-visible chrome title bar.
      const strips = [
        ['w', 'left:0;top:0;bottom:14px;width:6px;cursor:ew-resize;'],
        ['e', 'right:0;top:0;bottom:14px;width:6px;cursor:ew-resize;'],
        ['s', 'left:14px;right:14px;bottom:0;height:6px;cursor:ns-resize;'],
        ['sw', 'left:0;bottom:0;width:16px;height:16px;cursor:nesw-resize;'],
        ['se', 'right:0;bottom:0;width:16px;height:16px;cursor:nwse-resize;transition:opacity 0.12s ease;background:linear-gradient(135deg,transparent 55%,rgba(255,255,255,0.45) 55%,rgba(255,255,255,0.45) 64%,transparent 64%,transparent 78%,rgba(255,255,255,0.45) 78%,rgba(255,255,255,0.45) 86%,transparent 86%);opacity:0;'],
      ];
      for (const [edge, css] of strips) {
        const strip = document.createElement('div');
        strip.setAttribute('data-yip-edge', edge);
        strip.style.cssText = 'position:fixed;pointer-events:auto;background:transparent;' + css;
        strip.addEventListener('pointerdown', (event) => {
          if (event.button !== 0 || maximized) return;
          event.preventDefault();
          event.stopPropagation();
          post({ yip: 'resize', edge });
        }, true);
        layer.appendChild(strip);
      }
      document.body.appendChild(layer);
    }
    syncEdgeLayer();
  };

  window.__yipSetMaximized = (value) => {
    maximized = !!value;
    syncEdgeLayer();
  };

  window.__yipSetPanelOpen = (value) => {
    panelOpen = !!value;
    syncEdgeLayer();
  };

  // Clicking anywhere on YouTube closes the floating panel like a browser popup.
  window.addEventListener('pointerdown', (event) => {
    if (!panelOpen) return;
    const target = event.target;
    if (target && typeof target.closest === 'function' && target.closest('#yip-edge-layer')) {
      return;
    }
    post({ yip: 'closePanel' });
  }, true);

  // --- Shortcuts forwarded to Rust ---------------------------------------
  window.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && !event.defaultPrevented && !document.fullscreenElement) {
      if (pipActive) {
        event.preventDefault();
        event.stopPropagation();
        post({ yip: 'pipExit' });
      } else if (panelOpen) {
        event.preventDefault();
        event.stopPropagation();
        post({ yip: 'closePanel' });
      }
    } else if (event.ctrlKey && event.key.toLowerCase() === 'd') {
      event.preventDefault();
      post({ yip: 'shortcut', name: 'downloads' });
    } else if (event.ctrlKey && event.key === ',') {
      event.preventDefault();
      post({ yip: 'shortcut', name: 'settings' });
    } else if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === 'p') {
      event.preventDefault();
      post({ yip: 'shortcut', name: 'pip' });
    } else if (event.key === 'F11') {
      event.preventDefault();
      post({ yip: 'toggleFullscreen' });
    } else if (event.key === 'F5' || (event.ctrlKey && event.key.toLowerCase() === 'r')) {
      event.preventDefault();
      post({ yip: 'shortcut', name: 'reload' });
    }
  }, true);

  // --- Startup spinner (dismisses instantly when YouTube's shell/skeleton mounts) ---
  const SPLASH_ID = 'yip-page-splash';
  let splashObserver = null;

  const hasYouTubeShellOrSkeleton = () => {
    const el = document.querySelector(
      '#home-page-skeleton, #watch-page-skeleton, .skeleton-bg-color, ytd-ghost-grid-renderer, ' +
      'ytd-masthead, ytm-header-bar, ytd-rich-grid-renderer, ytd-watch-flexy, #movie_player'
    );
    if (el) return true;
    const app = document.querySelector('ytd-app, ytm-app');
    return !!(app && app.children.length > 0);
  };

  const hidePageSplash = () => {
    if (splashObserver) {
      splashObserver.disconnect();
      splashObserver = null;
    }
    const node = document.getElementById(SPLASH_ID);
    if (node) node.remove();
  };

  const isBlankPage = () => {
    const h = (location.href || '').toLowerCase();
    return h === '' || h === 'about:blank';
  };

  // Trusted-Types-safe compact Y logo + rotating ring (no text).
  const showPageSplashIfEmpty = () => {
    try {
      if (!document.documentElement) return;
      if (!isYouTubeHost() && !isBlankPage()) return;
      if (document.getElementById(SPLASH_ID)) return;
      if (isYouTubeHost() && hasYouTubeShellOrSkeleton()) return;
      const savedTheme = window.__yipDesiredDark !== undefined && window.__yipDesiredDark !== null
        ? !!window.__yipDesiredDark
        : readSavedTheme();
      const dark = savedTheme !== null
        ? savedTheme
        : (document.documentElement.hasAttribute('dark') ||
          window.matchMedia?.('(prefers-color-scheme: dark)').matches);
      const bg = dark ? '#0f0f0f' : '#ffffff';
      const ring = dark ? '#303030' : '#e5e5e5';

      if (!document.getElementById('yip-splash-kf')) {
        const kf = document.createElement('style');
        kf.id = 'yip-splash-kf';
        kf.textContent = '@keyframes yipSpin{from{transform:rotate(0)}to{transform:rotate(360deg)}}';
        (document.head || document.documentElement).appendChild(kf);
      }

      const ns = 'http://www.w3.org/2000/svg';
      const svgEl = (tag, attrs) => {
        const el = document.createElementNS(ns, tag);
        for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
        return el;
      };

      const node = document.createElement('div');
      node.id = SPLASH_ID;
      node.style.cssText =
        `position:fixed;inset:0;z-index:2147483600;display:flex;align-items:center;` +
        `justify-content:center;background:${bg};pointer-events:none;`;

      const orbit = document.createElement('div');
      orbit.style.cssText = 'position:relative;width:48px;height:48px;display:flex;align-items:center;justify-content:center;';

      const ringSvg = svgEl('svg', { viewBox: '0 0 48 48', width: 48, height: 48, 'aria-hidden': 'true' });
      ringSvg.style.cssText = 'position:absolute;inset:0;animation:yipSpin 0.9s linear infinite;';
      ringSvg.appendChild(svgEl('circle', { cx: 24, cy: 24, r: 21, fill: 'none', stroke: ring, 'stroke-width': 2.5 }));
      ringSvg.appendChild(svgEl('circle', {
        cx: 24, cy: 24, r: 21, fill: 'none', stroke: '#ff0000', 'stroke-width': 2.5,
        'stroke-linecap': 'round', 'stroke-dasharray': '38 100',
      }));

      const logo = svgEl('svg', { viewBox: '172 172 680 680', width: 28, height: 28, 'aria-hidden': 'true' });
      logo.style.cssText = 'display:block;opacity:0.96;';
      logo.appendChild(svgEl('circle', { cx: 512, cy: 512, r: 340, fill: '#ff0000' }));
      const g = svgEl('g', { transform: 'translate(512 512) scale(1.32) translate(-512 -512)', fill: '#ffffff' });
      g.appendChild(svgEl('path', { d: 'M383 379H458L512 491L569 379H641L589 474L411 558L460 521Z' }));
      g.appendChild(svgEl('path', { d: 'M626 474L564 520L544 555V645H480V555L475 546Z' }));
      logo.appendChild(g);

      orbit.appendChild(ringSvg);
      orbit.appendChild(logo);
      node.appendChild(orbit);
      (document.body || document.documentElement).appendChild(node);

      if (!splashObserver && isYouTubeHost()) {
        splashObserver = new MutationObserver(() => {
          if (hasYouTubeShellOrSkeleton()) hidePageSplash();
        });
        splashObserver.observe(document.documentElement, { childList: true, subtree: true });
      }
    } catch (e) {}
  };

  // --- Playback & aspect reporting (highlights PiP + sizes PiP to video) ---
  let lastPlaying = null;
  let lastAspect = null;
  let lastAspectHref = '';
  const isVideoPath = () => {
    const p = location.pathname;
    return p.startsWith('/watch') || p.startsWith('/shorts/') || p.startsWith('/live/');
  };
  const reportAspect = () => {
    try {
      if (!isYouTubeHost() || !isVideoPath()) return;
      if (lastAspectHref !== location.href) {
        lastAspectHref = location.href;
        lastAspect = null;
      }
      const video = getActiveVideo();
      let ratio = null;
      if (video && video.videoWidth >= 100 && video.videoHeight >= 100) {
        ratio = Math.max(0.45, Math.min(2.4, video.videoWidth / video.videoHeight));
      } else if (location.pathname.startsWith('/shorts/') && (!video || video.videoWidth === 0)) {
        ratio = 9 / 16;
      }
      if (ratio !== null && (lastAspect === null || Math.abs(ratio - lastAspect) > 0.03)) {
        lastAspect = ratio;
        post({ yip: 'pipAspect', ratio });
      }
    } catch (e) {}
  };

  const reportPlayback = () => {
    try {
      if (!isYouTubeHost()) return;
      const video = getActiveVideo();
      const playing = !!(video && !video.paused && !video.ended);
      if (playing !== lastPlaying) {
        lastPlaying = playing;
        post({ yip: 'playback', playing });
      }
      if (pipActive) syncPipDom();
      reportAspect();
    } catch (e) {}
  };

  for (const evt of ['play', 'playing', 'pause', 'ended', 'emptied', 'loadedmetadata', 'loadeddata', 'resize']) {
    document.addEventListener(evt, reportPlayback, true);
  }

  // --- Lifecycle (event-driven, zero 500ms global poll) ------------------
  const onPageChange = () => {
    syncStyles();
    pruneInitial();
    ensurePlayerObserver();
    const adShowing = runAdSkip();
    scheduleAdCheck(adShowing);
    const savedTheme = window.__yipDesiredDark !== undefined && window.__yipDesiredDark !== null
      ? !!window.__yipDesiredDark
      : readSavedTheme();
    if (savedTheme !== null) {
      applyThemeAttrs(savedTheme);
    }
    installPipUi();
    ensureEdgeLayer();
    rememberShortsSlot();
    reportNavAndTitle();
    reportPlayback();
    reportAspect();
    if (hasYouTubeShellOrSkeleton()) {
      hidePageSplash();
    }
  };

  document.addEventListener('yt-navigate-finish', onPageChange);
  document.addEventListener('yt-page-data-updated', onPageChange);
  window.addEventListener('popstate', onPageChange);
  document.addEventListener('fullscreenchange', syncEdgeLayer);

  const boot = () => {
    showPageSplashIfEmpty();
    onPageChange();
    post({ yip: 'ready' });
    setTimeout(() => {
      if (isYouTubeHost()) hidePageSplash();
    }, 6000);
  };

  showPageSplashIfEmpty();
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot, { once: true });
  } else {
    boot();
  }
  window.addEventListener('load', () => {
    if (isYouTubeHost()) hidePageSplash();
    onPageChange();
  }, { once: true });

  // Light safety check for player attachment on slow SPA loads (2.5s vs old 500ms).
  setInterval(() => {
    ensurePlayerObserver();
    if (isYouTubeHost() && window.__yipDesiredDark !== undefined && window.__yipDesiredDark !== null) {
      const wantDark = !!window.__yipDesiredDark;
      const root = document.documentElement;
      if (root && root.hasAttribute('dark') !== wantDark) {
        applyThemeAttrs(wantDark);
      }
    }
    reportNavAndTitle();
    reportPlayback();
    reportAspect();
    if (isAggressive()) dismissEnforcementPopups();
  }, 2500);
})();
