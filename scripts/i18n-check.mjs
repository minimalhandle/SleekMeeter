// Which English text in the interface has no translation yet, per language.
//
//   node scripts/i18n-check.mjs            counts per language, and a file per language in
//                                          dist/i18n/ with the missing text, ready to fill in
//   node scripts/i18n-check.mjs fr         the same for French only, with the list printed
//   node scripts/i18n-check.mjs --strict   exits with an error if any language misses anything
//
// Two sources: the page itself, read in headless Edge the way src/i18n.js reads it (every
// dialog and tool is in index.html, shown or not), and the text the code in src/app builds
// (toasts, hints, labels), read straight from the files. A file in dist/i18n/ can be filled
// in and dropped in Sleekmeeter's lang folder (%APPDATA%\Sleekmeeter\lang\<code>.json) to try
// it, then copied into src/lang/<code>.js.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, readdirSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { resolve, extname, join } from 'node:path';

const args = process.argv.slice(2);
const strict = args.includes('--strict');
const only = args.filter(a => !a.startsWith('--'));

/* ---------- text the code builds ---------- */
// A small JavaScript reader: strings, template literals (with ${…} as {1}, {2}…), comments
// and regular expressions, enough to find the text in src/app without a parser package.
function literals(src) {
  const out = [];
  let i = 0, prev = null, prevWord = '';
  const tokens = []; // recent significant tokens, for context
  const regexOk = () => prev === null || (prev.type === 'punct' && !/[)\]}]/.test(prev.value)) ||
    (prev.type === 'word' && /^(return|typeof|case|in|of|delete|void|throw|new|else|do|yield|await)$/.test(prev.value));
  function push(tok) { tokens.push(tok); if (tokens.length > 6) tokens.shift(); prev = tok; }
  function readString(q) {
    let s = ''; i++;
    while (i < src.length && src[i] !== q) {
      if (src[i] === '\\') { s += unescape(src[i + 1]); i += 2; continue; }
      s += src[i++];
    }
    i++;
    return s;
  }
  function unescape(c) { return { n: '\n', t: '\t', '"': '"', "'": "'", '`': '`', '\\': '\\', $: '$' }[c] ?? c; }
  function skipRegex() {
    i++; let cls = false;
    while (i < src.length) {
      const c = src[i];
      if (c === '\\') { i += 2; continue; }
      if (c === '[') cls = true; else if (c === ']') cls = false;
      else if (c === '/' && !cls) { i++; break; }
      else if (c === '\n') break;
      i++;
    }
    while (/[a-z]/.test(src[i] || '')) i++;
  }
  // Reads tokens until the "}" that closes a ${…} (depth 0), or the end.
  function run(inTemplate) {
    let depth = 0;
    while (i < src.length) {
      const c = src[i], d = src[i + 1];
      if (c === '/' && d === '/') { while (i < src.length && src[i] !== '\n') i++; continue; }
      if (c === '/' && d === '*') { i = src.indexOf('*/', i + 2) + 2; if (i < 2) i = src.length; continue; }
      if (/\s/.test(c)) { i++; continue; }
      if (c === '"' || c === "'") {
        const at = tokens.slice(-2), value = readString(c);
        const tok = { type: 'str', value, before: at.map(t => t.value) };
        out.push(tok); push(tok); continue;
      }
      if (c === '`') {
        i++;
        let s = '', n = 0;
        const tok = { type: 'str', value: '', before: tokens.slice(-2).map(t => t.value) };
        while (i < src.length && src[i] !== '`') {
          if (src[i] === '\\') { s += unescape(src[i + 1]); i += 2; continue; }
          if (src[i] === '$' && src[i + 1] === '{') {
            i += 2;
            const from = i;
            run(true);
            const expr = src.slice(from, i - 1);
            // Markup or a list built inside ${…} is its own block, not a value in this text.
            s += /<|\.map\(|\.join\(|html|Html|row|Row/.test(expr) ? '\u0000' : `{${++n}}`;
            continue;
          }
          s += src[i++];
        }
        i++;
        tok.value = s;
        out.push(tok); push(tok); continue;
      }
      if (c === '/' && regexOk()) { skipRegex(); push({ type: 'regex', value: '/' }); continue; }
      if (/[A-Za-z_$]/.test(c)) {
        let w = ''; while (/[\w$]/.test(src[i] || '')) w += src[i++];
        push({ type: 'word', value: w }); continue;
      }
      if (/\d/.test(c)) { while (/[\w.]/.test(src[i] || '')) i++; push({ type: 'num', value: '0' }); continue; }
      if (inTemplate) {
        if (c === '{') depth++;
        if (c === '}') { if (depth === 0) { i++; return; } depth--; }
      }
      // operators: take the longest common ones whole so "===" is one token
      const op = /^(===|!==|==|!=|=>|&&|\|\||\?\?|\?\.|\.\.\.)/.exec(src.slice(i, i + 3));
      const v = op ? op[1] : c;
      i += v.length;
      push({ type: 'punct', value: v });
    }
  }
  run(false);
  return out;
}
const INLINE = 'b|strong|em|i|a|kbd|code|span|u|small';
const CODE_CALLS = /^(\$|\$\$|querySelector|querySelectorAll|getElementById|closest|matches|toggle|add|remove|contains|replace|addEventListener|removeEventListener|getAttribute|setAttribute|removeAttribute|hasAttribute|toggleAttribute|invoke|call|createElement|getItem|setItem|removeItem|startsWith|endsWith|includes|split|indexOf|send|emit|listen|on|off|dispatchEvent|Event|CustomEvent|getPropertyValue|setProperty|postMessage|log|warn|error|info|debug|sendKey|setParam|param|get|set|has|delete|bindRange|bindToggle|bindSelect|bindCheck|byId|fold)$/;
function textsOf(tok) {
  const before = tok.before || [];
  const [b2, b1] = [before[0], before[1]];
  if (['===', '!==', '==', '!=', 'case', 'in', 'typeof'].includes(b1)) return [];
  if (b1 === '(' && CODE_CALLS.test(b2 || '')) return [];
  if (b1 === '=' && /^(className|rel|target|role|type|id|name|key|kind|mode|tagName|value|href|src)$/.test(b2 || '')) return [];
  if (b1 === '[' && b2 !== ',' && b2 !== '(' && b2 !== '=' ) return [];
  const pieces = [];
  // Split markup at block tags; keep inline tags (attributes left out) as part of a sentence.
  const parts = tok.value.split(new RegExp(`<(?!/?(?:${INLINE})\\b)[^>]*>|\\u0000`, 'i'));
  for (let p of parts) {
    p = p.replace(new RegExp(`<(${INLINE})\\b[^>]*>`, 'gi'), '<$1>').replace(/\s+/g, ' ').trim();
    if (!p) continue;
    // Only tags, no text between them: each tag's text is its own piece.
    if (/<[a-z]/i.test(p) && !/[A-Za-z]/.test(p.replace(/<([a-z]+)>[^<]*<\/\1>/g, ''))) {
      for (const [, , inner] of p.matchAll(/<([a-z]+)>([^<]*)<\/\1>/g)) parts.push(inner);
      continue;
    }
    if (/<[a-z]/i.test(p) && !new RegExp(`^(?:[^<]|<(?:${INLINE})>[^<]+</(?:${INLINE})>)*$`).test(p)) continue;
    // Renumber {n} from 1 within each piece.
    let n = 0; const map = {};
    p = p.replace(/\{(\d+)\}/g, (_, k) => `{${map[k] ||= ++n}}`);
    if (looksLikeText(p)) pieces.push(p);
  }
  return pieces;
}
function looksLikeText(s) {
  const bare = s.replace(/\{\d+\}/g, '').replace(/<[^>]+>/g, '');
  if (!/[A-Za-z]{2}/.test(bare)) return false;
  if (/^(https?:|mailto:|file:|data:|\.{0,2}\/|#|\.|\[|@|:|--)/.test(s)) return false;
  if (/^[a-z_][\w-]*$/.test(s)) return false;                    // identifiers, classes, events
  if (/^[!^$"]|="|\$\d/.test(s)) return false;                     // chat commands, regexes, markup bits
  if (!/ /.test(s) && /[./]/.test(s) && !/[.!?…]$/.test(s)) return false; // Recorder.FileType, prefix/live
  if (/\b\d+px\b/.test(s)) return false;                           // fonts and sizes
  if (/\{\d+\}/.test(s) && /^[^A-Za-z]*[A-Za-z]{1,4}[^A-Za-z]*$/.test(bare)) return false; // "{1} MB", "{1} kHz"
  if (/^[a-z]+ \{\d+\}$/.test(s)) return false; // "tog {1}"
  // search words: "solo unsolo silence"
  if (/^[a-z0-9-]+( [a-z0-9-]+){2,}$/.test(s) && !/\b(a|an|the|and|or|to|of|in|on|for|with|your|you|it|is|from|at|by|as|this|that|than)\b/.test(s)) return false;
  if (/^[\w.-]+\[[\d\w"]*\]/.test(s) && !/ [a-z]+ [a-z]+/.test(s)) return false; // Strip[0].Gain
  if (/^[\w$.]+\(/.test(s) || /=>|;\s*$|\{\s*$|\bfunction\b/.test(s)) return false; // code
  if (/^[\w-]+:\s*[^ ]+;?$/.test(s) || /\b\d+(px|ms|em|rem|vh|vw|deg)\b.*\b\d+(px|ms|em|rem)\b/.test(s)) return false; // css
  if (/^[\w-]+(\s*[,>+~]\s*[\w.#\[\]="-]+|\[[^\]]+\])+$/.test(s)) return false; // selectors
  if (/^[A-Z][A-Z0-9_]+$/.test(s) && s.length > 4) return false;  // CONSTANTS
  if (/^[\w.-]+\.(js|json|css|html|png|svg|ico|exe|dll|wav|mp3|log|txt|zip|xml|ini)$/i.test(s)) return false;
  if (/^[a-z]+(-[a-z]+)+( [a-z]+(-[a-z]+)*)*$/.test(s)) return false; // css class lists
  if (/^[a-z][a-zA-Z]+(\.[a-zA-Z]+)+$/.test(s)) return false;        // dotted names
  return true;
}
const appDir = resolve('src/app');
const codeTexts = new Set();
for (const f of readdirSync(appDir).filter(f => f.endsWith('.js')).sort())
  for (const tok of literals(readFileSync(join(appDir, f), 'utf8')))
    for (const t of textsOf(tok)) codeTexts.add(t);

// The Rust side sends text too: Check my setup, the Go-live check, mic and GPU status, errors.
// Log lines stay English (they go in bug reports), so log macros are skipped, and so are names
// the code passes around: events, settings keys, Voicemeeter parameters, match arms.
const RUST_CODE_CALLS = /^(log_info|log_warn|log_error|log_debug|println|eprintln|print|panic|unreachable|assert|assert_eq|assert_ne|debug_assert|expect|env|option_env|include_str|include_bytes|concat|emit|emit_to|listen|contains|starts_with|ends_with|strip_prefix|strip_suffix|trim_start_matches|trim_end_matches|split|splitn|rsplit|split_once|rsplit_once|replace|find|rfind|matches|get|get_mut|insert|remove|entry|contains_key|with_extension|join|get_webview_window|var|var_os|set_var|get_float|set_float|get_string|set_string|get_param|set_param|param|sym|Command|arg|args|open|create|create_dir_all|read|write|read_to_string|metadata|exists|is_managed|cstr|wide|to_wide|w|key|subkey|open_subkey|create_subkey|get_value|set_value|delete_value|parse|from_str|url|header|query|post|put|request|mark|status_code|load|path|Path|PathBuf|ext|mime|eq_ignore_ascii_case|flag_or|str_or|num_or|setting|settings)$/;
function rustTexts(src) {
  src = src.replace(/#\[cfg\(test\)\]\s*mod [\s\S]*$/, '');            // test modules
  const out = [];
  const re = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|'(?:\\.|[^'\\])'|r(#*)"([\s\S]*?)"\1|b?"((?:\\[\s\S]|[^"\\])*)"/g;
  for (let m; (m = re.exec(src));) {
    if (m[0].startsWith('//') || m[0].startsWith('/*') || m[0].startsWith("'") || m[0].startsWith('b"')) continue;
    let s = m[2] ?? m[3];
    const before = src.slice(Math.max(0, m.index - 80), m.index), after = src.slice(re.lastIndex, re.lastIndex + 4);
    const call = before.match(/([A-Za-z_][\w]*)!?\s*\(\s*$/)?.[1];
    if (call && RUST_CODE_CALLS.test(call)) continue;
    if (/(==|!=|\[|\|)\s*$/.test(before) || /^\s*(=>|\]|:\s*[^:]|\|)/.test(after) && !/^\s*::/.test(after)) continue;
    if (/(json!\(\{|,)\s*$/.test(before) && /^\s*:/.test(after)) continue;   // json keys
    if (m[3] !== undefined) s = s.replace(/\\\r?\n\s*/g, '').replace(/\\n/g, ' ').replace(/\\t/g, ' ').replace(/\\(["'\\])/g, '$1').replace(/\\u\{([0-9a-f]+)\}/gi, (_, h) => String.fromCodePoint(parseInt(h, 16)));
    // format! placeholders ({}, {name}, {:.1}) become {1}, {2}…; {{ and }} are literal braces
    let n = 0;
    s = s.replace(/\{\{|\}\}|\{[^{}]*\}/g, (t) => t === '{{' ? '\u0001' : t === '}}' ? '\u0002' : `{${++n}}`).replace(/\u0001/g, '{').replace(/\u0002/g, '}');
    s = s.replace(/\s+/g, ' ').trim().replace(/([.!?])\{\d+\}$/, '$1'); // "…too busy.{fix}": the fix is its own sentence
    if (!s || !/ /.test(s) && !/^[A-Z][a-z]+$/.test(s)) continue;     // one-word names are rarely shown
    if (/^[a-z]/.test(s) && !/ [a-z]+ [a-z]+/.test(s)) continue;     // "voicemeeter out", "the stream output"
    if (/[\\/]\w+[\\/]|^[A-Z]:\\|\.exe\b|\.dll\b|::|\bfn\b|^\w+=/.test(s)) continue; // paths, code
    if (looksLikeText(s)) out.push(s);
  }
  return out;
}
// Text that is never shown in the window, so needs no translation: one per line, # for notes.
const ignored = new Set(readFileSync(resolve('scripts/i18n-ignore.txt'), 'utf8').split(/\r?\n/).map(l => l.trim()).filter(l => l && !l.startsWith('#')));
const rustDir = resolve('src-tauri/src');
for (const f of readdirSync(rustDir).filter(f => f.endsWith('.rs')).sort())
  for (const t of rustTexts(readFileSync(join(rustDir, f), 'utf8'))) codeTexts.add(t);

/* ---------- the page, in headless Edge ---------- */
const root = resolve('src'), output = resolve('dist/i18n');
mkdirSync(output, { recursive: true });
const server = createServer((req, res) => {
  const path = resolve(root, '.' + new URL(req.url, 'http://localhost').pathname);
  if (!path.startsWith(root + '\\') && !path.startsWith(root + '/')) { res.writeHead(403).end(); return; }
  try {
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2' };
    res.setHeader('Content-Type', types[extname(path)] || 'application/octet-stream');
    res.end(readFileSync(path));
  } catch { res.writeHead(404).end(); }
});
await new Promise(ok => server.listen(0, '127.0.0.1', ok));
const port = server.address().port, debugPort = 9337, profile = join(output, 'profile-' + Date.now());
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', `--remote-debugging-port=${debugPort}`, `--user-data-dir=${profile}`, '--mute-audio', 'about:blank'],
  { stdio: 'ignore', windowsHide: true });
const sleep = ms => new Promise(ok => setTimeout(ok, ms));
let failed = false;
try {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch(`http://127.0.0.1:${debugPort}/json/list`)).json()).find(t => t.type === 'page'); } catch {}
    if (!target) await sleep(100);
  }
  if (!target) throw new Error('Headless Edge did not start');
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise(ok => socket.addEventListener('open', ok, { once: true }));
  let id = 0; const pending = new Map();
  socket.addEventListener('message', ({ data }) => {
    const v = JSON.parse(data);
    if (pending.has(v.id)) { const { ok, fail } = pending.get(v.id); pending.delete(v.id); v.error ? fail(v.error) : ok(v.result); }
  });
  const send = (method, params = {}) => new Promise((ok, fail) => { const n = ++id; pending.set(n, { ok, fail }); socket.send(JSON.stringify({ id: n, method, params })); });
  const run = async expression => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  await send('Runtime.enable'); await send('Page.enable');
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/index.html?edition=3` });
  await sleep(1200);
  await run(`localStorage.setItem('sleekmeeter-preview-settings', JSON.stringify({usagePing:false,setupGuide:'done',language:'en'})); location.reload()`);
  await sleep(1800);

  const codes = await run(`SleekI18n.languages().map(([c]) => c).filter(c => c !== 'en')`);
  const report = await run(`(() => {
    const code = ${JSON.stringify([...codeTexts])};
    const html = ${JSON.stringify(readFileSync('src/index.html', 'utf8'))};
    const out = {};
    for (const lang of ${JSON.stringify(only.length ? only : codes)}) {
      SleekI18n.use(lang);
      const doc = new DOMParser().parseFromString(html, 'text/html');
      // Template contents are cloned in at runtime, so check them as part of the page.
      for (const t of doc.querySelectorAll('template')) { const d = doc.createElement('div'); d.append(t.content.cloneNode(true)); doc.body.append(d); }
      const page = SleekI18n.scan(doc.body);
      const words = SleekI18n.words(lang);
      // Code often adds sentences together, and src/i18n.js then looks each one up on its own,
      // so text with no translation as a whole is checked sentence by sentence.
      const fromCode = [...new Set(code.flatMap(s => SleekI18n.has(s) || s in words ? []
        : s.split(/(?<=[.!?…])\s+(?=[A-Z“"(])/).filter(p => !SleekI18n.has(p) && !(p in words))))];
      const unused = Object.keys(words);
      out[lang] = { page, fromCode, total: Object.keys(words).length };
    }
    SleekI18n.use('en');
    return out;
  })()`);
  let anyMissing = 0;
  for (const [lang, r] of Object.entries(report)) {
    // Page text first, in page order would be nicer, but sorted keeps the files stable.
    const missing = [...new Set([...r.page.filter(looksLikeText), ...r.fromCode])].filter(s => !ignored.has(s)).sort((a, b) => a.localeCompare(b));
    anyMissing += missing.length;
    const file = join(output, `missing-${lang}.json`);
    writeFileSync(file, JSON.stringify(Object.fromEntries(missing.map(s => [s, ''])), null, 2) + '\n');
    console.log(`${lang}: ${r.total} translated, ${missing.length} missing (${r.page.length} on the page, ${r.fromCode.length} from code) → ${file}`);
    if (only.length) for (const s of missing) console.log('  ' + s);
  }
  if (strict && anyMissing) { console.error('Some text has no translation.'); failed = true; }
  socket.close();
} catch (e) {
  console.error(e); failed = true;
} finally {
  edge.kill(); server.close();
  await sleep(300);
  try { rmSync(profile, { recursive: true, force: true }); } catch {}
}
process.exit(failed ? 1 : 0);
