# Rune Expressive foundations follow-up

## Pinned sources and scope

- Material3 `1.6.0-alpha03`, AndroidX revision `eb1a68925b0b9759246783c594a7533e600dbc8c`.
- Material graphics-shapes `1.1.0`; animation-core `1.13.0-alpha03`.
- Rune `40da3c0d2b0d8a1bb8f34e13a39c4f874a0d0767`; `sources/rune` is reference-only.
- Reference inspection uses the local gitignored `sources/androidx` and `sources/rune` checkouts. Neither is modified.
- Acceptance target: source-faithful foundation behavior where Rune's public API can support it, with unsupported or renderer-different behavior explicit. This is not a complete Material component library.
- Implementation is in the root crate; no tests are added for this milestone. Rune and AndroidX are reference-only.

## Current implementation status

| Area | Delivered in this working tree | Boundary / remaining limitation |
|---|---|---|
| Theme and tokens | Color roles, elevation, motion and typography scopes retain providers per boundary; Text, Surface, and button components consume these contracts. | Explicit styling remains opt-in for raw Rune primitives. |
| Press lifecycle | Paired, bounded press events with independent receivers; standard buttons wire ordinary pointer/touch down and activation release automatically. | Custom gesture ownership still uses the explicit press adapter for delayed press, release, cancel and scroll-handoff cancellation. Rune does not expose a passive ordinary release/cancel callback. |
| Expanded touch targets | Axis-aligned/transformed candidate arbitration gives direct hits precedence and resolves expanded-hit distance deterministically. Minimum interactive layout reservation is separate and can wrap a measured visual. | Candidate visibility, hierarchy, z-order, clipping and disabled/inert filtering remain the host/Rune hit tree's responsibility. This does not replace Rune's target selection or publish its alignment lines. |
| Ripple/state layer | A retained common ripple renderer consumes press, hover, focus and drag events; it animates press circles, state-layer opacity and optional focus rings and supplies a Rune live overlay. | Common canvas behavior is not Android's native `RippleDrawable` rasterization. Native rectangle/rounded clips are supported; arbitrary live path clipping returns an error and requires an application compositor. |
| Interaction elevation | `AnimatedElevation` follows the shared incoming/outgoing Material tween timings and can publish through Rune's clock/live APIs. | Components provide interaction precedence and their own elevation values. This does not derive a Rune shadow from dp elevation. |
| Text | Inherited partial font styles are separate from per-call `TextLayoutOptions`; supported wrapping, overflow, line counts and minimum lines are applied through theme helpers. | Rune line limits elide; unsupported combinations return errors. Minimum-line metrics and paragraph rendering are approximations; Android font padding, trimming and full paragraph parity are not available. |
| Surfaces | `SurfaceScope::provide_surface` applies tonal color, content color, supported native fill/border and a separate unclipped shadow wrapper. | Caller supplies final size, shadow and interaction/semantics. Cut/custom/path and oversized rounded outlines return typed errors. |
| Shape clipping | Native rounded clips are available. Arbitrary outlines can mask existing pixels or a captured subtree image on the CPU, with errors on unsupported rendering. | Image/subtree masking returns a snapshot; it is not a live descendant clip, does not update with animation unless recaptured, and does not provide GPU/rendering parity. No unmasked fallback is presented as successful clipping. |
| Layout inventory | Measurement spacing tokens, RTL alignment helpers, and a measured minimum-interactive-size wrapper are present. | Separately versioned Material Adaptive window classes are excluded. Compose-specific custom alignment lines and constraint coercion are not exposed by Rune. |

## Integration and verification

- Keep press indication lifecycle separate from Rune gesture dispatch. Custom gesture hosts must cancel a paired indication on scroll handoff without interrupting Rune's touch stream, capture, velocity, or nested-scroll behavior.
- Keep expanded hit geometry separate from minimum-size reservation, semantics, accessibility bounds, visual shape and ripple state.
- Keep fill, child clipping, shadow casting and hit testing independent; only native rounded geometry installs an in-tree child clip.
- Rebuild surface/ripple geometry when final layout size changes. Use `LiveShape` for supported live drawing updates; arbitrary path clipping needs an application-owned compositor.
- Re-export the public foundation adapters from `src/lib.rs`; keep module and export lists sorted.
- Required integrated checks: `cargo +1.99.1 fmt -- --check`, `cargo +1.99.1 build --lib --locked --offline`, `cargo +1.99.1 clippy --lib --locked --offline -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo +1.99.1 doc --lib --no-deps --locked --offline`, and `git diff --check`. These do not establish runtime or rendering conformance.

## Remaining acceptance limits

- Scroll-handoff cancellation and expanded hit-target arbitration still require host input integration; ordinary button taps use Rune's passive press observer and activation callback.
- No live arbitrary-path child/ripple clip or exact Android/Skia pixel comparison.
- No Android paragraph backend, font-padding parity, or physical-device render comparison.
- Pinned Rune paused-animation behavior retains poll wakes until the animation clock resumes; there is no public resume subscription.
- The independent color, geometry and motion evidence documented in the previous assessment applies to those unchanged token/evaluator areas, not to these new adapters.

## Material Expressive button milestone

Implemented in src/components: themed Text and Surface adapters plus filled, filled-tonal, elevated, outlined, and text buttons. Button tokens include all five expressive sizes, size-based typography/padding/icon metrics, disabled colors, outlined borders, and variant elevation targets. Rune owns button role/label, disabled suppression, focusability, Return activation, minimum 48dp hit target, hover/focus state layers, and activation. ButtonInteractions connects Rune hover/focus and ordinary pointer/touch activation to the retained common ripple renderer; custom gesture hosts can use its explicit press and keyboard lifecycle APIs.

The shared button constructors provide single-line labels or explicitly styled prebuilt content. Content-builder views build descendants inside a retained TextStyleScope with button typography and content color; label styles use system text scaling. Keep one ButtonInteractions per button and one TextStyleScope per content-builder site. `view_with_interactions` supplies default geometry for ordinary labels; custom content can call `sync` with measured geometry. Call `ButtonInteractions::poll_all` once from the app poll hook. Its return value requests a view rebuild only when corner geometry changes; ripple live-layer publication does not request a rebuild.

Pressed rounded corners use sampled Material default-effects motion, including finite custom-curve overrides and reduced-motion policy. The visual radius, native child clip, ripple clip and focus outline use the same sample; Rune radius smoothing is disabled to avoid a second spring. The outer rectangular semantic/input target stays at least 48dp.

Known renderer/input boundaries: Rune exposes the ordinary press-down observer and activation callback, which the standard button path uses. Scroll handoff, release-outside cancellation, and expanded hit-target arbitration remain host/custom-gesture concerns because Rune does not expose a passive ordinary release/cancel callback. Ripple drawing follows the common Material renderer with Rune rasterization and native rounded clips; it is not Android RippleDrawable pixel parity. Elevation targets are available to AnimatedElevation; the button adapter does not render an Android elevation shadow or animate a matching shadow caster.

The AndroidX and Rune source checkouts remain reference-only. No tests were added, per the milestone request. Final formatting, build, Clippy, rustdoc, and diff checks are run against the integrated tree.
