//! The playfield: a fixed grid of locked cells, plus the queries the rules need
//! to decide whether a piece fits and which rows are complete.

use crate::game::tetromino::{self, PieceKind, Rotation};

/// Playfield width in cells. Ten columns is the width of every standard Tetris.
pub const BOARD_WIDTH: usize = 10;

/// Rows the player can see.
pub const VISIBLE_HEIGHT: usize = 20;

/// Rows above the visible field where pieces spawn.
///
/// Pieces appear here and become visible as they fall, which is what gives the
/// player a moment to react to a new piece instead of it popping into the field.
pub const BUFFER_HEIGHT: usize = 2;

/// Total addressable rows, buffer included. Row 0 is the top of the buffer.
pub const TOTAL_HEIGHT: usize = VISIBLE_HEIGHT + BUFFER_HEIGHT;

/// Column the rotation bounding box starts at on spawn.
///
/// With a 3-wide box this fills columns 3..=5 and with the 4-wide `I` box
/// columns 3..=6, which is the standard spawn placement.
pub const SPAWN_COLUMN: i32 = 3;

/// A piece in play: its shape, orientation, and bounding-box position on the
/// playfield.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ActivePiece {
    pub kind: PieceKind,
    pub rotation: Rotation,
    /// Playfield column the bounding box's left edge sits at.
    pub column: i32,
    /// Playfield row the bounding box's top edge sits at.
    pub row: i32,
}

impl ActivePiece {
    /// A piece of `kind` placed at the standard spawn position.
    pub fn spawned(kind: PieceKind) -> Self {
        Self {
            kind,
            rotation: Rotation::Spawn,
            column: SPAWN_COLUMN,
            row: 0,
        }
    }

    /// Absolute playfield coordinates of the piece's four filled cells.
    ///
    /// Rows may be negative or beyond the field while a move is being tested;
    /// [`Board::accepts`] is what decides whether such a placement is legal.
    pub fn occupied_cells(&self) -> [(i32, i32); 4] {
        let mut cells = tetromino::cells(self.kind, self.rotation);
        for cell in &mut cells {
            cell.0 += self.column;
            cell.1 += self.row;
        }
        cells
    }

    /// The same piece shifted by `(columns, rows)`.
    pub fn translated(&self, columns: i32, rows: i32) -> Self {
        Self {
            column: self.column + columns,
            row: self.row + rows,
            ..*self
        }
    }
}

/// The grid of locked cells.
///
/// `None` is an empty cell; `Some(kind)` remembers which piece locked there so
/// the renderer can keep each block's colour after it lands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    cells: [[Option<PieceKind>; BOARD_WIDTH]; TOTAL_HEIGHT],
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    /// An empty playfield.
    pub fn new() -> Self {
        Self {
            cells: [[None; BOARD_WIDTH]; TOTAL_HEIGHT],
        }
    }

    /// The piece locked at `(column, row)`, if any.
    ///
    /// Out-of-range coordinates read as empty so callers can probe freely.
    pub fn cell(&self, column: i32, row: i32) -> Option<PieceKind> {
        let column = usize::try_from(column).ok()?;
        let row = usize::try_from(row).ok()?;
        self.cells.get(row)?.get(column).copied().flatten()
    }

    /// Whether `piece` sits entirely within the field and clear of locked cells.
    pub fn accepts(&self, piece: &ActivePiece) -> bool {
        piece.occupied_cells().into_iter().all(|(column, row)| {
            let within_columns = (0..BOARD_WIDTH as i32).contains(&column);
            let within_rows = (0..TOTAL_HEIGHT as i32).contains(&row);
            within_columns && within_rows && self.cell(column, row).is_none()
        })
    }

    /// Writes `piece` into the grid as locked cells.
    ///
    /// Cells outside the grid are skipped rather than rejected: the caller has
    /// already validated the placement through [`Board::accepts`], and skipping
    /// keeps a lock from ever panicking mid-game.
    pub fn lock(&mut self, piece: &ActivePiece) {
        for (column, row) in piece.occupied_cells() {
            let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
                continue;
            };
            if let Some(cell) = self.cells.get_mut(row).and_then(|row| row.get_mut(column)) {
                *cell = Some(piece.kind);
            }
        }
    }

    /// Removes every complete row and collapses the rows above into the gap.
    ///
    /// Returns the rows that were cleared, as they were indexed *before* the
    /// collapse. The caller needs those original positions to show the player
    /// which lines went: once the stack has fallen, nothing on the board says
    /// where they used to be.
    ///
    /// The returned vector does not allocate when nothing was cleared, which is
    /// the overwhelmingly common case.
    pub fn clear_complete_rows(&mut self) -> Vec<usize> {
        let mut write_row = TOTAL_HEIGHT;
        let mut cleared = Vec::new();

        for read_row in (0..TOTAL_HEIGHT).rev() {
            if self.cells[read_row].iter().all(Option::is_some) {
                cleared.push(read_row);
            } else {
                write_row -= 1;
                self.cells[write_row] = self.cells[read_row];
            }
        }

        for row in self.cells.iter_mut().take(write_row) {
            *row = [None; BOARD_WIDTH];
        }

        cleared
    }

}

#[cfg(test)]
impl Board {
    /// Fills `row` except for `gap_column`, so a test can set up a stack one
    /// cell short of a line clear.
    pub(crate) fn fill_row_leaving_gap(&mut self, row: usize, gap_column: usize) {
        for (column, cell) in self.cells[row].iter_mut().enumerate() {
            if column != gap_column {
                *cell = Some(PieceKind::I);
            }
        }
    }

    /// Locks a single cell, for building a stack cheaply in tests.
    pub(crate) fn set_cell(&mut self, column: usize, row: usize, kind: PieceKind) {
        self.cells[row][column] = Some(kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_row(board: &mut Board, row: usize, kind: PieceKind) {
        board.cells[row] = [Some(kind); BOARD_WIDTH];
    }

    #[test]
    fn an_empty_board_accepts_every_spawned_piece() {
        let board = Board::new();
        for kind in PieceKind::ALL {
            assert!(board.accepts(&ActivePiece::spawned(kind)), "{kind:?}");
        }
    }

    #[test]
    fn a_piece_pushed_past_an_edge_is_rejected() {
        let board = Board::new();
        let piece = ActivePiece::spawned(PieceKind::T);
        assert!(!board.accepts(&piece.translated(-SPAWN_COLUMN - 1, 0)));
        assert!(!board.accepts(&piece.translated(BOARD_WIDTH as i32, 0)));
        assert!(!board.accepts(&piece.translated(0, TOTAL_HEIGHT as i32)));
    }

    #[test]
    fn a_piece_overlapping_a_locked_cell_is_rejected() {
        let mut board = Board::new();
        let resting = ActivePiece {
            kind: PieceKind::O,
            rotation: Rotation::Spawn,
            column: SPAWN_COLUMN,
            row: 5,
        };
        board.lock(&resting);
        assert!(!board.accepts(&resting));
    }


    #[test]
    fn clearing_four_rows_at_once_reports_a_tetris() {
        let mut board = Board::new();
        for row in TOTAL_HEIGHT - 4..TOTAL_HEIGHT {
            fill_row(&mut board, row, PieceKind::I);
        }
        assert_eq!(board.clear_complete_rows().len(), 4);
        assert_eq!(board, Board::new());
    }

    #[test]
    fn clearing_a_row_drops_the_rows_above_it_by_one() {
        let mut board = Board::new();
        let bottom = TOTAL_HEIGHT - 1;
        fill_row(&mut board, bottom, PieceKind::I);
        board.cells[bottom - 1][0] = Some(PieceKind::T);

        assert_eq!(board.clear_complete_rows(), vec![bottom]);
        assert_eq!(board.cell(0, bottom as i32), Some(PieceKind::T));
        assert_eq!(board.cell(1, bottom as i32), None);
    }

    #[test]
    fn clearing_non_adjacent_rows_keeps_the_survivors_in_order() {
        let mut board = Board::new();
        let bottom = TOTAL_HEIGHT - 1;
        fill_row(&mut board, bottom, PieceKind::I);
        fill_row(&mut board, bottom - 2, PieceKind::I);
        board.cells[bottom - 1][3] = Some(PieceKind::S);
        board.cells[bottom - 3][7] = Some(PieceKind::Z);

        // Reported bottom-up, exactly where the two rows sat before the collapse.
        assert_eq!(board.clear_complete_rows(), vec![bottom, bottom - 2]);
        assert_eq!(board.cell(3, bottom as i32), Some(PieceKind::S));
        assert_eq!(board.cell(7, bottom as i32 - 1), Some(PieceKind::Z));
    }

    #[test]
    fn reading_outside_the_grid_is_empty_rather_than_a_panic() {
        let board = Board::new();
        assert_eq!(board.cell(-1, 0), None);
        assert_eq!(board.cell(0, -1), None);
        assert_eq!(board.cell(BOARD_WIDTH as i32, 0), None);
        assert_eq!(board.cell(0, TOTAL_HEIGHT as i32), None);
    }
}
