// Copyright 2021 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Rendering shared by text, icon, split and grouped button actions.

use rune::{Color, Cx, El, Live, ScrollSpec, Spring, TxHandler, el};

use super::{ButtonDefaults, ButtonElevation, ButtonInteractions, ButtonShapes};
use crate::color::{ColorScheme, ContentColor, material_copy_alpha};
use crate::components::icon_button::IconButtonStyle;
use crate::elevation::{AbsoluteTonalElevation, apply_tonal_elevation};
use crate::interaction::{Indication, ResolvedRipple, RippleError, RippleParameters, StateLayer};
use crate::shape::{CornerSize, CornerTreatment, LayoutDirection, OpticalCentering, Shape};
use crate::theme::surface_border;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonSizing {
    Intrinsic,
    ExactWidth,
    Stacked { exact_width: bool },
    Icon,
    IconToggle(IconButtonStyle),
    Split,
}

impl ButtonSizing {
    pub(super) fn exact_width(self) -> bool {
        matches!(
            self,
            Self::ExactWidth
                | Self::Icon
                | Self::IconToggle(_)
                | Self::Stacked { exact_width: true }
        )
    }

    /// The next target wins the overlap. Move the face up by half that
    /// distance, leaving the hit boundary halfway through the visual gap.
    pub(in crate::components) fn center_offset_y(self) -> f32 {
        if matches!(self, Self::Stacked { .. }) {
            crate::components::button_group::ButtonGroupDefaults::VERTICAL_SPACE_BETWEEN_DP * 0.5
        } else {
            0.0
        }
    }
}

/// Rune's inherited element direction is only resolved after the build. Physical
/// paints and offsets need the same value before layout.
pub(crate) fn button_direction<S: 'static>(cx: &Cx<S>) -> LayoutDirection {
    cx.provided::<LayoutDirection>()
        .map_or(LayoutDirection::Ltr, |dir| *dir)
}

pub(crate) struct ButtonFace {
    pub enabled: bool,
    pub colors: (Color, Color),
    pub shapes: ButtonShapes,
    pub elevation: ButtonElevation,
    pub border: Option<(f32, Color)>,
    pub size: [f32; 2],
    pub direction: LayoutDirection,
    pub optical: Option<OpticalCentering>,
    pub checked: Option<bool>,
    pub sizing: ButtonSizing,
}

impl ButtonFace {
    pub(super) fn resolve_ripple<S: 'static>(
        &self,
        cx: &Cx<S>,
        scheme: &ColorScheme,
    ) -> Option<ResolvedRipple> {
        // IconToggleButton installs its own ripple. The standard Box provides
        // the icon tint only to its child; the other styles use a Surface.
        if let ButtonSizing::IconToggle(style) = self.sizing {
            let content = if style == IconButtonStyle::Standard {
                ContentColor::current(cx)
            } else {
                self.colors.1
            };
            return RippleParameters::default().resolve_in(cx, content, scheme);
        }
        match Indication::current(cx).unwrap_or_default() {
            Indication::None => None,
            Indication::Ripple(params) => params.resolve_in(cx, self.colors.1, scheme),
        }
    }

    /// `target` carries activation and minimum size. `visual` carries content
    /// sizing and padding. The shadow caster must stay outside the content clip.
    pub fn view<S: 'static>(
        self,
        cx: &Cx<S>,
        interactions: Option<&ButtonInteractions>,
        target: El,
        visual: El,
        content: El,
    ) -> Result<El, RippleError> {
        let size = interactions.map_or(self.size, |state| {
            state.visual_size(self.size, self.sizing.exact_width())
        });
        let scale = match cx.env().scale {
            scale if scale.is_finite() && scale > 0.0 && scale.recip().is_finite() => scale,
            _ if interactions.is_none() => 1.0,
            _ => return Err(RippleError::InvalidScale),
        };
        let border =
            surface_border(self.border, size, scale).map_err(|_| RippleError::InvalidSize)?;
        let hover = self.enabled && interactions.is_none();
        let hover_layer = if hover {
            self.resolve_ripple(cx, &crate::theme::ThemeValues::current(cx).color_scheme)
                .and_then(|resolved| resolved.hovered_alpha.map(|alpha| (resolved.color, alpha)))
        } else {
            None
        };
        let (shape, elevation) = if let Some(state) = interactions {
            (state.prepare(cx, &self)?, state.elevation_dp())
        } else {
            (
                self.shapes.shape,
                self.elevation.target(self.enabled, false, false, false),
            )
        };
        let (container, foreground) = self.colors;
        let background = if self.sizing == ButtonSizing::IconToggle(IconButtonStyle::Standard) {
            container
        } else {
            apply_tonal_elevation(cx, container, AbsoluteTonalElevation::current(cx))
        };
        let toggle = self.checked.is_some() && self.sizing != ButtonSizing::Split;
        let mut target = target
            .role(if toggle { "checkbox" } else { "button" })
            .disabled(!self.enabled)
            .focusable(self.enabled)
            .keyboard_focus_only()
            .press_on_return()
            .press_on_space_release()
            .motion(Spring::NONE)
            .center();
        if !self.enabled {
            // Disabled controls still consume the primary hit so an underlying
            // action cannot receive the same pointer sequence.
            target = target.hit();
            if toggle {
                // Rune only counts .hit() alone as a primary target for the
                // button role. A passive hover handler blocks click-through
                // on disabled checkboxes without advertising an activation.
                target = target.on_hover_handler(TxHandler::any(|tx| tx.live_only()));
            }
        }
        if let Some(checked) = self.checked {
            target = target.checked(checked);
        }
        // Rune rows default to zero flex shrink. Pass the available width through
        // both the shadow caster and the clip so the label can reflow.
        let (visual, outer) = if self.sizing.exact_width() {
            (visual, el())
        } else {
            (visual.shrink(), el().shrink())
        };
        let inner = visual.center().motion(Spring::NONE);
        let corners = match shape.rune_element_corners(size) {
            Ok(corners) => corners,
            Err(error) if interactions.is_some() => return Err(RippleError::Shape(error)),
            Err(_) => {
                // The infallible compact view can still paint non-native paths.
                // A path fill does not provide clipping or a matching shadow caster.
                let fill = inner.shape_with(move |[w, h], _| {
                    shape
                        .try_to_rune([0.0, 0.0, w, h], self.direction, background)
                        .unwrap_or_default()
                });
                return Ok(target.child(fill.child(content.inert())));
            }
        };
        let corners = if interactions.is_none() {
            dynamic_full_corners(&shape, size, corners)
        } else {
            corners
        };
        let inner = inner.corners(corners).clip_corners(corners);
        let mut inner = if let Some(optical) = self.optical {
            // Split buttons always use the animated shape's half-height clamp,
            // even at rest and with reduced motion enabled.
            let px = optical
                .offset_px(&shape, size, scale, self.direction, true)
                .map_err(RippleError::Shape)?;
            let shift = px as f32 / scale;
            let wrapper = el()
                .motion(Spring::NONE)
                .shrink()
                .justify_center()
                .child(content)
                .inert();
            if interactions.is_some() {
                inner.child(wrapper.offset(shift, 0.0))
            } else {
                let offset = Live::new([shift, 0.0]);
                inner
                    .child(wrapper.live_offset(&offset))
                    .child(optical_probe(offset, optical, shape, scale))
            }
        } else {
            inner.child(content.inert())
        };
        let mut outer = outer
            .motion(Spring::NONE)
            .center()
            .corners(corners)
            .fill(background);
        if elevation > 0.0 {
            // Android delegates the shadow to the platform. Use Rune's CSS blur
            // radius (twice sigma) as a soft approximation of that distance.
            outer = outer.shadow(
                elevation,
                2.0 * elevation,
                material_copy_alpha(Color::BLACK, 0.24),
            );
        }
        if let Some(state) = interactions {
            inner = state.observe_size(inner);
            target = state.attach::<S>(target, self.enabled);
        } else if let Some((color, alpha)) = hover_layer {
            outer = outer.group_fill(material_state_layer(background, color, alpha));
        }
        let layer = || {
            let edge = Some(0.0);
            el().pin(edge, edge, edge, edge)
                .motion(Spring::NONE)
                .corners(corners)
                .a11y_hidden()
        };
        outer = outer.child(inner);
        let outline = interactions.and_then(ButtonInteractions::outline);
        let border = if let Some((width, ink)) = outline {
            (width > 0.0).then(|| layer().border(width, ink.get()).live_border(&ink))
        } else {
            border.map(|(width, color)| layer().border(width, color))
        };
        if let Some(state) = interactions {
            outer = outer.child(state.overlay_with_border(border)?);
        } else if let Some(border) = border {
            outer = outer.child(border);
        }
        if self.sizing == ButtonSizing::Split && self.checked == Some(true) {
            // SplitButtonDefaults.TrailingButton draws the state layer last.
            let tint =
                material_copy_alpha(foreground, foreground.a * StateLayer::Pressed.opacity());
            outer = outer.child(layer().fill(tint));
        }
        if self.sizing == ButtonSizing::Split {
            // The row stretches both faces to its tallest content. A centered
            // hit area can then extend into the parent reservation without
            // increasing the measured height of either visual.
            let target = target
                .pin(Some(0.0), None, Some(0.0), None)
                .self_center()
                .w_full()
                .h_full()
                .min_h(ButtonDefaults::minimum_interactive_size_dp());
            let mut segment = el().motion(Spring::NONE).items_stretch();
            if hover {
                segment = segment.hover_group_pointer();
            }
            Ok(segment.child(outer).child(target))
        } else {
            if hover {
                target = target.hover_group_pointer();
            }
            Ok(target.child(outer))
        }
    }
}

// Rune's on_layout_any skips a rebuilt handler at unchanged bounds. A viewport
// reports its size to each new handler and on resize before paint, in time for
// live_offset. Keep it empty, out of flow and separate from the content so it
// measures the stretched face without affecting wrapping, scrolling or input.
fn optical_probe(
    offset: Live<[f32; 2]>,
    optical: OpticalCentering,
    shape: Shape,
    scale: f32,
) -> El {
    let edge = Some(0.0);
    el().pin(edge, edge, edge, edge)
        .inert()
        .a11y_hidden()
        .no_scroll_anchor()
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |at| {
            let direction = if at.direction.is_rtl() {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            if let Ok(px) = optical.offset_px(&shape, at.viewport, scale, direction, true) {
                offset.set([px as f32 / scale, 0.0]);
            }
        })
}

/// Full/capsule corners are intentionally passed larger than the estimated
/// bounds. Rune clamps native radii to half the final short edge at paint and
/// clip time, so text reflow and accessibility scaling retain capsule ends.
fn dynamic_full_corners(shape: &Shape, size: [f32; 2], corners: [f32; 4]) -> [f32; 4] {
    let Shape::CornerBased(definition) = shape else {
        return corners;
    };
    if definition.treatment != CornerTreatment::Rounded {
        return corners;
    }
    let mut result = corners;
    for [top, bottom] in [[0, 3], [1, 2]] {
        if let [CornerSize::Percent(a), CornerSize::Percent(b)] =
            [&definition.corners[top], &definition.corners[bottom]]
            && a == b
            && *a >= 50.0
        {
            // Equal percentages at either end resolve to a shared semicircle.
            result[top] = size[0].max(size[1]);
            result[bottom] = result[top];
        }
    }
    result
}

fn material_state_layer(container: Color, content: Color, opacity: f32) -> Color {
    let foreground = material_copy_alpha(content, opacity);
    let alpha = foreground.a + container.a * (1.0 - foreground.a);
    if alpha == 0.0 {
        return Color::TRANSPARENT;
    }
    let over = |front: f32, back: f32| {
        (front * foreground.a + back * container.a * (1.0 - foreground.a)) / alpha
    };
    Color {
        r: over(foreground.r, container.r),
        g: over(foreground.g, container.g),
        b: over(foreground.b, container.b),
        a: alpha,
    }
}
