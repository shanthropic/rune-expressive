# Rune Expressive site

Run from the repository root with Bun 1.4.4, Rust 1.99.1, `wasm32-unknown-unknown` and `wasm-bindgen` 0.2.130.

```sh
bun install --cwd site --frozen-lockfile --ignore-scripts
bun run --cwd site check
cargo +1.99.1 doc --lib --no-deps --features extended
bash demo/build-web.sh
SITE_ORIGIN=http://127.0.0.1:8070 bun site/build.ts
python -m http.server 8070 --bind 127.0.0.1 --directory target/site
```

After editing the site, rerun the Bun build and reload. If you change the shared colors in `demo/src/theme.rs`, run `bash demo/build-web.sh` first. Use the public origin for a hosted build. Serve `target/site/` at the domain root with directory indexes, `.md` as `text/markdown` and `.wasm` as `application/wasm`.

## Architecture

- `build.ts` assembles static HTML and locally bundled assets. The site uses the `material` package pinned in `bun.lock`. Local upstream checkouts are optional. `client/index.ts` imports the Expressive theme and registers only the controls the site uses.
- `shell.ts` renders the app bar and rail at build time using declarative shadow DOM. The rail is inline on wide screens and opens as a modal from the app bar on compact screens. Ordinary links and a compact menu keep navigation available without JavaScript. Window scrolling preserves browser history, section links and keyboard navigation.
- `demo/build-web.sh` exports the playground's light and dark color pairs to `demo/web/theme.css`. `tokens.ts` maps them to Material roles and reads any omitted colors from the crate. Increased contrast uses Material's high-contrast surfaces and text with violet accents. The home illustration follows the page's color scheme.
- `styles/` adapts grids and guide layouts to the space left by the rail. `client/sections.ts` tracks the visible heading and opens the guide outline on wide screens.
- `catalog.ts` reads the Markdown, Rust API references and catalog groups. `pages.ts` builds the home page, catalog, guides and playground. `publication.ts` handles hosted URLs, Markdown alternates, page metadata and the sitemap. Set `SITE_ORIGIN` to emit absolute canonicals and `sitemap.xml`.
- `snippets.ts` uses Highlight.js at build time for Rust, shell and TOML. Long lines scroll inside the code block. The wrap toggle and copy action preserve the original source text.
- `previews.ts` and `styles/previews.css` use Rune Expressive dimensions and color roles with local illustration accents. Only `/playground/` loads Rune. `demo/playground.js` passes the page theme to the running app through `AppHandle::update`, keeping control state and scroll position. The standalone demo follows the system appearance.
- `client/search.ts` lazily loads `search.json`. Press `/` to search; arrow keys and Enter select results. Search, theme switching and copying are enhancements to the static pages.

## Hosting

For hosting under a repository path, also set `SITE_BASE_PATH=rune-expressive`. Omit it for root hosting. This prefixes generated navigation, assets, search results and Markdown links; the playground and Rust API retain their relative asset URLs.

## GitHub Pages

On pushes to `main` and manual runs, `.github/workflows/pages.yml` builds the API, playground and site. It uses a path dependency in the runner's copy of `demo/Cargo.toml` so Cargo can build the checked-out library without cloning this repository again.

The workflow uploads `target/site/` as an artifact. When GitHub Pages is disabled, it reports a warning and skips deployment.

1. Open the repository's **Settings → Pages** and select **GitHub Actions** as the source.
2. Push the workflow to `main`. To deploy again without a commit, open **Actions → Deploy GitHub Pages → Run workflow**.
3. After the deployment succeeds, visit `https://shanthropic.github.io/rune-expressive/`.

To reproduce the hosted output locally after building the API and playground:

```sh
SITE_ORIGIN=https://shanthropic.github.io SITE_BASE_PATH=rune-expressive bun site/build.ts
```

For local browsing at `http://127.0.0.1:8070/`, rebuild without `SITE_BASE_PATH` using the commands above. Pages serves the static site over HTTPS; the live playground also requires browser WebGPU support.

When removing APIs or WebAssembly snippets, rebuild from fresh `target/doc/` and `demo/web/` output directories. Incremental tools can leave removed files behind, and the site copies those directories into its output.

The demo fetches Rune Expressive from GitHub. For unpublished library changes, temporarily override that Git dependency with the local crate through Cargo's command-line configuration, and apply the same override to both build and metadata commands in `demo/build-web.sh`. Do not publish a playground built against an older library revision.

## Edit a guide

Write one Markdown file in [content](content). Start with a title, one plain sentence and short `##` sections. Keep section names unique and stable. [build.ts](build.ts) generates HTML, Markdown, search and `/llms.txt`. It reads the Rune revision from [Cargo.toml](../Cargo.toml).

## Component catalogs

Keep one Components destination in the rail. The catalog switch uses ordinary links so each collection has its own URL, browser history and keyboard navigation. Material opens by default. Extended uses the same theme, cards and guide layout, with a layered plus illustration to identify the optional feature.

Register each implemented component as `[slug, symbol, module, preview]` in [previews.ts](previews.ts):

| Catalog | Guide | Registry | Rust module |
| --- | --- | --- | --- |
| Material | `content/components/<slug>.md` | `materialPreviews` | `components::<module>` |
| Extended | `content/extended/<slug>.md` | `extendedPreviews` | `extended::<module>` |

Assign Material keys to one group in [catalog.ts](catalog.ts). Extended guides appear automatically under `/extended/`. Update the [overview](content/extended.md) when the first component ships. Show `features = ["extended"]` and import from `rune_expressive::extended` in those guides. Extended FABs stay in Material.

Check the [selection](../COMPONENTS.md), public API and playground together. Keep examples usable without WebGPU.
