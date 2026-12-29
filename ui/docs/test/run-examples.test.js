import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { beforeEach, test } from 'node:test';
import { address, isExample, problem, readExample, send, start } from '../public/run-examples.js';

const API = 'https://api.example.com';
const KEY = 'shortas_id_secret';
const dist = new URL('../dist/', import.meta.url);
const pages = readdirSync(dist, { recursive: true }).filter((p) => p.endsWith('.html'));
const html = (page) => readFileSync(new URL(page, dist), 'utf8');

const curl = (first, ...rest) => [`curl ${first} \\`, '  -H "Authorization: Bearer $SHORTAS_KEY"', ...rest].join('\n');

// Reading commands ----------------------------------------------------------

test('a command gives method, path and body', () => {
  assert.deepEqual(readExample(curl('"$SHORTAS_API/public/v1/routes?search=a&page=2"')), {
    method: 'GET', path: '/public/v1/routes?search=a&page=2', body: null,
  });
  const post = `export SHORTAS_KEY="YOUR-KEY"\n\ncurl "$SHORTAS_API/public/v1/routes" \\
  -H "Authorization: Bearer $SHORTAS_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{
    "destination": "https://a.test"
  }'`;
  assert.deepEqual(readExample(post), {
    method: 'POST', path: '/public/v1/routes', body: '{\n    "destination": "https://a.test"\n  }',
  });
  assert.equal(readExample(curl('-X DELETE "$SHORTAS_API/public/v1/routes/$ROUTE_ID"')).method, 'DELETE');
});

test('a command it does not understand gives nothing', () => {
  for (const code of [
    'curl "$SHORTAS_API/public/v1/routes"', // no key
    curl('--json "{}" "$SHORTAS_API/public/v1/routes"'),
    curl('"$SHORTAS_API/api/v1/routes"'),
    curl('-X PUT "$SHORTAS_API/public/v1/routes"'),
    `${curl('"$SHORTAS_API/public/v1/routes"')} \\\n  -d '{ broken }'`,
    `${curl('"$SHORTAS_API/public/v1/routes"')} \\\n  -d '{}`, // quote left open
  ]) {
    assert.equal(readExample(code), null, code);
  }
});

const unescape = (text) => text.replace(/&quot;/g, '"').replace(/&#39;|&#x27;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
const examplesOf = (page) => [...html(page).matchAll(/data-code="([^"]*)"/g)]
  .map(([, code]) => unescape(code).replaceAll('\u007f', '\n'))
  .filter((code) => /^\s*curl\b/m.test(code));

test('every example of the guide can be run, and is a request the guide describes', () => {
  const described = pages.flatMap((page) => [...html(page).matchAll(/<h\d[^>]*>(?:(?!<\/h\d>).)*?<code[^>]*>([A-Z]+) (\/public\/v1[^<]*)<\/code>/gs)])
    .map(([, method, path]) => [method, new RegExp(`^${path.replace(/\{\w+\}/g, '[^/]+')}$`)]);
  assert.equal(described.length, 13);
  const examples = pages.flatMap((page) => examplesOf(page).map((code) => [page, code]));
  assert.ok(examples.length >= 13, `only ${examples.length} examples`);
  for (const [page, code] of examples) {
    assert.ok(isExample(code), `${page}: not a command for the public API:\n${code}`);
    const example = readExample(code);
    assert.ok(example, `${page}: can't be run:\n${code}`);
    const path = example.path.split('?')[0];
    assert.ok(described.some(([method, pattern]) => method === example.method && pattern.test(path)),
      `${page}: no request ${example.method} ${path}`);
  }
});

// What may be sent ----------------------------------------------------------

test('only addresses of the public API are possible', () => {
  assert.equal(address(API, '/public/v1/routes?search=a'), `${API}/public/v1/routes?search=a`);
  assert.equal(address(`${API}/base`, '/public/v1/routes'), `${API}/base/public/v1/routes`);
  for (const path of [
    '', '/', '/public/v1', '/public/v10/routes', '/api/v1/user/me', 'public/v1/routes',
    '/public/v1/../../api/v1/user/me', '/public/v1/%2e%2e/%2E%2E/mcp', '/public/v1/..\\..\\mcp',
    '//evil.test/public/v1/routes', 'https://evil.test/public/v1/routes', '\\\\evil.test/public/v1/',
    '@evil.test/public/v1/routes', '.evil.test/public/v1/routes', ':81/public/v1/routes', ':x@evil.test/public/v1/',
  ]) {
    assert.equal(address(API, path), null, path);
    assert.match(problem(API, KEY, { path, body: null }).text, /has to begin with \/public\/v1\//, path);
  }
});

test('placeholders have to be replaced', () => {
  const text = (path, body = null) => problem(API, KEY, { path, body })?.text;
  assert.match(text('/public/v1/routes/$ROUTE_ID'), /Replace \$ROUTE_ID with the ID of one of your links/);
  assert.match(text('/public/v1/conversions/$CONVERSION_ID'), /Replace \$CONVERSION_ID/);
  assert.match(text('/public/v1/routes/$OTHER'), /Replace \$OTHER/);
  const body = (domain, destination) => JSON.stringify({ routes: [{ destination, domain }] });
  assert.match(text('/public/v1/routes/bulk', body('go.example.com', 'https://a.test')), /Replace go\.example\.com with a domain/);
  assert.match(text('/public/v1/routes/bulk', body('example.com', 'https://a.test')), /Replace example\.com/);
  assert.equal(text('/public/v1/routes/bulk', body('go.a.test', 'https://go.example.com/$5')), undefined);
  assert.equal(text('/public/v1/routes/bulk', body('notexample.com', 'https://a.test')), undefined);
});

test('the pages that hints lead to exist', () => {
  const links = [['$ROUTE_ID'], ['$CONVERSION_ID'], ['x', '{"domain":"example.com"}']]
    .map(([id, body = null]) => problem(API, KEY, { path: `/public/v1/${id}`, body }).link[0]);
  for (const link of links) {
    const [path, id] = link.split('#');
    assert.ok(html(`${path.slice(1)}index.html`).includes(`id="${id}"`), link);
  }
});

test('invalid JSON and unusable keys are named', () => {
  const path = '/public/v1/routes';
  assert.match(problem(API, KEY, { path, body: '{ "a: 1 }' }).text, /not valid JSON/);
  assert.match(problem(API, '', { path, body: null }).text, /Enter your API key/);
  assert.match(problem(API, 'kéy', { path, body: null }).text, /characters/);
  assert.equal(problem(API, KEY, { path, body: '{}' }), null);
});

test('a request carries the key, no cookies, and follows no redirect', async () => {
  let sent;
  const fetch = async (url, options) => {
    sent = { url, ...options };
    return new Response('{"a":1}', { status: 201 });
  };
  const answer = await send(API, KEY, { method: 'POST', path: '/public/v1/routes', body: '{}' }, fetch);
  assert.deepEqual(answer, { ok: true, status: 'Status 201', text: '{\n  "a": 1\n}' });
  assert.equal(sent.url, `${API}/public/v1/routes`);
  assert.deepEqual([sent.method, sent.body, sent.credentials, sent.redirect], ['POST', '{}', 'omit', 'error']);
  assert.deepEqual(sent.headers, { Authorization: `Bearer ${KEY}`, 'Content-Type': 'application/json' });
});

test('refusals and missing answers are shown', async () => {
  const get = { method: 'GET', path: '/public/v1/routes', body: null };
  const limited = async () => new Response('{}', { status: 429, headers: { 'Retry-After': '3' } });
  assert.match((await send(API, KEY, get, limited)).status, /Status 429\. Try again in 3 s/);
  const empty = async () => new Response(null, { status: 204 });
  assert.deepEqual(await send(API, KEY, get, empty), { ok: true, status: 'Status 204', text: '' });
  const down = async () => { throw new TypeError('Failed to fetch'); };
  assert.match((await send(API, KEY, get, down)).status, /No complete answer.*Try again later\.$/);
  assert.match((await send(API, KEY, { ...get, method: 'DELETE' }, down)).status, /Check whether the change was made/);
});

// The page ------------------------------------------------------------------

/** As much of an element as the script uses. It has no innerHTML on purpose. */
class Element {
  constructor(name) { Object.assign(this, { name, attributes: {}, children: [], listeners: {}, hidden: false, value: '' }); }
  setAttribute(key, value) { this.attributes[key] = value; }
  getAttribute(key) { return this.attributes[key] ?? null; }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  addEventListener(type, listener) { this.listeners[type] = listener; }
  focus() { document.focused = this; }
  click() { if (!this.disabled) return this.listeners.click(); }
  enter(value) { this.value = value; this.listeners.input(); }
  get text() { return this.textContent ?? this.children.map((c) => c.text ?? c).join(''); }
  all(test) { return [...(test(this) ? [this] : []), ...this.children.flatMap((c) => (c.all ? c.all(test) : []))]; }
  one(test) { const found = this.all(test); assert.equal(found.length, 1); return found[0]; }
}

/** Opens a page with these commands, as start() sees it. */
function open(commands, env = { REACT_APP_PROXY_API_URL: `${API}/` }) {
  const page = { panels: [], key: null };
  const blocks = commands.map((command) => ({
    querySelector: () => ({ getAttribute: () => command.replaceAll('\n', '\u007f') }),
    after: (box) => page.panels.push(box),
  }));
  globalThis.window = { __APP_ENV__: env };
  globalThis.document = {
    createElement: (name) => new Element(name),
    querySelectorAll: () => blocks,
    querySelector: () => ({ before: (box) => { page.key = box; } }),
  };
  start();
  return page;
}
const button = (box, label) => box.one((e) => e.name === 'button' && e.textContent === label);
const field = (box, name = 'input') => box.one((e) => e.name === name);
const settled = () => new Promise((done) => { setTimeout(done, 5); });

let requests;
let respond;
beforeEach(() => {
  const stored = new Map();
  globalThis.sessionStorage = {
    getItem: (k) => stored.get(k) ?? null, setItem: (k, v) => stored.set(k, v), removeItem: (k) => stored.delete(k),
  };
  requests = [];
  respond = () => new Response('{}');
  globalThis.fetch = async (url, options) => { requests.push([options.method, url]); return respond(); };
});

const LIST = curl('"$SHORTAS_API/public/v1/routes"');
const REMOVE = curl('-X DELETE "$SHORTAS_API/public/v1/routes/$ROUTE_ID"');

test('nothing is added without an address, or on a page without examples', () => {
  for (const env of [null, {}, { REACT_APP_PROXY_API_URL: 'javascript:alert(1)' }]) {
    const page = open([LIST], env);
    assert.deepEqual([page.panels.length, page.key], [0, null]);
  }
  assert.equal(open(['{ "a": 1 }']).key, null);
});

test('the key lasts for the next page and can be forgotten', () => {
  const first = open([LIST]);
  assert.equal(button(first.panels[0], 'Run').disabled, true);
  field(first.key).enter(` ${KEY} `);
  assert.equal(button(first.panels[0], 'Run').disabled, false);

  const next = open([LIST]);
  assert.deepEqual([field(next.key).value, button(next.panels[0], 'Run').disabled], [KEY, false]);
  button(next.key, 'Forget key').click();
  assert.deepEqual([field(next.key).value, button(next.panels[0], 'Run').disabled], ['', true]);
  assert.equal(button(open([LIST]).panels[0], 'Run').disabled, true);
});

test('an edited example is sent, once at a time, and its answer shown as text', async () => {
  const page = open([LIST]);
  field(page.key).enter(KEY);
  const [box] = page.panels;
  field(box).enter('/public/v1/routes?search=summer');
  respond = () => new Response('<img src=x onerror=alert(1)>', { status: 502 });
  button(box, 'Run').click();
  button(box, 'Run').click();
  await settled();
  assert.deepEqual(requests, [['GET', `${API}/public/v1/routes?search=summer`]]);
  assert.equal(field(box, 'pre').textContent, '<img src=x onerror=alert(1)>');
  assert.ok(box.text.includes('Status 502'));
  button(box, 'Run').click();
  await settled();
  assert.equal(requests.length, 2);
});

test('deleting asks first', async () => {
  const page = open([REMOVE]);
  field(page.key).enter(KEY);
  const [box] = page.panels;
  assert.equal(button(box, 'Run').disabled, true);
  field(box).enter('/public/v1/routes/7');
  const asking = box.one((e) => e.className === 'run-confirm');

  button(box, 'Run').click();
  assert.deepEqual([asking.hidden, document.focused], [false, button(box, 'Cancel')]);
  assert.match(asking.text, /DELETE \/public\/v1\/routes\/7/);
  button(box, 'Cancel').click();
  assert.equal(asking.hidden, true);

  // A changed path was not what the question was about.
  button(box, 'Run').click();
  field(box).enter('/public/v1/routes/8');
  assert.equal(asking.hidden, true);
  await settled();
  assert.deepEqual(requests, []);

  button(box, 'Run').click();
  button(box, 'Delete').click();
  await settled();
  assert.deepEqual(requests, [['DELETE', `${API}/public/v1/routes/8`]]);
});
