// Exercise the actual browser UI with the bundled simulator. No external services.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { resolve, extname } from 'node:path';
import assert from 'node:assert/strict';

const root = resolve('src'), output = resolve('dist/ui-smoke', String(Date.now()));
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
const port = server.address().port;
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', '--remote-debugging-port=9334', `--user-data-dir=${output}/profile`, '--mute-audio', '--window-size=1440,1000', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));
let socket;
try {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch('http://127.0.0.1:9334/json/list')).json()).find(t => t.type === 'page'); } catch {}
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
  const shot = async name => writeFileSync(`${output}/${name}.png`, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  const waitFor = async (expression, message) => {
    for (let i = 0; i < 50; i++) {
      if (await run(expression)) return;
      await sleep(100);
    }
    assert.fail(message);
  };
  await send('Runtime.enable'); await send('Page.enable');
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await sleep(1200);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',theme:'graphite',themeMotion:'off'})); location.reload()`);
  // Use the same browser and simulator, but load each edition as its own page.
  for (const { edition, name, inputs, outputs, routes = outputs } of [
    { edition: 1, name: 'Standard', inputs: 3, outputs: ['A', 'B'], routes: ['A1', 'B1'] },
    { edition: 2, name: 'Banana', inputs: 5, outputs: ['A1', 'A2', 'A3', 'B1', 'B2'] }
  ]) {
    await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=${edition}` });
    await waitFor(`location.search === '?edition=${edition}' && typeof chans !== 'undefined' && chans.some(ch => ch.mixerEl)`, `${name} mixer loads`);
    const mixer = await run(`({
      inputs: chans.filter(ch => ch.kind === 'strip' && ch.mixerEl.isConnected).map(ch =>
        [...ch.mixerEl.querySelectorAll('button.route')].map(button => button.textContent)),
      outputs: chans.filter(ch => ch.kind === 'bus' && ch.mixerEl.isConnected).map(ch => ch.info.id)
    })`);
    assert.deepEqual(mixer, { inputs: Array.from({ length: inputs }, () => routes), outputs }, `${name} mixer channels and routes`);

    const route = "document.querySelector('.strip-routes button.route')";
    const initial = await run(`${route}.getAttribute('aria-pressed')`);
    assert.match(initial, /^(true|false)$/);
    await run(`document.querySelectorAll('dialog[open]').forEach(d => d.close());
      document.querySelector('#scenesBtn').click();
      document.querySelector('#sceneName').value = 'Edition smoke';
      document.querySelector('#sceneSave').requestSubmit();`);
    const saved = `[...document.querySelectorAll('#sceneList button.load')].find(b => b.textContent === 'Edition smoke')`;
    await waitFor(`!!(${saved})`, `${name} saves a scene`);
    await run(`document.querySelector('#scenesDlg').close(); ${route}.click();`);
    await waitFor(`${route}.getAttribute('aria-pressed') !== '${initial}'`, `${name} toggles a route`);
    // The button changes at once, but the scene preview compares against ch.data, which only follows on
    // the mixer's next read from Voicemeeter. Opening the preview before that shows no route change.
    await waitFor(`(() => {
      const button = ${route}, id = button.textContent;
      const ch = chans.find(c => c.kind === 'strip' && c.mixerEl?.contains(button));
      const sent = ch?.data?.[id[0].toLowerCase()]?.[Number(id.slice(1) || '1') - 1];
      return sent != null && !!sent === (button.getAttribute('aria-pressed') === 'true');
    })()`, `${name} mixer reads back the route change`);
    await run(`document.querySelector('#scenesBtn').click()`);
    await waitFor(`!!(${saved})`, `${name} lists the saved scene`);
    await run(`(${saved}).click()`);
    await waitFor(`!document.querySelector('#sceneApply').disabled`, `${name} prepares a scene preview`);
    const routeChange = initial === 'true' ? 'route · off → on' : 'route · on → off';
    assert((await run(`document.querySelector('#sceneChanges').textContent`)).includes(routeChange), `${name} previews the route change`);
    await run(`document.querySelector('#sceneApply').click()`);
    await waitFor(`${route}.getAttribute('aria-pressed') === '${initial}'`, `${name} restores the route`);
    console.log(`PASS: ${name} channels, route buttons, and scene preview and restore.`);
  }
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await waitFor(`location.search === '?edition=3' && typeof chans !== 'undefined' && chans.some(ch => ch.mixerEl)`, 'Potato mixer loads');
  await run(`document.querySelectorAll('dialog[open]').forEach(d=>d.close()); document.querySelector('#settingsBtn').click();
    document.querySelector('#settingsSearch').value='Clean-up'; document.querySelector('#settingsSearch').dispatchEvent(new Event('input',{bubbles:true})); document.querySelector('#micFxFold').open=true;`);
  await sleep(250);
  assert.equal(await run(`document.querySelector('#micFxEngine').value`), 'cpu');
  await run(`document.querySelector('#micFxOn').click(); document.querySelector('#micRiderOn').click();`);
  await sleep(900);
  assert.equal(await run(`document.querySelector('#micRiderOptions').hidden`), false);
  assert.equal(await run(`JSON.parse(localStorage.getItem('sleekmeeter-preview-settings')).micFx.chains[0].rider.on`), true);
  await shot('cpu-and-rider');
  await run(`document.querySelector('#micRiderSection').scrollIntoView({block:'center'})`);
  await shot('rider-controls');
  await run(`document.querySelector('#settingsSearch').value='Talk-over'; document.querySelector('#settingsSearch').dispatchEvent(new Event('input',{bubbles:true}));`);
  await run(`document.querySelector('#duckVoiceAware').click()`);
  await sleep(500);
  assert.equal(await run(`JSON.parse(localStorage.getItem('sleekmeeter-preview-settings')).ducking.voiceAware`), true);
  await shot('voice-ducking');
  await run(`document.querySelector('#settingsDlg').close(); document.querySelector('#scenesBtn').click(); document.querySelector('#scenePartial').click(); document.querySelector('#sceneLevels').click(); document.querySelector('#sceneRoutes').click(); document.querySelector('#sceneName').value='Beta mute only'; document.querySelector('#sceneSave').requestSubmit()`);
  await sleep(500);
  assert.equal(await run(`[...document.querySelectorAll('#sceneList .load')].some(b=>b.textContent==='Beta mute only')`), true);
  await run(`[...document.querySelectorAll('#sceneList .load')].find(b=>b.textContent==='Beta mute only').click()`);
  await sleep(250);
  const preview = await run(`document.querySelector('#sceneChanges').textContent`);
  assert(!preview.includes('also restores the Voicemeeter settings'), 'Partial preview must explain scope correctly');
  assert(!preview.includes('Routing preview is unavailable'), 'Mute-only preview must not request routing data');
  await shot('partial-scene');

  // The volume selector shows mixer names while continuing to save Windows endpoint IDs.
  await run(`(async () => {
    document.querySelectorAll('dialog[open]').forEach(d => d.close());
    const guitar = strips().find(c => displayName(c) === 'Guitar');
    window.originalRouteDevices = engine.appRouteDevices;
    const devices = await engine.appRouteDevices();
    devices.push({ id: 'local-cable-a-16ch', name: 'CABLE-A In 16ch (VB-Audio Cable A)' });
    engine.appRouteDevices = async () => devices;
    await engine.setString(guitar.prefix + '.device.wdm', 'CABLE-A Out 16ch (VB-Audio Cable A)');
    await engine.setString(guitar.prefix + '.Label', 'Music');
    openAppVolumes();
  })()`);
  const discordRoute = `document.querySelector('#appVolList select[aria-label="Discord output"]')`;
  await waitFor(`[...(${discordRoute}?.options || [])].some(o => o.value === 'local-cable-a-16ch' && o.text === 'Music')`, 'Apps lists the named 16-channel cable');
  assert.equal(await run(`${discordRoute}.selectedOptions[0].text`), 'Windows default');
  assert(await run(`[...${discordRoute}.options].some(o => o.text === 'Speakers (Realtek USB Audio)')`));
  await run(`${discordRoute}.value = 'local-cable-a-16ch'; ${discordRoute}.dispatchEvent(new Event('change'))`);
  await waitFor(`settings.appRoutes?.['discord.exe'] === 'local-cable-a-16ch' && !appAssignmentChanges.has('discord.exe')`, 'Choosing Music saves the Windows endpoint');
  await waitFor(`document.querySelector('#appRouteNotice.show')?.textContent.includes('Playing through Music')`, 'The dropdown verifies playback inside the dialog');
  assert.equal(await run(`${discordRoute}.selectedOptions[0].text`), 'Music');
  assert.match(await run(`${discordRoute}.title`), /CABLE-A In 16ch/);
  await run(`engine.setString(strips().find(c => displayName(c) === 'Music').prefix + '.Label', 'Media')`);
  await waitFor(`${discordRoute}.selectedOptions[0].text === 'Media'`, 'Apps updates when a channel is renamed');
  assert.equal(await run(`${discordRoute}.value`), 'local-cable-a-16ch');
  await run(`(async () => {
    engine.apps.find(a => a.exe === 'discord.exe').activeEndpoints = [deviceForChannel(virtualStrips()[1]).id];
    await refreshApps();
  })()`);
  await waitFor(`${discordRoute}.closest('.app-route').textContent.includes('Playing through Discord')`, 'The row shows playback on a different device');
  assert.equal(await run(`${discordRoute}.selectedOptions[0].text`), 'Media');
  await run(`document.querySelector('#appRouteNotice.show .toast-action').click()`);
  await waitFor(`!settings.appRoutes?.['discord.exe'] && ${discordRoute}.value === ''`, 'Undo in the dialog restores the previous route');
  await run(`(async () => {
    const cable = strips().find(c => displayName(c) === 'Media');
    const devices = [
      { id: 'local-cable-a-line', name: 'CABLE-A In 16ch (VB-Audio Virtual Cable A)' },
      { id: 'local-cable-a-speaker', name: 'CABLE-A Input (VB-Audio Virtual Cable A)' },
    ];
    const otherDevices = (await engine.appRouteDevices()).filter(d => !d.name.startsWith('CABLE-A '));
    engine.appRouteDevices = async () => devices.concat(otherDevices);
    await engine.setString(cable.prefix + '.device.mme', 'CABLE-A Output (VB-Audio Virtua');
    openAppVolumes();
  })()`);
  await waitFor(`deviceForChannel(strips().find(c => displayName(c) === 'Media'))?.id === 'local-cable-a-speaker'`, 'Truncated MME name resolves the regular cable endpoint');
  assert.equal(await run(`displayName(channelForDevice('local-cable-a-line'))`), 'Media');
  assert.equal(await run(`assignmentDeviceChanged(channelForDevice('local-cable-a-line'), 'local-cable-a-line')`), false);
  assert.match(await run(`playbackRouteName('local-cable-a-line')`), /Media · CABLE-A In 16ch/);
  await run(`(async () => {
    const cable = strips().find(c => displayName(c) === 'Media');
    await engine.setString(cable.prefix + '.device.wdm', 'CABLE-A Output (VB-Audio Cable A)');
    await engine.setString(cable.prefix + '.Label', 'Guitar');
    engine.appRouteDevices = window.originalRouteDevices;
  })()`);

  await run(`(async () => {
    document.querySelectorAll('dialog[open]').forEach(d => d.close());
    await pollTray();
    const discord = virtualStrips().find(c => displayName(c) === 'Discord');
    const sounds = virtualStrips()[0];
    await engine.setString(sounds.prefix + '.Label', 'Sounds');
    await saveAssignment('discord.exe', discord);
    const app = engine.apps.find(a => a.exe === 'discord.exe');
    const soundsId = deviceForChannel(sounds).id;
    app.endpoints.push(soundsId);
    app.activeEndpoints = [soundsId];
    openAppVolumes('assignments');
  })()`);
  await sleep(350);
  assert.match(await run(`document.querySelector('#appAssignList').textContent`), /discord\.exe → Discord · Windows is playing it on Sounds/);
  await run(`(async () => {
    const app = engine.apps.find(a => a.exe === 'discord.exe');
    app.activeEndpoints = [settings.appRoutes[app.exe]];
    await refreshApps();
  })()`);
  assert.match(await run(`document.querySelector('#appAssignList').textContent`), /discord\.exe → Discord · Routed/);

  await run(`(async () => {
    appsDlg.close();
    settings.appTray = true;
    applyTray();
    const chip = document.querySelector('.app-chip[data-exe="discord.exe"]');
    const sounds = virtualStrips()[0].mixerEl;
    const start = chip.getBoundingClientRect(), target = sounds.getBoundingClientRect();
    const pointer = (type, x, y) => new PointerEvent(type, { bubbles: true, clientX: x, clientY: y });
    chip.dispatchEvent(pointer('pointerdown', start.left + 10, start.top + 10));
    window.dispatchEvent(pointer('pointermove', target.left + 10, target.top + 20));
    window.dispatchEvent(pointer('pointerup', target.left + 10, target.top + 20));
  })()`);
  assert.match(await run(`document.querySelector('#toast').textContent`), /Moving Discord to Sounds|Playing through Sounds/);
  await sleep(300);
  assert.match(await run(`document.querySelector('#toast').textContent`), /Playing through Sounds.*Undo/);
  await run(`document.querySelector('#toast .toast-action').click()`);
  await sleep(150);
  assert.equal(await run(`settings.appRoutes['discord.exe'] === deviceForChannel(virtualStrips()[1]).id`), true);

  await run(`document.querySelector('.app-chip[data-exe="discord.exe"]').click(); document.querySelector('#trayCheckAudioRoute').click()`);
  await sleep(300);
  assert.equal(await run(`document.querySelector('#routeInspectApp').value`), 'discord.exe');
  assert.match(await run(`document.querySelector('#routeInspectResult').textContent`), /Saved destination → Discord.*Playing through → Discord/);

  await run(`(async () => {
    const chip = engine.apps.find(a => a.exe === 'chrome.exe');
    await dropAppAssignment(chip, virtualStrips()[0]);
  })()`);
  assert.match(await run(`document.querySelector('#toast').textContent`), /Saved to Sounds · waiting for audio/);

  // Windows didn't keep the route: say where it still plays.
  await run(`(async () => {
    const { appRouteSet: set, appRouteStored: stored } = engine;
    engine.appRouteSet = async () => {};
    engine.appRouteStored = async () => [];
    const discord = engine.apps.find(a => a.exe === 'discord.exe');
    discord.activeEndpoints = [deviceForChannel(virtualStrips()[0]).id];
    try { await dropAppAssignment(discord, virtualStrips()[1]); }
    finally { Object.assign(engine, { appRouteSet: set, appRouteStored: stored }); }
  })()`);
  assert.match(await run(`document.querySelector('#toast').textContent`), /Saved to Discord · still playing on Sounds/);

  // A stuck app only triggers a Windows output switch after the user chooses Retry now.
  const stuckDrop = (moves, error = '') => run(`(async () => {
    const { appRouteSet: set, appRouteStored: stored, appRouteNudge: nudge } = engine;
    const discord = engine.apps.find(a => a.exe === 'discord.exe');
    const target = deviceForChannel(virtualStrips()[1]).id;
    discord.activeEndpoints = discord.endpoints = [deviceForChannel(virtualStrips()[0]).id];
    window.nudges = 0;
    engine.appRouteSet = async () => {};
    engine.appRouteStored = async () => [target];
    engine.appRouteNudge = async () => {
      window.nudges++;
      if (${JSON.stringify(error)}) throw new Error(${JSON.stringify(error)});
      if (${moves}) discord.activeEndpoints = discord.endpoints = [target];
      return true;
    };
    try {
      await dropAppAssignment(discord, virtualStrips()[1]);
      const retry = [...document.querySelectorAll('#toast .toast-action')].find(button => button.textContent === 'Retry now');
      const offered = Boolean(retry), before = window.nudges;
      retry?.click();
      while (retryingAppRoutes.has(discord.exe)) await new Promise(done => setTimeout(done, 50));
      return { offered, before, after: window.nudges };
    }
    finally { Object.assign(engine, { appRouteSet: set, appRouteStored: stored, appRouteNudge: nudge }); }
  })()`);
  assert.deepEqual(await stuckDrop(true), { offered: true, before: 0, after: 1 });
  assert.match(await run(`document.querySelector('#toast').textContent`), /Discord: Playing through Discord/);
  await stuckDrop(false);
  assert.match(await run(`document.querySelector('#toast').textContent`), /Restart the app to move it \(still playing on Sounds\)/);
  await stuckDrop(false, "Couldn't put Windows' sound output back");
  assert.match(await run(`document.querySelector('#toast').textContent`), /Couldn't put Windows' sound output back/);

  const undoneMove = await run(`(async () => {
    const { appRouteSet: set, appRouteStored: stored, appRouteNudge: nudge } = engine;
    const discord = engine.apps.find(a => a.exe === 'discord.exe');
    const sounds = virtualStrips()[0], target = deviceForChannel(sounds).id;
    const previous = settings.appRoutes[discord.exe];
    discord.activeEndpoints = [previous];
    let undo, retry, nudges = 0;
    engine.appRouteSet = async () => {};
    engine.appRouteStored = async () => { await undo.run(); return [target]; };
    engine.appRouteNudge = async () => { nudges++; return false; };
    try {
      await moveAppAssignment(discord, target, inputReference(sounds, target), 'Sounds', (_, action) => {
        if (Array.isArray(action)) retry = action.find(item => item.label === 'Retry now');
        else if (action) undo = action;
        return () => true;
      });
      await retry.run();
      return { restored: settings.appRoutes[discord.exe] === previous, nudges };
    } finally { Object.assign(engine, { appRouteSet: set, appRouteStored: stored, appRouteNudge: nudge }); }
  })()`);
  assert.deepEqual(undoneMove, { restored: true, nudges: 0 }, 'Undo during a retry skips the Windows output switch');

  const polling = await run(`(async () => {
    const volumes = engine.appVolumes;
    await readAppSessions(true);
    let reads = 0;
    const pending = [];
    engine.appVolumes = () => { reads++; return new Promise(resolve => pending.push(resolve)); };
    invalidateAppSessions();
    try {
      const windowRead = readAppSessions(), trayRead = readAppSessions();
      const shared = windowRead === trayRead && reads === 1;
      invalidateAppSessions();
      pending.shift()([{ exe: 'old.exe' }]);
      await new Promise(done => setTimeout(done, 0));
      pending.shift()([{ exe: 'new.exe' }]);
      const [windowApps, trayApps, cached] = await Promise.all([windowRead, trayRead, readAppSessions()]);
      return { shared, reads, apps: [windowApps[0].exe, trayApps[0].exe, cached[0].exe] };
    } finally { engine.appVolumes = volumes; invalidateAppSessions(); }
  })()`);
  assert.deepEqual(polling, { shared: true, reads: 2, apps: ['new.exe', 'new.exe', 'new.exe'] });

  await run(`(async () => {
    const guitar = strips().find(c => displayName(c) === 'Guitar');
    const devices = (await engine.appRouteDevices()).concat({ id: 'local-cable-b', name: 'CABLE-B Input (VB-Audio Cable B)' });
    engine.appRouteDevices = async () => devices;
    await saveAssignment('game.exe', guitar);
    await saveAssignment('voice.exe', guitar);
    await engine.setString(guitar.prefix + '.device.wdm', 'CABLE-B Output (VB-Audio Cable B)');
    openAppVolumes('assignments');
  })()`);
  await sleep(300);
  assert.match(await run(`document.querySelector('#appAssignList').textContent`), /Guitar now uses CABLE-B Input.*Move assignments to new device/);
  assert.equal(await run(`settings.appRoutes['game.exe'] === settings.appRoutes['voice.exe'] && settings.appRoutes['game.exe'] !== 'local-cable-b'`), true);
  await run(`[...document.querySelectorAll('#appAssignList button')].find(b => b.textContent === 'Move assignments to new device').click()`);
  await sleep(200);
  assert.equal(await run(`settings.appRoutes['game.exe'] === 'local-cable-b' && settings.appRoutes['voice.exe'] === 'local-cable-b'`), true);
  assert.doesNotMatch(await run(`document.querySelector('#appAssignList').textContent`), /Move assignments to new device/);
  assert.deepEqual(errors, [], 'No uncaught browser exceptions');
  console.log('PASS: CPU selection, rider persistence, voice-aware control, partial scenes, app route labels and feedback, undo, route inspection, and device reassignment.');
} finally {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: 999999, method: 'Browser.close' }));
  socket?.close(); edge.kill(); server.close();
}
