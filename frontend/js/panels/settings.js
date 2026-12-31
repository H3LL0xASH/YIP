(() => {
  'use strict';

  const UI = window.YipUI;
  const { MODE_META, el, formatLastUpdated, invoke } = UI;

  const appendInlineProgress = (card, percent) => {
    const barWrap = el('div', 'inline-progress-wrap');
    const track = el('div', 'progress-track');
    const hasPct = percent != null;
    const fill = el('div', `progress-fill${hasPct ? '' : ' indeterminate'}`);
    if (hasPct) fill.style.width = `${Math.max(0, Math.min(100, percent))}%`;
    track.appendChild(fill);
    barWrap.appendChild(track);
    card.appendChild(barWrap);
  };

  UI.panels.settings = (body, s) => {
    body.appendChild(el('div', 'section-label', 'APPEARANCE'));
    const themeCard = el('div', 'card');
    const seg = el('div', 'segmented');
    for (const opt of [
      { id: 'light', label: 'Light' },
      { id: 'dark', label: 'Dark' },
      { id: 'system', label: 'System' },
    ]) {
      const btn = el('button', `seg-btn${s.themeMode === opt.id ? ' active' : ''}`, opt.label);
      btn.addEventListener('click', () => invoke('set_theme_mode', { mode: opt.id }));
      seg.appendChild(btn);
    }
    themeCard.appendChild(seg);
    body.appendChild(themeCard);

    body.appendChild(el('div', 'section-label', 'MINI PLAYER'));
    const pipCard = el('div', 'card');
    const pipSeg = el('div', 'segmented two');
    for (const opt of [
      { id: false, label: 'Off' },
      { id: true, label: 'On' },
    ]) {
      const btn = el('button', `seg-btn${!!s.autoPip === opt.id ? ' active' : ''}`, opt.label);
      btn.addEventListener('click', () => invoke('set_auto_pip', { enabled: opt.id }));
      pipSeg.appendChild(btn);
    }
    pipCard.appendChild(pipSeg);
    body.appendChild(pipCard);
    body.appendChild(el('div', 'caption', 'Auto-switches to mini player when you leave YIP during a video.'));

    body.appendChild(el('div', 'section-label', 'AD BLOCKING'));
    const adsCard = el('div', 'card');
    const adsRow = el('button', 'row-btn');
    const adsTxt = el('div', 'row-text');
    adsTxt.appendChild(el('div', 'row-title', 'Ad blocking'));
    adsRow.appendChild(adsTxt);
    adsRow.appendChild(el('span', 'row-value', MODE_META[s.blockingMode]?.label || s.blockingMode));
    adsRow.addEventListener('click', () => invoke('set_panel', { panel: 'ads' }));
    adsCard.appendChild(adsRow);
    body.appendChild(adsCard);

    body.appendChild(el('div', 'section-label', 'DOWNLOADS'));
    const dlCard = el('div', 'card');

    const folderRow = el('button', 'row-btn');
    const ft = el('div', 'row-text');
    ft.appendChild(el('div', 'row-title', 'Download folder'));
    ft.appendChild(el('div', 'row-sub', s.downloadFolder || ''));
    folderRow.appendChild(ft);
    folderRow.appendChild(el('span', 'pill-btn', 'Change'));
    folderRow.addEventListener('click', () => invoke('choose_download_folder'));
    dlCard.appendChild(folderRow);

    dlCard.appendChild(el('div', 'card-divider'));

    const engineRow = el('div', 'row-btn');
    engineRow.style.cursor = 'default';
    const et = el('div', 'row-text');
    et.appendChild(el('div', 'row-title', 'Downloader engine'));
    const updatedLabel = formatLastUpdated(s.downloaderUpdatedAt);
    const engineSub = s.downloaderSetup?.installing
      ? (s.downloaderSetup.status || 'Updating…')
      : (s.downloaderSetup?.error || (s.downloaderAvailable ? (updatedLabel ? `Updated ${updatedLabel}` : 'Installed') : 'Not installed yet'));
    et.appendChild(el('div', `row-sub${s.downloaderSetup?.error ? ' err' : ''}`, engineSub));
    engineRow.appendChild(et);
    const engineBtn = el(
      'button',
      `pill-btn${s.downloaderAvailable ? '' : ' primary'}`,
      s.downloaderSetup?.installing ? 'Updating…' : (s.downloaderAvailable ? 'Update' : 'Set up')
    );
    engineBtn.disabled = !!s.downloaderSetup?.installing;
    engineBtn.addEventListener('click', () => invoke('install_downloader'));
    engineRow.appendChild(engineBtn);
    dlCard.appendChild(engineRow);
    if (s.downloaderSetup?.installing) {
      appendInlineProgress(dlCard, s.downloaderSetup.percent);
    }

    if (!s.hdAvailable) {
      dlCard.appendChild(el('div', 'card-divider'));
      const hdRow = el('div', 'row-btn');
      hdRow.style.cursor = 'default';
      const ht = el('div', 'row-text');
      ht.appendChild(el('div', 'row-title', 'HD downloads'));
      const hdSub = s.hdSetup?.installing
        ? (s.hdSetup.status || 'Setting up…')
        : (s.hdSetup?.error || 'Optional · for 1080p and above');
      ht.appendChild(el('div', `row-sub${s.hdSetup?.error ? ' err' : ''}`, hdSub));
      hdRow.appendChild(ht);
      if (!s.hdSetup?.installing) {
        const hdBtn = el('button', 'pill-btn primary', s.hdSetup?.error ? 'Retry' : 'Set up');
        hdBtn.addEventListener('click', () => invoke('install_hd'));
        hdRow.appendChild(hdBtn);
      }
      dlCard.appendChild(hdRow);
      if (s.hdSetup?.installing) {
        appendInlineProgress(dlCard, s.hdSetup.percent);
      }
    }

    dlCard.appendChild(el('div', 'card-divider'));

    const autoSizeRow = el('div', 'row-btn');
    autoSizeRow.style.cursor = 'default';
    const ast = el('div', 'row-text');
    ast.appendChild(el('div', 'row-title', 'Auto-fetch quality sizes'));
    ast.appendChild(el('div', 'row-sub wrap', 'Off by default for faster browsing'));
    autoSizeRow.appendChild(ast);
    const autoSeg = el('div', 'segmented two inline-seg');
    for (const opt of [
      { id: false, label: 'Off' },
      { id: true, label: 'On' },
    ]) {
      const btn = el('button', `seg-btn${!!s.autoFetchSizes === opt.id ? ' active' : ''}`, opt.label);
      btn.addEventListener('click', () => invoke('set_auto_fetch_sizes', { enabled: opt.id }));
      autoSeg.appendChild(btn);
    }
    autoSizeRow.appendChild(autoSeg);
    dlCard.appendChild(autoSizeRow);
    body.appendChild(dlCard);

    body.appendChild(el('div', 'section-label', 'SHORTCUTS'));
    const scCard = el('div', 'card card-pad shortcuts');
    const shortcuts = [
      ['Back / Forward', 'Alt+← / Alt+→'],
      ['Reload', 'Ctrl+R / F5'],
      ['Downloads', 'Ctrl+D'],
      ['Settings', 'Ctrl+,'],
      ['Mini player', 'Ctrl+Shift+P'],
      ['Close panel / Exit mini', 'Esc'],
    ];
    for (const [label, keys] of shortcuts) {
      const r = el('div', 'shortcut-row');
      r.appendChild(el('span', '', label));
      r.appendChild(el('span', 'kbd', keys));
      scCard.appendChild(r);
    }
    body.appendChild(scCard);

    body.appendChild(el('div', 'section-label', 'YOUTUBE DATA'));
    const purgeCard = el('div', 'card card-pad');
    if (!UI.confirmClearOpen) {
      const purgeRow = el('div', 'stat-row');
      const pt = el('div', 'row-text');
      pt.appendChild(el('div', 'row-title', 'Clear YouTube data'));
      pt.appendChild(el('div', 'row-sub wrap', 'Delete cookies, login sessions, storage & cache'));
      purgeRow.appendChild(pt);
      const clearBtn = el('button', 'pill-btn danger', 'Clear…');
      clearBtn.addEventListener('click', () => {
        UI.confirmClearOpen = true;
        UI.requestDrawerRender();
      });
      purgeRow.appendChild(clearBtn);
      purgeCard.appendChild(purgeRow);
    } else {
      const warn = el('div', 'error-box');
      warn.appendChild(el('div', 'confirm-title', 'Start a fresh YouTube session?'));
      warn.appendChild(el(
        'div',
        '',
        'This deletes all cookies, sign-in sessions, storage, and cache. Signed-in accounts will be logged out, and signed-out recommendations will reset.'
      ));
      const btnRow = el('div', 'confirm-actions');
      const confirmBtn = el('button', 'pill-btn danger-solid', 'Clear & restart fresh');
      confirmBtn.addEventListener('click', () => {
        UI.confirmClearOpen = false;
        invoke('clear_youtube_data');
      });
      const cancelBtn = el('button', 'pill-btn', 'Cancel');
      cancelBtn.addEventListener('click', () => {
        UI.confirmClearOpen = false;
        UI.requestDrawerRender();
      });
      btnRow.appendChild(confirmBtn);
      btnRow.appendChild(cancelBtn);
      warn.appendChild(btnRow);
      purgeCard.appendChild(warn);
    }
    body.appendChild(purgeCard);

    body.appendChild(el('div', 'section-label', 'ABOUT'));
    const aboutCard = el('div', 'card');
    const top = el('div', 'card-pad');
    const aboutTop = el('div', 'about-top');
    const brandWrap = el('div', 'about-brand-wrap');
    const logoWrap = el('span', 'about-logo-wrap');
    logoWrap.innerHTML = '<svg class="brand-logo about-logo" viewBox="172 172 680 680" aria-hidden="true"><circle cx="512" cy="512" r="340" fill="#ff0000"/><g transform="translate(512 512) scale(1.32) translate(-512 -512)" fill="#ffffff"><path d="M383 379H458L512 491L569 379H641L589 474L411 558L460 521Z"/><path d="M626 474L564 520L544 555V645H480V555L475 546Z"/></g></svg>';
    brandWrap.appendChild(logoWrap);
    brandWrap.appendChild(el('span', 'about-brand', 'YIP'));
    aboutTop.appendChild(brandWrap);
    const verWrap = el('span', 'about-ver');
    verWrap.appendChild(document.createTextNode(`version ${s.version}`));
    verWrap.appendChild(el('sup', 'about-ver-tag', 'alpha'));
    aboutTop.appendChild(verWrap);
    top.appendChild(aboutTop);
    top.appendChild(el('div', 'row-sub wrap', 'Lightweight YouTube desktop app with built-in ad blocking.'));
    aboutCard.appendChild(top);
    aboutCard.appendChild(el('div', 'card-divider'));
    const dataRow = el('button', 'row-btn');
    const dt = el('div', 'row-text');
    dt.appendChild(el('div', 'row-title', 'Open data folder'));
    dt.appendChild(el('div', 'row-sub', 'Cookies, cache, settings, and tools'));
    dataRow.appendChild(dt);
    const folderIcon = el('span', 'row-icon');
    folderIcon.setAttribute('aria-hidden', 'true');
    folderIcon.innerHTML = '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>';
    dataRow.appendChild(folderIcon);
    dataRow.addEventListener('click', () => invoke('open_data_folder'));
    aboutCard.appendChild(dataRow);
    body.appendChild(aboutCard);
  };
})();
