//! The root view: which screen is showing, what the keyboard does, and the
//! clock that makes the pieces fall.

use std::time::{Duration, Instant};

use gpui::{
    App, Context, FocusHandle, Focusable, KeyDownEvent, KeyUpEvent, MouseDownEvent, MouseMoveEvent,
    Pixels, Role, SharedString, Subscription, Task, Window, WindowAppearance, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use tetris_core::game::input::{
    AutoRepeat, HORIZONTAL_REPEAT_DELAY, HORIZONTAL_REPEAT_INTERVAL, SOFT_DROP_INTERVAL,
};
use tetris_core::game::state::{Announcement, Game, Status};
use tetris_core::persistence::scores::{HighScores, ScoreEntry, sanitize_name};
use tetris_core::persistence::settings::{Opacity, Settings};

use crate::ui::metrics::Metrics;
use crate::ui::screens;
use crate::ui::theme::Theme;
use crate::ui::widgets::SLIDER_TRACK_WIDTH;

/// How often the game loop wakes while a game is in play.
///
/// Sixty hertz matches this machine's built-in display, so a shorter interval
/// could not show the player anything new. Between ticks the process is idle:
/// nothing is redrawn unless the tick actually changed something.
const TICK: Duration = Duration::from_nanos(16_666_667);

/// How often the loop wakes while the game is paused or finished.
///
/// A paused game has nothing to advance, so waking sixty times a second to
/// decide that would be pure waste. A tenth of a second is still quick enough
/// that unpausing feels immediate.
const IDLE_TICK: Duration = Duration::from_millis(100);

/// How long a cleared line stays highlighted.
///
/// Once the stack falls, nothing on the board says which lines went. A brief
/// band at the positions they held is what lets the player see it happen
/// instead of inferring it from a score that changed.
const CLEAR_FLASH: Duration = Duration::from_millis(260);

/// Longest step the game will take from a single tick.
///
/// Sleeping the laptop, or a thermal stall under sustained load, can leave a
/// large gap between ticks. Without this cap the game would resume by dropping
/// the piece the whole way down, which the player never asked for.
const MAX_STEP: Duration = Duration::from_millis(100);

/// Which screen the player is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Menu,
    Playing,
    GameOver,
    Scores,
    Settings,
}

/// Something a control does when activated.
///
/// Screens are described as a list of these so the rendered controls and the
/// keyboard selection are built from the same source and cannot disagree about
/// what the third item is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    StartGame,
    OpenScores,
    OpenSettings,
    QuitGame,
    ResumeGame,
    RestartGame,
    OpenMenu,
    SaveScore,
    CycleAccent,
    CycleAppearance,
    AdjustWindowOpacity,
    AdjustPieceOpacity,
    ToggleGhostPiece,
    ToggleHighContrast,
    ToggleReduceMotion,
    ResetSettings,
    AskToClearScores,
    ConfirmClearScores,
    CancelClearScores,
}

/// The whole application.
pub struct TetrisApp {
    focus_handle: FocusHandle,
    screen: Screen,
    settings: Settings,
    scores: HighScores,
    game: Option<Game>,

    /// Which control on the current screen is selected.
    selection: usize,
    /// Whether the player has been asked to confirm erasing their records.
    confirming_clear: bool,

    /// Sideways auto-repeat, and which way it is going.
    horizontal_repeat: AutoRepeat,
    horizontal_direction: i32,
    /// Soft-drop auto-repeat.
    soft_drop_repeat: AutoRepeat,

    /// The running game loop.
    ///
    /// Held so that the loop is cancelled when a new game replaces it, and when
    /// the application itself goes away. The loop also retires on its own once
    /// the player leaves the board.
    loop_task: Option<Task<()>>,
    last_tick: Instant,

    /// Rows cleared by the last lock, and when they were cleared, while the
    /// highlight marking them is still showing.
    clear_flash: Option<(Vec<usize>, Instant)>,

    /// The slider being dragged, with where the pointer went down and the value
    /// it held at that moment.
    ///
    /// Dragging is relative to where the player grabbed, so the knob never
    /// jumps out from under the pointer when the drag starts.
    slider_drag: Option<(Command, Pixels, Opacity)>,

    /// Whether macOS is currently in dark mode.
    system_is_dark: bool,
    /// Kept alive so the game restyles when the system switches appearance.
    _appearance_subscription: Subscription,

    /// The last thing worth announcing, for the live region.
    announcement: SharedString,
    /// A message about something that went wrong, such as a failed save.
    notice: Option<SharedString>,

    /// The name being typed on the game-over screen.
    player_name: String,
    /// The finished game waiting to be saved, if it earned a place.
    pending_score: Option<ScoreEntry>,
}

impl TetrisApp {
    /// Builds the application and takes keyboard focus.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let appearance_subscription = {
            let view = cx.entity().downgrade();
            window.observe_window_appearance(move |window, cx| {
                let is_dark = is_dark_appearance(window.appearance());
                view.update(cx, |this, cx| {
                    if this.system_is_dark != is_dark {
                        this.system_is_dark = is_dark;
                        cx.notify();
                    }
                })
                .ok();
            })
        };

        Self {
            focus_handle,
            screen: Screen::Menu,
            settings: Settings::load(),
            scores: HighScores::load(),
            game: None,
            selection: 0,
            confirming_clear: false,
            horizontal_repeat: AutoRepeat::new(
                HORIZONTAL_REPEAT_DELAY,
                HORIZONTAL_REPEAT_INTERVAL,
            ),
            horizontal_direction: 0,
            soft_drop_repeat: AutoRepeat::new(SOFT_DROP_INTERVAL, SOFT_DROP_INTERVAL),
            loop_task: None,
            last_tick: Instant::now(),
            clear_flash: None,
            slider_drag: None,
            system_is_dark: is_dark_appearance(window.appearance()),
            _appearance_subscription: appearance_subscription,
            announcement: SharedString::default(),
            notice: None,
            player_name: String::new(),
            pending_score: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn scores(&self) -> &HighScores {
        &self.scores
    }

    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    pub fn selection(&self) -> usize {
        self.selection
    }

    pub fn confirming_clear(&self) -> bool {
        self.confirming_clear
    }

    /// Rows still marked as just-cleared, at the positions they held before the
    /// stack fell onto them.
    pub fn clearing_rows(&self) -> &[usize] {
        match &self.clear_flash {
            Some((rows, _)) => rows,
            None => &[],
        }
    }

    pub fn notice(&self) -> Option<&SharedString> {
        self.notice.as_ref()
    }

    pub fn player_name(&self) -> &str {
        &self.player_name
    }

    pub fn pending_score(&self) -> Option<&ScoreEntry> {
        self.pending_score.as_ref()
    }

    /// Whether the game is in play and not paused.
    pub fn is_in_play(&self) -> bool {
        self.screen == Screen::Playing
            && self
                .game
                .as_ref()
                .is_some_and(|game| game.status() == Status::Playing)
    }

    /// The controls on the current screen, in the order they are shown.
    pub fn commands(&self) -> Vec<Command> {
        match self.screen {
            Screen::Menu => vec![
                Command::StartGame,
                Command::OpenScores,
                Command::OpenSettings,
                Command::QuitGame,
            ],
            Screen::Playing => {
                if self.is_in_play() {
                    Vec::new()
                } else {
                    vec![
                        Command::ResumeGame,
                        Command::RestartGame,
                        Command::OpenMenu,
                    ]
                }
            }
            Screen::GameOver => {
                let mut commands = Vec::with_capacity(3);
                if self.pending_score.is_some() {
                    commands.push(Command::SaveScore);
                }
                commands.push(Command::RestartGame);
                commands.push(Command::OpenMenu);
                commands
            }
            Screen::Scores => vec![Command::OpenMenu],
            Screen::Settings => {
                if self.confirming_clear {
                    vec![Command::ConfirmClearScores, Command::CancelClearScores]
                } else {
                    vec![
                        Command::CycleAppearance,
                        Command::CycleAccent,
                        Command::AdjustWindowOpacity,
                        Command::AdjustPieceOpacity,
                        Command::ToggleGhostPiece,
                        Command::ToggleHighContrast,
                        Command::ToggleReduceMotion,
                        Command::ResetSettings,
                        Command::AskToClearScores,
                        Command::OpenMenu,
                    ]
                }
            }
        }
    }

    fn go_to(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        self.selection = 0;
        self.confirming_clear = false;
        self.notice = None;
        // A held key must not keep moving a piece on a screen that has no piece.
        self.release_all_keys();
        // The loop is deliberately not cancelled here: `go_to` is itself reached
        // from inside a tick when a game ends, and dropping a task from within
        // its own future is asking for trouble. The loop reads the screen each
        // tick and retires on its own.
        cx.notify();
    }

    fn start_new_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.game = Some(Game::new());
        self.clear_flash = None;
        self.player_name.clear();
        self.pending_score = None;
        self.announcement = SharedString::from("Partida iniciada. Nivel 1.");
        self.go_to(Screen::Playing, cx);
        window.focus(&self.focus_handle, cx);
        self.start_loop(window, cx);
    }

    /// Starts the clock that makes pieces fall.
    fn start_loop(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.last_tick = Instant::now();
        self.loop_task = Some(cx.spawn_in(window, async move |view, cx| {
            let mut interval = TICK;
            loop {
                cx.background_executor().timer(interval).await;
                let next = view
                    .update_in(cx, |this, window, cx| this.tick(window, cx))
                    .unwrap_or(None);
                match next {
                    Some(next_interval) => interval = next_interval,
                    None => break,
                }
            }
        }));
    }

    /// One step of the game loop.
    ///
    /// Returns how long to wait before the next step, or `None` once the loop
    /// has nothing left to do.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Duration> {
        let elapsed = self.last_tick.elapsed().min(MAX_STEP);
        self.last_tick = Instant::now();

        // Switching away from the game pauses it. The player cannot see the
        // board or release a held key, and on this machine the frames saved are
        // thermal budget handed back to whatever they switched to.
        if self.is_in_play() && !window.is_window_active() {
            self.toggle_pause(cx);
            return Some(IDLE_TICK);
        }

        if !self.is_in_play() {
            // Paused: the loop stays alive so resuming does not have to restart
            // it, but it waits far longer between checks. Off the board
            // entirely, it retires.
            return (self.screen == Screen::Playing).then_some(IDLE_TICK);
        }

        let mut changed = self.apply_held_keys(elapsed);

        if let Some(game) = self.game.as_mut() {
            changed |= game.advance(elapsed);
        }
        changed |= self.drain_announcement();
        changed |= self.capture_cleared_rows();
        changed |= self.expire_clear_flash();

        if self
            .game
            .as_ref()
            .is_some_and(|game| game.status() == Status::GameOver)
        {
            self.finish_game(cx);
            return None;
        }

        if changed {
            cx.notify();
        }
        Some(TICK)
    }

    /// Performs the moves that held keys have earned since the last tick.
    fn apply_held_keys(&mut self, elapsed: Duration) -> bool {
        let horizontal_steps = self.horizontal_repeat.advance(elapsed);
        let soft_drop_steps = self.soft_drop_repeat.advance(elapsed);
        // A zero direction would be a move of no distance, which the board
        // happily accepts and which would reset the lock delay for free.
        let direction = self.horizontal_direction;

        let Some(game) = self.game.as_mut() else {
            return false;
        };

        let mut changed = false;
        if direction != 0 {
            for _ in 0..horizontal_steps {
                changed |= game.move_horizontally(direction);
            }
        }
        for _ in 0..soft_drop_steps {
            changed |= game.soft_drop();
        }
        changed
    }

    /// Picks up the rows the last lock cleared and starts their highlight.
    fn capture_cleared_rows(&mut self) -> bool {
        let Some(game) = self.game.as_mut() else {
            return false;
        };
        let cleared = game.take_cleared_rows();
        if cleared.is_empty() {
            return false;
        }
        self.clear_flash = Some((cleared, Instant::now()));
        true
    }

    /// Removes the highlight once it has been up long enough.
    fn expire_clear_flash(&mut self) -> bool {
        let Some((_, shown_at)) = self.clear_flash.as_ref() else {
            return false;
        };
        if shown_at.elapsed() < CLEAR_FLASH {
            return false;
        }
        self.clear_flash = None;
        true
    }

    /// Moves a pending announcement into the live region.
    fn drain_announcement(&mut self) -> bool {
        let Some(announcement) = self.game.as_mut().and_then(Game::take_announcement) else {
            return false;
        };
        self.announcement = SharedString::from(describe(announcement));
        true
    }

    /// Wraps up a finished game and moves to the game-over screen.
    fn finish_game(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let entry = ScoreEntry {
            name: String::new(),
            score: game.score(),
            level: game.level(),
            lines: game.cleared_lines(),
        };
        self.announcement = SharedString::from(format!(
            "Fin de la partida. Puntaje {}, nivel {}, {} líneas.",
            entry.score,
            entry.level,
            entry.lines
        ));
        self.pending_score = self.scores.qualifies(entry.score).then_some(entry);
        self.player_name.clear();
        self.go_to(Screen::GameOver, cx);
    }

    fn release_all_keys(&mut self) {
        self.horizontal_repeat.release();
        self.horizontal_direction = 0;
        self.soft_drop_repeat.release();
    }

    /// Runs the command the selection is on.
    fn activate_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let commands = self.commands();
        let Some(command) = commands.get(self.selection).copied() else {
            return;
        };
        self.run(command, window, cx);
    }

    /// Runs `command`.
    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::StartGame | Command::RestartGame => self.start_new_game(window, cx),
            Command::OpenScores => self.go_to(Screen::Scores, cx),
            Command::OpenSettings => self.go_to(Screen::Settings, cx),
            Command::OpenMenu => self.go_to(Screen::Menu, cx),
            Command::QuitGame => cx.quit(),

            Command::ResumeGame => {
                if let Some(game) = self.game.as_mut() {
                    game.toggle_pause();
                }
                self.selection = 0;
                // Pausing never stops the loop — it keeps ticking and finds
                // nothing to do — so resuming only has to restore the clock.
                self.last_tick = Instant::now();
                self.drain_announcement();
                cx.notify();
                // The loop re-reads its interval every step, so it picks the
                // playing rate back up on its own within a tenth of a second.
            }

            Command::SaveScore => self.save_pending_score(cx),

            Command::CycleAccent => {
                self.settings.accent = self.settings.accent.next();
                self.persist_settings(cx);
            }
            Command::CycleAppearance => {
                self.settings.appearance = self.settings.appearance.next();
                self.persist_settings(cx);
            }
            // Activating a slider with Return does nothing: a slider is moved,
            // not pressed. The arrow keys and the pointer are what change it.
            Command::AdjustWindowOpacity | Command::AdjustPieceOpacity => {}
            Command::ToggleGhostPiece => {
                self.settings.show_ghost_piece = !self.settings.show_ghost_piece;
                self.persist_settings(cx);
            }
            Command::ToggleHighContrast => {
                self.settings.high_contrast = !self.settings.high_contrast;
                self.persist_settings(cx);
            }
            Command::ToggleReduceMotion => {
                self.settings.reduce_motion = !self.settings.reduce_motion;
                self.persist_settings(cx);
            }
            Command::ResetSettings => {
                if let Err(error) = self.settings.reset() {
                    self.report(format!("No se pudieron guardar los ajustes: {error}"));
                } else {
                    self.announcement =
                        SharedString::from("Ajustes restablecidos a los valores por defecto.");
                }
                cx.notify();
            }

            Command::AskToClearScores => {
                self.confirming_clear = true;
                self.selection = 1;
                self.announcement = SharedString::from(
                    "Confirmá si querés borrar los récords guardados. No se puede deshacer.",
                );
                cx.notify();
            }
            Command::ConfirmClearScores => {
                match self.scores.clear() {
                    Ok(()) => {
                        self.announcement = SharedString::from("Récords borrados.");
                    }
                    Err(error) => {
                        self.report(format!("No se pudieron borrar los récords: {error}"));
                    }
                }
                self.confirming_clear = false;
                self.selection = 0;
                cx.notify();
            }
            Command::CancelClearScores => {
                self.confirming_clear = false;
                self.selection = 0;
                self.announcement = SharedString::from("Los récords siguen guardados.");
                cx.notify();
            }
        }
    }

    fn save_pending_score(&mut self, cx: &mut Context<Self>) {
        let Some(mut entry) = self.pending_score.take() else {
            return;
        };
        entry.name = sanitize_name(&self.player_name);

        match self.scores.insert(entry.clone()) {
            Some(position) => {
                if let Err(error) = self.scores.save() {
                    self.report(format!("No se pudo guardar el récord: {error}"));
                    // The record is in the table in memory; say so rather than
                    // implying it is safely on disk.
                } else {
                    self.announcement = SharedString::from(format!(
                        "Récord guardado en el puesto {}.",
                        position + 1
                    ));
                }
            }
            None => {
                self.announcement =
                    SharedString::from("El puntaje ya no entra en los diez mejores.");
            }
        }
        self.selection = 0;
        cx.notify();
    }

    fn persist_settings(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.settings.save() {
            self.report(format!("No se pudieron guardar los ajustes: {error}"));
        }
        cx.notify();
    }

    fn report(&mut self, message: String) {
        log::warn!("{message}");
        self.announcement = SharedString::from(message.clone());
        self.notice = Some(SharedString::from(message));
    }

    /// How many points one arrow key press moves a slider.
    const SLIDER_STEP: i32 = 5;

    /// Whether `command` is a slider rather than something to press.
    fn is_slider(command: Command) -> bool {
        matches!(
            command,
            Command::AdjustWindowOpacity | Command::AdjustPieceOpacity
        )
    }

    /// Handles a press on one of the rendered controls.
    ///
    /// A press moves the selection to that control. Pressing a slider starts a
    /// drag; pressing anything else runs it.
    pub fn on_control_pressed(
        &mut self,
        command: Command,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.commands().iter().position(|other| *other == command) {
            self.selection = index;
        }

        if Self::is_slider(command) {
            self.slider_drag = Some((command, event.position.x, self.slider_value(command)));
            cx.stop_propagation();
            cx.notify();
            return;
        }

        self.run(command, window, cx);
    }

    /// Moves the slider under a drag.
    pub fn on_slider_dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some((command, start_x, start_value)) = self.slider_drag else {
            return;
        };
        let travelled = f32::from(event.position.x - start_x) / SLIDER_TRACK_WIDTH;
        let moved = (travelled * f32::from(Opacity::MAX)).round() as i32;
        self.set_slider_value(command, start_value.adjusted(moved), cx);
        cx.stop_propagation();
    }

    /// Ends a drag and writes the result to disk.
    ///
    /// Saving happens here rather than on every movement, so one drag across
    /// the track writes the settings file once instead of a hundred times.
    pub fn on_slider_released(&mut self, cx: &mut Context<Self>) {
        if self.slider_drag.take().is_none() {
            return;
        }
        self.persist_settings(cx);
    }

    fn slider_value(&self, command: Command) -> Opacity {
        match command {
            Command::AdjustWindowOpacity => self.settings.window_opacity,
            _ => self.settings.piece_opacity,
        }
    }

    fn set_slider_value(&mut self, command: Command, value: Opacity, cx: &mut Context<Self>) {
        let slot = match command {
            Command::AdjustWindowOpacity => &mut self.settings.window_opacity,
            _ => &mut self.settings.piece_opacity,
        };
        if *slot == value {
            return;
        }
        *slot = value;
        self.announcement = SharedString::from(format!("{} por ciento.", value.percent()));
        cx.notify();
    }

    /// Moves the selected slider by `delta` points, if a slider is selected.
    ///
    /// Returns whether anything was adjusted, so the caller can fall back to
    /// moving the selection when it was not.
    fn adjust_selection(&mut self, delta: i32, cx: &mut Context<Self>) -> bool {
        let commands = self.commands();
        let Some(command) = commands.get(self.selection).copied() else {
            return false;
        };
        if !Self::is_slider(command) {
            return false;
        }
        let adjusted = self.slider_value(command).adjusted(delta);
        self.set_slider_value(command, adjusted, cx);
        self.persist_settings(cx);
        true
    }

    fn move_selection(&mut self, delta: i32, cx: &mut Context<Self>) {
        let count = self.commands().len();
        if count == 0 {
            return;
        }
        let count = count as i32;
        let current = self.selection as i32;
        self.selection = (current + delta).rem_euclid(count) as usize;
        cx.notify();
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if game.status() == Status::GameOver {
            return;
        }
        game.toggle_pause();
        self.release_all_keys();
        self.selection = 0;
        self.last_tick = Instant::now();
        self.drain_announcement();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The operating system's own key repeat is ignored: the game times its
        // repeats itself so that a held arrow slides the piece at a playable
        // rate rather than at the system's typing rate.
        if event.is_held {
            return;
        }
        let key = event.keystroke.key.as_str();

        if key == "escape" {
            self.on_escape(cx);
            return;
        }

        if self.is_in_play() {
            self.on_gameplay_key(key, cx);
            return;
        }

        // While a name is being typed the space bar belongs to the name, not to
        // the menu, or no player could ever enter a name with a space in it.
        let is_typing_name = self.is_typing_name();

        match key {
            "up" => self.move_selection(-1, cx),
            "down" => self.move_selection(1, cx),
            // On a slider the horizontal keys move the value; everywhere else
            // they move the selection, as they always have.
            "left" => {
                if !self.adjust_selection(-Self::SLIDER_STEP, cx) {
                    self.move_selection(-1, cx);
                }
            }
            "right" => {
                if !self.adjust_selection(Self::SLIDER_STEP, cx) {
                    self.move_selection(1, cx);
                }
            }
            "enter" => self.activate_selection(window, cx),
            "space" if !is_typing_name => self.activate_selection(window, cx),
            _ => self.on_name_key(event, cx),
        }
    }

    /// Whether keystrokes should go into the player's name.
    fn is_typing_name(&self) -> bool {
        self.screen == Screen::GameOver && self.pending_score.is_some()
    }

    fn on_escape(&mut self, cx: &mut Context<Self>) {
        match self.screen {
            Screen::Playing => self.toggle_pause(cx),
            Screen::Menu => {}
            Screen::Settings if self.confirming_clear => {
                self.confirming_clear = false;
                self.selection = 0;
                cx.notify();
            }
            _ => self.go_to(Screen::Menu, cx),
        }
    }

    fn on_gameplay_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(game) = self.game.as_mut() else {
            return;
        };

        let changed = match key {
            "left" | "right" => {
                let direction = if key == "left" { -1 } else { 1 };
                self.horizontal_direction = direction;
                self.horizontal_repeat.press();
                game.move_horizontally(direction)
            }
            "down" => {
                self.soft_drop_repeat.press();
                game.soft_drop()
            }
            "up" => game.rotate_clockwise(),
            "space" => {
                game.hard_drop();
                true
            }
            _ => false,
        };

        if changed {
            self.drain_announcement();
            // A hard drop clears lines right here rather than on the next tick,
            // so the highlight has to be picked up here too or the player sees
            // the stack fall before anything marks what went.
            self.capture_cleared_rows();
            cx.notify();
        }
    }

    /// Collects typed characters into the player's name on the game-over screen.
    ///
    /// This is a deliberately small text field, not a full input: it takes
    /// printable characters and backspace. Composed input from an input method
    /// is not handled, so a name typed that way will not appear.
    fn on_name_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if !self.is_typing_name() {
            return;
        }

        if event.keystroke.key == "backspace" {
            if self.player_name.pop().is_some() {
                cx.notify();
            }
            return;
        }

        // Anything with a command or control modifier is a shortcut, not text.
        if event.keystroke.modifiers.platform || event.keystroke.modifiers.control {
            return;
        }

        // The space bar reaches here only while a name is being typed, and not
        // every layout reports a character for it.
        let typed = match event.keystroke.key_char.as_deref() {
            Some(typed) => typed,
            None if event.keystroke.key == "space" => " ",
            None => return,
        };
        let printable: String = typed.chars().filter(|c| !c.is_control()).collect();
        if printable.is_empty() {
            return;
        }
        // The field is capped here as well as on save, so the player sees the
        // limit instead of silently losing the end of their name later.
        let room = tetris_core::persistence::scores::MAX_NAME_LENGTH
            .saturating_sub(self.player_name.chars().count());
        if room == 0 {
            return;
        }
        self.player_name.extend(printable.chars().take(room));
        cx.notify();
    }

    fn on_key_up(&mut self, event: &KeyUpEvent, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "left" | "right" => {
                let direction = if event.keystroke.key == "left" { -1 } else { 1 };
                // Releasing the key the player is no longer holding must not
                // cancel a hold they started afterwards in the other direction.
                if self.horizontal_direction == direction {
                    self.horizontal_repeat.release();
                    self.horizontal_direction = 0;
                }
            }
            "down" => self.soft_drop_repeat.release(),
            _ => {}
        }
        let _ = cx;
    }
}

impl Focusable for TetrisApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TetrisApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(&self.settings, self.system_is_dark);
        // Every size in the interface comes from the window, so the game is as
        // usable in a narrow column beside something else as it is filling the
        // screen.
        let metrics = Metrics::for_viewport(window.viewport_size());

        // A held key cannot be released while another application has the
        // keyboard, so a piece would otherwise keep sliding after the player
        // switches away.
        if !window.is_window_active() && self.horizontal_direction != 0 {
            self.release_all_keys();
        }

        let content = match self.screen {
            Screen::Menu => screens::menu(self, &theme, &metrics, cx),
            Screen::Playing => screens::playing(self, &theme, &metrics, cx),
            Screen::GameOver => screens::game_over(self, &theme, &metrics, cx),
            Screen::Scores => screens::scores(self, &theme, &metrics, cx),
            Screen::Settings => screens::settings(self, &theme, &metrics, cx),
        };

        div()
            .id("tetris")
            .role(Role::Application)
            .aria_label("Tetris")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| this.on_key_up(event, cx)))
            // A drag is tracked from the window, not from the track: once the
            // pointer leaves the slider the control would stop hearing about it,
            // and the knob would stick halfway across.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.on_slider_dragged(event, cx)
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_slider_released(cx)),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.on_slider_released(cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            // The window itself is transparent and blurred by the compositor.
            // Rounding this sheet is what gives the window its rounded corners:
            // outside the curve there is nothing painted, so the blurred desktop
            // shows through.
            .rounded(px(16.0))
            .border_1()
            .border_color(theme.hairline)
            // One tint for the whole window, drawn once. Repeating it per panel
            // would multiply the shading work across the display's four million
            // pixels for no visible gain.
            .bg(linear_gradient(
                160.0,
                linear_color_stop(theme.glass_top, 0.0),
                linear_color_stop(theme.glass_bottom, 1.0),
            ))
            .text_color(theme.text)
            .child(content)
            .child(live_region(self.announcement.clone()))
    }
}

/// Whether a system appearance is one of the dark ones.
fn is_dark_appearance(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// An off-screen region whose text is read aloud when it changes.
fn live_region(announcement: SharedString) -> impl IntoElement {
    div()
        .id("live-region")
        .role(Role::Status)
        .aria_label(announcement)
        // Positioned off-screen rather than hidden: an element with no size is
        // skipped by some assistive technology, which would silence the
        // announcements entirely.
        .absolute()
        .left(px(-10_000.0))
        .top(px(-10_000.0))
        .w(px(1.0))
        .h(px(1.0))
}

/// Wording for an announcement.
fn describe(announcement: Announcement) -> String {
    match announcement {
        Announcement::LinesCleared { rows, points } => {
            let name = match rows {
                1 => "Una línea",
                2 => "Doble",
                3 => "Triple",
                _ => "¡Tetris!",
            };
            format!("{name}. {points} puntos.")
        }
        Announcement::LevelReached { level } => format!("Nivel {level}."),
        Announcement::Paused => "Pausa.".to_owned(),
        Announcement::Resumed => "Partida reanudada.".to_owned(),
        Announcement::GameOver { score } => {
            format!("Fin de la partida. Puntaje final {score}.")
        }
    }
}
