# Material 3 Expressive foundations for Rune

**Implementation status.** The six stages below cover the portable foundations. The themed text adapters now apply the selection highlight, and ripple recovery preserves the newest held ripple without reviving superseded contacts. The verification section records which checks cover this implementation and which comparisons remain open.

The scope covers the Expressive theme and its shared tokens, shapes, motion, layout and interaction contracts. Component APIs and tokens, demo work and separately versioned Adaptive libraries are outside this plan. The [previous milestone record][history] preserves component history.

## Reference contract

| Source | Contract |
| --- | --- |
| [AndroidX Material3][m3] `1.6.0-alpha03` at `eb1a68925b0b9759246783c594a7533e600dbc8c` | `MaterialExpressiveTheme`, its scheme factories, the shared [tokens][tokens] and their consumers define parity. The light and dark tables carry `v0_210`. Other shared tables carry `41.1.19`. |
| [Material3 dependencies][deps] | Use the declared `graphics-shapes:1.1.0` and `animation-core:1.13.0-alpha03`. Their monorepo tip versions differ. Use [Material3 ripple][ripple] and Compose Foundation from that checkout where Gradle uses project dependencies. |
| [Rune][rune] `6e57ad774e94b3409cd24ba138678b43e7e9ff5a` | Use the public API pinned in [Cargo.toml](Cargo.toml). Implement in this crate and preserve upstream attribution. |
| [floor/material][js] `fb3661eede1011286667f4943f5fd3d8b812dd9e` | Third-party web library `material` 3.18.0. Its 47 color roles, CSS springs and older shape sources differ from the AndroidX pin. Use it for comparison only. |

### Rune migration

The current revision was shallow-cloned from upstream `dev` and compared with the previous `40da3c0` checkout. Both references remain read-only.

- Remove the nine dependency patches: upstream now owns the windowing, accessibility, GPU, shader and text implementations that replaced those packages. Consumers no longer need a patch table.
- Select the library's semantic-tree, CPU capture, grid, icon, layer, selection and custom-shader (including Metal WGSL) capabilities explicitly; these imply the full runtime and text stack without redundant feature entries. Apps still select platform accessibility, fonts and backends; Rune's default features provide them for the demo and setup example.
- Replace the removed `MousePan` API and browser touch bridge with native `El::scroll_mouse_drag(true)`. The stretch layer is available before the first mouse or touch gesture, not installed after detecting touch.
- Observe passive `on_pressing_change` ownership instead of repeatedly inspecting capture state. Keep only the Material touch-feedback delay, the one-time viewport lookup, and the mount-time focus check (`read_elements_erased` remains in `on_mount_handler`, while key preview uses `tx.key_on_focused()`); Rune owns cancellation and scroll arbitration.
- Use exact visual layout callbacks, compact native text inputs, fallible spring construction, allocation-free line segments, and the public runtime environment accessor. Native curve overrides follow current timing and coefficient rules, while the Material reference evaluator remains independent.
- Keep arbitrary-shape snapshot masks and indexed wavy-path segmentation: upstream still lacks a documented live arbitrary-path clip or reusable contour segment extractor. Preserve logical corners for Rune RTL mirroring and final-size Material cubic conversion. Renderer improvements do not establish pixel equivalence.

## Architecture

[MaterialTheme.kt][theme] defines ownership. Rune provides the subtree, drawing, layout and scheduling primitives. Keep shared foundations independent of both [component catalogs](COMPONENTS.md). The optional `src/extended` layer can compose `src/components` and use the foundations directly. Material components remain independent of extensions.

| AndroidX responsibility | Rune implementation |
| --- | --- |
| Tokens and semantic keys | Define constants, evaluators and geometry once in the existing [modules](src/). Resolve a role against the active scheme at use time. |
| Expressive theme entry | Fill omitted slots at the first boundary with `ColorScheme::expressive_light()`, `MotionScheme::expressive()`, `Shapes::default()` and `Typography::default()`. A nested boundary inherits each omitted slot independently. Dark mode explicitly supplies `ColorScheme::dark()`. The pinned theme uses ordinary `Typography()` with both sets of roles. |
| Inheritance and memoization | Share `Provided<MaterialExpressiveTheme>` configuration. Retain one `ThemeScope`, `TextStyleScope` or `SurfaceScope` per boundary. [Rune's provider identity][provided] affects memo reuse. Retain derived providers while their effective values stay equal, even across unrelated input changes. |
| Local values | Theme merges `bodyLarge` and supplies selection and indication. A surface resolves content color from its original background and accumulates tonal elevation. Ripple configuration, minimum size and overlay enablement keep independent scopes. Explicitly style raw Rune elements. |
| Runtime | Retain interactions and animation per consumer. Resolve final size, density and direction. Let Rune own activation, scrolling and frame scheduling. Rebuild for changed geometry and publish paint-only changes directly to live bindings. |

## Audited inventory

| Foundation | Pinned behavior and current coverage |
| --- | --- |
| [Color](src/color.rs) | 239 packed ARGB palette entries and 48 semantic roles in each light and dark table, including fixed and surface roles. [Expressive light][colors] changes only the on-container colors for primary, secondary, tertiary and error from tone 10 to 30. `surfaceTint` starts at `primary` and remains independent on copy. All 25 ordered content mappings and packed tonal compositing match for the checked sRGB values. |
| [Typography](src/typography.rs) | Eight typeface tokens and 150 type-scale fields resolve to 15 roles plus 15 independent emphasized roles. Each style has a family, size, weight, line height and tracking. The default brand and plain resolve to sans-serif. Both variable-family tokens name Roboto Flex. |
| [Corner shapes](src/shape.rs) | Ten slots cover `none` (rectangle), `extra_small` 4, `small` 8, `medium` 12, `large` 16, `large_increased` 20, `extra_large` 28, `extra_large_increased` 32, `extra_extra_large` 48 dp, and `full` (50% of the smaller dimension). Derive `extraSmallTop`, `extraLargeTop`, `largeStart`, `largeEnd` and `largeTop` from the active slots. |
| [Polygon shapes](src/material_shapes.rs) | `MaterialShapes::ALL` matches all 35 [catalog][catalog] names in order. Keep each source recipe, transform, winding, rounding, smoothing and control-point normalization. Preserve measured-feature matching, cubic splitting, contour order and translation in `Morph`. |
| [Motion](src/motion.rs) | Six Expressive springs, 16 shared durations and ten named easing cubics have matching constants. Shared durations run from 50 to 600 ms in 50 ms steps, then 700, 800, 900 and 1000 ms. Preserve each easing's AndroidX control points, including the identical standard and emphasized `(0.2, 0, 0, 1)` tokens. |
| [Elevation](src/elevation.rs) and [layout](src/layout.rs) | Levels 0–5 are 0, 1, 3, 6, 8 and 12 dp. The 18 spacing values are 0, 2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 32, 36, 40, 48, 56, 64 and 72 dp. Minimum interactive layout reservation defaults to 48 dp. |
| [Interaction](src/interaction.rs) | Hover 0.08, focus 0.10, press 0.10, drag 0.16, disabled content 0.38, scrim role at 0.32. Selection uses primary for the handle and primary at 0.40 for the background. The default focus indication uses opacity. The inset ring is opt-in. |

### Expressive physics

[ExpressiveMotionTokens][springs] supplies these mass-one springs. Each cell gives **stiffness / damping ratio**.

| Scheme slot | Default | Fast | Slow |
| --- | ---: | ---: | ---: |
| Spatial | 380 / 0.8 | 800 / 0.6 | 200 / 0.8 |
| Effects | 1600 / 1.0 | 3800 / 1.0 | 800 / 1.0 |

Keep the [reference spring evaluator](src/motion/spring.rs) and [Rune runtime adapter](src/motion/runtime.rs). Truncate spring play time to whole milliseconds, use the default `0.01` visibility threshold unless overridden and finish vector lanes together at the longest duration. Carry velocity through retargeting, snap at completion and validate values and velocities before publishing. Preserve the independent alpha and Oklab lanes in [color motion](src/motion/value.rs). `to_rune_approx` opts into Rune's own sampling and completion behavior.

## Implementation and acceptance criteria

The audit at `29c638e` is the baseline. The implementation uses the pinned public Rune APIs and typed Rust roles. The acceptance cases describe expected behavior.

| Step | First acceptance case | Depends on |
| --- | --- | --- |
| 1. Scope and text | A nested primary override updates selection without disturbing sibling scopes. | Current provider and typography types |
| 2. Layout and hit geometry | Measured placement respects RTL and nearest expanded hits follow Compose ranking. | Current corner and measurement types |
| 3. Motion | Every shared curve can be evaluated with Compose timing and rounding. | Current reference sampler |
| 4. Shapes | A four-corner transition reverses continuously and resizes correctly. | Steps 2 and 3 |
| 5. Interaction | A held ripple survives receiver overflow and clears on its matching terminal. | Steps 1–4 for the complete binding |
| 6. Integration | A standalone Rune project can use the defaults with a retained scope. | Public contracts from steps 1–5 |

### 1. Make scoped resolution consistent

| Baseline difference at `29c638e` | Implemented behavior |
| --- | --- |
| A raw configuration or typography provider could be mistaken for a [theme boundary](src/theme.rs). | `ThemeScope` retains a private marker matching `LocalUsingExpressiveTheme`. The first real boundary supplies Expressive defaults and subsequent boundaries inherit omitted slots. |
| Independent lookups could disagree about selection and primary color. | `ThemeValues::current` mirrors [MaterialTheme.Values][values] over four retained handles. Install overrides through the theme boundary. Deferred rows can use `rune::provided::<ThemeValues>()`. |
| [Ripple](src/interaction/ripple.rs) used Expressive motion outside a theme. | Explicit providers win. Unthemed defaults use light colors, standard motion, default shapes and default typography. |
| Text adapters dropped the theme highlight. | `El::selection_color` applies to explicit, inherited, scaled and unscaled styles, including layout options. Rune retains caller selectability, selected ink and explicit `SelectionStyle` precedence. |
| [Content lookup](src/color.rs) and [overlay eligibility](src/elevation.rs) compared raw floats. | In-gamut color matching uses packed sRGB8 including alpha, with first-match precedence. Extended channels require exact equality. The adapter treats negative elevation as zero while AndroidX adds signed values. |

**Verify** first entry over raw providers, partial inheritance, independent sibling scopes, restoration, memo reuse and a changed primary. Alpha `0.5` must match `128/255` but differ from `129/255`. Check duplicate roles, independent overlay disablement and nested 2 + 4 dp against 6 dp. Selection should use ARGB `#666750A4` in Expressive light, `#66D0BCFF` in dark and `#66123456` for a translucent primary `#20123456`.

#### Resolve typography in one place

[Typography](src/typography.rs) and [text layout](src/typography/text_layout.rs) share `TextStyleOverride::resolve_scaled_font` for drawing and measurement. `Typography::get` resolves a `TypographyRole` at the point of use.

- Map all 30 [typography keys][type-keys] to the active styles. Preserve independent emphasized overrides. A supplied family fills omitted families while explicitly set families win. Keep `TypographyStyle::new` fully specified. Use a partial style for sparse overrides.
- Follow [Text.kt][text-resolution] by choosing the explicit style or the ambient style, then merging call attributes. An explicit transparent color wins over style color, which wins over inherited content color. `None` inherits. False, zero and empty strings reset. Keep per-call line limits and overflow outside inherited styles.
- Share checked scaled and unscaled metrics. Reject negative heights and nonfinite results. Preserve zero automatic height, negative tracking, system scaling and pixel-ceiled positive line heights. Check `wrap_anywhere()` against Compose emergency word breaks with finite and unlimited line counts. For `soft_wrap=true`, unlimited lines and unconstrained height, allow ordinary wrapping. With wrapping off, preserve hard breaks for Clip and Visible. Ellipsis then forces one displayed line. Check selection and accessibility before relaxing unsupported combinations.

**Verify** all 150 role attributes and family substitution. Check a six-character Latin or Hebrew run in a three-character width, grapheme clusters, explicit breaks, ellipsis and fractional display scales. `LayoutDefaults` remains metadata. Use Rune’s host accessibility scale by default. Android-specific parity requires host scale data and the `FontScaleConverterFactory` mapping from Compose `ui-unit` and `ui-text` 1.13.0-alpha03, including proportional line height above 1.05×. At 2×, Android headline-small becomes 36/48 while Rune’s linear scaling gives 48/64.

### 2. Correct touch geometry and measured layout

**Files** · [interaction/press.rs](src/interaction/press.rs), [layout.rs](src/layout.rs) and [shape.rs](src/shape.rs).

- Clarify `TouchTarget::transformed`. Bounds use `[left, top, right, bottom]`. The matrix maps window positions directly to the normalized local box and replaces the default translation. Convert Rune `[x, y, width, height]` rectangles before constructing targets. Check that `new([10,20,30,40], …)` agrees with a 20×20 target translated by `(−10,−20)` in the window-to-local map.
- Share the same direct-hit and expanded-hit ranking in `TouchPressAdapter::begin` and `arbitrate_touch_target`. Match Compose's `dx*dx + dy*dy` score in [NodeCoordinator][nodes] to avoid `hypot` rounding away near ties. Preserve direct hits, inclusive outer expansion edges and frontmost ties. Keep expanded press coordinates unclamped.
- `InteractiveComponentLayoutState::measure_px` retains the physical alignment lines. When parent constraints are supplied, compute the actual reservation, parent-visible clamped size and integer placement correction separately. Expose adjusted alignment offsets to callers doing manual placement. Update retained offsets only while attached and enforcing the minimum, as in [InteractiveComponentSize.kt][min-size].
- `OpticalCentering::offset_px` applies the measured calculation from [HorizontalCenterOptically.kt][optical]. Use raw logical corners in pixels before outline fitting. Multiply the difference between the mean start and end corners by `0.11`, clamp to `[-maxStart, maxEnd]`, round ties toward positive infinity and place relatively. The default limits are zero. The animated variant first clamps each corner to `[0, height/2]`. Avoid a second Rune offset animation.

**Verify** measured placement at density 1. A `23×58` child in a 48 dp reservation gives `48×58` and physical offsets `(13, 0)` in both directions. A width cap of 31 gives a correction of −8 and left line 5. A 20 dp start pair with square end corners and enough padding shifts content +2 px in LTR and −2 px in RTL. Exercise fractional density, disabled reservation, transformed overlap, rotation and ties.

### 3. Complete the reference motion path

**Files** · [motion.rs](src/motion.rs), [tween.rs](src/motion/tween.rs), [runtime.rs](src/motion/runtime.rs), [scalar.rs](src/motion/scalar.rs) and [value.rs](src/motion/value.rs).

- `MotionScheme::get` resolves all six [motion keys][motion-keys] against the active scheme. `MaterialEasing` uses the same control points as `motion::easing` for all ten [MotionTokens][curves] curves, including emphasized acceleration and deceleration. `LinearCubic` preserves the cubic solver’s rounding. `Linear` is the identity function.
- `TweenAnimation::raw_sample` follows zero-delay `FloatTweenSpec` for raw value and velocity, including the final one-millisecond difference. At zero duration return the target and incoming velocity. Keep the settled runtime state at rest. `ScalarMotion` samples both springs and finite Rune curve overrides for corner and focus geometry. Native tweens multiply elapsed time by the same `f32` reciprocal as Rune so step boundaries agree. Preserve `AnimatedValue`’s direct vector-velocity carry. Document that `Animatable<Color>` converts inherited velocity through `Color`, which can clamp and quantize it and cause different interruptions.
- Share validation of native curve controls, piecewise ordering, durations and spring values with the [ripple drawing adapter](src/interaction/ripple/draw.rs). Preserve valid overshoot. Sample the candidate trajectory at time zero before replacing the current phase. Reject nonfinite results without changing the active trajectory or live value.

**Verify** all ten curves at endpoints and fractional times, including `Standard(0.5) ≈ 0.8778342`. A 100 ms linear unit tween has a raw terminal velocity near 10 units/s. For `0 → 1`, initial velocity 0 and threshold `0.01`, expect spatial durations **328, 284, 452 ms** and effects durations **165, 107, 234 ms** in default, fast, slow order. These are test cases, never fixed spring durations. Check interruption, unchanged targets, vector completion, invalid input rollback, reduced motion, pause/resume and idle wakes.

### 4. Finish semantic shape motion and drawing

**Files** · [shape.rs](src/shape.rs), [animation.rs](src/shape/animation.rs), [material_shapes.rs](src/material_shapes.rs), [shape/mask.rs](src/shape/mask.rs) and the motion path from step 3.

1. **Resolve all 15 shape keys.** Follow [Shapes.fromToken][shape-keys] and preserve overridden `none`, `full`, cut and custom shapes. Complete the [edge helpers][shape-helpers] with bottom-only and configurable opposite corners. Keep the nine raw `CornerValue` constants separate from theme overrides. The internal 100% `CornerFull` size and the 50% circle default serve different uses. Standard rounded and cut shapes with all resolved corners zero must produce rectangles, including native clip eligibility. Always retain custom callbacks.
2. **[Shared corner animation][animated-shape].** Use `Shape::lerp` for direct interpolation and `AnimatedShape` for retained transitions. Retain a start shape, target, progress and velocity. Resolve raw logical corners at current bounds, interpolate compatible families, clamp negative extrapolation and then fit the outline. Treat a rectangle as zero corners of the compatible family. [Interpolatable.lerp][lerp] tries both directions. When neither supports interpolation, choose the source below `0.5` and the target from `0.5` onward. Mirror once, using logical corners for Rune elements and physical corners for standalone paint.
3. **Handle interruption.** Start settled at `p = 1`. Ignore equal targets. On reversal swap endpoints and use `1 − p` and `−v`. For a third target capture the current shape and restart from zero progress and velocity. Reject invalid dp and percentage targets before changing the trajectory. Combine ordinary dp and percentage interruptions into fixed-size coefficients per corner. Resolve custom sizes and size-dependent clamps at the final bounds. Cache the sampled shape for layout, clipping, drawing and optical centering. Support reference springs and valid finite curve overrides.
4. **Checked catalog conversion.** Use `Morph::try_new`, `Morph::try_as_cubics` and `CompositorClip::apply_to_pixels_at_scale` when handling external input. Reject contours with zero total length or unrepresentable geometry before morph matching can divide by zero or unwrap an empty list. Validate sampled coordinates while allowing finite overshoot. Convert to a Rune `Path` only at final size because Rune flattens it on construction. Validate nonzero fill area via `Area` and `FillRule::NonZero`. Supply the actual capture scale and verify both rounded dimensions instead of inferring scale from width alone.

**Verify** that `rounded(40) → rounded(0)` halfway in `100×40` gives 20 dp. `full → rounded(8)` halfway gives 14 dp there and 19 dp at `100×60`. Exercise mixed families at 0.49 and 0.50, asymmetric RTL, reversal and interruption. Compare all 35 polygons and 1,225 ordered morph pairs with `graphics-shapes:1.1.0` for cubic order, closure, endpoints, intermediate progress and overshoot. Include coincident vertices, a collinear mask and a `9×40` capture at 1.25× producing `11×50` pixels.

### 5. Share interaction identity and attach indication reliably

**Files** · [interaction.rs](src/interaction.rs), [binding.rs](src/interaction/binding.rs), [press.rs](src/interaction/press.rs), [ripple.rs](src/interaction/ripple.rs), [draw.rs](src/interaction/ripple/draw.rs) and [elevation/interaction.rs](src/elevation/interaction.rs).

1. **Recover a press batch.** `RippleState::poll_press_source` recovers missing starts before replaying the retained queue in order. Each new press ends the previous ripple. Only the newest press can sustain one, even if earlier contacts are still down. Direct and queued press terminals pair by source and ID. Each receiver advances independently after successful sampling and publication.
2. **Track paired identities.** `PressInteractionSource` emits all four kinds. `poll_interactions` returns ordered events and active starts. Give `AnimatedElevation::poll_interactions` a separate receiver. Follow [InteractionTracker][tracker] for active kinds and [MappedInteractionSource][mapped] for coordinate offsets. Preserve event order and pair each terminal with its own start. Keep active-kind flags separate from the newest eligible interaction used by a state layer or elevation transition. Retain identity across equal elevation targets, restore the previous eligible interaction on release and snap disabled elevation. The caller supplies elevation targets.
3. **Retain the indication binding.** `IndicationBinding::sync` ties [ripple attachment][attachment] to its source, factory and layout. Queue premeasurement presses and terminals until measurement. Factory changes preserve the mounted target’s hover and focus in start order. Replacement cancels held keys and drops buffered presses. Detaching or disabling ends all input owned by the binding. A color change on the same indication should update paint while preserving in-flight geometry and the current drag alpha. An explicit ripple color wins over local configuration, then content color supplies the fallback. A disabled local configuration suppresses indication.
4. **Use the available input events.** `IndicationBinding::bind_input` chains Rune hover, focus and key handlers. Pair centered keyboard presses per key, suppress repeats and cancel on focus loss or disposal. Allow the caller to suppress Rune's default ring when Material supplies focus visuals. Keep delayed touch, scroll handoff and release outside under the actual gesture owner's control.
5. **Complete shared drawing behavior.** Use Compose `Float` progress rounding for ripple alpha. Draw content, ripple, the latest eligible state layer and the optional focus ring in order. Draw known cut and oversized rounded ring outlines via `LiveShape` independently of descendant clipping. Follow the enabled [BorderRenderer policy][border-flag] for stroke rounding. Draw the inner stroke before the outer one. Use fast spatial entry and fast effects exit. Resolve [scrim][scrim] progress by clamping it and multiplying the specified or default color's packed alpha.

**Verify** by subscribing before eight quick taps and a ninth held press, all before polling. The 17 events overflow the 16-event queue. The ninth ripple must remain visible past 375 ms until its own terminal. Also check retry after a failed batch, premeasurement cancellation, source replacement, overlapping focus/hover/drag and disabled versus zero-opacity indications. A default press at 18,749,999 ns should pack alpha to `7/255`. Check a 10 dp cut focus ring at fractional density, a live color change during drag, interrupted elevation and default scrim alpha `41/255` at half progress.

### 6. Integrate the foundations in a consumer project

The [crate docs](src/lib.rs) describe the default setup. The demo overrides the color scheme and pressed alpha.

**Consumer setup**

1. Add `rune-expressive` to the app. For example, a sibling checkout can use `rune-expressive = { path = "../rune-expressive" }` in `[dependencies]`.
2. Use the same Rune Git URL and `rev` as [Cargo.toml](Cargo.toml) so public Rune types agree. Keep `default-features = false` and explicit required capabilities in this library (including `metal-wgsl-compiler` so lean Apple consumers with `metal-backend` can compile `stretch.wgsl`). The app selects its remaining platform features and fonts, or enables Rune's defaults.
3. No dependency patches are required. Rune now owns its windowing, accessibility, GPU and text implementations. Check for a single Rune source and revision with `cargo tree -i rune`.

**Current API example**

The following view type-checked against the pinned libraries. Call `init` once to retain the configuration and scope. `.color()` follows style application because that adapter sets a foreground.

```rust
use rune::{Cx, El, Provided};
use rune_expressive::{ColorScheme, MaterialExpressiveTheme as Theme, ThemeScope};

pub struct State {
    theme: Provided<Theme>,
    scope: ThemeScope,
}

pub fn init() -> State {
    State {
        theme: Provided::new(Theme::default()),
        scope: ThemeScope::new(),
    }
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    Theme::provide(&state.theme, &state.scope, cx, |cx| {
        let colors = cx.provided::<ColorScheme>().expect("theme provides colors");
        Theme::apply_body_large(cx, rune::text("Hello"))
            .expect("theme provides typography")
            .color(colors.on_surface)
    })
}
```

**Integration contracts for developers and agents**

- Place memoized content inside the providers. If a memo wraps the boundary, include the configuration identity in its inputs. Include captured values such as an elevated background when provider identities alone cannot reveal a change.
- For a retained `AnimatedValue`, call `sync_live` after applying reduced motion in the view, `animate_to_tx` in the handler and `poll_live` in the app poll hook. Bind `Live<T>` directly without `.smooth()`. Publication alone needs no rebuild. Use `MotionSpec::native_binding` for native curve bindings.
- Resolve geometry after measurement and on size or scale changes using `Cx::layout_size` or `on_layout_tx`. Handle initial absence explicitly. Keep the accessible target, visual clip and interaction origin independent.
- The [crate root](src/lib.rs) exports `MotionSpec`, `SpringSpec`, `MaterialShapes`, `RoundedPolygon` and `Morph`. Theme text helpers return `None` outside a theme. Layout helpers return `Err` for unsupported combinations or invalid metrics. See [agent guidance](AGENTS.md) for the retained state contracts.

**Earlier consumer check at the baseline.** A separate clean Cargo workspace resolved Rune at one source and revision with `cargo tree -i rune`. The documented view reported body-large metrics and foreground correctly. Runtime checks passed for a light-to-dark change, nested style override, inherited shapes, restored sibling values and a live animation reaching idle. This was a headless consumer/API check, not a GPU rendering comparison.

**Repeat** the check in an ordinary consuming app without `sources/`. Exercise the public setup after every export or dependency change. When using a [Rune CLI starter][rune-cli], align its generated Rune dependency with the library's source and revision. No root patch block is required.

## What still depends on Rune or the host

| Area | Boundary at the pinned revision |
| --- | --- |
| Drawing | Fill, clipping, shadow casting and hit testing are independent. Native rounded clips clamp at half the shorter side. Mixed radii quantize in 0.5 or 2 px increments and saturate at 254 px. `CompositorClip` masks pixels or CPU snapshots. Guaranteed live path clipping and matching shadows require host rendering. Shader fallback can draw unmasked content. Return explicit errors for unsupported geometry. The common ripple renderer differs from Android’s native `RippleDrawable`. |
| Input and layout | The host supplies visibility, layering and expanded candidates. `on_any_press` observes window-wide downs and cannot identify the eventual winner; use passive `on_pressing_change` for ownership changes, including release outside and scroll cancellation. A drag recognizer changes arbitration. Rune lacks Compose's automatic alignment-line propagation and parent measure policy. |
| Text rendering | Rune's text stack can differ from Android in font metrics, paragraph-wide fixed baselines, trimming, font padding, minimum-line reservation and mixed spans. Height-driven ellipsis needs an available height and line measurement. Keep unsupported combinations explicit. |
| Platform services | A host can supply a complete `ColorScheme`. Acquiring Android dynamic colors is outside the portable scope. Rune lacks Android system tonal resources, original wide-gamut color-space identity and per-element native selection handle tint. AndroidX precision-pointer sizing is disabled by default at this revision. |
| Motion | The public scaled `Tx` clock lacks a resume subscription. An unfinished animation keeps a wake during pause. Completed motion stops scheduling. Platform rounding can affect the spring duration estimator in extreme cases. |

## Verification and completion

The acceptance cases in this plan specify behavior. Follow [AGENTS.md](AGENTS.md): do not create, write or modify tests, fixtures, snapshots or benchmarks unless the user explicitly asks.

The Rune migration passed formatting, the locked offline library build, all 28 existing library tests, strict library and demo Clippy, strict rustdoc, the WebAssembly release build, the site build and `git diff --check`. The generated setup example type-checked with a temporary local override of the unpublished library Git dependency; the demo used the same override and a single pinned Rune revision. Browser checks covered GPU startup without warnings, pointer and keyboard activation, native vertical mouse dragging with click cancellation, and setup documentation at 360 and 1280 px in both themes. Read-only review checked focus reattachment, inline-link exclusion and press pairing. The suite exercises press pairing, touch arbitration, ripple timing, mask pixels, text layout and indicator behavior; it does not independently verify every keyboard lifecycle, theme identity, motion sample or catalog geometry. Native device rendering and cross-platform visual parity remain unverified.

Earlier external comparisons covered all 35 polygons, all 1,225 ordered morph pairs and reference spring trajectories. Those historical results support the existing algorithms. They do not verify the new work or guarantee pixel parity.

For independent parity review, use the pinned [AndroidX device tests][device-tests] and [host tests][host-tests] for expected behavior. Record upstream paths, versions, units and measured tolerances. Include disabled policies and invalid inputs.

Run the crate checks from the repository root. On a fresh checkout, run `cargo +1.99.1 build --lib` first to resolve the dependency cache and lockfile.

```sh
cargo +1.99.1 fmt -- --check
cargo +1.99.1 build --lib --locked --offline
cargo +1.99.1 test --lib --locked --offline
cargo +1.99.1 clippy --lib --locked --offline -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo +1.99.1 doc --lib --no-deps --locked --offline
git diff --check
```

Close the portable foundation work when the acceptance cases pass and a clean consumer can run the documented integration. Record any remaining host or renderer differences alongside the affected adapter. Device input, font layout and GPU rendering require separate comparisons before claiming visual parity.

[history]: https://github.com/shanthropic/rune-expressive/blob/032aac4e8538bd4cf4cd613e655383f64eec94b6/PLAN.md
[m3]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3
[tokens]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens
[theme]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialTheme.kt#L239-L266
[colors]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ColorScheme.kt#L1168-L1181
[catalog]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialShapes.kt
[springs]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ExpressiveMotionTokens.kt
[deps]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/build.gradle#L45-L59
[ripple]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3-ripple/src/commonMain/kotlin/androidx/compose/material3/ripple
[rune]: https://github.com/anomalyco/rune/tree/6e57ad774e94b3409cd24ba138678b43e7e9ff5a
[provided]: https://github.com/anomalyco/rune/blob/6e57ad774e94b3409cd24ba138678b43e7e9ff5a/crates/rune-el/src/runtime/cx/provided.rs
[js]: https://github.com/floor/material/tree/fb3661eede1011286667f4943f5fd3d8b812dd9e
[values]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialTheme.kt#L123-L190
[optical]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/HorizontalCenterOptically.kt#L42-L93
[device-tests]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/androidDeviceTest/kotlin/androidx/compose/material3
[host-tests]: https://github.com/androidx/androidx/tree/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/androidHostTest/kotlin/androidx/compose/material3
[curves]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MotionTokens.kt
[nodes]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/NodeCoordinator.kt#L1553-L1573
[shape-keys]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Shapes.kt#L440-L461
[shape-helpers]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Shapes.kt#L398-L434
[animated-shape]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/AnimatedShape.kt#L47-L151
[lerp]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/ui/ui-graphics/src/commonMain/kotlin/androidx/compose/ui/graphics/Interpolatable.kt#L71-L80
[type-keys]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Typography.kt#L704-L748
[text-resolution]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Text.kt#L104-L148
[tracker]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/InteractionTracker.kt#L46-L112
[mapped]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/MappedInteractionSource.kt#L30-L66
[attachment]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3-ripple/src/commonMain/kotlin/androidx/compose/material3/ripple/Ripple.kt#L226-L258
[scrim]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Scrim.kt#L50-L87
[motion-keys]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MotionScheme.kt#L269-L277
[border-flag]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3-ripple/src/commonMain/kotlin/androidx/compose/material3/ripple/ComposeMaterial3RippleFlags.kt#L40-L56
[min-size]: https://github.com/androidx/androidx/blob/eb1a68925b0b9759246783c594a7533e600dbc8c/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/InteractiveComponentSize.kt#L98-L166
[rune-cli]: https://github.com/anomalyco/rune/blob/6e57ad774e94b3409cd24ba138678b43e7e9ff5a/crates/rune-cli
