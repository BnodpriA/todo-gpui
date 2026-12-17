use crate::app::{Page, TodoApp};
use crate::model::{Priority, StatusFilter, Todo, format_due_label};
use crate::ui;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    h_flex,
    input::Input,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &TodoApp, cx: &mut Context<TodoApp>) -> AnyElement {
    let mut root = ui::page(cx);
    if app.page != Page::Completed {
        root = root.child(form_card(app, cx));
    }
    root.child(toolbar(app, cx))
        .child(list(app, cx))
        .into_any_element()
}

fn form_card(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let editing = app.editing_id.is_some();
    let danger = cx.theme().danger;
    let muted_fg = cx.theme().muted_foreground;

    let mut card = ui::card(cx).child(
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if editing { "Edit todo" } else { "Add a todo" }),
            )
            .when(editing, |this| {
                this.child(
                    Button::new("cancel-edit")
                        .ghost()
                        .xsmall()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, window, cx| this.cancel_edit(window, cx))),
                )
            }),
    );

    card = card.child(
        div()
            .w_full()
            .child(Input::new(&app.title_input).cleanable(true)),
    );

    card =
        card.child(
            h_flex()
                .w_full()
                .gap_3()
                .items_start()
                .child(div().flex_1().min_w_0().child(Input::new(&app.notes_input)))
                .child(div().w(px(180.0)).child(
                    Input::new(&app.due_input).prefix(Icon::new(IconName::Calendar).size_4()),
                )),
        );

    card.child(
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(div().text_xs().text_color(muted_fg).child("Priority"))
            .children(
                Priority::ALL
                    .into_iter()
                    .map(|priority| priority_button(priority, app.form_priority, cx)),
            )
            .child(div().flex_1())
            .when_some(app.form_error.clone(), |this, error| {
                this.child(div().text_xs().text_color(danger).child(error))
            })
            .child(
                Button::new("submit-todo")
                    .primary()
                    .small()
                    .icon(if editing {
                        IconName::Check
                    } else {
                        IconName::Plus
                    })
                    .label(if editing { "Update todo" } else { "Add todo" })
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
            ),
    )
}

fn priority_button(priority: Priority, selected: Priority, cx: &mut Context<TodoApp>) -> Button {
    let button = Button::new(format!("priority-{}", priority.as_str()))
        .xsmall()
        .label(priority.label());
    let button = if priority == selected {
        button.primary()
    } else {
        button.ghost()
    };
    button.on_click(cx.listener(move |this, _, _, cx| this.set_priority(priority, cx)))
}

fn toolbar(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    let counts = (app.stats.total, app.stats.active, app.stats.completed);
    let selected = if app.page == Page::Completed {
        StatusFilter::Completed
    } else {
        app.filter
    };

    h_flex()
        .w_full()
        .gap_2()
        .items_center()
        .flex_wrap()
        .child(
            div().w(px(280.0)).child(
                Input::new(&app.search)
                    .prefix(Icon::new(IconName::Search).size_4())
                    .cleanable(true),
            ),
        )
        .children(
            StatusFilter::ALL
                .into_iter()
                .map(|filter| filter_button(filter, selected, counts, cx)),
        )
        .child(div().flex_1())
        .when(app.stats.completed > 0, |this| {
            this.child(
                Button::new("clear-completed")
                    .ghost()
                    .small()
                    .icon(IconName::Delete)
                    .label("Clear completed")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.confirm_clear_completed(window, cx)),
                    ),
            )
        })
}

fn filter_button(
    filter: StatusFilter,
    selected: StatusFilter,
    counts: (usize, usize, usize),
    cx: &mut Context<TodoApp>,
) -> Button {
    let count = match filter {
        StatusFilter::All => counts.0,
        StatusFilter::Active => counts.1,
        StatusFilter::Completed => counts.2,
    };
    let button = Button::new(format!("filter-{}", filter.label().to_ascii_lowercase()))
        .xsmall()
        .label(format!("{} {count}", filter.label()));
    let button = if filter == selected {
        button.primary()
    } else {
        button.ghost()
    };
    button.on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)))
}

fn list(app: &TodoApp, cx: &mut Context<TodoApp>) -> Div {
    if app.todos.is_empty() {
        return ui::card(cx).child(empty_view(app, cx));
    }

    let mut list = v_flex().w_full().gap_2();
    for todo in &app.todos {
        list = list.child(todo_row(app, todo, cx));
    }
    list
}

fn empty_view(app: &TodoApp, cx: &App) -> Div {
    let search = app.search.read(cx).value();
    if app.stats.total == 0 {
        return ui::empty_state(
            IconName::Inbox,
            "No todos yet",
            "Add your first todo above to get started.",
            cx,
        );
    }
    if !search.trim().is_empty() {
        return ui::empty_state(
            IconName::Search,
            "No matches",
            "Try a different search term.",
            cx,
        );
    }
    match app.page {
        Page::Completed => ui::empty_state(
            IconName::CircleCheck,
            "Nothing completed yet",
            "Finish a todo and it will show up here.",
            cx,
        ),
        _ => ui::empty_state(
            IconName::Inbox,
            "Nothing here",
            "This filter has no todos right now.",
            cx,
        ),
    }
}

fn todo_row(app: &TodoApp, todo: &Todo, cx: &mut Context<TodoApp>) -> AnyElement {
    let theme = cx.theme();
    let border = theme.border;
    let radius = theme.radius;
    let background = theme.background;
    let muted = theme.muted;
    let muted_fg = theme.muted_foreground;
    let danger = theme.danger;
    let warning = theme.warning;
    let info = theme.info;
    let primary = theme.primary;

    let completed = todo.completed;
    let overdue = todo.is_overdue(&app.today);
    let since = app.today.clone();
    let due_label = format_due_label(todo.due_date.as_deref(), &since);
    let id = todo.id;
    let priority_color = match todo.priority {
        Priority::High => danger,
        Priority::Medium => warning,
        Priority::Low => info,
    };

    h_flex()
        .id(format!("todo-{}", todo.id))
        .w_full()
        .gap_3()
        .items_start()
        .p_3()
        .rounded(radius)
        .border_1()
        .border_color(border)
        .bg(background)
        .hover(|this| this.bg(muted.opacity(0.6)))
        .child(
            Checkbox::new(format!("todo-check-{}", todo.id))
                .checked(completed)
                .on_change(
                    cx.listener(move |this, checked: &bool, _, cx| this.toggle(id, *checked, cx)),
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .when(completed, |this| this.line_through().text_color(muted_fg))
                        .child(todo.title.clone()),
                )
                .when(!todo.notes.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(todo.notes.clone()),
                    )
                }),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .child(ui::pill(todo.priority.label(), priority_color))
                .when_some(due_label, |this, label| {
                    this.child(ui::pill(label, if overdue { danger } else { primary }))
                })
                .child(
                    Button::new(format!("edit-{}", todo.id))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Replace)
                        .label("Edit")
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.start_edit(id, window, cx)),
                        ),
                )
                .child(
                    Button::new(format!("delete-{}", todo.id))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Delete)
                        .tooltip("Delete")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.confirm_delete(id, window, cx)
                        })),
                ),
        )
        .into_any_element()
}
