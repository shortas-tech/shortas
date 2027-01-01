// Signs up a test person in a real browser, through the load balancer, and
// writes the header for the API to <folder>/authorization.
// Usage: sign-up.mjs <address of the load balancer> <folder>
// Emails are read from 127.0.0.1:18025, where rehearse.sh forwards them.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';

const [address, folder] = process.argv.slice(2);
const domain = 'rehearsal.test', port = 19334, mail = 'http://127.0.0.1:18025/api/v1/';
const email = `person${Date.now()}@${domain}`, password = 'Correct-horse-9';
const sleep = ms => new Promise(next => setTimeout(next, ms));
const profile = mkdtempSync(`${folder}/browser-`);
const browser = spawn(process.env.CHROMIUM ?? 'chromium', ['--headless=new', `--remote-debugging-port=${port}`,
  `--user-data-dir=${profile}`, '--no-first-run', '--ignore-certificate-errors', '--window-size=1300,900',
  `--host-resolver-rules=MAP *.${domain} ${address}, MAP ${domain} ${address}`], { stdio: 'ignore' });
browser.on('error', () => { console.error('Chromium is missing. Set CHROMIUM to its path.'); process.exit(1); });

let code = 1;
try {
  for (let i = 0; i < 50; i++) { try { await fetch(`http://127.0.0.1:${port}/json/version`); break; } catch { await sleep(200); } }
  const tab = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
  const socket = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise(next => { socket.onopen = next; });
  let id = 0, token = '';
  const waiting = new Map();
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) { waiting.get(message.id)(message); return; }
    const headers = message.params?.request?.headers ?? message.params?.headers ?? {};
    const value = headers.Authorization ?? headers.authorization;
    if (message.method?.startsWith('Network.requestWillBeSent') && value?.startsWith('Bearer')) token = value;
  };
  const command = (method, params = {}) => new Promise(next => { waiting.set(++id, next); socket.send(JSON.stringify({ id, method, params })); });
  const page = async expression => (await command('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result?.result?.value;
  const until = async (what, expression) => {
    for (let i = 0; i < 120; i++) { if (await page(expression)) return; await sleep(250); }
    writeFileSync(`${folder}/failed.png`, Buffer.from((await command('Page.captureScreenshot')).result.data, 'base64'));
    throw new Error(`No ${what} at ${await page('location.href')}`);
  };
  for (const part of ['Page', 'Network', 'Runtime']) await command(`${part}.enable`);

  await command('Page.navigate', { url: `https://app.${domain}/` });
  const signIn = `[...document.querySelectorAll('button,a')].find(b => /sign in|log in/i.test(b.innerText))`;
  await until('sign-in page', `!!(document.querySelector('input[name=username]') || ${signIn})`);
  if (!await page(`!!document.querySelector('input[name=username]')`)) await page(`${signIn}.click()`);
  await until('sign-in form', `!!document.querySelector('input[name=username]')`);
  await page(`[...document.querySelectorAll('a')].find(a => /registration/.test(a.href)).click()`);
  await until('registration form', `!!document.querySelector('input[name=firstName]')`);
  const fill = (fields, form) => page(`(() => {
    const fields = ${JSON.stringify(fields)};
    for (const name in fields) { const input = document.querySelector('[name="' + name + '"]'); if (input) { input.value = fields[name]; input.dispatchEvent(new Event('input', { bubbles: true })); } }
    document.querySelector('${form}').form.requestSubmit();
  })()`);
  await fill({ firstName: 'Test', lastName: 'Person', email, password, 'password-confirm': password }, 'input[name=firstName]');

  let link;
  for (let i = 0; i < 60 && !link; i++) {
    const message = (await (await fetch(`${mail}messages`)).json()).messages.find(m => m.To[0].Address === email);
    if (message) link = (await (await fetch(`${mail}message/${message.ID}`)).json()).Text.match(/https:\/\/\S+/)[0];
    else await sleep(500);
  }
  if (!link) throw new Error('The email to confirm the address didn\'t arrive');
  console.log('✓ The email to confirm the address arrived');
  await command('Page.navigate', { url: link });
  await until('next page', `!!document.querySelector('[name=password-new]') || location.host === 'app.${domain}'`);
  if (await page(`!!document.querySelector('[name=password-new]')`)) await fill({ 'password-new': password, 'password-confirm': password }, '[name=password-new]');
  token = '';
  await until('dashboard', `location.host === 'app.${domain}' && document.body.innerText.length > 50`);
  for (let i = 0; i < 60 && !token; i++) await sleep(250);
  if (!token) throw new Error('The dashboard doesn\'t call the API');
  writeFileSync(`${folder}/authorization`, `Authorization: ${token}\n`, { mode: 0o600 });
  console.log('✓ The dashboard is open');
  code = 0;
} catch (error) {
  console.error(`✗ ${error.message}`);
} finally {
  browser.kill();
  await sleep(500);
  rmSync(profile, { recursive: true, force: true });
  process.exit(code);
}
