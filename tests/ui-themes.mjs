// Every theme's layout, in the real page with the bundled simulator: no short label wraps onto a
// second line, no text is cut off without "…", nothing spills out of its channel, menu or dialog,
// and no two buttons sit on top of each other. Checked at the smallest window Sleekmeeter allows
// (760 x 520, with the window buttons' space taken from the header, so it takes two rows) and at
// a common size (1280 x 800), across the mixer, mini mode, the header's menus and Settings; and the
// tray panel (both layouts) and the volume overlay at their own window sizes, where nothing may
// reach past the window's edge.
//   node tests/ui-themes.mjs [theme ...]
// A new theme only needs adding to THEMES in src/app/15-start.js: this test reads that list.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, mkdirSync } from 'node:fs';
import { resolve, extname } from 'node:path';
import assert from 'node:assert/strict';

const only = process.argv.slice(2);
const root = resolve('src'), output = resolve('dist/ui-themes', String(Date.now()));
mkdirSync(output, { recursive: true });
const server = createServer((req, res) => {
  const path = resolve(root, '.' + new URL(req.url, 'http://localhost').pathname);
  if (!path.startsWith(root + '\\')) { res.writeHead(403).end(); return; }
  try {
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.woff': 'font/woff', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.png': 'image/png' };
    res.setHeader('Content-Type', types[extname(path)] || 'application/octet-stream');
    res.end(readFileSync(path));
  } catch { res.writeHead(404).end(); }
});
await new Promise(ok => server.listen(0, '127.0.0.1', ok));
const port = server.address().port;
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', '--remote-debugging-port=9336', `--user-data-dir=${output}/profile`, '--mute-audio', '--hide-scrollbars', '--window-size=1280,800', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));

// Runs in the page. Returns the problems it sees in what's on screen now.
function scan(edges) {
  const vis = (e) => { if (!e.isConnected) return false; const r = e.getBoundingClientRect(); if (r.width < 2 || r.height < 2) return false; const s = getComputedStyle(e); return s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0.05; };
  const txt = (e) => (e.innerText || e.textContent || '').trim().replace(/\s+/g, ' ');
  const label = (e) => { const t = txt(e) || e.getAttribute('aria-label') || e.className; const host = e.closest('.strip, .mini-row, .dlg, .menu, .bar, .group-head'); return (host ? (host.classList[0] || host.tagName) + ' › ' : '') + t.slice(0, 32); };
  // The most lines any one run of text takes, so a name over its device name isn't "wrapping".
  const lines = (e) => {
    let most = 0; const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
    for (let n; (n = w.nextNode());) {
      if (!n.textContent.trim()) continue;
      const r = document.createRange(); r.selectNodeContents(n); const tops = new Set();
      for (const q of r.getClientRects()) if (q.width > 1) tops.add(Math.round(q.top / 4));
      most = Math.max(most, tops.size);
    }
    return most;
  };
  const out = [];
  const keys = 'button, select, .route, .tog, .chip, .btn, .keys, [role=button], [role=tab], .bus-tag, .readout, .name, .mini-name, .brand-name, .group-head h2, .dlg-head h2, label';
  for (const e of [...document.querySelectorAll(keys)].filter(vis)) {
    const t = txt(e);
    if (!t) continue;
    const s = getComputedStyle(e);
    // A setting's label beside its box may take two lines (as "Game / Chat button" does).
    if (t.length <= 28 && !e.matches('.field label') && lines(e) > 1) out.push('wraps: ' + label(e));
    if (e.scrollWidth > e.clientWidth + 2 && s.overflowX !== 'visible' && s.textOverflow !== 'ellipsis' && e.clientWidth > 0 && !e.children.length) out.push('cut off: ' + label(e));
    if (edges) { const a = e.getBoundingClientRect(); if (a.right > innerWidth + 1 || a.bottom > innerHeight + 1 || a.left < -1 || a.top < -1) out.push('past the window edge: ' + label(e)); }
    const host = e.parentElement && e.parentElement.closest('.strip, .mini-row, .menu, .settings-body, .settings-nav, .dlg-body, .dlg');
    if (host && vis(host)) {
      const scrolls = /auto|scroll/.test(getComputedStyle(host).overflowY + getComputedStyle(host).overflowX);
      const a = e.getBoundingClientRect(), b = host.getBoundingClientRect();
      if (a.left < b.left - 3 || a.right > b.right + 3 || (!scrolls && (a.bottom > b.bottom + 3 || a.top < b.top - 3))) out.push('outside its ' + host.classList[0] + ': ' + label(e));
    }
  }
  const btns = [...document.querySelectorAll('button, select, .route, .tog')].filter(vis);
  const layer = (x) => x.closest('dialog, .menu, [popover]') || document.body;
  for (let i = 0; i < btns.length; i++) for (let j = i + 1; j < btns.length; j++) {
    const a = btns[i], b = btns[j];
    if (a.contains(b) || b.contains(a) || layer(a) !== layer(b)) continue;
    const p = a.getBoundingClientRect(), q = b.getBoundingClientRect();
    const w = Math.min(p.right, q.right) - Math.max(p.left, q.left), h = Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top);
    if (w > 3 && h > 3) {
      const top = document.elementFromPoint(Math.max(p.left, q.left) + w / 2, Math.max(p.top, q.top) + h / 2);
      if (top && (a.contains(top) || b.contains(top))) out.push('overlap: ' + label(a) + ' ⟷ ' + label(b));
    }
  }
  return [...new Set(out)];
}

// Opens one view in the page (after closing whatever was open). Runs in the page.
async function open(view) {
  const sleep = ms => new Promise(ok => setTimeout(ok, ms));
  const txt = (e) => (e.innerText || e.textContent || '').trim();
  const bar = (name) => [...document.querySelectorAll('.bar button')].find((b) => (b.getAttribute('aria-label') || b.title || txt(b)).startsWith(name));
  document.querySelectorAll('dialog[open]').forEach((d) => d.close());
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  document.body.click();
  if (document.body.classList.contains('is-mini')) bar('Full mixer')?.click();
  await sleep(60);
  const section = async (name) => { bar('Settings')?.click(); await sleep(80); [...document.querySelectorAll('.settings-nav .btn')].find((b) => txt(b) === name)?.click(); };
  const views = {
    mixer: () => {}, mini: () => bar('Mini mode')?.click(), about: () => document.querySelector('button.brand')?.click(),
    more: () => bar('More actions')?.click(), apps: () => bar('App volumes')?.click(), mix: () => bar('Your mix')?.click(),
    outputs: () => bar('Switch between saved output')?.click(), scenes: () => bar('Scenes')?.click(), stream: () => bar('Stream')?.click(),
    appearance: () => section('Appearance & layout'), mixing: () => section('Mixing'), controls: () => section('Controls & remote'), system: () => section('System & backup'),
  };
  await views[view]();
  await sleep(120);
}

const SIZES = [
  { w: 760, h: 520, views: ['mixer', 'mini', 'about', 'more', 'apps', 'mix', 'outputs', 'scenes', 'stream', 'appearance', 'mixing', 'controls', 'system'] },
  { w: 1280, h: 800, views: ['mixer', 'mini', 'about', 'more', 'scenes', 'appearance'] },
];

let socket;
try {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch('http://127.0.0.1:9336/json/list')).json()).find(t => t.type === 'page'); } catch {}
    if (!target) await sleep(100);
  }
  assert(target, 'Headless Edge started');
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise(ok => socket.addEventListener('open', ok, { once: true }));
  let id = 0;
  const pending = new Map(), errors = [];
  socket.addEventListener('message', ({ data }) => {
    const value = JSON.parse(data);
    if (value.method === 'Runtime.exceptionThrown') errors.push(value.params.exceptionDetails.exception?.description || value.params.exceptionDetails.text);
    if (pending.has(value.id)) { const { ok, fail } = pending.get(value.id); pending.delete(value.id); value.error ? fail(value.error) : ok(value.result); }
  });
  const send = (method, params = {}) => new Promise((ok, fail) => { const n = ++id; pending.set(n, { ok, fail }); socket.send(JSON.stringify({ id: n, method, params })); });
  const run = async expression => {
    const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
    return result.result.value;
  };
  await send('Runtime.enable'); await send('Page.enable');
  // ?chrome shows the window buttons, as in the app.
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?chrome` });
  await sleep(1200);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'graphite',themeMotion:'off'})); location.reload()`);
  for (let i = 0; i < 50 && !(await run(`typeof chans !== 'undefined' && chans.some(ch => ch.mixerEl) && document.body.classList.contains('custom-chrome')`).catch(() => false)); i++) await sleep(100);
  await run(`document.fonts.ready.then(() => true)`);
  // No fades, so each check sees the theme it asked for.
  await run(`document.head.append(Object.assign(document.createElement('style'), { textContent: '*,*::before,*::after{transition:none!important;animation:none!important}' })), 1`);
  const themes = only.length ? only : await run(`THEMES.map(t => t[0])`);
  const problems = [];
  for (const { w, h, views } of SIZES) {
    await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
    await sleep(200);
    for (const theme of themes) {
      await run(`settings.theme = ${JSON.stringify(theme)}; applyTheme(); new Promise(ok => requestAnimationFrame(() => requestAnimationFrame(ok)))`);
      for (const view of views) {
        await run(`(${open})(${JSON.stringify(view)})`);
        for (const p of await run(`(${scan})()`)) problems.push(`${theme} · ${w}x${h} · ${view} · ${p}`);
      }
    }
  }
  // The tray panel (rows and columns, four inputs and four outputs) and the overlay, as the app sizes them.
  const saved = (o) => run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify(Object.assign(JSON.parse(localStorage.getItem('sleekmeeter-preview-settings') || '{}'), ${JSON.stringify(o)}))), 1`);
  const go = async (path, w, h, check) => {
    await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
    await send('Page.navigate', { url: `http://127.0.0.1:${port}/${path}` });
    await sleep(700);
    for (let i = 0; i < 50 && !(await run(check).catch(() => false)); i++) await sleep(100);
    await run(`document.fonts.ready.then(() => true)`);
    await run(`document.head.append(Object.assign(document.createElement('style'), { textContent: '*,*::before,*::after{transition:none!important;animation:none!important}' })), 1`);
  };
  const OTHER = [['rows', 430, 424], ['columns', 912, 348]];
  for (const theme of themes) {
    for (const [layout, w, h] of OTHER) {
      await saved({ theme, panelLayout: layout });
      await go('index.html?panel', w, h, `typeof chans !== 'undefined' && document.querySelectorAll('main *').length > 20`);
      // The size the panel asks the app for (fitPanel), as the app sets it.
      const fit = await run(`new Promise(ok => { engine.fitPanel = (fh, fw) => { ok([fw, fh]); return Promise.resolve(); }; fitPanel(); setTimeout(() => ok(null), 500); })`);
      if (fit) { await send('Emulation.setDeviceMetricsOverride', { width: fit[0], height: fit[1], deviceScaleFactor: 1, mobile: false }); await sleep(150); }
      for (const p of await run(`(${scan})(true)`)) problems.push(`${theme} · tray panel (${layout}) · ${p}`);
    }
    await go('osd.html', 340, 120, `typeof showOsd === 'function'`);
    for (const [n, notice] of [['level', { name: 'Headphones', gain: -12.5, color: 'amber', icon: 'speaker' }], ['muted', { name: 'Stream mix', mute: true, color: 'cyan', icon: 'speaker' }], ['words', { name: 'Output profile', text: 'Desk speakers and headset', on: true, ownText: true, color: 'slate', icon: 'route' }]]) {
      await run(`showOsd(${JSON.stringify({ theme, notice })}), new Promise(ok => setTimeout(ok, 60))`);
      for (const p of await run(`(${scan})(true)`)) problems.push(`${theme} · overlay (${n}) · ${p}`);
    }
  }
  await saved({ theme: 'graphite', panelLayout: 'rows' });
  assert.deepEqual(errors, [], 'No uncaught browser exceptions');
  assert.deepEqual(problems, [], `Layout problems:\n  ${problems.join('\n  ')}`);
  console.log(`PASS: ${themes.length} themes, ${SIZES.map(s => `${s.views.length} views at ${s.w}x${s.h}`).join(' and ')}: the tray panel in both layouts and the overlay: no wrapped labels, cut-off text, spills or overlaps.`);
} finally {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' }));
  socket?.close(); edge.kill(); server.close();
}
