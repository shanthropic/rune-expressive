# Rune Expressive playground

Follow the [root guidance](../AGENTS.md) and [component selection](../COMPONENTS.md).

## Use Rune Expressive throughout the playground

- Whenever a component, feature, layout or design token becomes available, audit `src/` and `index.html` in the same change. Include the playground's own controls, panels, layout, typography and feedback as well as examples.
- Replace or refactor matching custom UI with the public `rune_expressive` API. Resolve shared values through the active theme. Remove superseded helpers, hardcoded defaults and duplicate interaction or animation logic.
- The playground enables `extended`. Put original component examples under `src/extended/` and import them from `rune_expressive::extended`. Use the existing theme and poll hook. Keep the catalog hidden until an example is implemented.
- Keep state and scopes across builds. Use Rune for input, scrolling and frame scheduling. Keep browser-specific code in the host adapter and document any remaining framework limitation there.
- Use original labels, icons and artwork. Keep comparison material out of source, comments, assets and builds. Update the corresponding [site guide and preview](../site/AGENTS.md) with the example.

## Build and verify

- Run `bash demo/build-web.sh` from the repository root. Because `demo/Cargo.toml` fetches `rune-expressive` from GitHub, apply a temporary local-crate Cargo override to both build and metadata commands when running against unpublished library changes (see [site/README.md](../site/README.md)). Edit `src/`, `index.html` or the build script directly. `demo/web/` and `demo/target/` are generated.
- Rebuild the [site](../site/README.md) to refresh its playground. Verify the affected examples and controls with keyboard and pointer input, including disabled states, scrolling and narrow layouts.
