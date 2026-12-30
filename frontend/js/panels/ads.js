(() => {
  'use strict';

  const { MODE_META, el, formatNum, invoke } = window.YipUI;

  window.YipUI.panels.ads = (body, s) => {
    body.appendChild(el('div', 'section-label', 'PROTECTION'));
    const modeCard = el('div', 'card');
    const seg = el('div', 'segmented');
    for (const id of ['off', 'standard', 'aggressive']) {
      const btn = el('button', `seg-btn${s.blockingMode === id ? ' active' : ''}`, MODE_META[id].label);
      btn.addEventListener('click', () => invoke('set_blocking_mode', { mode: id }));
      seg.appendChild(btn);
    }
    modeCard.appendChild(seg);
    body.appendChild(modeCard);
    body.appendChild(el('div', 'caption', MODE_META[s.blockingMode]?.desc || ''));

    body.appendChild(el('div', 'section-label', 'THIS SESSION'));
    const statCard = el('div', 'card card-pad');
    const statRow = el('div', 'stat-row');
    const left = el('div');
    left.appendChild(el('div', 'stat-number', formatNum(s.blocked)));
    left.appendChild(el('div', 'stat-label', 'requests blocked'));
    statRow.appendChild(left);
    statRow.appendChild(el('div', 'mode-badge', MODE_META[s.blockingMode]?.label || s.blockingMode));
    statCard.appendChild(statRow);
    body.appendChild(statCard);

    body.appendChild(el('div', 'section-label', 'ACTIVE LAYERS'));
    const layersCard = el('div', 'card card-pad layer-list');
    const isOn = s.blockingMode !== 'off';
    const isAgg = s.blockingMode === 'aggressive';
    const layers = [
      ['Filter lists (EasyList + uBO)', isOn],
      ['Page ad & promo hiding', isOn],
      ['YouTube ad endpoints', isOn],
      ['Player JSON ad pruning', isOn],
      ['Auto-skip video ads', isOn],
      ['Hardened endpoints & deep JSON', isAgg],
      ['Mute & fast-forward unskippable', isAgg],
      ['Anti-adblock popup dismissal', isAgg],
    ];
    for (const [name, on] of layers) {
      const row = el('div', 'layer-item');
      row.appendChild(el('span', 'name', name));
      row.appendChild(el('span', `state${on ? ' on' : ''}`, on ? 'ON' : 'OFF'));
      layersCard.appendChild(row);
    }
    body.appendChild(layersCard);

    body.appendChild(el('div', 'section-label', 'FILTER LISTS'));
    const filterCard = el('div', 'card');
    const row = el('div', 'row-btn');
    row.style.cursor = 'default';
    const txt = el('div', 'row-text');
    const pct = Math.max(0, Math.min(100, s.filtersPercent || 0));
    txt.appendChild(el('div', 'row-title', s.filtersUpdating ? `Updating filter lists… ${pct}%` : (s.filtersReady ? 'Lists loaded' : 'Starter rules active')));
    txt.appendChild(el('div', 'row-sub', s.filtersStatus || 'Cached for 24 hours'));
    row.appendChild(txt);
    const updateBtn = el('button', 'pill-btn', s.filtersUpdating ? 'Updating…' : 'Update');
    updateBtn.disabled = !!s.filtersUpdating;
    updateBtn.addEventListener('click', () => invoke('refresh_filters'));
    row.appendChild(updateBtn);
    filterCard.appendChild(row);
    if (s.filtersUpdating) {
      const barWrap = el('div', 'inline-progress-wrap');
      const track = el('div', 'progress-track');
      const fill = el('div', `progress-fill${pct > 0 ? '' : ' indeterminate'}`);
      if (pct > 0) fill.style.width = `${pct}%`;
      track.appendChild(fill);
      barWrap.appendChild(track);
      filterCard.appendChild(barWrap);
    }
    body.appendChild(filterCard);
  };
})();
