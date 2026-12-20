//! Tetris.
//!
//! The rules live in `tetris-core`; this crate opens the window and draws them.

#![forbid(unsafe_code)]
// Without this a release build on Windows opens a console window behind the
// game. Debug builds keep theirs, because that is where the log goes.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;

use std::time::Duration;

use gpui::{
    App, Bounds, Menu, MenuItem, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, actions, prelude::*, px, size,
};
use gpui_platform::application;

use crate::ui::app::TetrisApp;

actions!(tetris, [Quit]);

/// Logical size the window opens at.
///
/// Comfortable for a first game without opening so large that the integrated
/// GPU has to shade the whole 3072x1920 panel from the start.
const WINDOW_WIDTH: f32 = 760.0;
const WINDOW_HEIGHT: f32 = 840.0;

/// Smallest size the window can be dragged to.
///
/// The layout is measured from the window rather than fixed, so this only has
/// to be small enough to park the game in a column beside something else and
/// large enough that the board stays playable.
const MIN_WIDTH: f32 = 320.0;
const MIN_HEIGHT: f32 = 420.0;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    application().run(|cx: &mut App| {
        cx.activate(true);
        cx.on_action(quit);
        cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
        cx.set_menus(vec![Menu {
            name: "Tetris".into(),
            items: vec![MenuItem::action("Salir de Tetris", Quit)],
            disabled: false,
        }]);

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // The application draws its own rounded glass sheet, so the
                // system titlebar steps aside and only the traffic lights are
                // left floating over it.
                titlebar: Some(TitlebarOptions {
                    title: Some("Tetris".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(gpui::point(px(18.0), px(18.0))),
                }),

                // The compositor blurs whatever is behind the window; the sheet
                // the application draws on top is a tint, not an opaque fill.
                // This is also what lets the rounded corners show through.
                window_background: WindowBackgroundAppearance::Blurred,
                window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
                kind: WindowKind::Normal,
                focus: true,
                show: true,
                is_resizable: true,
                is_minimizable: true,

                // Frame-rate ceilings for the three states where drawing at full
                // speed would only cost battery and heat. This machine's i9
                // throttles under sustained load and shares its thermal budget
                // with the GPU, so a backgrounded or throttling game gives those
                // frames back instead of competing for them.
                inactive_frame_interval: Some(Duration::from_millis(200)),
                low_power_frame_interval: Some(Duration::from_millis(50)),
                thermal_frame_interval: Some(Duration::from_millis(33)),

                ..Default::default()
            },
            |window, cx| cx.new(|cx| TetrisApp::new(window, cx)),
        )
        .detach_and_log_err(cx);
    });
}

fn quit(_: &Quit, cx: &mut App) {
    cx.quit();
}
