// Shows the links whose address differs per environment. In a page:
//   <p data-env-link="REACT_APP_DASHBOARD_URL" hidden><a>Open the dashboard</a></p>
// `data-env-path` is added to the address. Without a usable address the
// paragraph stays hidden.
(() => {
  const env = window.__APP_ENV__ || {};
  for (const item of document.querySelectorAll('[data-env-link]')) {
    const address = env[item.getAttribute('data-env-link')];
    if (!/^https?:\/\/[^/]/.test(address || '')) continue;
    item.querySelector('a').href =
      address.replace(/\/+$/, '') + (item.getAttribute('data-env-path') || '');
    item.hidden = false;
  }
})();
