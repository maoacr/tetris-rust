//! The handful of building blocks every screen is made of.
//!
//! Nothing here draws a box around a group of things. Structure comes from
//! type, weight and spacing, so the content sits straight on the glass and the
//! board is the only framed thing in the game.
//!
//! Each widget takes an element id, because GPUI only exposes accessibility
//! roles on identified elements: a role is a promise that assistive technology
//! can come back to the same node next frame, and that needs a stable identity.

use gpui::{AnyElement, Div, ElementId, Hsla, Role, SharedString, Stateful, div, prelude::*, px};
use tetris_core::persistence::settings::Opacity;

use crate::ui::metrics::Metrics;
use crate::ui::theme::Theme;

/// Width of a slider's track.
///
/// Dragging maps the pointer's travel across this distance onto the full range,
/// so the figure is shared between the widget and the handler that moves it.
pub const SLIDER_TRACK_WIDTH: f32 = 188.0;

/// A quiet label above a reading or a group.
pub fn caption(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(theme.text_muted)
        .child(text.into())
}

/// A labelled reading, such as the score or the level.
///
/// The label and the value are joined into one accessible name so a screen
/// reader says "Puntaje: 1200" instead of reading two stray fragments.
pub fn statistic(
    theme: &Theme,
    metrics: &Metrics,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    let value = value.into();

    div()
        .id(id)
        .role(Role::Group)
        .aria_label(format!("{label}: {value}"))
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(theme.text_muted).child(label))
        .child(
            div()
                .text_size(metrics.reading_size)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(value),
        )
}

/// A keyboard-operable control.
///
/// Unselected it is just a line of text; only the selection is drawn, and it is
/// drawn with fill, outline and weight at once so it never depends on colour
/// alone. Returned unwired: only the caller knows what the control does.
pub fn control(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_selected: bool,
) -> Stateful<Div> {
    let label = label.into();

    div()
        .id(id)
        .role(Role::MenuItem)
        .aria_label(label.clone())
        .aria_selected(is_selected)
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .px_3()
        .py(px(9.0))
        .rounded(px(11.0))
        .border_1()
        .text_color(if is_selected {
            theme.text
        } else {
            theme.text_muted
        })
        .border_color(if is_selected {
            theme.accent
        } else {
            gpui::transparent_black()
        })
        .bg(if is_selected {
            theme.surface_strong
        } else {
            gpui::transparent_black()
        })
        .when(is_selected, |control| {
            control.font_weight(gpui::FontWeight::SEMIBOLD)
        })
        .hover(|control| control.text_color(theme.text))
        .child(label)
}

/// A control whose right-hand side shows its current value.
pub fn control_with_value(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    is_selected: bool,
) -> Stateful<Div> {
    let label = label.into();
    let value = value.into();

    control(theme, id, label.clone(), is_selected)
        .aria_label(format!("{label}: {value}"))
        .child(
            div()
                .text_sm()
                .text_color(if is_selected {
                    theme.accent
                } else {
                    theme.text
                })
                .child(value),
        )
}

/// A control that sets a percentage, shown as a track the player can drag.
///
/// The value takes effect as it moves, so the track doubles as the preview:
/// dragging the window's opacity restyles the window underneath the hand that
/// is dragging it.
pub fn slider(
    theme: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: Opacity,
    is_selected: bool,
) -> Stateful<Div> {
    let label = label.into();
    let percent = value.percent();
    let filled = px(SLIDER_TRACK_WIDTH * value.fraction());

    div()
        .id(id)
        .role(Role::Slider)
        .aria_label(label.clone())
        .aria_selected(is_selected)
        .aria_orientation(gpui::Orientation::Horizontal)
        .aria_numeric_value(f64::from(percent))
        .aria_min_numeric_value(f64::from(Opacity::MIN))
        .aria_max_numeric_value(f64::from(Opacity::MAX))
        .aria_value(format!("{percent} por ciento"))
        .aria_keyshortcuts("Left Right")
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .px_3()
        .py(px(9.0))
        .rounded(px(11.0))
        .border_1()
        .border_color(if is_selected {
            theme.accent
        } else {
            gpui::transparent_black()
        })
        .bg(if is_selected {
            theme.surface_strong
        } else {
            gpui::transparent_black()
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .text_color(if is_selected {
                    theme.text
                } else {
                    theme.text_muted
                })
                .when(is_selected, |row| {
                    row.font_weight(gpui::FontWeight::SEMIBOLD)
                })
                .child(label)
                .child(
                    div()
                        .text_sm()
                        .text_color(if is_selected {
                            theme.accent
                        } else {
                            theme.text
                        })
                        .child(format!("{percent}%")),
                ),
        )
        .child(
            div()
                .relative()
                .w(px(SLIDER_TRACK_WIDTH))
                .h(px(5.0))
                .rounded_full()
                .bg(theme.surface)
                .cursor_pointer()
                // The filled part is the value; the knob is where to grab.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h(px(5.0))
                        .w(filled)
                        .rounded_full()
                        .bg(theme.accent),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(-5.0))
                        .left(filled - px(7.0))
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded_full()
                        .bg(theme.accent),
                ),
        )
}

/// One row of the controls reference: a key and what it does.
pub fn key_hint(
    theme: &Theme,
    id: impl Into<ElementId>,
    keys: impl Into<SharedString>,
    action: impl Into<SharedString>,
) -> Stateful<Div> {
    let keys = keys.into();
    let action = action.into();

    div()
        .id(id)
        .role(Role::ListItem)
        .aria_label(format!("{keys}: {action}"))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w(px(46.0))
                .text_xs()
                .text_color(theme.text)
                .child(keys),
        )
        .child(div().text_xs().text_color(theme.text_muted).child(action))
}

/// A screen heading.
pub fn heading(theme: &Theme, metrics: &Metrics, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id("heading")
        .role(Role::Heading)
        .aria_level(1)
        .text_size(metrics.heading_size)
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(theme.text)
        .child(text.into())
}

/// A message laid over the board, used for pause.
///
/// It dims the board rather than covering it with a card, and is marked as a
/// dialog so assistive technology treats what is underneath as out of reach,
/// which matches what the keyboard does.
pub fn overlay(
    theme: &Theme,
    label: impl Into<SharedString>,
    content: AnyElement,
) -> Stateful<Div> {
    div()
        .id("overlay")
        .role(Role::Dialog)
        .aria_label(label.into())
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(14.0))
        .bg(theme.scrim)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .items_center()
                .min_w(px(200.0))
                .child(content),
        )
}

/// A coloured swatch, so an accent can be judged by sight and not only by name.
pub fn swatch(color: Hsla) -> Div {
    div().w(px(12.0)).h(px(12.0)).rounded_full().bg(color)
}
