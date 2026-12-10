# Rune Expressive

The complete Material Design 3 Expressive design system and library for Rune. Fidelity to official Material behavior and Rune's public API contracts takes priority over shortcuts.

## Layout

- One library crate, entered through `src/lib.rs`; no workspace packages or crate feature flags. Scopes supply values; Rune primitives still need explicit styling through `MaterialExpressiveTheme::apply_*` and the shape/motion adapters.
- `src/motion/spring.rs` evaluates the reference physics; `src/motion/runtime.rs` connects it to Rune clocks/live values; `src/motion/value.rs` implements Compose value conversion.
- `src/shape.rs` handles semantic outlines and native adapters. `src/material_shapes.rs` retains catalog/morph cubics until conversion at the final drawing size: Rune flattens curves when constructing a `Path`.

## Commands

Validated toolchain: Rust `1.99.1`; no repository toolchain pin or declared MSRV. From the repository root in Bash:

```sh
cargo +1.99.1 fmt -- --check
cargo +1.99.1 build --lib --locked --offline
cargo +1.99.1 clippy --lib --locked --offline -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo +1.99.1 doc --lib --no-deps --locked --offline
```

- `Cargo.lock` is untracked. On first setup, run `cargo +1.99.1 build --lib` to resolve dependencies before using `--locked --offline`.
- There are no committed tests or CI workflows; `cargo test` currently establishes no conformance coverage. For token, geometry, or physics changes, verify behavior against the documented Material versions and distinguish numerical/headless checks from rendering parity.
- Cargo's unused optional/platform patch notices are expected; keep the patches.

## Changes

- Use the Material3 revision and dependency versions documented in `src/lib.rs` and module comments, including animation-core and graphics-shapes.
- Keep the direct Rune Git dependency, `default-features = false`, and all nine patches aligned to the revision in `Cargo.toml`. Consumers must use the same Rune source/revision for type identity and repeat the patches at their workspace root; Cargo does not inherit dependency patches.
- Preserve finite `MotionSpec::Curve` overrides and cut/custom corner treatments. `native_binding` handles Rune curves; `to_rune_approx` uses Rune's sampling/completion policy and is not reference-equivalent.
- Preserve Compose's packed-color rounding through the existing color/elevation helpers and motion converter. Rune stores linear sRGB; Material animation uses independent alpha/Oklab lanes.
- Preserve source framing, control-point normalization, and cubic ordering in catalog/morph geometry. Element corners stay logical for Rune's RTL mirroring; standalone paint geometry resolves direction explicitly.
- Read the renderer contract in `src/shape.rs` before changing shape integration: a fill does not supply child/ripple clipping, a matching shadow caster, or shape hit testing. Minimum interactive layout reservation also does not enlarge hit targets.
- Keep `src/lib.rs` module and re-export lists sorted, one item per line.

## State

- Retain one `ThemeScope`, `TextStyleScope`, or `SurfaceScope` per corresponding boundary in application state. Theme configuration may be shared; derived scope state may not. Recreating providers or sharing one scope across sites defeats Rune memo reuse.
- The first Expressive theme defaults omitted theme slots; nested themes inherit. Theme owns body text, selection, and indication; surfaces own content color and accumulated tonal elevation. Preserve independently scoped ripple, minimum-size, and tonal-overlay policies.
- Partial text styles merge only specified fields; explicit full styles replace ambient styles. `TypographyStyle::new(font)` specifies even default-valued attributes, while token styles leave optional attributes inheritable. Keep `None` distinct from explicit false/zero/empty resets.
- Typography applies system scaling and device-pixel line-height rounding. `LayoutDefaults` is descriptive metadata, not executable Android paragraph controls; do not claim full paragraph parity from it.
- Validate sampled values and velocities before conversion/publication. `AnimatedValue::sample` can fail even for finite inputs; rejected requests and failed samples must preserve trajectory/live state.

## Performance

- Follow `src/motion/runtime.rs`: sync reduced-motion policy on each view build, start motion with `animate_to_tx`, and sample from the poll hook using Rune's scaled `Tx::t` clock. Bind `poll_live` output directly, without `.smooth()`; an otherwise unchanged poll returns `false`.
- Completed motion stops requesting frames. Paused unfinished motion currently retains poll wakes because pinned Rune exposes no clock-resume subscription; preserve resume behavior when changing scheduling.

## Repository hygiene

- Builds create untracked `target/` and `Cargo.lock`; stage deliberate paths and preserve unrelated untracked files.
- Keep local oracle/probe outputs, machine paths, and session reports outside tracked source. Preserve AndroidX attribution and source-version comments in ported files.
