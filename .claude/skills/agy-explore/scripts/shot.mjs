// Full-page screenshots, cut into slices, at desktop and phone widths, plus an overflow check.
// Usage: node shot.mjs <url or file> <output prefix>
// Needs Node 22+ and Chromium or Chrome. Talks to the browser over CDP because
// headless windows cannot be made as narrow as a phone.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [target, prefix] = process.argv.slice(2);
if (!target || !prefix) {
  console.error('Usage: node shot.mjs <url or file> <output prefix>');
  process.exit(2);
}
const url = existsSync(target) ? pathToFileURL(resolve(target)).href : target;
const browser = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome-stable']
  .find((path) => path && existsSync(path));
if (!browser) throw new Error('No Chromium or Chrome found; set CHROME');

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
async function capture(port, [name, width, height]) {
  const tab = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((done, fail) => { ws.onopen = done; ws.onerror = fail; });
  let id = 0;
  const pending = new Map();
  const errors = [];
  let loaded;
  const load = new Promise((done) => { loaded = done; });
  ws.onmessage = ({ data }) => {
    const msg = JSON.parse(data);
    if (msg.id) {
      const { done, fail } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) fail(new Error(msg.error.message)); else done(msg.result);
    } else if (msg.method === 'Page.loadEventFired') loaded();
    else if (msg.method === 'Runtime.exceptionThrown') {
      const e = msg.params.exceptionDetails;
      errors.push(e.exception?.description ?? e.text);
    } else if (msg.method === 'Log.entryAdded' && msg.params.entry.level === 'error') {
      errors.push(`${msg.params.entry.text} ${msg.params.entry.url ?? ''}`);
    }
  };
  const send = (method, params = {}) => new Promise((done, fail) => {
    pending.set(++id, { done, fail });
    ws.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => (await send('Runtime.evaluate', {
    expression, awaitPromise: true, returnByValue: true,
  })).result.value;

  await Promise.all([send('Page.enable'), send('Runtime.enable'), send('Log.enable')]);
  await send('Emulation.setDeviceMetricsOverride', {
    width, height, deviceScaleFactor: 1, mobile: width < 600,
  });
  const nav = await send('Page.navigate', { url });
  if (nav.errorText) throw new Error(`${url}: ${nav.errorText}`);
  await Promise.race([load, sleep(15_000)]);
  // Scroll through once so content revealed on scroll is in the picture.
  await evaluate(`(async () => {
    await document.fonts.ready;
    for (let y = 0; y < document.documentElement.scrollHeight; y += innerHeight / 2) {
      scrollTo({ top: y, behavior: 'instant' });
      await new Promise((r) => setTimeout(r, 60));
    }
    scrollTo({ top: 0, behavior: 'instant' });
    await new Promise((r) => setTimeout(r, 600));
  })()`);
  // Containers that clip overflow hide it from scrollWidth, so list elements too.
  const info = await evaluate(`(() => {
    const w = ${width};
    const wide = [...document.querySelectorAll('body *')].filter((e) => {
      const r = e.getBoundingClientRect();
      return r.width && r.right > w + 1 && !e.closest('[aria-hidden="true"]');
    });
    return {
      height: document.documentElement.scrollHeight,
      scrollWidth: document.documentElement.scrollWidth,
      wide: wide.slice(0, 8).map((e) => e.tagName.toLowerCase() + '.' + (e.getAttribute('class') || '')),
    };
  })()`);
  // Tall pages are cut into slices: one long image is too small to read.
  const slice = width < 600 ? 3_000 : 2_400;
  const files = [];
  for (let y = 0; y < info.height; y += slice) {
    const shot = await send('Page.captureScreenshot', {
      format: 'png', captureBeyondViewport: true,
      clip: { x: 0, y, width, height: Math.min(slice, info.height - y), scale: 1 },
    });
    const file = resolve(`${prefix}-${name}-${files.length + 1}.png`);
    writeFileSync(file, Buffer.from(shot.data, 'base64'));
    files.push(file);
  }
  ws.close();
  return { files, width, ...info, sidewaysScroll: info.scrollWidth > width, errors };
}

// One browser per view: Chrome stalls rendering in background tabs.
async function withBrowser(view) {
  const profile = mkdtempSync(join(tmpdir(), 'shot-'));
  const chrome = spawn(browser, [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
    '--no-first-run', '--hide-scrollbars', 'about:blank',
  ], { stdio: ['ignore', 'ignore', 'pipe'] });
  const exited = new Promise((done) => chrome.once('exit', done));
  let timer;
  try {
    const port = await new Promise((done, fail) => {
      let log = '';
      chrome.stderr.on('data', (chunk) => {
        log += chunk;
        const match = log.match(/DevTools listening on ws:\/\/[^:]+:(\d+)/);
        if (match) done(match[1]);
      });
      chrome.once('exit', () => fail(new Error(`Browser exited: ${log}`)));
    });
    const timeout = new Promise((_, fail) => {
      timer = setTimeout(() => fail(new Error(`${view[0]}: timed out after 45s`)), 45_000);
    });
    return await Promise.race([capture(port, view), timeout]);
  } finally {
    clearTimeout(timer);
    chrome.kill();
    await exited;
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}

const views = [['desktop', 1440, 900], ['phone', 360, 780]];
const results = await Promise.allSettled(views.map(withBrowser));
console.log(JSON.stringify(results.map((r) => r.value ?? { error: r.reason.message }), null, 2));
process.exit(results.every((r) => r.status === 'fulfilled') ? 0 : 1);
