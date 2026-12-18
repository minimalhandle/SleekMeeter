// Every theme's text, icons and switches can be seen: in the mixer, mini mode, the header's menus,
// every Settings section, every dialog, the tray panel and the volume overlay. Each view is
// photographed twice, once as it is and once with all text made transparent: the second picture is
// what the text really sits on (gradients, pictures and theme effects included), so the contrast of
// each piece of text is measured against the pixels behind it, not a guess from the CSS.
//   node tests/ui-contrast.mjs [theme ...] [--report]
// --states measures every button, key, tab, link and field again as pointed at, focused from the
// keyboard and pressed (it takes about four times as long).
// --report lists the faintest text in each theme without failing. CONTRAST_DEBUG=low prints the
// colour, class and background of everything too faint; CONTRAST_SHOTS=1 keeps the screenshots
// (in dist/ui-contrast).
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve, extname } from 'node:path';
import { inflateSync } from 'node:zlib';
import assert from 'node:assert/strict';

const args = process.argv.slice(2), report = args.includes('--report'), states = args.includes('--states'), only = args.filter((a) => !a.startsWith('--'));
// Text needs 3:1 against what is behind it (WCAG's floor for large text and for controls). A
// switch needs its knob to stand out 1.6:1 from its track; when off, 2:1 from the row it sits in;
// when on, its lit track 1.4:1 from the row, so it can be found and on and off told apart.
const TEXT = 3, KNOB = 1.6, KNOB_ROW = 2, LIT = 1.4;
const root = resolve('src'), output = resolve('dist/ui-contrast', String(Date.now()));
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
const W = 1280, H = 800;
// CONTRAST_PORT runs several at once (one group of themes each).
const DEBUG_PORT = +process.env.CONTRAST_PORT || 9337;
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', `--remote-debugging-port=${DEBUG_PORT}`, `--user-data-dir=${output}/profile`, '--mute-audio', '--hide-scrollbars', `--window-size=${W},${H}`, '--force-color-profile=srgb', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));

/* ---------- pictures ---------- */
function png(buf) {
  let pos = 8, w = 0, h = 0, type = 6; const idat = [];
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos), name = buf.toString('ascii', pos + 4, pos + 8), d = buf.subarray(pos + 8, pos + 8 + len);
    if (name === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); type = d[9]; }
    else if (name === 'IDAT') idat.push(d);
    else if (name === 'IEND') break;
    pos += 12 + len;
  }
  const raw = inflateSync(Buffer.concat(idat)), bpp = type === 6 ? 4 : 3, stride = w * bpp, data = Buffer.alloc(h * stride);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)], line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)), cur = data.subarray(y * stride, (y + 1) * stride);
    for (let x = 0; x < stride; x++) {
      const a = x >= bpp ? cur[x - bpp] : 0, b = prev[x], c = x >= bpp ? prev[x - bpp] : 0;
      let v = line[x];
      if (f === 1) v += a; else if (f === 2) v += b; else if (f === 3) v += (a + b) >> 1;
      else if (f === 4) { const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c; }
      cur[x] = v & 255;
    }
    prev = cur;
  }
  return { w, h, at: (x, y) => { x = Math.max(0, Math.min(w - 1, Math.round(x))); y = Math.max(0, Math.min(h - 1, Math.round(y))); const i = y * stride + x * bpp; return [data[i], data[i + 1], data[i + 2]]; } };
}
const lin = (c) => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
const lum = ([r, g, b]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const over = ([r, g, b, a], bg) => [r * a + bg[0] * (1 - a), g * a + bg[1] * (1 - a), b * a + bg[2] * (1 - a)];

/* ---------- in the page ---------- */
// What can be read in `rootSel` now: text runs, form values and icon-only buttons, each with its
// colour and where it is; and every settings switch. Only what's on screen and not covered.
function collect(rootSel) {
  const host = document.querySelector(rootSel) || document.body;
  const view = host.getBoundingClientRect();
  const clipTo = (r, e) => {
    let a = { l: Math.max(r.left, view.left, 0), t: Math.max(r.top, view.top, 0), r: Math.min(r.right, view.right, innerWidth), b: Math.min(r.bottom, view.bottom, innerHeight) };
    for (let p = e.parentElement; p && p !== document.documentElement; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (/auto|scroll|hidden|clip/.test(s.overflowY + s.overflowX)) { const q = p.getBoundingClientRect(); a = { l: Math.max(a.l, q.left), t: Math.max(a.t, q.top), r: Math.min(a.r, q.right), b: Math.min(a.b, q.bottom) }; }
    }
    return a.r - a.l >= 4 && a.b - a.t >= 4 ? a : null;
  };
  const shown = (e) => {
    for (let p = e; p && p !== document.documentElement; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (s.display === 'none' || s.visibility === 'hidden') return 0;
    }
    let o = 1;
    for (let p = e; p && p !== document.documentElement; p = p.parentElement) o *= +getComputedStyle(p).opacity;
    return o;
  };
  // Switched off on purpose: the "can't use this now" look needn't be readable.
  const off = (e) => !!e.closest(':disabled, [aria-disabled="true"], .disabled, [inert], .is-disabled, label:has(> input:disabled)');
  // Any CSS colour (rgb, color(srgb …), oklab, color-mix results) as 0–255 RGB and alpha, by letting the browser paint it.
  const pen = (collect.pen ||= new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true }));
  const rgba = (c) => { pen.clearRect(0, 0, 1, 1); pen.fillStyle = '#000'; pen.fillStyle = c; pen.fillRect(0, 0, 1, 1); const d = pen.getImageData(0, 0, 1, 1).data; return d[3] ? [d[0] * 255 / d[3], d[1] * 255 / d[3], d[2] * 255 / d[3], d[3] / 255].map((v, i) => (i < 3 ? Math.min(255, v) : v)) : [0, 0, 0, 0]; };
  // Something else on top (or a folded section, whose parts keep a position but aren't drawn) hides it.
  const top = (e, a) => { if (e.closest('details:not([open]) > :not(summary)')) return false; const x = (a.l + a.r) / 2, y = (a.t + a.b) / 2, t = document.elementFromPoint(x, y); return !!t && (e.contains(t) || (t.contains(e) && t === e.parentElement && t.tagName === 'LABEL')); };
  const name = (e, t) => { const h = e.closest('dialog, .menu, .strip, .mini-row, .settings-body section, .check, .field'); return ((h && (h.id || h.querySelector('h2, h3, legend')?.textContent || h.classList[0])) || '').toString().trim().slice(0, 24) + ' › ' + t.slice(0, 40); };
  const items = [];
  const w = document.createTreeWalker(host, NodeFilter.SHOW_TEXT);
  for (let n; (n = w.nextNode());) {
    const t = n.textContent.trim(), e = n.parentElement;
    if (!t || !e || off(e) || e.closest('svg, script, style, option, [aria-hidden="true"]')) continue;
    const s = getComputedStyle(e);
    if ((s.backgroundClip || s.webkitBackgroundClip) === 'text' || s.webkitBackgroundClip === 'text') continue;
    const o = shown(e); if (o < 0.05) continue;
    const fill = s.webkitTextFillColor && !/^rgba?\(0, 0, 0, 0\)$/.test(s.webkitTextFillColor) ? s.webkitTextFillColor : s.color;
    const c = rgba(fill); if (c[3] === 0) continue;
    const r = document.createRange(); r.selectNodeContents(n);
    const rects = [];
    // Inside the element's border: a line box can be taller than a small button, and the border isn't what the text sits on.
    const k = e.closest('button, .route, .tog, .chip, .btn, [role=button], .bus-tag') || e, ks = getComputedStyle(k), box = k.getBoundingClientRect();
    const bl = box.left + parseFloat(ks.borderLeftWidth) + 1, bt = box.top + parseFloat(ks.borderTopWidth) + 1, br = box.right - parseFloat(ks.borderRightWidth) - 1, bb = box.bottom - parseFloat(ks.borderBottomWidth) - 1;
    for (const q of r.getClientRects()) { const a = clipTo({ left: Math.max(q.left, bl), top: Math.max(q.top, bt), right: Math.min(q.right, br), bottom: Math.min(q.bottom, bb) }, e); if (a && top(e, a)) rects.push([a.l, a.t, a.r - a.l, a.b - a.t]); }
    if (rects.length) items.push({ cls: (k !== e ? k.className + ' > ' : '') + e.tagName + '.' + e.className + (e.closest('.strip, .mini-row') ? ' in ' + e.closest('.strip, .mini-row').className : ''), what: name(e, t), color: [c[0], c[1], c[2], c[3] * o], rects });
  }
  for (const e of host.querySelectorAll('select, input[type=text], input[type=number], input[type=search], textarea')) {
    if (off(e)) continue;
    const o = shown(e); if (o < 0.05) continue;
    const t = e.tagName === 'SELECT' ? e.selectedOptions[0]?.textContent?.trim() : e.value;
    if (!t) continue;
    const s = getComputedStyle(e), q = e.getBoundingClientRect(), pl = parseFloat(s.paddingLeft) + parseFloat(s.borderLeftWidth);
    const a = clipTo({ left: q.left + pl, right: Math.min(q.right - 22, q.left + pl + t.length * parseFloat(s.fontSize) * 0.5), top: q.top + q.height / 2 - parseFloat(s.fontSize) / 2, bottom: q.top + q.height / 2 + parseFloat(s.fontSize) / 2 }, e);
    const c = rgba(s.color);
    if (a && top(e, a)) items.push({ what: name(e, t), color: [c[0], c[1], c[2], c[3] * o], rects: [[a.l, a.t, a.r - a.l, a.b - a.t]] });
  }
  for (const b of host.querySelectorAll('button, [role=button], a')) {
    // A channel's colour chip: the coloured ball is the button and the name beside it says what it is, so its picture is decoration.
    if (b.textContent.trim() || off(b) || b.matches('.chip')) continue;
    const svg = b.querySelector('svg'); if (!svg) continue;
    const o = shown(svg); if (o < 0.05) continue;
    const a = clipTo(svg.getBoundingClientRect(), svg); if (!a || !top(b, a)) continue;
    const c = rgba(getComputedStyle(svg).color);
    items.push({ what: name(b, 'icon: ' + (b.getAttribute('aria-label') || b.title || b.className)), color: [c[0], c[1], c[2], c[3] * o], rects: [[a.l, a.t, a.r - a.l, a.b - a.t]], icon: true });
  }
  const switches = [];
  for (const i of host.querySelectorAll('.check input[type=checkbox]')) {
    if (off(i) || shown(i) < 0.05) continue;
    const q = i.getBoundingClientRect(), a = clipTo(q, i);
    if (!a || a.r - a.l < q.width - 1 || a.b - a.t < q.height - 1 || !top(i, a)) continue;
    switches.push({ what: name(i, i.closest('.check')?.textContent.trim() || ''), on: i.checked, r: [q.left, q.top, q.width, q.height] });
  }
  return { items, switches };
}

// The views: each opens something and names the part to check; long ones are scrolled through.
async function open(view) {
  const sleep = ms => new Promise(ok => setTimeout(ok, ms));
  const txt = (e) => (e.innerText || e.textContent || '').trim();
  const bar = (n) => [...document.querySelectorAll('.bar button')].find((b) => (b.getAttribute('aria-label') || b.title || txt(b)).startsWith(n));
  document.querySelectorAll('dialog[open]').forEach((d) => d.close());
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  document.body.click();
  if (document.body.classList.contains('is-mini')) bar('Full mixer')?.click();
  await sleep(60);
  const within = (p, ms = 900) => Promise.race([Promise.resolve().then(p).catch(() => {}), sleep(ms)]);
  const [kind, arg] = view.split(':');
  if (kind === 'mixer') return 'body';
  if (kind === 'mini') { bar('Mini mode')?.click(); await sleep(150); return 'body'; }
  if (kind === 'menu') {
    const go = { about: () => document.querySelector('button.brand').click(), more: () => bar('More actions')?.click(), apps: () => bar('App volumes')?.click(), outputs: () => bar('Switch between saved output')?.click(), scenes: () => bar('Scenes')?.click(), stream: () => bar('Stream')?.click() };
    go[arg](); await sleep(150);
    const m = [...document.querySelectorAll('.menu, [popover], .about-pop')].find((e) => e.getBoundingClientRect().height > 10 && getComputedStyle(e).display !== 'none' && getComputedStyle(e).visibility !== 'hidden' && !e.hidden);
    if (!m) return null;
    m.id ||= 'contrast-' + arg;
    return '#' + m.id;
  }
  if (kind === 'settings') {
    openSettings(); await sleep(100);
    [...document.querySelectorAll('.settings-nav .btn')].find((b) => txt(b) === arg)?.click();
    document.querySelectorAll('#settingsDlg details').forEach((x) => { x.open = true; });
    await sleep(150);
    return '#settingsDlg';
  }
  if (kind === 'dialog') {
    const d = document.getElementById(arg);
    const how = {
      quickDlg: () => openQuickActions(), audioEventsDlg: () => openAudioEvents(), micTuneDlg: () => openMicTune(), mixViewDlg: () => mixViewBtn.click(),
      mixMonitorDlg: () => openMonitor(), balanceDlg: () => openBalance(), obsAudioDlg: () => openObsAudio(), outputsDlg: () => document.querySelector('#settingsContent [data-tool="outputs"]').click(),
      healthDlg: () => document.querySelector('#settingsContent [data-tool="health"]').click(), perfDlg: () => openPerf(), crackleDlg: () => openCrackle(), driversDlg: () => openDrivers(),
      coachDlg: () => openCoach(), goLiveDlg: () => document.getElementById('goLiveBtn').click(), setupDlg: () => openSetup(), optDlg: () => openOptions(), hearDlg: () => openHear(),
      chainDlg: () => openChain(), historyDlg: () => openHistory(), appsDlg: () => openAppVolumes(), recDlg: () => document.getElementById('recBtn').click(),
      whatsNewDlg: () => document.getElementById('whatsNewBtn').click(), spectrumDlg: () => openSpectrum(), vbanDlg: () => openVban(), templatesDlg: () => openTemplates(),
    }[arg];
    if (how) await within(how);
    await sleep(250);
    document.querySelectorAll('dialog[open]').forEach((x) => { if (x !== d) x.close(); });
    if (!d.open) d.showModal();
    d.querySelectorAll('details').forEach((x) => { x.open = true; });
    await sleep(120);
    return '#' + arg;
  }
  return null;
}
// Puts every control in `sel` into a state as if pointed at (hover), focused from the keyboard
// (focus) or held down (pressed: hover and active together); null clears it. Each :hover,
// :focus-visible and :active rule gets a twin right after it that matches a class instead, so
// the twin wins and loses against the same rules the real state would.
function pose(sel, state) {
  // This function is sent to the page afresh each time: the flag lives on the page.
  if (!window.__posed) {
    window.__posed = true;
    const swap = (t) => t.split(':focus-visible').join('.pose-focus').split(':hover').join('.pose-hover').split(':active').join('.pose-active');
    const twin = (owner, list) => {
      for (let i = 0; i < list.length; i++) {
        const r = list[i];
        if (r.cssRules && !r.selectorText) { twin(r, r.cssRules); continue; }
        if (!r.selectorText || !/:hover|:focus-visible|:active/.test(r.selectorText)) continue;
        try { owner.insertRule(swap(r.cssText), i + 1); i++; } catch {}
      }
    };
    for (const s of document.styleSheets) { try { twin(s, s.cssRules); } catch {} }
  }
  document.querySelectorAll('.pose-hover, .pose-focus, .pose-active').forEach((e) => e.classList.remove('pose-hover', 'pose-focus', 'pose-active'));
  if (!state) return 1;
  const host = document.querySelector(sel) || document.body;
  const add = state === 'pressed' ? ['pose-hover', 'pose-active'] : ['pose-' + state];
  for (const e of host.querySelectorAll('button, [role=button], [role=tab], [role=menuitem], [role=option], a, select, summary, input, textarea, label, .route, .tog, .chip, .btn'))
    if (!e.matches(':disabled, [aria-disabled="true"]')) e.classList.add(...add);
  return 1;
}
// Scrolls the view's longest scrolling part to `step` screens down; false once past the end.
function scrollTo(sel, step) {
  const host = document.querySelector(sel) || document.body;
  const s = [...host.querySelectorAll('*')].filter((e) => e.scrollHeight > e.clientHeight + 20 && /auto|scroll/.test(getComputedStyle(e).overflowY) && e.clientHeight > 80)
    .sort((a, b) => b.scrollHeight - a.scrollHeight)[0];
  if (!s) return step === 0;
  const y = step * (s.clientHeight - 60);
  if (step > 0 && y >= s.scrollHeight - s.clientHeight + s.clientHeight - 60) return false;
  s.scrollTop = y;
  return true;
}

let socket;
try {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/list`)).json()).find(t => t.type === 'page'); } catch {}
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
  let shots = 0;
  const shot = async () => { const b = Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'); if (process.env.CONTRAST_SHOTS) writeFileSync(`${output}/${++shots}.png`, b); return png(b); };
  const still = `document.head.append(Object.assign(document.createElement('style'), { textContent: '*,*::before,*::after{transition:none!important;animation:none!important;caret-color:transparent!important;scroll-behavior:auto!important}' })), 1`;
  const ready = async (check) => { for (let i = 0; i < 50 && !(await run(check).catch(() => false)); i++) await sleep(100); await run(`document.fonts.ready.then(() => true)`); await run(still); };
  const load = async (path, check) => {
    await send('Page.navigate', { url: `http://127.0.0.1:${port}/${path}` });
    await sleep(900);
    await ready(check);
  };
  await send('Runtime.enable'); await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?chrome` });
  await sleep(1200);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'graphite',themeMotion:'off'})), 1`);
  const MAIN = `typeof chans !== 'undefined' && chans.some(ch => ch.mixerEl)`;
  await load('index.html?chrome', MAIN);
  const themes = only.length ? only : await run(`THEMES.map(t => t[0])`);
  const sections = await run(`[...document.querySelectorAll('.settings-nav .btn')].map(b => b.textContent.trim())`);
  const dialogs = await run(`[...document.querySelectorAll('dialog')].map(d => d.id).filter(id => id && id !== 'settingsDlg')`);
  const VIEWS = ['mixer', 'mini', ...['about', 'more', 'apps', 'outputs', 'scenes', 'stream'].map((m) => 'menu:' + m), ...sections.map((s) => 'settings:' + s), ...dialogs.map((d) => 'dialog:' + d)];

  const problems = [], faint = {};
  let measured = 0, switched = 0;
  const hideText = `(() => { const s = document.createElement('style'); s.id = 'contrast-hide'; s.textContent = '*,*::before,*::after,::placeholder{color:transparent!important;-webkit-text-fill-color:transparent!important;text-shadow:none!important}'; document.head.append(s); return 1; })()`;
  const showText = `(document.getElementById('contrast-hide')?.remove(), 1)`;
  // Measures one screenful (the page as it is now) and records what's too faint.
  // Where everything is: if this changes between reading the text and taking the pictures (a
  // layout pass that lands late on a busy PC, such as fitting names after mini mode opens), the
  // text would be measured against whatever slid under it, so it's read and shot again. Only
  // positions count (to the pixel), so live numbers that change width don't keep it waiting.
  const where = ({ items, switches }) => JSON.stringify([items.map((it) => it.rects.map(([x, y]) => [Math.round(x), Math.round(y)])), switches.map((sw) => [Math.round(sw.r[0]), Math.round(sw.r[1])])]);
  const measure = async (theme, view, sel) => {
    let items, switches, lit, bare;
    for (let tries = 0; ; tries++) {
      ({ items, switches } = await run(`(${collect})(${JSON.stringify(sel)})`));
      if (!items.length && !switches.length) return;
      lit = switches.length ? await shot() : null;
      await run(hideText);
      bare = await shot();
      await run(showText);
      if (tries === 4 || where(await run(`(${collect})(${JSON.stringify(sel)})`)) === where({ items, switches })) break;
      await sleep(200);
    }
    if (process.env.CONTRAST_SHOTS && switches.length) writeFileSync(`${output}/${shots}.json`, JSON.stringify({ view, switches }, null, 1));
    for (const it of items) {
      const vals = [];
      for (const [x, y, w, h] of it.rects) {
        const sx = Math.max(1, w / 12), sy = Math.max(1, h / 6);
        for (let yy = y + sy / 2; yy < y + h; yy += sy) for (let xx = x + sx / 2; xx < x + w; xx += sx) { const bg = bare.at(xx, yy); vals.push(ratio(over(it.color, bg), bg)); }
      }
      if (!vals.length) continue;
      vals.sort((a, b) => a - b);
      // The faintest fifth of what's behind it: text over a stripe or a glow counts there too.
      const r = vals[Math.floor(vals.length * 0.2)];
      measured++;
      const key = `${theme} · ${view} · ${it.what}`;
      (faint[theme] ||= []).push([r, key]);
      if (r < TEXT) problems.push(`${key}  ${r.toFixed(2)}:1`);
      if (process.env.CONTRAST_DEBUG && (it.what.includes(process.env.CONTRAST_DEBUG) || (process.env.CONTRAST_DEBUG === 'low' && r < TEXT))) console.log(JSON.stringify({ key, r, cls: it.cls, color: it.color, rects: it.rects, bg: it.rects.map(([x, y, w, h]) => bare.at(x + w / 2, y + h / 2)) }));
    }
    for (const sw of switches) {
      const [x, y, w, h] = sw.r, knobX = sw.on ? x + w - h / 2 : x + h / 2, trackX = sw.on ? x + h / 2 - 2 : x + w - h / 2 + 2;
      const knob = lit.at(knobX, y + h / 2), track = lit.at(trackX, y + h / 2);
      const row = [lit.at(x - 6, y + h / 2), lit.at(x + w / 2, y - 5), lit.at(x + w / 2, y + h + 4)].sort((a, b) => lum(a) - lum(b))[1];
      const k = ratio(knob, track), kr = ratio(knob, row), tr = ratio(track, row);
      switched++;
      const key = `${theme} · ${view} · switch ${sw.on ? 'on' : 'off'}: ${sw.what}`;
      if (k < KNOB) problems.push(`${key}  knob ${k.toFixed(2)}:1 against its track`);
      if (!sw.on && kr < KNOB_ROW) problems.push(`${key}  knob ${kr.toFixed(2)}:1 against the row`);
      if (sw.on && tr < LIT) problems.push(`${key}  lit track ${tr.toFixed(2)}:1 against the row`);
    }
  };

  for (const theme of themes) {
    await load('index.html?chrome', MAIN);
    await run(`settings.theme = ${JSON.stringify(theme)}; applyTheme(); new Promise(ok => setTimeout(ok, 50))`);
    for (const view of VIEWS) {
      const sel = await run(`(${open})(${JSON.stringify(view)})`);
      if (!sel) continue;
      for (let step = 0; step < 12 && (await run(`(${scrollTo})(${JSON.stringify(sel)}, ${step})`)); step++) {
        await sleep(40);
        await measure(theme, view, sel);
        if (states) for (const st of ['hover', 'focus', 'pressed']) {
          await run(`(${pose})(${JSON.stringify(sel)}, ${JSON.stringify(st)})`);
          await measure(theme, `${view} (${st})`, sel);
          await run(`(${pose})(null, null)`);
        }
      }
    }
    // The tray panel and the volume overlay are their own windows.
    await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify(Object.assign(JSON.parse(localStorage.getItem('sleekmeeter-preview-settings')||'{}'), { theme: ${JSON.stringify(theme)} }))), 1`);
    await load('index.html?panel', MAIN);
    await measure(theme, 'tray panel', 'body');
    if (states) for (const st of ['hover', 'focus', 'pressed']) {
      await run(`(${pose})('body', ${JSON.stringify(st)})`);
      await measure(theme, `tray panel (${st})`, 'body');
      await run(`(${pose})(null, null)`);
    }
    await load('osd.html', `typeof showOsd === 'function'`);
    for (const [n, notice] of [['level', { name: 'Mic', gain: -4.5, color: 'amber', icon: 'mic' }], ['muted', { name: 'Desktop', mute: true, color: 'cyan', icon: 'speaker' }], ['words', { name: 'Scene', text: 'Streaming', on: true, ownText: true, color: 'slate', icon: 'scene' }]]) {
      await run(`showOsd(${JSON.stringify({ theme, notice, speakers: n === 'level' ? ['You', 'Sam'] : [] })}), new Promise(ok => setTimeout(ok, 80))`);
      await measure(theme, 'overlay ' + n, 'body');
    }
    await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify(Object.assign(JSON.parse(localStorage.getItem('sleekmeeter-preview-settings')||'{}'), { theme: 'graphite' }))), 1`);
    if (report) {
      const list = faint[theme].sort((a, b) => a[0] - b[0]);
      console.log(`\n${theme}: ${list.length} measured, faintest:`);
      for (const [r, k] of list.slice(0, 8)) console.log(`  ${r.toFixed(2)}  ${k}`);
    }
  }
  assert.deepEqual(errors, [], 'No uncaught browser exceptions');
  const unique = [...new Set(problems)];
  if (report) console.log(`\n${unique.length} problems:\n  ${unique.join('\n  ')}`);
  else assert.deepEqual(unique, [], `Hard to see:\n  ${unique.join('\n  ')}`);
  console.log(`PASS: ${themes.length} themes, ${VIEWS.length + 4} views (${dialogs.length} dialogs, ${sections.length} Settings sections, the tray panel and overlay): ${measured} pieces of text and ${switched} switches can be seen.`);
} finally {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' }));
  socket?.close(); edge.kill(); server.close();
}
