// Which parts of the mixer the browser redraws, and how often: records a few seconds of Edge's
// timeline for one theme and lists the elements behind the most paint time.
//   node tests/perf-paint.mjs <theme> [off|subtle|full] [secs]
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, mkdirSync } from 'node:fs';
import { resolve, extname } from 'node:path';

const [theme = 'oled', motion = 'off', secs = '4', css = ''] = process.argv.slice(2);
const root = resolve('src'), profile = resolve('dist/perf-paint', String(Date.now()));
mkdirSync(profile, { recursive: true });
const server = createServer((req, res) => {
  const path = resolve(root, '.' + new URL(req.url, 'http://localhost').pathname);
  if (!path.startsWith(root + '\\')) { res.writeHead(403).end(); return; }
  try {
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.svg': 'image/svg+xml' };
    res.setHeader('Content-Type', types[extname(path)] || 'application/octet-stream');
    res.end(readFileSync(path));
  } catch { res.writeHead(404).end(); }
});
await new Promise(ok => server.listen(0, '127.0.0.1', ok));
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', '--remote-debugging-port=9336', `--user-data-dir=${profile}`, '--mute-audio', '--window-size=1440,900', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));
let socket;
try {
  let target;
  for (let i = 0; i < 80 && !target; i++) {
    try { target = (await (await fetch('http://127.0.0.1:9336/json/list')).json()).find(t => t.type === 'page'); } catch {}
    if (!target) await sleep(100);
  }
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise(ok => socket.addEventListener('open', ok, { once: true }));
  let id = 0;
  const pending = new Map(), events = [];
  let done;
  socket.addEventListener('message', ({ data }) => {
    const v = JSON.parse(data);
    if (v.method === 'Tracing.dataCollected') events.push(...v.params.value);
    if (v.method === 'Tracing.tracingComplete') done?.();
    if (pending.has(v.id)) { const { ok, fail } = pending.get(v.id); pending.delete(v.id); v.error ? fail(new Error(v.error.message)) : ok(v.result); }
  });
  const send = (method, params = {}) => new Promise((ok, fail) => { const n = ++id; pending.set(n, { ok, fail }); socket.send(JSON.stringify({ id: n, method, params })); });
  const run = async expression => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result.value;
  await send('Runtime.enable'); await send('Page.enable'); await send('DOM.enable');
  await send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/index.html?edition=3` });
  await sleep(1500);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'${theme}',themeMotion:'${motion}'})); location.reload()`);
  await sleep(2500);
  await run(`document.querySelectorAll('dialog[open]').forEach(d=>d.close()); document.body.classList.remove('is-idle'); const st = document.createElement('style'); st.textContent = ${JSON.stringify(css)}; document.head.append(st); true`);
  await sleep(1500);
  await send('Tracing.start', { categories: 'devtools.timeline,disabled-by-default-devtools.timeline', transferMode: 'ReportEvents' });
  await sleep(Number(secs) * 1000);
  const finished = new Promise(ok => { done = ok; });
  await send('Tracing.end');
  await finished;
  // Paint events name the element (DOM node) that was redrawn.
  const by = new Map();
  let total = 0;
  for (const e of events) {
    if (e.name !== 'Paint' || e.ph !== 'X') continue;
    const nodeId = e.args?.data?.nodeId;
    const ms = (e.dur || 0) / 1000;
    total += ms;
    const k = by.get(nodeId) || { n: 0, ms: 0 };
    k.n++; k.ms += ms; by.set(nodeId, k);
  }
  // Every kind of work on the page's main thread, by name.
  const main = events.find(e => e.name === 'thread_name' && e.args?.name === 'CrRendererMain');
  const kinds = new Map();
  for (const e of events) {
    if (e.ph !== 'X' || !main || e.tid !== main.tid || e.pid !== main.pid) continue;
    kinds.set(e.name, (kinds.get(e.name) || 0) + (e.dur || 0) / 1000);
  }
  console.log('Main thread work (ms a second; nested kinds overlap):');
  for (const [name, ms] of [...kinds.entries()].sort((a, b) => b[1] - a[1]).slice(0, 14)) {
    console.log(`  ${(ms / Number(secs)).toFixed(1).padStart(7)}  ${name}`);
  }
  const rows = [...by.entries()].sort((a, b) => b[1].ms - a[1].ms).slice(0, 12);
  const doc = await send('DOM.getDocument', { depth: 0 });
  void doc;
  console.log(`${theme} (${motion}): ${(total / Number(secs)).toFixed(1)} ms of painting a second`);
  for (const [nodeId, k] of rows) {
    let label = `node ${nodeId}`;
    try {
      const { nodeIds } = await send('DOM.pushNodesByBackendIdsToFrontend', { backendNodeIds: [nodeId] });
      const { node } = await send('DOM.describeNode', { nodeId: nodeIds[0] });
      const cls = (node.attributes || []).reduce((a, v, i, arr) => (arr[i - 1] === 'class' ? v : a), '');
      label = `${node.localName || node.nodeName}${cls ? '.' + cls.split(' ').join('.') : ''}`;
    } catch {}
    console.log(`  ${(k.n / Number(secs)).toFixed(0).padStart(4)} paints/s  ${(k.ms / Number(secs)).toFixed(1).padStart(6)} ms/s  ${label}`);
  }
} finally {
  // Close Edge properly, then end anything of it still running (killing only the launcher
  // leaves Edge's other processes behind).
  try { if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' })); } catch {}
  try { socket?.close(); } catch {}
  await new Promise((ok) => setTimeout(ok, 500));
  try { execFileSync('taskkill', ['/PID', String(edge.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
  server.close();
}
