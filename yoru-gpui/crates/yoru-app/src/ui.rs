use crate::theme::YoruTheme;
use gpui::{
    div, prelude::*, px, relative, rgb, rgba, svg, ClickEvent, Hsla, SharedString, Window,
};

/// Canonical Yoru text input component — identical look & feel across
/// Library search, Downloads search, Modals, and Settings.
pub fn text_input<F>(
    t: &YoruTheme,
    id: impl Into<SharedString>,
    value: &str,
    placeholder: &str,
    focused: bool,
    masked: bool,
    leading_icon: Option<&'static str>,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    let display = if value.is_empty() {
        if focused {
            format!("{placeholder}|")
        } else {
            placeholder.to_string()
        }
    } else if masked {
        let dots = "•".repeat(value.chars().count().min(28));
        if focused {
            format!("{dots}|")
        } else {
            dots
        }
    } else if focused {
        format!("{value}|")
    } else {
        value.to_string()
    };

    div()
        .id(id.into())
        .w_full()
        .px_3p5()
        .py_2p5()
        .rounded_xl()
        .cursor_text()
        .bg(rgba(0x00000045))
        .border_1()
        .border_color(if focused {
            t.primary
        } else {
            rgba(0xffffff1a).into()
        })
        .hover(|s| s.border_color(if focused { t.primary } else { t.border_strong }))
        .flex()
        .items_center()
        .gap_2p5()
        .on_click(on_click)
        .when_some(leading_icon, |el, icon| {
            el.child(
                svg()
                    .path(icon)
                    .size(px(15.0))
                    .text_color(if focused { t.primary } else { t.text_secondary }),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(if value.is_empty() {
                    t.text_secondary
                } else {
                    t.text_primary
                })
                .child(display),
        )
}

/// Canonical Yoru labeled input row (used in Modals & Settings).
pub fn labeled_input<F>(
    t: &YoruTheme,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: &str,
    placeholder: &str,
    focused: bool,
    masked: bool,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .text_color(t.text_secondary)
                .child(label.into()),
        )
        .child(text_input(
            t,
            id,
            value,
            placeholder,
            focused,
            masked,
            None,
            on_click,
        ))
}

/// Canonical Yoru checkbox card (style A — compact rounded row with 16px pink check).
pub fn checkbox_row<F>(
    t: &YoruTheme,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    checked: bool,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    div()
        .id(id.into())
        .px_3()
        .py_2()
        .rounded_xl()
        .cursor_pointer()
        .bg(rgba(0x00000038))
        .border_1()
        .border_color(if checked {
            t.primary_alpha(0.35)
        } else {
            rgba(0xffffff14).into()
        })
        .hover(|s| s.border_color(t.primary_alpha(0.55)))
        .flex()
        .items_center()
        .gap_2p5()
        .on_click(on_click)
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded(px(4.0))
                .bg(if checked { t.primary } else { rgba(0xffffff12).into() })
                .border_1()
                .border_color(if checked { t.primary } else { rgba(0xffffff2a).into() })
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |el| {
                    el.child(
                        svg()
                            .path("icons/check.svg")
                            .size(px(11.0))
                            .text_color(t.on_primary),
                    )
                }),
        )
        .child(
            div()
                .text_xs()
                .text_color(t.text_primary)
                .child(label.into()),
        )
}

/// Canonical Yoru smooth slider track with pink fill and crisp white circular thumb.
pub fn slider_bar(
    t: &YoruTheme,
    pct: f32,
    stops: Vec<gpui::AnyElement>,
) -> impl IntoElement {
    let pct = pct.clamp(0.0, 1.0);
    div()
        .relative()
        .h(px(22.0))
        .w_full()
        .flex()
        .items_center()
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(5.0))
                .rounded_full()
                .bg(rgba(0xffffff1c)),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .w(relative(pct))
                .h(px(5.0))
                .rounded_full()
                .bg(t.primary),
        )
        .child(
            div()
                .absolute()
                .left(relative(pct))
                .ml(px(-8.0))
                .w(px(16.0))
                .h(px(16.0))
                .rounded_full()
                .bg(rgb(0xf4f4f8))
                .shadow_md(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .children(stops),
        )
}

/// Sliding indicator pill placed behind a horizontal or vertical tab list.
pub fn sliding_indicator_h(x: f32, w: f32, bg: Hsla, border: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .top(px(4.0))
        .bottom(px(4.0))
        .left(px(4.0 + x))
        .w(px(w))
        .rounded_xl()
        .bg(bg)
        .border_1()
        .border_color(border)
}

pub fn sliding_indicator_v(y: f32, h: f32, op: f32, bg: Hsla, border: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(y))
        .h(px(h))
        .opacity(op.clamp(0.0, 1.0))
        .rounded_xl()
        .bg(bg)
        .border_1()
        .border_color(border)
}
