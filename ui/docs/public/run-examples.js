// Lets readers run the guide's `curl` examples with their own API key.
//
// The commands in the pages are the only description of the examples: this
// reads the method, path and body from them. ../README.md says how a command
// has to look. Without the API's address nothing is added to the page.

const BASE = '/public/v1/';
const STORED_KEY = 'shortas-api-key';

/** The words of a shell command, without quotes. */
function words(command) {
  const found = [];
  let word = null;
  let quote = null;
  for (let i = 0; i < command.length; i++) {
    const c = command[i];
    if (quote) {
      if (c === quote) quote = null;
      else word += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      word ??= '';
    } else if (c === '\\' && command[i + 1] === '\n') {
      i++;
    } else if (/\s/.test(c)) {
      if (word !== null) found.push(word);
      word = null;
      if (c === '\n') break;
    } else {
      word = (word ?? '') + c;
    }
  }
  if (quote) return null;
  if (word !== null) found.push(word);
  return found;
}

/** Whether a code block holds a command for the public API. */
export const isExample = (code) => /^\s*curl\b/m.test(code) && code.includes(`$SHORTAS_API${BASE}`);

/** Method, path and body of such a command, or null if it can't be run here. */
export function readExample(code) {
  const start = code.search(/^curl\s/m);
  const [, ...rest] = (start >= 0 && words(code.slice(start))) || [];
  const example = { method: null, path: null, body: null };
  let hasKey = false;
  while (rest.length) {
    const word = rest.shift();
    if (word === '-X') {
      example.method = rest.shift();
    } else if (word === '-d') {
      example.body = rest.shift();
    } else if (word === '-H') {
      const header = rest.shift();
      if (header === 'Authorization: Bearer $SHORTAS_KEY') hasKey = true;
      else if (header !== 'Content-Type: application/json') return null;
    } else if (word.startsWith(`$SHORTAS_API${BASE}`) && !example.path) {
      example.path = word.slice('$SHORTAS_API'.length);
    } else {
      return null;
    }
  }
  if (!hasKey || !example.path) return null;
  example.method ??= example.body === null ? 'GET' : 'POST';
  if (!['GET', 'POST', 'PATCH', 'DELETE'].includes(example.method)) return null;
  if (example.body !== null && parsed(example.body) === undefined) return null;
  return example;
}

function parsed(json) {
  try {
    return JSON.parse(json);
  } catch {
    return undefined;
  }
}

/** The address of a request, or null if it isn't one of the public API. */
export function address(api, path) {
  try {
    const url = new URL(api + path.trim());
    const base = new URL(api + BASE);
    const inside = url.origin === base.origin && url.pathname.startsWith(base.pathname);
    return inside && !url.username && !url.password ? url.href : null;
  } catch {
    return null;
  }
}

const PLACEHOLDERS = {
  $ROUTE_ID: { text: 'the ID of one of your links', link: ['/api/routes/#get-publicv1routes', 'List your links'] },
  $CONVERSION_ID: {
    text: 'the ID of one of your conversions',
    link: ['/api/conversions/#get-publicv1conversions', 'List your conversions'],
  },
};
const DOMAIN = {
  text: 'a domain you can use',
  link: ['/api/workspace/#get-publicv1domains', 'List your domains'],
};

/** The first `domain` in a body that is only an example. */
function exampleDomain(value) {
  if (value === null || typeof value !== 'object') return null;
  for (const [name, inner] of Object.entries(value)) {
    if (name === 'domain' && typeof inner === 'string' && /^([^.]+\.)*example\.com$/i.test(inner)) return inner;
    const found = exampleDomain(inner);
    if (found) return found;
  }
  return null;
}

/** What keeps a request from being sent: a text and maybe a link, or null. */
export function problem(api, key, { path, body }) {
  const placeholder = path.match(/\$\w+/)?.[0] ?? body?.match(/\$[A-Z]+_ID\b/)?.[0];
  if (placeholder) {
    const { text, link } = PLACEHOLDERS[placeholder] ?? { text: 'your own value' };
    return { text: `Replace ${placeholder} with ${text}.`, link };
  }
  if (!address(api, path)) return { text: `The path has to begin with ${BASE} and stay below it.` };
  if (body !== null) {
    const value = parsed(body);
    if (value === undefined) return { text: 'The body is not valid JSON.' };
    const domain = exampleDomain(value);
    if (domain) return { text: `Replace ${domain} with ${DOMAIN.text}.`, link: DOMAIN.link };
  }
  if (!key) return { text: 'Enter your API key first.', link: ['#api-key', 'Go to the key'] };
  if (!/^[\x21-\x7e]+$/.test(key)) return { text: 'The API key has characters that no key has.' };
  return null;
}

/** Sends a request and returns what to show: a status line and the answer. */
export async function send(api, key, { method, path, body }, fetch = globalThis.fetch) {
  let status;
  try {
    const answer = await fetch(address(api, path), {
      method,
      body: body ?? undefined,
      headers: {
        Authorization: `Bearer ${key}`,
        ...(body !== null && { 'Content-Type': 'application/json' }),
      },
      // Only the key counts, and it must not follow a redirect elsewhere.
      credentials: 'omit',
      redirect: 'error',
      cache: 'no-store',
      signal: AbortSignal.timeout(30_000),
    });
    status = `Status ${answer.status}`;
    const wait = answer.headers.get('Retry-After');
    if (answer.status === 429 && wait) status += `. Try again in ${wait} s.`;
    const text = await answer.text();
    const json = parsed(text);
    return { ok: answer.ok, status, text: json === undefined ? text : JSON.stringify(json, null, 2) };
  } catch {
    const unsure = method === 'GET' ? '' : ' Check whether the change was made before you repeat it.';
    return { ok: false, status: `No complete answer from the API. Try again later.${unsure}`, text: '' };
  }
}

// The page ------------------------------------------------------------------

/** An element with properties, attributes and children. */
function element(name, { attributes = {}, ...properties } = {}, ...children) {
  const made = Object.assign(document.createElement(name), properties);
  for (const [key, value] of Object.entries(attributes)) made.setAttribute(key, value);
  made.append(...children);
  return made;
}

// Storage can be turned off. Then the key lasts for one page.
const storage = {
  read: () => {
    try { return sessionStorage.getItem(STORED_KEY) ?? ''; } catch { return ''; }
  },
  write: (key) => {
    try {
      if (key) sessionStorage.setItem(STORED_KEY, key);
      else sessionStorage.removeItem(STORED_KEY);
    } catch { /* see above */ }
  },
};

/** The field for the key. Calls `changed` with every new key. */
function keyField(changed) {
  const input = element('input', {
    id: 'api-key',
    type: 'password',
    value: storage.read(),
    attributes: { autocomplete: 'off', spellcheck: 'false', 'aria-describedby': 'api-key-note' },
  });
  const forget = element('button', { type: 'button', textContent: 'Forget key' });
  const update = () => {
    const key = input.value.trim();
    storage.write(key);
    forget.disabled = !key;
    changed(key);
  };
  input.addEventListener('input', update);
  forget.addEventListener('click', () => {
    input.value = '';
    update();
    input.focus();
  });
  const box = element('div', { className: 'run-key not-content' },
    element('label', { htmlFor: 'api-key', textContent: 'API key to run the examples on this page' }),
    element('div', { className: 'run-row' }, input, forget),
    element('p', {
      id: 'api-key-note',
      textContent: 'Examples work with your real workspace and count towards the allowance of your keys. '
        + 'The key stays in this browser tab until you close it.',
    }));
  return { box, update };
}

/** The panel below an example. `show` tells it the key and what is missing. */
function panel(api, example) {
  let key = '';
  let busy = false;
  const path = element('input', {
    type: 'text',
    value: example.path,
    attributes: { 'aria-label': 'Path and parameters', spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off' },
  });
  const body = example.body === null ? null : element('textarea', {
    // Without the indentation it has below `-d`.
    value: example.body.replace(/\n {2}/g, '\n'),
    rows: example.body.split('\n').length,
    attributes: { 'aria-label': 'Body', spellcheck: 'false' },
  });
  const run = element('button', { type: 'button', className: 'run-send', textContent: 'Run' });
  const hint = element('p', { className: 'run-hint' });
  const question = element('p');
  const confirm = element('button', { type: 'button', className: 'run-delete', textContent: 'Delete' });
  const cancel = element('button', { type: 'button', textContent: 'Cancel' });
  const asking = element('div', { className: 'run-confirm', hidden: true, attributes: { role: 'group', 'aria-label': 'Confirm' } },
    question, element('div', { className: 'run-row' }, confirm, cancel));
  const status = element('p', { className: 'run-status', tabIndex: -1, attributes: { role: 'status' } });
  const answer = element('pre', { hidden: true, attributes: { tabindex: '0', 'aria-label': 'Answer' } });

  const request = () => ({ method: example.method, path: path.value, body: body ? body.value : null });

  const refresh = () => {
    asking.hidden = true;
    const found = problem(api, key, request());
    run.disabled = found !== null;
    // Not `disabled`, which would take the focus away from the button.
    run.setAttribute('aria-disabled', String(busy));
    hint.hidden = found === null;
    hint.replaceChildren(...(found ? [found.text] : []));
    if (found?.link) {
      const [href, textContent] = found.link;
      hint.append(' ', element('a', { href, textContent }));
    }
  };

  const sendIt = async () => {
    // Checked again: the key goes nowhere but to the public API.
    if (busy || problem(api, key, request())) return;
    busy = true;
    refresh();
    answer.hidden = true;
    status.className = 'run-status';
    status.textContent = 'Waiting for the answer…';
    const result = await send(api, key, request());
    busy = false;
    refresh();
    status.className = `run-status ${result.ok ? 'run-ok' : 'run-failed'}`;
    status.textContent = result.status;
    // As text, so that markup in an answer stays markup.
    answer.textContent = result.text;
    answer.hidden = !result.text;
  };

  run.addEventListener('click', () => {
    if (busy) return;
    if (example.method !== 'DELETE') {
      sendIt();
      return;
    }
    question.textContent = `Really send DELETE ${path.value}? This can't be undone.`;
    asking.hidden = false;
    cancel.focus();
  });
  confirm.addEventListener('click', () => {
    status.focus();
    sendIt();
  });
  cancel.addEventListener('click', () => {
    asking.hidden = true;
    run.focus();
  });
  path.addEventListener('input', refresh);
  body?.addEventListener('input', refresh);

  const box = element('div', { className: 'run-example not-content', attributes: { role: 'group', 'aria-label': `Run ${example.method} example` } },
    element('div', { className: 'run-row' }, element('span', { className: 'run-method', textContent: example.method }), path, run),
    ...(body ? [body] : []), hint, asking, status, answer);
  return { box, show: (newKey) => { key = newKey; refresh(); } };
}

/** Adds the field for the key and a panel below each example. */
export function start() {
  const api = (window.__APP_ENV__?.REACT_APP_PROXY_API_URL ?? '').replace(/\/+$/, '');
  if (!/^https?:\/\/[^/]/.test(api)) return;
  const panels = [];
  for (const block of document.querySelectorAll('.expressive-code')) {
    // The copy button has the command as it was written, with this for a new line.
    const code = (block.querySelector('[data-code]')?.getAttribute('data-code') ?? '').replaceAll('\u007f', '\n');
    const example = isExample(code) ? readExample(code) : null;
    if (!example) continue;
    const made = panel(api, example);
    block.after(made.box);
    panels.push(made);
  }
  if (!panels.length) return;
  const field = keyField((key) => panels.forEach((made) => made.show(key)));
  document.querySelector('.sl-markdown-content .sl-heading-wrapper').before(field.box);
  field.update();
}

if (typeof document !== 'undefined') start();
