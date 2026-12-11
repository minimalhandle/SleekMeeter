import { createReadStream } from 'node:fs';
import { copyFile, cp, mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { themes } from './content.js';
import { renderChangelog, versionId } from './changelog.mjs';

const source = path.dirname(fileURLToPath(import.meta.url));
const currentSite = source;
const repository = path.dirname(source);
const output = path.join(source, 'dist');

async function copy(from, to) {
  const destination = path.join(output, to);
  await mkdir(path.dirname(destination), { recursive: true });
  await copyFile(from, destination);
}

await Promise.all([
  ...['styles.css', 'changelog.css', 'theme.js', 'site.js', 'content.js', 'preview.js', 'preview.css', 'assets/mark.svg']
    .map(file => copy(path.join(source, file), file)),
  ...['InstrumentSans-Regular.woff', 'InstrumentSans-Medium.woff', 'InstrumentSans-SemiBold.woff', 'JetBrainsMono-Regular.woff2']
    .map(file => copy(path.join(currentSite, 'fonts', file), `assets/fonts/${file}`)),
  ...themes.map(([id]) => copy(path.join(currentSite, 'img', 'themes', `${id}.webp`), `assets/themes/${id}.webp`)),
  copy(path.join(currentSite, 'img', 'mix.webp'), 'assets/mix.webp'),
  copy(path.join(currentSite, 'media', 'apps.webp'), 'assets/apps.webp'),
  copy(path.join(currentSite, 'media', 'showcase-web.mp4'), 'assets/showcase.mp4'),
  copy(path.join(currentSite, 'media', 'showcase.webp'), 'assets/showcase.webp'),
  copy(path.join(repository, 'LICENSE'), 'LICENSE'),
  copy(path.join(source, '_headers'), '_headers'), // Cloudflare Pages headers
  cp(path.join(repository, 'src'), path.join(output, 'demo'), { recursive: true }),
  buildHomepage(),
  buildChangelog(),
]);

async function buildHomepage() {
  // The "New in X.Y" section is a test version only until X.Y has a full release in CHANGELOG.md.
  // Not package.json's version: that moves on to the next beta (0.24.0-beta.1) while the section
  // still describes the released 0.23.
  const template = await readFile(path.join(source, 'index.html'), 'utf8');
  const shown = template.match(/NEW IN (\d+\.\d+)\{\{RELEASE_BADGE\}\}/)?.[1];
  if (!shown) throw new Error('index.html: no "NEW IN X.Y{{RELEASE_BADGE}}" section label');
  const changelog = await readFile(path.join(repository, 'CHANGELOG.md'), 'utf8');
  const released = new RegExp(`^## ${shown.replace('.', '\\.')}\\.\\d+\\s*$`, 'm').test(changelog);
  const beta = !released;
  const page = template
    .replace('{{RELEASE_BADGE}}', beta ? ' <span class="new-tag">TEST VERSION</span>' : '')
    .replace('{{RELEASE_DOWNLOAD}}', beta
      ? 'Try it through <strong>Settings → Updates → Also offer test versions</strong>, or download it from the <a href="https://github.com/minimalhandle/SleekMeeter-beta/releases">test versions page</a>.'
      : 'See the <a href="https://github.com/minimalhandle/SleekMeeter/releases/latest">latest Windows release</a>.');
  await mkdir(output, { recursive: true });
  await writeFile(path.join(output, 'index.html'), page);
}

// changelog/index.html is made from CHANGELOG.md, so the site changes whenever the changelog does.
async function buildChangelog() {
  const { html, versions } = renderChangelog(await readFile(path.join(repository, 'CHANGELOG.md'), 'utf8'));
  const index = versions.map(version => `<a href="#${versionId(version)}">${version}</a>`).join('');
  const page = (await readFile(path.join(source, 'changelog.html'), 'utf8'))
    .replaceAll('{{LATEST}}', versions[0] ?? '')
    .replace('{{COUNT}}', String(versions.length))
    .replace('{{INDEX}}', () => index)
    .replace('{{CHANGELOG}}', () => html);
  await mkdir(path.join(output, 'changelog'), { recursive: true });
  await writeFile(path.join(output, 'changelog', 'index.html'), page);
}

console.log(`Built ${output}`);
if (process.argv.includes('--serve')) {
  const mimeTypes = {
    '.html': 'text/html; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.svg': 'image/svg+xml',
    '.png': 'image/png',
    '.webp': 'image/webp',
    '.mp4': 'video/mp4',
    '.woff': 'font/woff',
    '.woff2': 'font/woff2',
    '.ttf': 'font/ttf',
  };

  createServer(async (request, response) => {
    try {
      const { pathname } = new URL(request.url, 'http://127.0.0.1');
      const relative = decodeURIComponent(pathname).replace(/^\/+/, '');
      const file = path.resolve(output, relative, pathname.endsWith('/') ? 'index.html' : '');
      const inside = path.relative(output, file);
      if (inside.startsWith('..') || path.isAbsolute(inside) || !(await stat(file)).isFile()) {
        response.writeHead(404).end();
        return;
      }
      response.writeHead(200, { 'Content-Type': mimeTypes[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-store' });
      createReadStream(file).pipe(response);
    } catch {
      response.writeHead(404).end();
    }
  }).listen(8100, '127.0.0.1', () => console.log('Local preview: http://127.0.0.1:8100/'));
}
