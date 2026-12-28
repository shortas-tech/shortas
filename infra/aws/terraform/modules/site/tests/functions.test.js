// Runs the address functions as CloudFront would. Usage: node --test
const test = require('node:test');
const assert = require('node:assert');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const load = (name) => {
  const handler = new Function(`${readFileSync(join(__dirname, '..', name), 'utf8')}; return handler;`)();
  // The address asked for in the bucket, or where the visitor is sent.
  return (uri, host = 'example.com', querystring = {}) => {
    const result = handler({ request: { method: 'GET', uri, querystring, headers: { host: { value: host } } } });
    return result.statusCode ? `${result.statusCode} ${result.headers.location.value}` : result.uri;
  };
};

test('an app answers every page with its index.html', () => {
  const app = load('app.js');
  for (const uri of ['/', '/routes', '/routes/1', '/routes/']) assert.equal(app(uri), '/index.html');
  for (const uri of ['/static/js/main.1a2b.js', '/favicon.ico']) assert.equal(app(uri), uri);
});

test('a site of pages answers each address with its own file', () => {
  const pages = load('pages.js');
  assert.equal(pages('/'), '/index.html');
  assert.equal(pages('/domains/'), '/domains/index.html');
  assert.equal(pages('/domains'), '301 /domains/');
  // Unknown ones stay what they are, so the bucket has no such file.
  assert.equal(pages('/no/such/page/'), '/no/such/page/index.html');
  for (const uri of ['/_astro/page.1a2b.css', '/pagefind/pagefind.js', '/env.js']) assert.equal(pages(uri), uri);
});

test('a missing slash never leads to another site', () => {
  const pages = load('pages.js');
  assert.equal(pages('//example/x'), '301 /example/x/');
  assert.equal(pages('/\\example'), '301 /example/');
});

test('www leads to the same page without it', () => {
  const pages = load('pages.js');
  const www = 'www.example.com';
  assert.equal(pages('/', www), '301 https://example.com/');
  assert.equal(pages('/', www, { utm_source: { value: 'news' } }), '301 https://example.com/?utm_source=news');
  assert.equal(pages('/terms', www), '301 https://example.com/terms/');
  assert.equal(pages('/favicon.svg', www), '301 https://example.com/favicon.svg');
  assert.equal(pages('//example.org', www), '301 https://example.com/example.org');
  assert.equal(pages('//example.org/', www), '301 https://example.com/example.org/');
  const repeated = { a: { value: '1', multiValue: [{ value: '1' }, { value: '2%26' }] }, b: { value: '' } };
  assert.equal(pages('/', www, repeated), '301 https://example.com/?a=1&a=2%26&b');
});

test('other hosts stay, and a missing slash keeps the query', () => {
  const pages = load('pages.js');
  for (const host of ['example.com', 'docs.example.com', 'wwwexample.com']) assert.equal(pages('/', host), '/index.html');
  assert.equal(pages('/terms', 'example.com', { utm_source: { value: 'news' } }), '301 /terms/?utm_source=news');
});
