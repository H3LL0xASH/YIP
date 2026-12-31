  let pipActive = false;
  let pipResizeTimers = [];
  let pipSyncTimer = null;

  let wheelAccum = 0;
  let wheelLastEventMs = 0;
  let wheelGestureLocked = false;
  let wheelUnlockTimer = null;
  let shortNavBusyUntil = 0;

  let dragStart = null;
  let suppressClickUntil = 0;
  let touchStartY = null;

  let lockedSlot = null;
  let lockedSlotIdx = null;
  let lockedVideoId = null;
  let lockedPath = '';
  let pinnedSlotIdx = null;
  let slotPinUntil = 0;
  let scrollPinEl = null;
  let resizePinBound = false;
  let shortsResizeObs = null;
  let shortsLockStyleEl = null;
  let shortsFinishTimer = null;
  let shortsPostLockTimer = null;
  let shortsLockGuard = null;
  let shortsScrollBypass = 0;
  let shortsRepinBusy = false;
  let shortsScrollBlockActive = false;

  const blockLockedScrollEvent = (event) => {
    if (!shortsScrollBlockActive) return;
    if (event && typeof event.stopImmediatePropagation === 'function') {
      event.stopImmediatePropagation();
    }
  };
  window.addEventListener('scroll', blockLockedScrollEvent, true);
  window.addEventListener('scrollend', blockLockedScrollEvent, true);

  const PIP_STYLE_ID = 'yip-pip-style';
  const PIP_LOCK_STYLE_ID = 'yip-pip-lock-style';
  const PIP_ANCESTOR_CLS = 'yip-pip-ancestor';
  const PIP_VIDEO_CLS = 'yip-pip-active-video';
  const PIP_PIN_MS = 1400;

  // Hide sibling Shorts slots during window resize so IntersectionObserver
  // and scrollTop/slotHeight ratio math cannot jump to an adjacent Short.
  const PIP_LOCK_CSS = `
    html.yip-pip-locking #shorts-inner-container > .reel-video-in-sequence-new:not([data-yip-locked]),
    html.yip-pip-locking #shorts-inner-container > .reel-video-in-sequence:not([data-yip-locked]) {
      display: none !important;
    }
    html.yip-pip-locking #shorts-container {
      overflow: hidden !important;
      scroll-snap-type: none !important;
      scroll-behavior: auto !important;
      overflow-anchor: none !important;
    }
    html.yip-pip-locking #shorts-inner-container,
    html.yip-pip-postlock #shorts-container,
    html.yip-pip-postlock #shorts-inner-container,
    html.yip-pip-shorts #shorts-container,
    html.yip-pip-shorts #shorts-inner-container {
      scroll-snap-type: none !important;
      scroll-behavior: auto !important;
      overflow-anchor: none !important;
    }
  `;

  const PIP_CSS = `
    html.yip-pip,
    html.yip-pip body {
      background: #000 !important;
      margin: 0 !important;
      padding: 0 !important;
      width: 100% !important;
      height: 100% !important;
      overflow: hidden !important;
      transform: none !important;
      filter: none !important;
      contain: none !important;
      perspective: none !important;
      zoom: 1 !important;
      container-type: normal !important;
      scrollbar-width: none !important;
      --ytd-masthead-height: 0px !important;
      --ytd-toolbar-height: 0px !important;
      --ytd-margin-base: 0px !important;
    }
    html.yip-pip::-webkit-scrollbar,
    html.yip-pip body::-webkit-scrollbar {
      display: none !important;
      width: 0 !important;
      height: 0 !important;
    }

    html.yip-pip-shorts ytd-masthead,
    html.yip-pip-shorts #masthead-container {
      height: 0 !important;
      min-height: 0 !important;
      max-height: 0 !important;
      overflow: hidden !important;
      margin: 0 !important;
      padding: 0 !important;
    }

    html.yip-pip-shorts ytd-shorts,
    html.yip-pip-shorts #shorts-container {
      position: fixed !important;
      inset: 0 !important;
      width: 100vw !important;
      height: 100vh !important;
      min-height: 0 !important;
      max-height: 100vh !important;
      margin: 0 !important;
      padding: 0 !important;
      overflow-y: scroll !important;
      scroll-snap-type: none !important;
      scroll-behavior: auto !important;
      background: #000 !important;
    }
    html.yip-pip-shorts #shorts-inner-container {
      gap: 0 !important;
      row-gap: 0 !important;
      margin: 0 !important;
      padding: 0 !important;
      background: #000 !important;
    }
    html.yip-pip-shorts .reel-video-in-sequence-new,
    html.yip-pip-shorts .reel-video-in-sequence,
    html.yip-pip-shorts ytd-reel-video-renderer,
    html.yip-pip-shorts #shorts-player,
    html.yip-pip-shorts #reel-video-renderer {
      height: 100vh !important;
      min-height: 0 !important;
      max-height: 100vh !important;
      margin: 0 !important;
      padding: 0 !important;
      background: #000 !important;
    }

    html.yip-pip-shorts body *:not(.yip-pip-active-video):not(#yip-edge-layer):not(#yip-edge-layer *):not(#navigation-button-up):not(#navigation-button-up *):not(#navigation-button-down):not(#navigation-button-down *) {
      visibility: hidden !important;
      pointer-events: none !important;
    }
    /* YouTube collapses Shorts nav buttons to 0x0 below ~600px width. */
    html.yip-pip-shorts .navigation-container,
    html.yip-pip-shorts #navigation-button-up,
    html.yip-pip-shorts #navigation-button-down {
      display: block !important;
      position: fixed !important;
      width: 40px !important;
      height: 40px !important;
      visibility: visible !important;
      pointer-events: auto !important;
      opacity: 0 !important;
      z-index: 1 !important;
    }
    html.yip-pip-shorts #navigation-button-up button,
    html.yip-pip-shorts #navigation-button-down button {
      display: inline-flex !important;
      width: 40px !important;
      height: 40px !important;
      visibility: visible !important;
      pointer-events: auto !important;
      opacity: 0 !important;
    }
    html.yip-pip-watch body *:not(#movie_player):not(#movie_player *):not(#yip-edge-layer):not(#yip-edge-layer *) {
      visibility: hidden !important;
      pointer-events: none !important;
    }

    html.yip-pip .yip-pip-ancestor {
      transform: none !important;
      translate: none !important;
      rotate: none !important;
      scale: none !important;
      filter: none !important;
      backdrop-filter: none !important;
      perspective: none !important;
      contain: none !important;
      container-type: normal !important;
      container: none !important;
      content-visibility: visible !important;
      view-transition-name: none !important;
      offset-path: none !important;
      clip: auto !important;
      clip-path: none !important;
      mask: none !important;
      -webkit-mask: none !important;
      opacity: 1 !important;
      zoom: 1 !important;
      will-change: auto !important;
    }

    html.yip-pip-shorts video:not(.yip-pip-active-video) {
      visibility: hidden !important;
      opacity: 0 !important;
      pointer-events: none !important;
    }
    html.yip-pip-shorts video.yip-pip-active-video {
      display: block !important;
      position: fixed !important;
      inset: 0 !important;
      width: 100% !important;
      height: 100% !important;
      min-width: 0 !important;
      min-height: 0 !important;
      max-width: none !important;
      max-height: none !important;
      margin: 0 !important;
      padding: 0 !important;
      border: 0 !important;
      border-radius: 0 !important;
      aspect-ratio: auto !important;
      box-sizing: border-box !important;
      transform: none !important;
      translate: none !important;
      rotate: none !important;
      scale: none !important;
      filter: none !important;
      clip: auto !important;
      clip-path: none !important;
      mask: none !important;
      object-fit: contain !important;
      object-position: center center !important;
      background: #000 !important;
      visibility: visible !important;
      opacity: 1 !important;
      pointer-events: auto !important;
      cursor: grab !important;
      touch-action: none !important;
      z-index: 2147483600 !important;
    }

    html.yip-pip-watch #movie_player {
      position: fixed !important;
      inset: 0 !important;
      width: 100% !important;
      height: 100% !important;
      min-width: 0 !important;
      min-height: 0 !important;
      max-width: none !important;
      max-height: none !important;
      margin: 0 !important;
      padding: 0 !important;
      background: #000 !important;
      visibility: visible !important;
      opacity: 1 !important;
      pointer-events: auto !important;
      z-index: 2147483600 !important;
    }
    html.yip-pip-watch #movie_player .html5-video-container {
      position: fixed !important;
      inset: 0 !important;
      width: 100% !important;
      height: 100% !important;
      margin: 0 !important;
      padding: 0 !important;
    }
    html.yip-pip-watch #movie_player video.html5-main-video,
    html.yip-pip-watch #movie_player video {
      position: absolute !important;
      inset: 0 !important;
      width: 100% !important;
      height: 100% !important;
      margin: 0 !important;
      object-fit: contain !important;
      object-position: center center !important;
      background: #000 !important;
    }
    html.yip-pip-watch #movie_player .ytp-chrome-bottom {
      left: 6px !important;
      width: calc(100% - 12px) !important;
    }
    html.yip-pip-watch #movie_player .ytp-right-controls,
    html.yip-pip-watch #movie_player .ytp-right-controls-left,
    html.yip-pip-watch #movie_player .ytp-right-controls-right {
      display: flex !important;
      align-items: center !important;
    }
    html.yip-pip-watch #movie_player .ytp-size-button,
    html.yip-pip-watch #movie_player .ytp-miniplayer-button,
    html.yip-pip-watch #movie_player .ytp-remote-button,
    html.yip-pip-watch #movie_player .ytp-multicam-button,
    html.yip-pip-watch #movie_player .ytp-cards-button,
    html.yip-pip-watch #movie_player .ytp-cards-button-icon,
    html.yip-pip-watch #movie_player .ytp-cards-teaser,
    html.yip-pip-watch #movie_player .ytp-cards-teaser-box,
    html.yip-pip-watch #movie_player .ytp-cards-teaser-text,
    html.yip-pip-watch #movie_player .ytp-ce-element,
    html.yip-pip-watch #movie_player .iv-branding,
    html.yip-pip-watch #movie_player .branding-img-container,
    html.yip-pip-watch #movie_player .ytp-paid-content-overlay,
    html.yip-pip-watch #movie_player .ytp-player-content.videowall-endscreen,
    html.yip-pip-watch #movie_player .ytp-info-panel-preview,
    html.yip-pip-watch #movie_player .ytp-info-panel-detail {
      display: none !important;
    }
    html.yip-pip-watch #movie_player .ytp-settings-button {
      display: inline-flex !important;
      align-items: center !important;
      justify-content: center !important;
      visibility: visible !important;
      opacity: 1 !important;
    }
    html.yip-pip-watch #movie_player .ytp-settings-menu {
      max-height: calc(100vh - 52px) !important;
      max-width: calc(100vw - 12px) !important;
      overflow-y: auto !important;
      overflow-x: hidden !important;
      z-index: 2147483645 !important;
    }
    html.yip-pip-watch #movie_player .ytp-settings-menu .ytp-panel,
    html.yip-pip-watch #movie_player .ytp-settings-menu .ytp-panel-menu {
      max-height: calc(100vh - 60px) !important;
      max-width: 100% !important;
      overflow-y: auto !important;
    }
  `;

  const clearPipResizeTimers = () => {
    for (const id of pipResizeTimers) clearTimeout(id);
    pipResizeTimers = [];
  };

  const clearPipMarkers = () => {
    for (const el of document.querySelectorAll('.' + PIP_ANCESTOR_CLS)) {
      el.classList.remove(PIP_ANCESTOR_CLS);
    }
    for (const el of document.querySelectorAll('.' + PIP_VIDEO_CLS)) {
      el.classList.remove(PIP_VIDEO_CLS);
    }
  };

  const isShortsPage = () => location.pathname.startsWith('/shorts/');

  const getShortId = () => {
    const m = location.pathname.match(/^\/shorts\/([^/?#]+)/);
    return m ? m[1] : null;
  };

  const getActiveShortsRoot = () => document.querySelector('ytd-shorts:not([hidden])');

  const getActiveShortsScroller = () => {
    const root = getActiveShortsRoot();
    return (root && root.querySelector('#shorts-container')) || document.getElementById('shorts-container');
  };

  const getShortsSlots = () => {
    const root = getActiveShortsRoot();
    const inner = (root && root.querySelector('#shorts-inner-container')) || document.getElementById('shorts-inner-container');
    if (!inner) return [];
    return Array.from(inner.querySelectorAll('.reel-video-in-sequence-new, .reel-video-in-sequence'));
  };

  const getActiveShortsSlot = () => {
    const root = getActiveShortsRoot();
    if (!root) return null;
    const sp = root.querySelector('#shorts-player') || root.querySelector('#reel-video-renderer, ytd-reel-video-renderer');
    if (sp) {
      const slot = sp.closest('.reel-video-in-sequence-new, .reel-video-in-sequence');
      if (slot) return slot;
    }
    const scroller = getActiveShortsScroller();
    const slots = getShortsSlots();
    if (!scroller || slots.length === 0) return null;
    const sr = scroller.getBoundingClientRect();
    const centerY = sr.top + sr.height / 2;
    let best = null;
    let bestDist = Infinity;
    for (const s of slots) {
      const r = s.getBoundingClientRect();
      const dist = Math.abs(r.top + r.height / 2 - centerY);
      if (dist < bestDist) {
        bestDist = dist;
        best = s;
      }
    }
    return best;
  };

  const getShortsSlotStride = (scroller) => {
    const slots = getShortsSlots();
    if (slots.length >= 2) {
      const r0 = slots[0].getBoundingClientRect();
      const r1 = slots[1].getBoundingClientRect();
      const d = Math.round(r1.top - r0.top);
      if (d > 100) return d;
    }
    return scroller ? Math.max(200, scroller.clientHeight) : 600;
  };

  const findAdjacentSlot = (slot, dir) => {
    let sib = slot ? (dir > 0 ? slot.nextElementSibling : slot.previousElementSibling) : null;
    while (sib) {
      if (
        sib.classList &&
        (sib.classList.contains('reel-video-in-sequence-new') ||
          sib.classList.contains('reel-video-in-sequence'))
      ) {
        return sib;
      }
      sib = dir > 0 ? sib.nextElementSibling : sib.previousElementSibling;
    }
    return null;
  };

  const getSlotIndex = (slot) => {
    if (!slot) return null;
    const slots = getShortsSlots();
    const idx = slots.indexOf(slot);
    if (idx >= 0) return idx;
    const parsed = parseInt(slot.id, 10);
    return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
  };

  const getSlotByIndex = (idx) => {
    if (idx === null || idx === undefined || idx < 0) return null;
    const slots = getShortsSlots();
    return slots[idx] || document.getElementById(String(idx)) || null;
  };

  const setScrollerScrollTop = (scroller, top) => {
    if (!scroller) return;
    shortsScrollBypass += 1;
    try {
      scroller.scrollTop = top;
    } finally {
      shortsScrollBypass -= 1;
    }
  };

  const alignSlotElement = (slot) => {
    const scroller = getActiveShortsScroller();
    if (!scroller || !slot || !slot.isConnected) return false;
    const slotRect = slot.getBoundingClientRect();
    const scrRect = scroller.getBoundingClientRect();
    const targetTop = Math.max(0, Math.round(scroller.scrollTop + (slotRect.top - scrRect.top)));
    if (Math.abs(scroller.scrollTop - targetTop) > 1) {
      setScrollerScrollTop(scroller, targetTop);
    }
    return true;
  };

  const alignSlotByIdx = (idx) => {
    if (idx === null || idx === undefined || idx < 0) return;
    const slot = getSlotByIndex(idx);
    if (slot && alignSlotElement(slot)) return;
    const scroller = getActiveShortsScroller();
    if (!scroller) return;
    const targetTop = Math.max(0, Math.round(idx * getShortsSlotStride(scroller)));
    if (Math.abs(scroller.scrollTop - targetTop) > 2) {
      setScrollerScrollTop(scroller, targetTop);
    }
  };

  const alignSlot = (slot) => {
    if (alignSlotElement(slot)) return;
    const idx = getSlotIndex(slot);
    if (idx !== null) alignSlotByIdx(idx);
  };

  const markLockedSlotAttr = (slot) => {
    for (const old of document.querySelectorAll('[data-yip-locked]')) {
      if (old !== slot) old.removeAttribute('data-yip-locked');
    }
    if (slot && slot.setAttribute) slot.setAttribute('data-yip-locked', '1');
  };

  const clearLockedSlotAttrs = () => {
    for (const old of document.querySelectorAll('[data-yip-locked]')) {
      old.removeAttribute('data-yip-locked');
    }
  };

  const releaseShortsIsolation = () => {
    if (shortsPostLockTimer) {
      clearTimeout(shortsPostLockTimer);
      shortsPostLockTimer = null;
    }
    const root = document.documentElement;
    if (root) {
      root.classList.add('yip-pip-postlock');
      root.classList.remove('yip-pip-locking');
    }
    clearLockedSlotAttrs();
    const slot = resolveLockedSlot();
    const sc = getActiveShortsScroller();
    if (slot && sc && slot.isConnected) {
      shortsScrollBypass += 1;
      try {
        void sc.offsetHeight;
        const sr = sc.getBoundingClientRect();
        const tr = slot.getBoundingClientRect();
        const targetTop = Math.max(0, Math.round(sc.scrollTop + (tr.top - sr.top)));
        sc.scrollTop = targetTop;
      } finally {
        shortsScrollBypass -= 1;
      }
    }
    shortsPostLockTimer = setTimeout(() => {
      shortsPostLockTimer = null;
      shortsScrollBlockActive = false;
      uninstallShortsLockGuard();
      if (document.documentElement) {
        document.documentElement.classList.remove('yip-pip-postlock');
      }
    }, 120);
  };

  const isShortsPinBlocking = () =>
    isShortsPage() &&
    Date.now() < slotPinUntil &&
    (pinnedSlotIdx !== null || lockedSlotIdx !== null || lockedSlot !== null);

  const resolveLockedSlot = () => {
    if (lockedSlot && lockedSlot.isConnected) {
      const slots = getShortsSlots();
      if (slots.includes(lockedSlot)) return lockedSlot;
    }
    const idx = Date.now() < slotPinUntil && pinnedSlotIdx !== null ? pinnedSlotIdx : lockedSlotIdx;
    if (idx !== null && idx !== undefined) {
      const slot = getSlotByIndex(idx);
      if (slot) return slot;
    }
    return lockedSlot && lockedSlot.isConnected ? lockedSlot : null;
  };

  const alignLockedSlot = () => {
    const slot = resolveLockedSlot();
    if (slot) {
      lockedSlot = slot;
      if (lockedSlotIdx === null || lockedSlotIdx === undefined) {
        const liveIdx = getSlotIndex(slot);
        if (liveIdx !== null) lockedSlotIdx = liveIdx;
      }
      alignSlotElement(slot);
      return;
    }
    const idx = Date.now() < slotPinUntil && pinnedSlotIdx !== null ? pinnedSlotIdx : lockedSlotIdx;
    if (idx !== null && idx !== undefined) alignSlotByIdx(idx);
  };

  const restoreLockedShortUrl = (targetPath) => {
    try {
      const nativeReplace =
        (shortsLockGuard && shortsLockGuard.nativeReplaceState) ||
        History.prototype.replaceState;
      nativeReplace.call(history, history.state, '', targetPath);
    } catch (e) {}
  };

  const enforceLockedShortIdentity = () => {
    if (!isShortsPinBlocking() || !isShortsPage() || !lockedVideoId) return;
    const currentId = getShortId();
    if (!currentId || currentId === lockedVideoId) return;
    const targetPath =
      lockedPath && lockedPath.indexOf('/shorts/' + lockedVideoId) === 0
        ? lockedPath
        : '/shorts/' + lockedVideoId;
    restoreLockedShortUrl(targetPath);
    alignLockedSlot();
    try {
      const sc = getActiveShortsScroller();
      if (sc) sc.dispatchEvent(new Event('scroll'));
    } catch (e) {}
  };

  const repinLockedSlot = () => {
    if (shortsRepinBusy || !isShortsPinBlocking()) return;
    shortsRepinBusy = true;
    try {
      enforceLockedShortIdentity();
      alignLockedSlot();
    } finally {
      shortsRepinBusy = false;
    }
  };

  const onShortsScrollPin = () => {
    if (!isShortsPage() || pinnedSlotIdx === null) return;
    if (Date.now() < slotPinUntil) repinLockedSlot();
  };

  const isGuardedShortsNode = (el) => {
    const guard = shortsLockGuard;
    const scroller = guard && guard.scroller;
    if (!scroller || !el) return false;
    if (el === scroller) return true;
    try {
      return scroller.contains(el);
    } catch (e) {
      return false;
    }
  };

  const bindShortsGuardScroller = (guard, scroller) => {
    if (!guard || !scroller || guard.scroller === scroller) return;
    if (guard.scroller) {
      try {
        if (guard.scrollerOwnDesc) {
          Object.defineProperty(guard.scroller, 'scrollTop', guard.scrollerOwnDesc);
        } else {
          delete guard.scroller.scrollTop;
        }
      } catch (e) {}
      guard.scroller = null;
      guard.scrollerOwnDesc = null;
    }
    const protoDesc =
      Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop') ||
      Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'scrollTop');
    if (!protoDesc || !protoDesc.get || !protoDesc.set) return;
    const ownDesc = Object.getOwnPropertyDescriptor(scroller, 'scrollTop');
    try {
      Object.defineProperty(scroller, 'scrollTop', {
        configurable: true,
        enumerable: ownDesc ? ownDesc.enumerable : protoDesc.enumerable,
        get() {
          if (
            shortsScrollBypass === 0 &&
            shortsScrollBlockActive &&
            lockedSlotIdx !== null &&
            lockedSlotIdx > 0 &&
            document.documentElement &&
            document.documentElement.classList.contains('yip-pip-locking')
          ) {
            const h = Math.max(1, this.clientHeight || 600);
            return lockedSlotIdx * h;
          }
          return protoDesc.get.call(this);
        },
        set(value) {
          if (isShortsPinBlocking() && shortsScrollBypass === 0) {
            repinLockedSlot();
            return;
          }
          protoDesc.set.call(this, value);
        },
      });
      guard.scroller = scroller;
      guard.scrollerOwnDesc = ownDesc || null;
    } catch (e) {}
  };

  const installShortsLockGuard = () => {
    if (!isShortsPage()) return;
    if (!shortsLockGuard) {
      const guard = {
        scroller: null,
        scrollerOwnDesc: null,
        protoScrollTo: Element.prototype.scrollTo,
        protoScrollBy: Element.prototype.scrollBy,
        protoScrollIntoView: Element.prototype.scrollIntoView,
        historyPush: history.pushState,
        historyReplace: history.replaceState,
        nativeReplaceState: History.prototype.replaceState,
      };
      guard.wrappedScrollTo = function (...args) {
        if (isShortsPinBlocking() && shortsScrollBypass === 0 && isGuardedShortsNode(this)) {
          repinLockedSlot();
          return;
        }
        if (typeof guard.protoScrollTo === 'function') return guard.protoScrollTo.apply(this, args);
      };
      guard.wrappedScrollBy = function (...args) {
        if (isShortsPinBlocking() && shortsScrollBypass === 0 && isGuardedShortsNode(this)) {
          repinLockedSlot();
          return;
        }
        if (typeof guard.protoScrollBy === 'function') return guard.protoScrollBy.apply(this, args);
      };
      guard.wrappedScrollIntoView = function (...args) {
        if (isShortsPinBlocking() && isGuardedShortsNode(this)) {
          repinLockedSlot();
          return;
        }
        if (typeof guard.protoScrollIntoView === 'function') {
          return guard.protoScrollIntoView.apply(this, args);
        }
      };
      guard.blockShortHistory = (url) => {
        if (!isShortsPinBlocking() || !lockedVideoId || url === undefined || url === null) return false;
        let raw = url;
        if (typeof raw !== 'string') {
          try { raw = String(raw); } catch (e) { return false; }
        }
        if (!raw) return false;
        try {
          const target = new URL(raw, location.href);
          const m = target.pathname.match(/^\/shorts\/([^/?#]+)/);
          if (m && m[1] !== lockedVideoId) {
            repinLockedSlot();
            return true;
          }
        } catch (e) {}
        return false;
      };
      guard.wrappedPushState = function (state, unused, url) {
        if (guard.blockShortHistory(url)) return;
        return guard.historyPush.apply(this, arguments);
      };
      guard.wrappedReplaceState = function (state, unused, url) {
        if (guard.blockShortHistory(url)) return;
        return guard.historyReplace.apply(this, arguments);
      };
      guard.popHandler = () => {
        slotPinUntil = 0;
        pinnedSlotIdx = null;
        uninstallShortsLockGuard();
      };
      guard.navHandler = () => {
        if (isShortsPinBlocking()) repinLockedSlot();
      };
      if (typeof guard.protoScrollTo === 'function') Element.prototype.scrollTo = guard.wrappedScrollTo;
      if (typeof guard.protoScrollBy === 'function') Element.prototype.scrollBy = guard.wrappedScrollBy;
      if (typeof guard.protoScrollIntoView === 'function') {
        Element.prototype.scrollIntoView = guard.wrappedScrollIntoView;
      }
      history.pushState = guard.wrappedPushState;
      history.replaceState = guard.wrappedReplaceState;
      window.addEventListener('popstate', guard.popHandler);
      document.addEventListener('yt-navigate-finish', guard.navHandler);
      shortsLockGuard = guard;
    }
    bindShortsGuardScroller(shortsLockGuard, getActiveShortsScroller());
  };

  const uninstallShortsLockGuard = () => {
    const guard = shortsLockGuard;
    if (!guard) return;
    shortsLockGuard = null;
    if (guard.scroller) {
      try {
        if (guard.scrollerOwnDesc) {
          Object.defineProperty(guard.scroller, 'scrollTop', guard.scrollerOwnDesc);
        } else {
          delete guard.scroller.scrollTop;
        }
      } catch (e) {}
      guard.scroller = null;
      guard.scrollerOwnDesc = null;
    }
    try {
      if (Element.prototype.scrollTo === guard.wrappedScrollTo) {
        Element.prototype.scrollTo = guard.protoScrollTo;
      }
      if (Element.prototype.scrollBy === guard.wrappedScrollBy) {
        Element.prototype.scrollBy = guard.protoScrollBy;
      }
      if (Element.prototype.scrollIntoView === guard.wrappedScrollIntoView) {
        Element.prototype.scrollIntoView = guard.protoScrollIntoView;
      }
      if (history.pushState === guard.wrappedPushState) history.pushState = guard.historyPush;
      if (history.replaceState === guard.wrappedReplaceState) {
        history.replaceState = guard.historyReplace;
      }
      window.removeEventListener('popstate', guard.popHandler);
      document.removeEventListener('yt-navigate-finish', guard.navHandler);
    } catch (e) {}
  };

  const attachScrollPin = () => {
    const scroller = getActiveShortsScroller();
    if (!scroller) return;
    if (scroller !== scrollPinEl) {
      if (scrollPinEl) scrollPinEl.removeEventListener('scroll', onShortsScrollPin);
      scrollPinEl = scroller;
      scrollPinEl.addEventListener('scroll', onShortsScrollPin, { passive: true });
    }
    if (shortsLockGuard) bindShortsGuardScroller(shortsLockGuard, scroller);
  };

  const detachScrollPin = () => {
    if (scrollPinEl) {
      scrollPinEl.removeEventListener('scroll', onShortsScrollPin);
      scrollPinEl = null;
    }
  };

  const ensureShortsLockStyle = () => {
    if (!shortsLockStyleEl || !shortsLockStyleEl.isConnected) {
      shortsLockStyleEl = document.getElementById(PIP_LOCK_STYLE_ID);
      if (!shortsLockStyleEl) {
        shortsLockStyleEl = document.createElement('style');
        shortsLockStyleEl.id = PIP_LOCK_STYLE_ID;
        shortsLockStyleEl.textContent = PIP_LOCK_CSS;
        (document.head || document.documentElement || document).appendChild(shortsLockStyleEl);
      }
    }
  };

  const attachShortsResizeObserver = () => {
    if (typeof ResizeObserver !== 'function') return;
    const scroller = getActiveShortsScroller();
    if (!scroller) return;
    if (shortsResizeObs) shortsResizeObs.disconnect();
    shortsResizeObs = new ResizeObserver(() => {
      if (isShortsPage() && (pipActive || Date.now() < slotPinUntil)) {
        if (Date.now() < slotPinUntil) repinLockedSlot();
        else alignLockedSlot();
      }
    });
    shortsResizeObs.observe(scroller);
  };

  const detachShortsResizeObserver = () => {
    if (shortsResizeObs) {
      shortsResizeObs.disconnect();
      shortsResizeObs = null;
    }
  };

  const onShortsResizePin = () => {
    if (isShortsPage() && (pipActive || Date.now() < slotPinUntil)) {
      if (Date.now() < slotPinUntil) repinLockedSlot();
      else alignLockedSlot();
    }
  };

  const rememberShortsSlot = () => {
    if (isShortsPage() && !pipActive && Date.now() >= slotPinUntil && Date.now() >= shortNavBusyUntil) {
      const slot = getActiveShortsSlot();
      if (slot) {
        lockedSlot = slot;
        lockedSlotIdx = getSlotIndex(slot);
        lockedVideoId = getShortId();
        lockedPath = location.pathname + location.search + location.hash;
      }
    }
  };

  const ensureResizePinListener = () => {
    if (resizePinBound) return;
    resizePinBound = true;
    window.addEventListener('resize', onShortsResizePin, { passive: true });
  };

  const getActiveVideo = () => {
    if (isShortsPage()) {
      const root = getActiveShortsRoot();
      if (root) {
        const v =
          root.querySelector('#shorts-player video.html5-main-video') ||
          root.querySelector('#shorts-player video') ||
          root.querySelector('#reel-video-renderer video') ||
          root.querySelector('video.html5-main-video');
        if (v) return v;
      }
      return document.querySelector('#shorts-player video');
    }
    return (
      document.querySelector('#movie_player video.html5-main-video') ||
      document.querySelector('#movie_player video') ||
      document.querySelector('ytd-watch-flexy:not([hidden]) video.html5-main-video') ||
      document.querySelector('video.html5-main-video')
    );
  };

  const syncPipDom = () => {
    if (!pipActive || !document.documentElement) return;
    const onShorts = isShortsPage();
    document.documentElement.classList.add('yip-pip');
    document.documentElement.classList.toggle('yip-pip-shorts', onShorts);
    document.documentElement.classList.toggle('yip-pip-watch', !onShorts);

    const prevAncestors = new Set(document.querySelectorAll('.' + PIP_ANCESTOR_CLS));
    const prevVideos = new Set(document.querySelectorAll('.' + PIP_VIDEO_CLS));
    const nextAncestors = new Set();

    if (onShorts) {
      if (isShortsPinBlocking()) repinLockedSlot();
      const liveSlot = getActiveShortsSlot();
      if (liveSlot && Date.now() >= slotPinUntil && Date.now() >= shortNavBusyUntil) {
        lockedSlot = liveSlot;
        lockedSlotIdx = getSlotIndex(liveSlot);
        lockedVideoId = getShortId();
        lockedPath = location.pathname + location.search + location.hash;
      }
    }

    const target = onShorts
      ? getActiveVideo()
      : document.getElementById('movie_player') || getActiveVideo();

    if (onShorts) {
      for (const v of document.querySelectorAll('ytd-shorts video')) {
        if (v !== target && !v.paused) {
          try { v.pause(); } catch (e) {}
        }
      }
    }

    if (target) {
      if (onShorts && target.tagName === 'VIDEO') {
        target.classList.add(PIP_VIDEO_CLS);
        prevVideos.delete(target);
      }
      let node = target.parentElement;
      while (node && node !== document.documentElement) {
        node.classList.add(PIP_ANCESTOR_CLS);
        nextAncestors.add(node);
        prevAncestors.delete(node);
        if (node.parentElement) {
          node = node.parentElement;
        } else {
          const root = node.getRootNode && node.getRootNode();
          node = root && root.host ? root.host : null;
        }
      }
    }
    for (const stale of prevVideos) stale.classList.remove(PIP_VIDEO_CLS);
    for (const stale of prevAncestors) {
      if (!nextAncestors.has(stale)) stale.classList.remove(PIP_ANCESTOR_CLS);
    }
  };

  const seekActiveVideo = (deltaSec) => {
    const video = getActiveVideo();
    if (video && Number.isFinite(video.currentTime)) {
      const dur = Number.isFinite(video.duration) ? video.duration : Infinity;
      video.currentTime = Math.max(0, Math.min(dur, video.currentTime + deltaSec));
    }
  };

  const scrollShorts = (dir) => {
    const now = Date.now();
    if (now < shortNavBusyUntil) return;
    shortNavBusyUntil = now + 520;
    slotPinUntil = 0;
    pinnedSlotIdx = null;
    if (shortsFinishTimer) {
      clearTimeout(shortsFinishTimer);
      shortsFinishTimer = null;
    }
    if (document.documentElement && document.documentElement.classList.contains('yip-pip-locking')) {
      releaseShortsIsolation();
    }
    shortsScrollBlockActive = false;
    uninstallShortsLockGuard();

    const sc = getActiveShortsScroller();
    const beforeTop = sc ? sc.scrollTop : 0;
    const beforeHref = location.href;
    const currentSlot = getActiveShortsSlot() || getSlotByIndex(lockedSlotIdx) || lockedSlot;
    const curIdx = getSlotIndex(currentSlot);
    const nextIdx = curIdx !== null ? Math.max(0, curIdx + dir) : null;
    const nextSlot = (nextIdx !== null ? getSlotByIndex(nextIdx) : null) || findAdjacentSlot(currentSlot, dir);
    if (nextSlot) {
      lockedSlot = nextSlot;
      lockedSlotIdx = getSlotIndex(nextSlot);
    }

    const root = getActiveShortsRoot();
    const btnSelector = dir > 0
      ? '#navigation-button-down button'
      : '#navigation-button-up button';
    const btn = root ? root.querySelector(btnSelector) : null;
    const btnRect = btn ? btn.getBoundingClientRect() : null;
    const btnLabel = btn ? (btn.getAttribute('aria-label') || '').trim() : '';
    const btnUsable = !!(
      btn &&
      btnRect &&
      btnRect.width > 0 &&
      btnRect.height > 0 &&
      !btn.disabled &&
      btnLabel.length > 0 &&
      btn.getAttribute('aria-disabled') !== 'true'
    );

    const doDirectScroll = () => {
      const scNow = getActiveShortsScroller();
      if (nextSlot) {
        alignSlot(nextSlot);
        if (scNow) {
          try { scNow.dispatchEvent(new Event('scroll')); } catch (e) {}
        }
        return;
      }
      if (scNow) {
        const stride = getShortsSlotStride(scNow);
        setScrollerScrollTop(scNow, Math.max(0, Math.round(scNow.scrollTop + dir * stride)));
        try { scNow.dispatchEvent(new Event('scroll')); } catch (e) {}
        return;
      }
      const key = dir > 0 ? 'ArrowDown' : 'ArrowUp';
      const code = dir > 0 ? 40 : 38;
      const target = root || document.body || document;
      target.dispatchEvent(new KeyboardEvent('keydown', {
        key,
        code,
        keyCode: code,
        which: code,
        bubbles: true,
        cancelable: true,
      }));
    };

    if (btnUsable) {
      try { btn.click(); } catch (e) {}
      setTimeout(() => {
        const scNow = getActiveShortsScroller();
        const moved = scNow ? Math.abs(scNow.scrollTop - beforeTop) >= 5 : false;
        if (!moved && location.href === beforeHref) {
          doDirectScroll();
        }
      }, 140);
    } else {
      doDirectScroll();
    }

    setTimeout(() => {
      const live = getActiveShortsSlot();
      if (live) {
        lockedSlot = live;
        lockedSlotIdx = getSlotIndex(live);
        lockedVideoId = getShortId();
        lockedPath = location.pathname + location.search + location.hash;
      }
      if (pipActive) {
        syncPipDom();
        reportAspect();
      }
    }, 420);
  };

  window.__yipPipKey = (key) => {
    if (!pipActive) return;
    const video = getActiveVideo();
    if (key === 'ArrowLeft') {
      seekActiveVideo(-5);
    } else if (key === 'ArrowRight') {
      seekActiveVideo(5);
    } else if (key === 'ArrowUp') {
      if (isShortsPage()) scrollShorts(-1);
      else if (video) video.volume = Math.min(1, (video.volume || 0) + 0.05);
    } else if (key === 'ArrowDown') {
      if (isShortsPage()) scrollShorts(1);
      else if (video) video.volume = Math.max(0, (video.volume || 0) - 0.05);
    } else if (key === 'Space' && video) {
      if (video.paused) {
        const p = video.play();
        if (p && typeof p.catch === 'function') p.catch(() => {});
      } else {
        video.pause();
      }
    }
  };

  const onPipWheel = (event) => {
    if (!pipActive || !isShortsPage()) return;
    if (Math.abs(event.deltaY) < 1) return;
    event.preventDefault();
    event.stopPropagation();

    const now = Date.now();
    if (now - wheelLastEventMs > 180) wheelAccum = 0;
    wheelLastEventMs = now;
    if (wheelUnlockTimer) clearTimeout(wheelUnlockTimer);
    wheelUnlockTimer = setTimeout(() => {
      wheelGestureLocked = false;
      wheelAccum = 0;
    }, 180);

    if (wheelGestureLocked || now < shortNavBusyUntil) return;
    if (wheelAccum !== 0 && Math.sign(event.deltaY) !== Math.sign(wheelAccum)) {
      wheelAccum = 0;
    }
    wheelAccum += event.deltaY;
    if (Math.abs(wheelAccum) >= 20) {
      const dir = wheelAccum > 0 ? 1 : -1;
      wheelAccum = 0;
      wheelGestureLocked = true;
      scrollShorts(dir);
    }
  };

  const onPipPointerDown = (event) => {
    if (!pipActive || !isShortsPage() || event.button !== 0) return;
    const t = event.target;
    if (t && t.closest && t.closest('#yip-edge-layer')) return;
    dragStart = { x: event.clientX, y: event.clientY, id: event.pointerId };
  };

  const onPipPointerUp = (event) => {
    if (!dragStart || event.pointerId !== dragStart.id) return;
    const dx = dragStart.x - event.clientX;
    const dy = dragStart.y - event.clientY;
    dragStart = null;
    if (!pipActive || !isShortsPage()) return;
    if (Math.abs(dy) >= 35 && Math.abs(dy) > Math.abs(dx)) {
      suppressClickUntil = Date.now() + 300;
      scrollShorts(dy > 0 ? 1 : -1);
    }
  };

  const onPipPointerCancel = () => {
    dragStart = null;
  };

  const onPipTouchStart = (event) => {
    if (!pipActive || !isShortsPage() || !event.touches || event.touches.length !== 1) return;
    touchStartY = event.touches[0].clientY;
  };

  const onPipTouchEnd = (event) => {
    if (!pipActive || !isShortsPage() || touchStartY === null) return;
    const endY = event.changedTouches && event.changedTouches[0] ? event.changedTouches[0].clientY : touchStartY;
    const dy = touchStartY - endY;
    touchStartY = null;
    if (Math.abs(dy) >= 35) {
      suppressClickUntil = Date.now() + 300;
      scrollShorts(dy > 0 ? 1 : -1);
    }
  };

  const onPipKeyDown = (event) => {
    if (!pipActive || !event.isTrusted) return;
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const t = event.target;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault();
      event.stopPropagation();
      window.__yipPipKey(event.key);
    } else if (isShortsPage() && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
      event.preventDefault();
      event.stopPropagation();
      window.__yipPipKey(event.key);
    } else if (isShortsPage() && (event.key === ' ' || event.code === 'Space')) {
      event.preventDefault();
      event.stopPropagation();
      window.__yipPipKey('Space');
    }
  };

  const onPipVideoClick = (event) => {
    if (!pipActive || !isShortsPage()) return;
    if (Date.now() < suppressClickUntil) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    const target = event.target;
    if (target && target.closest && target.closest('#yip-edge-layer')) return;
    window.__yipPipKey('Space');
  };

  const installPipUi = () => {
    if (!document.documentElement) return;
    ensureResizePinListener();
    const style = document.getElementById(PIP_STYLE_ID);

    if (!pipActive) {
      clearPipResizeTimers();
      if (pipSyncTimer) {
        clearInterval(pipSyncTimer);
        pipSyncTimer = null;
      }
      document.documentElement.classList.remove('yip-pip', 'yip-pip-shorts', 'yip-pip-watch');
      clearPipMarkers();
      if (style) style.remove();
      if (wheelUnlockTimer) {
        clearTimeout(wheelUnlockTimer);
        wheelUnlockTimer = null;
      }
      wheelGestureLocked = false;
      wheelAccum = 0;
      dragStart = null;
      touchStartY = null;
      window.removeEventListener('wheel', onPipWheel, true);
      window.removeEventListener('pointerdown', onPipPointerDown, true);
      window.removeEventListener('pointerup', onPipPointerUp, true);
      window.removeEventListener('pointercancel', onPipPointerCancel, true);
      window.removeEventListener('touchstart', onPipTouchStart, true);
      window.removeEventListener('touchend', onPipTouchEnd, true);
      window.removeEventListener('keydown', onPipKeyDown, true);
      document.removeEventListener('click', onPipVideoClick, true);
      return;
    }

    if (!style) ensureStyle(PIP_STYLE_ID, PIP_CSS);
    syncPipDom();
    if (!pipSyncTimer) {
      pipSyncTimer = setInterval(() => {
        if (!pipActive) return;
        syncPipDom();
        reportAspect();
      }, 350);
    }
    window.addEventListener('wheel', onPipWheel, { passive: false, capture: true });
    window.addEventListener('pointerdown', onPipPointerDown, true);
    window.addEventListener('pointerup', onPipPointerUp, true);
    window.addEventListener('pointercancel', onPipPointerCancel, true);
    window.addEventListener('touchstart', onPipTouchStart, { passive: true, capture: true });
    window.addEventListener('touchend', onPipTouchEnd, { passive: true, capture: true });
    window.addEventListener('keydown', onPipKeyDown, true);
    document.addEventListener('click', onPipVideoClick, true);
  };

  const triggerPlayerResize = () => {
    try {
      if (!isShortsPage()) {
        window.scrollTo(0, 0);
        if (document.documentElement) document.documentElement.scrollTop = 0;
        if (document.body) document.body.scrollTop = 0;
      }
      const mp = document.getElementById('movie_player');
      if (mp && typeof mp.setSize === 'function') {
        try { mp.setSize(); } catch (e) {}
      }
      window.dispatchEvent(new Event('resize'));
    } catch (e) {}
  };

  window.__yipPrevVideo = () => {
    if (isShortsPage()) {
      scrollShorts(-1);
      return;
    }
    const btn = document.querySelector('.ytp-prev-button:not([aria-disabled="true"])');
    if (btn && (btn.getAttribute('href') || btn.tagName === 'BUTTON')) {
      btn.click();
      return;
    }
    history.back();
  };

  window.__yipNextVideo = () => {
    if (isShortsPage()) {
      scrollShorts(1);
      return;
    }
    const btn = document.querySelector('.ytp-next-button:not([aria-disabled="true"])');
    if (btn && (btn.getAttribute('href') || btn.tagName === 'BUTTON')) {
      btn.click();
      return;
    }
    const next = document.querySelector(
      'a.ytp-next-button[href], yt-lockup-view-model a[href*="/watch?v="], ytd-compact-video-renderer a#thumbnail[href]'
    );
    if (next) {
      next.click();
      return;
    }
    const target = document.getElementById('movie_player') || document;
    target.dispatchEvent(new KeyboardEvent('keydown', {
      key: 'N',
      code: 'KeyN',
      keyCode: 78,
      which: 78,
      shiftKey: true,
      bubbles: true,
      cancelable: true,
    }));
  };

  // Locks the active Shorts slot before native window resize begins.
  window.__yipPreparePip = (entering) => {
    ensureShortsLockStyle();
    ensureResizePinListener();
    if (shortsFinishTimer) {
      clearTimeout(shortsFinishTimer);
      shortsFinishTimer = null;
    }
    if (isShortsPage()) {
      const slot = getActiveShortsSlot() || resolveLockedSlot();
      const liveIdx = getSlotIndex(slot);
      if (liveIdx !== null) {
        lockedSlot = slot;
        lockedSlotIdx = liveIdx;
      }
      const liveId = getShortId();
      if (liveId) lockedVideoId = liveId;
      if (lockedVideoId) lockedPath = location.pathname + location.search + location.hash;
      pinnedSlotIdx = lockedSlotIdx;
      slotPinUntil = Date.now() + PIP_PIN_MS;
      // Isolate the locked slot BEFORE changing yip-pip-shorts or resizing the window.
      markLockedSlotAttr(lockedSlot);
      shortsScrollBlockActive = true;
      document.documentElement.classList.add('yip-pip-locking');
      attachShortsResizeObserver();
      attachScrollPin();
      installShortsLockGuard();
    } else {
      shortsScrollBlockActive = false;
      clearLockedSlotAttrs();
      uninstallShortsLockGuard();
    }
    if (entering) {
      pipActive = true;
      installPipUi();
      syncEdgeLayer();
      try {
        const video = getActiveVideo();
        if (video && video.paused) {
          const p = video.play();
          if (p && typeof p.catch === 'function') p.catch(() => {});
        }
        syncPipDom();
        reportAspect();
      } catch (e) {}
    } else if (!isShortsPage()) {
      // Remove Watch PiP CSS before maximizing so the player never flashes fullscreen.
      pipActive = false;
      installPipUi();
      syncEdgeLayer();
      triggerPlayerResize();
    }
    return {
      slotId: lockedSlotIdx,
      videoId: lockedVideoId,
      href: location.href,
    };
  };

  window.__yipFinishPip = (entering) => {
    clearPipResizeTimers();
    if (!entering) {
      pipActive = false;
      installPipUi();
      syncEdgeLayer();
    } else {
      syncPipDom();
      reportAspect();
    }
    const pinNow = () => {
      if (!isShortsPage()) return;
      if (document.documentElement && document.documentElement.classList.contains('yip-pip-locking')) return;
      alignLockedSlot();
    };
    triggerPlayerResize();
    requestAnimationFrame(() => {
      if (pipActive) syncPipDom();
      triggerPlayerResize();
    });
    for (const delay of [80, 220, 420, 750, 1100]) {
      pipResizeTimers.push(setTimeout(() => {
        if (pipActive) syncPipDom();
        pinNow();
        triggerPlayerResize();
      }, delay));
    }
    if (shortsFinishTimer) clearTimeout(shortsFinishTimer);
    shortsFinishTimer = setTimeout(() => {
      shortsFinishTimer = null;
      slotPinUntil = 0;
      pinnedSlotIdx = null;
      if (isShortsPage()) {
        releaseShortsIsolation();
      } else {
        shortsScrollBlockActive = false;
        clearLockedSlotAttrs();
        uninstallShortsLockGuard();
        if (document.documentElement) {
          document.documentElement.classList.remove('yip-pip-locking', 'yip-pip-postlock');
        }
      }
      detachScrollPin();
      if (!pipActive) detachShortsResizeObserver();
    }, PIP_PIN_MS);
  };

  window.__yipSetPip = (value) => {
    const next = !!value;
    if (next === pipActive) {
      if (pipActive) syncPipDom();
      return;
    }
    window.__yipPreparePip(next);
    window.__yipFinishPip(next);
  };
