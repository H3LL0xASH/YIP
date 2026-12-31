(() => {
  'use strict';

  const tauri = window.__TAURI__;
  const invoke = (cmd, args) => tauri.core.invoke(cmd, args || {});
  const listen = (event, handler) => tauri.event.listen(event, handler);
  const $ = (id) => document.getElementById(id);
  const VIEW = new URLSearchParams(location.search).get('view') === 'drawer' ? 'drawer' : 'chrome';
  document.documentElement.dataset.view = VIEW;

  const QUALITIES = [
    { id: 'best', label: 'Best available', detail: 'highest quality' },
    { id: 'p1080', label: '1080p', detail: 'Full HD' },
    { id: 'p720', label: '720p', detail: 'HD' },
    { id: 'p480', label: '480p', detail: 'smaller file' },
    { id: 'audio', label: 'Audio only', detail: 'audio file' },
  ];

  const MODE_META = {
    off: {
      label: 'Off',
      desc: 'Ad blocking and skipping are paused.',
    },
    standard: {
      label: 'Standard',
      desc: 'Blocks ads and auto-skips video ads.',
    },
    aggressive: {
      label: 'Aggressive',
      desc: 'Stronger blocking and fast-forwards unskippable ads.',
    },
  };

  const el = (tag, className, text) => {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  };

  const compactCount = (n) => {
    if (!n || n < 1000) return String(n || 0);
    if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0).replace(/\.0$/, '')}k`;
    return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`;
  };

  const formatNum = (n) => Number(n || 0).toLocaleString();

  const fileName = (path) => {
    const parts = String(path || '').split(/[\\/]/);
    return parts[parts.length - 1] || String(path || '');
  };

  const parentName = (path) => {
    const parts = String(path || '').split(/[\\/]/).filter(Boolean);
    return parts.length >= 2 ? parts[parts.length - 2] : '';
  };

  const formatLastUpdated = (epochSec) => {
    if (!epochSec) return '';
    const diff = Math.max(0, Math.floor(Date.now() / 1000) - epochSec);
    if (diff < 60) return 'just now';
    if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
    const d = new Date(epochSec * 1000);
    return d.toLocaleString(undefined, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });
  };

  const applyTheme = (dark) => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    $('icon-sun').toggleAttribute('hidden', !dark);
    $('icon-moon').toggleAttribute('hidden', dark);
    $('btn-theme').title = dark ? 'Switch to light theme' : 'Switch to dark theme';
  };

  const makeThumbBox = (url, boxClass, fallbackText) => {
    const box = el('div', boxClass);
    if (url) {
      const img = document.createElement('img');
      img.src = url;
      img.alt = '';
      img.loading = 'lazy';
      img.addEventListener('error', () => {
        img.remove();
        box.textContent = fallbackText;
      }, { once: true });
      box.appendChild(img);
    } else {
      box.textContent = fallbackText;
    }
    return box;
  };

  window.YipUI = {
    tauri,
    invoke,
    listen,
    $,
    VIEW,
    QUALITIES,
    MODE_META,
    el,
    compactCount,
    formatNum,
    fileName,
    parentName,
    formatLastUpdated,
    applyTheme,
    makeThumbBox,
    panels: {},
    state: null,
    confirmClearOpen: false,
    activeConfirm: null,
    requestDrawerRender: () => {},
    requestConfirmRender: () => {},
  };
})();
