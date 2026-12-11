/* Sleekmeeter mixer UI, part 8 of 15: Per-app volume and routing, the apps tray, saved assignments, signal paths and guided tests.
   The parts load in order from index.html as plain scripts sharing one global scope (see
   src/app/README.md), so anything declared at the top of one part is visible in the others. */
"use strict";

/* ---------- volume per app ---------- */
// Windows' own per-app volume (the volume mixer), read once a second while this window is open.
const appsDlg = $("#appsDlg"), appsBtn = $("#appsBtn"), appListEl = $("#appVolList");
const appsFlowVisible = () => appsDlg.open && !$("#appsFlow").hidden;
const selectAppsTab = bindTabs($("#appsTabs"), (tab) => {
  if (!appsDlg.open) return;
  if (tab === "volumes") refreshAppRouteOptions();
  if (tab === "assignments") paintAppAssignments();
  if (tab === "flow") {
    paintAudioFlow();
    refreshRouteTrace();
  } else if ($("#guidedAudio").open) $("#guidedAudio").open = false;
});
const appRows = new Map(); // exe → { el, slider, out, mute, name, live, lockUntil }
let appsTimer = null, appsBusy = false, appsFailed = false;
let appSessionSnapshot = null, appSessionRequest = null, appSessionGeneration = 0;
function invalidateAppSessions() {
  appSessionSnapshot = null;
  appSessionGeneration++;
}
function readAppSessions(fresh = false) {
  if (appSessionRequest) return appSessionRequest;
  if (!fresh && appSessionSnapshot && performance.now() - appSessionSnapshot.at < 900) {
    return Promise.resolve(appSessionSnapshot.list);
  }
  const generation = appSessionGeneration;
  appSessionRequest = engine.appVolumes().finally(() => { appSessionRequest = null; }).then(list => {
    if (generation !== appSessionGeneration) return readAppSessions();
    appSessionSnapshot = { list: list || [], at: performance.now() };
    keepAppNames(appSessionSnapshot.list);
    return appSessionSnapshot.list;
  }, error => {
    if (generation !== appSessionGeneration) return readAppSessions();
    throw error;
  });
  return appSessionRequest;
}
function paintAppSlider(slider) {
  const p = +slider.value;
  slider.style.setProperty("--track-bg", `linear-gradient(to right, var(--amber) ${p}%, var(--rail) ${p}%)`);
}
function sendApp(exe, volume, mute) {
  engine.appVolumeSet(exe, volume, mute).catch((e) => { fail(e); refreshApps(); });
}
const appPending = new Map();
function sendAppVolume(exe, v) {
  if (appPending.has(exe)) { appPending.set(exe, v); return; }
  appPending.set(exe, v);
  setTimeout(() => { const val = appPending.get(exe); appPending.delete(exe); sendApp(exe, val, null); }, 60);
}
let routeDevices = [];
let routeTraceGeneration = 0, routeInspectTarget = "";
function syncRouteInspector(apps) {
  const select = $("#routeInspectApp");
  const selected = routeInspectTarget || select.value;
  const choices = apps.map(({ exe, name }) => [exe, name]);
  if (selected && !apps.some((a) => a.exe === selected)) {
    choices.push([selected, exeName(selected) + " (no active session)"]);
  }
  const signature = JSON.stringify(choices);
  if (select.dataset.apps === signature && selected === select.value) return;
  select.dataset.apps = signature;
  select.replaceChildren(new Option("Choose an app", ""), ...choices.map(([exe, name]) => new Option(name, exe)));
  select.value = choices.some(([exe]) => exe === selected) ? selected : "";
  if (apps.some((a) => a.exe === routeInspectTarget)) routeInspectTarget = "";
  if (!select.value) {
    showRouteTrace([]);
  }
}

let routeTraceDefaults = null;
let routeTraceAt = 0;
let routeTraceRequest = null;
let routeTracePaint = 0;
function showRouteTrace(rows) {
  const result = $("#routeInspectResult");
  const signature = JSON.stringify(rows);
  if (result.dataset.trace === signature) return;
  result.dataset.trace = signature;
  const firstWarning = rows.findIndex((row) => row.warning);
  result.replaceChildren(...rows.map(({ text, warning }, index) => Object.assign(document.createElement("li"), {
    textContent: index === firstWarning ? "Check first · " + text : text,
    className: index === firstWarning ? "route-warning" : warning ? "route-issue" : "",
  })));
}
function paintRouteTrace() {
  const exe = $("#routeInspectApp").value;
  if (!appsFlowVisible() || !exe) return;
  const app = appRows.get(exe)?.session;
  if (!routeTraceAt) { showRouteTrace([{ text: "Reading playback devices…" }]); return; }
  const rows = [];
  const add = (text, warning = false) => rows.push({ text, warning });
  const chosen = settings.appRoutes?.[exe];
  const intended = assignmentInput(exe, chosen);
  add(chosen ? `Saved destination → ${playbackRouteName(chosen, intended)}` : "Saved destination → Windows default",
    assignmentDeviceChanged(intended, chosen));
  if (!app) {
    add("This app has no Windows audio session.");
    showRouteTrace(rows);
    return;
  }
  add(`${app.name} · ${app.volume}%${app.mute ? " · muted in Windows" : app.volume === 0 ? " · volume is zero" : ""}`, app.mute || app.volume === 0);
  const active = livePlaybackEndpoints(app);
  const observed = playbackEndpoints(app);
  const ids = [...new Set(observed.length ? observed : chosen ? [chosen] : routeTraceDefaults?.filter(Boolean) || [])];
  if (!ids.length) add("Windows playback device could not be determined.", true);
  const outputs = chans.filter((c) => c.kind === "bus");
  const anySolo = chans.some((c) => c.kind === "strip" && c.data?.solo);
  for (const id of ids) {
    const device = routeDevices.find((d) => samePlaybackDevice(d.id, id));
    const source = active.length ? "Playing through" : observed.length ? "Idle Windows session" : chosen ? "Saved app route" : "Possible Windows default";
    add(`${source} → ${playbackRouteName(id)}`, !device || !!(active.length && chosen && !samePlaybackDevice(id, chosen)));
    if (!device) continue;
    const input = channelForDevice(device.id);
    if (!connected) { add("Voicemeeter is disconnected.", true); continue; }
    if (!input?.data) { add("No matching Voicemeeter input. This device may play outside the mixer."); continue; }
    const d = input.data;
    const blocked = d.mute ? "muted" : anySolo && !d.solo ? "another input is soloed" : d.gain <= -60 ? "fader at minimum" : "";
    add(`Voicemeeter input → ${displayName(input)}${blocked ? " · " + blocked : ""}`, !!blocked);
    let routed = 0;
    for (const bus of outputs) {
      const name = bus.info.id;
      const on = d[name[0].toLowerCase()]?.[Number(name.slice(1) || "1") - 1];
      if (!on) continue;
      routed++;
      const out = bus.data || {};
      const problem = out.mute ? "muted" : out.gain <= -60 || d.layers?.[bus.i] <= -60 ? "fader at minimum" :
        bus.info.kind === "hw" && !out.device ? "no playback device selected" : "";
      add(`${name} → ${displayName(bus)}${out.device ? " · " + out.device : ""}${problem ? " · " + problem : ""}`, !!problem);
    }
    if (!routed) add("No output routes enabled on this input.", true);
  }

  showRouteTrace(rows);
}
function scheduleRouteTrace() {
  if (!appsFlowVisible() || routeTracePaint) return;
  routeTracePaint = setTimeout(() => { routeTracePaint = 0; paintRouteTrace(); paintAudioFlow(); }, 120);
}
async function refreshRouteTrace(force = false) {
  if (!appsFlowVisible()) return;
  if (!force && Date.now() - routeTraceAt < 3000) { scheduleRouteTrace(); return; }
  if (routeTraceRequest) return routeTraceRequest;
  const generation = routeTraceGeneration;
  const request = Promise.all([engine.appRouteDevices(), engine.appRouteDefaults()])
    .then(([devices, defaults]) => {
      if (generation !== routeTraceGeneration || !appsDlg.open) return;
      if (JSON.stringify(devices || []) !== JSON.stringify(routeDevices)) {
        routeDevices = devices || [];
        refreshAppRouteOptions();
      }
      routeTraceDefaults = defaults;
      routeTraceAt = Date.now();
      paintRouteTrace();
      paintAudioFlow();
      paintAppAssignments();
    })
    .catch((e) => {
      if (generation === routeTraceGeneration && appsDlg.open && !routeTraceAt) showRouteTrace([{ text: String(e), warning: true }]);
    })
    .finally(() => { if (routeTraceRequest === request) routeTraceRequest = null; });
  routeTraceRequest = request;
  return request;
}
$("#routeInspectApp").addEventListener("change", () => {
  routeInspectTarget = "";
  if (!$("#routeInspectApp").value) { showRouteTrace([]); return; }
  paintRouteTrace();
  refreshRouteTrace();
});
$("#routeInspectRefresh").addEventListener("click", async () => {
  await refreshApps();
  await refreshRouteTrace(true);
});
appsDlg.addEventListener("close", () => {
  routeTraceGeneration++;
  routeTraceRequest = null;
  routeInspectTarget = "";
  routeTraceAt = 0;
  clearTimeout(routeTracePaint);
  routeTracePaint = 0;
});
function appRouteOptions() {
  const labels = new Map();
  for (const input of strips()) {
    const device = deviceForChannel(input);
    if (device && !labels.has(device.id)) labels.set(device.id, displayName(input));
  }
  return [{ id: "", label: "Windows default", name: "" },
    ...routeDevices.map(({ id, name }) => ({ id, name, label: labels.get(id) || name }))];
}
function fillRoute(row, choices = appRouteOptions()) {
  const saved = settings.appRoutes?.[row.session.exe] || "";
  const selected = choices.find(({ id }) => samePlaybackDevice(id, saved));
  const options = selected ? choices : [...choices, { id: saved, label: "Chosen device (not found)", name: "" }];
  const signature = JSON.stringify(options);
  const sel = row.route;
  if (row.routeOptions !== signature) {
    row.routeOptions = signature;
    sel.replaceChildren(...options.map(({ id, label, name }) =>
      Object.assign(new Option(label, id), { title: name })));
  }
  const value = selected?.id ?? saved;
  const title = selected?.name || "Which output this app plays to";
  if (sel.value !== value) sel.value = value;
  if (sel.title !== title) sel.title = title;
}
function refreshAppRouteOptions() {
  if (!appsDlg.open || $("#appsVolumes").hidden) return;
  const choices = appRouteOptions();
  for (const [exe, row] of appRows) {
    if (!appAssignmentChanges.has(exe)) fillRoute(row, choices);
  }
}
function appRouteNotice(message, action, duration) {
  return toast(message, action, duration, $("#appRouteNotice"));
}
function makeAppRow(a) {
  const el = document.createElement("div");
  el.className = "app-row";
  el.innerHTML = `<span class="app-name"><i class="live" aria-hidden="true"></i><span class="av" aria-hidden="true"></span><span class="t"></span></span>`
    + `<input type="range" min="0" max="100" step="1"><output></output><button type="button" class="tog mute" aria-pressed="false">Mute</button>`
    + `<div class="app-route"><select class="route" title="Which output this app plays to"></select><small class="app-route-status" hidden></small></div>`;
  const row = { el, slider: $("input", el), out: $("output", el), mute: $(".mute", el), name: $(".t", el), live: $(".live", el), route: $(".route", el), pids: a.pids || [], lockUntil: 0, isMuted: false };
  row.route.setAttribute("aria-label", `${a.name} output`);
  row.route.addEventListener("change", async () => {
    const dev = row.route.value;
    const ch = channelForDevice(dev);
    await moveAppAssignment(row.session, dev, ch && inputReference(ch, dev), dev ? playbackName(dev) : "Windows default", appRouteNotice);
    fillRoute(row);
  });
  row.slider.setAttribute("aria-label", `${a.name} volume`);
  row.slider.addEventListener("input", () => {
    row.lockUntil = Date.now() + 1200;
    row.out.textContent = row.slider.value + "%";
    paintAppSlider(row.slider);
    sendAppVolume(a.exe, +row.slider.value);
  });
  row.slider.addEventListener("dblclick", () => {
    row.slider.value = 100; row.slider.dispatchEvent(new Event("input"));
  });
  row.mute.addEventListener("click", () => {
    row.lockUntil = Date.now() + 1200;
    row.isMuted = !row.isMuted;
    row.mute.setAttribute("aria-pressed", String(row.isMuted));
    el.classList.toggle("muted", row.isMuted);
    sendApp(a.exe, null, row.isMuted);
  });
  return row;
}
function updateAppRow(row, a) {
  row.session = a;
  row.name.textContent = a.name;
  row.name.title = a.exe;
  const av = $(".av", row.el);
  if (av.dataset.exe !== a.exe || !av.classList.contains("has-icon")) {
    av.dataset.exe = a.exe; av.dataset.name = a.name;
    av.style.setProperty("--hue", hueOf(a.exe));
    fillAvatar(av, a.exe, a.name);
  }
  row.pids = a.pids || [];
  row.route.disabled = !row.pids.length;
  row.live.classList.toggle("on", !!a.active);
  row.live.title = a.active ? "Playing sound" : "Not playing right now";
  const status = $(".app-route-status", row.el), saved = settings.appRoutes?.[a.exe];
  const playing = saved ? appAssignmentStatus(saved, a) : null;
  const label = playing?.elsewhere.length
    ? `${playing.confirmed ? "Also playing through" : "Playing through"} ${playing.elsewhere.join(", ")}` : "";
  if (status.textContent !== label) status.textContent = label;
  status.hidden = !label;
  if (Date.now() < row.lockUntil || document.activeElement === row.slider) return;
  row.slider.value = a.volume;
  row.out.textContent = a.volume + "%";
  paintAppSlider(row.slider);
  row.isMuted = !!a.mute;
  row.mute.setAttribute("aria-pressed", String(row.isMuted));
  row.el.classList.toggle("muted", row.isMuted);
}
async function refreshApps(fresh = true) {
  if (appsBusy) return;
  appsBusy = true;
  try {
    const list = await readAppSessions(fresh);
    syncRouteInspector(list);
    const seen = new Set();
    for (const a of list) {
      seen.add(a.exe);
      let row = appRows.get(a.exe);
      if (!row) { row = makeAppRow(a); appRows.set(a.exe, row); appListEl.appendChild(row.el); }
      updateAppRow(row, a);
    }
    for (const [exe, row] of appRows) if (!seen.has(exe)) { row.el.remove(); appRows.delete(exe); }
    refreshAppRouteOptions();
    $("#appVolEmpty").hidden = appRows.size > 0;
    appsFailed = false;
    refreshRouteTrace();
    paintAppAssignments();
  } catch (e) {
    if (!appsFailed) fail(e);
    appsFailed = true;
  } finally { appsBusy = false; }
}
function openAppVolumes(tab = "volumes", destination = "", inspectExe = "") {
  appRows.clear();
  appListEl.textContent = "";
  $("#routeInspectApp").value = "";
  routeInspectTarget = inspectExe;
  syncRouteInspector([]);
  $("#appVolEmpty").hidden = true;
  appsFailed = false;
  assignmentSignature = "";
  assignmentDestination = destination;
  if (!appsDlg.open) appsDlg.showModal();
  selectAppsTab(tab, true);
  refreshApps();
  engine.appRouteDevices().then((d) => {
    routeDevices = d || [];
    rememberAssignmentInputs();
    refreshAppRouteOptions();
    paintAppAssignments();
  }).catch(() => {});
  clearInterval(appsTimer);
  appsTimer = setInterval(() => refreshApps(false), 1000);
}
appsDlg.addEventListener("close", () => {
  clearInterval(appsTimer); appsTimer = null;
  $("#appRouteNotice").classList.remove("show");
});
appsDlg.addEventListener("click", (e) => { if (e.target === appsDlg) appsDlg.close(); });


/* ---------- apps tray: drag an app onto a channel (like Wave Link) ---------- */
// Voicemeeter's virtual inputs are Windows playback devices, so "putting an app on a channel"
// means pointing that app's output at the channel's device. Routes are remembered by program
// name and put back when the program starts again.
const trayEl = $("#appTray"), trayAppsEl = $("#trayApps"), trayEmpty = $("#trayEmpty");
let trayRunning = []; // from the last poll: [{exe, name, pids, active}]
let trayTimer = null, trayBusy = false, trayPolls = 0, trayListening = false;

const virtualStrips = () => chans.filter((c) => c.kind === "strip" && !isHw(c));
// Which Windows playback device feeds a channel?
//  - Voicemeeter's own virtual inputs, in order: VAIO, AUX, then VAIO3 (Potato).
//  - A hardware input that listens to a virtual cable (VB-Cable): the cable's "Input" playback
//    device is the other end of that cable, so an app played into it arrives on this channel.
const adapterOf = (name) => { const m = /\(([^)]+)\)\s*$/.exec(name || ""); return m ? m[1].trim().toLowerCase() : ""; };
// The VAIO driver numbers its playback pins 1-5 for the hardware strips (the VAIO extension's
// "Voicemeeter In N") and 6-8 for Voicemeeter Input, AUX and VAIO3. The backend reads that
// number as `slot`, which survives the endpoint being renamed in Windows.
const slotDevice = (slot) => routeDevices.find((d) => d.slot === slot)
  || (!routeDevices.some((d) => d.slot) && routeDevices.find((d) => new RegExp(`^voicemeeter\\s+in\\s+${slot}\\b`, "i").test(d.name)))
  || null;
function deviceForChannel(ch) {
  if (ch.kind !== "strip") return null;
  if (!isHw(ch)) {
    const at = virtualStrips().indexOf(ch);
    if (at < 0 || at > 2) return null;
    const vm = routeDevices.filter((d) => /voicemeeter/i.test(d.name) && !d.slot);
    const label = [/^voicemeeter\s+input\b/i, /^voicemeeter\s+aux\s+input\b/i, /^voicemeeter\s+vaio3\s+input\b/i][at];
    return slotDevice(6 + at) || vm.find((d) => label.test(d.name)) || null;
  }
  const dev = (ch.data && ch.data.device) || "";
  const extension = ch.i < 5 ? slotDevice(ch.i + 1) : null;
  if (!/cable|vb-?audio/i.test(dev) || /voicemeeter/i.test(dev)) return extension || null;
  const render = routeDevices.filter((d) => !/voicemeeter/i.test(d.name));
  const heard = adapterOf(dev);
  const sameName = dev.toLowerCase().replace(/\b(output|out)\b/, (part) => part === "out" ? "in" : "input");
  const letter = (n) => { const m = /cable[\s-]*([a-z])\b/i.exec(n || ""); return m ? m[1].toLowerCase() : ""; };
  // MME can truncate the adapter text after 31 characters. Match the full pin name
  // before falling back to a letter shared by multiple playback endpoints.
  const byPrefix = !heard && dev.includes("(") && render.filter((d) => d.name.toLowerCase().startsWith(sameName));
  return render.find((d) => d.name.toLowerCase() === sameName)
    || (byPrefix?.length === 1 && byPrefix[0])
    || (heard && render.find((d) => adapterOf(d.name) === heard))
    || (letter(dev) && render.find((d) => letter(d.name) === letter(dev)))
    || extension || null;
}
const samePlaybackDevice = (a, b) => (a || "").toLowerCase() === (b || "").toLowerCase();
function sameCablePlaybackPins(a, b) {
  const standard = (name) => name?.toLowerCase().replace(/^(cable(?:-[a-z])?) in 16ch(?= \()/, "$1 input");
  return !!a && !!b && /^cable(?:-[a-z])? input \(vb-audio /i.test(standard(a.name)) && standard(a.name) === standard(b.name);
}
function channelForDevice(id) {
  if (!id) return null;
  const device = routeDevices.find((d) => samePlaybackDevice(d.id, id));
  return chans.find((c) => samePlaybackDevice(deviceForChannel(c)?.id, id))
    || chans.find((c) => sameCablePlaybackPins(deviceForChannel(c), device)) || null;
}
const displayNameSafe = (ch) => ch ? displayName(ch) : "";
const playbackName = (id) => displayNameSafe(channelForDevice(id)) ||
  routeDevices.find((d) => samePlaybackDevice(d.id, id))?.name || "an unavailable device";
function playbackRouteName(id, input = channelForDevice(id)) {
  const device = routeDevices.find((d) => samePlaybackDevice(d.id, id));
  return input && device ? `${displayName(input)} · ${device.name}` : displayNameSafe(input) || playbackName(id);
}
// Old sessions can linger on a device after an app moves. Prefer the currently active streams.
const livePlaybackEndpoints = (app) => app?.activeEndpoints || (app?.active ? app.endpoints || [] : []);
const playbackEndpoints = (app) => livePlaybackEndpoints(app).length ? livePlaybackEndpoints(app) : app?.endpoints || [];

/* ---------- saved app assignments ---------- */
const appAssignments = $("#appAssignments");
let assignmentSignature = "", assignmentDestination = "";
const inputReference = (ch, id) => ({ id, edition: layout.edition, strip: ch.prefix });
function assignmentInput(exe, id) {
  const saved = settings.appRouteInputs?.[exe];
  if (id && saved?.edition === layout?.edition && samePlaybackDevice(saved.id, id)) {
    return strips().find((c) => c.prefix === saved.strip) || channelForDevice(id);
  }
  return channelForDevice(id);
}
function assignmentDeviceChanged(ch, id) {
  if (!connected || !ch?.data || !id) return false;
  const device = deviceForChannel(ch);
  return !samePlaybackDevice(device?.id, id) && !sameCablePlaybackPins(device, routeDevices.find((d) => samePlaybackDevice(d.id, id)));
}
function rememberAssignmentInputs() {
  if (!connected) return;
  const inputs = settings.appRouteInputs || (settings.appRouteInputs = {});
  let changed = false;
  for (const [exe, id] of Object.entries(settings.appRoutes || {})) {
    if (!id || samePlaybackDevice(inputs[exe]?.id, id)) continue;
    const ch = channelForDevice(id);
    if (!ch) continue;
    inputs[exe] = inputReference(ch, id);
    changed = true;
  }
  if (changed) saveSettings();
}
function appAssignmentStatus(id, app) {
  const live = livePlaybackEndpoints(app);
  const elsewhere = live.filter((ep) => !samePlaybackDevice(ep, id)).map(playbackName);
  return { live, elsewhere, confirmed: live.some((ep) => samePlaybackDevice(ep, id)) };
}
// Windows has the route stored for every process of the app that has sound open, yet the app
// still plays elsewhere: it picked its device itself (as many games do) and only moves when it
// reopens its sound, usually on a restart. Sending the route again can't help then.
async function routeHeldByWindows(pids, id) {
  if (!id || !pids?.length) return false;
  const stored = await engine.appRouteStored(pids).catch(() => []);
  return stored.length > 0 && stored.every((ep) => samePlaybackDevice(ep, id));
}
// Windows holds the route but the app hasn't moved: switch Windows' output away and back so an
// app that follows the default reopens its sound, landing on its route. Resolves to the
// app's status afterwards, or null when nothing could be tried.
async function nudgeOntoRoute(exe, id, stillCurrent = () => true) {
  if (!await engine.appRouteNudge()) return null;
  invalidateAppSessions();
  let status = null;
  for (const delay of [400, 600, 1000]) {
    await new Promise((resolve) => setTimeout(resolve, delay));
    if (!stillCurrent()) return null;
    const session = (await readAppSessions(true).catch(() => [])).find((a) => a.exe === exe);
    status = appAssignmentStatus(id, session);
    if (status.confirmed && !status.elsewhere.length) break;
  }
  return status;
}
const appAssignmentChanges = new Set(), movingInputAssignments = new Set(), retryingAppRoutes = new Set();
async function retryAppRoute(exe, id, input, target, notice = toast) {
  const stillCurrent = () => !appAssignmentChanges.has(exe) && samePlaybackDevice(settings.appRoutes?.[exe], id);
  if (!stillCurrent() || retryingAppRoutes.has(exe)) return;
  retryingAppRoutes.add(exe);
  const name = exeName(exe);
  try {
    const session = (await readAppSessions(true)).find(a => a.exe === exe);
    if (!stillCurrent()) return;
    const { live, elsewhere } = appAssignmentStatus(id, session);
    if (!live.length) { notice(`${name}: Saved to ${target} · waiting for audio`); return; }
    if (!elsewhere.length) { notice(`${name}: Playing through ${target}`); return; }
    const held = await routeHeldByWindows(session.pids, id);
    if (!stillCurrent()) return;
    if (!held) { await moveAppAssignment(session, id, input, target, notice); return; }
    notice(`${name}: Reopening audio through ${target}…`);
    const after = await nudgeOntoRoute(exe, id, stillCurrent);
    if (!stillCurrent()) return;
    notice(after?.confirmed && !after.elsewhere.length ? `${name}: Playing through ${target}`
      : `${name}: Restart the app to move it (still playing on ${(after?.elsewhere.length ? after.elsewhere : elsewhere).join(", ")})`, null, 7000);
  } catch (err) { if (stillCurrent()) notice(String(err), null, 7000); }
  finally { retryingAppRoutes.delete(exe); }
}
function paintAppAssignments() {
  if (!appsDlg.open || appAssignments.hidden) return;
  const destinations = chans.filter((c) => deviceForChannel(c));
  const routes = Object.entries(settings.appRoutes || {}).map(([exe, id]) => {
    const input = assignmentInput(exe, id);
    return { exe, id, input, name: displayNameSafe(input), changed: assignmentDeviceChanged(input, id),
      ...appAssignmentStatus(id, appRows.get(exe)?.session) };
  });
  const signature = JSON.stringify([routeDevices.map((d) => d.id), destinations.map((c) => [c.prefix, displayName(c), deviceForChannel(c).id]),
    routes.map(({ exe, id, name, changed, elsewhere, confirmed }) => [exe, id, name, changed, elsewhere, confirmed])]);
  if (signature === assignmentSignature) return;
  assignmentSignature = signature;
  const select = $("#appAssignChannel"), previous = assignmentDestination || select.value;
  select.replaceChildren(new Option("Choose an input", ""), ...destinations.map((c) => new Option(displayName(c), c.prefix)));
  if (destinations.some((c) => c.prefix === previous)) {
    select.value = previous;
    assignmentDestination = "";
  }
  const changedInputs = new Set(routes.filter((r) => r.changed).map((r) => r.input));
  const notices = [...changedInputs].map((ch) => {
    const item = document.createElement("li");
    const device = deviceForChannel(ch);
    item.dataset.warn = "1";
    item.append(document.createTextNode(device ? `${displayName(ch)} now uses ${device.name}.` : `${displayName(ch)} has no available playback device.`));
    if (device) {
      const move = Object.assign(document.createElement("button"), { className: "btn", type: "button", textContent: "Move assignments to new device" });
      move.addEventListener("click", async () => {
        move.disabled = true;
        try { await moveInputAssignments(ch); } finally { move.disabled = false; }
      });
      item.append(move);
    }
    return item;
  });
  $("#appAssignList").replaceChildren(...notices, ...routes.map(({ exe, id, input, name, changed, elsewhere, confirmed }) => {
    // A device Windows no longer has (often a virtual cable driver reinstalled with a new ID) and
    // no input remembered for it: the app can't play anywhere until it's assigned again.
    const gone = id && !input && routeDevices.length && !routeDevices.some((d) => samePlaybackDevice(d.id, id));
    const state = !id ? "Waiting to reset to Windows default"
      : gone ? "Its playback device no longer exists. Assign it to an input again"
      : changed ? `Assigned to previous device · ${playbackName(id)}`
      : elsewhere.length ? `Windows is ${confirmed ? "also " : ""}playing it on ${elsewhere.join(", ")}`
      : confirmed ? "Routed" : "Saved · waiting for audio";
    const item = document.createElement("li");
    item.append(document.createTextNode(`${exe} → ${name || (id ? playbackName(id) : "Windows default")} · ${state}`));
    if (changed || gone || (id && elsewhere.length)) item.dataset.warn = "1";
    if (id && input && !changed && elsewhere.length) {
      const fix = Object.assign(document.createElement("button"), { className: "btn", type: "button", textContent: "Retry now" });
      fix.setAttribute("aria-label", `Retry playback for ${exe} on ${name}`);
      fix.title = "May briefly interrupt audio in other apps";
      fix.setAttribute("aria-description", fix.title);
      fix.addEventListener("click", async () => {
        fix.disabled = true;
        try { await retryAppRoute(exe, id, inputReference(input, id), name, appRouteNotice); }
        finally { fix.disabled = false; }
      });
      item.append(fix);
    }
    const remove = Object.assign(document.createElement("button"), { className: "btn", type: "button", textContent: "Remove" });
    remove.setAttribute("aria-label", `Remove assignment for ${exe}`);
    remove.addEventListener("click", () => saveAssignment(exe, null));
    if (id) item.append(remove);
    return item;
  }));
}
async function applyAppAssignment(exe, id, input, onError = fail) {
  if (appAssignmentChanges.has(exe)) return false;
  appAssignmentChanges.add(exe);
  try {
    const routes = settings.appRoutes || (settings.appRoutes = {});
    const inputs = settings.appRouteInputs || (settings.appRouteInputs = {});
    const pids = (await readAppSessions(true)).find((app) => app.exe === exe)?.pids || [];
    if (pids.length) {
      await engine.appRouteSet(pids, id);
      invalidateAppSessions();
    }
    if (id) routes[exe] = id;
    else if (pids.length || !window.__TAURI__) delete routes[exe];
    else routes[exe] = "";
    if (input) inputs[exe] = input;
    else delete inputs[exe];
    if (!await saveNow()) return false;
    const row = appRows.get(exe);
    if (row) fillRoute(row);
    paintAppAssignments(); paintTray(); paintStripApps(); scheduleRouteTrace();
    if (appsDlg.open) refreshApps();
    return true;
  } catch (e) { onError(e); return false; }
  finally { appAssignmentChanges.delete(exe); }
}
async function saveAssignment(exe, destination) {
  const device = destination && deviceForChannel(destination);
  if (destination && !device) { toast("This input has no available Windows playback device"); return false; }
  if (!await applyAppAssignment(exe, device?.id || "", device && inputReference(destination, device.id))) return false;
  toast(device ? `${exeName(exe)} assigned to ${displayName(destination)}.`
    : settings.appRoutes?.[exe] === "" ? "Will restore the Windows default when the app plays audio" : "App assignment removed");
  return true;
}
async function moveInputAssignments(ch) {
  const id = deviceForChannel(ch)?.id;
  if (!id || movingInputAssignments.has(ch)) return;
  const routes = Object.entries(settings.appRoutes || {}).filter(([exe, saved]) =>
    assignmentInput(exe, saved) === ch && assignmentDeviceChanged(ch, saved));
  movingInputAssignments.add(ch);
  let moved = 0;
  try {
    for (const [exe, saved] of routes) {
      if (settings.appRoutes[exe] !== saved || !samePlaybackDevice(deviceForChannel(ch)?.id, id)) continue;
      if (await applyAppAssignment(exe, id, inputReference(ch, id))) moved++;
    }
  } finally {
    movingInputAssignments.delete(ch);
  }
  if (moved) toast(`Moved ${moved} of ${routes.length} assignments to ${displayName(ch)}’s new device.`);
}

let dropSequence = 0;
async function dropAppAssignment(app, ch) {
  const device = ch && deviceForChannel(ch);
  if (ch && !device) { toast(whyNot(ch)); return; }
  const id = device?.id || "";
  return moveAppAssignment(app, id, ch && inputReference(ch, id), ch ? displayName(ch) : "Windows default");
}
async function moveAppAssignment(app, id, input, target, notice = toast) {
  const { exe, name } = app;
  if (appAssignmentChanges.has(exe)) return;
  const previous = settings.appRoutes?.[exe] || "";
  const previousInput = settings.appRouteInputs?.[exe];
  const changed = !samePlaybackDevice(id, previous) || (input && previousInput && input.strip !== previousInput.strip);
  const sequence = ++dropSequence;
  const stillCurrent = () => sequence === dropSequence && !appAssignmentChanges.has(exe) && samePlaybackDevice(settings.appRoutes?.[exe], id);
  const onError = (e) => {
    const message = String(e?.message || e);
    notice(message, null, 7000);
    engine.log("warn", message).catch(() => {});
  };
  notice(`Moving ${name} to ${target}…`);
  if (!await applyAppAssignment(exe, id, input, onError) || sequence !== dropSequence) return;
  const action = changed && { label: "Undo", run: async () => {
    const current = settings.appRouteInputs?.[exe];
    if (!samePlaybackDevice(settings.appRoutes?.[exe], id) || current?.strip !== input?.strip) {
      notice(`${name}’s assignment has changed again.`);
      return;
    }
    if (await applyAppAssignment(exe, previous, previousInput, onError)) notice(`Restored ${name}’s previous assignment.`);
  } };
  if (!id) {
    notice(settings.appRoutes?.[exe] === "" ? `${name}: Windows default saved · waiting for audio` : `${name} set to Windows default`, action);
    return;
  }
  const waiting = `${name}: Saved to ${target} · waiting for audio`;
  const update = notice(`${name}: Checking playback through ${target}…`, action, action ? 12000 : 7000);
  const delays = [0, 450, 650, 900, 1100];
  for (const [attempt, delay] of delays.entries()) {
    const lastAttempt = attempt === delays.length - 1;
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    if (!stillCurrent()) return;
    try {
      const session = (await readAppSessions(true)).find((a) => a.exe === exe);
      if (!stillCurrent()) return;
      const { live, confirmed, elsewhere } = appAssignmentStatus(id, session);
      if (!live.length) update(waiting);
      else if (confirmed) {
        update(`${name}: Playing through ${target}${elsewhere.length ? ` · also on ${elsewhere.join(", ")}` : ""}`);
        if (!elsewhere.length) return;
      }
      if (lastAttempt && elsewhere.length) {
        const message = `${name}: Saved to ${target} · ${confirmed ? "also" : "still"} playing on ${elsewhere.join(", ")}`;
        if (update(message)) notice(`${message}. Retry may briefly interrupt other audio.`, [action, {
          label: "Retry now", run: () => retryAppRoute(exe, id, input, target, notice),
        }].filter(Boolean));
      }
    } catch (_) {
      if (lastAttempt && stillCurrent()) update(`${name}: Saved to ${target} · could not verify playback`);
    }
  }
}
engine.onAppRouteReset((exe) => {
  if (settings.appRoutes?.[exe] !== "") return;
  delete settings.appRoutes[exe];
  paintAppAssignments(); paintTray(); paintStripApps(); scheduleRouteTrace();
}).catch(() => {});
$("#appAssignBrowse").addEventListener("click", () => $("#appAssignFile").click());
$("#appAssignFile").addEventListener("change", (e) => {
  if (e.target.files[0]) $("#appAssignName").value = e.target.files[0].name;
  e.target.value = "";
});
$("#appAssignForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  const name = $("#appAssignName"), exe = name.value.trim().toLowerCase();
  if (!/^[^\\/:*?"<>|\u0000-\u001f]+\.exe$/i.test(exe)) { toast("Enter a Windows executable filename such as game.exe"); name.focus(); return; }
  const dest = chans.find((c) => c.prefix === $("#appAssignChannel").value);
  if (!dest) return;
  const submit = $('button[type="submit"]', e.currentTarget);
  submit.disabled = true;
  try { await saveAssignment(exe, dest); } finally { submit.disabled = false; }
});

/* ---------- live signal paths ---------- */
const flowGraph = $("#audioFlowGraph"), flowPaths = $("#audioFlowPaths");
let flowSignature = "", flowFocus = "", flowEdges = [], flowNodes = new Map();
function drawFlowPaths() {
  if (!appsFlowVisible()) return;
  const kept = new Set(flowFocus ? [flowFocus] : flowNodes.keys());
  for (const direction of [0, 1]) {
    const walk = flowFocus ? [flowFocus] : [];
    const seen = new Set(walk);
    while (walk.length) {
      const next = walk.pop();
      for (const edge of flowEdges) {
        if (edge[direction] !== next || seen.has(edge[1 - direction])) continue;
        const node = edge[1 - direction];
        kept.add(node); seen.add(node); walk.push(node);
      }
    }
  }
  for (const [id, node] of flowNodes) {
    node.classList.toggle("dim", !kept.has(id));
    node.setAttribute("aria-pressed", String(id === flowFocus));
  }
  const { left, top } = flowGraph.getBoundingClientRect();
  flowPaths.replaceChildren(...flowEdges.flatMap(([from, to, issue]) => {
    const a = flowNodes.get(from)?.getBoundingClientRect(), b = flowNodes.get(to)?.getBoundingClientRect();
    if (!a || !b) return [];
    const x = a.right - left, y = a.top + a.height / 2 - top;
    const xx = b.left - left, yy = b.top + b.height / 2 - top;
    const mid = (x + xx) / 2;
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", `M${x} ${y} C${mid} ${y} ${mid} ${yy} ${xx} ${yy}`);
    if (issue) path.classList.add("issue");
    if (!kept.has(from) || !kept.has(to)) path.classList.add("dim");
    return [path];
  }));
}
function paintAudioFlow() {
  if (!appsFlowVisible()) return;
  $("#audioFlowStatus").textContent = routeTraceAt ? "" : "Reading Windows playback devices…";
  const columns = [[], [], []], edges = [];
  const strips = chans.filter((c) => c.kind === "strip"), outputs = chans.filter((c) => c.kind === "bus");
  const solo = strips.some((c) => c.data?.solo);
  const issues = new Map();
  for (const input of strips) {
    const d = input.data || {};
    const issue = !connected ? "Voicemeeter disconnected" : d.mute ? "Muted" : solo && !d.solo ? "Other input soloed" :
      d.gain <= MIN_DB ? "Fader at minimum" : isHw(input) && !d.device ? "No input device" : "";
    issues.set(input.prefix, issue);
    const sends = outputs.filter((b) => d[b.info.id[0].toLowerCase()]?.[+(b.info.id.slice(1) || 1) - 1]);
    columns[1].push([input.prefix, displayName(input), issue || (!sends.length ? "No output routes" : d.device || "Virtual input"), !!issue || !sends.length]);
    for (const bus of sends) edges.push([input.prefix, bus.prefix, !!issue || !!bus.data?.mute || bus.data?.gain <= MIN_DB ||
      d.layers?.[bus.i] <= MIN_DB || (isHw(bus) && !bus.data?.device)]);
  }
  for (const bus of outputs) {
    const d = bus.data || {};
    const issue = !connected ? "Voicemeeter disconnected" : d.mute ? "Muted" : d.gain <= MIN_DB ? "Fader at minimum" : isHw(bus) && !d.device ? "No playback device" : "";
    columns[2].push([bus.prefix, `${bus.info.id} · ${displayName(bus)}`, issue || d.device || "Virtual output", !!issue]);
  }
  const assigned = settings.appRoutes || {}, direct = new Set();
  const programs = new Map([...appRows].map(([exe, row]) => [exe, row.session]));
  for (const exe of Object.keys(assigned)) if (!programs.has(exe)) programs.set(exe, { name: exeName(exe), waiting: true });
  for (const [exe, a] of programs) {
    const observed = playbackEndpoints(a);
    const ids = observed.length ? observed : assigned[exe] ? [assigned[exe]] : routeTraceDefaults?.filter(Boolean) || [];
    const state = a.waiting ? "Waiting for audio session" : a.mute ? "Muted in Windows" : a.volume === 0 ? "Volume is zero" :
      observed.length ? (a.active ? "Playing" : "Idle") : assigned[exe] ? "Saved route" : ids.length ? "Possible Windows default" : "Playback device unknown";
    columns[0].push([exe, a.name, state, !!(a.waiting || a.mute || a.volume === 0 || !observed.length)]);
    for (const id of new Set(ids)) {
      const device = routeDevices.find((d) => d.id.toLowerCase() === id.toLowerCase());
      const input = device && channelForDevice(device.id);
      const target = input?.prefix || `endpoint:${id}`;
      if (!input && !direct.has(target)) {
        direct.add(target);
        columns[2].push([target, device?.name || "Unavailable playback device", device ? "Direct Windows playback" : "Disconnected", !device]);
      }
      edges.push([exe, target, !observed.length || !!a.mute || a.volume === 0 || !device || !!issues.get(target)]);
    }
  }
  const signature = JSON.stringify([columns, edges]);
  if (signature === flowSignature) return;
  flowSignature = signature;
  flowEdges = edges;
  const keyboard = [...flowNodes].find(([, node]) => node === document.activeElement)?.[0];
  flowNodes = new Map();
  columns.forEach((list, i) => {
    const column = $([`#flowApps`, `#flowInputs`, `#flowOutputs`][i]);
    column.replaceChildren(...list.map(([id, title, detail, issue]) => {
      const button = Object.assign(document.createElement("button"), { className: `btn flow-node${issue ? " issue" : ""}`, type: "button", textContent: title });
      button.append(Object.assign(document.createElement("span"), { textContent: detail }));
      button.addEventListener("click", () => { flowFocus = flowFocus === id ? "" : id; drawFlowPaths(); });
      flowNodes.set(id, button);
      return button;
    }));
  });
  if (!flowNodes.has(flowFocus)) flowFocus = "";
  flowNodes.get(keyboard)?.focus({ preventScroll: true });
  drawFlowPaths();
}
new ResizeObserver(drawFlowPaths).observe(flowGraph);
/* ---------- guided audio tests inside the route inspector ---------- */
const guided = $("#guidedAudio"), guidedMonitor = $("#guidedMonitor"), guidedMic = $("#guidedMic");
const guidedInputs = ["game", "chat", "stream"].map((kind) => $(`#guided${kind[0].toUpperCase() + kind.slice(1)}`));
const guidedStatus = $("#guidedStatus");
let guidedBusy = false, guidedTake = false, guidedEpoch = 0, guidedCapture = "";
function paintGuidedControls() {
  for (const [i, id] of ["guidedGameRun", "guidedChatRun", "guidedStreamRun"].entries()) {
    $(`#${id}`).disabled = guidedBusy || !guidedInputs[i].value || (i === 2 && (!guidedCapture || !guidedMonitor.value));
  }
  $("#guidedRecord").disabled = guidedBusy || !guidedMic.value;
  for (const id of ["guidedRaw", "guidedProcessed"]) $(`#${id}`).disabled = guidedBusy || !guidedTake || !guidedMonitor.value;
  guidedMic.disabled = guidedBusy || !guidedMic.options.length;
  guidedMonitor.disabled = guidedBusy || !guidedMonitor.options.length;
  guidedInputs.forEach((el) => { el.disabled = guidedBusy || !el.options.length; });
}
async function loadGuidedAudio() {
  if (!guided.open || !appsDlg.open) return;
  const epoch = ++guidedEpoch;
  guidedCapture = "";
  paintGuidedControls();
  try {
    const [routes, playback, capture] = await Promise.all([engine.appRouteDevices(), engine.soundDevices(), engine.selftestInputs()]);
    if (epoch !== guidedEpoch) return;
    routeDevices = routes || [];
    const inputs = chans.filter((c) => c.kind === "strip").map((c) => ({ c, d: deviceForChannel(c) }))
      .filter(({ d }) => d && playback.devices?.includes(d.name));
    guidedInputs.forEach((el, i) => {
      const saved = el.value, balance = settings.chatBalance || {};
      const preferred = i === 0 ? balance.game : i === 1 ? balance.chat : "";
      const pattern = i === 0 ? /game/i : /chat|discord/i;
      const pick = inputs.find(({ d }) => d.id === saved) || inputs.find(({ c }) => c.prefix === preferred)
        || (i < 2 && inputs.find(({ c }) => pattern.test(displayName(c)))) || inputs[i % Math.max(inputs.length, 1)] || inputs[0];
      el.replaceChildren(...inputs.map(({ c, d }) => new Option(`${displayName(c)} · ${d.name}`, d.id)));
      if (pick) el.value = pick.d.id;
    });
    const monitor = guidedMonitor.value;
    const physical = physicalPlayback(playback.devices || []);
    guidedMonitor.replaceChildren(new Option("Choose playback device", ""), ...physical.map((d) => new Option(d, d)));
    if (physical.includes(monitor)) guidedMonitor.value = monitor;
    const chosenMic = guidedMic.value;
    guidedMic.replaceChildren(...MF().chains.map((chain) => new Option(
      chans.find((c) => c.prefix === chain.target) ? displayName(chans.find((c) => c.prefix === chain.target)) : chain.target, chain.id)));
    if ([...guidedMic.options].some((o) => o.value === chosenMic)) guidedMic.value = chosenMic;
    const stream = streamBus();
    guidedCapture = stream ? captureForBus(stream, capture.devices || []) : "";
    $("#guidedStreamBus").textContent = stream
      ? `Stream output: ${stream.info.id} · ${displayName(stream)}${guidedCapture ? "" : " (Windows recording endpoint unavailable)"}`
      : "No stream output is available.";
    if (!guidedBusy) guidedStatus.textContent = inputs.length ? "" : "No playback devices map to your mixer inputs. Connect Voicemeeter, then reopen this test.";
  } catch (e) { if (epoch === guidedEpoch) guidedStatus.textContent = String(e); }
  finally { paintGuidedControls(); }
}
async function runGuided(message, action) {
  if (guidedBusy) return;
  const epoch = guidedEpoch;
  guidedBusy = true;
  guidedStatus.textContent = message;
  paintGuidedControls();
  try {
    const result = await action();
    if (epoch === guidedEpoch) guidedStatus.textContent = result;
  } catch (e) { if (epoch === guidedEpoch) guidedStatus.textContent = String(e); }
  finally { guidedBusy = false; paintGuidedControls(); }
}
for (const [i, kind] of ["game", "chat", "stream"].entries()) {
  $(`#guided${kind[0].toUpperCase() + kind.slice(1)}Run`).addEventListener("click", () => {
    const device = routeDevices.find((d) => d.id === guidedInputs[i].value);
    if (!device) return;
    if (kind === "stream") {
      const input = channelForDevice(device.id), stream = streamBus();
      const send = +(stream?.info.id.slice(1) || 1) - 1;
      if (!input?.data?.b?.[send]) {
        guidedStatus.textContent = "Enable this input’s route to the stream output in the mixer, then try again.";
        return;
      }
    }
    runGuided(`Testing ${kind}…`, () => engine.guidedTest(device.name, kind === "stream" ? guidedCapture : "", guidedMonitor.value, kind));
  });
}
$("#guidedRecord").addEventListener("click", () => {
  const epoch = guidedEpoch;
  guidedTake = false;
  runGuided("Recording for four seconds. Speak now.", async () => {
    if (!await saveNow()) throw new Error("Could not save the current mic settings.");
    if (epoch !== guidedEpoch) return "";
    await engine.micTakeRecord(guidedMic.value);
    if (epoch === guidedEpoch) guidedTake = true;
    return "Comparison ready. Choose a playback device and listen to both versions.";
  });
});
for (const [id, processed] of [["guidedRaw", false], ["guidedProcessed", true]]) {
  $(`#${id}`).addEventListener("click", () => runGuided("Playing mic comparison…", async () => {
    await engine.micTakePlay(guidedMonitor.value, processed);
    return processed ? "Played the processed recording." : "Played the raw recording.";
  }));
}
function clearGuidedAudio() {
  guidedEpoch++;
  guidedTake = false;
  guidedStatus.textContent = "";
  engine.micTakeClear().catch(fail);
  paintGuidedControls();
}
guided.addEventListener("toggle", () => guided.open ? loadGuidedAudio() : clearGuidedAudio());
guidedMonitor.addEventListener("change", paintGuidedControls);
guidedMic.addEventListener("change", clearGuidedAudio);
appsDlg.addEventListener("close", () => { if (guided.open) guided.open = false; clearGuidedAudio(); });
// Quick Actions: Apps → Audio Flow with the guided test open.
function openGuidedTest() {
  openAppVolumes("flow"); guided.open = true;
  requestAnimationFrame(() => guided.scrollIntoView({ block: "nearest" }));
}
paintGuidedControls();
function whyNot(ch) {
  if (!ch || ch.kind !== "strip") return "Outputs can't take apps. Drop it on an input channel";
  const dev = (ch.data && ch.data.device) || "";
  if (!isHw(ch)) return "Windows doesn't list a playback device for this Voicemeeter input. Is Voicemeeter running?";
  if (!/cable|vb-?audio/i.test(dev)) return `“${displayName(ch)}” listens to a real device, so apps can't be sent to it. Use a channel that listens to a virtual cable, or one of Voicemeeter's own inputs`;
  const found = routeDevices.filter((d) => /cable/i.test(d.name)).map((d) => d.name);
  return `“${displayName(ch)}” listens to “${dev}”, but Windows doesn't list a matching playback device. Cable playback devices found: ${found.length ? found.join(", ") : "none"}`;
}
// Apps keep the names Windows gives them ("Discord", "Spotify") in every language, running or
// only remembered by an assignment. "System sounds" is Sleekmeeter's word, so it's translated.
function keepAppNames(running) {
  const exes = new Set([...(running || []).map((a) => a.exe), ...Object.keys(settings.appRoutes || {})]);
  const names = (running || []).filter((a) => a.exe !== "system sounds").map((a) => a.name);
  for (const exe of exes) if (exe && exe !== "system sounds") names.push(exeName(exe));
  keepNames("apps", names);
}
const exeName = (exe) => { const t = exe.replace(/\.exe$/i, ""); return exe === "system sounds" ? "System sounds" : t.charAt(0).toUpperCase() + t.slice(1); };
const hueOf = (s) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return h; };
const initialOf = (name) => (name.trim().charAt(0) || "?").toUpperCase();

/* ---------- app icons: each program's own icon, read from its exe by Sleekmeeter ---------- */
const appIcons = new Map();          // exe → data: URL
const appIconAsked = new Map();      // exe → when it was last asked for (not running then)
let appIconsBusy = false;
// Fill an avatar with the app's icon, or its initial until the icon is known.
function fillAvatar(av, exe, name) {
  const icon = appIcons.get(exe);
  const target = av.querySelector("span") || av;
  av.classList.toggle("has-icon", !!icon);
  if (icon) {
    const img = target.querySelector("img") || Object.assign(document.createElement("img"), { alt: "", draggable: false });
    if (img.getAttribute("src") !== icon) img.src = icon;
    if (img.parentNode !== target) target.replaceChildren(img);
  } else {
    target.textContent = initialOf(name);
    if (!appIconAsked.has(exe)) requestAppIcons([exe]);
  }
}
let appIconQueue = new Set();
function requestAppIcons(exes) {
  for (const exe of exes) if (exe !== "system sounds" && !appIcons.has(exe)) appIconQueue.add(exe);
  if (appIconsBusy || !appIconQueue.size) return;
  appIconsBusy = true;
  setTimeout(async () => {
    const asking = [...appIconQueue];
    appIconQueue = new Set();
    for (const exe of asking) appIconAsked.set(exe, Date.now());
    try {
      const found = (await engine.appIcons(asking).catch(() => ({}))) || {};
      let got = false;
      for (const [exe, url] of Object.entries(found)) if (url) { appIcons.set(exe, url); got = true; }
      if (got) repaintAppIcons();
    } finally {
      appIconsBusy = false;
      if (appIconQueue.size) requestAppIcons([]);
    }
  }, 50);
}
// An app that wasn't running when asked: ask again once it's running (sessions are polled).
function retryAppIcons(running) {
  const now = Date.now();
  const again = running.filter((exe) => !appIcons.has(exe) && now - (appIconAsked.get(exe) || 0) > 15000);
  for (const exe of again) appIconAsked.delete(exe);
  if (again.length) requestAppIcons(again);
}
function repaintAppIcons() {
  for (const av of document.querySelectorAll(".av[data-exe]")) fillAvatar(av, av.dataset.exe, av.dataset.name || av.dataset.exe);
}

const trayChipMenu = $("#trayChipMenu");
function inspectAppRoute(exe) {
  if (trayChipMenu.matches(":popover-open")) trayChipMenu.hidePopover();
  openAppVolumes("flow", "", exe);
  $("#routeInspectApp").focus();
}
function openAppChipMenu(chip, exe) {
  const rect = chip.getBoundingClientRect();
  const check = $("#trayCheckAudioRoute");
  check.onclick = () => inspectAppRoute(exe);
  if (!trayChipMenu.matches(":popover-open")) trayChipMenu.showPopover();
  trayChipMenu.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - trayChipMenu.offsetWidth - 8))}px`;
  trayChipMenu.style.top = `${Math.max(8, rect.top - trayChipMenu.offsetHeight - 6)}px`;
  check.focus();
}
function chipFor(a, routedCh) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "app-chip" + (a.active ? " on" : "") + (a.pids && a.pids.length ? "" : " idle") + (a.exe === "system sounds" ? " fixed" : "");
  b.dataset.exe = a.exe;
  b.style.setProperty("--hue", hueOf(a.exe));
  b.title = a.exe === "system sounds" ? "Windows system sounds can't be moved" : `${a.name}: drag onto a channel or open actions`;
  b.innerHTML = `<span class="av"><span></span><i></i></span><span class="nm"></span>`;
  const av = $(".av", b);
  av.dataset.exe = a.exe; av.dataset.name = a.name;
  fillAvatar(av, a.exe, a.name);
  $(".nm", b).textContent = a.name;
  if (routedCh) {
    const changed = assignmentDeviceChanged(routedCh, settings.appRoutes?.[a.exe]);
    const t = document.createElement("span");
    t.className = "to";
    t.textContent = displayName(routedCh) + (changed ? " · Device changed" : "");
    b.appendChild(t);
  }
  b.setAttribute("aria-controls", trayChipMenu.id);
  b.addEventListener("click", () => openAppChipMenu(b, a.exe));
  b.addEventListener("contextmenu", (e) => { e.preventDefault(); openAppChipMenu(b, a.exe); });
  if (a.exe !== "system sounds") b.addEventListener("pointerdown", (e) => startAppDrag(e, a, b));
  return b;
}

function trayModel() {
  const routes = settings.appRoutes || {};
  const list = trayRunning.map((a) => ({ exe: a.exe, name: a.name, pids: a.pids || [], active: !!a.active }));
  // Remembered routes whose program isn't making sound right now.
  for (const exe of Object.keys(routes)) if (!list.some((a) => a.exe === exe)) list.push({ exe, name: exeName(exe), pids: [], active: false });
  return list;
}
let lastTraySig = "";
function paintTray() {
  if (!settings.appTray) return;
  const list = trayModel();
  const routes = settings.appRoutes || {};
  const input = (a) => assignmentInput(a.exe, routes[a.exe]);
  const sig = JSON.stringify(list.map((a) => {
    const ch = input(a);
    return [a.exe, a.active, a.pids.length, displayNameSafe(ch), assignmentDeviceChanged(ch, routes[a.exe])];
  }));
  if (sig === lastTraySig) return;
  lastTraySig = sig;
  trayAppsEl.textContent = "";
  for (const a of list) trayAppsEl.appendChild(chipFor(a, input(a)));
  trayEmpty.hidden = list.length > 0;
}

// The glyph indicates a routed app list without putting a count on the strip.
const APPS_GLYPH = `<svg viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5 4V3a1 1 0 0 1 1-1h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-1"/><rect x="2" y="5" width="8" height="9" rx="1.5"/></svg>`;
function paintStripApps() {
  if (drawerTab === "apps") paintDrawerApps();
  const routes = settings.appRoutes || {};
  const running = new Set(trayRunning.filter((a) => a.pids && a.pids.length).map((a) => a.exe));
  for (const ch of chans.filter((c) => c.kind === "strip")) {
    const box = $(".app-chips", ch.mixerEl), stack = $(".app-stack", ch.mixerEl);
    const mine = Object.keys(routes).filter((exe) => assignmentInput(exe, routes[exe]) === ch);
    const sig = JSON.stringify([displayName(ch), mine.map((exe) => [exe, running.has(exe), assignmentDeviceChanged(ch, routes[exe])])]);
    if (box.dataset.sig === sig) continue;
    box.dataset.sig = sig;
    const focusedExe = box.contains(document.activeElement) ? document.activeElement.dataset.exe : null;
    box.textContent = ""; stack.textContent = "";
    box.setAttribute("aria-label", `Apps on ${displayName(ch)}`);
    for (const exe of mine) {
      const b = document.createElement("div");
      b.className = "sa-chip" + (running.has(exe) ? "" : " idle");
      b.style.setProperty("--hue", hueOf(exe));
      b.title = `${exeName(exe)} assigned to this channel${assignmentDeviceChanged(ch, routes[exe]) ? " (device changed)" : running.has(exe) ? "" : " (not running)"}`;
      b.innerHTML = `<span class="av" aria-hidden="true"></span><span class="t"></span><button class="sa-remove" type="button">×</button>`;
      const av = $(".av", b);
      av.dataset.exe = exe; av.dataset.name = exeName(exe);
      fillAvatar(av, exe, exeName(exe));
      $(".t", b).textContent = exeName(exe);
      const remove = $(".sa-remove", b);
      remove.dataset.exe = exe;
      remove.setAttribute("aria-label", `Remove ${exeName(exe)} from ${displayName(ch)}`);
      remove.title = `Return ${exeName(exe)} to the Windows default`;
      remove.addEventListener("click", () => saveAssignment(exe, null));
      box.appendChild(b);
    }
    stack.hidden = !mine.length;
    stack.setAttribute("aria-label", `${mine.length} ${mine.length === 1 ? "app" : "apps"} on ${displayName(ch)}`);
    stack.title = "Click to keep the app list open";
    if (mine.length) stack.innerHTML = APPS_GLYPH;
    else {
      ch.mixerEl.classList.remove("app-list-open", "apps-hover");
    }
    syncAppList(ch.mixerEl, box, stack);
    if (focusedExe) {
      const next = [...box.querySelectorAll(".sa-remove")].find((b) => b.dataset.exe === focusedExe)
        || $(".sa-remove", box) || (!stack.hidden ? stack : $(".chip", ch.mixerEl));
      next.focus();
    }
  }
}

function paintDrawerApps() {
  const ch = drawerCh;
  if (!ch || ch.kind !== "strip" || drawerTab !== "apps") return;
  const panel = drawerPanels.apps;
  const routes = settings.appRoutes || {};
  const apps = trayModel().filter((a) => assignmentInput(a.exe, routes[a.exe]) === ch);
  const needsMove = apps.some((a) => assignmentDeviceChanged(ch, routes[a.exe]));
  const signature = JSON.stringify([ch.key, needsMove, apps.map((a) => [a.exe, a.name, a.active, !!a.pids.length])]);
  if (panel.dataset.list === signature && panel.childElementCount) return;
  panel.dataset.list = signature;
  const list = document.createElement("ul");
  list.className = "drawer-apps";
  const note = Object.assign(document.createElement("p"), { className: "hint", textContent: needsMove ? "This input’s device changed. Review its saved assignments." : apps.length ? "Saved assignments for this input." : "No apps are assigned to this input." });
  for (const a of apps) {
    const item = document.createElement("li");
    const name = Object.assign(document.createElement("span"), { textContent: `${a.name} · ${a.active ? "Playing" : a.pids.length ? "Idle" : "Waiting"}` });
    const remove = Object.assign(document.createElement("button"), { type: "button", className: "btn", textContent: "Remove" });
    remove.setAttribute("aria-label", `Remove ${a.name} from this input`);
    remove.addEventListener("click", () => saveAssignment(a.exe, null));
    item.append(name, remove); list.append(item);
  }
  const manage = Object.assign(document.createElement("button"), { type: "button", className: "btn", textContent: "Manage app assignments…" });
  manage.addEventListener("click", () => { closeDrawer(); openAppVolumes("assignments", ch.prefix); });
  const content = document.createElement("section");
  content.append(note);
  if (apps.length) content.append(list);
  content.append(manage);
  const focused = panel.contains(document.activeElement);
  panel.replaceChildren(content);
  if (focused) manage.focus();
}

// Drag with the pointer (works the same in every theme, and doesn't depend on the webview's file-drop handling).
function startAppDrag(e, a, chipEl) {
  if (e.button !== 0) return;
  const sx = e.clientX, sy = e.clientY;
  let ghost = null, lastStrip = null, mode = "none";
  const clear = () => {
    if (lastStrip) lastStrip.classList.remove("drop-ok", "drop-no");
    lastStrip = null;
    trayEl.classList.remove("drop-home");
  };
  const move = (ev) => {
    if (!ghost) {
      if (Math.hypot(ev.clientX - sx, ev.clientY - sy) < 6) return;
      ghost = chipEl.cloneNode(true);
      ghost.classList.add("app-ghost");
      document.body.appendChild(ghost);
      document.body.classList.add("app-dragging");
    }
    ghost.style.transform = `translate(${ev.clientX + 8}px, ${ev.clientY + 8}px)`;
    clear();
    const t = document.elementFromPoint(ev.clientX, ev.clientY);
    const strip = t && t.closest ? t.closest(".strip") : null;
    const target = strip ? chans.find((c) => c.mixerEl === strip) : null;
    mode = "none";
    move.target = null;
    if (target) {
      lastStrip = strip;
      if (deviceForChannel(target)) { mode = "channel"; strip.classList.add("drop-ok"); }
      else { mode = "bad"; strip.classList.add("drop-no"); }
      move.target = target;
    } else if (t && t.closest && t.closest("#appTray")) {
      mode = "home";
      trayEl.classList.add("drop-home");
    }
  };
  const end = (ev) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    window.removeEventListener("keydown", esc);
    document.body.classList.remove("app-dragging");
    if (ghost) ghost.remove();
    const target = move.target;
    clear();
    if (!ghost || ev.type === "pointercancel") return;
    if (mode === "channel") dropAppAssignment(a, target);
    else if (mode === "home") dropAppAssignment(a, null);
    else if (mode === "bad") toast(whyNot(target));
  };
  const esc = (ev) => { if (ev.key === "Escape") { mode = "none"; end({ type: "pointercancel" }); } };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
  window.addEventListener("keydown", esc);
}

// Remembered routes are put back on programs that start later by Sleekmeeter's background
// side (routing.rs), so it works with the window hidden too.

async function pollTray(fresh = true) {
  if (trayBusy || SIDE || settings.mini || document.hidden) return;
  trayBusy = true;
  try {
    if (!routeDevices.length || trayPolls++ % 20 === 0) routeDevices = (await engine.appRouteDevices().catch(() => routeDevices)) || routeDevices;
    rememberAssignmentInputs();
    trayRunning = await readAppSessions(fresh);
    retryAppIcons(trayRunning.filter((a) => a.pids?.length).map((a) => a.exe));
    paintStripApps();
    paintTray();
    paintAppAssignments();
  } catch (_) { /* Windows audio unavailable; the tray just stays as it was */ } finally { trayBusy = false; }
}
function startTray() {
  if (SIDE || trayTimer) return;
  pollTray();
  // Sleekmeeter says when an app opens sound or a device comes or goes (apps-changed), so the
  // timer only catches apps starting and stopping playback: every 3 s with the tray shown.
  trayTimer = setInterval(() => { if (settings.appTray || Object.keys(settings.appRoutes || {}).length) pollTray(false); }, settings.appTray ? 3000 : 10000);
  if (!trayListening) {
    trayListening = true;
    engine.onAppsChanged(() => {
      invalidateAppSessions();
      if (settings.appTray || Object.keys(settings.appRoutes || {}).length) pollTray();
      if (appsDlg.open) refreshApps();
    }).catch(() => {});
    window.addEventListener("focus", () => { if (settings.appTray) pollTray(); });
  }
}
function applyTray() {
  const on = !SIDE && !!settings.appTray;
  trayEl.hidden = !on;
  const toggle = $("#appsTrayToggle");
  toggle.setAttribute("aria-pressed", String(on));
  toggle.textContent = on ? "Hide apps tray" : "Show apps tray";
  clearInterval(trayTimer); trayTimer = null;
  lastTraySig = "";
  startTray();
  if (on) paintTray();
}
appsBtn.addEventListener("click", () => openAppVolumes());
$("#appsTrayToggle").addEventListener("click", () => {
  settings.appTray = !settings.appTray;
  saveSettings();
  applyTray();
  if (settings.appTray) { appsDlg.close(); $("#trayVolumes").focus(); }
});
$("#trayClose").addEventListener("click", () => { settings.appTray = false; saveSettings(); applyTray(); });
$("#trayVolumes").addEventListener("click", () => openAppVolumes());
