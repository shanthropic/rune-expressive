# Rune Expressive website and docs

Follow the [root guidance](../AGENTS.md) and [component selection](../COMPONENTS.md).

## Use Rune Expressive throughout the site

- Whenever a component, feature, layout or design token becomes available, audit `build.ts`, `assets/` and `content/` in the same change. Include the site's own navigation, search, actions, previews and page layouts.
- Replace matching custom controls and layout code with the public implementation. Derive shared styles and previews from the library where static HTML is needed. Remove duplicate CSS values, event handlers and motion logic.
- Keep navigation, prose and code accessible without JavaScript or WebGPU. If a browser integration still needs an adapter, keep it small and document the missing capability beside it.
- Write concise, original copy and draw original Rune artwork. Keep comparison material out of source, comments, assets, metadata and generated pages.

## Publish and verify

- Write each guide once in `content/`. Keep section links stable. Generate HTML, Markdown, search and `llms.txt` from the same content. List only implemented APIs.
- Follow [README.md](README.md) to build from the repository root. Edit source files directly. `target/site/` is generated.
- Verify affected pages at narrow and wide widths, both themes and keyboard navigation. Check the matching Markdown, Rust API links and [playground](../demo/AGENTS.md).
