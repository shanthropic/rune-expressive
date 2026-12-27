# Wavy progress

Show how far a task has advanced with a linear or circular wave and a remaining track.

## Example

Retain `transfer: LinearWavyProgressIndicator` and `scan: CircularWavyProgressIndicator` in app state, initialized with their `new()` constructors. Build each task in its own themed view helper, returning an element and handling its error:

```rust
// A known fraction of the transfer has completed.
state.transfer.view(cx, state.progress)?.label("Upload files")

// A separate task has no measurable total yet.
state.scan.view(cx, f32::NAN)?.label("Scan workspace")
```

Finite progress clamps to `0.0..=1.0`. Non-finite values select indeterminate operation. Use the [`CircularWavyProgressIndicator` API](/api/rune_expressive/components/wavy_progress/struct.CircularWavyProgressIndicator.html) for a compact alternative to the linear form.

## Defaults

The linear indicator is 240 × 10 dp. Its wavelength is 40 dp for determinate progress and 20 dp for indeterminate progress, with a 4 dp stroke, a 4 dp active-to-track gap and a 4 dp stop marker. The circular indicator is 48 × 48 dp, with a 15 dp wavelength, a 4 dp stroke and a 4 dp gap. Active strokes use `primary`; tracks use `secondaryContainer`.

The default amplitude target is zero at or below 10% and at or above 95%, and one between those thresholds. Indeterminate operation targets one. These are animation targets, not instructions to switch the path abruptly.

Custom active and track strokes require finite, positive widths. Zero-width hairlines are unsupported and return a geometry error rather than disappearing silently.

## Retained motion

Poll every retained controller from the [app poll hook](/get-started/#src-main-rs). Evaluate both calls before combining their rebuild flags:

```rust
poll: Some(|state, _, tx| {
    let transfer = state.transfer.poll(tx).expect("transfer motion");
    let scan = state.scan.poll(tx).expect("scan motion");
    transfer || scan
}),
```

Live drawing can update while `poll` returns `false`; do not force a view rebuild for each animation frame. Call `clear()` on the corresponding controller when removing it. Keep controllers across task updates. Both indicators pause while the window is hidden and synchronize reduced motion on each view build.

When linear progress becomes measurable, the indicator lets the moving strokes finish before showing the measured value. It includes the second stroke only if that stroke has started by the next animation frame.

Circular layout errors retain the previous drawing and are reported by `poll`. Handle the error without removing the controller if the layout may recover. Recovery retries back off to once per second; very small live resizes can therefore take up to a second to resume motion.

## Accessibility and web preview

The returned progress bar has range semantics but no default accessible name. Set `.label("Upload files")` on the returned element; nearby visible text alone does not associate a name. Keep a task description visible and show a textual percentage when useful. Keep success, cancellation and errors in the surrounding task UI. An indeterminate indicator should describe ongoing work without inventing a percentage.

The guide and catalog use stationary, decorative HTML/SVG illustrations derived from public default dimensions. They require neither JavaScript nor WebGPU and do not implement progress timing or motion. The playground runs the retained Rune components.
