mod app;
mod db;
mod model;
mod pages;
mod ui;

use gpui_kit::*;

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);

        let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
        open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Todo".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| app::TodoApp::new(window, cx)),
        )
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
