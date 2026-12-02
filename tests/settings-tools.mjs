// Settings and Tools, checked in the real UI with the bundled simulator (no external services):
// every Settings category has its sections, every Tools button opens its tool, Settings search
// finds tools, the Game / Chat button option works, and every translation list lines up.
// Run from the repo root:  node tests/settings-tools.mjs
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, mkdirSync, rmSync } from 'node:fs';
import { resolve, extname } from 'node:path';
import assert from 'node:assert/strict';
import vm from 'node:vm';

/* ---------- translations: every language has one entry per English key ---------- */
{
  const src = readFileSync('src/i18n.js', 'utf8');
  const list = (body) => vm.runInNewContext(`[${body}]`);
  const keys = list(src.match(/const KEYS = \[([\s\S]*?)\n\s*\];/)[1]);
  const langs = [...src.matchAll(/^\s*(\w+|"pt-BR"): \["[^"]+", \[([\s\S]*?)\n\s*\]\],/gm)];
  assert(langs.length >= 5, 'found the translation lists');
  for (const [, code, body] of langs) assert.equal(list(body).length, keys.length, `${code} has one translation per key`);
  assert.equal(new Set(keys).size, keys.length, 'no English key appears twice');
  console.log(`ok - ${langs.length} translations, ${keys.length} keys each`);
}

/* ---------- the UI, in headless Edge ---------- */
const root = resolve('src'), output = resolve('dist/settings-tools', String(Date.now()));
mkdirSync(output, { recursive: true });
const server = createServer((req, res) => {
  const path = resolve(root, '.' + new URL(req.url, 'http://localhost').pathname);
  if (!path.startsWith(root + '\\')) { res.writeHead(403).end(); return; }
  try {
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2' };
    res.setHeader('Content-Type', types[extname(path)] || 'application/octet-stream');
    res.end(readFileSync(path));
  } catch { res.writeHead(404).end(); }
});
await new Promise(ok => server.listen(0, '127.0.0.1', ok));
const port = server.address().port, debugPort = 9335;
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', `--remote-debugging-port=${debugPort}`, `--user-data-dir=${output}/profile`, '--mute-audio', '--window-size=1440,1000', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));
let socket, failed = false;
try {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json()).find(t => t.type === 'page'); } catch {}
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
  const send = (method, params = {}) => new Promise((ok, fail) => {
    const n = ++id; pending.set(n, { ok, fail }); socket.send(JSON.stringify({ id: n, method, params }));
  });
  const run = async expression => {
    const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
    return result.result.value;
  };
  await send('Runtime.enable'); await send('Page.enable');
  // Potato (edition 3), so every tool is available, including Personal / Stream mix.
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await sleep(1200);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'graphite',themeMotion:'off'})); location.reload()`);
  await sleep(1800);
  assert.deepEqual(errors, [], 'the page loads without errors');
  console.log('ok - page loads without errors');

  // Every category shows at least one section, and every section belongs to a category.
  const categories = await run(`(() => {
    document.querySelectorAll('dialog[open]').forEach(d => d.close());
    openSettings('appearance');
    const shown = {};
    for (const [id] of settingsCategories) {
      selectSettingsCategory(id);
      shown[id] = [...document.querySelectorAll('#settingsContent > section')]
        .filter(s => !s.classList.contains('settings-filtered') && s.offsetParent).length;
    }
    const known = new Set(settingsCategories.map(([id]) => id));
    const orphans = [...document.querySelectorAll('#settingsContent > section[data-settings-category]')]
      .filter(s => !known.has(s.dataset.settingsCategory)).map(s => s.querySelector('h3')?.textContent);
    return { shown, orphans };
  })()`);
  for (const [id, n] of Object.entries(categories.shown)) assert(n > 0, `Settings category ${id} shows its sections`);
  assert.deepEqual(categories.orphans, [], 'every Settings section belongs to a category');
  console.log(`ok - ${Object.keys(categories.shown).length} Settings categories, each with sections`);

  // Every Tools button opens its own window; Settings search finds each tool.
  const tools = await run(`(async () => {
    const result = {};
    const ids = [...new Set([...document.querySelectorAll('#settingsContent [data-tool]')].map(b => b.dataset.tool))];
    for (const tool of ids) {
      if (tool === 'restart') continue;
      document.querySelectorAll('dialog[open]').forEach(d => d.close());
      openSettings('tools');
      const button = [...document.querySelectorAll('#settingsContent [data-tool="' + tool + '"]')].find(b => b.offsetParent);
      if (!button) { result[tool] = 'hidden'; continue; }
      button.click();
      await new Promise(ok => setTimeout(ok, 350));
      result[tool] = [...document.querySelectorAll('dialog[open]')].map(d => d.id).filter(id => id !== 'settingsDlg').join(',') || 'nothing opened';
    }
    document.querySelectorAll('dialog[open]').forEach(d => d.close());
    return result;
  })()`);
  for (const [tool, opened] of Object.entries(tools)) {
    assert(opened !== 'hidden' && opened !== 'nothing opened', `Tools → ${tool} opens a window (got ${opened})`);
  }
  console.log(`ok - ${Object.keys(tools).length} Tools buttons each open their window`);

  const unfound = await run(`(() => {
    openSettings('appearance');
    const missing = [];
    for (const b of document.querySelectorAll('.tool-row .btn')) {
      settingsSearch.value = b.textContent.replace('…', '').trim();
      renderSettingsCategory();
      const hit = [...document.querySelectorAll('#settingsContent > section')].some(s => !s.classList.contains('settings-filtered') && s.contains(b));
      if (!hit) missing.push(b.textContent);
    }
    settingsSearch.value = ''; renderSettingsCategory();
    settingsDlg.close();
    return missing;
  })()`);
  assert.deepEqual(unfound, [], 'Settings search finds every tool by name');
  console.log('ok - Settings search finds every tool');

  // The Game / Chat button: always, only once set up, never.
  const balance = await run(`(() => {
    const sel = document.querySelector('#setBalanceButton'), btn = document.querySelector('#balanceMixer');
    const set = (v) => { sel.value = v; sel.dispatchEvent(new Event('change')); return btn.hidden; };
    const saved = settings.chatBalance;
    const r = { always: set('always'), never: set('never') };
    settings.chatBalance = null; r.setupWithout = set('setup');
    settings.chatBalance = { game: 'Strip[3]', chat: 'Strip[4]', bus: 'Bus[0]' }; paintBalanceButton(); r.setupWith = btn.hidden;
    settings.chatBalance = saved; set('always');
    return r;
  })()`);
  assert.deepEqual(balance, { always: false, never: true, setupWithout: true, setupWith: false }, 'Game / Chat button follows its setting');
  console.log('ok - Game / Chat button option');

  assert.deepEqual(errors, [], 'no errors while using Settings and Tools');
  console.log('ok - no errors while using Settings and Tools');
} catch (e) {
  failed = true;
  console.error('not ok -', e.message);
} finally {
  // Close Edge properly, then end anything of it still running (killing only the launcher
  // leaves Edge's other processes behind), and remove this run's throwaway profile.
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' }));
  socket?.close();
  await sleep(500);
  try { execFileSync('taskkill', ['/PID', String(edge.pid), '/T', '/F'], { stdio: 'ignore' }); } catch {}
  server.close();
  await sleep(500);
  try { rmSync(output, { recursive: true, force: true }); } catch {}
}
process.exit(failed ? 1 : 0);
