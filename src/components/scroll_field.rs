// Copyright 2026 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! Expressive scroll fields from AndroidX Material3 1.6.0-alpha03, `ScrollField.kt`
//! at `eb1a68925b0b9759246783c594a7533e600dbc8c`.
//!
//! Retain one [`ScrollFieldState`] per field and return its [`ScrollFieldState::poll`]
//! result from the app poll hook. Rune has no center-snapping vertical pager, so
//! only intersecting slots are built and the field owns vertical drags. Rune's
//! gesture slop and velocity estimator apply; a parent scroll view cannot consume
//! residual fling velocity. Keep the target free of scale transforms. The default
//! width is the 100 dp two-digit sample width. Supply localized digits or units
//! with [`ScrollField::format`] and [`ScrollField::field_accessibility_description`].

mod fling;
mod state;

pub use fling::ScrollFieldFlingBehavior;
pub use state::ScrollFieldState;
pub use state::remember_scroll_field_state;

use rune::{Color, Cx, El, LineHeightMode, Spring, Transition, el};

use crate::color::{ColorScheme, material_copy_alpha};
use crate::interaction::{DISABLED_CONTENT_OPACITY, RippleError};
use crate::motion::{MaterialValue, MotionRole, MotionSpec, SpringSpec};
use crate::shape::CornerBasedShape;
use crate::theme::ThemeValues;
use crate::typography::Typography;

const PAGE_COUNT: i32 = 100_000;
const LAST_PAGE: i32 = PAGE_COUNT - 1;

/// Container and item colors, including the disabled selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollFieldColors {
    pub container: Color,
    pub content: Color,
    pub selected_content: Color,
    pub disabled_container: Color,
    pub disabled_content: Color,
    pub disabled_selected_content: Color,
}

impl ScrollFieldColors {
    /// Returns the container, ordinary text and selected text, in that order.
    pub fn resolve(self, enabled: bool) -> [Color; 3] {
        if enabled {
            [self.container, self.content, self.selected_content]
        } else {
            [
                self.disabled_container,
                self.disabled_content,
                self.disabled_selected_content,
            ]
        }
    }
}

/// Fixed geometry and defaults for [`ScrollField`].
pub struct ScrollFieldDefaults;

impl ScrollFieldDefaults {
    pub const DEFAULT_WIDTH_DP: f32 = 100.0;
    pub const SCROLL_FIELD_HEIGHT_DP: f32 = 120.0;
    pub const ITEM_HEIGHT_DP: f32 = 52.0;
    pub const SHAPE: CornerBasedShape = CornerBasedShape::rounded(16.0);
    pub const OVERSHOOT_SELECTION_ANIMATION_SPEC: MotionSpec = MotionSpec::Spring(SpringSpec {
        stiffness: 400.0,
        damping_ratio: 0.4,
    });

    pub fn colors(scheme: &ColorScheme) -> ScrollFieldColors {
        let disabled = |color| material_copy_alpha(color, DISABLED_CONTENT_OPACITY);
        ScrollFieldColors {
            container: scheme.surface_container_lowest,
            content: scheme.outline,
            selected_content: scheme.on_surface,
            disabled_container: disabled(scheme.surface_container_lowest),
            disabled_content: disabled(scheme.on_surface),
            disabled_selected_content: disabled(scheme.on_surface),
        }
    }

    pub fn selection_animation_spec(theme: &ThemeValues) -> MotionSpec {
        theme.motion(MotionRole::FastSpatial)
    }

    /// The cap applies to the fling after release, independently of drag distance.
    /// Panics for a zero cap.
    pub fn fling_behavior(max_fling_items: usize) -> ScrollFieldFlingBehavior {
        ScrollFieldFlingBehavior::new(max_fling_items)
    }
}

type FieldContent<'a> = dyn Fn(usize, bool, bool, f32) -> El + 'a;

/// A single focusable wheel. Include the available range in its name when it
/// would otherwise be unclear: the accessibility range counts virtual pages.
pub struct ScrollField<'a> {
    description: Option<String>,
    size: [f32; 2],
    item_height: f32,
    enabled: bool,
    colors: Option<ScrollFieldColors>,
    selection: Option<MotionSpec>,
    fling: ScrollFieldFlingBehavior,
    format: Option<Box<dyn Fn(usize) -> String + 'a>>,
    describe: Option<Box<dyn Fn(usize) -> String + 'a>>,
    field: Option<Box<FieldContent<'a>>>,
}

impl<'a> ScrollField<'a> {
    /// Pass an empty string only when another element supplies the name.
    pub fn new(content_description: impl Into<String>) -> Self {
        let description = content_description.into();
        Self {
            description: (!description.trim().is_empty()).then_some(description),
            size: [
                ScrollFieldDefaults::DEFAULT_WIDTH_DP,
                ScrollFieldDefaults::SCROLL_FIELD_HEIGHT_DP,
            ],
            item_height: ScrollFieldDefaults::ITEM_HEIGHT_DP,
            enabled: true,
            colors: None,
            selection: None,
            fling: ScrollFieldFlingBehavior::default(),
            format: None,
            describe: None,
            field: None,
        }
    }

    /// Viewport in dp. Taller viewports reveal more items at the same spacing.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }

    /// Center-to-center spacing, in dp. Uncontained time fields use 60 dp.
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn colors(mut self, colors: ScrollFieldColors) -> Self {
        self.colors = Some(colors);
        self
    }

    pub fn selection_animation_spec(mut self, spec: impl Into<MotionSpec>) -> Self {
        self.selection = Some(spec.into());
        self
    }

    pub fn fling_behavior(mut self, behavior: ScrollFieldFlingBehavior) -> Self {
        self.fling = behavior;
        self
    }

    /// Format the animated text and, unless overridden, the announced option.
    /// The default shows at least two digits and announces the unpadded index.
    pub fn format(mut self, format: impl Fn(usize) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Describe the destination of a scroll even while intermediate items pass.
    pub fn field_accessibility_description(
        mut self,
        describe: impl Fn(usize) -> String + 'a,
    ) -> Self {
        self.describe = Some(Box::new(describe));
        self
    }

    /// Replace the animated label with centered, decorative content. Arguments
    /// are `(index, selected, enabled)`. Supply a matching spoken description.
    pub fn field(self, field: impl Fn(usize, bool, bool) -> El + 'a) -> Self {
        self.field_with_selection(move |index, selected, enabled, _| {
            field(index, selected, enabled)
        })
    }

    /// Like [`Self::field`], with the animated selection fraction as the fourth
    /// argument. It can overshoot 0..=1. Clamp before using it for opacity.
    pub fn field_with_selection(
        mut self,
        field: impl Fn(usize, bool, bool, f32) -> El + 'a,
    ) -> Self {
        self.field = Some(Box::new(field));
        self
    }

    pub fn view<S: 'static>(self, cx: &Cx<S>, state: &ScrollFieldState) -> Result<El, RippleError> {
        use ScrollFieldDefaults as D;
        let theme = ThemeValues::current(cx);
        let [container, start, end] = self
            .colors
            .unwrap_or_else(|| D::colors(&theme.color_scheme))
            .resolve(self.enabled);
        if [container, start, end]
            .iter()
            .any(|c| ![c.r, c.g, c.b, c.a].into_iter().all(f32::is_finite))
        {
            return Err(RippleError::InvalidColor);
        }
        let config = state::Config::new(cx, &self, &theme)?;
        let [w, h] = self.size;
        let corners = D::SHAPE
            .rune_element_corners(self.size)
            .map_err(RippleError::Shape)?;
        let pager = state.prepare(config);
        let target = pager.target;
        let option = state.option(target);
        let value = self
            .describe
            .as_ref()
            .or(self.format.as_ref())
            .map_or_else(|| option.to_string(), |f| f(option));
        let mut root = el()
            .size(w, h)
            .motion(Spring::NONE)
            .corners(corners)
            .role("spinbutton")
            .focusable(self.enabled)
            .disabled(!self.enabled)
            .range_value(f64::from(target), 0.0, f64::from(LAST_PAGE))
            .range_step(1.0)
            .a11y_value(value);
        if let Some(description) = self.description {
            root = root.label(description);
        }
        let mut visual = el()
            .size(w, h)
            .motion(Spring::NONE)
            .fill(container)
            .corners(corners)
            .clip_corners(corners)
            .inert()
            .a11y_hidden();
        for page in pager.visible(config) {
            let selected = page == pager.current();
            let index = state.option(page);
            let fraction = state.selection_fraction(page, selected, config.reduced);
            let item = if let Some(field) = &self.field {
                field(index, selected, self.enabled, fraction)
            } else {
                let label = self
                    .format
                    .as_ref()
                    .map_or_else(|| format!("{index:02}"), |f| f(index));
                animated_text(cx, &theme.typography, label, fraction, start, end)?
            };
            // Only the viewport clips. The selected line is taller than its slot.
            visual = visual.child(
                el().absolute(0.0, pager.slot_top(page, config))
                    .size(w, config.pitch())
                    .center()
                    .motion(Spring::NONE)
                    .transition(Transition::none())
                    .child(item.motion(Spring::NONE)),
            );
        }
        state.attach(cx, root, visual, pager, config, self.size)
    }
}

fn animated_text<S: 'static>(
    cx: &Cx<S>,
    typography: &Typography,
    label: String,
    fraction: f32,
    start: Color,
    end: Color,
) -> Result<El, RippleError> {
    let a = typography.display_medium.font;
    let b = typography.display_large_emphasized.font;
    let t = fraction.max(0.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let mut font = if t < 0.5 { a } else { b };
    font.size = mix(a.size, b.size);
    font.weight = mix(a.weight, b.weight).round().clamp(1.0, 1000.0);
    font.tracking = mix(a.tracking, b.tracking);
    font.line_height = mix(a.line_height, b.line_height);
    let font = crate::typography::TextStyleOverride::default()
        .resolve_scaled_font(font, cx.system_text_scale(), cx.env().scale)
        .map_err(|_| RippleError::UnrepresentableSample)?;
    let from = start.to_vector();
    let to = end.to_vector();
    let color = Color::from_vector(std::array::from_fn(|i| {
        from[i] + (to[i] - from[i]) * t.min(1.0)
    }));
    Ok(rune::text(label)
        .font(font)
        .h(font.line_px())
        .line_height_mode(LineHeightMode::Absolute)
        .color(color)
        .nowrap())
}
