(() => {
  'use strict';

  const UI = window.YipUI;
  const { $, VIEW, el, fileName, invoke, listen, applyTheme } = UI;

  let lastPanelKey = '';
  let lastDrawerSignature = '';
  let lastToastText = '';

  const drawerSignature = (s) => {
    if (!s.panel) return '';
    if (s.panel === 'ads') {
      return JSON.stringify([s.panel, s.blockingMode, s.blocked, s.filtersReady, s.filtersUpdating, s.filtersPercent, s.filtersStatus]);
    }
    if (s.panel === 'downloads') {
      return JSON.stringify([s.panel, s.videoId, s.videoTitle, s.videoThumbnail, s.videoSizes, s.sizesLoading, s.autoFetchSizes, s.downloadsActive, s.downloadErrors, s.downloadFolder, s.downloaderAvailable, s.downloaderUpdatedAt, s.downloaderSetup, s.hdAvailable, s.hdSetup, s.history]);
    }
    if (s.panel === 'settings') {
      return JSON.stringify([s.panel, s.themeMode, s.autoPip, s.autoFetchSizes, s.blockingMode, s.downloadFolder, s.downloaderAvailable, s.downloaderUpdatedAt, s.downloaderSetup, s.hdAvailable, s.hdSetup, s.version, UI.confirmClearOpen]);
    }
    if (s.panel === 'external') {
      return JSON.stringify([s.panel, s.externalLinkDisplay]);
    }
    return s.panel;
  };

  const renderDrawerToast = (s) => {
    const toast = $('drawer-toast');
    if (!toast) return;
    const text = s.panel === 'downloads' && s.downloadNotice ? s.downloadNotice : '';
    if (!text) {
      toast.hidden = true;
      toast.textContent = '';
      lastToastText = '';
      return;
    }
    if (text !== lastToastText || toast.hidden) {
      lastToastText = text;
      toast.textContent = text;
      toast.hidden = false;
      toast.classList.remove('pop');
      void toast.offsetWidth;
      toast.classList.add('pop');
    }
  };

  const renderDrawerConfirm = (s) => {
    const overlay = $('drawer-confirm');
    if (!overlay) return;
    if (!UI.activeConfirm || !s || s.panel !== 'downloads' || s.pipActive) {
      overlay.hidden = true;
      overlay.textContent = '';
      return;
    }
    const card = el('div', 'drawer-confirm-card');
    if (UI.activeConfirm.type === 'delete') {
      const targetPath = UI.activeConfirm.path;
      card.appendChild(el('div', 'confirm-title', 'Delete this video from disk?'));
      card.appendChild(el('div', 'row-sub wrap', UI.activeConfirm.name || fileName(targetPath)));
      const acts = el('div', 'confirm-actions');
      const yesBtn = el('button', 'pill-btn sm danger-solid', 'Delete file');
      yesBtn.addEventListener('click', () => {
        UI.activeConfirm = null;
        renderDrawerConfirm(s);
        invoke('delete_downloaded_file', { path: targetPath });
      });
      const noBtn = el('button', 'pill-btn sm', 'Cancel');
      noBtn.addEventListener('click', () => {
        UI.activeConfirm = null;
        renderDrawerConfirm(s);
      });
      acts.appendChild(yesBtn);
      acts.appendChild(noBtn);
      card.appendChild(acts);
    } else if (UI.activeConfirm.type === 'redownload') {
      const qualityId = UI.activeConfirm.qualityId;
      card.appendChild(el('div', 'confirm-title', 'Already downloaded'));
      card.appendChild(el('div', 'row-sub wrap', `${UI.activeConfirm.label} is already saved. Download it again?`));
      const acts = el('div', 'confirm-actions');
      const yesBtn = el('button', 'pill-btn sm primary', 'Download again');
      yesBtn.addEventListener('click', () => {
        UI.activeConfirm = null;
        renderDrawerConfirm(s);
        invoke('start_download', { quality: qualityId });
      });
      const noBtn = el('button', 'pill-btn sm', 'Cancel');
      noBtn.addEventListener('click', () => {
        UI.activeConfirm = null;
        renderDrawerConfirm(s);
      });
      acts.appendChild(yesBtn);
      acts.appendChild(noBtn);
      card.appendChild(acts);
    }
    overlay.replaceChildren(card);
    overlay.hidden = false;
  };

  const renderDrawer = (s) => {
    const drawer = $('drawer');
    if (s.pipActive || !s.panel) {
      drawer.hidden = true;
      lastPanelKey = '';
      lastDrawerSignature = '';
      UI.confirmClearOpen = false;
      UI.activeConfirm = null;
      renderDrawerToast(s);
      renderDrawerConfirm(s);
      return;
    }

    drawer.hidden = false;
    if (lastPanelKey !== s.panel) {
      UI.confirmClearOpen = false;
      UI.activeConfirm = null;
    }
    renderDrawerToast(s);
    renderDrawerConfirm(s);

    const sig = drawerSignature(s);
    if (sig === lastDrawerSignature) return;
    lastDrawerSignature = sig;

    const titles = {
      ads: 'Ad blocking',
      downloads: 'Downloads',
      settings: 'Settings',
      external: 'Leaving YouTube',
    };
    $('drawer-title').textContent = titles[s.panel] || 'Panel';

    const body = $('drawer-body');
    const scrollTop = lastPanelKey === s.panel ? body.scrollTop : 0;
    lastPanelKey = s.panel;

    const frag = document.createDocumentFragment();
    const renderPanel = UI.panels[s.panel];
    if (renderPanel) renderPanel(frag, s);
    body.replaceChildren(frag);
    body.scrollTop = scrollTop;
  };

  UI.requestDrawerRender = () => {
    if (UI.state) renderDrawer(UI.state);
  };
  UI.requestConfirmRender = (s) => renderDrawerConfirm(s || UI.state);

  const render = (nextState) => {
    UI.state = nextState;
    if (VIEW === 'chrome') {
      UI.renderTitleBar(nextState);
    } else {
      applyTheme(nextState.effectiveDark);
      renderDrawer(nextState);
    }
  };

  listen('yip://state', (event) => render(event.payload));
  invoke('get_state').then(render).catch(console.error);
})();
