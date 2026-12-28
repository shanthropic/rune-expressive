# Rune Expressive site

Run from the repository root with Bun 1.4.4, Rust 1.99.1, `wasm32-unknown-unknown` and `wasm-bindgen` 0.2.130.

```sh
cargo +1.99.1 doc --lib --no-deps --features extended
bash demo/build-web.sh
SITE_ORIGIN=http://127.0.0.1:8070 bun site/build.ts
python -m http.server 8070 --bind 127.0.0.1 --directory target/site
```

After editing the site, rerun the Bun command and reload. Use the public origin for a hosted build. Serve `target/site/` at the domain root with directory indexes, `.md` as `text/markdown` and `.wasm` as `application/wasm`.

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

For an implemented component, register `[slug, symbol, module, preview]` in `build.ts` using the same namespace as the library:

| Catalog | Guide | Registry | Rust module |
| --- | --- | --- | --- |
| Material | `content/components/<slug>.md` | `materialPreviews` | `components::<module>` |
| Extended | `content/extended/<slug>.md` | `extendedPreviews` | `extended::<module>` |

Extended guides should show `features = ["extended"]` and import from `rune_expressive::extended`. Both catalogs share the Components page. The site only shows separate groups once an extension has a guide and preview.

Check the [selection](../COMPONENTS.md), public API and playground together. Keep examples usable without WebGPU. The live [playground](../demo/) runs separately at `/playground/`.
