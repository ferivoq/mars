# Website (getmars.dev)

The public site for Mars. It is not part of the desktop: `setup.sh`, `packages.txt` and
`tools/install` never touch `www/`, so the root rules about stow, `setup.sh` and install paths
don't apply here. The shared-tree rules do: commit by path, and don't stash or reset files that
aren't yours.

## Layout

- `packages/`: a Bun workspace. `packages/web` is the site: Vite, React, Tailwind 4, motion.
  Pages are in `src/pages` (`landing/` is the home page, `mockups/` holds hero trials), shared
  pieces in `src/ui` and `src/components`, and the planet mark in `src/brand`.
- `packages/web/wrangler.jsonc`: served as static assets from Cloudflare Workers on
  `getmars.dev` and `www.getmars.dev`. `packages/web/worker` answers what isn't a file:
  `/download` and `/download.sha256` redirect to the newest ISO, which `latest.json` in the ISO
  bucket names (mars-packages' `tools/publish-iso` writes it), so a release changes nothing here.
- `tools/web-mars`: the "try it" demo. It compiles the real shell UI (`src/mars-shell/ui`) to
  WebAssembly, so it changes whenever the shell does:
  - `build.sh` configures `src/mars-shell/ui` itself (an `if(EMSCRIPTEN)` target, see
    `src/mars-shell/ui/src/browser/CONTEXT.md`) with Qt 6.12.1 for wasm and emsdk into
    `~/.cache/mars/web-build` (`BUILD`). `TC` is the folder that holds `emsdk/` and `Qt/6.12.1`
    (default `~/.cache/mars/wasm-tc`). `reach.py` lists the QML files the demo leaves out;
    `fonts/`, `icons/` and `qmlstubs/` are the browser's assets. The Nerd Font in `fonts/` is
    trimmed to the glyphs the shell and the demo use: run `fonts.py` after adding an icon, or it
    shows blank. `.github/workflows/web-demo.yml` builds the demo when the shell UI changes.
  - `package.sh` writes the result to `packages/web/public/try` (gitignored).
  - `publish.sh` uploads that folder as `try.tar.zst` to the `web-demo` release, where the
    website's CI takes it from. Run it after every `package.sh` whose result should go live.
  - `vm/` is the terminal's Buildroot machine (`BR`). `vm/snapshot.mjs` boots it once while
    packaging and saves it with a shell at its prompt, so the page resumes it instead of booting.
  - `page/` is the browser's side: `demo-core.js` answers as `mars-core`, with `demo-live.js`
    (Wi-Fi, Bluetooth, calendar) and `demo-files.js` (Files, the image viewer). Its data must
    keep the shapes the real modules publish: a stale shape shows as an empty or "off" panel.
  - `demo/` builds the demo's data files.
- `tools/terrain`: turns MOLA elevation data into `public/terrain`. `tools/lettering`: the
  script lettering SVGs.

## Commands

From `packages/`: `bun install`, `bun run web:dev`, `bun run typecheck`, `bun run fmt-lint`
(Biome) and `bun run web:build`. A push to `main` that touches `packages/` deploys the site
(`.github/workflows/website.yml`: lint, typecheck, build with the demo from the `web-demo`
release, then `wrangler deploy`); pull requests get the checks only. To deploy by hand, only
when asked, run `bunx wrangler deploy` in `packages/web` after a build. `fmt-lint` rewrites
every file under `packages/`, the packaged demo in `public/try` included: to check your own
work, run `bunx biome check --write PATH...` on your files.

## What search engines and language models read

Most crawlers don't run JavaScript, so the build writes the page out for them:

- `web:build` ends with `prerender.ts`: it renders the home page (`src/entry-server.tsx`) into
  `dist/index.html`, and the browser takes that markup over (`hydrateRoot` in `main.tsx`)
  instead of drawing it again. So every component must render without a browser, and its
  first render there must match the one in the browser. A value only the browser knows (the
  time, the time zone, anything random) goes through `utils/useBrowserValue`.
- The same step writes the structured data in `<head>`, `llms.txt`, `llms-full.txt` and
  `sitemap.xml` (`src/seo`) from the data the page itself draws: `lib/about.ts`,
  `lib/release.ts`, `sections/facts/facts.ts` and `sections/index/everything.ts`. A fact the
  page states goes in one of those files, never only in a component, so the page and what
  crawlers read can't disagree.
- The title, description and social card are in `index.html`; the demo's are in
  `tools/web-mars/page/index.html`.
- An address that doesn't exist gets `public/404.html` with a real 404 (`wrangler.jsonc`), so
  a new page needs its own prerendered file, not only a route.

## Taking from the repo

The site describes this repo, so it takes its facts and look from here, not from copies:

- Product words: `src/mars-shell/GLOSSARY.md` and the other glossaries in `GLOSSARY-MAP.md`.
- Themes and colours: `theme/`.
- Icons, wallpapers and shell screens: the shell sources.

A copied value, such as the colour ramp in `src/lib/palette.ts`, drifts away from the desktop.
Read it from the repo at build time when you touch it.
