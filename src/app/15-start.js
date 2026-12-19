/* Sleekmeeter mixer UI, part 15 of 15: Themes, the title bar, and starting the app.
   The parts load in order from index.html as plain scripts sharing one global scope (see
   src/app/README.md), so anything declared at the top of one part is visible in the others. */
"use strict";

/* ---------- start ---------- */
// Pure black for OLED screens (Settings → Appearance).
/* ---------- themes (Settings → Appearance) ---------- */
// Each theme is a set of colour and material tokens in themes.css, keyed by data-theme.
const THEMES = [
  // Dark first: the default desk, then deeper and more atmospheric, then retro; light and playful last.
  ["graphite", "Graphite", "Calm modern charcoal: hairline cards, tinted icons, soft keys and pill faders"],
  ["oled", "OLED black", "Pure black with hairline outlines, and meters and faders lit in each channel’s colour"],
  ["holo", "Holo", "Holographic foil: pearl-black cards with a rainbow foil rim, a light sweep and pearl chrome faders"],
  ["abyss", "Abyss", "The deep sea at night: bioluminescent rims, plankton meters and glowing lure faders"],
  ["snowfall", "Snowfall", "A snowy winter night: snow on every channel, knitted bands, fairy lights and snowball faders"],
  ["glass", "Glass", "Clear panes with prism rims over a bright, ever-moving spectrum of light"],
  ["lacquer", "Lacquer", "Show-car paint: candy lacquer channels with metal flake under a glossy clear coat, chrome keys and machined chrome faders"],
  ["neon", "Neon", "Neon signs on a brick wall: glass-tube outlines, tube-capsule faders and synth-coloured meters"],
  ["terminal", "Terminal", "Green phosphor, monospace, square corners"],
  ["glitch", "Glitch", "A corrupted signal: scanlines, magenta and cyan colour-split edges, pixel-block meters and block faders"],
  ["arcade", "Arcade", "8-bit cabinet with pixel corners and bright colours"],
  ["ceramic", "Ceramic", "Glazed porcelain: glossy white ceramic channels, each in its own coloured glaze, with ceramic pebble faders"],
  ["block", "Block", "Thick outlines, hard shadows and bright colour blocks"],
  ["transit", "Transit", "Station signage: line-coloured channels, interchange faders and a little train"],
  ["nordic", "Nordic", "Sage wool felt, linen keys, oak knobs and an oak shelf under each group"],
  ["sakura", "Sakura", "Spring blossom: washi-white cards, an ink branch, drifting petals and blossom faders"],
  ["aero", "Aero", "A bright sky over green hills: glossy glass channels, gel buttons, orb faders and rising bubbles"],
  ["riso", "Riso", "A risograph zine: fluoro pink and blue ink slightly off-register, halftone meters and sticker faders"],
  ["bricks", "Bricks", "Toy building bricks: glossy plastic channels with studs, on a baseplate, with brick faders"],
  ["clay", "Clay", "Claymation: lumpy, hand-pressed clay channels with fingerprints, rolled-clay meters and clay-ball faders"],
  ["bubblegum", "Bubblegum", "Pink, sparkly and cute, with heart faders and emoji icons"],
];
// Before themes there was only "Pure black for OLED" (settings.oled).
// Retired themes fall back to Graphite, the default.
const RETIRED = {
  midnight: "graphite", minimal: "graphite", clean: "graphite", analog: "graphite", studio: "graphite",
  ink: "graphite", deco: "graphite", haunted: "graphite", cosmic: "graphite", rack: "graphite",
  titanium: "graphite", afterburner: "graphite", opal: "graphite", onyx: "graphite",
  afterhours: "graphite", caldera: "graphite", blueprint: "graphite",
  letterpress: "graphite", eventhorizon: "graphite", lunar: "graphite",
  observatory: "graphite", mission: "graphite", sumi: "graphite",
  hyrule: "glitch", hadal: "glass", sticker: "block",
  // Retired in 0.22: each moves to the closest theme that stays.
  peach: "bubblegum", greenhouse: "nordic", cassette: "nordic", groovy: "nordic", console: "graphite",
  darkroom: "riso", watercolour: "riso",
  // Retired in 0.24: Holo took Halo's place; Overclock and Outrun were too close to Glitch and Neon.
  halo: "holo", overclock: "glitch", outrun: "neon",
};
// Said once, to anyone still on a theme retired in this version: [its name, where it went].
const RETIRED_NOTICE = { halo: ["Halo", "Holo"], overclock: ["Overclock", "Glitch"], outrun: ["Outrun", "Neon"] };
const currentTheme = () => {
  const t = RETIRED[settings.theme] || settings.theme;
  return THEMES.some((x) => x[0] === t) ? t : settings.oled ? "oled" : "graphite";
};
let autoTheme = "";
// Theme effects are opt-in: performance comes first, so motion is off until it is chosen.
const themeMotion = () => ["off", "subtle", "full"].includes(settings.themeMotion) ? settings.themeMotion : "off";
// While the window is not in front, looping theme effects pause (themes.css, body.is-idle).
const syncIdle = () => document.body.classList.toggle("is-idle", document.hidden || !document.hasFocus());
window.addEventListener("focus", syncIdle);
window.addEventListener("blur", syncIdle);
document.addEventListener("visibilitychange", syncIdle);
syncIdle();
$("#themeMotion").addEventListener("change", (e) => {
  settings.themeMotion = e.target.value;
  document.body.dataset.themeMotion = themeMotion();
  saveSettings();
});

/* ---------- themed logos, particles and the Liquid Glass light (theme makeover) ---------- */
// Each theme draws the Sleekmeeter mark (a tile with three faders) its own way. [viewBox, inner SVG]
const markBars = (f1, f2, f3, track, rx = 1.1, x = [6, 11, 16], top = 5, h = 14) => {
  const fills = [[f1, 7], [f2, 11], [f3, 9]];
  return x.map((xx, k) => (track ? '<rect x="' + xx + '" y="' + top + '" width="2.2" height="' + h + '" rx="' + rx + '" fill="' + track + '"/>' : "")
    + '<rect x="' + xx + '" y="' + (top + h - fills[k][1]) + '" width="2.2" height="' + fills[k][1] + '" rx="' + rx + '" fill="' + fills[k][0] + '"/>').join("");
};
const BASE_MARK = '<rect x="1" y="1" width="22" height="22" rx="6" fill="var(--panel-hi)"/>' + markBars("var(--amber)", "var(--amber)", "var(--cyan)", "var(--track)");
const THEME_LOGOS = {
  oled: '<rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#000" stroke="#2c2c33"/>' + markBars("#ffb000", "#ffb000", "#00d5ff", "#111116"),
  aero: '<defs><linearGradient id="bm-ae" x2="0" y2="1"><stop stop-color="#8fdcff"/><stop offset="1" stop-color="#1590d6"/></linearGradient></defs><rect x="1" y="1" width="22" height="22" rx="7" fill="url(#bm-ae)" stroke="#0d6fb0" stroke-width=".6"/>' + markBars("#fff", "#fff", "#c9f7c1", "#ffffff40") + '<path d="M1.5 8a6.5 6.5 0 0 1 6.5-6.5h8A6.5 6.5 0 0 1 22.5 8v2H1.5z" fill="#fff" fill-opacity=".35"/>',
  riso: '<rect x="3" y="3" width="20" height="20" fill="#ff48b0"/><rect x="1" y="1" width="20" height="20" fill="#f8f4eb" stroke="#0078bf" stroke-width="1.6"/>' + markBars("#0078bf", "#0078bf", "#ff48b0", "", 0, [5.4, 9.9, 14.4]),
  glass: '<circle cx="12" cy="12" r="11" fill="#ffffff3a" stroke="#ffffffcc" stroke-width=".8"/><ellipse cx="9" cy="6" rx="6" ry="3" fill="#ffffff70"/>' + markBars("#fff", "#fff", "#cfefff", "#ffffff40"),
  transit: '<rect x="1" y="1" width="22" height="22" rx="5" fill="#1b1b1b"/><path d="M7.1 5v14M12.1 5v14M17.1 5v14" stroke="#ffffff30" stroke-width="2.2" stroke-linecap="round" stroke-dasharray="2 2"/><path d="M7.1 19v-7M12.1 19V8M17.1 19v-5" stroke-width="2.2" stroke-linecap="round"/><circle cx="7.1" cy="12" r="2.2" fill="#fff" stroke="#e8502e" stroke-width="1.2"/><circle cx="12.1" cy="8" r="2.2" fill="#fff" stroke="#0a7ad1" stroke-width="1.2"/><circle cx="17.1" cy="14" r="2.2" fill="#fff" stroke="#00985f" stroke-width="1.2"/>',
  neon: '<rect x="1.8" y="1.8" width="20.4" height="20.4" rx="6" fill="none" stroke="#ff2e97" stroke-width="1.6"/>' + markBars("#ff2e97", "#ff2e97", "#19f0ff", ""),
  terminal: '<rect x="1.5" y="1.5" width="21" height="21" fill="#021a0a" stroke="#3dff7a" stroke-width="1"/>' + markBars("#3dff7a", "#3dff7a", "#b6ff5c", "#0a3318", 0),
  arcade: '<g shape-rendering="crispEdges"><rect x="3" y="3" width="21" height="21" fill="#ff3bd0"/><rect x="0" y="0" width="21" height="21" fill="#ffe14a"/><rect x="4" y="9" width="3" height="9" fill="#2c1268"/><rect x="9" y="5" width="3" height="13" fill="#2c1268"/><rect x="14" y="8" width="3" height="10" fill="#3df0ff"/><rect x="14" y="8" width="3" height="3" fill="#2c1268"/></g>',
  block: '<rect x="4" y="4" width="19" height="19" fill="#111"/><rect x="1" y="1" width="19" height="19" fill="#ffe24a" stroke="#111" stroke-width="2"/><rect x="4.5" y="9" width="3" height="8" fill="#ff6b1a" stroke="#111"/><rect x="9" y="5.5" width="3" height="11.5" fill="#8a5cff" stroke="#111"/><rect x="13.5" y="8" width="3" height="9" fill="#2ad1ff" stroke="#111"/>',
  bubblegum: '<defs><linearGradient id="bm-bg" x2="0" y2="1"><stop stop-color="#ff9ed2"/><stop offset="1" stop-color="#ff3d9a"/></linearGradient></defs><path d="M12 22C4 16.5 1 12.5 1 8.3 1 4.8 3.6 2.4 6.7 2.4c2.1 0 3.9 1.1 5.3 2.9 1.4-1.8 3.2-2.9 5.3-2.9 3.1 0 5.7 2.4 5.7 5.9 0 4.2-3 8.2-11 13.7z" fill="url(#bm-bg)"/><ellipse cx="6.5" cy="6.4" rx="2.4" ry="1.4" fill="#ffffffaa" transform="rotate(-25 6.5 6.4)"/>' + markBars("#fff", "#fff", "#e9dcff", "#ffffff40", 1.1, [7.4, 11, 14.6], 7.5, 10),
  holo: '<defs><linearGradient id="bm-ho" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#7df3ff"/><stop offset=".35" stop-color="#b99bff"/><stop offset=".7" stop-color="#ff8fcf"/><stop offset="1" stop-color="#ffe08a"/></linearGradient></defs><rect x="1" y="1" width="22" height="22" rx="7" fill="#15141d"/><rect x="1.6" y="1.6" width="20.8" height="20.8" rx="6.4" fill="none" stroke="url(#bm-ho)" stroke-width="1.2"/>' + markBars("url(#bm-ho)", "url(#bm-ho)", "#7df3ff", "#ffffff14"),
  snowfall: '<rect x="1" y="1" width="22" height="22" rx="7" fill="#1d2b4b"/><path d="M1 7.5V8a7 7 0 0 1 7-7h8a7 7 0 0 1 7 7v-.5c-1.6 1.6-3 .6-4.4 1.4-1.6.9-3.2-.4-4.9.3-1.8.7-3.3-.6-5 .1C5.9 10 3 9.6 1 7.5z" fill="#fff"/>' + markBars("#e0435a", "#3aa36b", "#f2c14e", "#ffffff1f", 1.1, [6, 11, 16], 10, 10),
  sakura: '<g transform="translate(12 12)" fill="#ffd3df" stroke="#e0618a" stroke-width=".7"><path id="bm-sk" d="M0 0C-4-3-4-9 0-11-.8-9.6.8-9.6 0-11 4-9 4-3 0 0Z"/><use href="#bm-sk" transform="rotate(72)"/><use href="#bm-sk" transform="rotate(144)"/><use href="#bm-sk" transform="rotate(216)"/><use href="#bm-sk" transform="rotate(288)"/></g><circle cx="12" cy="12" r="2.6" fill="#c8323a"/>',
  bricks: '<rect x="1" y="5" width="22" height="17" rx="2.5" fill="#e3242b"/><rect x="1" y="19" width="22" height="3" rx="1.5" fill="#9a1015"/><rect x="4" y="2" width="6" height="4" rx="1.2" fill="#e3242b"/><rect x="14" y="2" width="6" height="4" rx="1.2" fill="#e3242b"/><rect x="4" y="2" width="6" height="1.4" rx=".7" fill="#ff7a7e"/><rect x="14" y="2" width="6" height="1.4" rx=".7" fill="#ff7a7e"/>' + markBars("#fff", "#fff", "#ffe14a", "#00000033", 1.1, [6, 11, 16], 8, 10),
  clay: '<path d="M3 3.5c5-3 13-3 18 0 2.2 5 2.2 12 0 16.5-5 3-13 3-18 0-2.2-5-2.2-11.5 0-16.5z" fill="#e2725b"/><path d="M4 5c4-2 10-2 15-.5" stroke="#ffffff70" stroke-width="1.4" fill="none" stroke-linecap="round"/>' + markBars("#fff7ec", "#fff7ec", "#fff7ec", "#00000026", 1.1),
  glitch: '<rect x="0" y="0" width="22" height="22" fill="none" stroke="#ff2bd6" stroke-width="1" opacity=".8"/><rect x="2" y="2" width="21.5" height="21.5" fill="none" stroke="#00f0ff" stroke-width="1" opacity=".8"/><rect x="1" y="1" width="22" height="22" fill="#0b0a10"/>' + markBars("#ff2bd6", "#00f0ff", "#e8ff00", "#ffffff14", 0),
  lacquer: '<defs><radialGradient id="bm-lq" cx=".3" cy="0" r="1.1"><stop stop-color="#e0606e"/><stop offset=".4" stop-color="#b3001b"/><stop offset="1" stop-color="#4a000b"/></radialGradient></defs><rect x="1" y="1" width="22" height="22" rx="6" fill="url(#bm-lq)"/><path d="M1.6 9.5 9.5 1.6h3.4L1.6 12.9z" fill="#ffffff38"/>' + markBars("#fff", "#fff", "#fff", "#00000045"),
  ceramic: '<rect x="1" y="1" width="22" height="22" rx="8" fill="#fbfbf9" stroke="#00000014" stroke-width=".6"/><ellipse cx="9" cy="4.5" rx="6" ry="2" fill="#fff"/>' + markBars("#2448a8", "#5f9a84", "#c8643c", "#00000014"),
  graphite: '<rect x="1" y="1" width="22" height="22" rx="7" fill="#1d1e23" stroke="#ffffff24" stroke-width=".8"/>' + markBars("#7b93ff", "#7b93ff", "#3ddc97", "#2c2d34"),
  abyss: '<defs><radialGradient id="bm-ab" cx=".5" cy=".1" r="1"><stop stop-color="#0f4a66"/><stop offset=".6" stop-color="#06182a"/><stop offset="1" stop-color="#020812"/></radialGradient></defs><rect x="1" y="1" width="22" height="22" rx="7" fill="url(#bm-ab)" stroke="#3ff2d666" stroke-width=".6"/>' + markBars("#3ff2d6", "#3ff2d6", "#7fb8ff", "#7fe9ff1f") + '<circle cx="18.6" cy="4.4" r=".8" fill="#e6fffb" opacity=".8"/><circle cx="4.8" cy="7.2" r=".5" fill="#e6fffb" opacity=".5"/>',
  nordic: '<defs><radialGradient id="bm-no" cx=".5" cy="0" r="1.1"><stop stop-color="#71807a"/><stop offset="1" stop-color="#4b5853"/></radialGradient></defs><rect x="1" y="1" width="22" height="22" rx="7" fill="url(#bm-no)"/>' + markBars("#f5f2ec", "#f5f2ec", "#d9774b", "#0000003a"),
};
let markFor = "";
function paintBrandMark(theme) {
  if (theme === markFor) return;
  markFor = theme;
  const logo = THEME_LOGOS[theme];
  const [vb, inner] = Array.isArray(logo) ? logo : ["0 0 24 24", logo || BASE_MARK];
  document.querySelectorAll(".brand-mark").forEach((svg) => { svg.setAttribute("viewBox", vb); svg.innerHTML = inner; });
}
// Drifting particles: [count, shortest and longest loop in seconds]. Stars and marine snow start above the window.
const THEME_FX = { arcade: [30, 4, 9], bubblegum: [16, 2.5, 5], abyss: [40, 22, 48], aero: [12, 26, 48], snowfall: [46, 11, 24], sakura: [16, 13, 24] };
let fxFor = "";
function fillThemeFx(theme) {
  if (theme === fxFor) return;
  fxFor = theme;
  const layer = document.querySelector(".theme-fx");
  if (!layer) return;
  layer.textContent = "";
  const fx = THEME_FX[theme];
  if (!fx || SIDE) return;
  const [n, d0, d1] = fx;
  for (let k = 0; k < n; k++) {
    const b = document.createElement("b");
    b.style.setProperty("--x", (Math.random() * 100).toFixed(1) + "%");
    b.style.setProperty("--y", theme === "abyss" ? (-2 - Math.random() * 8).toFixed(1) + "%" : theme === "arcade" ? (-10 - Math.random() * 100).toFixed(1) + "%" : theme === "bubblegum" ? (8 + Math.random() * 84).toFixed(1) + "%" : theme === "aero" ? (102 + Math.random() * 10).toFixed(1) + "%" : theme === "snowfall" || theme === "sakura" ? (-4 - Math.random() * 8).toFixed(1) + "%" : "0");
    if (theme === "aero") b.style.setProperty("--s", (10 + Math.random() * 26).toFixed(0) + "px");
    if (theme === "snowfall") b.style.setProperty("--s", (2 + Math.random() * 3.5).toFixed(1) + "px");
    if (theme === "sakura") b.style.setProperty("--s", (8 + Math.random() * 6).toFixed(1) + "px");
    b.style.setProperty("--d", (d0 + Math.random() * (d1 - d0)).toFixed(1) + "s");
    b.style.setProperty("--dl", (-Math.random() * d1).toFixed(1) + "s");
    layer.appendChild(b);
  }
}
function applyTheme() {
  document.body.dataset.theme = RETIRED[autoTheme] || autoTheme || currentTheme();
  document.body.dataset.themeMotion = themeMotion();
  paintBrandMark(document.body.dataset.theme);
  fillThemeFx(document.body.dataset.theme);
  // Fonts and spacing change with the theme, so strips must be re-sized to their names.
  lastSizes = "";
  requestAnimationFrame(() => sizeToNames());
  document.fonts.ready.then(() => requestAnimationFrame(fitNames));
}
function renderThemes() {
  $("#themeMotion").value = themeMotion();
  renderThemePool();
  const grid = $("#themePicker");
  if (!grid.childElementCount) {
    for (const [id, name, about] of THEMES) {
      const b = document.createElement("button");
      b.type = "button"; b.className = "theme-card"; b.dataset.theme = id; b.dataset.color = "amber";
      b.setAttribute("role", "radio");
      b.title = about;
      // A tiny desk in the theme's own colours: two modules with keys, meters and caps.
      const mod = (lit) => `<span class="tc-mod"><span class="tc-keys"><i class="${lit ? "on a" : ""}"></i><i class="${lit ? "" : "on b"}"></i></span>`
        + `<span class="tc-fader"><span class="tc-well"><b style="height:${lit ? 62 : 44}%"></b></span><span class="tc-slot"><span class="tc-cap" style="bottom:${lit ? 52 : 34}%"></span></span></span>`
        + `<span class="tc-mute${lit ? "" : " on"}"></span></span>`;
      b.innerHTML = `<span class="tc-desk">${mod(true)}${mod(false)}</span><span class="tc-name">${name}</span><span class="tc-about">${about}</span>`;
      b.addEventListener("click", () => {
        settings.theme = id;
        settings.oled = id === "oled"; // older versions read this
        applyTheme();
        renderThemes();
        saveSettings();
      });
      grid.appendChild(b);
    }
  }
  const cur = currentTheme();
  const cards = [...grid.querySelectorAll(".theme-card")];
  cards.forEach((b) => b.setAttribute("aria-checked", String(b.dataset.theme === cur)));
  // Closed: show three (the one in use plus the first others); the button shows the rest.
  const keep = new Set([cur]);
  for (const b of cards) if (keep.size < 3) keep.add(b.dataset.theme);
  cards.forEach((b) => { b.hidden = !themesOpen && !keep.has(b.dataset.theme); });
  const more = $("#themeMore");
  more.setAttribute("aria-expanded", String(themesOpen));
  $("#themeMoreText").textContent = themesOpen ? "Show fewer themes" : `Show all ${cards.length} themes (${cards.length - 3} more)`;
  if (!more.dataset.bound) {
    more.dataset.bound = "1";
    more.addEventListener("click", () => { themesOpen = !themesOpen; renderThemes(); });
    // Any theme but the one in use (not limited to the ticked ones: this is for trying them).
    $("#themeSurprise").addEventListener("click", () => {
      const now = currentTheme(), pool = THEMES.map((t) => t[0]).filter((id) => id !== now);
      settings.theme = pool[Math.floor(Math.random() * pool.length)];
      settings.oled = settings.theme === "oled"; // older versions read this
      applyTheme();
      renderThemes();
      saveSettings();
    });
  }
}
let themesOpen = false;

/* ---------- once per start (mixer window only): retired themes and a random theme ---------- */
// The ids a random start can pick: the ticked ones (two or more), otherwise every theme.
const themePool = () => {
  const all = THEMES.map((t) => t[0]);
  if (settings.themeOnStart !== "picked") return all;
  const ticked = (settings.themePool || []).filter((id) => all.includes(id));
  return ticked.length >= 2 ? ticked : all;
};
function startTheme() {
  const was = settings.theme, note = RETIRED_NOTICE[was];
  if (note) {
    settings.theme = RETIRED[was];
    setTimeout(() => toast(`${note[0]} has been retired, so Sleekmeeter switched you to ${note[1]}, the closest theme. You can pick any other in Settings.`,
      { label: "Choose a theme", run: () => { themesOpen = true; openSettings("appearance"); } }, 15000), 1500);
  }
  if (settings.themeOnStart === "random" || settings.themeOnStart === "picked") {
    const now = currentTheme(), pool = themePool().filter((id) => id !== now);
    if (pool.length) settings.theme = pool[Math.floor(Math.random() * pool.length)];
  }
  if (settings.theme !== was) {
    settings.oled = settings.theme === "oled"; // older versions read this
    saveSettings();
  }
}
function renderThemePool() {
  const mode = settings.themeOnStart || "";
  $("#themeOnStart").value = mode;
  $("#themePool").hidden = mode !== "picked";
  const list = $("#themePoolList");
  if (!list.childElementCount) {
    for (const [id, name] of THEMES) {
      const l = document.createElement("label");
      l.className = "check";
      l.innerHTML = `<input type="checkbox" value="${id}"><span>${name}</span>`;
      list.appendChild(l);
    }
    list.addEventListener("change", () => {
      settings.themePool = [...list.querySelectorAll("input:checked")].map((i) => i.value);
      saveSettings();
    });
    $("#themeOnStart").addEventListener("change", (e) => {
      settings.themeOnStart = e.target.value;
      // First time: start with every theme ticked, so unticking is all there is to do.
      if (e.target.value === "picked" && !(settings.themePool || []).length) settings.themePool = THEMES.map((t) => t[0]);
      renderThemePool();
      saveSettings();
    });
  }
  const pool = new Set(settings.themePool || []);
  list.querySelectorAll("input").forEach((i) => { i.checked = pool.has(i.value); });
}

/* ---------- the app's own title bar buttons (the window has no Windows frame) ---------- */
function setupWindowChrome() {
  const api = window.__TAURI__ && window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow
    ? window.__TAURI__.window.getCurrentWindow() : null;
  const preview = /[?&]chrome\b/.test(location.search); // the browser preview can show them too
  if (PANEL || !((api && api.label === "main") || preview)) return;
  document.body.classList.add("custom-chrome");
  $("#winctl").hidden = false;
  const run = (name) => { if (api) Promise.resolve(api[name]()).catch(() => {}); };
  $("#wcMin").addEventListener("click", () => run("minimize"));
  $("#wcMax").addEventListener("click", () => run("toggleMaximize"));
  $("#wcClose").addEventListener("click", () => run("close"));
  // Drag the window by the top bar; double-click it to maximise or restore.
  $(".bar").addEventListener("mousedown", (e) => {
    if (e.button !== 0 || e.target.closest("button, input, select, a, .menu, label")) return;
    if (e.detail === 2) { if (!settings.mini) run("toggleMaximize"); return; }
    run("startDragging");
  });
  if (api && api.onResized) {
    let t = 0;
    const sync = () => Promise.resolve(api.isMaximized()).then((m) => {
      document.body.classList.toggle("maxed", !!m);
      $("#wcMax").title = $("#wcMax").ariaLabel = m ? "Restore" : "Maximise";
    }).catch(() => {});
    api.onResized(() => { clearTimeout(t); t = setTimeout(sync, 120); }).catch(() => {});
    sync();
  }
}

async function init() {
  // Register for every window before reading settings so no old snapshot survives an import.
  await engine.onSetupImported(reloadImportedSetup).catch(() => {});
  await engine.onSettingsChanged((s) => {
    if (s?.migrationEpoch && s.migrationEpoch !== settings.migrationEpoch) reloadImportedSetup({ settings: s });
  }).catch(() => {});
  await loadSettings();
  await applyLanguage();
  const importedBackup = sessionStorage.getItem("setupImportedBackup");
  if (importedBackup) { sessionStorage.removeItem("setupImportedBackup"); setTimeout(() => toast(`Setup imported. Backup: ${importedBackup}. Review your imported scene before loading it.`), 800); }
  setupWindowChrome();
  if (!SIDE) startTheme();
  applyTheme();
  buildChannels(settings.edition || 2);
  applyTray();
  pinBtn.setAttribute("aria-pressed", String(!!settings.alwaysOnTop));
  if (PANEL) {
    // Pinned, fixed panel: mini rows only. Looks and hidden channels come from the mixer's settings.
    document.body.classList.add("is-mini", "is-panel");
    $("#desk").hidden = true;
    $("#miniView").hidden = false;
    engine.onPanelShown(async () => {
      await loadSettings();
      applyTheme();
      applyPanelDock();
      chans.forEach(paintLook);
      applyPanelOptions();
      applyVisibility();
    }).catch(() => {});
    applyPanelDock();
    applyPanelOptions();
    engine.onDiscordStatus(paintDiscord)
      .then(() => engine.discordStatus()).then(paintDiscord).catch(() => {});
    engine.onMicFxStatus(paintPanelMic).then(() => engine.micFxStatus()).then(paintPanelMic).catch(() => {});
    engine.onMicEngine((m) => { if (m) { settings.micFx = m; paintPanelMic(); } }).catch(() => {});
    // Saved in the mixer (theme, colours, panel options): follow at once, even while open.
    engine.onSettingsChanged((s) => {
      if (!s) return;
      settings = Object.assign(clone(DEFAULT_SETTINGS), s);
      delete settings.autoTheme;
      applyTheme();
      applyPanelDock();
      chans.forEach(paintLook);
      applyPanelOptions();
      applyVisibility();
    }).catch(() => {});
  } else if (MIXWIN) {
    setupMixWindow();
    // Looks, names and theme are changed in the main window: follow at once.
    engine.onSettingsChanged((s) => {
      if (!s) return;
      settings = Object.assign(clone(DEFAULT_SETTINGS), s);
      delete settings.autoTheme;
      applyTheme();
      if (lastState) applyMixFor(lastState);
    }).catch(() => {});
  } else {
    setMini(!!settings.mini, false);
    // Know when the popped-out window opens or closes, so Mix brings it forward.
    engine.onSettingsChanged((s) => {
      if (!s) return;
      for (const key of ["mixWinOpen", "mixViewMode", "personalBus", "audienceBus"]) if (key in s) settings[key] = s[key];
    }).catch(() => {});
  }
  wakeMeters();
  engine.onThemeAuto((e) => { autoTheme = (e && e.theme) || ""; applyTheme(); }).catch(() => {});
  if (!SIDE) {
    pollInputEffects();
    // Sleekmeeter sends mic clean-up changes as they happen (micfx-status); asking now and then
    // only catches anything missed while the window was being made.
    engine.onMicFxStatus(applyMicFxStatus).catch(() => {});
    setInterval(pollInputEffects, 15000);
    engine.obsStatus().then(applyObs).catch(() => {});
    engine.onObsStatus(applyObs).catch(() => {});
    engine.twitchStatus().then(applyTwitch).catch(() => {});
    engine.onTwitchStatus(applyTwitch).catch(() => {});
    engine.onAlert(onAlert).catch(() => {});
    engine.onGoLive(onGoLive).catch(() => {});
  }
  engine.onSceneAuto((e) => {
    setScene(e.scene);
    if (!SIDE) toast(`Loaded “${e.scene}” for ${e.app}`);
  }).catch(() => {});
  if (!SIDE) {
    engine.windowsOutput().then(paintWindowsOutput).catch(() => {});
    engine.onWindowsOutput(paintWindowsOutput).catch(() => {});
    engine.onEngineRestart((e) => toast(e.resume || !e.device ? "The PC woke up, so Sleekmeeter restarted the audio engine"
      : `${e.device} is back, so Sleekmeeter restarted the audio engine`)).catch(() => {});
    engine.onOutputFallback((e) => toast(`A${e.bus + 1} switched to ${e.name}`)).catch(() => {});
    // A shortcut or Stream Deck key turned ducking on or off, changed its amount or picked a theme.
    engine.onSettingsChanged((s) => {
      if (s && s.ducking) settings.ducking = s.ducking;
      if (s && s.theme && s.theme !== settings.theme) { settings.theme = s.theme; applyTheme(); if (settingsDlg.open) renderThemes(); }
      if (s && "panelDocked" in s) { settings.panelDocked = s.panelDocked; if (settingsDlg.open) syncChecks(); }
      if (settingsDlg.open) syncFadeDuck();
    }).catch(() => {});
    // A shortcut, Stream Deck key, the phone or the go-live check switched the noise removal engine.
    engine.onMicEngine((m) => { if (m) { settings.micFx = m; if (settingsDlg.open) syncMicFx(); } }).catch(() => {});
    // A scene put back the Sound tab settings (EQ preset, Steadier volume, Volume limit).
    engine.onSoundFx((fx) => { if (fx) { settings.soundFx = fx; refreshSoundFxFields(); } }).catch(() => {});
    // A shortcut, MIDI, Stream Deck key, the phone or a scene switched auto upmix or moved it.
    engine.onAutoUpmix((au) => { if (au) { settings.autoUpmix = au; paintBusModes(); repaintAutoUpmix?.(); } }).catch(() => {});
    engine.onFileDrop(onFilesDropped).catch(() => {});
    engine.onMidiLearned(onMidiLearned).catch(() => {});
  }
  fitHeader();
  checkForUpdate();
  scheduleLoud();
  offerWhatsNew().then(offerSetup).then(offerStreamDeck).then(offerUsage);
  // Show the window once the first frame with the real layout is drawn.
  requestAnimationFrame(() => requestAnimationFrame(() => engine.uiReady().catch(() => {})));
  // Names are measured with the real font once it has loaded.
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => { lastSizes = ""; sizeToNames(); });
  await engine.start(applyState, applyLevels);
}
init().catch(fail);
