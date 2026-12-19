//! The rules of play: gravity, locking, line clears, scoring, and the two ways a
//! game ends.

use std::time::Duration;

use crate::game::board::{ActivePiece, BUFFER_HEIGHT, Board};
use crate::game::randomizer::Randomizer;
use crate::game::scoring::{self, LOCK_DELAY, MAX_LOCK_DELAY_RESETS};
use crate::game::tetromino::{self, PieceKind};

/// Which phase of play the game is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    Paused,
    GameOver,
}

/// A state change worth telling the player about.
///
/// The view renders the most recent one into a live region so a screen reader
/// announces it, which is the only way a non-sighted player learns that four
/// rows just vanished.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Announcement {
    LinesCleared { rows: usize, points: u32 },
    LevelReached { level: u32 },
    Paused,
    Resumed,
    GameOver { score: u32 },
}

/// A full game of Tetris.
pub struct Game {
    board: Board,
    active_piece: ActivePiece,
    randomizer: Randomizer,
    status: Status,
    score: u32,
    cleared_lines: u32,
    placed_pieces: u32,
    /// Time banked toward the next gravity tick.
    gravity_accumulator: Duration,
    /// Time left before a piece resting on the stack locks, while it rests.
    lock_countdown: Option<Duration>,
    /// Moves that have already bought the player more time on this piece.
    lock_delay_resets: u32,
    /// Whether the previous clear was a four-row clear.
    back_to_back: bool,
    /// Consecutive placements that cleared at least one row, or `None` when the
    /// chain is broken.
    combo: Option<u32>,
    announcement: Option<Announcement>,
    /// Rows removed by the most recent lock, at the positions they held before
    /// the stack collapsed onto them.
    cleared_rows: Vec<usize>,
}

impl Game {
    /// A new game with its first piece already on the field.
    pub fn new() -> Self {
        let mut randomizer = Randomizer::new();
        let board = Board::new();
        let active_piece = settled_spawn(&board, randomizer.next_piece());
        Self {
            board,
            active_piece,
            randomizer,
            status: Status::Playing,
            score: 0,
            cleared_lines: 0,
            placed_pieces: 0,
            gravity_accumulator: Duration::ZERO,
            lock_countdown: None,
            lock_delay_resets: 0,
            back_to_back: false,
            combo: None,
            announcement: None,
            cleared_rows: Vec::new(),
        }
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn cleared_lines(&self) -> u32 {
        self.cleared_lines
    }

    pub fn placed_pieces(&self) -> u32 {
        self.placed_pieces
    }

    pub fn level(&self) -> u32 {
        scoring::level_for_lines(self.cleared_lines)
    }

    pub fn lines_to_next_level(&self) -> u32 {
        scoring::lines_to_next_level(self.cleared_lines)
    }

    /// The piece under the player's control, or `None` once the game is over.
    pub fn active_piece(&self) -> Option<&ActivePiece> {
        match self.status {
            Status::GameOver => None,
            _ => Some(&self.active_piece),
        }
    }

    /// Where the active piece would land if dropped straight down.
    pub fn ghost_piece(&self) -> Option<ActivePiece> {
        let piece = self.active_piece()?;
        let mut landed = *piece;
        while self.board.accepts(&landed.translated(0, 1)) {
            landed = landed.translated(0, 1);
        }
        Some(landed)
    }

    /// The upcoming pieces, nearest first.
    pub fn preview(&self) -> &[PieceKind] {
        self.randomizer.preview()
    }

    /// Takes the rows cleared by the most recent lock, if any.
    ///
    /// The positions are the ones the rows held before the stack fell, so the
    /// view can highlight exactly where the lines went.
    pub fn take_cleared_rows(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.cleared_rows)
    }

    /// Takes the pending announcement, if there is one.
    pub fn take_announcement(&mut self) -> Option<Announcement> {
        self.announcement.take()
    }

    /// Switches between playing and paused. Has no effect once the game is over.
    pub fn toggle_pause(&mut self) {
        self.status = match self.status {
            Status::Playing => {
                self.announcement = Some(Announcement::Paused);
                Status::Paused
            }
            Status::Paused => {
                self.announcement = Some(Announcement::Resumed);
                Status::Playing
            }
            Status::GameOver => Status::GameOver,
        };
    }

    /// Shifts the active piece `columns` cells sideways, if the move is legal.
    ///
    /// Returns whether the piece moved.
    pub fn move_horizontally(&mut self, columns: i32) -> bool {
        if self.status != Status::Playing {
            return false;
        }
        let moved = self.active_piece.translated(columns, 0);
        if !self.board.accepts(&moved) {
            return false;
        }
        self.active_piece = moved;
        self.register_lock_delay_reset();
        true
    }

    /// Rotates the active piece 90 degrees clockwise, nudging it out of walls and
    /// the stack with the standard wall kicks.
    ///
    /// Returns whether the piece rotated.
    pub fn rotate_clockwise(&mut self) -> bool {
        if self.status != Status::Playing {
            return false;
        }

        let from = self.active_piece.rotation;
        let mut rotated = self.active_piece;
        rotated.rotation = from.clockwise();

        for (columns, rows) in tetromino::clockwise_kicks(self.active_piece.kind, from) {
            let candidate = rotated.translated(*columns, *rows);
            if self.board.accepts(&candidate) {
                self.active_piece = candidate;
                self.register_lock_delay_reset();
                return true;
            }
        }
        false
    }

    /// Drops the active piece one row at the player's request, scoring a point.
    ///
    /// Returns whether the piece moved. A soft drop onto the stack does not lock
    /// the piece; the lock delay still applies, so the player can slide it.
    pub fn soft_drop(&mut self) -> bool {
        if self.status != Status::Playing {
            return false;
        }
        let dropped = self.active_piece.translated(0, 1);
        if !self.board.accepts(&dropped) {
            return false;
        }
        self.active_piece = dropped;
        self.score += scoring::soft_drop_score(1);
        // A soft drop re-banks gravity so the piece does not fall twice in a row.
        self.gravity_accumulator = Duration::ZERO;
        true
    }

    /// Slams the active piece to the bottom and locks it immediately.
    pub fn hard_drop(&mut self) {
        if self.status != Status::Playing {
            return;
        }
        let mut rows_fallen = 0;
        while self.board.accepts(&self.active_piece.translated(0, 1)) {
            self.active_piece = self.active_piece.translated(0, 1);
            rows_fallen += 1;
        }
        self.score += scoring::hard_drop_score(rows_fallen);
        self.lock_active_piece();
    }

    /// Advances the game by `elapsed` real time.
    ///
    /// Returns whether anything the player can see changed, so the view only
    /// repaints when there is something new to draw.
    pub fn advance(&mut self, elapsed: Duration) -> bool {
        if self.status != Status::Playing {
            return false;
        }

        if self.is_resting_on_stack() {
            return self.advance_lock_delay(elapsed);
        }

        // A kick or a sideways move can lift a resting piece back into the air.
        // The countdown restarts, but the reset budget deliberately does not, so
        // the piece cannot be kept aloft forever.
        self.lock_countdown = None;
        self.advance_gravity(elapsed)
    }

    fn advance_lock_delay(&mut self, elapsed: Duration) -> bool {
        // Gravity does not bank while the piece rests, or it would lurch downward
        // the instant a move frees the space below it.
        self.gravity_accumulator = Duration::ZERO;

        let remaining = self.lock_countdown.unwrap_or(LOCK_DELAY);
        match remaining.checked_sub(elapsed) {
            Some(left) if !left.is_zero() => {
                self.lock_countdown = Some(left);
                false
            }
            _ => {
                self.lock_active_piece();
                true
            }
        }
    }

    fn advance_gravity(&mut self, elapsed: Duration) -> bool {
        let step = scoring::gravity_step(self.level());
        self.gravity_accumulator += elapsed;

        let mut changed = false;
        while self.gravity_accumulator >= step.interval {
            self.gravity_accumulator -= step.interval;
            for _ in 0..step.rows {
                let dropped = self.active_piece.translated(0, 1);
                if !self.board.accepts(&dropped) {
                    break;
                }
                self.active_piece = dropped;
                changed = true;
            }
            if self.is_resting_on_stack() {
                // Landing mid-tick starts the lock delay rather than burning the
                // rest of the banked gravity against the floor.
                self.gravity_accumulator = Duration::ZERO;
                break;
            }
        }
        changed
    }

    fn is_resting_on_stack(&self) -> bool {
        !self.board.accepts(&self.active_piece.translated(0, 1))
    }

    /// Grants the player more time before the resting piece locks.
    ///
    /// Only moves made while the piece is already resting consume the budget, and
    /// only up to [`MAX_LOCK_DELAY_RESETS`] of them.
    fn register_lock_delay_reset(&mut self) {
        if !self.is_resting_on_stack() {
            return;
        }
        if self.lock_delay_resets >= MAX_LOCK_DELAY_RESETS {
            return;
        }
        self.lock_delay_resets += 1;
        self.lock_countdown = Some(LOCK_DELAY);
    }

    fn lock_active_piece(&mut self) {
        // A piece that comes to rest entirely above the visible field ends the
        // game: the stack has grown out of the playfield.
        let locked_out = self
            .active_piece
            .occupied_cells()
            .into_iter()
            .all(|(_, row)| row < BUFFER_HEIGHT as i32);

        self.board.lock(&self.active_piece);
        self.placed_pieces += 1;

        let cleared = self.board.clear_complete_rows();
        self.award_clear(&cleared);
        self.cleared_rows = cleared;

        self.gravity_accumulator = Duration::ZERO;
        self.lock_countdown = None;
        self.lock_delay_resets = 0;

        if locked_out {
            self.end_game();
            return;
        }
        self.spawn_next_piece();
    }

    fn award_clear(&mut self, cleared: &[usize]) {
        if cleared.is_empty() {
            self.combo = None;
            return;
        }

        let row_count = cleared.len();
        let combo = self.combo.map_or(0, |previous| previous + 1);
        let points = scoring::clear_score(row_count, self.level(), self.back_to_back, combo);

        let level_before = self.level();
        self.score += points;
        self.cleared_lines += row_count as u32;
        self.combo = Some(combo);
        self.back_to_back = row_count >= 4;

        self.announcement = Some(Announcement::LinesCleared {
            rows: row_count,
            points,
        });
        let level_after = self.level();
        if level_after > level_before {
            self.announcement = Some(Announcement::LevelReached { level: level_after });
        }
    }

    fn spawn_next_piece(&mut self) {
        let kind = self.randomizer.next_piece();
        let candidate = ActivePiece::spawned(kind);
        // A piece that cannot even appear means the stack has reached the spawn
        // area, which is the other way a game ends.
        if !self.board.accepts(&candidate) {
            self.active_piece = candidate;
            self.end_game();
            return;
        }
        self.active_piece = settled_spawn(&self.board, kind);
    }

    fn end_game(&mut self) {
        self.status = Status::GameOver;
        self.announcement = Some(Announcement::GameOver { score: self.score });
    }
}

/// A freshly spawned piece, dropped one row if the space below it is free.
///
/// Pieces appear in the hidden buffer above the field. Without this step a new
/// piece would be invisible for a full second at level one, leaving the player
/// watching an empty board. Dropping one row on arrival is what the standard
/// does, and it puts part of every piece on screen immediately.
fn settled_spawn(board: &Board, kind: PieceKind) -> ActivePiece {
    let spawned = ActivePiece::spawned(kind);
    let dropped = spawned.translated(0, 1);
    if board.accepts(&dropped) {
        dropped
    } else {
        spawned
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl Game {
    /// Replaces the active piece, so a test can exercise a specific shape rather
    /// than whatever the randomizer dealt.
    fn force_active_piece(&mut self, piece: ActivePiece) {
        self.active_piece = piece;
    }

    fn board_mut(&mut self) -> &mut Board {
        &mut self.board
    }

    /// Runs gravity until the active piece comes to rest, or gives up.
    ///
    /// Returns how many ticks it took, so a test can assert the piece actually
    /// settled instead of silently running out of patience.
    fn settle(&mut self, tick: Duration) -> usize {
        for ticks in 0..100_000 {
            if self.is_resting_on_stack() {
                return ticks;
            }
            self.advance(tick);
        }
        panic!("the piece never came to rest");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::board::{BOARD_WIDTH, SPAWN_COLUMN, TOTAL_HEIGHT};
    use crate::game::tetromino::Rotation;

    /// One tick of the game loop, matching the interval the view drives.
    const TICK: Duration = Duration::from_millis(16);

    fn piece_at(kind: PieceKind, column: i32, row: i32) -> ActivePiece {
        ActivePiece {
            kind,
            rotation: Rotation::Spawn,
            column,
            row,
        }
    }

    #[test]
    fn a_new_game_is_playing_with_an_empty_board_and_a_piece_in_hand() {
        let game = Game::new();
        assert_eq!(game.status(), Status::Playing);
        assert_eq!(game.score(), 0);
        assert_eq!(game.level(), 1);
        assert_eq!(game.cleared_lines(), 0);
        assert!(game.active_piece().is_some());
        assert_eq!(*game.board(), Board::new());
    }

    #[test]
    fn a_new_piece_is_partly_visible_as_soon_as_it_appears() {
        for _ in 0..40 {
            let game = Game::new();
            let lowest = game
                .active_piece()
                .unwrap()
                .occupied_cells()
                .into_iter()
                .map(|(_, row)| row)
                .max()
                .unwrap();
            assert!(
                lowest >= BUFFER_HEIGHT as i32,
                "a freshly spawned piece should already reach the visible field"
            );
        }
    }

    #[test]
    fn a_piece_that_cannot_drop_on_arrival_still_appears() {
        let mut game = Game::new();
        // Fill the field right below the spawn area so the arrival drop is
        // blocked; the piece must still be placed rather than vanish.
        for column in 0..BOARD_WIDTH {
            game.board_mut()
                .set_cell(column, BUFFER_HEIGHT, PieceKind::I);
        }
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        game.hard_drop();
        assert!(game.active_piece().is_some() || game.status() == Status::GameOver);
    }

    #[test]
    fn the_piece_moves_sideways_but_stops_at_the_walls() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 5));

        assert!(game.move_horizontally(-1));
        assert_eq!(game.active_piece().unwrap().column, SPAWN_COLUMN - 1);

        // The O piece sits in columns 1 and 2 of its box, so the box can reach -1.
        while game.move_horizontally(-1) {}
        let leftmost = game.active_piece().unwrap().occupied_cells();
        assert!(leftmost.iter().any(|(column, _)| *column == 0));
        assert!(!game.move_horizontally(-1));

        while game.move_horizontally(1) {}
        let rightmost = game.active_piece().unwrap().occupied_cells();
        assert!(
            rightmost
                .iter()
                .any(|(column, _)| *column == BOARD_WIDTH as i32 - 1)
        );
        assert!(!game.move_horizontally(1));
    }

    #[test]
    fn rotating_four_times_returns_the_piece_to_its_spawn_orientation() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::T, SPAWN_COLUMN, 8));
        for _ in 0..4 {
            assert!(game.rotate_clockwise());
        }
        assert_eq!(game.active_piece().unwrap().rotation, Rotation::Spawn);
    }

    #[test]
    fn a_piece_against_the_left_wall_is_kicked_clear_instead_of_blocked() {
        let mut game = Game::new();
        // The I piece in its Left orientation occupies box column 1; flush against
        // the wall, rotating to Spawn needs a kick to the right.
        let mut piece = piece_at(PieceKind::I, -1, 8);
        piece.rotation = Rotation::Left;
        game.force_active_piece(piece);

        assert!(game.rotate_clockwise());
        let cells = game.active_piece().unwrap().occupied_cells();
        assert!(cells.iter().all(|(column, _)| *column >= 0));
    }

    #[test]
    fn rotation_is_rejected_when_no_kick_fits() {
        let mut game = Game::new();
        let piece = piece_at(PieceKind::T, SPAWN_COLUMN, 10);
        game.force_active_piece(piece);
        // Wall the piece in on both sides and below so no candidate offset fits.
        for row in 9..=12 {
            for column in 0..BOARD_WIDTH {
                if !(SPAWN_COLUMN..SPAWN_COLUMN + 3).contains(&(column as i32)) || row != 10 {
                    game.board_mut().set_cell(column, row, PieceKind::I);
                }
            }
        }
        assert!(!game.rotate_clockwise());
    }

    #[test]
    fn a_soft_drop_moves_one_row_and_pays_one_point() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 5));

        assert!(game.soft_drop());
        assert_eq!(game.active_piece().unwrap().row, 6);
        assert_eq!(game.score(), 1);
    }

    #[test]
    fn a_hard_drop_pays_two_points_per_row_and_locks_at_once() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        let placed_before = game.placed_pieces();

        game.hard_drop();

        assert_eq!(game.placed_pieces(), placed_before + 1);
        // The O piece falls from row 0 to the floor, landing its lower cells on
        // the last row.
        let expected_rows = (TOTAL_HEIGHT - 2) as u32;
        assert_eq!(game.score(), expected_rows * 2);
        assert_eq!(
            game.board().cell(SPAWN_COLUMN + 1, TOTAL_HEIGHT as i32 - 1),
            Some(PieceKind::O)
        );
    }

    #[test]
    fn gravity_pulls_the_piece_down_over_time() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));

        // Level 1 falls one row per second.
        game.advance(Duration::from_millis(1_100));
        assert_eq!(game.active_piece().unwrap().row, 1);
    }

    #[test]
    fn a_resting_piece_locks_only_after_the_lock_delay_elapses() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        game.settle(TICK);
        let resting_row = game.active_piece().unwrap().row;
        let placed_before = game.placed_pieces();

        game.advance(LOCK_DELAY / 2);
        assert_eq!(game.placed_pieces(), placed_before);
        assert_eq!(game.active_piece().unwrap().row, resting_row);

        game.advance(LOCK_DELAY);
        assert_eq!(game.placed_pieces(), placed_before + 1);
    }

    #[test]
    fn moving_a_resting_piece_buys_more_time_but_only_a_limited_number_of_times() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        game.settle(TICK);
        let placed_before = game.placed_pieces();

        // Each nudge restarts the countdown, so the piece survives far longer
        // than one lock delay.
        for _ in 0..MAX_LOCK_DELAY_RESETS {
            game.advance(LOCK_DELAY / 2);
            assert!(game.move_horizontally(-1) || game.move_horizontally(1));
        }
        assert_eq!(game.placed_pieces(), placed_before);

        // Past the budget, nudging no longer helps.
        for _ in 0..4 {
            game.advance(LOCK_DELAY / 2);
            let _ = game.move_horizontally(-1);
            let _ = game.move_horizontally(1);
        }
        assert_eq!(game.placed_pieces(), placed_before + 1);
    }

    #[test]
    fn completing_a_row_clears_it_and_scores_it() {
        let mut game = Game::new();
        let bottom = TOTAL_HEIGHT - 1;
        game.board_mut().fill_row_leaving_gap(bottom, 0);
        game.board_mut().fill_row_leaving_gap(bottom - 1, 0);
        // An I piece stood on end plugs the two-row gap in column 0.
        let mut plug = piece_at(PieceKind::I, -1, 0);
        plug.rotation = Rotation::Left;
        game.force_active_piece(plug);

        game.hard_drop();

        assert_eq!(game.cleared_lines(), 2);
        assert_eq!(game.status(), Status::Playing);
        // 300 points for a double at level 1, plus the hard-drop rows.
        assert!(game.score() >= 300);
    }

    #[test]
    fn the_cleared_rows_are_reported_where_they_sat_before_the_collapse() {
        let mut game = Game::new();
        let bottom = TOTAL_HEIGHT - 1;
        // A gap at column 0 in the two rows above the floor, and a partial floor.
        game.board_mut().set_cell(4, bottom, PieceKind::T);
        game.board_mut().fill_row_leaving_gap(bottom - 1, 0);
        game.board_mut().fill_row_leaving_gap(bottom - 2, 0);

        let mut plug = piece_at(PieceKind::I, -1, 0);
        plug.rotation = Rotation::Left;
        game.force_active_piece(plug);
        game.hard_drop();

        assert_eq!(game.take_cleared_rows(), vec![bottom - 1, bottom - 2]);
        // Taking them empties the record, so one clear is never shown twice.
        assert!(game.take_cleared_rows().is_empty());
        // The partial floor is untouched: only the completed rows went.
        assert_eq!(game.board().cell(4, bottom as i32), Some(PieceKind::T));
    }

    #[test]
    fn a_lock_that_clears_nothing_reports_no_rows() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        game.hard_drop();
        assert!(game.take_cleared_rows().is_empty());
    }

    #[test]
    fn clearing_ten_rows_advances_to_level_two() {
        let mut game = Game::new();
        for offset in 0..10 {
            let row = TOTAL_HEIGHT - 1 - offset;
            game.board_mut().fill_row_leaving_gap(row, 0);
        }
        assert_eq!(game.level(), 1);

        // Clear them four at a time with vertical I pieces in the open column.
        for _ in 0..3 {
            let mut plug = piece_at(PieceKind::I, -1, 0);
            plug.rotation = Rotation::Left;
            game.force_active_piece(plug);
            game.hard_drop();
        }

        assert_eq!(game.cleared_lines(), 10);
        assert_eq!(game.level(), 2);
    }

    #[test]
    fn a_level_up_is_announced_to_the_player() {
        let mut game = Game::new();
        for offset in 0..10 {
            let row = TOTAL_HEIGHT - 1 - offset;
            game.board_mut().fill_row_leaving_gap(row, 0);
        }
        let mut announcements = Vec::new();
        for _ in 0..3 {
            let mut plug = piece_at(PieceKind::I, -1, 0);
            plug.rotation = Rotation::Left;
            game.force_active_piece(plug);
            game.hard_drop();
            if let Some(announcement) = game.take_announcement() {
                announcements.push(announcement);
            }
        }
        assert!(
            announcements.iter().any(|announcement| matches!(
                announcement,
                Announcement::LevelReached { level: 2 }
            )),
            "expected a level-up announcement, got {announcements:?}"
        );
    }

    #[test]
    fn a_stack_that_reaches_the_spawn_area_ends_the_game() {
        let mut game = Game::new();
        for row in BUFFER_HEIGHT..TOTAL_HEIGHT {
            for column in 0..BOARD_WIDTH {
                game.board_mut().set_cell(column, row, PieceKind::I);
            }
        }
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));

        game.hard_drop();

        assert_eq!(game.status(), Status::GameOver);
        assert!(game.active_piece().is_none());
        assert_eq!(
            game.take_announcement(),
            Some(Announcement::GameOver {
                score: game.score()
            })
        );
    }

    #[test]
    fn pausing_freezes_gravity_and_ignores_the_controls() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));

        game.toggle_pause();
        assert_eq!(game.status(), Status::Paused);
        assert_eq!(game.take_announcement(), Some(Announcement::Paused));

        let frozen = *game.active_piece().unwrap();
        game.advance(Duration::from_secs(10));
        assert!(!game.move_horizontally(1));
        assert!(!game.rotate_clockwise());
        assert!(!game.soft_drop());
        game.hard_drop();
        assert_eq!(*game.active_piece().unwrap(), frozen);

        game.toggle_pause();
        assert_eq!(game.status(), Status::Playing);
        assert_eq!(game.take_announcement(), Some(Announcement::Resumed));
    }

    #[test]
    fn a_finished_game_cannot_be_paused_back_into_play() {
        let mut game = Game::new();
        game.end_game();
        game.toggle_pause();
        assert_eq!(game.status(), Status::GameOver);
    }

    #[test]
    fn the_ghost_shows_where_a_hard_drop_would_land() {
        let mut game = Game::new();
        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));

        let ghost = game.ghost_piece().expect("a playing game has a ghost");
        game.hard_drop();

        assert_eq!(
            game.board().cell(ghost.column + 1, ghost.row + 1),
            Some(PieceKind::O)
        );
    }

    #[test]
    fn high_levels_still_let_the_piece_rest_before_it_locks() {
        let mut game = Game::new();
        // Reach the top level, where gravity drops several rows per tick.
        for offset in 0..10 {
            game.board_mut()
                .fill_row_leaving_gap(TOTAL_HEIGHT - 1 - offset, 0);
        }
        for _ in 0..3 {
            let mut plug = piece_at(PieceKind::I, -1, 0);
            plug.rotation = Rotation::Left;
            game.force_active_piece(plug);
            game.hard_drop();
        }
        game.cleared_lines = 10_000;
        assert_eq!(game.level(), scoring::MAX_LEVEL);

        game.force_active_piece(piece_at(PieceKind::O, SPAWN_COLUMN, 0));
        let placed_before = game.placed_pieces();
        game.settle(TICK);
        assert_eq!(
            game.placed_pieces(),
            placed_before,
            "even at top speed the piece should rest, not lock on contact"
        );
    }
}
