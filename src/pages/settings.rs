use crate::app::TodoApp;
use crate::ui;
use gpui_kit::component::{
    ActiveTheme, IconName, Sizable, ThemeMode,
    button::{Button, ButtonVariants},
    h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &TodoApp, cx: &mut Context<TodoApp>) -> AnyElement {
    ui::page(cx)
        .child(appearance_card(app, cx))
        .child(data_card(app, cx))
        .child(about_card(cx))
        .into_any_element()
}

fn appearance_card(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let current = app.theme_mode;

    ui::card(cx)
        .child(ui::card_title("Appearance", cx))
        .child(ui::muted_label(
            "Choose how the app looks. Your choice is saved to the local database.",
            cx,
        ))
        .child(
            h_flex()
                .gap_2()
                .child(theme_button(
                    "Light",
                    ThemeMode::Light,
                    current,
                    IconName::Sun,
                    cx,
                ))
                .child(theme_button(
                    "Dark",
                    ThemeMode::Dark,
                    current,
                    IconName::Moon,
                    cx,
                )),
        )
}

fn theme_button(
    label: &'static str,
    mode: ThemeMode,
    current: ThemeMode,
    icon: IconName,
    cx: &mut Context<TodoApp>,
) -> Button {
    let button = Button::new(format!("theme-{}", mode.name()))
        .small()
        .icon(icon)
        .label(label);
    let button = if mode == current {
        button.primary()
    } else {
        button.ghost()
    };
    button.on_click(cx.listener(move |this, _, window, cx| this.set_theme(mode, window, cx)))
}

fn data_card(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let path = app
        .store
        .as_ref()
        .and_then(|store| store.path())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "In-memory database".to_string());
    let mono = cx.theme().mono_font_family.clone();
    let muted_fg = cx.theme().muted_foreground;
    let background = cx.theme().background;
    let border = cx.theme().border;
    let radius = cx.theme().radius;
    let stats = app.stats;

    ui::card(cx)
        .child(ui::card_title("Data", cx))
        .child(ui::muted_label(
            "Todos live in a local SQLite database. Nothing leaves this machine.",
            cx,
        ))
        .child(
            div()
                .w_full()
                .p_2()
                .rounded(radius)
                .border_1()
                .border_color(border)
                .bg(background)
                .text_xs()
                .font_family(mono)
                .child(path),
        )
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .flex_wrap()
                .text_xs()
                .text_color(muted_fg)
                .child(ui::pill(format!("{} total", stats.total), muted_fg))
                .child(ui::pill(format!("{} active", stats.active), muted_fg))
                .child(ui::pill(format!("{} done", stats.completed), muted_fg)),
        )
        .when(stats.completed > 0, |this| {
            this.child(
                h_flex().w_full().child(
                    Button::new("settings-clear-completed")
                        .ghost()
                        .small()
                        .icon(IconName::Delete)
                        .label("Clear completed todos")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.confirm_clear_completed(window, cx)
                        })),
                ),
            )
        })
}

fn about_card(cx: &App) -> Div {
    ui::card(cx)
        .child(ui::card_title("About", cx))
        .child(ui::muted_label(
            "A shadcn-inspired todo dashboard built with Rust, GPUI Kit, and SQLite.",
            cx,
        ))
        .child(
            h_flex()
                .gap_2()
                .child(ui::pill(
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                    cx.theme().primary,
                ))
                .child(ui::pill("GPUI Kit 1.0", cx.theme().muted_foreground))
                .child(ui::pill("SQLite (bundled)", cx.theme().muted_foreground)),
        )
}
