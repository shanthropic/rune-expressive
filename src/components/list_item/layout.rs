// Copyright 2022, 2025 The Android Open Source Project
// SPDX-License-Identifier: Apache-2.0

//! The five decorated slots and measurement policy of InteractiveListItemLayout.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use rune::{Color, Cx, El, GridTrack, Provided, Spring, col, el};

use super::{ListItemDefaults as Defaults, ListItemVerticalAlignment, Slot};
use crate::interaction::RippleError;
use crate::layout::MinimumInteractiveComponentSize;
use crate::theme::{TextStyleScope, ThemeValues, retained_value};
use crate::typography::TypographyRole;

const SUPPORT: &str = "material-list-supporting";

pub(super) struct Layout {
    pub key: String,
    scopes: [TextStyleScope; 5],
    sides: [RefCell<Option<Provided<MinimumInteractiveComponentSize>>>; 2],
}

impl Default for Layout {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            key: format!("material-list-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            scopes: Default::default(),
            sides: Default::default(),
        }
    }
}

impl Layout {
    pub fn minimum_height<S: 'static>(
        &self,
        cx: &Cx<S>,
        overline: bool,
        supporting: bool,
        multiline: Option<bool>,
    ) -> f32 {
        match (overline, supporting) {
            (false, false) => Defaults::ONE_LINE_MIN_HEIGHT_DP,
            (true, true) => Defaults::THREE_LINE_MIN_HEIGHT_DP,
            (true, false) => Defaults::TWO_LINE_MIN_HEIGHT_DP,
            (false, true) => {
                // Compose uses first/last baselines during measurement. Rune has
                // no baseline query on arbitrary slot trees, so use the intrinsic
                // height heuristic when the caller doesn't supply the answer.
                let multiline = multiline.unwrap_or_else(|| {
                    let scale = cx.env().scale;
                    let threshold = (30.0 * cx.system_text_scale() * scale).round();
                    cx.layout_in_with(&self.key, SUPPORT, |rect| rect[3])
                        .is_some_and(|h| (h * scale).round() > threshold)
                });
                if multiline {
                    Defaults::THREE_LINE_MIN_HEIGHT_DP
                } else {
                    Defaults::TWO_LINE_MIN_HEIGHT_DP
                }
            }
        }
    }

    pub fn slots<S: 'static>(
        &self,
        cx: &mut Cx<S>,
        slots: [Option<Slot<'_, S>>; 5],
        colors: [Color; 6],
        padding: [f32; 4],
        alignment: ListItemVerticalAlignment,
        actions: [bool; 2],
    ) -> Result<El, RippleError> {
        use TypographyRole::*;
        let theme = ThemeValues::current(cx);
        let minimum = MinimumInteractiveComponentSize::current(cx);
        let roles = [BodyLarge, TitleMedium, LabelSmall, LabelSmall, BodyMedium];
        let mut slots = slots.into_iter().enumerate().map(|(i, slot)| {
            slot.map(|build| {
                let style = theme.text_style(roles[i]).as_override();
                self.scopes[i].provide_content_color(cx, colors[i + 1], style, |cx| {
                    if i == 1 || i == 2 {
                        let outer = if i == 1 { padding[0] } else { padding[2] };
                        let reduced = Defaults::reduced_slot_min_size(minimum, outer);
                        cx.provide(&retained_value(&self.sides[i - 1], reduced), build)
                    } else {
                        build(cx)
                    }
                })
            })
        });
        let mut next = || slots.next().flatten().transpose();
        let content = next()?.expect("the main list slot is required");
        let leading = next()?;
        let trailing = next()?;
        let overline = next()?;
        let supporting = next()?;
        let mut text = col().min_w(0.0).items_stretch();
        if let Some(overline) = overline {
            text = text.child(overline);
        }
        text = text.child(content);
        if let Some(supporting) = supporting {
            // Keep caller keys intact. Read only height, never scroll position.
            text = text.child(col().key(SUPPORT).items_stretch().child(supporting));
        }

        let [start, top, end, bottom] = padding;
        let edge = GridTrack::minmax(GridTrack::fixed(0.0), GridTrack::max_content());
        let tracks = [edge, GridTrack::new(0.0, 1.0), edge];
        let tracks = &tracks[usize::from(leading.is_none())..2 + usize::from(trailing.is_some())];
        let grid = el()
            .key(&self.key)
            .motion(Spring::NONE)
            .grid_columns(tracks)
            .min_w(0.0)
            .pl(start)
            .pt(top)
            .pr(end)
            .pb(bottom)
            .gap(Defaults::INTERNAL_SPACING_DP);
        let mut grid = match alignment {
            ListItemVerticalAlignment::Top => grid.items_start(),
            ListItemVerticalAlignment::Center => grid.items_center(),
            ListItemVerticalAlignment::Bottom => grid.items_end(),
        };
        // With sibling actions only decorative content passes through to the
        // primary target underneath. Keep caller-provided action keys intact.
        let separate = actions.contains(&true);
        let side = |child: El, action: bool| {
            if action {
                child.focus_group_item(false)
            } else if separate {
                child.inert()
            } else {
                child
            }
        };
        if let Some(leading) = leading {
            grid = grid.child(side(leading, actions[0]));
        }
        if separate {
            text = text.key(format!("{}-label", self.key)).inert();
        }
        grid = grid.child(text);
        if let Some(trailing) = trailing {
            grid = grid.child(side(trailing, actions[1]));
        }
        Ok(grid)
    }
}
