/* Volume notices and live Discord speakers can share the same overlay. */
(function () {
  "use strict";
  // Same taper as the mixer faders so the bar matches fader position.
  const TAPER = [[-60, 0], [-40, 0.17], [-20, 0.44], [-10, 0.64], [0, 0.84], [12, 1]];
  function dbToPos(db) {
    if (!(db > -60)) return 0;
    if (db >= 12) return 1;
    for (let i = 1; i < TAPER.length; i++) {
      const [d1, p1] = TAPER[i], [d0, p0] = TAPER[i - 1];
      if (db <= d1) return p0 + ((db - d0) / (d1 - d0)) * (p1 - p0);
    }
    return 1;
  }
  const fmt = (db) => (db <= -60 ? "−∞ dB" : (db > 0.04 ? "+" : db < -0.04 ? "−" : "") + Math.abs(db).toFixed(1) + " dB");
  document.getElementById("discordIcon").innerHTML = window.SleekIcons.svg("chat", 16);
  // The overlay speaks the language chosen in Settings, with any lang folder corrections.
  let language = null, langFiles = null;
  function useLanguage(code) {
    const i18n = window.SleekI18n;
    if (!i18n || code === language) return;
    language = code;
    if (!langFiles && window.__TAURI__) {
      langFiles = window.__TAURI__.core.invoke("lang_files")
        .then((files) => { for (const [c, w] of Object.entries(files || {})) i18n.extend(c, w); i18n.use(language || ""); })
        .catch(() => {});
    }
    i18n.use(code || "");
  }
  function show({ theme = "graphite", language: lang = "", notice: p, freshNotice, speakers = [] }) {
    document.body.dataset.theme = theme;
    useLanguage(lang);
    // People's Discord names as Discord spells them; only "You" is Sleekmeeter's word. The list
    // is marked untranslatable in osd.html, so "You" is translated here.
    const names = document.getElementById("discordNames");
    const tr = (s) => (window.SleekI18n ? window.SleekI18n.t(s) : s);
    const text = speakers.map((s) => (s === "You" ? tr("You") : s)).join(", ");
    if (names.textContent !== text) names.textContent = text;
    document.getElementById("discordSpeakers").hidden = !text;
    const card = document.getElementById("card");
    card.hidden = !p;
    if (!p) return;
    card.dataset.color = p.color || "slate";
    // The app on this input (Spotify on Music, Discord on Discord), else the input's own icon.
    const chip = document.getElementById("chip");
    chip.classList.toggle("app", !!p.appIcon);
    if (p.appIcon) {
      const img = chip.querySelector("img") || Object.assign(document.createElement("img"), { alt: "" });
      if (img.getAttribute("src") !== p.appIcon) img.src = p.appIcon;
      if (img.parentNode !== chip) chip.replaceChildren(img);
    } else chip.innerHTML = window.SleekIcons.svg(p.icon || "wave", 22);
    // A channel's own name (its Voicemeeter label or device) is shown as typed; set before the
    // text so the translator sees it.
    const nameEl = document.getElementById("name");
    nameEl.toggleAttribute("data-no-i18n", !!p.own);
    nameEl.textContent = p.name || "";
    // Words instead of a level (ducking or recording switched by a shortcut).
    const words = typeof p.text === "string";
    card.classList.toggle("muted", !!p.mute || (words && !p.on));
    // A scene, output profile or VBAN command name is the user's own: shown as typed.
    const valueEl = document.getElementById("value");
    valueEl.toggleAttribute("data-no-i18n", words && !!p.ownText);
    valueEl.textContent = words ? p.text : p.mute ? "Muted" : fmt(+p.gain || 0);
    const pos = words ? (p.on ? 1 : 0) : dbToPos(+p.gain || 0);
    document.getElementById("fill").style.transform = `scaleX(${pos.toFixed(3)})`;
    // Fade in only when the overlay appears; while it stays up, just update it (no flicker).
    if (freshNotice) { card.style.animation = "none"; void card.offsetWidth; card.style.animation = ""; }
  }
  window.showOsd = show;
  if (window.__TAURI__) {
    window.__TAURI__.event.listen("osd", (e) => show(e.payload))
      .then(() => window.__TAURI__.core.invoke("osd_ready")).catch(() => {});
  } else show({ notice: { name: "Mic", gain: -4.5, color: "amber", icon: "mic" } });
})();
