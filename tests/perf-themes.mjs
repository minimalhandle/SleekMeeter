// How much the mixer UI costs to draw, theme by theme: the real page with the bundled simulator
// (meters moving 30 times a second, like the app), in Edge, with the window in front.
//   node tests/perf-themes.mjs [theme ...] [--motion off,subtle,full] [--secs 8] [--headed]
// For each theme and motion level it reports the browser's CPU use (all of Edge's processes for
// this run: page, GPU and browser, as Task Manager would count them) and the page's own
// main-thread work per second (script, style, layout, paint).
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, mkdirSync } from 'node:fs';
import { resolve, extname } from 'node:path';
import os from 'node:os';

const args = process.argv.slice(2);
const opt = (name, def) => { const i = args.indexOf(name); if (i < 0) return def; const v = args[i + 1]; args.splice(i, 2); return v; };
const flag = (name) => { const i = args.indexOf(name); if (i < 0) return false; args.splice(i, 1); return true; };
const motions = opt('--motion', 'off,full').split(',');
const secs = Number(opt('--secs', '8'));
const headed = flag('--headed');
const themes = args.length ? args : ['graphite', 'halo', 'abyss', 'glass', 'neon', 'oled', 'overclock', 'aero', 'nordic', 'riso', 'transit', 'arcade', 'block', 'bubblegum', 'terminal'];

const root = resolve(process.env.PERF_ROOT || 'src'), profile = resolve('dist/perf-themes', String(Date.now()));
mkdirSync(profile, { recursive: true });
const server = createServer((req, res) => {
  const path = resolve(root, '.' + new URL(req.url, 'http://localhost').pathname);
  if (!path.startsWith(root + '\\')) { res.writeHead(403).end(); return; }
  try {
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.png': 'image/png' };
    res.setHeader('Content-Type', types[extname(path)] || 'application/octet-stream');
    res.end(readFileSync(path));
  } catch { res.writeHead(404).end(); }
});
await new Promise(ok => server.listen(0, '127.0.0.1', ok));
const port = server.address().port;
const edgeArgs = [`--remote-debugging-port=9335`, `--user-data-dir=${profile}`, '--mute-audio', '--window-size=1440,900', '--no-first-run',
  '--disable-renderer-backgrounding', '--disable-background-timer-throttling', '--disable-backgrounding-occluded-windows', 'about:blank'];
if (!headed) edgeArgs.unshift('--headless=new');
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', edgeArgs, { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));

/** CPU seconds used so far by every Edge process of this run. */
function edgeCpu() {
  const needle = profile.replace(/\\/g, '\\\\');
  const ps = `$p = Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like '*${profile.replace(/'/g, "''")}*' };` +
    `$t = 0; foreach ($x in $p) { $g = Get-Process -Id $x.ProcessId -ErrorAction SilentlyContinue; if ($g) { $t += $g.TotalProcessorTime.TotalSeconds } }; $t`;
  void needle;
  return Number(execFileSync('powershell', ['-NoProfile', '-Command', ps], { encoding: 'utf8' }).trim());
}

/** Private memory (MB) of this run's Edge processes: the page and the GPU process. */
function edgeMemory() {
  const ps = `Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like '*${profile.replace(/'/g, "''")}*' } |` +
    ` ForEach-Object { $t = if ($_.CommandLine -match '--type=([\\w-]+)') { $matches[1] } else { 'browser' }; "$t=$([math]::Round($_.PrivatePageCount/1MB))" }`;
  const out = {};
  for (const line of execFileSync('powershell', ['-NoProfile', '-Command', ps], { encoding: 'utf8' }).trim().split(/\r?\n/)) {
    const [t, mb] = line.split('='); out[t] = (out[t] || 0) + Number(mb);
  }
  return out;
}

let socket;
const results = [];
try {
  let target;
  for (let i = 0; i < 80 && !target; i++) {
    try { target = (await (await fetch('http://127.0.0.1:9335/json/list')).json()).find(t => t.type === 'page'); } catch {}
    if (!target) await sleep(100);
  }
  if (!target) throw new Error('Edge did not start');
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise(ok => socket.addEventListener('open', ok, { once: true }));
  let id = 0;
  const pending = new Map();
  socket.addEventListener('message', ({ data }) => {
    const v = JSON.parse(data);
    if (pending.has(v.id)) { const { ok, fail } = pending.get(v.id); pending.delete(v.id); v.error ? fail(new Error(v.error.message)) : ok(v.result); }
  });
  const send = (method, params = {}) => new Promise((ok, fail) => { const n = ++id; pending.set(n, { ok, fail }); socket.send(JSON.stringify({ id: n, method, params })); });
  const run = async expression => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  await send('Runtime.enable'); await send('Page.enable'); await send('Performance.enable');
  // The window counts as in front, so theme effects run (themes.css pauses them otherwise).
  await send('Emulation.setFocusEmulationEnabled', { enabled: true });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await sleep(1500);
  const gpu = await run(`(() => { const g = document.createElement('canvas').getContext('webgl'); const d = g && g.getExtension('WEBGL_debug_renderer_info'); return d ? g.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'no WebGL'; })()`);
  console.log(`Edge ${headed ? 'window' : 'headless'}, ${os.cpus().length} logical CPUs, GPU: ${gpu}`);
  const metric = async () => Object.fromEntries((await send('Performance.getMetrics')).metrics.map(m => [m.name, m.value]));
  for (const theme of themes) {
    for (const motion of motions) {
      await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'${theme}',themeMotion:'${motion}'})); location.reload()`);
      await sleep(2500);
      await run(`document.querySelectorAll('dialog[open]').forEach(d=>d.close()); window.dispatchEvent(new Event('focus')); document.body.classList.remove('is-idle'); const st = document.createElement('style'); st.textContent = ${JSON.stringify(process.env.PERF_CSS || '')}; document.head.append(st); true`);
      await sleep(1500);
      const m0 = await metric(); const c0 = edgeCpu(); const t0 = performance.now();
      await sleep(secs * 1000);
      const m1 = await metric(); const c1 = edgeCpu(); const wall = (performance.now() - t0) / 1000;
      const mem = edgeMemory();
      const per = (k) => ((m1[k] - m0[k]) / wall) * 1000; // ms of work per second
      const r = {
        theme, motion,
        cpuPct: ((c1 - c0) / wall) * 100 / os.cpus().length,
        coresPct: ((c1 - c0) / wall) * 100,
        mainMs: per('TaskDuration'), scriptMs: per('ScriptDuration'), styleMs: per('RecalcStyleDuration'), layoutMs: per('LayoutDuration'),
        gpuMb: mem['gpu-process'] || 0, pageMb: mem.renderer || 0,
      };
      results.push(r);
      console.log(`${theme.padEnd(10)} ${motion.padEnd(6)} Edge CPU ${r.cpuPct.toFixed(2).padStart(5)} % of PC (${r.coresPct.toFixed(1).padStart(5)} % of a core)  page main thread ${r.mainMs.toFixed(0).padStart(4)} ms/s (script ${r.scriptMs.toFixed(0)}, style ${r.styleMs.toFixed(0)}, layout ${r.layoutMs.toFixed(0)})  memory: GPU ${r.gpuMb} MB, page ${r.pageMb} MB`);
    }
  }
} finally {
  try { socket?.close(); } catch {}
  edge.kill();
  server.close();
}
if (process.env.PERF_JSON) console.log(JSON.stringify(results));
