use crate::app::{Page, TodoApp};
use crate::model::{Priority, format_due_label};
use crate::ui;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    progress::Progress,
    v_flex,
};
use gpui_kit::*;

pub fn render(app: &TodoApp, cx: &mut Context<TodoApp>) -> AnyElement {
    let stats = app.stats;
    let danger = cx.theme().danger;
    let info = cx.theme().info;
    let success = cx.theme().success;
    let primary = cx.theme().primary;
    let muted_fg = cx.theme().muted_foreground;

    ui::page(cx)
        .child(
            h_flex()
                .w_full()
                .gap_4()
                .child(stat_card(
                    "Total",
                    stats.total,
                    IconName::Inbox,
                    primary,
                    cx,
                ))
                .child(stat_card(
                    "Active",
                    stats.active,
                    IconName::LoaderCircle,
                    info,
                    cx,
                ))
                .child(stat_card(
                    "Completed",
                    stats.completed,
                    IconName::CircleCheck,
                    success,
                    cx,
                ))
                .child(stat_card(
                    "Overdue",
                    stats.overdue,
                    IconName::CircleAlert,
                    danger,
                    cx,
                )),
        )
        .child(
            ui::card(cx)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Overall progress"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted_fg)
                                .child(format!("{:.0}%", stats.completion_percent())),
                        ),
                )
                .child(
                    Progress::new("dashboard-progress")
                        .value(stats.completion_percent())
                        .color(primary),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .gap_6()
                .items_start()
                .child(due_soon_card(app, cx))
                .child(priority_card(app, cx)),
        )
        .into_any_element()
}

fn stat_card(label: &str, value: usize, icon: IconName, color: Hsla, cx: &App) -> Div {
    ui::card(cx)
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .size_7()
                        .flex_shrink_0()
                        .rounded_lg()
                        .bg(color.opacity(0.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).size_4().text_color(color)),
                ),
        )
        .child(
            div()
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(value.to_string()),
        )
}

fn due_soon_card(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let muted_fg = cx.theme().muted_foreground;
    let primary = cx.theme().primary;
    let danger = cx.theme().danger;

    let mut upcoming: Vec<&crate::model::Todo> = app
        .todos
        .iter()
        .filter(|todo| !todo.completed && todo.due_date.is_some())
        .collect();
    upcoming.sort_by(|a, b| a.due_date.cmp(&b.due_date));
    upcoming.truncate(5);

    let rows: Vec<(i64, String, Option<String>, bool)> = upcoming
        .into_iter()
        .map(|todo| {
            (
                todo.id,
                todo.title.clone(),
                format_due_label(todo.due_date.as_deref(), &app.today),
                todo.is_overdue(&app.today),
            )
        })
        .collect();

    let mut card = ui::card(cx).flex_1().min_w_0().child(
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Due soon"),
            )
            .child(
                Button::new("view-all-due")
                    .ghost()
                    .xsmall()
                    .label("View all")
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Todos, cx))),
            ),
    );

    if rows.is_empty() {
        card = card.child(
            div()
                .py_4()
                .text_xs()
                .text_color(muted_fg)
                .child("Nothing is due. Enjoy the calm."),
        );
        return card;
    }

    for (id, title, due_label, overdue) in rows {
        let mut row = h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .py_1()
            .child(Checkbox::new(format!("dashboard-check-{id}")).on_change(
                cx.listener(move |this, checked: &bool, _, cx| this.toggle(id, *checked, cx)),
            ))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().overflow_hidden().child(title)),
            );

        if let Some(due_label) = due_label {
            row = row.child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(if overdue { danger } else { primary })
                    .child(due_label),
            );
        }
        card = card.child(row);
    }
    card
}

fn priority_card(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let muted_fg = cx.theme().muted_foreground;
    let danger = cx.theme().danger;
    let warning = cx.theme().warning;
    let info = cx.theme().info;

    let count = |priority: Priority| {
        app.todos
            .iter()
            .filter(|todo| !todo.completed && todo.priority == priority)
            .count()
    };
    let active_total = app.stats.active.max(1);

    let rows = [
        (Priority::High, count(Priority::High), danger),
        (Priority::Medium, count(Priority::Medium), warning),
        (Priority::Low, count(Priority::Low), info),
    ];

    let mut card = ui::card(cx).w(px(340.0)).flex_shrink_0().child(
        div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child("Open by priority"),
    );

    for (priority, count, color) in rows {
        let fraction = count as f32 / active_total as f32;
        card = card.child(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(ui::pill(priority.label(), color))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted_fg)
                                .child(count.to_string()),
                        ),
                )
                .child(
                    div()
                        .h(px(6.0))
                        .w_full()
                        .rounded_full()
                        .bg(color.opacity(0.18))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(color)
                                .w(relative(fraction)),
                        ),
                ),
        );
    }

    card
}
