// Loads Google's tag and records install and JayJay Diff clicks; analytics cookies stay off in the EEA, UK, and Switzerland, and ad storage stays off everywhere.
(function () {
  window.dataLayer = window.dataLayer || [];
  function gtag() { dataLayer.push(arguments); }
  const ads = { ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied' };
  const consentRegions = ['AT', 'BE', 'BG', 'HR', 'CY', 'CZ', 'DK', 'EE', 'FI', 'FR', 'DE', 'GR', 'HU', 'IE', 'IT', 'LV', 'LT', 'LU', 'MT', 'NL', 'PL', 'PT', 'RO', 'SK', 'SI', 'ES', 'SE', 'IS', 'LI', 'NO', 'GB', 'CH'];
  gtag('consent', 'default', { ...ads, analytics_storage: 'granted' });
  gtag('consent', 'default', { ...ads, analytics_storage: 'denied', region: consentRegions });
  gtag('js', new Date());
  const tag = document.createElement('script');
  tag.async = true;
  tag.src = 'https://www.googletagmanager.com/gtm.js?id=GTM-NQHG7QR6';
  document.head.append(tag);

  const installers = {
    brew: /brew install --cask jayjay\b/,
    script: /curl -fsSL https:\/\/jayjay\.hewig\.dev\/install\.sh \| bash/,
    aur: /yay -S jayjay-appimage\b/,
    winget: /winget install hewig\.JayJay\b/,
  };
  const downloads = {
    direct: /^https:\/\/github\.com\/hewigovens\/jayjay\/releases\/download\//,
    github: /^https:\/\/github\.com\/hewigovens\/jayjay\/releases(\/latest)?$/,
    store: /^https:\/\/apps\.microsoft\.com\/detail\/9pjrq1hg25vb/i,
    aur: /^https:\/\/aur\.archlinux\.org\/packages\/jayjay-appimage/,
  };
  const match = (methods, text) => Object.keys(methods).find(method => methods[method].test(text));
  const placement = element => {
    const area = element.closest('section[id], nav, header, footer');
    return area ? area.id || area.localName : 'page';
  };
  const copied = (text, element) => {
    const method = match(installers, text);
    if (method) gtag('event', 'install_copy', { method, placement: placement(element) });
  };

  document.addEventListener('click', event => {
    const link = event.target.closest('a[href]');
    if (!link) return;
    // platform.js points the nav download at the install section on Linux and Windows.
    const method = match(downloads, link.href) || (link.matches('.nav-dl') && 'install_section');
    if (method) gtag('event', 'install_click', { method, placement: placement(link) });
    else if (link.hostname === 'diff.hewig.dev') gtag('event', 'diff_open', { placement: placement(link) });
  });
  document.addEventListener('commandcopied', event => copied(event.detail, event.target));
  document.addEventListener('copy', event => copied(String(getSelection()), event.target));
})();
