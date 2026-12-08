# sleekmeeter.app

The website. It includes a guided mixer, routing and Stream Deck playground, a theme gallery, and a filterable feature catalog. The desktop simulator uses the app's browser engine directly from `src/`. The site follows your system's appearance until you choose light or dark with the header toggle.

Run from the repository root with Node.js 20 or newer.

- `node site/build.mjs` assembles the static site in `site/dist/` from the pages here, `fonts/`, `img/`, `media/`, the app in `src/` and `LICENSE`. It also turns `CHANGELOG.md` into the changelog page at `/changelog/` (`changelog.mjs`, `changelog.html`, `changelog.css`), so the site is rebuilt whenever the changelog changes.
- `node site/build.mjs --serve` also serves it at http://127.0.0.1:8100/.

## Pictures and video

- **Theme and output mix pictures** (`img/themes/<id>.webp`, `img/mix.webp`): made from Sleekmeeter's browser preview with `node scripts/site-capture.mjs http://localhost:8000` while `src/` is served on port 8000 (`npm run preview`). It uses headless Microsoft Edge. Run it again after a theme changes or a new one is added, and add the theme to `themes` in `content.js` and `THEMES` in the capture script.
- **Showcase video** (`media/showcase*.mp4`, `media/showcase.webp`): rendered by `node site/video/render.mjs`. See the notes at the top of that file.

## Deploying

Cloudflare Pages builds and publishes the site by itself whenever a change to it reaches `main`. Each push also gets a preview address, and any earlier deploy can be rolled back from the dashboard.

Set up once, in the Cloudflare dashboard under **Workers & Pages → Create → Pages → Connect to Git**:

| Setting | Value |
| --- | --- |
| Repository | `minimalhandle/SleekMeeter`, production branch `main` |
| Framework preset | None |
| Root directory | `site` |
| Build command | `node build.mjs` |
| Build output directory | `dist` |
| Build watch paths (Settings → Builds) | include `site/*`, `src/*`, `LICENSE` and `CHANGELOG.md`, so app-only commits don't rebuild the site but every changelog push does |

Then **Custom domains → Set up a custom domain → sleekmeeter.app** (and `www.sleekmeeter.app` if you use it). Cloudflare replaces the domain's DNS record for the old web host. `.node-version` picks Node 22, and `_headers` sets the response headers. `/api/*` on the same domain stays with the user-count [usage Worker](../server/usage/README.md), deployed separately with Wrangler; Worker routes take priority over Pages, so it also keeps serving the Live stats page.

Keep the site in step with the README when features change, and keep the note that Sleekmeeter is independent of VB-Audio.
