mod actions;
mod assets;
mod components;
mod keymap;
mod layout;
mod mode;
mod model;
mod project;
mod theme;
mod workspace;

use std::borrow::Cow;

use assets::Assets;
use components::text_input;
use gpui::{
    App, Application, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions,
    prelude::*, px, size,
};
use workspace::{Workspace, window_title};

const APP_TITLE: &str = "Curie";
const WINDOW_SIZE: Size<Pixels> = size(px(1280.), px(720.));

const FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
    include_bytes!("../assets/fonts/Roboto-Bold.ttf"),
];

fn main() {
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(FONTS.into_iter().map(Cow::Borrowed).collect())
            .expect("bundled fonts should load");
        text_input::bind_keys(cx);
        keymap::bind_keys(cx);

        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let opened = project::open_at_start();
        let title = window_title(&opened.file.project);
        let bounds = Bounds::centered(None, WINDOW_SIZE, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    appears_transparent: layout::title_bar::TITLE_BAR,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Workspace::new(opened, window, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
