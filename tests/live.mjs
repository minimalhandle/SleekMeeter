// Live test: runs a build of Sleekmeeter against the real Voicemeeter on this PC and checks the
// features end to end through the same engine calls the window makes.
//
//   node tests/live.mjs [--exe path\to\sleekmeeter.exe] [--keep] [--no-sound]
//
// What it does, and puts back afterwards:
// - Copies the build into a fresh folder in %TEMP%. A copy in its own folder keeps its settings
//   there (settings::app_dir), so your own settings are never touched. It starts from a copy of
//   them (so your mics, outputs and labels are the same), with the usage count off and
//   Sleekmeeter Remote on a test port with a test key.
// - Closes the Sleekmeeter you normally run (only one copy can use Voicemeeter's audio insert),
//   and starts it again at the end, the way Windows starts it. Your startup entry is checked
//   before and after.
// - Plays sound: a test tone through the soundboard (capped by the volume limit under test) and
//   a 4-second recording of your mic back to your headphones or speakers. --no-sound skips both.
// - Opens and closes Notepad once (a Switch automatically rule waits for an app to start).
//
// The window is driven over WebView2's DevTools port, which the build opens on this PC only when
// SLEEKMEETER_DEVTOOLS_PORT is set (main.rs, devtools_port).
// Windows only. Needs Voicemeeter running.
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const opt = (name) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : undefined; };
const exe = path.resolve(opt('--exe') || path.join(root, 'src-tauri', 'target', 'release', 'sleekmeeter.exe'));
const keep = args.includes('--keep');
const sound = !args.includes('--no-sound');
const DEVTOOLS = 9333, REMOTE = 8791;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const results = [];
function record(ok, name, detail = '') {
  results.push({ ok, name, detail });
  console.log(`${ok === true ? 'ok' : ok === 'skip' ? 'skip' : 'not ok'} - ${name}${detail ? ` (${detail})` : ''}`);
}

/* ---------- processes and the startup entry ---------- */

function ps(command) {
  // Ends with exit 0: a Get-Process that finds nothing still fails the command otherwise.
  return execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', `${command}; exit 0`], { encoding: 'utf8' }).trim();
}
function sleekProcesses() {
  const out = ps("Get-Process sleekmeeter -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.Id)|$($_.Path)\" }");
  return out ? out.split(/\r?\n/).map((l) => { const [id, p] = l.split('|'); return { id: Number(id), path: p }; }) : [];
}
/** WebView2 processes still running for a Sleekmeeter window. */
function webviews() {
  return Number(ps("@(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { $_.CommandLine -match 'webview-exe-name=sleekmeeter' }).Count") || 0);
}
function startupEntry() {
  return ps("(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -ErrorAction SilentlyContinue).Sleekmeeter");
}
async function waitFor(check, ms, every = 250) {
  const end = Date.now() + ms;
  for (;;) {
    const v = await check();
    if (v) return v;
    if (Date.now() > end) return v;
    await sleep(every);
  }
}
async function stopInstalled(list) {
  // A copy new enough closes itself cleanly with --quit (it gives Voicemeeter's audio insert back);
  // an older one treats it as "show the window", so it's closed after a few seconds.
  const main = list[0].path;
  try { spawn(main, ['--quit'], { detached: true, stdio: 'ignore' }).unref(); } catch { /* older copy */ }
  const gone = await waitFor(() => sleekProcesses().length === 0, 6000);
  await waitFor(() => webviews() === 0, 15000, 500);
  if (!gone) {
    for (const p of sleekProcesses()) { try { process.kill(p.id); } catch { /* already gone */ } }
    await waitFor(() => sleekProcesses().length === 0, 5000);
    return 'closed (forced: this version has no --quit)';
  }
  return 'closed with --quit';
}

/* ---------- the window, over DevTools ---------- */

class Page {
  constructor(ws) { this.ws = ws; this.id = 0; this.pending = new Map(); ws.onmessage = (m) => this.message(m); }
  /** The first window for which `test` (an expression run in it) is true, waiting up to `ms`. */
  static async open(test, ms = 30000) {
    let found = null;
    await waitFor(async () => {
      let list;
      try { list = await (await fetch(`http://127.0.0.1:${DEVTOOLS}/json`)).json(); } catch { return false; }
      for (const t of list.filter((x) => x.type === 'page' && !/osd\.html/.test(x.url))) {
        const ws = new WebSocket(t.webSocketDebuggerUrl);
        try { await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; }); } catch { continue; }
        const p = new Page(ws);
        if (await p.run(`return !!(${test})`).catch(() => false)) { found = p; return true; }
        p.close();
      }
      return false;
    }, ms, 500);
    if (!found) throw new Error(`No window matched ${test} (is the DevTools port open? SLEEKMEETER_DEVTOOLS_PORT)`);
    return found;
  }
  message(m) {
    const msg = JSON.parse(typeof m.data === 'string' ? m.data : m.data.toString());
    const p = this.pending.get(msg.id);
    if (!p) return;
    this.pending.delete(msg.id);
    if (msg.error) p.rej(new Error(msg.error.message));
    else p.res(msg.result);
  }
  send(method, params = {}) {
    const id = ++this.id;
    this.ws.send(JSON.stringify({ id, method, params }));
    return new Promise((res, rej) => this.pending.set(id, { res, rej }));
  }
  async run(expr) {
    const r = await this.send('Runtime.evaluate', { expression: `(async () => { ${expr} })()`, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      const x = r.exceptionDetails.exception;
      throw new Error(x?.description || (x && 'value' in x ? String(x.value) : '') || r.exceptionDetails.text);
    }
    return r.result.value;
  }
  close() { try { this.ws.close(); } catch { /* closed */ } }
}

/* ---------- a loud test tone for the volume limit ---------- */

function writeTone(file, seconds = 2, db = -9, hz = 1000) {
  const rate = 48000, n = rate * seconds, amp = 10 ** (db / 20) * 32767;
  const buf = Buffer.alloc(44 + n * 2);
  buf.write('RIFF', 0); buf.writeUInt32LE(36 + n * 2, 4); buf.write('WAVE', 8);
  buf.write('fmt ', 12); buf.writeUInt32LE(16, 16); buf.writeUInt16LE(1, 20); buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(rate, 24); buf.writeUInt32LE(rate * 2, 28); buf.writeUInt16LE(2, 32); buf.writeUInt16LE(16, 34);
  buf.write('data', 36); buf.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) {
    const fade = Math.min(1, i / 480, (n - i) / 480);
    buf.writeInt16LE(Math.round(amp * fade * Math.sin((2 * Math.PI * hz * i) / rate)), 44 + i * 2);
  }
  fs.writeFileSync(file, buf);
}

/* ---------- Sleekmeeter Remote ---------- */

let remoteKey = '';
let counted = false;
async function remote(method, url, body) {
  const r = await fetch(`http://127.0.0.1:${REMOTE}${url}`, {
    method, headers: { 'x-key': remoteKey, 'content-type': 'application/json' }, body: body ? JSON.stringify(body) : undefined,
  });
  const text = await r.text();
  if (!r.ok) throw new Error(`${r.status} ${text}`);
  return text ? JSON.parse(text) : {};
}

/* ---------- the run ---------- */

async function main() {
  if (process.platform !== 'win32') throw new Error('The live test runs on Windows only');
  if (!fs.existsSync(exe)) throw new Error(`No build at ${exe}. Build one with: npx tauri build --no-bundle`);
  if (!ps("Get-Process voicemeeter* -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Name")) {
    throw new Error('Start Voicemeeter first');
  }

  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sleekmeeter-live-'));
  const testExe = path.join(dir, 'Sleekmeeter.exe');
  fs.copyFileSync(exe, testExe);
  const userSettings = path.join(process.env.APPDATA, 'Sleekmeeter', 'settings.json');
  const s = fs.existsSync(userSettings) ? JSON.parse(fs.readFileSync(userSettings, 'utf8')) : {};
  remoteKey = `live${Math.random().toString(16).slice(2)}${Date.now().toString(16)}`;
  s.usagePing = false;
  s.remote = { ...(s.remote || {}), on: true, port: REMOTE, key: remoteKey, scope: 'pc' };
  s.sceneRules = [];
  s.history = { ...(s.history || {}), on: true, listening: true };
  // Open the tray panel at start, to check its mic clean-up row.
  s.panelRestore = true;
  s.panelWasOpen = true;
  s.panelMicFx = true;
  const tone = path.join(dir, 'tone.wav');
  writeTone(tone);
  s.soundboard = { ...(s.soundboard || { device: '' }), volume: 100, sounds: [{ name: 'Live test tone', path: tone, volume: 100 }] };
  fs.writeFileSync(path.join(dir, 'settings.json'), JSON.stringify(s, null, 2));

  const before = sleekProcesses();
  const installed = before[0]?.path || path.join(process.env.LOCALAPPDATA, 'Sleekmeeter', 'sleekmeeter.exe');
  const startup = startupEntry();
  let child = null, page = null;
  console.log(`# build: ${exe}\n# test folder: ${dir}\n# your Sleekmeeter: ${before.length ? installed : 'not running'}`);

  try {
    if (before.length) record(true, 'your Sleekmeeter stepped aside', await stopInstalled(before));

    child = spawn(testExe, [], {
      cwd: dir, detached: false, stdio: 'ignore',
      env: { ...process.env, SLEEKMEETER_DEVTOOLS_PORT: String(DEVTOOLS) },
    });
    page = await Page.open('document.readyState === "complete" && !window.SLEEK_FLYOUT && !window.SLEEK_MIXWIN');
    await checks(page, s, dir);
  } finally {
    page?.close();
    // Quit the test build the clean way.
    if (child && child.exitCode === null) {
      spawn(testExe, ['--quit'], { stdio: 'ignore' });
      const quit = await waitFor(() => child.exitCode !== null, 15000);
      record(!!quit, 'sleekmeeter.exe --quit closes the running copy', quit ? '' : 'had to force it');
      if (!quit) child.kill();
    }
    await sleep(1500);
    const listening = path.join(dir, 'listening.json');
    if (fs.existsSync(listening)) {
      const days = JSON.parse(fs.readFileSync(listening, 'utf8')).days || {};
      const today = Object.keys(days).sort().pop();
      record(!!today, 'listening summary saved on quit', today ? `${today}: ${JSON.stringify(days[today])}` : 'no days');
    } else record(counted ? false : 'skip', 'listening summary saved on quit', counted ? 'no listening.json' : 'nothing counted, so nothing to save');
    const log = path.join(dir, 'logs');
    if (fs.existsSync(log)) {
      const files = fs.readdirSync(log).sort();
      if (files.length) fs.copyFileSync(path.join(log, files.at(-1)), path.join(os.tmpdir(), 'sleekmeeter-live-last.log'));
    }
    // Your Sleekmeeter back, the way Windows starts it.
    if (before.length && fs.existsSync(installed)) {
      spawn(installed, ['--autostart'], { detached: true, stdio: 'ignore' }).unref();
      const back = await waitFor(() => sleekProcesses().some((p) => p.path === installed), 15000);
      record(!!back, 'your Sleekmeeter is running again');
    }
    record(startupEntry() === startup, 'startup entry unchanged', startupEntry() || 'none');
    if (!keep) fs.rmSync(dir, { recursive: true, force: true });
    else console.log(`# kept ${dir}`);
  }
}

async function checks(page, seeded, dir) {
  // 1. Voicemeeter
  const connected = await waitFor(() => page.run('return typeof connected !== "undefined" && connected === true && typeof settings === "object"').catch(() => false), 30000, 500);
  record(!!connected, 'connects to Voicemeeter');
  if (!connected) throw new Error('Not connected to Voicemeeter, stopping');
  const info = await page.run('return { version: (await engine.appInfo()).version, edition: settings.edition, chains: (settings.micFx?.chains || []).map((c) => ({ id: c.id, target: c.target, on: c.on, engine: c.engine, aec: c.aec, effect: c.effect, stereo: c.stereo })) }');
  record(true, 'test build started', `v${info.version}, ${info.chains.length} mic chain(s)`);

  const chain = info.chains.find((c) => !c.stereo && /^Strip/.test(c.target));
  const status = () => page.run('return await engine.micFxStatus()');
  const chainStatus = async () => (await status()).chains?.[chain.id] || {};
  const setChain = (fields) => page.run(`Object.assign(settings.micFx.chains.find((c) => c.id === ${JSON.stringify(chain?.id)}), ${JSON.stringify(fields)}); return await saveNow();`);
  const statusUntil = async (test, ms = 20000) => {
    let last = {};
    const ok = await waitFor(async () => { last = await chainStatus(); return test(last); }, ms, 500);
    return { ok: !!ok, last };
  };

  if (!chain) {
    record('skip', 'mic clean-up checks', 'no mono mic chain set up in your settings');
  } else {
    const original = { aec: chain.aec, aecEngine: undefined, on: chain.on, engine: chain.engine };
    await setChain({ aec: true, aecEngine: 'nvidia', on: true });

    // 2. Mic clean-up running, speaker echo removal on NVIDIA.
    let r = await statusUntil((c) => c.running && c.echo === 'nvidia', 40000);
    record(r.ok, 'mic clean-up runs with NVIDIA speaker echo removal', r.last.message);

    // 3. Speaker echo removal on the CPU.
    await setChain({ aecEngine: 'cpu' });
    r = await statusUntil((c) => c.running && c.echo === 'cpu');
    record(r.ok && /speaker echo removal on the CPU/.test(r.last.message), 'speaker echo removal moves to the CPU (WebRTC)', r.last.message);
    const under0 = r.last.underruns || 0;
    await sleep(5000);
    const steady = await chainStatus();
    record((steady.underruns || 0) - under0 <= 5 && steady.echo === 'cpu', 'CPU echo removal keeps up for 5 s', `underruns +${(steady.underruns || 0) - under0}, latency ${steady.latencyMs} ms`);

    // 4. Check my setup reports it.
    const health = await page.run('return await engine.healthCheck()');
    const echoItem = health.find((i) => i.label === 'Speaker echo removal');
    record(echoItem?.state === 'ok' && /CPU/.test(echoItem.detail), 'Check my setup: Speaker echo removal line', echoItem ? `${echoItem.state}: ${echoItem.detail}` : 'missing');

    // ...and says why when it can't run: no output picked for the speakers.
    await page.run('settings.micFx.aecRef = "Bus[99]"; return await saveNow();');
    r = await statusUntil((c) => c.echo == null && /speakers are on/.test(c.message || ''));
    const broken = (await page.run('return await engine.healthCheck()')).find((i) => i.label === 'Speaker echo removal');
    record(r.ok && broken?.state === 'warn', 'Check my setup warns when echo removal can\'t run', broken?.detail);
    await page.run(`settings.micFx.aecRef = ${JSON.stringify(seeded.micFx?.aecRef || 'Bus[0]')}; return await saveNow();`);

    // 5. Back to NVIDIA, then the engine switch (shortcut / Stream Deck action).
    await setChain({ aecEngine: 'nvidia', engine: 'nvidia' });
    await statusUntil((c) => c.running && c.echo === 'nvidia', 30000);
    const to = await page.run('return await engine.micEngine("", "")');
    r = await statusUntil((c) => c.running && /CPU noise removal/.test(c.message || ''));
    const saved = await page.run(`return settings.micFx.chains.find((c) => c.id === ${JSON.stringify(chain.id)}).engine`);
    record(to === 'cpu' && r.ok && saved === 'cpu', 'noise removal engine switch: NVIDIA → CPU (window told)', r.last.message);
    const back = await page.run('return await engine.micEngine("", "nvidia")');
    r = await statusUntil((c) => c.running && !/CPU noise removal/.test(c.message || ''), 30000);
    record(back === 'nvidia' && r.ok, 'noise removal engine switch: back to NVIDIA');

    // 6. A Switch automatically rule keeps clean-up off the GPU while its app runs.
    await page.run('settings.sceneRules = [{ app: "notepad.exe", scene: "", restore: "", micCpu: true }]; return await saveNow();');
    await sleep(2500); // the rules look every 2 s; Notepad must start after they've seen the list
    const notepad = spawn('notepad.exe', [], { detached: true, stdio: 'ignore' });
    r = await statusUntil((c) => c.gpuEased?.rule && c.echo === 'cpu', 20000);
    record(r.ok && /notepad/i.test(r.last.gpuEased?.rule || ''), 'rule: Notepad running keeps noise and echo removal on the CPU', JSON.stringify(r.last.gpuEased));
    try { ps("Get-Process notepad -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt (Get-Date).AddMinutes(-2) } | Stop-Process -Force"); } catch { notepad.kill(); }
    r = await statusUntil((c) => !c.gpuEased && c.echo === 'nvidia', 30000);
    record(r.ok, 'rule: back on NVIDIA when Notepad closes', r.last.message);
    await page.run('settings.sceneRules = []; return await saveNow();');

    // 7. Performance and the go-live check.
    // The GPU reading starts again a second or two after clean-up returns to NVIDIA.
    let perf = null;
    await waitFor(async () => (perf = await page.run('return (await engine.perfStats()).nvidiaGpu'))?.gpuPercent != null, 10000, 1000);
    record(perf?.gpuPercent != null, 'Performance has NVIDIA GPU numbers', perf ? `GPU ${perf.gpuPercent}%, late ${perf.lateLastMinute ?? perf.late ?? '?'}` : 'missing');
    const golive = await page.run('return await engine.goLiveCheck()');
    record(Array.isArray(golive), 'go-live check runs', golive.map((i) => `${i.label}: ${i.state}`).join('; ').slice(0, 300));

    // 8. How do I sound?
    try {
      const t0 = Date.now();
      await page.run(`return await engine.micTakeRecord(${JSON.stringify(chain.id)})`);
      record(Date.now() - t0 > 3500, 'How do I sound? records 4 seconds', `${((Date.now() - t0) / 1000).toFixed(1)} s`);
      if (sound) {
        // A1 first, as the window picks it; Voicemeeter often holds that one (WDM/KS), so try the rest too.
        const outs = await page.run(`const list = physicalPlayback((await engine.soundDevices()).devices || []);
          const a1 = (chans.find((c) => c.prefix === "Bus[0]")?.data?.device || "").toLowerCase();
          const first = list.find((d) => a1 && (d.toLowerCase().includes(a1) || a1.includes(d.toLowerCase())));
          return first ? [first, ...list.filter((d) => d !== first)] : list`);
        const held = [];
        let played = '';
        for (const out of outs) {
          const t1 = Date.now();
          try {
            await page.run(`await engine.micTakePlay(${JSON.stringify(out)}, false); return await engine.micTakePlay(${JSON.stringify(out)}, true);`);
            if (Date.now() - t1 > 7000) { played = out; break; }
          } catch (e) {
            if (!/in use by another program/.test(e.message)) throw e;
            held.push(e.message);
          }
        }
        if (held.length) record(true, 'How do I sound? explains an output Voicemeeter holds', held[0].slice(0, 160));
        if (played || !held.length) record(!!played, 'How do I sound? plays it without and with clean-up', played ? `on ${played}` : `no output played (${outs.length} tried)`);
        else skip('How do I sound? playback', 'every physical output is held by Voicemeeter');
      }
      await page.run('return await engine.micTakeClear()');
    } catch (e) { record(false, 'How do I sound?', e.message); }

    await setChain(original.aecEngine === undefined ? { aec: original.aec, on: original.on, engine: original.engine } : original);
  }

  // 9. Volume limit on A1 (Bus[0]), with the test tone through the soundboard.
  await page.run('settings.soundFx = { ...(settings.soundFx || {}), "Bus[0]": { ...((settings.soundFx || {})["Bus[0]"] || {}), limit: "-24" } }; return await saveNow();');
  const fxUp = await waitFor(async () => (await status()).soundFx?.['Bus[0]']?.running, 15000, 500);
  record(!!fxUp, 'volume limit runs on A1', JSON.stringify((await status()).soundFx?.['Bus[0]']));
  if (sound) {
    await page.run('return await engine.soundPlay("Live test tone")').catch((e) => record(false, 'soundboard plays the test tone', e.message));
    let most = 0;
    const end = Date.now() + 2600;
    while (Date.now() < end) {
      most = Math.max(most, (await status()).soundFx?.['Bus[0]']?.limitDb || 0);
      await sleep(200);
    }
    const levels = await page.run('const h = await engine.historyGet(5); const i = h.keys.indexOf("Bus[0]"); return h.series[i].filter((v) => v != null).slice(-6)');
    record(most > 1, 'volume limit turns the tone down', `by up to ${most.toFixed(1)} dB; A1 peaks last seconds: ${levels.map((v) => v.toFixed(1)).join(', ')} dB`);
    record(Math.max(...levels) <= -23, 'A1 never goes over the −24 dB limit', `loudest ${Math.max(...levels).toFixed(1)} dB on the meter`);
  } else record('skip', 'volume limit with sound', '--no-sound');

  // 10. The volume limit from Sleekmeeter Remote / the Stream Deck.
  try {
    const st0 = (await remote('GET', '/api/state')).soundLimit;
    await remote('POST', '/api/action', { action: 'volumelimit', target: 'Bus[0]' });
    const st1 = (await remote('GET', '/api/state')).soundLimit;
    await sleep(300);
    const win1 = await page.run('return settings.soundFx?.["Bus[0]"]?.limit');
    await remote('POST', '/api/action', { action: 'volumelimit', target: 'Bus[0]' });
    const st2 = (await remote('GET', '/api/state')).soundLimit;
    record(st0['Bus[0]'] === '-24' && st1['Bus[0]'] === 'off' && win1 === 'off' && st2['Bus[0]'] === '-24',
      'volume limit action: off and back on at −24 dB (window told)', `${st0['Bus[0]']} → ${st1['Bus[0]']} → ${st2['Bus[0]']}`);
  } catch (e) { record(false, 'volume limit action through Sleekmeeter Remote', e.message); }

  // 11. Scenes keep the Sound tab.
  const scene = 'Sleekmeeter live test';
  try {
    await page.run(`return await engine.saveScene(${JSON.stringify(scene)})`);
    await page.run('settings.soundFx["Bus[0]"].limit = "-6"; return await saveNow();');
    await page.run(`return await engine.loadScene(${JSON.stringify(scene)})`);
    const restored = await waitFor(() => page.run('return settings.soundFx?.["Bus[0]"]?.limit === "-24"'), 8000, 300);
    const backend = (await page.run('return await engine.getSettings()')).soundFx?.['Bus[0]']?.limit;
    record(!!restored && backend === '-24', 'a scene puts back the volume limit', `window and settings: ${backend}`);
  } catch (e) { record(false, 'a scene puts back the volume limit', e.message); }
  finally { await page.run(`return await engine.deleteScene(${JSON.stringify(scene)})`).catch(() => {}); }

  // 12. Listening summary.
  const listen = await page.run('return await engine.listeningGet()');
  const today = listen.days?.find((d) => d.day === listen.today);
  record(Array.isArray(listen.loudDb) && listen.loudDb.length === 4, 'listening summary reports its loud levels', JSON.stringify(listen.loudDb));
  counted = !!today && Object.values(today.outputs).some((c) => c.length === 5 && c[0] > 0);
  record(counted || (!sound && 'skip'), 'listening summary counts today', today ? JSON.stringify(today.outputs) : 'nothing yet today');

  // 13. The tray panel's mic row (the panel window, when it's been created). The row only shows
  // while clean-up is on for a mic, and the mic checks above have put your own setting back, so
  // switch it on here (and back after): with clean-up normally off, the row is rightly hidden.
  let micOnForPanel = false;
  try {
    const panel = await Page.open('window.SLEEK_FLYOUT === true', 6000).catch(() => null);
    if (!panel) record('skip', 'tray panel mic row', 'the panel window wasn\'t open');
    else if (!chain) { record('skip', 'tray panel mic row', 'no mono mic chain set up in your settings'); panel.close(); }
    else {
      if (!chain.on) { await setChain({ on: true }); micOnForPanel = true; }
      const text = await waitFor(() => panel.run('settings.panelMicFx = true; applyPanelOptions(); const r = document.querySelector("#panelMic"); return !r.hidden && document.querySelector("#panelMicText").textContent'), 8000, 300);
      record(!!text, 'tray panel shows mic clean-up', text || 'hidden');
      panel.close();
    }
  } catch (e) { record(false, 'tray panel mic row', e.message); }
  finally { if (micOnForPanel) await setChain({ on: false }).catch(() => {}); }

  // Leave the copy's Sound tab as it was.
  await page.run(`settings.soundFx = ${JSON.stringify(seeded.soundFx || {})}; return await saveNow();`);
  void dir;
}

main()
  .catch((e) => record(false, 'live test', e.stack || e.message))
  .finally(() => {
    const failed = results.filter((r) => r.ok === false).length;
    console.log(`\n# ${results.filter((r) => r.ok === true).length} passed, ${failed} failed, ${results.filter((r) => r.ok === 'skip').length} skipped`);
    process.exitCode = failed ? 1 : 0;
  });
