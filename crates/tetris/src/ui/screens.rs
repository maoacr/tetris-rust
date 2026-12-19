//! The five screens.
//!
//! None of them draws a box around its content: the type, the spacing and the
//! board itself carry the structure. Every screen builds its controls from the
//! same command list the keyboard selects through, so what is drawn and what is
//! selectable can never disagree.

use gpui::{AnyElement, Context, Div, Role, SharedString, Stateful, div, prelude::*, px};
use tetris_core::game::state::Status;
use tetris_core::persistence::scores::MAX_NAME_LENGTH;

use crate::ui::app::{Command, TetrisApp};
use crate::ui::board;
use crate::ui::metrics::Metrics;
use crate::ui::theme::Theme;
use crate::ui::widgets::{
    caption, control, control_with_value, heading, key_hint, overlay, slider, statistic, swatch,
};

/// The opening screen.
pub fn menu(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    cx: &mut Context<TetrisApp>,
) -> AnyElement {
    let best = app
        .scores()
        .entries()
        .first()
        .map(|entry| format!("{} — {}", entry.name, entry.score))
        .unwrap_or_else(|| "Todavía no hay récords".to_owned());

    centered()
        .child(
            column()
                .gap_8()
                .w(menu_width(metrics))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(heading(theme, metrics, "TETRIS"))
                        .child(caption(theme, format!("Mejor puntaje: {best}"))),
                )
                .child(command_list(app, theme, cx))
                .when(!metrics.compact, |menu| {
                    menu.child(controls_reference(theme))
                }),
        )
        .into_any_element()
}

/// The board and its readings.
pub fn playing(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    cx: &mut Context<TetrisApp>,
) -> AnyElement {
    let Some(game) = app.game() else {
        return centered().into_any_element();
    };

    let landing = app
        .settings()
        .show_ghost_piece
        .then(|| game.ghost_piece())
        .flatten();

    let board_area = div()
        .relative()
        .child(board::well(
            theme,
            metrics,
            game.board(),
            game.active_piece(),
            landing.as_ref(),
            app.clearing_rows(),
        ))
        .when(game.status() == Status::Paused, |area| {
            area.child(overlay(
                theme,
                "Juego en pausa",
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .items_center()
                    .w(metrics.panel_width.min(px(260.0)))
                    .child(heading(theme, metrics, "Pausa"))
                    .child(command_list(app, theme, cx))
                    .into_any_element(),
            ))
        });

    // In the smallest windows the board is the whole game: anything beside it
    // would be taking space the board needs.
    if metrics.minimal {
        return board_only().child(board_area).into_any_element();
    }

    // Beside the board when there is room, under it when there is not.
    let layout = if metrics.stacked {
        div().flex().flex_col().items_center()
    } else {
        div().flex().items_start()
    };

    centered()
        .child(
            layout
                .gap(metrics.gutter)
                .child(board_area)
                .child(side_panel(app, theme, metrics, game)),
        )
        .into_any_element()
}

/// The result of a finished game, with the name field when it earned a place.
pub fn game_over(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    cx: &mut Context<TetrisApp>,
) -> AnyElement {
    let Some(game) = app.game() else {
        return centered().into_any_element();
    };

    let qualified = app.pending_score().is_some();

    centered()
        .child(
            column()
                .gap_6()
                .w(menu_width(metrics))
                .child(heading(theme, metrics, "Fin de la partida"))
                .child(
                    div()
                        .flex()
                        .gap_6()
                        .child(statistic(
                            theme,
                            metrics,
                            "final-score",
                            "Puntaje",
                            game.score().to_string(),
                        ))
                        .child(statistic(
                            theme,
                            metrics,
                            "final-level",
                            "Nivel",
                            game.level().to_string(),
                        ))
                        .child(statistic(
                            theme,
                            metrics,
                            "final-lines",
                            "Líneas",
                            game.cleared_lines().to_string(),
                        )),
                )
                .when(qualified, |screen| screen.child(name_field(app, theme)))
                .when(!qualified, |screen| {
                    screen.child(caption(
                        theme,
                        "Este puntaje no entra en los diez mejores.",
                    ))
                })
                .child(command_list(app, theme, cx))
                .children(notice(app, theme)),
        )
        .into_any_element()
}

/// The table of records.
pub fn scores(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    cx: &mut Context<TetrisApp>,
) -> AnyElement {
    let entries = app.scores().entries();

    let table = if entries.is_empty() {
        div()
            .id("score-table")
            .text_sm()
            .text_color(theme.text_muted)
            .child("Todavía no hay récords guardados.")
    } else {
        div()
            .id("score-table")
            .role(Role::List)
            .aria_label("Diez mejores puntajes")
            .flex()
            .flex_col()
            .gap_1()
            .children(entries.iter().enumerate().map(|(index, entry)| {
                let position = index + 1;
                div()
                    .id(("score", index))
                    .role(Role::ListItem)
                    .aria_label(format!(
                        "Puesto {position}: {}, {} puntos, nivel {}, {} líneas",
                        entry.name, entry.score, entry.level, entry.lines
                    ))
                    .aria_position_in_set(position)
                    .aria_size_of_set(entries.len())
                    .flex()
                    .items_center()
                    .gap_3()
                    .py_1()
                    .child(
                        div()
                            .w(px(26.0))
                            .text_sm()
                            .text_color(theme.accent)
                            .child(format!("{position}")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(theme.text)
                            .child(SharedString::from(entry.name.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(format!("N{} · {} líneas", entry.level, entry.lines)),
                    )
                    .child(
                        div()
                            .w(px(70.0))
                            .flex()
                            .justify_end()
                            .text_sm()
                            .text_color(theme.text)
                            .child(entry.score.to_string()),
                    )
            }))
    };

    centered()
        .child(
            column()
                .gap_6()
                .w(menu_width(metrics).max(px(360.0)))
                .child(heading(theme, metrics, "Récords"))
                .child(table)
                .child(command_list(app, theme, cx)),
        )
        .into_any_element()
}

/// The preferences screen.
pub fn settings(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    cx: &mut Context<TetrisApp>,
) -> AnyElement {
    let body = if app.confirming_clear() {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("clear-warning")
                    .role(Role::Alert)
                    .text_sm()
                    .text_color(theme.text)
                    .child("Se van a borrar los diez récords guardados. Esto no se puede deshacer."),
            )
            .child(command_list(app, theme, cx))
    } else {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(command_list(app, theme, cx))
            .child(caption(
                theme,
                "Las piezas son todas del mismo gris. El alto contraste les dibuja su letra encima, que es lo que permite distinguirlas una vez apoyadas.",
            ))
    };

    centered()
        .child(
            column()
                .gap_6()
                .w(menu_width(metrics).max(px(340.0)))
                .child(heading(theme, metrics, "Ajustes"))
                .child(body)
                .children(notice(app, theme)),
        )
        .into_any_element()
}

/// The score, level, line count and upcoming pieces.
fn side_panel(
    app: &TetrisApp,
    theme: &Theme,
    metrics: &Metrics,
    game: &tetris_core::game::state::Game,
) -> Div {
    let readings = div()
        .flex()
        .gap_6()
        .child(statistic(
            theme,
            metrics,
            "score",
            "Puntaje",
            game.score().to_string(),
        ))
        .child(statistic(
            theme,
            metrics,
            "level",
            "Nivel",
            game.level().to_string(),
        ))
        .child(statistic(
            theme,
            metrics,
            "lines",
            "Líneas",
            game.cleared_lines().to_string(),
        ));

    let previews = div()
        .flex()
        .gap_3()
        .when(!metrics.stacked, |row| row.flex_col())
        .children(
            game.preview()
                .iter()
                .enumerate()
                .map(|(position, kind)| board::piece_preview(theme, metrics, *kind, position)),
        );

    div()
        .flex()
        .flex_col()
        .gap(if metrics.compact { px(14.0) } else { px(24.0) })
        .w(metrics.panel_width)
        .when(metrics.stacked, |panel| panel.items_center())
        .child(readings)
        .when(!metrics.compact, |panel| {
            panel.child(caption(
                theme,
                format!(
                    "{} líneas para el nivel {}",
                    game.lines_to_next_level(),
                    game.level() + 1
                ),
            ))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .when(metrics.stacked, |group| group.items_center())
                .child(caption(theme, "SIGUIENTES"))
                .child(previews),
        )
        .when(!metrics.compact && !metrics.stacked, |panel| {
            panel.child(controls_reference(theme))
        })
        .children(notice(app, theme))
}

/// The list of controls for the current screen, rendered from the same command
/// list the keyboard selects through.
fn command_list(app: &TetrisApp, theme: &Theme, cx: &mut Context<TetrisApp>) -> Stateful<Div> {
    let commands = app.commands();
    let selection = app.selection();

    div()
        .id("options")
        .role(Role::Menu)
        .aria_label("Opciones")
        .flex()
        .flex_col()
        .gap_1()
        .children(commands.into_iter().enumerate().map(|(index, command)| {
            let is_selected = index == selection;
            let element = match command {
                Command::AdjustWindowOpacity => slider(
                    theme,
                    "window-opacity",
                    "Transparencia de la ventana",
                    app.settings().window_opacity,
                    is_selected,
                ),
                Command::AdjustPieceOpacity => slider(
                    theme,
                    "piece-opacity",
                    "Transparencia de las piezas",
                    app.settings().piece_opacity,
                    is_selected,
                ),
                Command::CycleAccent => control_with_value(
                    theme,
                    "accent",
                    "Color",
                    app.settings().accent.label(),
                    is_selected,
                )
                .child(swatch(theme.accent)),
                Command::CycleAppearance => control_with_value(
                    theme,
                    "appearance",
                    "Apariencia",
                    app.settings().appearance.label(),
                    is_selected,
                ),
                Command::ToggleGhostPiece => control_with_value(
                    theme,
                    "ghost",
                    "Pieza fantasma",
                    yes_or_no(app.settings().show_ghost_piece),
                    is_selected,
                ),
                Command::ToggleHighContrast => control_with_value(
                    theme,
                    "contrast",
                    "Alto contraste",
                    yes_or_no(app.settings().high_contrast),
                    is_selected,
                ),
                Command::ToggleReduceMotion => control_with_value(
                    theme,
                    "motion",
                    "Movimiento reducido",
                    yes_or_no(app.settings().reduce_motion),
                    is_selected,
                ),
                other => control(theme, element_id(other), label(other), is_selected),
            };

            element
                .aria_position_in_set(index + 1)
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        this.on_control_pressed(command, event, window, cx)
                    }),
                )

        }))
}

/// The name being typed after a qualifying game.
fn name_field(app: &TetrisApp, theme: &Theme) -> impl IntoElement {
    let typed = app.player_name();
    let shown = if typed.is_empty() {
        "Escribí tu nombre".to_owned()
    } else {
        typed.to_owned()
    };

    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(caption(theme, "Nombre"))
        .child(
            div()
                .id("player-name")
                .role(Role::TextInput)
                .aria_label("Nombre del jugador")
                .aria_value(SharedString::from(typed.to_owned()))
                .aria_description(format!("Hasta {MAX_NAME_LENGTH} caracteres"))
                .py_1()
                .border_b_1()
                .border_color(theme.accent)
                .text_color(if typed.is_empty() {
                    theme.text_muted
                } else {
                    theme.text
                })
                .child(SharedString::from(shown)),
        )
}

/// The controls reference, shown wherever the player might need it.
fn controls_reference(theme: &Theme) -> Stateful<Div> {
    div()
        .id("controls-reference")
        .role(Role::List)
        .aria_label("Controles")
        .flex()
        .flex_col()
        .gap_1()
        .child(key_hint(theme, "hint-move", "← →", "Mover"))
        .child(key_hint(theme, "hint-soft-drop", "↓", "Bajar más rápido"))
        .child(key_hint(theme, "hint-rotate", "↑", "Girar 90°"))
        .child(key_hint(
            theme,
            "hint-hard-drop",
            "Espacio",
            "Caída instantánea",
        ))
        .child(key_hint(theme, "hint-pause", "Esc", "Pausa"))
}

/// A message about something that failed, when there is one.
fn notice(app: &TetrisApp, theme: &Theme) -> Option<impl IntoElement> {
    app.notice().map(|message| {
        div()
            .id("notice")
            .role(Role::Alert)
            .py_1()
            .border_l_2()
            .border_color(theme.accent)
            .pl_3()
            .text_xs()
            .text_color(theme.text)
            .child(message.clone())
    })
}

/// The board alone, with only enough margin to keep it off the window edge.
fn board_only() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p_2()
}

fn centered() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .p_5()
}

fn column() -> Div {
    div().flex().flex_col()
}

/// Width a menu's content is laid out at.
fn menu_width(metrics: &Metrics) -> gpui::Pixels {
    metrics.panel_width.max(px(300.0))
}

fn yes_or_no(value: bool) -> &'static str {
    if value { "Sí" } else { "No" }
}

fn label(command: Command) -> &'static str {
    match command {
        Command::StartGame => "Jugar",
        Command::OpenScores => "Récords",
        Command::OpenSettings => "Ajustes",
        Command::QuitGame => "Salir",
        Command::ResumeGame => "Continuar",
        Command::RestartGame => "Jugar de nuevo",
        Command::OpenMenu => "Volver al menú",
        Command::SaveScore => "Guardar récord",
        Command::CycleAccent => "Color",
        Command::CycleAppearance => "Apariencia",
        Command::AdjustWindowOpacity => "Transparencia de la ventana",
        Command::AdjustPieceOpacity => "Transparencia de las piezas",
        Command::ToggleGhostPiece => "Pieza fantasma",
        Command::ToggleHighContrast => "Alto contraste",
        Command::ToggleReduceMotion => "Movimiento reducido",
        Command::ResetSettings => "Restablecer ajustes",
        Command::AskToClearScores => "Borrar récords guardados",
        Command::ConfirmClearScores => "Sí, borrar los récords",
        Command::CancelClearScores => "Cancelar",
    }
}

fn element_id(command: Command) -> &'static str {
    match command {
        Command::StartGame => "start",
        Command::OpenScores => "scores",
        Command::OpenSettings => "settings",
        Command::QuitGame => "quit",
        Command::ResumeGame => "resume",
        Command::RestartGame => "restart",
        Command::OpenMenu => "menu",
        Command::SaveScore => "save-score",
        Command::CycleAccent => "accent",
        Command::CycleAppearance => "appearance",
        Command::AdjustWindowOpacity => "window-opacity",
        Command::AdjustPieceOpacity => "piece-opacity",
        Command::ToggleGhostPiece => "ghost",
        Command::ToggleHighContrast => "contrast",
        Command::ToggleReduceMotion => "motion",
        Command::ResetSettings => "reset-settings",
        Command::AskToClearScores => "clear-scores",
        Command::ConfirmClearScores => "confirm-clear",
        Command::CancelClearScores => "cancel-clear",
    }
}
