/*
 * Window language. The interface is written in English; this swaps text for its translation
 * as it appears (and placeholder, title and aria-label attributes), so no code has to change
 * to be translatable. A string without a translation stays in English.
 *
 *   SleekI18n.use(code)      "" follows Windows, "en" turns translation off, or "de", "fr"…
 *   SleekI18n.detect()       the language Windows asks for, if Sleekmeeter has it
 *   SleekI18n.languages()    [[code, name]] for the Settings menu
 *   SleekI18n.add(code, name, {english: translated})   a language file (src/lang/<code>.js)
 *   SleekI18n.extend(code, {english: translated})      add or correct words (the lang folder)
 *   SleekI18n.t(text)        one string, for code that builds text itself
 *   SleekI18n.keep(names, group)   names the user typed or Windows gave (channel labels,
 *                            devices, scenes, apps…), one list per group: never translated,
 *                            whole or as the {1} of a sentence, so a channel called
 *                            "Desktop" in Voicemeeter isn't shown as "Bureau"
 *   SleekI18n.missing()      English text seen on screen that has no translation yet
 *   SleekI18n.scan(root)     the same for a parsed copy of a page (scripts/i18n-check.mjs)
 *
 * Translations are keyed by the exact English text, in three forms:
 *   "Mixer layout"                      a whole text, as it appears.
 *   "Removed {1} from {2}"              text with values in it: {1}, {2}… stand for any text
 *                                       (a name, a number) and go where the translation puts them.
 *   "Press <b>Apply</b> to finish."     a sentence with bold, links or code inside: the tags
 *                                       come in the same order, attributes left out.
 * scripts/i18n-check.mjs lists the English text in the interface that a language is missing.
 */
(function () {
  "use strict";

  const LANGS = {}; // code → { name, words: {english: translated} }
  const NAMES = { en: "English" };
  const extra = {};
  const ATTRS = ["placeholder", "title", "aria-label"];
  const INLINE = new Set(["B", "STRONG", "EM", "I", "A", "KBD", "CODE", "SPAN", "U", "SMALL"]);
  let dict = null; // Map english → translated
  let patterns = []; // [{ re, out, need }] for keys with {1}…
  let current = "en";
  const cache = new Map();
  const missing = new Set();
  let kept = new Set(); // SleekI18n.keep: the user's own names, shown as typed
  // node → { orig, shown } so the English comes back when the language changes, and so a
  // change the app makes is told apart from one this file made.
  const textState = new WeakMap();
  const attrState = new WeakMap();
  const richState = new WeakMap(); // element → { nodes, texts, key, shown }

  function build(code) {
    if (!LANGS[code] && !extra[code]) return null;
    const map = new Map();
    for (const src of [LANGS[code]?.words, extra[code]])
      for (const [k, v] of Object.entries(src || {})) if (typeof v === "string" && v && k[0] !== "@") map.set(k, v);
    return map;
  }
  const escRe = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  function compile(map) {
    const out = [];
    for (const [k, v] of map) {
      // A pattern kept in English ("{1} kHz") changes nothing, but could catch longer text first.
      if (!/\{\d+\}/.test(k) || k === v) continue;
      const order = [];
      const re = new RegExp("^" + k.split(/(\{\d+\})/).map((p) => {
        const m = /^\{(\d+)\}$/.exec(p);
        if (!m) return escRe(p);
        order.push(m[1]);
        return "([\\s\\S]+?)";
      }).join("") + "$");
      // The longest fixed part: a quick check before the regular expression.
      const need = k.split(/\{\d+\}/).sort((a, b) => b.length - a.length)[0];
      out.push({ re, out: v, order, need, fixed: k.replace(/\{\d+\}/g, "").length });
    }
    // The most specific pattern wins: "Running on {1}." before "{1}.".
    return out.sort((a, b) => b.fixed - a.fixed);
  }
  function lookup(s) {
    const hit = dict.get(s);
    if (hit) return hit;
    if (cache.has(s)) return cache.get(s);
    let found = null;
    for (const p of patterns) {
      if (p.need && !s.includes(p.need)) continue;
      const m = p.re.exec(s);
      if (!m) continue;
      const vals = {};
      p.order.forEach((n, i) => { vals[n] = value(m[i + 1]); });
      found = p.out.replace(/\{(\d+)\}/g, (all, n) => (n in vals ? vals[n] : all));
      break;
    }
    if (cache.size > 4000) cache.clear();
    cache.set(s, found);
    return found;
  }
  // A value caught by a pattern, like the {2} in "Running on {1}: {2}.": a key itself, or a list
  // ("A, B and C") whose items are keys or patterns. "and" is translated like any other word.
  function value(v) {
    const s = v.trim();
    if (kept.has(s)) return v;
    const hit = s && (dict.get(s) || list(s));
    return hit ? v.replace(s, hit) : v;
  }
  function list(s) {
    const parts = s.split(/(, | and )/);
    if (parts.length < 3) return null;
    const and = dict.get("and");
    const out = parts.map((p, i) => (i % 2 ? (p === " and " ? and && ` ${and} ` : p) : kept.has(p) ? p : lookup(p)));
    return out.every(Boolean) ? out.join("") : null;
  }
  // Text made of several sentences, some added by the code ("… is muted. It's off the stream
  // now."): each sentence is looked up on its own. Sentences without a translation stay English.
  function sentences(s) {
    const parts = s.split(/(?<=[.!?…])\s+(?=[A-Z“"(])/);
    if (parts.length < 2) return null;
    let any = false;
    const out = parts.map((p) => {
      const hit = lookup(p);
      if (hit) { any = true; return hit; }
      if (/[A-Za-z]{2}/.test(p) && missing.size < 3000) missing.add(p);
      return p;
    });
    return any ? out.join(" ") : null;
  }
  function t(text) {
    if (!dict || !text) return text;
    const trimmed = text.trim().replace(/\s+/g, " ");
    if (kept.has(trimmed)) return text;
    const hit = lookup(trimmed) || sentences(trimmed);
    if (!hit) {
      if (/[A-Za-z]{2}/.test(trimmed) && missing.size < 3000) missing.add(trimmed);
      return text;
    }
    const lead = /^\s*/.exec(text)[0], tail = /\s*$/.exec(text)[0];
    return lead + hit + tail;
  }
  const skip = (el) => !el || el.closest?.("script, style, textarea, [data-no-i18n], .meter, .readout, .db, output, code, kbd");

  function doText(node) {
    const st = textState.get(node);
    if (st && node.data === st.shown) return;
    const orig = node.data;
    if (!orig.trim() || orig.length > 1500) { textState.delete(node); return; }
    const shown = t(orig);
    if (shown !== orig) {
      textState.set(node, { orig, shown });
      node.data = shown;
    } else textState.delete(node);
  }
  function doAttrs(el) {
    let st = attrState.get(el);
    for (const a of ATTRS) {
      const v = el.getAttribute(a);
      if (v == null) continue;
      if (st && st[a] && st[a].shown === v) continue;
      const shown = t(v);
      if (shown !== v) {
        st = st || {};
        st[a] = { orig: v, shown };
        attrState.set(el, st);
        el.setAttribute(a, shown);
      }
    }
  }

  // A sentence with inline tags: "Press <b>Apply</b> to finish." The whole sentence is the
  // key, and the translation's tags reuse the original elements (ids, links and handlers stay).
  function richKey(el) {
    let key = "", hasTag = false, hasText = false;
    for (const n of el.childNodes) {
      if (n.nodeType === 3) { key += n.data; if (n.data.trim()) hasText = true; }
      else if (n.nodeType === 1 && INLINE.has(n.tagName) && !n.hasAttribute("data-no-i18n")) {
        if (n.children.length || !n.textContent.trim()) return null;
        const tag = n.tagName.toLowerCase();
        key += `<${tag}>${n.textContent}</${tag}>`;
        hasTag = true;
      } else if (n.nodeType !== 8) return null;
    }
    return hasTag && hasText ? key.replace(/\s+/g, " ").trim() : null;
  }
  function doRich(el) {
    if (!el.firstChild || !el.firstElementChild) return false;
    const st = richState.get(el);
    if (st && el.childNodes.length === st.shown.length && st.shown.every((n, i) => el.childNodes[i] === n)) return true;
    if (st) richState.delete(el);
    const key = richKey(el);
    if (!key) return false;
    const hit = dict.get(key);
    if (!hit) {
      if (missing.size < 3000) missing.add(key);
      return false;
    }
    const nodes = [...el.childNodes], texts = nodes.map((n) => n.textContent);
    const pool = {}; // tag → its elements, in order
    for (const n of nodes) if (n.nodeType === 1) (pool[n.tagName] ||= []).push(n);
    const used = {};
    const shown = [];
    const all = el.textContent;
    const lead = /^\s*/.exec(all)[0], tail = /\s*$/.exec(all)[0];
    const text = (s) => { if (s) shown.push(document.createTextNode(s)); };
    let last = 0;
    for (const m of hit.matchAll(/<([a-z]+)>([\s\S]*?)<\/\1>/g)) {
      text((last ? "" : lead) + hit.slice(last, m.index));
      const tag = m[1].toUpperCase();
      used[tag] = (used[tag] ?? -1) + 1;
      const n = pool[tag]?.[used[tag]];
      if (n) { n.textContent = m[2]; shown.push(n); } else text(m[2]);
      last = m.index + m[0].length;
    }
    text(hit.slice(last) + tail);
    el.replaceChildren(...shown);
    richState.set(el, { nodes, texts, key, shown });
    return true;
  }
  function unRich(el) {
    const st = richState.get(el);
    if (!st) return;
    richState.delete(el);
    if (el.childNodes.length !== st.shown.length || !st.shown.every((n, i) => el.childNodes[i] === n)) return;
    st.nodes.forEach((n, i) => { n.textContent = st.texts[i]; });
    el.replaceChildren(...st.nodes);
  }

  function walk(root) {
    if (!root) return;
    if (root.nodeType === 3) {
      const p = root.parentElement;
      if (skip(p)) return;
      if (p && doRich(p)) return;
      doText(root);
      return;
    }
    if (root.nodeType !== 1 || skip(root)) return;
    doAttrs(root);
    if (doRich(root)) return;
    if (root.parentElement && INLINE.has(root.tagName) && doRich(root.parentElement)) return;
    const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => {
        if (n.nodeType !== 1) return NodeFilter.FILTER_ACCEPT;
        if (skip(n)) return NodeFilter.FILTER_REJECT;
        doAttrs(n);
        return doRich(n) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP;
      },
    });
    for (let n = w.nextNode(); n; n = w.nextNode()) doText(n);
  }
  // Put the English back everywhere (before switching to another language).
  function restore(root) {
    const rich = [];
    const w = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    for (let n = w.currentNode; n; n = w.nextNode()) {
      if (n.nodeType === 3) {
        const st = textState.get(n);
        if (st && n.data === st.shown) n.data = st.orig;
        textState.delete(n);
      } else {
        if (richState.has(n)) rich.push(n);
        const st = attrState.get(n);
        if (st) for (const [a, v] of Object.entries(st)) if (n.getAttribute(a) === v.shown) n.setAttribute(a, v.orig);
        attrState.delete(n);
      }
    }
    rich.forEach(unRich);
  }
  const observer = new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === "characterData") {
        const p = m.target.parentElement;
        if (skip(p)) continue;
        if (p && richState.has(p)) continue; // the app changed a word inside a translated sentence
        if (p && doRich(p)) continue;
        doText(m.target);
      } else if (m.type === "attributes") { if (!skip(m.target)) doAttrs(m.target); }
      else {
        if (m.target.nodeType === 1 && !skip(m.target) && doRich(m.target)) continue;
        for (const n of m.addedNodes) walk(n);
      }
    }
  });

  function detect() {
    for (const want of navigator.languages || [navigator.language || "en"]) {
      const lc = String(want).toLowerCase();
      const code = Object.keys(NAMES).find((c) => c.toLowerCase() === lc) || Object.keys(NAMES).find((c) => lc.split("-")[0] === c.toLowerCase().split("-")[0]);
      if (code) return code;
    }
    return "en";
  }
  function use(code) {
    const want = code || detect();
    const next = want === "en" ? null : build(want);
    observer.disconnect();
    if (document.body) restore(document.body);
    dict = next;
    patterns = next ? compile(next) : [];
    cache.clear();
    missing.clear();
    current = next ? want : "en";
    document.documentElement.lang = current;
    if (dict && document.body) {
      walk(document.body);
      observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    }
    // Text that is sized to fit (channel names) measures itself again in the new language.
    document.dispatchEvent(new CustomEvent("sleek:language", { detail: current }));
    return current;
  }
  // The user's names arrive after the page has been translated (Voicemeeter connects later),
  // and change when a channel is renamed: put the English back and translate again around them.
  // Each kind of name ("channels", "scenes"…) is its own group, replaced on its own.
  const keptGroups = {};
  function keep(names, group = "channels") {
    keptGroups[group] = [...(names || [])].map((s) => String(s || "").trim().replace(/\s+/g, " ")).filter(Boolean);
    const next = new Set(Object.values(keptGroups).flat());
    if (next.size === kept.size && [...next].every((s) => kept.has(s))) return;
    kept = next;
    cache.clear();
    if (!dict || !document.body) return;
    observer.disconnect();
    restore(document.body);
    walk(document.body);
    observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
  }
  function add(code, name, words) {
    LANGS[code] = { name, words: Object.assign(LANGS[code]?.words || {}, words) };
    NAMES[code] = name;
  }
  function extend(code, words) {
    if (!code || !words || typeof words !== "object") return;
    extra[code] = Object.assign(extra[code] || {}, words);
    if (!NAMES[code]) NAMES[code] = String(words["@name"] || code);
  }

  window.SleekI18n = {
    use, detect, add, extend, t, keep,
    current: () => current,
    label: (code) => NAMES[code] || code,
    languages: () => Object.entries(NAMES),
    words: (code) => Object.assign({}, LANGS[code]?.words),
    missing: () => [...missing].sort(),
    has: (text) => !!(dict && lookup(String(text).trim().replace(/\s+/g, " "))),
    // The text in a piece of markup (a parsed copy of a page) that has no translation yet.
    scan: (root) => { missing.clear(); if (dict) walk(root); return [...missing].sort(); },
  };
})();
