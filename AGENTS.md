# Rune Expressive

## Library scope

- Keep all changes within the `rune-expressive` crate. Dependencies and upstream reference material are read-only.
- Implement Material behavior in `src/` through the public API of the framework version pinned in `Cargo.toml`. Document any limitations in the affected adapter.
- Default to production-code-only implementation. Do not create, write, or modify tests, fixtures, snapshots, or benchmarks unless the user explicitly asks for test work. Existing tests may be run for verification, but their source files remain untouched without that request.
- `src/lib.rs` is the library entry point. Keep module declarations and re-exports sorted, one per line. Follow the Material versions in the crate and module headers and preserve attribution.
- Keep Rune's Git dependency at the validated revision with `default-features = false` and explicit required capabilities. Consumers need the same Rune source and revision for type identity. Current Rune needs no `[patch.crates-io]` overrides; do not restore obsolete vendored-dependency patches.

## Component scope and authorization

- Read [COMPONENTS.md](COMPONENTS.md) before component work. It is the sole source of truth for the user's selection, variant defaults, and source references. Change the selection or defaults only at the user's explicit request.
- Wait for an explicit implementation request. Implement only the requested selection, using the documented defaults. Listing, planning, and completing another component do not grant authorization. Never start the next component automatically or add controls because a sample, slot, or dependency mentions them.
- When a component, feature, layout or design token becomes available, review both [site](site/AGENTS.md) and [demo](demo/AGENTS.md) in the same change. Replace or refactor every matching custom implementation to use the public API and remove superseded code.
- Keep implementation source URLs in `COMPONENTS.md`. Exclude design reference names, URLs, screenshots and copied assets from the site, docs, demo and their generated output. Preserve upstream code attribution.
- Keep foundations independent of both catalogs. Material components in `src/components/` must build without `extended`. Preserve their crate-root exports and defaults.
- Put original reusable designs in `src/extended/` behind the `extended` Cargo feature. Export them from `src/extended/mod.rs` only. Prefer public Material APIs and shared foundations. Use the same theme, retained state and polling conventions; keep extension-specific defaults local.
- Extended components inherit their visual identity from Rune Expressive foundations. Resolve colors, typography, shapes, motion and spacing through the existing theme and design tokens. Developers may explicitly override supported properties. Introduce new design tokens, palettes or visual modes only with explicit approval.
- For Material components, use the documented Expressive or current modern overload at the pinned AndroidX revision, including experimental APIs. Check the implementation and defaults. Skip deprecated and hidden overloads. Never add baseline, old, or legacy variants, even as fallbacks.
- Local references under `sources/` are gitignored and read-only. Use the pinned links in [COMPONENTS.md](COMPONENTS.md) when the checkouts are absent. Use `sources/androidx` for Material behavior, `sources/rune` for current public framework capabilities, Cargo's checkout for the pinned Rune revision, and `sources/material` for web comparisons only.

## Library checks

Run from the root in Bash. Rust `1.99.1` is validated but not pinned. If the lockfile or dependency cache is missing, run `cargo +1.99.1 build --lib` first. Leave generated `Cargo.lock` and `target/` untracked; stage source paths explicitly.

```sh
cargo +1.99.1 fmt -- --check
cargo +1.99.1 build --lib --locked --offline
cargo +1.99.1 test --lib --locked --offline
cargo +1.99.1 clippy --lib --locked --offline -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo +1.99.1 doc --lib --no-deps --locked --offline
git diff --check
```

- For extension or shared changes, repeat the build, test, Clippy and documentation checks with `--features extended` before any `--` separator. Build the site with the extended documentation.
- Single test: `cargo +1.99.1 test --lib --locked --offline interaction::ripple::tests::quick_release_completes_enter_then_fades_and_stops -- --exact`.
- Check token, geometry, and physics changes against the pinned Material versions. Headless checks do not establish rendering parity.

## Scopes and components

- Retain one `ThemeScope`, `TextStyleScope`, or `SurfaceScope` per boundary for Rune memo reuse. Share theme configuration only. The first Expressive theme defaults omitted slots; nested themes inherit. Raw Rune primitives still need explicit styling.
- Use `ThemeValues::current(cx)` for resolved slots. Install overrides through `MaterialExpressiveTheme::provide` so selection and body text follow the scheme. Deferred rows can read `rune::provided::<ThemeValues>()`.
- Theme owns body text, selection, and indication; surfaces own content color and accumulated tonal elevation. Keep ripple, minimum-size, and tonal-overlay policies independently scoped.
- In partial text overrides, `None` means inherit; false, zero, and empty strings are explicit resets. `TypographyStyle::new` specifies even default font fields. Preserve system scaling and pixel-rounded line heights. `LayoutDefaults` is metadata; `TextLayoutOptions` controls layout.
- `Button::view` activates without a press ripple. For ripple and corner motion, retain one `ButtonInteractions` per button, use `view_with_interactions`, and call `poll_button` or `poll_all` from the app poll hook. Only geometry changes require a view rebuild; ripple layers redraw directly.
- For shared indication use one retained `IndicationBinding` per visual. Attach on build, pass the measured layout when available, poll for live updates and detach on removal. Supply a separate receiver to `AnimatedElevation::poll_interactions`.
- Default button ripple geometry is estimated. For exact clipping, call `ButtonInteractions::sync` with the measured inner visual size on each build. Keep semantics and activation on the outer 48 dp minimum target; layout reservation alone does not expand hit testing.
- Rune owns activation. Use passive `on_pressing_change` ownership notifications for cancellation and scroll handoff; `on_any_press` observes window-wide downs (button, pointer coordinates, element size, and `touch()`), not target arbitration. Adding `on_drag` just to watch presses changes gesture arbitration. Use `scroll_mouse_drag(true)` instead of synthesizing touch input for mouse panning.

## Motion and rendering

- Follow `src/motion/runtime.rs`: sync reduced motion each build, start with `animate_to_tx`, poll on scaled `Tx::t`, and bind `poll_live` directly without `.smooth()`. Stop wakes on completion; paused unfinished motion needs wakes to resume.
- Validate samples and velocities before publication. Even finite inputs can fail; preserve trajectory and live state on failure. Preserve finite `MotionSpec::Curve` overrides. `to_rune_approx` uses Rune's sampling and completion rules.
- Use the existing packed-color rounding helpers. Rune stores linear sRGB; `src/motion/value.rs` animates separate alpha and Oklab lanes.
- Read `src/shape.rs` before changing clipping. A fill supplies neither a child/ripple clip nor a shadow caster or shape hit test. Preserve cut/custom treatments and logical RTL corners; resolve direction explicitly for standalone paint.
- Preserve catalog framing, control-point normalization, and cubic order in `src/material_shapes.rs`. Convert at final drawing size because Rune flattens curves when constructing a `Path`.
