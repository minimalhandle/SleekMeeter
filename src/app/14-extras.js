/* Sleekmeeter mixer UI, part 14 of 15: Spectrum analyzer, VBAN, setup templates, Discord, webhooks
   and MQTT, sleep recovery and language settings (0.22 beta 4).
   The parts load in order from index.html as plain scripts sharing one global scope (see
   src/app/README.md), so anything declared at the top of one part is visible in the others. */
"use strict";

$("#discordCopyRedirect").addEventListener("click", async () => {
  const redirect = $("#discordRedirect");
  try {
    await navigator.clipboard.writeText(redirect.textContent);
    toast("Discord redirect URL copied");
  } catch {
    const range = document.createRange();
    range.selectNodeContents(redirect);
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    toast("Press Ctrl+C to copy the redirect URL");
  }
});

const XRESUME = () => (settings.resume = Object.assign({}, DEFAULT_SETTINGS.resume, settings.resume));
const XDISCORD = () => (settings.discord = Object.assign({}, DEFAULT_SETTINGS.discord, settings.discord));
const XHOOKS = () => {
  settings.hooks = Object.assign({}, DEFAULT_SETTINGS.hooks, settings.hooks);
  settings.hooks.mqtt = Object.assign({}, DEFAULT_SETTINGS.hooks.mqtt, settings.hooks.mqtt);
  settings.hooks.webhooks = settings.hooks.webhooks || [];
  return settings.hooks;
};
const XVBAN = () => {
  settings.vban = Object.assign({ remotes: [], commands: [] }, settings.vban);
  return settings.vban;
};
const xEl = (tag, props = {}, ...kids) => {
  const el = Object.assign(document.createElement(tag), props);
  for (const k of kids) if (k != null) el.append(k);
  return el;
};
const xDelBtn = (label, onClick) => {
  const b = xEl("button", { type: "button", className: "btn icon" });
  b.setAttribute("aria-label", label);
  b.innerHTML = `<svg viewBox="0 0 20 20" width="14" height="14" aria-hidden="true"><path d="M5 5l10 10M15 5L5 15" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>`;
  b.addEventListener("click", onClick);
  return b;
};
const xStrips = () => chans.filter((c) => c.kind === "strip");
const xBuses = () => chans.filter((c) => c.kind === "bus");
function xChannelSelect(sel, list, value) {
  sel.textContent = "";
  for (const ch of list) sel.appendChild(new Option(displayName(ch), ch.prefix));
  sel.value = value;
  if (sel.selectedIndex < 0 && sel.options.length) sel.selectedIndex = 0;
  return sel.value;
}

/* ---------- menu ---------- */
moreMenu.addEventListener("click", (e) => {
  const a = e.target.closest("button")?.dataset.action;
  if (a === "spectrum") openSpectrum();
  if (a === "templates") openTemplates();
  if (a === "vban") openVban();
});

/* ---------- settings sync, called from openSettings ---------- */
function syncExtras() {
  const r = XRESUME();
  $("#setResume").checked = r.on !== false;
  $("#setResumeDelay").value = String(r.delaySecs || 4);
  $("#resumeDelayRow").hidden = $("#resumeHint").hidden = r.on === false;
  $("#duckDiscord").checked = !!(settings.ducking || {}).discord;
  syncLanguage();
  settings.myMic = xChannelSelect($("#myMic"), xStrips(), settings.myMic || (settings.discord || {}).mic || (settings.hooks || {}).mic || "Strip[0]");
  syncDiscord();
  syncHooks();
}
$("#setResume").addEventListener("change", (e) => { XRESUME().on = e.target.checked; saveSettings(); syncExtras(); });
$("#setResumeDelay").addEventListener("change", (e) => { XRESUME().delaySecs = +e.target.value; saveSettings(); });
$("#myMic").addEventListener("change", (e) => { settings.myMic = e.target.value; saveSettings(); });
$("#duckDiscord").addEventListener("change", (e) => { D().discord = e.target.checked; saveSettings(); });

/* ---------- language ---------- */
// Translations people add or correct: lang\<code>.json next to the settings, {"English": "…"}.
let langFilesLoaded = false;
async function applyLanguage() {
  const i18n = window.SleekI18n;
  if (!i18n) return;
  if (!langFilesLoaded) {
    langFilesLoaded = true;
    const files = await engine.langFiles().catch(() => ({}));
    for (const [code, words] of Object.entries(files || {})) i18n.extend(code, words);
  }
  i18n.use(settings.language || "");
}
let lastLanguage = null;
engine.onSettingsChanged((s) => {
  if (!s || !("language" in s) || s.language === lastLanguage) return;
  lastLanguage = s.language;
  settings.language = s.language;
  window.SleekI18n?.use(s.language || "");
}).catch(() => {});
function syncLanguage() {
  const sel = $("#setLanguage"), i18n = window.SleekI18n;
  if (!i18n) return;
  sel.textContent = "";
  sel.appendChild(new Option(`Same as Windows (${i18n.label(i18n.detect())})`, ""));
  for (const [code, name] of i18n.languages()) sel.appendChild(new Option(name, code));
  sel.value = settings.language || "";
}
$("#setLanguage").addEventListener("change", (e) => {
  settings.language = e.target.value;
  saveSettings();
  window.SleekI18n?.use(settings.language);
  renderSettingsCategory();
});

/* ---------- spectrum analyzer ---------- */
const spectrumDlg = $("#spectrumDlg"), specCanvas = $("#spectrumCanvas");
const SPEC_LO = 20, SPEC_HI = 20000, SPEC_TOP = 0, SPEC_FLOOR = -96;
let specBands = null, specPeaks = null, specLastDraw = 0, specKeep = 0, specFrozen = false, specHover = null;
const specX = (hz, w) => (Math.log(hz / SPEC_LO) / Math.log(SPEC_HI / SPEC_LO)) * w;
const specHz = (x, w) => SPEC_LO * Math.pow(SPEC_HI / SPEC_LO, x / w);
const specY = (db, h) => ((SPEC_TOP - Math.max(SPEC_FLOOR, Math.min(SPEC_TOP, db))) / (SPEC_TOP - SPEC_FLOOR)) * h;
const fmtHz = (hz) => hz >= 1000 ? `${(hz / 1000).toFixed(hz >= 10000 ? 0 : 1)} kHz` : `${Math.round(hz)} Hz`;
async function openSpectrum() {
  if (!spectrumDlg.open) spectrumDlg.showModal();
  const sel = $("#spectrumSource");
  const list = await engine.spectrumSources().catch((e) => { fail(e); return []; });
  sel.textContent = "";
  const group = { output: "Voicemeeter outputs", input: "Inputs (mics, line in)", loopback: "What a playback device plays" };
  for (const kind of ["output", "input", "loopback"]) {
    const items = list.filter((s) => s.kind === kind);
    if (!items.length) continue;
    const og = xEl("optgroup", { label: group[kind] });
    for (const s of items) og.appendChild(new Option(s.name, s.id));
    sel.appendChild(og);
  }
  if (!list.length) { $("#spectrumReadout").textContent = "No audio devices to listen to."; return; }
  sel.value = settings.spectrumSource || "";
  if (sel.selectedIndex < 0) sel.selectedIndex = 0;
  startSpectrum();
}
async function startSpectrum() {
  specBands = specPeaks = null;
  specFrozen = false;
  $("#spectrumFreeze").setAttribute("aria-pressed", "false");
  $("#spectrumFreeze").textContent = "Freeze";
  try {
    await engine.spectrumStart($("#spectrumSource").value);
    $("#spectrumReadout").textContent = "Listening…";
  } catch (e) { $("#spectrumReadout").textContent = String(e); }
  clearInterval(specKeep);
  specKeep = setInterval(() => engine.spectrumKeepalive().catch(() => {}), 2000);
  drawSpectrum();
}
function stopSpectrum() {
  clearInterval(specKeep);
  engine.spectrumStop().catch(() => {});
}
$("#spectrumSource").addEventListener("change", (e) => { settings.spectrumSource = e.target.value; saveSettings(); startSpectrum(); });
$("#spectrumFreeze").addEventListener("click", (e) => {
  specFrozen = !specFrozen;
  e.currentTarget.setAttribute("aria-pressed", String(specFrozen));
  e.currentTarget.textContent = specFrozen ? "Resume" : "Freeze";
});
$("#spectrumHold").addEventListener("change", () => { specPeaks = null; drawSpectrum(); });
spectrumDlg.addEventListener("close", stopSpectrum);
spectrumDlg.addEventListener("click", (e) => { if (e.target === spectrumDlg) spectrumDlg.close(); });
specCanvas.addEventListener("mousemove", (e) => {
  const r = specCanvas.getBoundingClientRect();
  specHover = (e.clientX - r.left) / r.width;
  drawSpectrum();
});
specCanvas.addEventListener("mouseleave", () => { specHover = null; drawSpectrum(); });
if (!SIDE) engine.onSpectrum((s) => {
  if (!spectrumDlg.open || specFrozen || !s || !s.bands) return;
  const now = performance.now(), dt = specLastDraw ? (now - specLastDraw) / 1000 : 0;
  specLastDraw = now;
  // Smooth the fall so the picture is readable; rise straight away.
  specBands = s.bands.map((v, i) => (specBands && specBands[i] > v ? Math.max(v, specBands[i] - 40 * dt) : v));
  specPeaks = s.bands.map((v, i) => (specPeaks && specPeaks[i] > v ? Math.max(v, specPeaks[i] - 8 * dt) : v));
  if (specHover == null) $("#spectrumReadout").textContent = s.peakDb > -90 ? `Loudest: ${fmtHz(s.peakHz)} at ${Math.round(s.peakDb)} dB` : "Quiet";
  drawSpectrum();
}).catch(() => {});
function drawSpectrum() {
  const dpr = window.devicePixelRatio || 1;
  const cw = Math.max(200, specCanvas.clientWidth), ch = Math.max(120, specCanvas.clientHeight);
  if (specCanvas.width !== Math.round(cw * dpr)) { specCanvas.width = Math.round(cw * dpr); specCanvas.height = Math.round(ch * dpr); }
  const g = specCanvas.getContext("2d");
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const cs = getComputedStyle(document.body);
  const ink = cs.getPropertyValue("--muted").trim() || "#888", line = cs.getPropertyValue("--line").trim() || "#333";
  const accent = cs.getPropertyValue("--cyan").trim() || "#46c6ec", warm = cs.getPropertyValue("--amber").trim() || "#f2b443";
  const padL = 34, padB = 18, w = cw - padL - 6, h = ch - padB - 6;
  g.clearRect(0, 0, cw, ch);
  g.font = "10px " + (cs.fontFamily || "sans-serif");
  g.strokeStyle = line; g.fillStyle = ink; g.lineWidth = 1;
  for (let db = 0; db >= SPEC_FLOOR; db -= 12) {
    const y = 6 + specY(db, h);
    g.beginPath(); g.moveTo(padL, y + 0.5); g.lineTo(padL + w, y + 0.5); g.stroke();
    g.textAlign = "right"; g.fillText(`${db}`, padL - 4, y + 3);
  }
  for (const hz of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
    const x = padL + specX(hz, w);
    g.beginPath(); g.moveTo(x + 0.5, 6); g.lineTo(x + 0.5, 6 + h); g.stroke();
    g.textAlign = "center"; g.fillText(fmtHz(hz).replace(" ", ""), x, ch - 4);
  }
  if (!specBands) return;
  const n = specBands.length, ratio = Math.pow(SPEC_HI / SPEC_LO, 1 / n);
  const centre = (i) => SPEC_LO * Math.pow(ratio, i + 0.5);
  const grad = g.createLinearGradient(0, 6, 0, 6 + h);
  grad.addColorStop(0, warm); grad.addColorStop(0.45, accent); grad.addColorStop(1, "transparent");
  g.beginPath();
  g.moveTo(padL, 6 + h);
  specBands.forEach((v, i) => g.lineTo(padL + specX(centre(i), w), 6 + specY(v, h)));
  g.lineTo(padL + w, 6 + h);
  g.closePath();
  g.globalAlpha = 0.55; g.fillStyle = grad; g.fill();
  g.globalAlpha = 1; g.strokeStyle = accent; g.lineWidth = 1.5;
  g.beginPath();
  specBands.forEach((v, i) => { const x = padL + specX(centre(i), w), y = 6 + specY(v, h); i ? g.lineTo(x, y) : g.moveTo(x, y); });
  g.stroke();
  if ($("#spectrumHold").checked && specPeaks) {
    g.strokeStyle = warm; g.lineWidth = 1; g.setLineDash([2, 3]);
    g.beginPath();
    specPeaks.forEach((v, i) => { const x = padL + specX(centre(i), w), y = 6 + specY(v, h); i ? g.lineTo(x, y) : g.moveTo(x, y); });
    g.stroke(); g.setLineDash([]);
  }
  if (specHover != null) {
    const x = Math.max(0, Math.min(w, specHover * cw - padL));
    const hz = specHz(x, w);
    const i = Math.max(0, Math.min(n - 1, Math.floor(Math.log(hz / SPEC_LO) / Math.log(ratio))));
    g.strokeStyle = ink; g.beginPath(); g.moveTo(padL + x + 0.5, 6); g.lineTo(padL + x + 0.5, 6 + h); g.stroke();
    $("#spectrumReadout").textContent = `${fmtHz(hz)}: ${Math.round(specBands[i])} dB`;
  }
}

/* ---------- VBAN ---------- */
const vbanDlg = $("#vbanDlg");
let vbanState = null;
const vbanTab = bindTabs($("#vbanTabs"), (tab) => { if (tab === "wizard") fillVbanWizard(); if (tab === "remote") renderVbanRemote(); });
async function openVban(tab = "streams") {
  if (!vbanDlg.open) vbanDlg.showModal();
  vbanTab(tab);
  await refreshVban();
}
vbanDlg.addEventListener("click", (e) => { if (e.target === vbanDlg) vbanDlg.close(); });
async function refreshVban() {
  try { vbanState = await engine.vbanGet(); } catch (e) { vbanState = null; $("#vbanMessage").textContent = String(e); }
  renderVbanStreams();
}
async function vbanChange(key, value) {
  try { await engine.vbanSet(key, value); } catch (e) { fail(e); }
  await refreshVban();
}
function renderVbanStreams() {
  const st = vbanState;
  const ok = !!(st && st.available);
  $("#vbanEnable").disabled = !ok;
  $("#vbanEnable").checked = ok && st.enabled;
  if (st && !ok) $("#vbanMessage").textContent = "This Voicemeeter doesn't report its VBAN streams. Update Voicemeeter, or use its own VBAN window.";
  else if (ok) $("#vbanMessage").textContent = st.enabled ? "" : "VBAN is off: streams below won't send or receive until you turn it on.";
  for (const dir of ["in", "out"]) {
    const box = $(dir === "in" ? "#vbanIn" : "#vbanOut");
    box.textContent = "";
    if (!ok) continue;
    box.appendChild(xEl("div", { className: "vban-row vban-head", ariaHidden: "true" },
      xEl("span", { textContent: "On" }), xEl("span", { textContent: "Stream name" }), xEl("span", { textContent: dir === "in" ? "From address" : "To address" }),
      xEl("span", { textContent: "Port" }), xEl("span", { textContent: dir === "in" ? "Plays into" : "Sends" }), xEl("span", { textContent: "Format" })));
    for (const s of st[dir + "streams"]) {
      const k = (f) => `vban.${dir}stream[${s.i}].${f}`;
      const on = xEl("input", { type: "checkbox", checked: !!s.on });
      on.setAttribute("aria-label", `Stream ${s.i + 1} on`);
      on.addEventListener("change", () => vbanChange(k("on"), on.checked ? 1 : 0));
      const name = xEl("input", { type: "text", value: s.name || "", maxLength: 16, spellcheck: false, autocomplete: "off" });
      name.setAttribute("aria-label", `Stream ${s.i + 1} name`);
      name.addEventListener("change", () => vbanChange(k("name"), name.value.trim()));
      const ip = xEl("input", { type: "text", value: s.ip || "", spellcheck: false, autocomplete: "off", placeholder: "192.168.1.20" });
      ip.setAttribute("aria-label", `Stream ${s.i + 1} address`);
      ip.addEventListener("change", () => vbanChange(k("ip"), ip.value.trim()));
      const port = xEl("input", { type: "number", value: s.port || 6980, min: 1024, max: 65535 });
      port.setAttribute("aria-label", `Stream ${s.i + 1} port`);
      port.addEventListener("change", () => vbanChange(k("port"), +port.value));
      const route = xEl("select");
      route.setAttribute("aria-label", dir === "in" ? "Input it plays into" : "Output it sends");
      const targets = dir === "in" ? xStrips() : xBuses();
      targets.forEach((ch, idx) => route.appendChild(new Option(`${ch.info.id || idx + 1} · ${displayName(ch)}`, String(idx))));
      route.value = String(s.route ?? 0);
      route.addEventListener("change", () => vbanChange(k("route"), +route.value));
      let format;
      if (dir === "out") {
        format = xEl("select");
        format.setAttribute("aria-label", "Sample rate");
        for (const sr of [44100, 48000, 96000]) format.appendChild(new Option(`${sr / 1000} kHz`, String(sr)));
        format.value = String(s.sr || 48000);
        format.addEventListener("change", () => vbanChange(k("sr"), +format.value));
      } else {
        format = xEl("span", { className: "hint", textContent: s.sr ? `${s.sr / 1000} kHz · ${s.channel || 2} ch` : "—" });
      }
      box.appendChild(xEl("div", { className: "vban-row" }, on, name, ip, port, route, format));
    }
  }
}
$("#vbanEnable").addEventListener("change", (e) => vbanChange("vban.Enable", e.target.checked));
function fillVbanWizard() {
  const out = $("#vbanWizDir").value === "out";
  $("#vbanWizChannelLabel").textContent = out ? "Output to send" : "Play it into";
  const list = out ? xBuses() : xStrips();
  const sel = $("#vbanWizChannel");
  sel.textContent = "";
  list.forEach((ch, idx) => sel.appendChild(new Option(`${ch.info.id || idx + 1} · ${displayName(ch)}`, String(idx))));
  // Sensible first picks: the stream output (B2/B), or the last virtual input.
  const want = out ? list.findIndex((c) => c.prefix === (settings.streamBus || "")) : list.length - 1;
  sel.value = String(want >= 0 ? want : out ? Math.max(0, list.length - 1) : 0);
}
$("#vbanWizDir").addEventListener("change", fillVbanWizard);
$("#vbanWizGo").addEventListener("click", async () => {
  const res = $("#vbanWizResult");
  const dir = $("#vbanWizDir").value, ip = $("#vbanWizIp").value.trim(), name = $("#vbanWizName").value.trim() || "Stream1";
  if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(ip)) { res.textContent = "Type the other PC's address, like 192.168.1.20 (on that PC: Settings → Network → Properties)."; return; }
  if (!vbanState || !vbanState.available) { res.textContent = "This Voicemeeter doesn't report VBAN streams."; return; }
  const list = vbanState[dir + "streams"];
  const free = list.find((s) => s.name === name) || list.find((s) => !s.on) || list[list.length - 1];
  const k = (f) => `vban.${dir}stream[${free.i}].${f}`;
  try {
    await engine.vbanSet(k("name"), name);
    await engine.vbanSet(k("ip"), ip);
    await engine.vbanSet(k("port"), 6980);
    await engine.vbanSet(k("route"), +$("#vbanWizChannel").value);
    await engine.vbanSet(k("on"), 1);
    await engine.vbanSet("vban.Enable", true);
    const what = $("#vbanWizChannel").selectedOptions[0]?.textContent || "";
    res.textContent = dir === "out"
      ? `Done: ${what} goes to ${ip} as “${name}”. On that PC, add an incoming stream named “${name}” from this PC's address.`
      : `Done: “${name}” from ${ip} plays into ${what}. On that PC, send an outgoing stream named “${name}” to this PC.`;
    await refreshVban();
  } catch (e) { res.textContent = String(e); }
});
function renderVbanRemote() {
  const v = XVBAN();
  const box = $("#vbanRemotes");
  box.textContent = "";
  v.remotes.forEach((r, idx) => {
    const field = (key, label, extra = {}) => {
      const el = xEl("input", Object.assign({ type: "text", value: r[key] ?? "", spellcheck: false, autocomplete: "off", placeholder: label }, extra));
      el.setAttribute("aria-label", label);
      el.addEventListener("change", () => { r[key] = el.type === "number" ? +el.value : el.value.trim(); saveSettings(); if (key === "name") renderVbanRemote(); });
      return el;
    };
    box.appendChild(xEl("div", { className: "rule vban-remote" }, field("name", "Name, like Stream PC"), field("ip", "Address"),
      field("port", "Port", { type: "number", min: 1024, max: 65535 }), field("stream", "Text stream"),
      xDelBtn("Remove PC", () => { v.remotes.splice(idx, 1); saveSettings(); renderVbanRemote(); })));
  });
  const cmds = $("#vbanCommands");
  cmds.textContent = "";
  v.commands.forEach((c, idx) => {
    const name = xEl("input", { type: "text", value: c.name || "", placeholder: "Name, like Mute stream mic", spellcheck: false });
    name.setAttribute("aria-label", "Command name");
    name.addEventListener("change", () => { c.name = name.value.trim(); saveSettings(); });
    const pc = xEl("select");
    pc.setAttribute("aria-label", "Send to");
    for (const r of v.remotes) pc.appendChild(new Option(r.name || r.ip || "PC", r.name || ""));
    pc.value = c.remote || (v.remotes[0]?.name || "");
    pc.addEventListener("change", () => { c.remote = pc.value; saveSettings(); });
    const text = xEl("input", { type: "text", value: c.text || "", placeholder: "Strip[0].Mute = 1;", spellcheck: false });
    text.setAttribute("aria-label", "Voicemeeter command");
    text.addEventListener("change", () => { c.text = text.value; saveSettings(); });
    const send = xEl("button", { type: "button", className: "btn", textContent: "Send" });
    send.addEventListener("click", async () => {
      const r = v.remotes.find((x) => x.name === pc.value) || v.remotes[0];
      if (!r) { $("#vbanSendResult").textContent = "Add the other PC first."; return; }
      try { await engine.vbanSendText(r.ip || "", +r.port || 6980, r.stream || "Command1", text.value); $("#vbanSendResult").textContent = `Sent to ${r.name || r.ip}.`; }
      catch (e) { $("#vbanSendResult").textContent = String(e); }
    });
    cmds.appendChild(xEl("div", { className: "rule vban-command" }, name, pc, text, send,
      xDelBtn("Remove command", () => { v.commands.splice(idx, 1); saveSettings(); renderVbanRemote(); })));
  });
}
$("#vbanAddRemote").addEventListener("click", () => { XVBAN().remotes.push({ name: `PC ${XVBAN().remotes.length + 1}`, ip: "", port: 6980, stream: "Command1" }); saveSettings(); renderVbanRemote(); });
$("#vbanAddCommand").addEventListener("click", () => { XVBAN().commands.push({ name: "", remote: XVBAN().remotes[0]?.name || "", text: "" }); saveSettings(); renderVbanRemote(); });

/* ---------- Discord ---------- */
let discordState = { on: false, connected: false, message: "Off" };
function discordSpeakers(d) {
  const others = d.speaking || [];
  return d.selfSpeaking ? ["You", ...others] : others;
}
function paintDiscord(s) {
  discordState = s || discordState;
  // Discord's voice channel, your name and the people talking, shown as Discord spells them.
  keepNames("discord", [discordState.channel, discordState.user, ...(discordState.speaking || [])]);
  if (PANEL) { paintPanelDiscord(); return; }
  const d = discordState, on = !!XDISCORD().on;
  const note = !on ? "" : d.ready ? (d.channel ? `In ${d.channel}` : "Connected") : "Not connected";
  $("#discordNote").textContent = note;
  $("#discordStatusText").textContent = on ? (d.message || "") + (d.user ? ` as ${d.user}` : "") : "";
  const live = $("#discordLive");
  live.hidden = !(on && d.ready);
  if (on && d.ready) {
    // Built from pieces, so each is translated here and the line is marked untranslatable: the
    // channel and the people talking stay as Discord spells them.
    const T = (s) => (window.SleekI18n ? window.SleekI18n.t(s) : s);
    const bits = [d.channel ? T(`Voice: ${d.channel}`) : T("Not in a voice channel"), d.mute ? T("Muted") : null, d.deaf ? T("Deafened") : null].filter(Boolean).join(" · ");
    const speakers = discordSpeakers(d).map((s) => (s === "You" ? T("You") : s));
    live.setAttribute("data-no-i18n", "");
    live.textContent = bits + (d.channel && speakers.length ? ` — ${T("Talking:")} ${speakers.join(", ")}` : "");
  }
  const badge = $("#discordBadge");
  if (badge) {
    badge.hidden = !(on && d.ready && (d.mute || d.deaf));
    $("#discordBadgeText").textContent = d.deaf ? "Discord deafened" : "Discord muted";
  }
}
function syncDiscord() {
  const d = XDISCORD();
  $("#discordOn").checked = !!d.on;
  $("#discordOpts").hidden = !d.on;
  $("#discordClientId").value = d.clientId || "";
  $("#discordSecret").value = d.clientSecret || "";
  $("#discordMuteSync").checked = !!d.muteSync;
  $("#discordSignOut").hidden = !settings.discordSignedIn;
  engine.discordStatus().then(paintDiscord).catch(() => {});
}
$("#discordOn").addEventListener("change", (e) => { XDISCORD().on = e.target.checked; saveSettings(); syncDiscord(); });
$("#discordClientId").addEventListener("change", (e) => { XDISCORD().clientId = e.target.value.trim(); saveSettings(); });
$("#discordSecret").addEventListener("change", (e) => { XDISCORD().clientSecret = e.target.value.trim(); saveSettings(); });
$("#discordMuteSync").addEventListener("change", (e) => { XDISCORD().muteSync = e.target.checked; saveSettings(); });
$("#discordTest").addEventListener("click", () => engine.discordVoice("mute").then((m) => toast(m ? "Muted in Discord" : "Unmuted in Discord")).catch(fail));
$("#discordSignOut").addEventListener("click", async () => {
  await engine.discordSignOut().catch(fail);
  settings.discordSignedIn = false;
  $("#discordSignOut").hidden = true;
  toast("Signed out of Discord. Sleekmeeter asks Discord again next time it connects.");
});
$("#discordBadge").addEventListener("click", () => {
  const what = discordState.deaf ? "deaf" : "mute";
  engine.discordVoice(what, false).catch(fail);
});
if (!SIDE) {
  engine.onDiscordStatus(paintDiscord).catch(() => {});
  engine.discordStatus().then(paintDiscord).catch(() => {});
}

/* ---------- webhooks and MQTT ---------- */
const HOOK_EVENTS = [["*", "Everything"], ["live-start", "Went live"], ["live-end", "Stream ended"], ["recording-start", "Recording started"],
  ["recording-end", "Recording stopped"], ["mic-muted", "Mic muted"], ["mic-unmuted", "Mic unmuted"], ["brb-on", "Be right back on"],
  ["brb-off", "Back live"], ["scene", "Scene loaded"], ["resume", "PC woke up"], ["discord-voice", "Joined or left Discord voice"]];
let hooksTimer = 0;
function syncHooks() {
  const h = XHOOKS(), m = h.mqtt;
  $("#hooksOn").checked = !!h.on;
  $("#hooksOpts").hidden = !h.on;
  const list = $("#hookList");
  list.textContent = "";
  h.webhooks.forEach((hook, idx) => {
    const url = xEl("input", { type: "url", value: hook.url || "", placeholder: "https://…", spellcheck: false, autocomplete: "off" });
    url.setAttribute("aria-label", "Webhook address");
    url.addEventListener("change", () => { hook.url = url.value.trim(); saveSettings(); });
    const fmt = xEl("select");
    fmt.setAttribute("aria-label", "Format");
    fmt.append(new Option("JSON", "json"), new Option("Discord channel", "discord"));
    fmt.value = hook.format || "json";
    fmt.addEventListener("change", () => { hook.format = fmt.value; saveSettings(); });
    const ev = xEl("select");
    ev.setAttribute("aria-label", "When");
    for (const [v, l] of HOOK_EVENTS) ev.appendChild(new Option(l, v));
    ev.value = (hook.events && hook.events[0]) || "*";
    ev.addEventListener("change", () => { hook.events = [ev.value]; saveSettings(); });
    list.appendChild(xEl("div", { className: "rule hook-rule" }, url, fmt, ev, xDelBtn("Remove webhook", () => { h.webhooks.splice(idx, 1); saveSettings(); syncHooks(); })));
  });
  $("#mqttOn").checked = !!m.on;
  $("#mqttOpts").hidden = !m.on;
  $("#mqttHost").value = m.host || "";
  $("#mqttPort").value = m.port || 1883;
  $("#mqttUser").value = m.user || "";
  $("#mqttPass").value = m.password || "";
  $("#mqttPrefix").value = m.prefix || "sleekmeeter";
  $("#mqttDiscovery").checked = m.discovery !== false;
  $("#mqttCommands").checked = !!m.commands;
  paintHooks();
  clearInterval(hooksTimer);
  hooksTimer = setInterval(() => { if (!settingsDlg.open) clearInterval(hooksTimer); else paintHooks(); }, 2000);
}
async function paintHooks() {
  const h = XHOOKS();
  const s = await engine.hooksStatus().catch(() => null);
  if (!s) return;
  $("#mqttStatusText").textContent = h.mqtt.on ? s.mqtt.message || "" : "";
  const w = s.webhook;
  if (w) $("#hookStatus").textContent = `Last: ${w.event} → ${w.ok ? "sent" : "failed"} (${w.message})`;
  $("#hooksNote").textContent = !h.on ? "" : [h.webhooks.length === 1 ? "1 webhook" : h.webhooks.length ? `${h.webhooks.length} webhooks` : "", h.mqtt.on ? (s.mqtt.connected ? "MQTT connected" : "MQTT not connected") : ""].filter(Boolean).join(" · ");
}
$("#hooksOn").addEventListener("change", (e) => { XHOOKS().on = e.target.checked; saveSettings(); syncHooks(); });
$("#addHook").addEventListener("click", () => { XHOOKS().webhooks.push({ url: "", format: "json", events: ["*"], on: true }); saveSettings(); syncHooks(); $("#hookList").lastElementChild?.querySelector("input")?.focus(); });
$("#hooksTest").addEventListener("click", async () => {
  await saveNow();
  await engine.hooksTest().catch(fail);
  $("#hookStatus").textContent = "Test sent…";
  setTimeout(paintHooks, 1500);
});
for (const [id, key, num] of [["mqttHost", "host"], ["mqttPort", "port", true], ["mqttUser", "user"], ["mqttPass", "password"], ["mqttPrefix", "prefix"]]) {
  $("#" + id).addEventListener("change", (e) => { XHOOKS().mqtt[key] = num ? Math.max(1, Math.min(65535, +e.target.value || 1883)) : e.target.value.trim(); saveSettings(); });
}
$("#mqttOn").addEventListener("change", (e) => { XHOOKS().mqtt.on = e.target.checked; saveSettings(); syncHooks(); });
$("#mqttDiscovery").addEventListener("change", (e) => { XHOOKS().mqtt.discovery = e.target.checked; saveSettings(); });
$("#mqttCommands").addEventListener("change", (e) => { XHOOKS().mqtt.commands = e.target.checked; saveSettings(); });

/* ---------- setup templates ---------- */
// Roles are filled with this PC's channels when a template is applied: "hw"/"virt" inputs,
// "out-hw"/"out-virt" outputs. Each input says which output roles it's sent to.
const BUILTIN_TEMPLATES = [
  {
    id: "gaming-discord", name: "Gaming + Discord", minEdition: 2,
    description: "You hear the game and your friends on headphones; Discord hears only your mic.",
    roles: [
      { id: "mic", label: "Your microphone", kind: "hw", pick: 0 },
      { id: "game", label: "Game and desktop sound", kind: "virt", pick: 0 },
      { id: "chat", label: "Discord (set Discord's output to this)", kind: "virt", pick: 1 },
      { id: "phones", label: "Headphones", kind: "out-hw", pick: 0 },
      { id: "chatmic", label: "Mic for Discord (Discord's input)", kind: "out-virt", pick: 0 },
    ],
    strips: [
      { role: "mic", label: "Mic", sends: ["chatmic"], icon: "mic", color: "amber" },
      { role: "game", label: "Game", sends: ["phones"], icon: "game", color: "blue" },
      { role: "chat", label: "Discord", sends: ["phones"], icon: "chat", color: "violet" },
    ],
    buses: [{ role: "phones", label: "Headphones" }, { role: "chatmic", label: "Discord mic" }],
    note: "In Discord: Input device = the Voicemeeter output you chose for “Mic for Discord”, Output device = the input you chose for Discord.",
  },
  {
    id: "streamer-discord", name: "Streamer + Discord", minEdition: 2,
    description: "A separate stream mix with your mic, game and Discord, while Discord hears only your mic.",
    roles: [
      { id: "mic", label: "Your microphone", kind: "hw", pick: 0 },
      { id: "game", label: "Game and desktop sound", kind: "virt", pick: 0 },
      { id: "chat", label: "Discord", kind: "virt", pick: 1 },
      { id: "phones", label: "Headphones", kind: "out-hw", pick: 0 },
      { id: "chatmic", label: "Mic for Discord", kind: "out-virt", pick: 0 },
      { id: "stream", label: "Stream mix (OBS)", kind: "out-virt", pick: 1 },
    ],
    strips: [
      { role: "mic", label: "Mic", sends: ["chatmic", "stream"], icon: "mic", color: "amber" },
      { role: "game", label: "Game", sends: ["phones", "stream"], icon: "game", color: "blue" },
      { role: "chat", label: "Discord", sends: ["phones", "stream"], icon: "chat", color: "violet" },
    ],
    buses: [{ role: "phones", label: "Headphones" }, { role: "chatmic", label: "Discord mic" }, { role: "stream", label: "Stream mix" }],
    note: "In OBS add one Audio Input Capture of the stream mix output, and leave Desktop Audio off so nothing is doubled.",
  },
  {
    id: "podcast-two", name: "Podcast with two mics", minEdition: 2,
    description: "Two mics in the room and a remote guest on a call; a recording mix with everyone.",
    roles: [
      { id: "host", label: "Host mic", kind: "hw", pick: 0 },
      { id: "guest", label: "Guest mic", kind: "hw", pick: 1 },
      { id: "call", label: "Call app (Zoom, Discord, Riverside)", kind: "virt", pick: 1 },
      { id: "phones", label: "Headphones", kind: "out-hw", pick: 0 },
      { id: "callmic", label: "What the call hears", kind: "out-virt", pick: 0 },
      { id: "record", label: "Recording mix", kind: "out-virt", pick: 1 },
    ],
    strips: [
      { role: "host", label: "Host", sends: ["phones", "callmic", "record"], icon: "mic", color: "amber", mono: true },
      { role: "guest", label: "Guest", sends: ["phones", "callmic", "record"], icon: "people", color: "coral", mono: true },
      { role: "call", label: "Call", sends: ["phones", "record"], icon: "phone", color: "violet" },
    ],
    buses: [{ role: "phones", label: "Headphones" }, { role: "callmic", label: "To call" }, { role: "record", label: "Recording" }],
    note: "The call never hears itself, so there's no echo. Record the recording mix with Stream → Recorder.",
  },
  {
    id: "dual-pc-gaming", name: "Dual-PC stream (gaming PC)", minEdition: 2,
    description: "On the gaming PC: a stream mix that goes to the streaming PC over the network with VBAN.",
    roles: [
      { id: "mic", label: "Your microphone", kind: "hw", pick: 0 },
      { id: "game", label: "Game and desktop sound", kind: "virt", pick: 0 },
      { id: "chat", label: "Discord", kind: "virt", pick: 1 },
      { id: "phones", label: "Headphones", kind: "out-hw", pick: 0 },
      { id: "chatmic", label: "Mic for Discord", kind: "out-virt", pick: 0 },
      { id: "stream", label: "Mix for the streaming PC", kind: "out-virt", pick: 1 },
    ],
    strips: [
      { role: "mic", label: "Mic", sends: ["chatmic", "stream"], icon: "mic", color: "amber" },
      { role: "game", label: "Game", sends: ["phones", "stream"], icon: "game", color: "blue" },
      { role: "chat", label: "Discord", sends: ["phones", "stream"], icon: "chat", color: "violet" },
    ],
    buses: [{ role: "phones", label: "Headphones" }, { role: "chatmic", label: "Discord mic" }, { role: "stream", label: "To stream PC" }],
    note: "Next: ⋯ → VBAN network audio → Quick setup → Send an output to another PC, and pick “To stream PC”.",
    then: "vban",
  },
  {
    id: "console-chat", name: "Console + PC chat", minEdition: 2,
    description: "A console through a capture card or line in, with party chat on the PC and a stream mix.",
    roles: [
      { id: "mic", label: "Your microphone", kind: "hw", pick: 0 },
      { id: "console", label: "Console (capture card or line in)", kind: "hw", pick: 1 },
      { id: "chat", label: "PC voice chat", kind: "virt", pick: 1 },
      { id: "phones", label: "Headphones", kind: "out-hw", pick: 0 },
      { id: "chatmic", label: "Mic for voice chat", kind: "out-virt", pick: 0 },
      { id: "stream", label: "Stream mix", kind: "out-virt", pick: 1 },
    ],
    strips: [
      { role: "mic", label: "Mic", sends: ["chatmic", "stream"], icon: "mic", color: "amber" },
      { role: "console", label: "Console", sends: ["phones", "stream"], icon: "game", color: "green" },
      { role: "chat", label: "Chat", sends: ["phones", "stream"], icon: "chat", color: "violet" },
    ],
    buses: [{ role: "phones", label: "Headphones" }, { role: "chatmic", label: "Chat mic" }, { role: "stream", label: "Stream mix" }],
    note: "Capture cards add delay: if the console sound is late against the picture in OBS, add a sync offset to the video there.",
  },
];
const templatesDlg = $("#templatesDlg");
let tplCurrent = null, tplMap = {};
const tplCandidates = (kind) => {
  if (kind === "hw") return xStrips().filter((c) => isHw(c));
  if (kind === "virt") return xStrips().filter((c) => !isHw(c));
  if (kind === "strip") return xStrips();
  if (kind === "out-hw") return xBuses().filter((c) => isHw(c));
  if (kind === "out-virt") return xBuses().filter((c) => !isHw(c));
  return xBuses();
};
function openTemplates() {
  if (!templatesDlg.open) templatesDlg.showModal();
  $("#templatePick").hidden = false;
  $("#templateReview").hidden = true;
  const grid = $("#templateGrid");
  grid.textContent = "";
  const ed = layout ? layout.edition : 2;
  for (const t of BUILTIN_TEMPLATES) {
    const fits = ed >= (t.minEdition || 1) && tplFits(t);
    const card = xEl("button", { type: "button", className: "template-card", disabled: !connected || !fits },
      xEl("b", { textContent: t.name }), xEl("span", { textContent: t.description }),
      fits ? null : xEl("small", { textContent: "Needs Voicemeeter Banana or Potato" }));
    card.addEventListener("click", () => reviewTemplate(t));
    grid.appendChild(card);
  }
  if (!connected) grid.appendChild(xEl("p", { className: "hint", textContent: "Start Voicemeeter to use a template." }));
}
templatesDlg.addEventListener("click", (e) => { if (e.target === templatesDlg) templatesDlg.close(); });
function tplFits(t) {
  const need = {};
  for (const r of t.roles) need[r.kind] = (need[r.kind] || 0) + 1;
  return Object.entries(need).every(([k, n]) => tplCandidates(k).length >= n);
}
function validTemplate(t) {
  const ok = t && t.kind === "sleekmeeter-template" && Array.isArray(t.roles) && Array.isArray(t.strips) && t.roles.length <= 32 && t.strips.length <= 16;
  return ok && t.roles.every((r) => r && typeof r.id === "string" && ["hw", "virt", "strip", "out-hw", "out-virt", "out"].includes(r.kind))
    && t.strips.every((s) => s && typeof s.role === "string" && (!s.sends || Array.isArray(s.sends)));
}
function reviewTemplate(t) {
  tplCurrent = t;
  tplMap = {};
  $("#templatePick").hidden = true;
  $("#templateReview").hidden = false;
  $("#templateName").textContent = t.name || "Template";
  $("#templateDesc").textContent = t.description || "";
  $("#templateNote").textContent = t.note || "";
  const box = $("#templateRoles");
  box.textContent = "";
  const used = new Set();
  for (const r of t.roles) {
    const list = tplCandidates(r.kind);
    let pick = list[Math.min(r.pick ?? 0, list.length - 1)];
    if (pick && used.has(pick.prefix)) pick = list.find((c) => !used.has(c.prefix)) || pick;
    if (pick) used.add(pick.prefix);
    const sel = xEl("select", { id: `tplRole-${r.id}` });
    sel.appendChild(new Option("Leave out", ""));
    for (const ch of list) sel.appendChild(new Option(`${ch.info.id || ""} ${displayName(ch)}`.trim(), ch.prefix));
    sel.value = pick ? pick.prefix : "";
    tplMap[r.id] = sel.value;
    sel.addEventListener("change", () => { tplMap[r.id] = sel.value; renderTemplateChanges(); });
    box.appendChild(xEl("div", { className: "field wide" }, xEl("label", { htmlFor: sel.id, textContent: r.label || r.id }), sel));
  }
  renderTemplateChanges();
}
// [[param, value, text]] Voicemeeter changes, and appearance patches by channel key.
function templateChanges() {
  const t = tplCurrent, lines = [], looks = [];
  const chOf = (prefix) => chans.find((c) => c.prefix === prefix);
  const mapped = Object.values(tplMap).filter(Boolean);
  if (new Set(mapped).size !== mapped.length) return { error: "Two parts use the same channel. Pick a different channel for one of them." };
  const busRoles = t.roles.filter((r) => r.kind.startsWith("out")).map((r) => r.id);
  for (const s of t.strips) {
    const ch = chOf(tplMap[s.role]);
    if (!ch) continue;
    const d = ch.data || {};
    const name = displayName(ch);
    if (s.label && d.label !== s.label) lines.push([`${ch.prefix}.Label`, s.label, `Rename ${name} to “${s.label}”`]);
    for (const role of busRoles) {
      const bus = chOf(tplMap[role]);
      if (!bus) continue;
      const param = layout.buses[bus.i].param;
      const want = (s.sends || []).includes(role) ? 1 : 0;
      const arr = isHw(bus) ? d.a : d.b;
      const hwCount = layout.buses.filter((b) => b.kind === "hw").length;
      const have = arr ? arr[isHw(bus) ? bus.i : bus.i - hwCount] : null;
      if (have !== want) lines.push([`${ch.prefix}.${param}`, want, `${want ? "Send" : "Stop sending"} ${s.label || name} ${want ? "to" : "to"} ${displayName(bus)} (${bus.info.id})`]);
    }
    if (typeof s.gain === "number" && Math.abs((d.gain ?? 0) - s.gain) > 0.05) lines.push([`${ch.prefix}.Gain`, s.gain, `Set ${s.label || name} to ${s.gain} dB`]);
    if (typeof s.mono === "boolean" && !!d.mono !== s.mono) lines.push([`${ch.prefix}.Mono`, s.mono ? 1 : 0, `${s.mono ? "Mono" : "Stereo"} for ${s.label || name}`]);
    if (s.mute === false && d.mute) lines.push([`${ch.prefix}.Mute`, 0, `Unmute ${s.label || name}`]);
    if (s.icon || s.color) looks.push([ch, { icon: s.icon || look(ch).icon, color: s.color || look(ch).color }]);
  }
  for (const b of t.buses || []) {
    const ch = chOf(tplMap[b.role]);
    if (ch && b.label && (ch.data || {}).label !== b.label) lines.push([`${ch.prefix}.Label`, b.label, `Rename ${displayName(ch)} to “${b.label}”`]);
  }
  return { lines, looks };
}
function renderTemplateChanges() {
  const list = $("#templateChanges");
  list.textContent = "";
  const res = templateChanges();
  if (res.error) { list.appendChild(xEl("li", { textContent: res.error })); $("#templateApply").disabled = true; return; }
  $("#templateApply").disabled = !res.lines.length && !res.looks.length;
  for (const [, , text] of res.lines) list.appendChild(xEl("li", { textContent: text }));
  if (res.looks.length) list.appendChild(xEl("li", { textContent: `Icons and colours for ${res.looks.map(([ch]) => displayName(ch)).join(", ")}` }));
  if (!res.lines.length && !res.looks.length) list.appendChild(xEl("li", { textContent: "Nothing: your mixer already matches." }));
}
$("#templateBack").addEventListener("click", openTemplates);
$("#templateApply").addEventListener("click", async () => {
  const res = templateChanges();
  if (res.error) return;
  const btn = $("#templateApply");
  btn.disabled = true;
  try {
    await engine.backupBefore("setup template").catch(() => {});
    for (const [param, value] of res.lines) {
      if (typeof value === "string") await engine.setString(param, value);
      else await engine.setFloat(param, value);
    }
    for (const [ch, patch] of res.looks) setLook(ch, patch);
    toast(`${tplCurrent.name} applied. Your previous setup is in Settings → System & backup → Backups.`);
    const then = tplCurrent.then;
    templatesDlg.close();
    if (then === "vban") openVban("wizard");
  } catch (e) { fail(e); } finally { btn.disabled = false; }
});
$("#templateOpen").addEventListener("click", async () => {
  try {
    const t = await engine.templateOpen();
    if (!t) return;
    if (!validTemplate(t)) { toast("That template is damaged or from a newer Sleekmeeter."); return; }
    // A saved template's name and channel labels are someone's own words, like any channel name.
    keepNames("template", [t.name, t.description, ...(t.strips || []), ...(t.buses || [])].map((x) => (x && typeof x === "object" ? x.label : x)));
    reviewTemplate(t);
  } catch (e) { fail(e); }
});
$("#templateSave").addEventListener("click", async () => {
  if (!connected) { toast("Start Voicemeeter first"); return; }
  const name = $("#templateSaveName").value.trim() || "My setup";
  const hwBus = layout.buses.filter((b) => b.kind === "hw").length;
  const roles = [], strips = [], buses = [];
  for (const ch of xBuses()) {
    roles.push({ id: `out${ch.i}`, label: displayName(ch), kind: isHw(ch) ? "out-hw" : "out-virt", pick: isHw(ch) ? ch.i : ch.i - hwBus });
    if (ch.data?.label) buses.push({ role: `out${ch.i}`, label: ch.data.label });
  }
  const hwStrips = layout.strips.filter((s) => s.kind === "hw").length;
  for (const ch of xStrips()) {
    const d = ch.data || {};
    const sends = xBuses().filter((b) => (isHw(b) ? d.a?.[b.i] : d.b?.[b.i - hwBus])).map((b) => `out${b.i}`);
    roles.unshift({ id: `in${ch.i}`, label: displayName(ch), kind: isHw(ch) ? "hw" : "virt", pick: isHw(ch) ? ch.i : ch.i - hwStrips });
    const l = look(ch);
    strips.push({ role: `in${ch.i}`, label: d.label || "", sends, gain: d.gain ?? 0, mono: !!d.mono, icon: l.icon, color: l.color });
  }
  const template = { kind: "sleekmeeter-template", version: 1, name, description: `Shared from Sleekmeeter (${["", "Standard", "Banana", "Potato"][layout.edition] || "Voicemeeter"})`,
    minEdition: 1, roles: roles.sort((a, b) => (a.kind.startsWith("out") ? 1 : 0) - (b.kind.startsWith("out") ? 1 : 0)), strips, buses };
  try {
    const path = await engine.templateSave(template);
    if (path) toast(`Saved ${path}`);
  } catch (e) { fail(e); }
});
