// Takes the guide's pictures of the dashboard from the local stack, with
// example data. See ../README.md for the account it needs.
// Usage: GUIDE_USER=… GUIDE_PASSWORD=… node screenshots/take.mjs [name …]
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const { GUIDE_USER, GUIDE_PASSWORD } = process.env;
if (!GUIDE_USER || !GUIDE_PASSWORD) throw new Error('Set GUIDE_USER and GUIDE_PASSWORD');
const DASHBOARD = 'http://localhost:3000';
const API = 'http://localhost:8090/api/v1';
const CLICKHOUSE = 'http://localhost:8123/?database=shortas&user=default&password=clickhouse';
const OUT = new URL('../src/assets/screens/', import.meta.url).pathname;
const DOMAIN = 'go.example.com';
const only = process.argv.slice(2);

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// --- Browser -------------------------------------------------------------

const chrome = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome-stable']
  .find((path) => path && existsSync(path));
if (!chrome) throw new Error('No Chromium or Chrome found; set CHROME');
const profile = mkdtempSync(join(tmpdir(), 'guide-'));
const PORT = 9391;
const browser = spawn(chrome, ['--headless=new', '--lang=en-US', `--remote-debugging-port=${PORT}`,
  `--user-data-dir=${profile}`, 'about:blank'], { stdio: 'ignore', env: { ...process.env, LANGUAGE: 'en_US' } });

let send, js, token;
async function connect() {
  let tab;
  for (let i = 0; !tab && i < 50; i++) {
    tab = await fetch(`http://127.0.0.1:${PORT}/json/new?about:blank`, { method: 'PUT' })
      .then((r) => r.json()).catch(() => sleep(200));
  }
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((done) => { ws.onopen = done; });
  let id = 0;
  const pending = new Map();
  ws.onmessage = ({ data }) => {
    const msg = JSON.parse(data);
    if (msg.id) { pending.get(msg.id)(msg); pending.delete(msg.id); return; }
    // Leaving a filled form asks whether to drop the changes: yes.
    if (msg.method === 'Page.javascriptDialogOpening') send('Page.handleJavaScriptDialog', { accept: true });
    const auth = msg.params?.headers?.Authorization ?? msg.params?.request?.headers?.Authorization;
    if (auth?.startsWith('Bearer ')) token = auth;
  };
  send = (method, params = {}) => new Promise((done, fail) => {
    pending.set(++id, (m) => (m.error ? fail(new Error(`${method}: ${m.error.message}`)) : done(m.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
  js = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
    return r.result.value;
  };
  await Promise.all(['Page', 'Runtime', 'Network'].map((d) => send(`${d}.enable`)));
}
async function wait(expression) {
  for (let i = 0; i < 40; i++) {
    if (await js(`!!(${expression})`).catch(() => false)) return;
    await sleep(150);
  }
  throw new Error(`Timed out waiting for ${expression}`);
}
const width = (w) => send('Emulation.setDeviceMetricsOverride', { width: w, height: 900, deviceScaleFactor: 2, mobile: false });
const go = async (path) => { await send('Page.navigate', { url: DASHBOARD + path }); await sleep(500); await wait('document.querySelector("main h1")'); await sleep(1800); };
const find = (text, scope = 'button,a,label,[role=option],[role=menuitem]') =>
  `[...document.querySelectorAll('${scope}')].find(e=>e.offsetParent&&(e.innerText.trim()===${JSON.stringify(text)}||e.getAttribute('aria-label')===${JSON.stringify(text)}))`;
const click = async (text, scope) => { await wait(find(text, scope)); await js(`${find(text, scope)}.click()`); await sleep(500); };
const type = async (field, text) => { await js(`(()=>{const e=${field};e.focus();e.select?.()})()`); await send('Input.insertText', { text }); await sleep(100); };

/** Saves the area from the first element to the last one, given as expressions. */
async function shot(name, first, last = first, pad = 16) {
  // The form's Save bar floats over the page; put it back in its place.
  await js(`document.activeElement?.blur();document.querySelectorAll('.form-actions').forEach(e=>{e.style.position='static'})`);
  const box = await js(`(()=>{const r=[${first},${last}].map(e=>e.getBoundingClientRect());
    const x=Math.min(...r.map(r=>r.left)),y=Math.min(...r.map(r=>r.top));
    return {x:x+scrollX,y:y+scrollY,width:Math.max(...r.map(r=>r.right))-x,height:Math.max(...r.map(r=>r.bottom))-y}})()`);
  const clip = { x: Math.max(0, box.x - pad), y: Math.max(0, box.y - pad), width: box.width + 2 * pad, height: box.height + 2 * pad, scale: 1 };
  const { data } = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip });
  writeFileSync(`${OUT}${name}.png`, Buffer.from(data, 'base64'));
  console.log(`${name}.png ${Math.round(clip.width)}x${Math.round(clip.height)}`);
}

// --- Example data --------------------------------------------------------

async function api(method, path, body) {
  const res = await fetch(`${API}/${path}`, { method, headers: { Authorization: token, 'Content-Type': 'application/json' }, body: body && JSON.stringify(body) });
  const text = await res.text();
  if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${text.slice(0, 300)}`);
  return text ? JSON.parse(text) : null;
}
const LINKS = [
  { link: 'spring', dest: 'https://example.com/spring-sale', daily: 46, tags: ['campaign'] },
  { link: 'newsletter', dest: 'https://example.com/newsletter', daily: 27, tags: ['email'] },
  { link: 'app', dest: 'https://example.com/get-the-app', daily: 19, conditions: [
    { dest: 'https://example.com/app/iphone', condition: { os: { eq: 'iOS' } } },
    { dest: 'https://example.com/app/android', condition: { os: { eq: 'Android' } } },
  ] },
  { link: 'catalog', dest: 'https://example.com/catalog.pdf', daily: 11 },
];

// The same numbers on every run.
let seed = 7;
const random = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
const pick = (weighted) => { let r = random() * weighted.reduce((sum, [w]) => sum + w, 0); return weighted.find(([w]) => (r -= w) <= 0)[1]; };
const COUNTRIES = [[34, ['EU', 'DE', 'Berlin']], [21, ['EU', 'AT', 'Vienna']], [16, ['EU', 'FR', 'Paris']], [12, ['EU', 'GB', 'London']], [10, ['NA', 'US', 'New York']], [7, ['EU', 'ES', 'Madrid']]];
const DEVICES = [[40, ['Apple', 'iPhone', 'iOS', 'Mobile Safari']], [24, ['Google', 'Pixel 8', 'Android', 'Chrome Mobile']], [22, ['', 'Other', 'Windows', 'Chrome']], [14, ['Apple', 'Mac', 'Mac OS X', 'Safari']]];
const SOURCES = [[38, ['', '']], [28, ['instagram.com', 'instagram']], [20, ['google.com', '']], [14, ['linkedin.com', '']]];

async function exampleData() {
  const me = await api('GET', 'user/me');
  const workspaces = await api('GET', 'workspaces');
  const workspace = workspaces.find((w) => w.name === 'Marketing')
    ?? await api('POST', 'workspaces', { name: 'Marketing', description: 'Campaign links' });
  const domains = (await api('GET', 'domains')).data;
  const domain = domains.find((d) => d.name === DOMAIN) ?? await api('POST', 'domains', { name: DOMAIN });
  if (!domains.some((d) => d.name === 'links.example.com')) await api('POST', 'domains', { name: 'links.example.com' });
  const existing = (await api('GET', `routes?workspaceId=${workspace.id}&pageSize=100`)).data;
  const rows = [];
  const links = {};
  for (const { daily, ...spec } of LINKS) {
    const route = existing.find((r) => r.link === spec.link) ?? await api('POST', 'routes', {
      link: spec.link, domainId: domain.id, dest: spec.dest, conditions: spec.conditions ?? [],
      properties: { domainId: domain.id, workspaceId: workspace.id, tags: spec.tags ?? [] },
    });
    links[spec.link] = route.id;
    for (let day = 0; day <= 30; day++) {
      const date = new Date(Date.now() - day * 864e5);
      const weekend = [0, 6].includes(date.getUTCDay()) ? 0.6 : 1;
      for (let n = Math.round(daily * weekend * (1.35 - day * 0.017) * (0.8 + random() * 0.4)); n > 0; n--) {
        const created = new Date(date);
        // Mostly between morning and evening.
        created.setUTCHours(Math.min(23, Math.floor(6 + (random() + random()) * 8)), Math.floor(random() * 60), Math.floor(random() * 60));
        if (created > new Date()) continue;
        const [continent, country, location] = pick(COUNTRIES);
        const [brand, family, os, agent] = pick(DEVICES);
        const [referrer, inApp] = pick(SOURCES);
        const unique = random() < 0.7;
        const time = created.toISOString().replace('T', ' ').replace('Z', '');
        const variant = spec.conditions ? { iOS: 'cond-0', Android: 'cond-1' }[os] ?? 'default' : '';
        rows.push({
          id: `guide-${route.id}-${day}-${n}`, owner_id: me.id, creator_id: me.id, route_id: route.id, workspace_id: workspace.id,
          created: time, dest: spec.conditions?.[['cond-0', 'cond-1'].indexOf(variant)]?.dest ?? spec.dest,
          ip: `203.0.113.${Math.floor(random() * 254) + 1}`, continent, country, location,
          os_family: os, os_version: '17', user_agent_family: agent, user_agent_version: '17', device_brand: brand, device_family: family, device_model: family,
          session_first: time, session_clicks: unique ? 1 : 2, is_unique: unique ? 1 : 0, is_bot: random() < 0.05 ? 1 : 0, is_trackable: 0,
          referrer_host: referrer, in_app: inApp, variant,
        });
      }
    }
  }
  // Clicks add up in daily tables that can't take them back, so insert once.
  const count = async () => Number(await (await fetch(`${CLICKHOUSE}&query=${encodeURIComponent(`SELECT count() FROM click_stream WHERE owner_id='${me.id}' AND id LIKE 'guide-%'`)}`)).text());
  if (await count() === 0) {
    const res = await fetch(`${CLICKHOUSE}&query=${encodeURIComponent('INSERT INTO click_stream FORMAT JSONEachRow')}`, { method: 'POST', body: rows.map((r) => JSON.stringify(r)).join('\n') });
    if (!res.ok) throw new Error(await res.text());
  }
  return { workspace, domain, links };
}

// --- Pictures ------------------------------------------------------------

const q = (selector) => `document.querySelector(${JSON.stringify(selector)})`;
/** The ledger section with this heading. */
const section = (title) => `[...document.querySelectorAll('main section')].find(e=>e.querySelector('h2,h3')?.innerText.trim().startsWith(${JSON.stringify(title)}))`;
const openSection = async (title) => {
  const details = `[...document.querySelectorAll('main details')].find(e=>e.querySelector('summary').innerText.includes(${JSON.stringify(title)}))`;
  await wait(details);
  await js(`${details}.open=true`);
  await sleep(500);
};

const PICTURES = {
  async 'new-link'({ domain }) {
    await go('/routes/new');
    // With one verified domain it is already chosen.
    if (await js(`!!${find('Select a domain...')}`)) {
      await click('Select a domain...');
      await click(domain.name);
    }
    await type(q('input[id$="-link"]'), 'summer');
    await type(q('input[id$="-dest"]'), 'https://example.com/summer-sale');
    await shot('new-link', q('main h1'), q('input[id$="-dest"]'), 24);
  },
  async conditions({ links }) {
    await go(`/routes/${links.app}/edit`);
    await openSection('Conditional Routes');
    await js(`document.querySelectorAll('.ce-block button[aria-label="Expand"]').forEach(e=>e.click())`);
    await sleep(500);
    await shot('conditions', '[...document.querySelectorAll(".ce-block")][0]', '[...document.querySelectorAll(".ce-block")].at(-1)', 6);
  },
  async preview({ links }) {
    await go(`/routes/${links.spring}/edit`);
    await openSection('Tags & Options');
    await js(`document.querySelector('input[role=switch]').click()`);
    await sleep(400);
    await type(q('input[id$="-ogTitle"]'), 'Spring sale: everything 20% off');
    await type(q('textarea[id$="-ogDescription"]'), 'Until 31 March, in all our shops and online.');
    await type(q('input[id$="-ogImageUrl"]'), 'https://example.com/spring.png');
    await shot('preview', q('.rf-switches .switch-row'), q('.rf-preview-fields'));
  },
  async 'qr-code'({ links }) {
    await go(`/routes/${links.spring}/qr`);
    await shot('qr-code', q('main > *'));
  },
  async 'domain-records'() {
    await go('/domains');
    await shot('domain-records', '[...document.querySelectorAll("main table")][0]', undefined, 4);
  },
  async statistics({ links }) {
    await go(`/routes/${links.spring}`);
    await shot('statistics', q('main h1'), '[...document.querySelectorAll("main .figure")].at(-1)', 12);
  },
  async plan() {
    await go('/settings');
    await shot('plan', section('Plan'));
  },
};

try {
  await connect();
  await width(1000);
  await send('Page.navigate', { url: DASHBOARD });
  await wait(find('Sign In to Dashboard')); await click('Sign In to Dashboard');
  await wait('document.querySelector("#username")');
  await js(`document.querySelector('#username').value=${JSON.stringify(GUIDE_USER)};document.querySelector('#password').value=${JSON.stringify(GUIDE_PASSWORD)};document.querySelector('[type=submit]').click()`);
  await wait(`location.origin==='${DASHBOARD}'&&document.querySelector('main h1')`);
  for (let i = 0; !token && i < 40; i++) await sleep(200);
  const data = await exampleData();
  await js(`localStorage.setItem('theme','light');localStorage.setItem('shortas.currentWorkspaceId','${data.workspace.id}')`);
  for (const [name, take] of Object.entries(PICTURES)) {
    if (only.length && !only.includes(name)) continue;
    await width(1000);
    await take(data).catch((e) => { console.error(name, e.message); process.exitCode = 1; });
  }
} finally {
  browser.kill();
  await sleep(300);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
