# Rune Expressive site

Run from the repository root with Bun 1.4.4, Rust 1.99.1, `wasm32-unknown-unknown` and `wasm-bindgen` 0.2.130.

```sh
cargo +1.99.1 doc --lib --no-deps
bash demo/build-web.sh
SITE_ORIGIN=http://127.0.0.1:8070 bun site/build.ts
python -m http.server 8070 --bind 127.0.0.1 --directory target/site
```

After editing the site, rerun the Bun command and reload. Use the public origin for a hosted build. Serve `target/site/` at the domain root with directory indexes, `.md` as `text/markdown` and `.wasm` as `application/wasm`.

When removing APIs or WebAssembly snippets, rebuild from fresh `target/doc/` and `demo/web/` output directories. Incremental tools can leave removed files behind, and the site copies those directories into its output.

The demo fetches Rune Expressive from GitHub. For unpublished library changes, temporarily override that Git dependency with the local crate through Cargo's command-line configuration, and apply the same override to both build and metadata commands in `demo/build-web.sh`. Do not publish a playground built against an older library revision.

## Edit a guide

Write one Markdown file in [content](content). Start with a title, one plain sentence and short `##` sections. Keep section names unique and stable. [build.ts](build.ts) generates HTML, Markdown, search and `/llms.txt`. It reads the Rune revision from [Cargo.toml](../Cargo.toml).

For an implemented component, add its guide under [components](content/components) and register its preview and Rust symbol in `previews`. Check the [selection](../COMPONENTS.md), public API and playground together. Keep examples usable without WebGPU. The live [playground](../demo/) runs separately at `/playground/`.
