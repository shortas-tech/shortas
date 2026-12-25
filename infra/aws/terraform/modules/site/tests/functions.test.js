// Runs the address functions as CloudFront would. Usage: node --test
const test = require('node:test');
const assert = require('node:assert');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const load = (name) => {
  const handler = new Function(`${readFileSync(join(__dirname, '..', name), 'utf8')}; return handler;`)();
  // The address asked for in the bucket, or where the visitor is sent.
  return (uri) => {
    const result = handler({ request: { method: 'GET', uri, headers: {} } });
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
