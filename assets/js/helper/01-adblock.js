// YouTube in-page helper (concatenated with sibling slices at compile time).
// Messages use the native host channel and never touch privileged Tauri IPC.
(() => {
  if (window.__yipInstalled) return;
  window.__yipInstalled = true;

  try {
    if (window.top !== window.self) return;
  } catch (e) {
    return;
  }

  const post = (message) => {
    try {
      if (window.chrome && window.chrome.webview && typeof window.chrome.webview.postMessage === 'function') {
        window.chrome.webview.postMessage(message);
      } else if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.yip) {
        window.webkit.messageHandlers.yip.postMessage(JSON.stringify(message));
      }
    } catch (e) {}
  };

  const isYouTubeHost = () => {
    const host = (location.hostname || '').toLowerCase();
    return host === 'youtube.com' || host.endsWith('.youtube.com') ||
      host === 'youtube-nocookie.com' || host.endsWith('.youtube-nocookie.com');
  };

  // --- Ad-blocking mode --------------------------------------------------
  // Modes: 'off' | 'standard' | 'aggressive'
  const MODE_KEY = 'yip-ad-mode';
  const readMode = () => {
    try {
      const m = sessionStorage.getItem(MODE_KEY);
      if (m === 'off' || m === 'standard' || m === 'aggressive') return m;
    } catch (e) {}
    return 'standard';
  };

  let adMode = readMode();
  const isEnabled = () => adMode !== 'off';
  const isAggressive = () => adMode === 'aggressive';

  // --- JSON scriptlet: prune ad placements -------------------------------
  const STANDARD_AD_KEYS = [
    'adPlacements',
    'adSlots',
    'playerAds',
    'adBreakHeartbeatParams',
    'adThumbs',
  ];

  const HARDENED_AD_KEYS = [
    ...STANDARD_AD_KEYS,
    'adBreakParams',
    'adInfo',
    'adSlotRenderer',
    'promotedSparklesWebRenderer',
    'inFeedAdLayoutRenderer',
    'playerLegacyDesktopYpcOfferRenderer',
    'bannerPromoRenderer',
    'statementBannerRenderer',
    'yt_ad',
  ];

  const AD_RENDERER_TYPES = new Set([
    'adSlotRenderer',
    'promotedSparklesWebRenderer',
    'inFeedAdLayoutRenderer',
    'displayAdRenderer',
    'bannerPromoRenderer',
    'statementBannerRenderer',
    'actionCompanionAdRenderer',
  ]);

  const seen = new WeakSet();

  const prune = (value, depth) => {
    const maxDepth = isAggressive() ? 12 : 8;
    if (!value || typeof value !== 'object' || depth > maxDepth || seen.has(value)) {
      return value;
    }
    seen.add(value);

    const keys = isAggressive() ? HARDENED_AD_KEYS : STANDARD_AD_KEYS;

    if (Array.isArray(value)) {
      if (isAggressive()) {
        for (let i = value.length - 1; i >= 0; i--) {
          const item = value[i];
          if (item && typeof item === 'object') {
            let isAd = false;
            for (const renderer of AD_RENDERER_TYPES) {
              if (Object.prototype.hasOwnProperty.call(item, renderer)) {
                isAd = true;
                break;
              }
            }
            if (!isAd && item.richItemRenderer && item.richItemRenderer.content) {
              for (const renderer of AD_RENDERER_TYPES) {
                if (Object.prototype.hasOwnProperty.call(item.richItemRenderer.content, renderer)) {
                  isAd = true;
                  break;
                }
              }
            }
            if (isAd) {
              value.splice(i, 1);
              continue;
            }
          }
          prune(item, depth + 1);
        }
      } else {
        for (const item of value) prune(item, depth + 1);
      }
      return value;
    }

    for (const key of keys) {
      try {
        if (Object.prototype.hasOwnProperty.call(value, key)) {
          delete value[key];
        }
      } catch (e) {}
    }

    if (isAggressive() && value.auxiliaryUi && value.auxiliaryUi.messageRenderers) {
      try { delete value.auxiliaryUi.messageRenderers.bkaEnforcementMessageViewModel; } catch (e) {}
    }

    for (const key of Object.keys(value)) {
      const child = value[key];
      if (child && typeof child === 'object') prune(child, depth + 1);
    }
    return value;
  };

  const AD_JSON_RE =
    /adPlace|adSlot|playerAds|adBreak|adThumbs|adInfo|promotedSparkles|inFeedAd|YpcOffer|bannerPromo|statementBanner|yt_ad|displayAd|CompanionAd|Enforcement/;

  try {
    const originalParse = JSON.parse;
    JSON.parse = function (text, reviver) {
      const value = originalParse.call(this, text, reviver);
      if (!isEnabled()) return value;
      if (typeof text === 'string' && !AD_JSON_RE.test(text)) {
        return value;
      }
      return prune(value, 0);
    };
  } catch (e) {}

  const isYtJsonShape = (value) => {
    if (!value || typeof value !== 'object') return false;
    return (
      'adPlacements' in value ||
      'playerAds' in value ||
      'adSlots' in value ||
      'adBreakParams' in value ||
      'playerResponse' in value ||
      'responseContext' in value ||
      'onResponseReceivedActions' in value ||
      'contents' in value
    );
  };

  try {
    const originalJson = Response.prototype.json;
    Response.prototype.json = function () {
      return originalJson.call(this).then((value) =>
        isEnabled() && isYtJsonShape(value) ? prune(value, 0) : value
      );
    };
  } catch (e) {}

  try {
    const originalSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function () {
      try {
        this.addEventListener('load', () => {
          if (!isEnabled()) return;
          try {
            if (isYtJsonShape(this.response)) {
              prune(this.response, 0);
            }
          } catch (e) {}
        });
      } catch (e) {}
      return originalSend.apply(this, arguments);
    };
  } catch (e) {}

  const installInitialHook = (name) => {
    try {
      if (Object.prototype.hasOwnProperty.call(window, name)) return;
      let stored;
      Object.defineProperty(window, name, {
        configurable: true,
        enumerable: true,
        get() { return stored; },
        set(value) {
          stored = isEnabled() ? prune(value, 0) : value;
        },
      });
    } catch (e) {}
  };
  installInitialHook('ytInitialPlayerResponse');
  installInitialHook('ytInitialData');

  const pruneInitial = () => {
    if (!isEnabled()) return;
    try { prune(window.ytInitialPlayerResponse, 0); } catch (e) {}
    try { prune(window.ytInitialData, 0); } catch (e) {}
  };

  // --- Cosmetic CSS layer ------------------------------------------------
  const STATIC_STYLE_ID = 'yip-adblock-cosmetic';
  const LIST_STYLE_ID = 'yip-adblock-cosmetic-list';
  const HARDENED_STYLE_ID = 'yip-adblock-hardened';

  const STATIC_CSS = `
    #player-ads,
    #masthead-ad,
    #panels ytd-ad-slot-renderer,
    ytd-display-ad-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-in-feed-ad-layout-renderer,
    ytd-banner-promo-renderer,
    ytd-statement-banner-renderer,
    ytd-companion-slot-renderer,
    ytd-action-companion-ad-renderer,
    ytd-ad-slot-renderer,
    ytd-merch-shelf-renderer,
    ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"],
    ytd-rich-item-renderer:has(ytd-ad-slot-renderer),
    ytd-rich-item-renderer:has(ytd-in-feed-ad-layout-renderer),
    ytd-video-renderer:has(ytd-ad-slot-renderer),
    ytm-promoted-sparkles-web-renderer,
    .ytp-ad-overlay-container,
    .ytp-ad-overlay-slot,
    .ytp-ad-image-overlay,
    .ytp-ad-text-overlay,
    .ytp-ad-player-overlay-layout,
    .ytp-ad-progress-list,
    .ytp-featured-product,
    .ytp-suggested-action {
      display: none !important;
    }
  `;

  const HARDENED_CSS = `
    ytd-enforcement-message-view-model,
    tp-yt-paper-dialog:has(ytd-enforcement-message-view-model),
    ytd-mealbar-promo-renderer,
    ytd-rich-section-renderer:has(ytd-statement-banner-renderer),
    ytd-reel-player-overlay-renderer ytd-ad-slot-renderer,
    ytd-reel-video-renderer:has(ytd-ad-slot-renderer),
    ytd-search-pyv-renderer,
    ytd-promoted-video-renderer,
    .ytp-ad-action-interstitial {
      display: none !important;
    }
  `;

  const ensureStyle = (id, css) => {
    let style = document.getElementById(id);
    if (!style) {
      style = document.createElement('style');
      style.id = id;
      style.textContent = css;
      (document.head || document.documentElement || document).appendChild(style);
    }
  };

  const removeById = (id) => {
    const node = document.getElementById(id);
    if (node) node.remove();
  };

  const syncStyles = () => {
    if (isEnabled()) {
      ensureStyle(STATIC_STYLE_ID, STATIC_CSS);
      if (isAggressive()) {
        ensureStyle(HARDENED_STYLE_ID, HARDENED_CSS);
      } else {
        removeById(HARDENED_STYLE_ID);
      }
    } else {
      removeById(STATIC_STYLE_ID);
      removeById(LIST_STYLE_ID);
      removeById(HARDENED_STYLE_ID);
    }
  };

  // --- Player auto-skip & hardened recovery ------------------------------
  let savedPlayerState = null;
  let adTimer = null;
  let playerObserver = null;
  let observedPlayer = null;

  const restoreVideoAfterAd = (video) => {
    if (!savedPlayerState || !video) return;
    try {
      video.muted = savedPlayerState.muted;
      video.playbackRate = savedPlayerState.rate;
    } catch (e) {}
    savedPlayerState = null;
  };

  const dismissEnforcementPopups = () => {
    if (!isAggressive()) return;
    const dialogs = document.querySelectorAll('tp-yt-paper-dialog');
    for (const dialog of dialogs) {
      if (dialog.querySelector('ytd-enforcement-message-view-model')) {
        try { dialog.remove(); } catch (e) {}
        const backdrop = document.querySelector('tp-yt-iron-overlay-backdrop');
        if (backdrop) {
          try { backdrop.remove(); } catch (e) {}
        }
        const video = document.querySelector('#movie_player video, video.html5-main-video');
        if (video && video.paused) {
          try {
            const p = video.play();
            if (p && typeof p.catch === 'function') p.catch(() => {});
          } catch (e) {}
        }
      }
    }
  };

  const runAdSkip = () => {
    if (!isEnabled()) {
      const video = document.querySelector('#movie_player video, video.html5-main-video');
      restoreVideoAfterAd(video);
      return false;
    }

    const skipSelectors =
      '.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button, ' +
      '.ytp-ad-skip-button-container button, [id^="skip-button"] button';
    for (const button of document.querySelectorAll(skipSelectors)) {
      try { button.click(); } catch (e) {}
    }

    const player = document.querySelector('#movie_player, .html5-video-player');
    const video = document.querySelector('#movie_player video, video.html5-main-video');
    const adShowing = !!(player && player.classList.contains('ad-showing'));

    if (adShowing && video) {
      try {
        if (video.readyState >= 2 && Number.isFinite(video.duration) && video.duration > 0) {
          video.currentTime = Math.max(video.duration - 0.1, video.currentTime);
        }
      } catch (e) {}

      // Aggressive fallback when YouTube blocks direct seeking on an unskippable ad:
      // mute and accelerate to 16x, then restore original state when the ad ends.
      if (isAggressive()) {
        if (!savedPlayerState) {
          savedPlayerState = {
            muted: video.muted,
            rate: Number.isFinite(video.playbackRate) ? video.playbackRate : 1,
          };
        }
        try {
          video.muted = true;
          video.playbackRate = 16;
        } catch (e) {}
      }
    } else {
      restoreVideoAfterAd(video);
    }

    for (const overlay of document.querySelectorAll(
      '.ytp-ad-overlay-container, .ytp-ad-overlay-slot, .ytp-ad-image-overlay, .ytp-ad-text-overlay'
    )) {
      try { overlay.remove(); } catch (e) {}
    }

    dismissEnforcementPopups();
    return adShowing;
  };

  // Targeted observer on #movie_player class attribute ONLY (zero subtree cost!).
  const ensurePlayerObserver = () => {
    const player = document.querySelector('#movie_player, .html5-video-player');
    if (!player || player === observedPlayer) return;
    if (playerObserver) playerObserver.disconnect();
    observedPlayer = player;
    playerObserver = new MutationObserver(() => {
      if (!isEnabled()) return;
      const adShowing = runAdSkip();
      scheduleAdCheck(adShowing);
    });
    playerObserver.observe(player, { attributes: true, attributeFilter: ['class'] });
  };

  const scheduleAdCheck = (adShowing) => {
    if (adTimer) {
      clearTimeout(adTimer);
      adTimer = null;
    }
    if (!isEnabled()) return;
    // Fast retry only while an ad is actively showing; otherwise stay quiet.
    if (adShowing) {
      adTimer = setTimeout(() => {
        const stillShowing = runAdSkip();
        scheduleAdCheck(stillShowing);
      }, isAggressive() ? 180 : 350);
    }
  };

  window.__yipSetAdMode = (mode) => {
    if (mode !== 'off' && mode !== 'standard' && mode !== 'aggressive') return;
    adMode = mode;
    try { sessionStorage.setItem(MODE_KEY, mode); } catch (e) {}
    syncStyles();
    if (isEnabled()) {
      pruneInitial();
      ensurePlayerObserver();
      const adShowing = runAdSkip();
      scheduleAdCheck(adShowing);
    } else {
      const video = document.querySelector('#movie_player video, video.html5-main-video');
      restoreVideoAfterAd(video);
      if (adTimer) {
        clearTimeout(adTimer);
        adTimer = null;
      }
    }
  };

