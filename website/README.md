# The Islet website

English · [简体中文](README.zh-CN.md) · [Project](../README.md)

The site is an Astro static build. It includes the English and Chinese guides, examples, a local search index and API pages generated from Rust signatures. The three interactive demos load a small WebAssembly module from the same origin.

## Work on the site

Use Node.js 22.19 or later in the 22.x line and npm. Start at the repository root.

```sh
cd website
npm ci
npm run dev
```

Open the local URL printed by Astro. The development server serves `/zh/` and `/en/`. Put a language code in the URL to choose it directly. The root honors your last language choice, then your browser language.

```sh
npm run check
npm run build
npm test
npm run test:browser
```

- `check` checks Astro components and TypeScript. `build` writes `dist/`.
- `test` verifies the generated HTML, referenced files, language pairs, anchors, search targets, API entries, social cards and a WebAssembly operation. In a full checkout it also checks links to repository files.
- `test:browser` uses a local installation of Chrome and starts a loopback server for `dist/`. Set `ISLET_CHROME` to a Chromium executable if necessary. It checks localized navigation, keyboard input, theme persistence, copied code, demos, the image viewer and a sample of axe rules. Test real devices and assistive technology separately.
- `npm run make:cards` captures both 1200 × 630 previews from the running development server. Set `ISLET_SITE` to a different local URL, including the trailing slash, when using a non-default port.

## Change a guide

The Markdown pairs are in [src/book](src/book). Give both translations the same path and corresponding level-two headings in the same order. Language switching maps sections by their order. Add a new chapter to [book.ts](src/lib/book.ts) and include title, description and search keywords in the front matter. Use complete, compilable Rust fences. Fragments that depend on context belong in `text` fences.

Use [site.ts](src/lib/site.ts) for the language registry and URL helpers. Keep filenames, method IDs, source paths and code examples stable across locales. The localized search endpoints are derived from the chapters, example list and API metadata during the build.

## Refresh framework content

From the repository root, use the native development tools listed in the [quick start](../README.md#run-your-first-window).

```sh
node scripts/check-snippets.mjs
rustup target add wasm32-unknown-unknown
node scripts/build-web-demo.mjs
cargo test --release --locked -p islet-web-demo
```

The first script compiles all Rust examples from both README pairs and both guide trees, then runs the assertion examples. The build script updates `website/public/islet.wasm`. Rust owns the flow calculations, row index and material parameters. The browser draws the results. See [how the demos work](src/book/en/guide/browser.md).

Keep [the displayed Rust views](src/examples/native.rs) synchronized with [the tested views](../web-demo/src/native.rs) and the HLSL example with [Gallery](../islet-ui/examples/gallery/lagoon.hlsl). Recreate the tutorial screenshots with `cargo run --locked --release -p islet-web-demo --example render-guides -- target/guide-images`. Export lossless WebP copies into `public/examples`.

The [native lab](../web-demo/examples/lab.rs) uses the same three functions. From the repository root, export the six example images on the native host.

```sh
cargo run --locked --release -p islet-web-demo --example lab -- --snapshot target/lab-en
cargo run --locked --release -p islet-web-demo --example lab -- --zh --snapshot target/lab-zh
```

Save the lossless WebP files as `public/examples/lab-{en,zh}-{shaders,flow,rows}.webp`. The embedded `web-demo/examples/morpho.png` is a PNG rendition of the homepage butterfly. When editing a Rust listing, also check [example links](src/lib/usage.ts). Each binding uses a chapter name, a unique code fragment and the symbols it demonstrates. A failed match stops the build.

After a public API change, build rustdoc on the supported native host. Use Python 3.10+ and `beautifulsoup4` for extraction.

```sh
cargo doc --release --locked --no-deps -p islet-ui
python scripts/api-index.py
```

Review `src/data/api.json`. Update the paired descriptions in `guide-map.json` and `member-notes.json` in the same folder. The index covers crate-root and `win` declarations, inherent items and declared trait items. Use `cargo doc --open` for the full implementation lists.

In a guide, an inline code span such as `cx.state` or `Image::decode` links to its reference on first use in a section. Explicit Markdown links take precedence. In `member-notes.json` use backticks for names such as `Signal::with`. The build checks qualified references against the generated API index.

## Host a static copy

Set `SITE_ORIGIN` to the HTTPS origin and `BASE_PATH` to the mount point when building. For example, the project site uses `https://streetartist.github.io` and `/Islet`. The default mount is `/`. Upload only the contents of `dist/`. Keep `.nojekyll` for branch-based GitHub Pages. Serve WebAssembly as `application/wasm` and preserve directory indexes.

## Credits

The flat butterfly is the Islet mark. The glass butterfly is an original AI-generated illustration for this site. All application screenshots come from Islet views. The bundled Latin fonts are [Inter](public/fonts/inter.txt), [Manrope](public/fonts/manrope.txt) and [JetBrains Mono](public/fonts/jetbrains-mono.txt) under the SIL Open Font License. CJK text uses system fonts. Source code follows the [project license](../LICENSE).
