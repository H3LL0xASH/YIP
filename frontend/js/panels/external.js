(() => {
  'use strict';

  const { el, invoke } = window.YipUI;

  window.YipUI.panels.external = (body, s) => {
    const badge = el('div', 'warning-badge');
    badge.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 9v4m0 4h.01M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/></svg>';
    body.appendChild(badge);
    body.appendChild(el('div', 'drawer-title', 'This link leaves YouTube'));
    body.appendChild(el('div', 'caption', 'YIP only opens YouTube inside this window. Open this link in your default browser instead?'));

    const linkBox = el('div', 'link-box');
    linkBox.appendChild(el('div', 'k', 'LINK'));
    linkBox.appendChild(el('div', 'v', s.externalLinkDisplay || ''));
    body.appendChild(linkBox);

    body.appendChild(el('div', 'caption', 'Only continue if you trust this address.'));

    const openBtn = el('button', 'wide-btn primary', 'Open in default browser');
    openBtn.style.marginTop = '8px';
    openBtn.addEventListener('click', () => invoke('open_external_link'));
    body.appendChild(openBtn);

    const stayBtn = el('button', 'wide-btn', 'Stay in YIP');
    stayBtn.addEventListener('click', () => invoke('stay_in_app'));
    body.appendChild(stayBtn);
  };
})();
