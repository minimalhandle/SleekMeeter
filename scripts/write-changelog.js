// Writes this version's patch notes with Claude, from everything that changed since the last release.
//   node scripts/write-changelog.js [--release-out notes.md]
// It reads the version from src-tauri/tauri.conf.json and asks Claude for the "## <version>" section of
// CHANGELOG.md, which the app shows under What's new after updating. With --release-out it also writes the
// GitHub release page around that section.
//   - A test version (0.22.0-beta.6) covers what changed since the previous tag, of any kind.
//   - A full release (0.22.0) covers everything since the previous full release, test versions included,
//     for people who never installed them.
// Anything already in this version's section is kept as hints, so nothing written by hand is lost.
// It runs Claude Code with read-only tools, signed in with your Claude subscription: on GitHub the
// workflow installs it and sets CLAUDE_CODE_CLI and CLAUDE_CODE_OAUTH_TOKEN; locally it uses `claude`.
// It changes CHANGELOG.md only on disk.
//
//   node scripts/write-changelog.js --pull v0.22.0
// copies a published release's notes (between the changelog markers on its page) into CHANGELOG.md, so
// the repository matches what shipped, including anything you edited on the draft. Commit that afterwards.
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const changelogPath = path.join(root, 'CHANGELOG.md');
const REPO = 'minimalhandle/SleekMeeter';
const BETA_REPO = 'minimalhandle/SleekMeeter-beta';
const MODEL = 'claude-opus-5-5';
// Not user-facing, or generated: left out of the diff Claude reads.
const EXCLUDE = ['package-lock.json', 'src-tauri/Cargo.lock', 'CHANGELOG.md', 'src-tauri/icons', 'streamdeck/icons', 'site', 'docs', '.github', '*.streamDeckPlugin', '*.streamDeckIconPack'];
// Opus 5.5 reads 1M tokens. A diff past this is better written up by hand than cut short silently.
const MAX_DIFF_CHARS = 2_500_000;
// The release page keeps the changelog section between these, so --pull can find it again.
const START = '<!-- changelog -->';
const END = '<!-- /changelog -->';

const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 }).trim();
const isTest = (version) => version.includes('-');

/** Every "## " section, newest first: { title, version (first word of the title), body }. */
function readSections(text) {
  const sections = [];
  let current = null;
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(/^## (.+?)\s*$/);
    if (m) sections.push(current = { title: m[1], version: m[1].split(/\s+/)[0], lines: [] });
    else if (current) current.lines.push(line);
  }
  return sections.map((s) => ({ title: s.title, version: s.version, body: s.lines.join('\n').trim() }));
}

/** Puts `body` under "## version", replacing that section or adding it above the newest one. */
function writeSection(text, version, body) {
  const eol = text.includes('\r\n') ? '\r\n' : '\n';
  const lines = text.split(/\r?\n/);
  const block = [`## ${version}`, ...body.split('\n'), ''];
  const start = lines.findIndex((l) => /^## /.test(l) && l.slice(3).trim().split(/\s+/)[0] === version);
  if (start >= 0) {
    let end = lines.findIndex((l, i) => i > start && l.startsWith('## '));
    if (end < 0) end = lines.length;
    lines.splice(start, end - start, ...block);
  } else {
    let first = lines.findIndex((l) => l.startsWith('## '));
    if (first < 0) first = lines.length;
    lines.splice(first, 0, ...block);
  }
  return lines.join(eol).replace(/(\r?\n){3,}/g, eol + eol);
}

async function githubApi(url) {
  const headers = { Accept: 'application/vnd.github+json' };
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  const res = await fetch(url, { headers });
  if (!res.ok) throw new Error(`GitHub API ${res.status} for ${url}: ${(await res.text()).slice(0, 200)}`);
  return res.json();
}

const SCHEMA = {
  type: 'object',
  additionalProperties: false,
  required: ['intro', 'groups'],
  properties: {
    intro: { type: 'string', description: 'An optional short line above the notes, like "Everything since 0.15.3." Empty for none.' },
    groups: {
      type: 'array',
      description: 'The changes, in groups. A test version usually has one group with an empty heading.',
      items: {
        type: 'object',
        additionalProperties: false,
        required: ['heading', 'items'],
        properties: {
          heading: { type: 'string', description: 'A short heading like "Stream Deck (plugin 0.22.0.0)", or empty for none.' },
          items: { type: 'array', items: { type: 'string' }, description: 'One change per item, without a leading "- ".' },
        },
      },
    },
  },
};

const INSTRUCTIONS = `You write the patch notes for Sleekmeeter, a Windows app that is a modern face for Voicemeeter (VB-Audio's virtual audio mixer), with a Stream Deck plugin. Its users are streamers, gamers and podcasters, not developers.

You get the complete diff for this version, the commit messages, any notes the developer already wrote for it, and earlier patch notes and release pages as examples of the house style.

Find every change a user could notice: new features, buttons, windows, settings, shortcuts, Stream Deck keys and dials, changed defaults or behaviour, performance they would feel, and fixed bugs. Read the UI (src/index.html, src/app, src/*.js) for the exact names of buttons, menus and settings, the Rust code (src-tauri/src) for what they do, and streamdeck/ for the plugin. Look hard for things the developer's notes leave out: those notes are often incomplete. Keep every developer note that the diff supports, reworded to match the style if needed.

Leave out anything a user can't notice: refactors, tests, CI, build scripts, code-only renames, dependency bumps with no visible effect.

Style, as in the examples:
- Plain, direct British English ("colour", "behaviour", "reorganised"). Say what the user can now do or what changed for them, not how the code works.
- Name buttons, menus, settings and keys in **bold**, exactly as the UI does, with paths like **Settings → Updates** or **⋯ → Setup templates…**.
- An item usually starts with a short bold lead-in, like "**Spectrum analyzer:** ...". Fixed bugs start "Fixed: ...". One change per item, a sentence or a few. Biggest changes first.
- If the Stream Deck plugin changed, say which plugin version (from its manifest.json) and that it is installed again from Sleekmeeter's settings.
- Only **bold** Markdown, no links, headings or nested lists inside items.

Don't invent anything the diff doesn't show. When unsure what a change does for a user, describe it modestly rather than guessing.

You may open files in the repository (Read, Grep, Glob) to check a name or what a change does; the diff is usually enough. Answer only with the requested JSON.`;

const TEST_TASK = (version, previous) => `${version} is a test version. Write up only what changed since ${previous}. The notes in <already_published> went out with earlier test versions: leave those changes out unless this version changes them again. Usually one group with an empty heading.`;
const FULL_TASK = (version, previous) => `${version} is a full release, for people coming from ${previous} who never installed the test versions. Cover everything since ${previous} in one summary: what's in <test_version_notes>, merged and brought up to date where later versions changed it, plus anything else the diff shows. Start with an intro like "Everything since ${previous.replace(/^v/, '')}." and group the changes under short headings, as the larger earlier releases do.`;

/** Runs Claude Code once, non-interactively, and returns its structured answer. */
function askClaude(system, prompt) {
  const cli = process.env.CLAUDE_CODE_CLI;
  const [command, prefix] = cli ? [process.execPath, [cli]] : ['claude', []];
  const args = [
    ...prefix, '-p', 'Write the patch notes from the material on stdin.',
    '--model', MODEL,
    '--output-format', 'json',
    '--json-schema', JSON.stringify(SCHEMA),
    '--append-system-prompt', system,
    // Read-only: it may open repository files to check names and details, nothing else.
    '--tools', 'Read,Grep,Glob',
    '--allowedTools', 'Read', 'Grep', 'Glob',
    '--permission-mode', 'dontAsk',
    '--strict-mcp-config',
    '--no-session-persistence',
    '--max-turns', '40',
  ];
  let out;
  try {
    out = execFileSync(command, args, { cwd: root, input: prompt, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, stdio: ['pipe', 'pipe', 'inherit'] });
  } catch (err) {
    // Claude Code prints failures such as a missing sign-in as its result.
    const reply = err.stdout ? (() => { try { return JSON.parse(err.stdout).result; } catch { return err.stdout; } })() : '';
    throw new Error(`Claude Code failed: ${String(reply || err.message).slice(0, 500)}`);
  }
  const reply = JSON.parse(out);
  if (reply.is_error || !reply.structured_output) throw new Error(`Claude Code gave no patch notes: ${String(reply.result ?? '').slice(0, 500)}`);
  console.log(`Claude Code finished in ${reply.num_turns ?? '?'} turns`);
  return reply.structured_output;
}

/** The changelog section's body: the intro, then each group as a **heading** line and "- " items. */
function render({ intro, groups }) {
  const one = (s) => s.replace(/^-\s+/, '').replace(/\s*\n\s*/g, ' ').trim();
  const blocks = groups.filter((g) => g.items.length).map((g) =>
    [g.heading.trim() && `**${one(g.heading).replace(/^\*\*|\*\*$/g, '')}**`, ...g.items.map((i) => `- ${one(i)}`)].filter(Boolean).join('\n'));
  if (intro.trim()) blocks.unshift(one(intro));
  return blocks.join('\n\n');
}

function releasePage(version, section) {
  const notes = `${START}\n${section}\n${END}`;
  if (isTest(version)) {
    return `**Test version.** Only for people who turned on **Settings → Updates → Also offer test versions**. It may have more bugs than a full release.\n\n${notes}\n\n**Installing it the first time:** run \`Sleekmeeter-${version}-setup.exe\` below; your settings are kept. After that, test versions arrive through the update button.\n`;
  }
  return `${notes}\n\n**Installing:** run \`Sleekmeeter-${version}-setup.exe\` (or update from inside Sleekmeeter); your settings are kept. Stream Deck users: Sleekmeeter offers the new plugin in **Settings → Controls & remote → Stream Deck**, or double-click \`Sleekmeeter-Studio.streamDeckPlugin\`.\n`;
}

async function write(releaseOut) {
  const version = JSON.parse(fs.readFileSync(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8')).version;
  const tag = `v${version}`;
  const test = isTest(version);
  // A test version follows the last tag of any kind; a full release the last full release.
  const previous = git('describe', '--tags', '--abbrev=0', '--match', 'v*', '--exclude', tag, ...(test ? [] : ['--exclude', 'v*-*']), 'HEAD');
  console.log(`Writing the patch notes for ${version} (${test ? 'test version' : 'full release'}), from ${previous} to HEAD`);

  const changelog = fs.readFileSync(changelogPath, 'utf8');
  const sections = readSections(changelog);
  const draft = sections.find((s) => s.version === version)?.body ?? '';
  const others = sections.filter((s) => s.version !== version);
  const at = others.findIndex((s) => s.version === previous.replace(/^v/, ''));
  // Sections newer than the previous tag: earlier test versions this one follows.
  const since = at >= 0 ? others.slice(0, at) : [];
  const examples = others.slice(Math.max(at, 0)).filter((s) => !s.title.includes('test version')).slice(0, 3);

  const commits = git('log', '--format=%h %s%n%b', `${previous}..HEAD`);
  const diff = git('diff', '--no-color', '--find-renames', `${previous}..HEAD`, '--', '.', ...EXCLUDE.map((p) => `:(exclude)${p}`));
  if (diff.length > MAX_DIFF_CHARS) throw new Error(`The diff from ${previous} is ${diff.length} characters, more than fits. Write this version's notes by hand.`);

  const pages = (await githubApi(`https://api.github.com/repos/${test ? BETA_REPO : REPO}/releases?per_page=5`))
    .filter((r) => !r.draft && r.body).slice(0, 2);
  const show = (list) => list.map((s) => `## ${s.title}\n${s.body}`).join('\n\n');

  const parts = [
    `Version: ${version} (previous: ${previous})`,
    `<earlier_patch_notes>\n${show(examples)}\n</earlier_patch_notes>`,
    `<earlier_release_pages>\n${pages.map((r) => `### ${r.name}\n\n${r.body}`).join('\n\n---\n\n')}\n</earlier_release_pages>`,
    test ? `<already_published>\n${show(since) || '(none)'}\n</already_published>` : `<test_version_notes>\n${show(since) || '(none)'}\n</test_version_notes>`,
    `<developer_notes_for_this_version>\n${draft || '(none)'}\n</developer_notes_for_this_version>`,
    `<commit_messages>\n${commits}\n</commit_messages>`,
    `<diff>\n${diff}\n</diff>`,
    (test ? TEST_TASK : FULL_TASK)(version, previous),
  ];

  console.log(`Sending ${diff.length} characters of diff and ${commits.split('\n').length} lines of commit messages`);
  const notes = askClaude(INSTRUCTIONS, parts.join('\n\n'));
  const count = notes.groups.reduce((n, g) => n + g.items.length, 0);
  if (!count) throw new Error('Claude found no changes to write up. Nothing was written.');

  const section = render(notes);
  fs.writeFileSync(changelogPath, writeSection(changelog, version, section));
  console.log(`CHANGELOG.md: ${count} items for ${version}`);
  if (releaseOut) fs.writeFileSync(releaseOut, releasePage(version, section));
}

async function pull(tag) {
  const version = tag.replace(/^v/, '');
  const release = await githubApi(`https://api.github.com/repos/${isTest(version) ? BETA_REPO : REPO}/releases/tags/${tag}`);
  const body = (release.body ?? '').replace(/\r\n/g, '\n');
  const i = body.indexOf(START);
  const j = body.indexOf(END);
  if (i < 0 || j < i) throw new Error(`Release ${tag} has no ${START} … ${END} markers around its notes.`);
  const section = body.slice(i + START.length, j).trim();
  fs.writeFileSync(changelogPath, writeSection(fs.readFileSync(changelogPath, 'utf8'), version, section));
  console.log(`CHANGELOG.md now has the ${version} notes as released.`);
}

if (require.main === module) {
  const args = process.argv.slice(2);
  const flag = (name) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : undefined; };
  (flag('--pull') ? pull(flag('--pull')) : write(flag('--release-out'))).catch((err) => {
    console.error(err.message ?? err);
    process.exit(1);
  });
}

module.exports = { readSections, writeSection, render, releasePage };
