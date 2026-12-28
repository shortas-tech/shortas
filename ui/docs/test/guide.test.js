import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const file = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

/** Runs env-links.js on one link and returns what the page would show. */
function show(env, name, path) {
  const anchor = {};
  const attributes = { 'data-env-link': name, 'data-env-path': path ?? null };
  const item = { hidden: true, getAttribute: (key) => attributes[key], querySelector: () => anchor };
  vm.runInNewContext(file('public/env-links.js'), {
    window: { __APP_ENV__: env },
    document: { querySelectorAll: (selector) => (selector === '[data-env-link]' ? [item] : []) },
  });
  return item.hidden ? null : anchor.href;
}

test('links show the configured addresses', () => {
  assert.equal(show({ REACT_APP_DASHBOARD_URL: 'https://app.example.com/' }, 'REACT_APP_DASHBOARD_URL'), 'https://app.example.com');
  assert.equal(show({ REACT_APP_PROXY_API_URL: 'https://api.example.com' }, 'REACT_APP_PROXY_API_URL', '/path/'), 'https://api.example.com/path/');
});

test('links stay hidden without a usable address', () => {
  assert.equal(show(undefined, 'REACT_APP_DASHBOARD_URL'), null);
  assert.equal(show({ REACT_APP_DASHBOARD_URL: '' }, 'REACT_APP_DASHBOARD_URL'), null);
  assert.equal(show({ REACT_APP_DASHBOARD_URL: 'javascript:alert(1)' }, 'REACT_APP_DASHBOARD_URL'), null);
});

/** The text of an element that shows an address, after env-links.js ran. */
function text(env) {
  const item = { textContent: 'see the dashboard', getAttribute: () => 'REACT_APP_PROXY_API_URL' };
  vm.runInNewContext(file('public/env-links.js'), {
    window: { __APP_ENV__: env },
    document: { querySelectorAll: (selector) => (selector === '[data-env-text]' ? [item] : []) },
  });
  return item.textContent;
}

test('the address of the API is filled in, or replaced by readable text', () => {
  assert.equal(text({ REACT_APP_PROXY_API_URL: 'https://api.example.com/' }), 'https://api.example.com');
  for (const env of [undefined, { REACT_APP_PROXY_API_URL: '' }, { REACT_APP_PROXY_API_URL: 'javascript:alert(1)' }]) {
    assert.equal(text(env), 'see the dashboard');
  }
  assert.match(file('dist/api/index.html'), /<strong data-env-text="REACT_APP_PROXY_API_URL">see the page API keys in the dashboard</);
});

const pages = readdirSync(new URL('../dist', import.meta.url), { recursive: true }).filter((p) => p.endsWith('.html'));

test('links to the dashboard are in the built pages, hidden until filled in', () => {
  assert.match(file('dist/index.html'), /<p data-env-link="REACT_APP_DASHBOARD_URL" hidden/);
  assert.match(file('dist/api/index.html'), /<p data-env-link="REACT_APP_DASHBOARD_URL" data-env-path="\/api-keys" hidden/);
});

test('no page leads to our own API reference', () => {
  for (const page of pages) {
    assert.doesNotMatch(file(`dist/${page}`), /swagger|openapi|api-doc|\/api\/v1/i, page);
  }
});

test('every page ends with links to the policies, hidden until filled in', () => {
  for (const page of pages.filter((p) => p !== '404.html')) {
    const html = file(`dist/${page}`);
    for (const path of ['/terms/', '/privacy/']) {
      assert.match(html, new RegExp(`<span data-env-link="REACT_APP_LANDING_URL" data-env-path="${path}" hidden`), page);
    }
  }
  assert.equal(show({ REACT_APP_LANDING_URL: 'https://example.com' }, 'REACT_APP_LANDING_URL', '/terms/'), 'https://example.com/terms/');
  assert.equal(show({ REACT_APP_LANDING_URL: '' }, 'REACT_APP_LANDING_URL', '/terms/'), null);
});

test('no page names what customers should not see', () => {
  const unwanted = /github|gitlab|self-host|open.source|docker|hetzner|terraform|keycloak|cognito|clickhouse|postgres|mongo|redis|rabbitmq|fluvio|click-router|admin panel|localhost|shortas\.(work|space|com)/i;
  assert.ok(pages.length > 10);
  for (const page of pages) {
    const found = file(`dist/${page}`).match(unwanted);
    assert.equal(found, null, `${page}: ${found?.[0]}`);
  }
});
