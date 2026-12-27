# Loading indicators

Use a changing shape to show that work is underway, with an optional container for separation.

## Example

Retain `loading: LoadingIndicator` in app state, initialized with `LoadingIndicator::new()`. Keep progress separately so task updates do not recreate the controller. Inside a themed view helper, return the element and handle its error:

```rust
state.loading.view(cx, state.progress)?.label("Prepare workspace")
```

Use a finite fraction for determinate work. Values outside `0.0..=1.0` clamp to that range; `f32::NAN` or another non-finite value selects indeterminate loading. Determinate loading changes shape rather than drawing a filled track; use [wavy progress](/components/wavy-progress/) when the amount completed needs a visible track.

## Variants and defaults

`LoadingIndicator::new()` reserves 48 × 48 dp with a 38 dp active shape in the theme's `primary` color. [`ContainedLoadingIndicator::new()`](/api/rune_expressive/components/loading_indicator/struct.ContainedLoadingIndicator.html) adds a `primaryContainer` background and uses `onPrimaryContainer` for the active shape. Both accept the same `view(cx, progress)` input.

## Retained motion

Poll the retained controller from the [app poll hook](/get-started/#src-main-rs), propagating the returned rebuild flag rather than requesting a rebuild every frame:

```rust
poll: Some(|state, _, tx| {
    state.loading.poll(tx).expect("loading motion")
}),
```

`poll` can update live drawing and return `false`; that does not mean the indicator has stopped. Let its controller schedule motion. Call `state.loading.clear()` when removing it, and retain a separate controller for each visible indicator. The contained variant follows the same lifecycle. Reduced-motion settings are synchronized during view builds.

Indeterminate loading combines spring-driven morphs with continuous rotation. Both pause while the window is hidden and resume from the last frame. A delayed frame does not skip unseen shapes.

For a custom sequence, pass at least two polygons to `.polygons(...)`. Rebuilding the same ordered sequence on a retained controller preserves the current morph. Changing the shapes or their order starts a new cycle.

## Accessibility and web preview

The returned element is a progress bar without a default accessible name. Set `.label("Prepare workspace")` on it; nearby visible text alone does not associate a name. Keep a short task description visible, keep completion and failure messages in the surrounding UI, and do not make the indicator an action. Unknown progress must not be announced as zero percent.

The guide and catalog use decorative, stationary HTML/SVG illustrations. They need neither JavaScript nor WebGPU. Their dimensions and colors map to the public defaults; they do not reproduce the controller's shape transitions or run a separate animation engine. Open the playground for the Rune-rendered component.
