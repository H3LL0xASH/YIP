  // --- Theme sync (reliable Light & Dark even on signed-in YouTube) ------
  const THEME_STORAGE_KEY = 'yip-theme';
  const THEME_STYLE_ID = 'yip-theme-override';

  const LIGHT_OVERRIDE_CSS = `
    :root, html, html[light], html[dark], body, ytd-app, ytd-page-manager, #content, #page-manager,
    ytd-browse, ytd-search, ytd-watch-flexy, ytd-watch-grid, ytd-watch-metadata,
    #above-the-fold, #bottom-row, #description, #comments, ytd-comments,
    ytd-mini-guide-renderer, ytd-guide-renderer, #guide-content,
    tp-yt-app-drawer, #contentContainer.tp-yt-app-drawer,
    ytd-masthead, #masthead-container, #container.ytd-masthead,
    #background.ytd-masthead, yt-chip-cloud-renderer,
    #chips-wrapper.ytd-feed-filter-chip-bar-renderer,
    ytd-popup-container, tp-yt-paper-dialog {
      color-scheme: light !important;
      scrollbar-color: #c1c1c1 #ffffff;
      --yt-spec-base-background: #ffffff !important;
      --yt-spec-raised-background: #ffffff !important;
      --yt-spec-menu-background: #ffffff !important;
      --yt-spec-inverted-background: #0f0f0f !important;
      --yt-spec-additive-background: rgba(0, 0, 0, 0.05) !important;
      --yt-spec-button-chip-background-hover: rgba(0, 0, 0, 0.1) !important;
      --yt-spec-mono-filled-hover: #272727 !important;
      --yt-spec-mono-tonal-hover: rgba(0, 0, 0, 0.1) !important;
      --yt-spec-outline: rgba(0, 0, 0, 0.1) !important;
      --yt-spec-10-percent-layer: rgba(0, 0, 0, 0.1) !important;
      --yt-spec-text-primary: #0f0f0f !important;
      --yt-spec-text-primary-inverse: #ffffff !important;
      --yt-spec-text-secondary: #606060 !important;
      --yt-spec-text-disabled: #909090 !important;
      --yt-spec-icon-active-other: #0f0f0f !important;
      --yt-spec-icon-inactive: #606060 !important;
      --yt-spec-icon-disabled: #909090 !important;
      --yt-spec-badge-chip-background: rgba(0, 0, 0, 0.05) !important;
      --yt-spec-brand-background-solid: #ffffff !important;
      --yt-spec-brand-background-primary: rgba(255, 255, 255, 0.98) !important;
      --yt-spec-brand-background-secondary: rgba(255, 255, 255, 0.95) !important;
      --yt-spec-general-background-a: #f9f9f9 !important;
      --yt-spec-general-background-b: #f2f2f2 !important;
      --yt-spec-general-background-c: #e5e5e5 !important;
      --yt-spec-touch-response: #0f0f0f !important;
      --yt-spec-call-to-action: #065fd4 !important;
      --yt-spec-themed-blue: #065fd4 !important;
      --yt-spec-wordmark-text: #212121 !important;
      --yt-spec-static-overlay-text-primary: #ffffff !important;
      --ytd-searchbox-background: #ffffff !important;
      --ytd-searchbox-text-color: #0f0f0f !important;
      --ytd-searchbox-legacy-button-color: #f8f8f8 !important;
      --ytd-searchbox-legacy-button-hover-color: #f0f0f0 !important;
      --ytd-searchbox-legacy-border-color: #cccccc !important;
      --ytd-searchbox-legacy-border-shadow-color: #eeeeee !important;
      --ytd-searchbox-legacy-button-icon-color: #333333 !important;
    }
    html, body, ytd-app, #page-manager, ytd-browse, ytd-search,
    ytd-watch-flexy, ytd-watch-grid,
    ytd-watch-flexy #columns, ytd-watch-flexy #primary,
    ytd-watch-flexy #primary-inner, ytd-watch-flexy #below,
    ytd-watch-metadata, #above-the-fold, #bottom-row,
    ytd-comments, #comments,
    ytd-masthead, #background.ytd-masthead,
    #chips-wrapper.ytd-feed-filter-chip-bar-renderer,
    ytd-mini-guide-renderer, #guide-content, #contentContainer.tp-yt-app-drawer {
      background-color: #ffffff !important;
      color: #0f0f0f !important;
    }
    /* Hide YouTube's dark Ambient Mode glow canvas so it never paints a black slab behind metadata. */
    #cinematics, #cinematics-container, #cinematic-container,
    ytd-watch-flexy #cinematics, ytd-watch-flexy #player-cinematics {
      display: none !important;
      opacity: 0 !important;
    }
    ytd-watch-metadata #description.ytd-watch-metadata,
    ytd-watch-metadata #description-inner,
    ytd-watch-metadata ytd-text-inline-expander#description-inline-expander {
      background-color: #f2f2f2 !important;
      color: #0f0f0f !important;
      transition: none !important;
    }
    ytd-watch-metadata #description:hover,
    ytd-watch-metadata #description-inner:hover {
      background-color: #e5e5e5 !important;
    }
    ytd-watch-metadata #description #expand,
    ytd-watch-metadata #description #expand-sizer,
    ytd-watch-metadata #description #collapse,
    ytd-watch-metadata #description tp-yt-paper-button {
      background-color: #f2f2f2 !important;
      color: #0f0f0f !important;
      transition: none !important;
    }
    ytd-watch-metadata #description:hover #expand,
    ytd-watch-metadata #description:hover #expand-sizer,
    ytd-watch-metadata #description:hover #collapse,
    ytd-watch-metadata #description:hover tp-yt-paper-button {
      background-color: #e5e5e5 !important;
    }
    ytd-watch-metadata h1, ytd-watch-metadata #title,
    ytd-watch-metadata #channel-name,
    ytd-watch-metadata #channel-name a,
    ytd-watch-metadata #channel-name yt-formatted-string,
    ytd-watch-metadata ytd-channel-name,
    ytd-watch-metadata ytd-channel-name #text,
    ytd-watch-metadata ytd-channel-name a,
    ytd-watch-metadata ytd-video-owner-renderer #upload-info,
    ytd-watch-metadata #description yt-attributed-string,
    ytd-watch-metadata #description yt-formatted-string,
    ytd-watch-metadata #description #snippet-text,
    ytd-watch-metadata #description #attributed-snippet-text,
    ytd-watch-metadata #description span.yt-core-attributed-string,
    ytd-watch-metadata #description #info,
    ytd-watch-metadata #description #info span,
    ytd-watch-metadata #info-container,
    ytd-watch-metadata ytd-watch-info-text {
      color: #0f0f0f !important;
      transition: none !important;
    }
    ytd-watch-metadata #owner-sub-count,
    ytd-watch-metadata #info-container #info,
    ytd-watch-metadata #description yt-formatted-string.ytd-watch-info-text {
      color: #606060 !important;
    }
    ytd-watch-metadata #description a,
    ytd-watch-metadata #description a span {
      color: #065fd4 !important;
    }
    ytd-watch-metadata #subscribe-button-shape button,
    ytd-watch-metadata ytd-subscribe-button-renderer button {
      background-color: #0f0f0f !important;
      color: #ffffff !important;
    }
    ytd-watch-metadata button.yt-spec-button-shape-next--tonal,
    ytd-watch-metadata yt-button-view-model button.yt-spec-button-shape-next--tonal,
    ytd-watch-metadata segmented-like-dislike-button-view-model button,
    ytd-watch-metadata ytd-menu-renderer button.yt-spec-button-shape-next--tonal {
      background-color: rgba(0, 0, 0, 0.05) !important;
      color: #0f0f0f !important;
    }
    .ytSearchboxComponentInputBox {
      background-color: #ffffff !important;
      border-color: #cccccc !important;
      color: #0f0f0f !important;
    }
    .ytSearchboxComponentInput {
      color: #0f0f0f !important;
    }
    .ytSearchboxComponentSearchButton {
      background-color: #f8f8f8 !important;
      border-color: #cccccc !important;
      color: #333333 !important;
    }
    yt-chip-cloud-chip-renderer:not([selected]) {
      background-color: rgba(0, 0, 0, 0.05) !important;
      color: #0f0f0f !important;
    }
    yt-chip-cloud-chip-renderer[selected] {
      background-color: #0f0f0f !important;
      color: #ffffff !important;
    }
    #home-page-skeleton,
    #watch-page-skeleton,
    ytd-ghost-grid-renderer {
      background-color: #ffffff !important;
    }
    .skeleton-bg-color,
    .skeleton-bg-color-gray,
    #home-page-skeleton .skeleton-bg-color,
    #watch-page-skeleton .skeleton-bg-color {
      background-color: #e5e5e5 !important;
    }
  `;

  const DARK_OVERRIDE_CSS = `
    :root, html, html[light], html[dark], body, ytd-app, ytd-page-manager, #content, #page-manager,
    ytd-browse, ytd-search, ytd-watch-flexy, ytd-watch-grid, ytd-watch-metadata,
    #above-the-fold, #bottom-row, #description, #comments, ytd-comments,
    ytd-mini-guide-renderer, ytd-guide-renderer, #guide-content,
    tp-yt-app-drawer, #contentContainer.tp-yt-app-drawer,
    ytd-masthead, #masthead-container, #container.ytd-masthead,
    #background.ytd-masthead, yt-chip-cloud-renderer,
    #chips-wrapper.ytd-feed-filter-chip-bar-renderer,
    ytd-popup-container, tp-yt-paper-dialog {
      color-scheme: dark !important;
      scrollbar-color: #606060 #0f0f0f;
      --yt-spec-base-background: #0f0f0f !important;
      --yt-spec-raised-background: #212121 !important;
      --yt-spec-menu-background: #282828 !important;
      --yt-spec-inverted-background: #f1f1f1 !important;
      --yt-spec-additive-background: rgba(255, 255, 255, 0.1) !important;
      --yt-spec-text-primary: #f1f1f1 !important;
      --yt-spec-text-primary-inverse: #0f0f0f !important;
      --yt-spec-text-secondary: #aaaaaa !important;
      --yt-spec-text-disabled: #717171 !important;
      --yt-spec-icon-active-other: #ffffff !important;
      --yt-spec-icon-inactive: #aaaaaa !important;
      --yt-spec-badge-chip-background: rgba(255, 255, 255, 0.1) !important;
      --yt-spec-brand-background-solid: #212121 !important;
      --yt-spec-general-background-a: #0f0f0f !important;
      --yt-spec-general-background-b: #181818 !important;
      --yt-spec-general-background-c: #212121 !important;
      --yt-spec-wordmark-text: #ffffff !important;
      --ytd-searchbox-background: #121212 !important;
      --ytd-searchbox-text-color: #f1f1f1 !important;
      --ytd-searchbox-legacy-button-color: #222222 !important;
      --ytd-searchbox-legacy-button-hover-color: #303030 !important;
      --ytd-searchbox-legacy-border-color: #303030 !important;
      --ytd-searchbox-legacy-border-shadow-color: #0f0f0f !important;
      --ytd-searchbox-legacy-button-icon-color: #f1f1f1 !important;
    }
    html, body, ytd-app, #page-manager, ytd-browse, ytd-search,
    ytd-watch-flexy, ytd-watch-grid,
    ytd-watch-flexy #columns, ytd-watch-flexy #primary,
    ytd-watch-flexy #primary-inner, ytd-watch-flexy #below,
    ytd-watch-metadata, #above-the-fold, #bottom-row,
    ytd-comments, #comments,
    ytd-masthead, #background.ytd-masthead,
    #chips-wrapper.ytd-feed-filter-chip-bar-renderer,
    ytd-mini-guide-renderer, #guide-content, #contentContainer.tp-yt-app-drawer {
      background-color: #0f0f0f !important;
      color: #f1f1f1 !important;
    }
    ytd-watch-metadata #description.ytd-watch-metadata,
    ytd-watch-metadata #description-inner,
    ytd-watch-metadata ytd-text-inline-expander#description-inline-expander {
      background-color: #272727 !important;
      color: #f1f1f1 !important;
      transition: none !important;
    }
    ytd-watch-metadata #description:hover,
    ytd-watch-metadata #description-inner:hover {
      background-color: #3a3a3a !important;
    }
    ytd-watch-metadata #description #expand,
    ytd-watch-metadata #description #expand-sizer,
    ytd-watch-metadata #description #collapse,
    ytd-watch-metadata #description tp-yt-paper-button {
      background-color: #272727 !important;
      color: #f1f1f1 !important;
      transition: none !important;
    }
    ytd-watch-metadata #description:hover #expand,
    ytd-watch-metadata #description:hover #expand-sizer,
    ytd-watch-metadata #description:hover #collapse,
    ytd-watch-metadata #description:hover tp-yt-paper-button {
      background-color: #3a3a3a !important;
    }
    ytd-watch-metadata h1, ytd-watch-metadata #title,
    ytd-watch-metadata #channel-name,
    ytd-watch-metadata #channel-name a,
    ytd-watch-metadata #channel-name yt-formatted-string,
    ytd-watch-metadata ytd-channel-name,
    ytd-watch-metadata ytd-channel-name #text,
    ytd-watch-metadata ytd-channel-name a,
    ytd-watch-metadata ytd-video-owner-renderer #upload-info,
    ytd-watch-metadata #description yt-attributed-string,
    ytd-watch-metadata #description yt-formatted-string,
    ytd-watch-metadata #description #snippet-text,
    ytd-watch-metadata #description #attributed-snippet-text,
    ytd-watch-metadata #description span.yt-core-attributed-string,
    ytd-watch-metadata #description #info,
    ytd-watch-metadata #description #info span,
    ytd-watch-metadata #info-container,
    ytd-watch-metadata ytd-watch-info-text {
      color: #f1f1f1 !important;
      transition: none !important;
    }
    ytd-watch-metadata #owner-sub-count,
    ytd-watch-metadata #info-container #info,
    ytd-watch-metadata #description yt-formatted-string.ytd-watch-info-text {
      color: #aaaaaa !important;
    }
    ytd-watch-metadata #description a,
    ytd-watch-metadata #description a span {
      color: #3ea6ff !important;
    }
    .ytSearchboxComponentInputBox {
      background-color: #121212 !important;
      border-color: #303030 !important;
      color: #f1f1f1 !important;
    }
    .ytSearchboxComponentInput {
      color: #f1f1f1 !important;
    }
    .ytSearchboxComponentSearchButton {
      background-color: #222222 !important;
      border-color: #303030 !important;
      color: #f1f1f1 !important;
    }
    yt-chip-cloud-chip-renderer:not([selected]) {
      background-color: rgba(255, 255, 255, 0.1) !important;
      color: #f1f1f1 !important;
    }
    yt-chip-cloud-chip-renderer[selected] {
      background-color: #f1f1f1 !important;
      color: #0f0f0f !important;
    }
    #home-page-skeleton,
    #watch-page-skeleton,
    ytd-ghost-grid-renderer {
      background-color: #0f0f0f !important;
    }
    .skeleton-bg-color,
    .skeleton-bg-color-gray,
    #home-page-skeleton .skeleton-bg-color,
    #watch-page-skeleton .skeleton-bg-color {
      background-color: #272727 !important;
    }
  `;

  const readSavedTheme = () => {
    try {
      const v = localStorage.getItem(THEME_STORAGE_KEY) || sessionStorage.getItem(THEME_STORAGE_KEY);
      if (v === 'dark') return true;
      if (v === 'light') return false;
    } catch (e) {}
    return null;
  };

  const writePrefTheme = (dark) => {
    try {
      const host = (location.hostname || '').toLowerCase();
      if (!(host === 'youtube.com' || host.endsWith('.youtube.com'))) return;
      const match = document.cookie.match(/(?:^|;\s*)PREF=([^;]*)/);
      let pref = '';
      if (match) {
        try { pref = decodeURIComponent(match[1]); } catch (e) { pref = match[1]; }
      }
      const parts = pref.split('&').filter((part) => part && !part.startsWith('f6='));
      let bits = 0n;
      const old = pref.split('&').find((part) => part.startsWith('f6='));
      if (old) {
        const hex = old.slice(3).replace(/[^0-9a-f]/gi, '');
        if (hex) {
          try { bits = BigInt('0x' + hex); } catch (e) { bits = 0n; }
        }
      }
      bits &= ~(0x400n | 0x80000n);
      bits |= dark ? 0x400n : 0x80000n;
      parts.push('f6=' + bits.toString(16));
      document.cookie = 'PREF=' + parts.join('&') +
        '; path=/; domain=.youtube.com; max-age=31536000; SameSite=Lax; Secure';
    } catch (e) {}
  };

  const syncThemeOverride = (dark) => {
    let style = document.getElementById(THEME_STYLE_ID);
    if (!style) {
      style = document.createElement('style');
      style.id = THEME_STYLE_ID;
      (document.head || document.documentElement || document).appendChild(style);
    }
    style.textContent = dark ? DARK_OVERRIDE_CSS : LIGHT_OVERRIDE_CSS;
  };

  const applyThemeAttrs = (dark) => {
    const root = document.documentElement;
    if (!root) return;
    root.style.setProperty('color-scheme', dark ? 'dark' : 'light', 'important');
    if (dark) {
      root.removeAttribute('light');
      root.setAttribute('dark', '');
      for (const el of document.querySelectorAll('[light]')) {
        el.removeAttribute('light');
      }
    } else {
      root.removeAttribute('dark');
      root.setAttribute('light', '');
    }
    syncThemeOverride(dark);
    const app = document.querySelector('ytd-app, ytm-app');
    if (app) {
      app.toggleAttribute('dark', dark);
      if (typeof app.setMastheadTheme === 'function') {
        try { app.setMastheadTheme(); } catch (e) {}
      }
      app.toggleAttribute('dark', dark);
    }
    const masthead = document.querySelector('ytd-masthead');
    if (masthead) masthead.toggleAttribute('dark', dark);
    if (!dark) {
      root.removeAttribute('darker-dark-theme');
      if (app) app.removeAttribute('darker-dark-theme');
      for (const el of document.querySelectorAll('[dark], [darker-dark-theme]')) {
        el.removeAttribute('dark');
        el.removeAttribute('darker-dark-theme');
      }
    }
    for (const meta of document.querySelectorAll('meta[name="theme-color"]')) {
      meta.setAttribute('content', dark ? '#0f0f0f' : '#ffffff');
    }
  };

  let themeRetryTimer = null;
  let themeRetryTimer2 = null;

  window.__yipSetTheme = (dark) => {
    const want = !!dark;
    window.__yipDesiredDark = want;
    try {
      localStorage.setItem(THEME_STORAGE_KEY, want ? 'dark' : 'light');
      sessionStorage.setItem(THEME_STORAGE_KEY, want ? 'dark' : 'light');
    } catch (e) {}
    if (!isYouTubeHost()) return;
    writePrefTheme(want);
    applyThemeAttrs(want);
    if (themeRetryTimer) clearTimeout(themeRetryTimer);
    if (themeRetryTimer2) clearTimeout(themeRetryTimer2);
    themeRetryTimer = setTimeout(() => applyThemeAttrs(!!window.__yipDesiredDark), 120);
    themeRetryTimer2 = setTimeout(() => applyThemeAttrs(!!window.__yipDesiredDark), 450);
  };

  // Apply persisted theme immediately at document start so reloads never flash the wrong theme.
  if (isYouTubeHost()) {
    const bootDark = readSavedTheme();
    if (bootDark !== null) {
      window.__yipDesiredDark = bootDark;
      try { applyThemeAttrs(bootDark); } catch (e) {}
    }
  }

  // --- Title & SPA URL reporting -----------------------------------------
  let lastHref = '';
  let lastTitle = '';

  const reportNavAndTitle = () => {
    if (!isYouTubeHost()) return;
    const href = location.href;
    const title = (document.title || '').replace(/\s+/g, ' ').trim().slice(0, 200);
    if (href !== lastHref || title !== lastTitle) {
      lastHref = href;
      lastTitle = title;
      post({ yip: 'nav', url: href, title });
    }
  };

