use gpui_kit::component::{
    ActiveTheme, Icon, IconName, h_flex, scroll::Scrollable, scroll::ScrollableElement, v_flex,
};
use gpui_kit::*;

pub fn page(cx: &App) -> Scrollable<Stateful<Div>> {
    v_flex()
        .id("page-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .p_6()
        .gap_6()
        .overflow_y_scrollbar()
        .bg(cx.theme().background)
}

pub fn card(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .p_4()
        .gap_3()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.45))
}

pub fn card_title(text: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text.into()),
        )
        .text_color(cx.theme().foreground)
}

pub fn muted_label(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub fn pill(label: impl Into<SharedString>, color: Hsla) -> Div {
    h_flex()
        .px_2()
        .py(px(2.0))
        .rounded_full()
        .bg(color.opacity(0.16))
        .text_color(color)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

pub fn empty_state(icon: IconName, title: &str, description: &str, cx: &App) -> Div {
    v_flex()
        .w_full()
        .py_10()
        .gap_2()
        .items_center()
        .justify_center()
        .child(
            div()
                .size_10()
                .rounded_full()
                .bg(cx.theme().muted)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(icon)
                        .size_5()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(description.to_string()),
        )
}
