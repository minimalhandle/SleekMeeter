// How much the mixer UI costs to draw, theme by theme: the real page with the bundled simulator
// (meters moving 30 times a second, like the app), in Edge, with the window in front.
//   node tests/perf-themes.mjs [theme ...] [--motion off,subtle,full] [--secs 8] [--headed] [--settings]
// --settings measures with the Settings dialog open over the mixer.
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
const withSettings = flag('--settings');
const themes = args.length ? args : ['graphite', 'holo', 'abyss', 'snowfall', 'glass', 'neon', 'outrun', 'oled', 'overclock', 'aero', 'nordic', 'sakura', 'riso', 'clay', 'glitch', 'transit', 'arcade', 'block', 'bricks', 'bubblegum', 'terminal'];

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
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', edgeArgs, { stdio: 'ignore', windowsHide: !headed }); // a hidden window isn't drawn, so --headed shows it
const sleep = ms => new Promise(ok => setTimeout(ok, ms));

/**
 * Every Edge process of this run, by process id: its type, the CPU seconds and graphics-card
 * seconds it has used so far, and its private memory in MB. Processes are found as the
 * spawned Edge and everything it started (by parent id), so a run never picks up another Edge.
 * Graphics-card time is Windows' "GPU Engine" Running Time for 3D engines, counted in 100 ns
 * steps: blurs and other effects run there, so CPU alone doesn't show them.
 */
function snapshot() {
  const ps = `$all = Get-CimInstance Win32_Process -Filter "Name='msedge.exe'";` +
    `$ids = @(${edge.pid}); do { $new = @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object { $_.ProcessId }); $ids += $new } while ($new.Count -gt 0);` +
    `$gpu = @{}; foreach ($s in (Get-Counter '\\GPU Engine(*engtype_3D)\\Running Time' -ErrorAction SilentlyContinue).CounterSamples) {` +
    ` if ($s.InstanceName -match '^pid_(\\d+)_') { $gpu[[int]$matches[1]] += $s.RawValue / 1e7 } };` +
    `$out = @{}; foreach ($x in ($all | Where-Object { $ids -contains $_.ProcessId })) {` +
    ` $p = Get-Process -Id $x.ProcessId -ErrorAction SilentlyContinue; if (-not $p) { continue };` +
    ` $t = if ($x.CommandLine -match '--type=([\\w-]+)') { $matches[1] } else { 'browser' };` +
    ` $out["$($x.ProcessId)"] = @{ type = $t; cpu = $p.TotalProcessorTime.TotalSeconds; gpu = [double]$gpu[[int]$x.ProcessId]; mb = [math]::Round($p.PrivateMemorySize64 / 1MB) } };` +
    `$out | ConvertTo-Json -Compress`;
  const text = execFileSync('powershell', ['-NoProfile', '-Command', ps], { encoding: 'utf8' }).trim();
  return text ? JSON.parse(text) : {};
}

/** CPU and graphics-card seconds used between two snapshots. Compared process by process: a
 *  process that started meanwhile counts from zero, and one that ended can't make it negative. */
function used(before, after) {
  let cpu = 0, gpu = 0;
  for (const [pid, p] of Object.entries(after)) {
    const b = before[pid] || { cpu: 0, gpu: 0 };
    cpu += Math.max(0, p.cpu - b.cpu);
    gpu += Math.max(0, p.gpu - b.gpu);
  }
  return { cpu, gpu };
}

/** Private memory (MB) per process type (the page is "renderer", the GPU process "gpu-process"). */
function memoryByType(snap) {
  const out = {};
  for (const p of Object.values(snap)) out[p.type] = (out[p.type] || 0) + p.mb;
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
      await run(`document.querySelectorAll('dialog[open]').forEach(d=>d.close()); window.dispatchEvent(new Event('focus')); document.body.classList.remove('is-idle'); const st = document.createElement('style'); st.textContent = ${JSON.stringify(process.env.PERF_CSS || '')}; document.head.append(st); ${withSettings ? "openSettings('tools');" : ''} true`);
      await sleep(1500);
      const m0 = await metric(); const s0 = snapshot(); const t0 = performance.now();
      await sleep(secs * 1000);
      const m1 = await metric(); const s1 = snapshot(); const wall = (performance.now() - t0) / 1000;
      const { cpu, gpu: gpuSecs } = used(s0, s1);
      const mem = memoryByType(s1);
      const per = (k) => ((m1[k] - m0[k]) / wall) * 1000; // ms of work per second
      const r = {
        theme, motion,
        cpuPct: (cpu / wall) * 100 / os.cpus().length,
        coresPct: (cpu / wall) * 100,
        gpuBusyPct: (gpuSecs / wall) * 100,
        mainMs: per('TaskDuration'), scriptMs: per('ScriptDuration'), styleMs: per('RecalcStyleDuration'), layoutMs: per('LayoutDuration'),
        gpuMb: mem['gpu-process'] || 0, pageMb: mem.renderer || 0,
      };
      results.push(r);
      console.log(`${theme.padEnd(10)} ${motion.padEnd(6)} Edge CPU ${r.cpuPct.toFixed(2).padStart(5)} % of PC (${r.coresPct.toFixed(1).padStart(5)} % of a core)  graphics card ${r.gpuBusyPct.toFixed(1).padStart(4)} % busy  page main thread ${r.mainMs.toFixed(0).padStart(4)} ms/s (script ${r.scriptMs.toFixed(0)}, style ${r.styleMs.toFixed(0)}, layout ${r.layoutMs.toFixed(0)})  memory: GPU ${r.gpuMb} MB, page ${r.pageMb} MB`);
    }
  }
} finally {
  // Close Edge properly, then end anything of it still running (killing only the launcher
  // leaves Edge's other processes behind).
  try { if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' })); } catch {}
  try { socket?.close(); } catch {}
  await sleep(500);
  try { execFileSync('taskkill', ['/PID', String(edge.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
  server.close();
}
if (process.env.PERF_JSON) console.log(JSON.stringify(results));
