use crate::db::Store;
use crate::model::{Priority, Stats, StatusFilter, Todo, TodoDraft, normalize_due_date};
use crate::pages;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, Theme, ThemeMode, WindowExt,
    badge::Badge,
    button::{Button, ButtonVariant, ButtonVariants},
    h_flex,
    input::{InputEvent, InputState},
    notification::Notification,
    separator::Separator,
    sidebar::{
        Sidebar, SidebarCollapsible, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu,
        SidebarMenuItem, SidebarToggleButton,
    },
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Dashboard,
    Todos,
    Completed,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Todos => "Todos",
            Page::Completed => "Completed",
            Page::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Dashboard => "Overview of everything on your plate",
            Page::Todos => "Plan, track, and finish your work",
            Page::Completed => "Everything you have finished",
            Page::Settings => "Appearance and local data",
        }
    }
}

pub struct TodoApp {
    pub(crate) store: Option<Store>,
    pub(crate) store_error: Option<SharedString>,
    pub(crate) page: Page,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) theme_mode: ThemeMode,
    pub(crate) filter: StatusFilter,
    pub(crate) todos: Vec<Todo>,
    pub(crate) stats: Stats,
    pub(crate) today: String,
    pub(crate) search: Entity<InputState>,
    pub(crate) title_input: Entity<InputState>,
    pub(crate) notes_input: Entity<InputState>,
    pub(crate) due_input: Entity<InputState>,
    pub(crate) editing_id: Option<i64>,
    pub(crate) form_priority: Priority,
    pub(crate) form_error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl TodoApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (store, store_error, theme_mode) = match Store::open_default() {
            Ok(store) => {
                let stored = store.get_setting("theme").ok().flatten();
                let theme_mode = match stored.as_deref() {
                    Some("dark") => ThemeMode::Dark,
                    Some("light") => ThemeMode::Light,
                    _ if cx.theme().is_dark() => ThemeMode::Dark,
                    _ => ThemeMode::Light,
                };
                (Some(store), None, theme_mode)
            }
            Err(error) => (
                None,
                Some(SharedString::from(format!(
                    "Could not open the todo database: {error:#}"
                ))),
                if cx.theme().is_dark() {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
            ),
        };

        Theme::change(theme_mode, Some(window), cx);

        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search todos..."));
        let title_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("What needs to be done?"));
        let notes_input = cx.new(|cx| InputState::new(window, cx).placeholder("Notes (optional)"));
        let due_input = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD"));

        let _subscriptions = vec![
            cx.subscribe_in(&search, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh(cx);
                    let _ = state;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&title_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit(window, cx);
                }
            }),
            cx.subscribe_in(&notes_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit(window, cx);
                }
            }),
            cx.subscribe_in(&due_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit(window, cx);
                }
            }),
        ];

        let mut app = Self {
            store,
            store_error,
            page: Page::Dashboard,
            sidebar_collapsed: false,
            theme_mode,
            filter: StatusFilter::All,
            todos: Vec::new(),
            stats: Stats::default(),
            today: String::new(),
            search,
            title_input,
            notes_input,
            due_input,
            editing_id: None,
            form_priority: Priority::Medium,
            form_error: None,
            _subscriptions,
        };
        app.refresh(cx);
        app
    }

    fn active_filter(&self) -> StatusFilter {
        match self.page {
            Page::Completed => StatusFilter::Completed,
            _ => self.filter,
        }
    }

    fn refresh(&mut self, cx: &App) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let search = self.search.read(cx).value();

        match store.list(self.active_filter(), &search) {
            Ok(todos) => self.todos = todos,
            Err(error) => {
                self.store_error = Some(SharedString::from(format!("Query failed: {error:#}")));
            }
        }
        match store.stats() {
            Ok(stats) => self.stats = stats,
            Err(error) => {
                self.store_error = Some(SharedString::from(format!("Query failed: {error:#}")));
            }
        }
        if let Ok(today) = store.today() {
            self.today = today;
        }
        if self.store_error.is_some() {
            self.store_error = None;
        }
    }

    pub(crate) fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Todos {
            self.filter = StatusFilter::All;
        }
        self.refresh(cx);
        cx.notify();
    }

    pub(crate) fn new_todo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Todos;
        self.filter = StatusFilter::All;
        self.reset_form(window, cx);
        self.title_input
            .update(cx, |state, cx| state.focus(window, cx));
        self.refresh(cx);
        cx.notify();
    }

    pub(crate) fn start_edit(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(todo) = self.todos.iter().find(|todo| todo.id == id).cloned() else {
            return;
        };
        self.page = Page::Todos;
        self.editing_id = Some(id);
        self.form_priority = todo.priority;
        self.form_error = None;

        let title = todo.title.clone();
        let notes = todo.notes.clone();
        let due = todo.due_date.clone().unwrap_or_default();
        self.title_input
            .update(cx, |state, cx| state.set_value(title, window, cx));
        self.notes_input
            .update(cx, |state, cx| state.set_value(notes, window, cx));
        self.due_input
            .update(cx, |state, cx| state.set_value(due, window, cx));
        self.title_input
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_form(window, cx);
        cx.notify();
    }

    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_id = None;
        self.form_priority = Priority::Medium;
        self.form_error = None;
        self.title_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.notes_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.due_input
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    pub(crate) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.store.as_ref() else {
            self.form_error = Some("The database is unavailable.".into());
            cx.notify();
            return;
        };

        let title = self.title_input.read(cx).value().to_string();
        let notes = self.notes_input.read(cx).value().to_string();
        let due_raw = self.due_input.read(cx).value().to_string();

        let due_date = match normalize_due_date(&due_raw) {
            Ok(due) => due,
            Err(message) => {
                self.form_error = Some(message.into());
                cx.notify();
                return;
            }
        };

        let draft = TodoDraft {
            title,
            notes,
            priority: self.form_priority,
            due_date,
        };
        if let Err(message) = draft.validate() {
            self.form_error = Some(message.into());
            cx.notify();
            return;
        }

        let result = match self.editing_id {
            Some(id) => store.update(id, &draft),
            None => store.create(&draft).map(|_| ()),
        };

        match result {
            Ok(()) => {
                self.reset_form(window, cx);
                self.refresh(cx);
                cx.notify();
            }
            Err(error) => {
                self.form_error = Some(format!("{error:#}").into());
                cx.notify();
            }
        }
    }

    pub(crate) fn toggle(&mut self, id: i64, completed: bool, cx: &mut Context<Self>) {
        if let Some(store) = self.store.as_ref() {
            let _ = store.set_completed(id, completed);
        }
        self.refresh(cx);
        cx.notify();
    }

    pub(crate) fn set_priority(&mut self, priority: Priority, cx: &mut Context<Self>) {
        self.form_priority = priority;
        cx.notify();
    }

    pub(crate) fn set_filter(&mut self, filter: StatusFilter, cx: &mut Context<Self>) {
        self.page = Page::Todos;
        self.filter = filter;
        self.refresh(cx);
        cx.notify();
    }

    pub(crate) fn confirm_delete(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let title = self
            .todos
            .iter()
            .find(|todo| todo.id == id)
            .map(|todo| todo.title.clone())
            .unwrap_or_else(|| "This todo".to_string());

        window.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            alert
                .ok_variant(ButtonVariant::Danger)
                .icon(Icon::new(IconName::Delete))
                .title("Delete todo")
                .description(format!("“{title}” will be permanently removed."))
                .ok_text("Delete")
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| this.delete_todo(id, cx));
                    }
                    true
                })
        });
    }

    fn delete_todo(&mut self, id: i64, cx: &mut Context<Self>) {
        if let Some(store) = self.store.as_ref() {
            let _ = store.delete(id);
        }
        if self.editing_id == Some(id) {
            self.editing_id = None;
        }
        self.refresh(cx);
        cx.notify();
    }

    pub(crate) fn confirm_clear_completed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let count = self.stats.completed;

        window.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            alert
                .ok_variant(ButtonVariant::Danger)
                .icon(Icon::new(IconName::Delete))
                .title("Clear completed todos")
                .description(format!(
                    "This removes {count} completed todo(s) and cannot be undone."
                ))
                .ok_text("Clear")
                .show_cancel(true)
                .on_ok(move |_, window, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| {
                            if let Some(store) = this.store.as_ref() {
                                let _ = store.clear_completed();
                            }
                            if this.stats.completed > 0 {
                                window.push_notification(
                                    Notification::success("Cleared completed todos."),
                                    cx,
                                );
                            }
                            this.refresh(cx);
                            cx.notify();
                        });
                    }
                    true
                })
        });
    }

    pub(crate) fn set_theme(
        &mut self,
        mode: ThemeMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.theme_mode = mode;
        Theme::change(mode, Some(window), cx);
        if let Some(store) = self.store.as_ref() {
            let _ = store.set_setting("theme", self.theme_mode.name());
        }
        cx.notify();
    }

    fn nav_item(
        &self,
        label: &'static str,
        icon: IconName,
        active: bool,
        count: Option<usize>,
        page: Page,
        cx: &mut Context<Self>,
    ) -> SidebarMenuItem {
        let mut item = SidebarMenuItem::new(label)
            .icon(icon)
            .active(active)
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(page, cx)));

        if let Some(count) = count {
            item = item.suffix(move |_, cx| {
                Badge::new()
                    .count(count)
                    .small()
                    .color(cx.theme().muted_foreground)
            });
        }
        item
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.sidebar_collapsed;
        let page = self.page;
        let active_count = self.stats.active;
        let completed_count = self.stats.completed;
        let primary = cx.theme().primary;
        let primary_fg = cx.theme().primary_foreground;
        let muted_fg = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;
        let theme_icon = if self.theme_mode.is_dark() {
            IconName::Sun
        } else {
            IconName::Moon
        };
        let theme_label = if self.theme_mode.is_dark() {
            "Light mode"
        } else {
            "Dark mode"
        };

        let workspace = SidebarMenu::new()
            .child(self.nav_item(
                "Dashboard",
                IconName::LayoutDashboard,
                page == Page::Dashboard,
                None,
                Page::Dashboard,
                cx,
            ))
            .child(self.nav_item(
                "Todos",
                IconName::Inbox,
                page == Page::Todos,
                Some(active_count),
                Page::Todos,
                cx,
            ))
            .child(self.nav_item(
                "Completed",
                IconName::CircleCheck,
                page == Page::Completed,
                Some(completed_count),
                Page::Completed,
                cx,
            ));

        let system = SidebarMenu::new().child(self.nav_item(
            "Settings",
            IconName::Settings,
            page == Page::Settings,
            None,
            Page::Settings,
            cx,
        ));

        Sidebar::new("main-sidebar")
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(collapsed)
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .size_8()
                                .flex_shrink_0()
                                .rounded_lg()
                                .bg(primary)
                                .text_color(primary_fg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(IconName::CircleCheck).size_4()),
                        )
                        .when(!collapsed, |this| {
                            this.child(
                                v_flex()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(foreground)
                                            .child("Todo"),
                                    )
                                    .child(
                                        div().text_xs().text_color(muted_fg).child("GPUI + SQLite"),
                                    ),
                            )
                        }),
                ),
            )
            .footer(
                SidebarFooter::new()
                    .child({
                        let mut theme_button = Button::new("sidebar-theme")
                            .ghost()
                            .small()
                            .icon(theme_icon);
                        if !collapsed {
                            theme_button = theme_button.label(theme_label);
                        }
                        theme_button.on_click(cx.listener(|this, _, window, cx| {
                            let next = if this.theme_mode.is_dark() {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            };
                            this.set_theme(next, window, cx);
                        }))
                    })
                    .when(!collapsed, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(muted_fg)
                                .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                        )
                    }),
            )
            .child(SidebarGroup::new("Workspace").child(workspace))
            .child(SidebarGroup::new("System").child(system))
    }

    fn render_topbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let background = cx.theme().background;
        let muted_fg = cx.theme().muted_foreground;
        let theme_icon = if self.theme_mode.is_dark() {
            IconName::Sun
        } else {
            IconName::Moon
        };

        h_flex()
            .h(px(57.0))
            .flex_shrink_0()
            .items_center()
            .gap_3()
            .px_4()
            .border_b_1()
            .border_color(border)
            .bg(background)
            .child(
                SidebarToggleButton::new()
                    .collapsed(self.sidebar_collapsed)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar_collapsed = !this.sidebar_collapsed;
                        cx.notify();
                    })),
            )
            .child(Separator::vertical().h(px(22.0)))
            .child(
                v_flex()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page.title()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(self.page.subtitle()),
                    ),
            )
            .child(div().flex_1())
            .child(
                Button::new("topbar-new")
                    .primary()
                    .small()
                    .icon(IconName::Plus)
                    .label("New todo")
                    .on_click(cx.listener(|this, _, window, cx| this.new_todo(window, cx))),
            )
            .child(
                Button::new("topbar-theme")
                    .ghost()
                    .small()
                    .icon(theme_icon)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let next = if this.theme_mode.is_dark() {
                            ThemeMode::Light
                        } else {
                            ThemeMode::Dark
                        };
                        this.set_theme(next, window, cx);
                    })),
            )
    }

    fn render_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let banner = self.store_error.clone();
        let content = match self.page {
            Page::Dashboard => pages::dashboard::render(self, cx),
            Page::Todos | Page::Completed => pages::todos::render(self, cx),
            Page::Settings => pages::settings::render(self, cx),
        };

        let mut body = v_flex().flex_1().min_h_0().w_full();
        if let Some(error) = banner {
            let danger = cx.theme().danger;
            let danger_bg = danger.opacity(0.12);
            body = body.child(
                h_flex()
                    .m_4()
                    .gap_2()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .bg(danger_bg)
                    .border_1()
                    .border_color(danger.opacity(0.4))
                    .text_color(danger)
                    .text_xs()
                    .child(Icon::new(IconName::CircleAlert).size_4())
                    .child(error),
            );
        }
        body.child(content).into_any_element()
    }
}

impl Render for TodoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;

        h_flex()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .child(self.render_sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.render_topbar(cx))
                    .child(self.render_body(cx)),
            )
    }
}
