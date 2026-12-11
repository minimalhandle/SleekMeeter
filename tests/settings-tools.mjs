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

/* ---------- translations: every src/lang file loads and keeps each key's {n} and tags ---------- */
{
  const html = readFileSync('src/index.html', 'utf8');
  const files = [...html.matchAll(/<script src="(lang\/[^"]+\.js)"><\/script>/g)].map(m => m[1]);
  assert(files.length >= 5, 'index.html loads the translation files');
  const marks = (s) => [...s.matchAll(/\{\d+\}|<\/?[a-z]+>/g)].map(m => m[0]).sort().join(' ');
  const counts = [];
  for (const file of files) {
    const added = [];
    vm.runInNewContext(readFileSync(`src/${file}`, 'utf8'), { SleekI18n: { add: (code, name, words) => added.push({ code, name, words }) } });
    assert.equal(added.length, 1, `${file} adds one language`);
    const { code, name, words } = added[0];
    assert(code && name, `${file} names its language`);
    for (const [key, value] of Object.entries(words)) {
      assert(typeof value === 'string' && value.trim(), `${code}: "${key}" has a translation`);
      assert.equal(marks(value), marks(key), `${code}: "${key}" keeps its {n} and tags`);
    }
    counts.push(`${code} ${Object.keys(words).length}`);
  }
  console.log(`ok - ${files.length} translations (${counts.join(', ')})`);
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

  const setupLinks = await run(`(async () => {
    openSettings('connections');
    document.querySelector('#discordFold').open = true;
    const discord = document.querySelector('#discordFold a[data-setup-page="discord"]');
    const opened = [];
    const previousOpen = engine.openSetupPage;
    const previousTauri = window.__TAURI__;
    engine.openSetupPage = async page => opened.push(page);
    window.__TAURI__ = {};
    try { discord.click(); }
    finally { engine.openSetupPage = previousOpen; window.__TAURI__ = previousTauri; }

    let copied;
    const writeText = navigator.clipboard.writeText;
    navigator.clipboard.writeText = async text => { copied = text; };
    try { document.querySelector('#discordCopyRedirect').click(); await Promise.resolve(); }
    finally { navigator.clipboard.writeText = writeText; }

    const status = engine.remoteStatus;
    const address = 'http://192.168.1.23:8787/?k=test-key';
    let remote, overlay, cleared;
    try {
      engine.remoteStatus = async () => ({
        running: true, urls: [address], pcOnly: false, publicNetwork: false
      });
      await refreshRemote();
      remote = document.querySelector('#remoteUrlText').href;
      overlay = document.querySelector('#overlayUrlText').href;
      engine.remoteStatus = async () => ({ running: false });
      await refreshRemote();
      cleared = ['remote', 'overlay'].every(id => document.querySelector('#' + id + 'Url').hidden
        && !document.querySelector('#' + id + 'UrlText').hasAttribute('href'));
    } finally {
      engine.remoteStatus = status;
      settingsDlg.close();
    }
    return { discord: discord.href, target: discord.target, opened, copied, remote, overlay, cleared };
  })()`);
  assert.deepEqual(setupLinks, {
    discord: 'https://discord.com/developers/applications', target: '_blank', opened: ['discord'],
    copied: 'http://localhost', remote: 'http://192.168.1.23:8787/?k=test-key',
    overlay: 'http://localhost:8787/overlay?k=test-key', cleared: true
  }, 'Setup links use the browser, and the Discord redirect copies exactly');
  console.log('ok - Discord setup and redirect copy, Remote and OBS overlay links');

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
      const opened = [...document.querySelectorAll('dialog[open]')].map(d => d.id).filter(id => id !== 'settingsDlg');
      result[tool] = !opened.length ? 'nothing opened'
        : !settingsDlg.open ? 'closed Settings'
        : (opened.forEach(id => document.getElementById(id).close()), settingsDlg.open && settingsCategory === 'tools') ? opened.join(',')
        : 'Settings did not stay on its page';
    }
    document.querySelectorAll('dialog[open]').forEach(d => d.close());
    return result;
  })()`);
  for (const [tool, opened] of Object.entries(tools)) {
    assert(!['hidden', 'nothing opened', 'closed Settings', 'Settings did not stay on its page'].includes(opened), `Tools → ${tool} opens a window over Settings (got ${opened})`);
  }
  console.log(`ok - ${Object.keys(tools).length} Tools buttons each open their window over Settings, which stays on its page`);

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

  const support = await run(`(async () => {
    const oldRemote = settings.remote, oldDiscord = settings.discord, oldEvents = engine.audioEvents;
    const write = navigator.clipboard.writeText;
    let report = '';
    try {
      settings.remote = { key: 'example-remote-secret' };
      settings.discord = { clientSecret: 'example-discord-secret' };
      engine.audioEvents = async () => [{ at: Date.now(), kind: 'device', title: 'Playback changed',
        detail: 'Headphones https://example.test/setup?k=example-remote-secret example-discord-secret' }];
      navigator.clipboard.writeText = async text => { report = text; };
      openHealth();
      const button = document.querySelector('#healthCopyReport');
      button.click();
      for (let i = 0; button.disabled && i < 20; i++) await new Promise(done => setTimeout(done, 50));
      return { report, status: document.querySelector('#healthReportStatus').textContent };
    } finally {
      engine.audioEvents = oldEvents;
      navigator.clipboard.writeText = write;
      settings.remote = oldRemote;
      settings.discord = oldDiscord;
      healthDlg.close();
    }
  })()`);
  assert.equal(support.status, 'Audio report copied');
  assert.match(support.report, /Build ID: browser-preview/);
  assert.match(support.report, /Windows playback:[\s\S]*Mixer channels[\s\S]*Windows app routes[\s\S]*Recent audio events[\s\S]*Playback changed · Headphones/);
  assert.doesNotMatch(support.report, /example-remote-secret|example-discord-secret|https:\/\/example\.test/);
  console.log('ok - the audio report copies routing, devices and recent events with secrets removed');

  const capture = await run(`(async () => {
    const write = navigator.clipboard.writeText, set = engine.setFloat;
    const order = [];
    let beforeRestart = '';
    try {
      navigator.clipboard.writeText = async report => { order.push('capture'); beforeRestart = report; throw new Error('Clipboard denied'); };
      engine.setFloat = function(name, value) { if (name === 'Command.Restart') order.push('restart'); return set.call(this, name, value); };
      openCrackle();
      const button = document.querySelector('#crackleCaptureRestart');
      button.click();
      for (let i = 0; button.disabled && i < 20; i++) await new Promise(done => setTimeout(done, 50));
      const details = document.querySelector('#crackleCapturedReport');
      return { order, beforeRestart, visible: !details.hidden, retained: details.querySelector('pre').textContent === beforeRestart,
        event: (await engine.audioEvents())[0].title, status: document.querySelector('#crackleReportStatus').textContent };
    } finally { engine.setFloat = set; navigator.clipboard.writeText = write; crackleDlg.close(); }
  })()`);
  assert.deepEqual(capture.order, ['capture', 'restart']);
  assert.match(capture.beforeRestart, /Preferred engine sample rate · 48000 Hz[\s\S]*WDM buffer · 512 samples/);
  assert.doesNotMatch(capture.beforeRestart, /Audio engine restarted manually/);
  assert.equal(capture.event, 'Audio engine restarted manually');
  assert.equal(capture.status, 'Report captured below. Restart requested.');
  assert(capture.visible && capture.retained, 'The report remains available if the clipboard is denied');

  const comparison = await run(`(async () => {
    const windows = engine.windowsOutput, floats = engine.getFloats;
    try {
      engine.windowsOutput = async () => ({ output: 'Healthy device', calls: 'Calls' });
      openCrackle();
      await captureBaseline(true);
      const persisted = JSON.parse(localStorage.getItem(baselineKey));
      engine.windowsOutput = async () => ({ output: 'Different device', calls: 'Calls' });
      engine.getFloats = async names => (await floats.call(engine, names)).map((value, i) => names[i] === 'Option.buffer.wdm' ? 1024 : value);
      await captureBaseline(false);
      const changes = [...baselineChanges.children].map(li => li.textContent);
      clearBaseline.click();
      crackleDlg.close();
      await renderAbout();
      paintPerf(await engine.perfStats());
      return { persisted: persisted.groups.windows[0][1], changes, cleared: localStorage.getItem(baselineKey) === null && compareBaseline.disabled,
        build: document.querySelector('#aboutBuildId').textContent, performance: document.querySelector('#perfSummary').textContent };
    } finally { engine.windowsOutput = windows; engine.getFloats = floats; }
  })()`);
  assert.equal(comparison.persisted, 'Healthy device');
  assert.deepEqual(comparison.changes, ['Windows playback: Healthy device → Different device', 'WDM buffer: 512 samples → 1024 samples']);
  assert.equal(comparison.cleared, true);
  assert.equal(comparison.build, 'Build browser-preview');
  assert.match(comparison.performance, /App session lookups0\.4\/s · 16 since start/);

  // NVIDIA's mic clean-up short of GPU: strip badge, toast, Settings option, Performance.
  const gpu = await run(`(async () => {
    const c = MF().chains[0];
    const before = { on: c.on, engine: c.engine, effect: c.effect, aec: c.aec, fallback: MF().gpuFallback };
    const ch = chans.find((x) => x.prefix === c.target);
    try {
      gpuWarned = false;
      const warning = "Your NVIDIA GPU is at 99% use, so NVIDIA's clean-up can't keep up and your voice may sound robotic or choppy.";
      // Only busy (games often sit at 99%): no badge, no toast.
      document.querySelector('#toast').textContent = '';
      paintInputWarnings({ chains: { [c.id]: { running: true, off: false, gpuWarning: 'Your NVIDIA GPU is at 98% use, so NVIDIA\\'s clean-up may not keep up.', gpuSerious: false } } });
      const busyQuiet = ch.fxWarning.hidden && document.querySelector('#toast').textContent === '';
      paintInputWarnings({ chains: { [c.id]: { running: true, off: false, gpuWarning: warning, gpuSerious: true } } });
      const badge = !!ch.fxWarning && !ch.fxWarning.hidden, title = ch.fxWarning?.title;
      const toastText = document.querySelector('#toast').textContent;
      document.querySelector('#toast').textContent = '';
      paintInputWarnings({ chains: { [c.id]: { running: true, off: false, gpuWarning: warning, gpuSerious: true } } });
      const toastedOnce = document.querySelector('#toast').textContent === '';
      paintInputWarnings({ chains: { [c.id]: { running: true, off: false } } });
      const cleared = ch.fxWarning.hidden;

      Object.assign(c, { on: true, engine: 'nvidia', effect: 'denoiser' });
      delete MF().gpuFallback;
      openSettings('microphone');
      syncMicFx();
      const row = document.querySelector('#micFxGpuFallbackRow'), box = document.querySelector('#micFxGpuFallback');
      const shown = !row.hidden, onByDefault = box.checked;
      box.click();
      const saved = MF().gpuFallback;
      c.effect = 'dereverb'; syncMicFx();
      const shownForRoomEcho = !row.hidden;
      c.engine = 'cpu'; c.effect = 'denoiser'; c.aec = true; syncMicFx();
      const shownForEcho = !row.hidden;
      c.aec = false; syncMicFx();
      const hiddenForCpu = row.hidden;
      // The "Right now" note while Sleekmeeter eases off a busy GPU.
      Object.assign(c, { on: true, engine: 'nvidia', effect: 'dereverb_denoiser', aec: true }); syncMicFx();
      const note = document.querySelector('#micFxEasedNote');
      applyMicFxStatus({ chains: { [c.id]: { running: true, gpuEased: { noiseOnCpu: true, paused: true } } } });
      const easedBoth = note.hidden ? '' : note.textContent;
      applyMicFxStatus({ chains: { [c.id]: { running: true, gpuEased: { noiseOnCpu: true, paused: false } } } });
      const easedStep1 = note.textContent;
      applyMicFxStatus({ chains: { [c.id]: { running: true } } });
      const noteGone = note.hidden;
      settingsDlg.close();

      const p = { ...(await engine.perfStats()), nvidiaGpu: { watching: true, gpuPercent: 98, framesLastMinute: 6000, lateLastMinute: 240,
        framesSinceStart: 9000, lateSinceStart: 300, cpuFallback: true, nvidiaPaused: true, fallbacks: 1 } };
      paintPerf(p);
      return { busyQuiet, badge, title, toastText, toastedOnce, cleared, shown, onByDefault, saved, shownForRoomEcho, shownForEcho, hiddenForCpu, easedBoth, easedStep1, noteGone,
        performance: document.querySelector('#perfSummary').textContent, report: perfReport(p),
        filter: [...document.querySelectorAll('#audioEventFilter option')].some((o) => o.value === 'mic') };
    } finally {
      Object.assign(c, { on: before.on, engine: before.engine, effect: before.effect, aec: before.aec });
      if (before.fallback === undefined) delete MF().gpuFallback; else MF().gpuFallback = before.fallback;
    }
  })()`);
  assert.equal(gpu.busyQuiet, true, "A busy GPU alone shows no badge or toast");
  assert.equal(gpu.badge, true, 'The mic strip shows a warning while the GPU is too busy');
  assert.match(gpu.title, /can't keep up/);
  assert.match(gpu.toastText, /too busy for mic clean-up/);
  assert.equal(gpu.toastedOnce, true, 'The toast is shown once, not on every status update');
  assert.equal(gpu.cleared, true);
  assert.equal(gpu.shown, true, 'The CPU fallback option shows for NVIDIA noise removal');
  assert.equal(gpu.onByDefault, true);
  assert.equal(gpu.saved, false);
  assert.equal(gpu.shownForRoomEcho, true, 'Room echo removal can pause too');
  assert.equal(gpu.shownForEcho, true, 'Speaker echo removal can pause too');
  assert.equal(gpu.hiddenForCpu, true);
  assert.equal(gpu.easedBoth, 'Right now noise removal is on CPU · RNNoise, speaker echo removal is on the CPU and room echo removal is paused, because your GPU is too busy. Everything goes back to NVIDIA once it has had room for 30 seconds.');
  assert.match(gpu.easedStep1, /^Right now noise removal is on CPU · RNNoise and room echo removal is paused, because/);
  assert.equal(gpu.noteGone, true);
  assert.match(gpu.performance, /NVIDIA GPU use98 %/);
  assert.match(gpu.performance, /240 of 6000 in the last minute · 300 since start · moved to the CPU 1 time/);
  assert.match(gpu.performance, /Easing off the GPUNoise and speaker echo removal on the CPU, room echo removal paused/);
  assert.match(gpu.report, /easing off the GPU: noise and speaker echo removal on the CPU, room echo removal paused/);
  assert.match(gpu.report, /NVIDIA GPU use 98 %, late clean-up frames: 240 of 6000/);
  assert.equal(gpu.filter, true);
  console.log('ok - GPU too busy for NVIDIA clean-up: badge, toast once, CPU fallback option, Performance');

  // Switch automatically rules can keep mic clean-up off the GPU while a game runs.
  const ruleMic = await run(`(async () => {
    const before = settings.sceneRules;
    try {
      settings.sceneRules = [{ app: "heavy.exe", scene: "", restore: "", outputs: "", theme: "" }];
      await renderRules();
      const select = document.querySelector('#ruleList select[aria-label="Mic clean-up while it runs"]');
      const options = [...select.options].map((o) => o.textContent);
      select.value = "cpu"; select.dispatchEvent(new Event("change"));
      const saved = settings.sceneRules[0].micCpu;
      // The note in Settings says why while the rule applies.
      const c = MF().chains[0];
      const was = { on: c.on, engine: c.engine, effect: c.effect, aec: c.aec };
      Object.assign(c, { on: true, engine: "nvidia", effect: "denoiser", aec: false });
      openSettings("microphone"); syncMicFx();
      applyMicFxStatus({ chains: { [c.id]: { running: true, gpuEased: { noiseOnCpu: true, paused: false, rule: "heavy.exe" } } } });
      const note = document.querySelector("#micFxEasedNote").textContent;
      settingsDlg.close();
      Object.assign(c, was);
      return { options, saved, note };
    } finally { settings.sceneRules = before; }
  })()`);
  assert.deepEqual(ruleMic.options, ['Mic clean-up as usual', 'Mic clean-up: keep it off the GPU']);
  assert.equal(ruleMic.saved, true);
  assert.equal(ruleMic.note, 'Right now noise removal is on CPU · RNNoise, because heavy.exe is running (Scenes → Switch automatically). Everything goes back to NVIDIA when it closes.');
  console.log('ok - Switch automatically rules can keep mic clean-up off the GPU');

  // Switch the noise removal engine: a shortcut action, and the go-live check's button.
  const engineSwitch = await run(`(async () => {
    const c = MF().chains[0], was = { on: c.on, engine: c.engine, stereo: c.stereo };
    try {
      Object.assign(c, { on: true, engine: "nvidia", stereo: false });
      engine.settings.micFx = settings.micFx;
      const shortcut = ACTIONS.find(([k]) => k === "micengine")?.[1];
      paintGoLive([{ state: "warn", label: "NVIDIA mic clean-up", detail: "Your NVIDIA GPU is already at 97% use.", action: "micCpu", button: "Switch to CPU · RNNoise" }]);
      const button = [...document.querySelectorAll("#goLiveList button")].find((b) => b.textContent === "Switch to CPU · RNNoise");
      button.click();
      await new Promise((r) => setTimeout(r, 50));
      return { shortcut, hasButton: !!button, engineNow: c.engine };
    } finally { Object.assign(c, was); }
  })()`);
  assert.equal(engineSwitch.shortcut, 'Noise removal: NVIDIA or CPU');
  assert.equal(engineSwitch.hasButton, true);
  assert.equal(engineSwitch.engineNow, 'cpu', 'The go-live button moves noise removal to the CPU');
  console.log('ok - noise removal engine switch: shortcut action and go-live button');

  const recents = await run(`(() => {
    openQuickActions();
    quickSearch.value = 'Apps · Audio Flow';
    quickSearch.dispatchEvent(new Event('input'));
    quickSearch.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    const launched = appsDlg.open && !document.querySelector('#appsFlow').hidden;
    appsDlg.close();
    openQuickActions();
    const result = quickList.firstElementChild;
    const saved = JSON.parse(localStorage.getItem(QUICK_RECENT_KEY));
    const recent = result.textContent;
    quickSearch.value = 'crackle';
    quickSearch.dispatchEvent(new Event('input'));
    const search = quickList.firstElementChild.textContent;
    quickDlg.close();
    return { launched, recent, saved, search };
  })()`);
  assert.deepEqual(recents, { launched: true, recent: 'Apps · Audio FlowRecent · Tools', saved: ['Tools:Apps · Audio Flow'], search: 'Crackle doctorTools' });
  console.log('ok - Quick Actions remembers the last command and retains normal search');

  const panelSettings = await run(`(async () => {
    openSettings('appearance');
    const restore = document.querySelector('#setPanelRestore');
    const discord = document.querySelector('#setPanelDiscord');
    const initiallyOff = !restore.checked && !discord.checked;
    restore.click();
    discord.click();
    await saveNow();
    const saved = JSON.parse(localStorage.getItem('sleekmeeter-preview-settings'));
    settingsDlg.close();
    return { initiallyOff, restore: saved.panelRestore, discord: saved.panelDiscord };
  })()`);
  assert.deepEqual(panelSettings, { initiallyOff: true, restore: true, discord: true });
  console.log('ok - tray startup restore and Discord speakers are opt-in settings');

  const discordOsd = await run(`(async () => {
    openSettings('appearance');
    const option = document.querySelector('#setOsdDiscord');
    const master = document.querySelector('#setOsdOn');
    const initiallyOff = !option.checked;
    option.click();
    master.click();
    const disabledWithOsd = option.disabled;
    master.click();
    await saveNow();
    settingsDlg.close();
    return { initiallyOff, disabledWithOsd, saved: JSON.parse(localStorage.getItem('sleekmeeter-preview-settings')).osdDiscord };
  })()`);
  assert.deepEqual(discordOsd, { initiallyOff: true, disabledWithOsd: true, saved: true });
  console.log('ok - Discord speakers in the volume overlay is an opt-in setting');

  // Use only four Potato channels, including two from each group, at 60% scale.
  const panelPreview = await run(`(async () => {
    openSettings('appearance');
    for (const box of document.querySelectorAll('#panelChannelChoices input')) {
      const ch = chans.find(ch => ch.key === box.value);
      if (box.checked !== (ch.i < 2)) box.click();
    }
    for (const [id, value] of [['setPanelLayout', 'columns'], ['setPanelScale', '60']]) {
      const select = document.getElementById(id);
      select.value = value;
      select.dispatchEvent(new Event('change'));
    }
    settings.discord = { on: true };
    await saveNow();
    const preview = document.querySelector('#panelPreview');
    settingsDlg.close();
    return { count: preview.childElementCount, columns: preview.classList.contains('columns'), zoom: Number(preview.style.zoom) };
  })()`);
  assert.deepEqual(panelPreview, { count: 4, columns: true, zoom: 0.6 });
  console.log('ok - the tray channel checklist previews and saves four columns at 60%');
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?panel&edition=3` });
  await sleep(1500);
  const measurePanel = `(() => {
    let size;
    const original = engine.fitPanel;
    engine.fitPanel = async (height, width) => { size = { width, height }; };
    try { fitPanel(); return size; } finally { engine.fitPanel = original; }
  })()`;
  assert.equal(await run(`document.querySelectorAll('#miniView .mini-row:not([hidden])').length`), 4);
  assert.equal(await run(`document.querySelector('#panelDiscordText').textContent`), 'Alex');
  const panelSize = await run(measurePanel);
  assert(panelSize.width >= 260 && panelSize.width <= 300, `four columns at 60% fit a compact width (got ${panelSize.width})`);
  await send('Emulation.setDeviceMetricsOverride', { width: panelSize.width, height: panelSize.height, deviceScaleFactor: 1, mobile: false });
  assert.deepEqual(await run(measurePanel), panelSize, 'the requested dimensions do not depend on the existing window size');
  assert(await run(`document.querySelector('#closePanelBtn').getBoundingClientRect().right <= innerWidth`), 'panel controls fit the requested width');
  console.log('ok - four-column panel fits at 60% from both a large and compact window');

  const speakers = await run(`(() => {
    const text = document.querySelector('#panelDiscordText');
    paintDiscord({ ready: true, channel: 'Squad', selfSpeaking: true, speaking: ['Alex', 'Sam'] });
    const talking = text.textContent;
    paintDiscord({ ready: true, channel: 'Squad', selfSpeaking: false, speaking: ['Alex', 'Sam'] });
    const others = text.textContent;
    paintDiscord({ ready: true, channel: 'Squad', speaking: [] });
    const quiet = text.textContent;
    paintDiscord({ ready: true, channel: '', speaking: ['Stale speaker'] });
    const left = text.textContent;
    return { talking, others, quiet, left };
  })()`);
  assert.deepEqual(speakers, { talking: 'You, Alex, Sam', others: 'Alex, Sam', quiet: 'Nobody talking', left: 'Not in a voice channel' });
  assert.deepEqual(await run(measurePanel), panelSize, 'Discord speaking changes do not resize the panel');
  await run(`settings.panelDiscord = false; applyPanelOptions()`);
  assert(await run(`document.querySelector('#panelDiscord').hidden`));
  assert((await run(measurePanel)).height < panelSize.height);
  console.log('ok - the panel shows live Discord speakers and clears them on leaving voice');

  const panelMic = await run(`(async () => {
    settings.micFx = { chains: [{ id: 'c1', target: 'Strip[0]', on: true, engine: 'nvidia', effect: 'denoiser' }] };
    paintPanelMic({ chains: { c1: { running: true, off: false } } });
    const row = document.querySelector('#panelMic'), text = () => document.querySelector('#panelMicText').textContent;
    const nvidia = { shown: !row.hidden, text: text(), swap: document.querySelector('#panelMicEngine').textContent };
    paintPanelMic({ chains: { c1: { running: true, off: false, gpuEased: { noiseOnCpu: true } } } });
    const eased = text();
    paintPanelMic({ chains: { c1: { running: false, off: true } } });
    const off = { text: text(), toggle: document.querySelector('#panelMicToggle').textContent };
    settings.micFx.chains.push({ id: 'c2', target: 'Strip[1]', on: true, engine: 'cpu' });
    paintPanelMic({ chains: { c1: { running: true }, c2: { running: true } } });
    const many = row.querySelector('b').textContent;
        settings.panelMicFx = false; applyPanelOptions();
    const hidden = row.hidden;
    return { nvidia, eased, off, hidden, many };
  })()`);
  assert.deepEqual(panelMic, {
    nvidia: { shown: true, text: 'On · NVIDIA RTX', swap: 'Use CPU' },
    eased: 'On · CPU for now (GPU busy)',
    off: { text: 'Off', toggle: 'Switch on' },
    hidden: true,
    many: 'Mic clean-up · all mics',
  });
  console.log('ok - the panel shows mic clean-up, its engine and a busy GPU, and hides when switched off');
  await send('Emulation.clearDeviceMetricsOverride');
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await sleep(1500);
  const beta6 = await run(`(async () => {
    const out = {};
    // Volume limit in an output's drawer.
    const bus = chans.find((c) => c.prefix === 'Bus[0]');
    openDrawer(bus);
    await new Promise((r) => setTimeout(r, 200));
    const limit = document.querySelector('#sfxLimit');
    out.limitOptions = [...limit.options].map((o) => o.value).join(',');
    limit.value = '-12'; limit.dispatchEvent(new Event('change'));
    out.limitSaved = settings.soundFx['Bus[0]'].limit;
    out.limitHint = document.querySelector('#sfxAbout').textContent;
    limit.value = 'off'; limit.dispatchEvent(new Event('change'));
    out.limitCleared = !settings.soundFx || !settings.soundFx['Bus[0]'];
    closeDrawer();
    // Listening summary in Level history.
    openHistory();
    await new Promise((r) => setTimeout(r, 300));
    out.listenRows = document.querySelectorAll('#listenStats .hist-row:not(.head)').length;
    out.listenNote = document.querySelector('#listenNote').textContent;
    out.listenFirst = document.querySelector('#listenStats .hist-row:not(.head)').textContent;
    historyDlg.close();
    // CPU speaker echo removal and How do I sound? in mic settings.
    openSettings('microphone');
    await new Promise((r) => setTimeout(r, 300));
    CH().aec = true; syncMicFx();
    const aecEngine = document.querySelector('#micFxAecEngine');
    out.aecEngineShown = !aecEngine.closest('.field').hidden;
    aecEngine.value = 'cpu'; aecEngine.dispatchEvent(new Event('change'));
    out.aecEngineSaved = CH().aecEngine;
    out.soundOut = document.querySelector('#micSoundOut').options.length > 0;
    // Clean-up off on this mic: Record is off too, and says why.
    applyMicFxStatus({ available: true, chains: { [CH().id]: { running: false, off: true } } });
    out.recordWhenOff = document.querySelector('#micSoundRecord').disabled && !document.querySelector('#micSoundOff').hidden;
    applyMicFxStatus({ available: true, chains: { [CH().id]: { running: true, off: false } } });
    out.recordWhenOn = !document.querySelector('#micSoundRecord').disabled && document.querySelector('#micSoundOff').hidden;
    out.playBefore = document.querySelector('#micSoundClean').disabled;
    document.querySelector('#micSoundRecord').click();
    await new Promise((r) => setTimeout(r, 300));
    out.playAfter = document.querySelector('#micSoundClean').disabled;
    out.soundStatus = document.querySelector('#micSoundStatus').textContent;
    settingsDlg.close();
    return out;
  })()`);
  assert.equal(beta6.limitOptions, 'off,-6,-12,-18,-24');
  assert.equal(beta6.limitSaved, '-12');
  assert.match(beta6.limitHint, /never|over −12 dB/);
  assert.equal(beta6.limitCleared, true);
  assert.equal(beta6.listenRows, 2);
  assert.match(beta6.listenNote, /has been loud for 1 h 10 min today/);
  assert.match(beta6.listenFirst, /2 h 15 min/);
  assert.equal(beta6.aecEngineShown, true);
  assert.equal(beta6.aecEngineSaved, 'cpu');
  assert.equal(beta6.soundOut, true);
  assert.equal(beta6.recordWhenOff, true, 'Record waits for mic clean-up to run, and says so');
  assert.equal(beta6.recordWhenOn, true);
  assert.equal(beta6.playBefore, true);
  assert.equal(beta6.playAfter, false, 'a recorded take can be played back');
  assert.match(beta6.soundStatus, /Got it/);
  console.log('ok - volume limit, listening summary, CPU echo removal and How do I sound?');
  const fixes = await run(`(async () => {
    const out = {};
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    // Volume limit working hard: the Sound tab says by how much, in amber past 10 dB.
    settings.soundFx = { 'Bus[0]': { limit: '-12' } };
    openDrawer(chans.find((c) => c.prefix === 'Bus[0]'));
    await wait(200);
    applyMicFxStatus({ ...micFxLast, soundFx: { 'Bus[0]': { running: true, limitDb: 3.2 } } });
    out.gentle = document.querySelector('#sfxStatus').textContent;
    applyMicFxStatus({ ...micFxLast, soundFx: { 'Bus[0]': { running: true, limitDb: 14 } } });
    out.hard = document.querySelector('#sfxStatus').textContent;
    out.hardWarn = document.querySelector('#sfxStatus').dataset.warn;
    // A scene putting back the Sound tab updates the open drawer.
    settings.soundFx = { 'Bus[0]': { limit: '-18', eq: 'bass' } };
    refreshSoundFxFields();
    out.sceneLimit = document.querySelector('#sfxLimit').value + '|' + document.querySelector('#sfxEq').value;
    closeDrawer();
    // Choosing what counts as loud re-reads the counts already kept.
    openHistory();
    await wait(300);
    const loud = document.querySelector('#listenLoud');
    out.loudDefault = loud.value;
    loud.value = '-6'; loud.dispatchEvent(new Event('change'));
    await wait(200);
    out.loudSaved = settings.history.loudDb;
    out.loudRow = document.querySelector('#listenStats .hist-row:not(.head)').textContent;
    out.loudNote = document.querySelector('#listenNote').textContent;
    historyDlg.close();
    // A shortcut can switch the volume limit, defaulting to the first output.
    out.action = ACTIONS.find(([k]) => k === 'volumelimit')?.[1];
    const sel = document.createElement('select'), h = { action: 'volumelimit', target: '' };
    fillTarget(sel, h);
    out.actionTarget = h.target + '|' + sel.options[0].value;
    return out;
  })()`);
  assert.match(fixes.gentle, /turning it down by 3 dB/);
  assert.match(fixes.hard, /by 14 dB.*turn the game or app itself down/);
  assert.equal(fixes.hardWarn, '1');
  assert.equal(fixes.sceneLimit, '-18|bass');
  assert.equal(fixes.loudDefault, '-10');
  assert.equal(fixes.loudSaved, -6);
  assert.match(fixes.loudRow, /15 min/, 'Loud today at -6 dB comes from its own count');
  assert.equal(fixes.loudNote, '', 'Under an hour that loud: no warning');
  assert.equal(fixes.action, 'Volume limit on or off');
  assert.equal(fixes.actionTarget, 'Bus[0]|Bus[0]');
  console.log('ok - volume limit status, scene restore, loud level choice and shortcut');

  await send('Emulation.setDeviceMetricsOverride', { width: 340, height: 120, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/osd.html` });
  await sleep(500);
  const overlay = await run(`(() => {
    const notice = { name: 'Music', gain: -8 };
    const card = document.querySelector('#card'), badge = document.querySelector('#discordSpeakers');
    const visible = el => !el.hidden && el.getBoundingClientRect().height > 0;
    showOsd({ speakers: ['You', 'Alex'], notice });
    const together = visible(badge) && visible(card)
      && badge.getBoundingClientRect().bottom < card.getBoundingClientRect().top
      && document.querySelector('#discordNames').textContent === 'You, Alex'
      && document.querySelector('#value').textContent === '−8.0 dB';
    showOsd({ speakers: ['Alex'] });
    const speakersOnly = visible(badge) && card.hidden && document.querySelector('#discordNames').textContent === 'Alex';
    showOsd({ notice });
    const noticeOnly = visible(card) && badge.hidden;
    showOsd({});
    return { together, speakersOnly, noticeOnly, cleared: card.hidden && badge.hidden };
  })()`);
  assert.deepEqual(overlay, { together: true, speakersOnly: true, noticeOnly: true, cleared: true });
  console.log('ok - Discord speakers and volume notices display together and clear independently');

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
