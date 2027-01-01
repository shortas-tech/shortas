// Opens one short link 20 times a second until it is stopped, each time over a
// new connection, as visitors do. Then it says what was answered.
// Usage: load.mjs <address of the load balancer> <host> <path>
import http from 'node:http';

const [address, host, path] = process.argv.slice(2);
const started = Date.now();
const seconds = at => ((at - started) / 1000).toFixed(0);
let answered = 0, slowest = 0, open = 0, stopping = false;
const failed = [];

function visit() {
  const at = Date.now();
  let done = false;
  open++;
  const end = problem => {
    if (done) return;
    done = true;
    open--;
    if (problem) failed.push({ at, problem });
    else { answered++; slowest = Math.max(slowest, Date.now() - at); }
  };
  const request = http.get({ host: address, path: '/' + path, agent: false, timeout: 5000,
    headers: { host, 'user-agent': 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0 Safari/537.36' } }, response => {
    response.resume();
    end(response.statusCode === 307 ? null : String(response.statusCode));
  });
  request.on('timeout', () => { request.destroy(); end('no answer in 5 s'); });
  request.on('error', error => end(error.code));
}

const timer = setInterval(visit, 50);
process.on('SIGTERM', async () => {
  if (stopping) return;
  stopping = true;
  clearInterval(timer);
  for (let i = 0; i < 60 && open; i++) await new Promise(next => setTimeout(next, 100));
  console.log(`answered: ${answered}, failed: ${failed.length}, slowest: ${slowest} ms, in ${seconds(Date.now())} s`);
  const kinds = {};
  for (const { problem } of failed) kinds[problem] = (kinds[problem] ?? 0) + 1;
  if (failed.length) console.log(`failures from second ${seconds(failed[0].at)} to ${seconds(failed.at(-1).at)}: ${JSON.stringify(kinds)}`);
  const parts = {};
  for (const { at } of failed) { const from = Math.floor((at - started) / 10000) * 10; parts[from] = (parts[from] ?? 0) + 1; }
  if (failed.length) console.log('of 200 visits in each 10 seconds: ' + Object.entries(parts).map(([from, n]) => `${from} s: ${n}`).join(', '));
  process.exit(0);
});
