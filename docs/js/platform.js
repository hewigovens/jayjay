// Points the nav and hero downloads and install command at the visitor's OS and, on the landing page, preselects that OS's install tab; without scripts the pages offer macOS first.
(function () {
  const platform = (navigator.userAgentData?.platform || navigator.platform || navigator.userAgent).toLowerCase();
  const os = /^win|windows/.test(platform) ? 'windows' : /linux|x11/.test(platform) && !/android|cros/i.test(navigator.userAgent) ? 'linux' : 'macos';
  for (const item of document.querySelectorAll('.hero [data-os]')) item.hidden = item.dataset.os !== os;
  const download = document.querySelector('.nav-dl');
  const mobile = /android|iphone|ipad/i.test(navigator.userAgent) || (os === 'macos' && navigator.maxTouchPoints > 1);
  if (mobile) for (const button of document.querySelectorAll('.hero a[data-os="macos"]')) button.href = download.href;
  if (os !== 'macos') download.href = download.dataset.install;

  for (const tab of document.querySelectorAll('.os-tabs [role="tab"]')) tab.setAttribute('aria-selected', tab.dataset.os === os);
})();
