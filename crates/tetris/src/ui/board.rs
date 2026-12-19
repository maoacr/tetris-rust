//! Drawing the well, the falling piece, and the piece previews.
//!
//! The board is built as plain nested rows rather than absolutely positioned
//! blocks, and every block is a flat fill with a hairline outline. Both choices
//! are deliberate on this machine: the integrated GPU drives a 3072x1920 panel,
//! where per-block shadows and blurs cost far more fill rate than they are
//! worth, and flat rows let the layout engine place two hundred cells in one
//! pass.

use gpui::{Div, Pixels, Role, Stateful, div, prelude::*};
use tetris_core::game::board::{
    ActivePiece, BOARD_WIDTH, BUFFER_HEIGHT, Board, TOTAL_HEIGHT, VISIBLE_HEIGHT,
};
use tetris_core::game::tetromino::{self, PieceKind, Rotation};

use crate::ui::metrics::Metrics;
use crate::ui::theme::Theme;

/// What to draw in one cell of the well.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CellView {
    Empty,
    /// A locked block, or part of the falling piece.
    Filled(PieceKind),
    /// Part of the outline showing where the piece will land.
    Landing,
    /// Part of a line that has just been cleared.
    Clearing,
}

/// The visible rows of the well, with the falling piece, its landing preview,
/// and any lines that have just been cleared composited in.
fn compose(
    board: &Board,
    active: Option<&ActivePiece>,
    landing: Option<&ActivePiece>,
    clearing_rows: &[usize],
) -> Vec<[CellView; BOARD_WIDTH]> {
    let mut rows = vec![[CellView::Empty; BOARD_WIDTH]; VISIBLE_HEIGHT];

    for (visible_row, row) in rows.iter_mut().enumerate() {
        let board_row = (visible_row + BUFFER_HEIGHT) as i32;
        for (column, cell) in row.iter_mut().enumerate() {
            if let Some(kind) = board.cell(column as i32, board_row) {
                *cell = CellView::Filled(kind);
            }
        }
    }

    // The landing preview goes down first so the piece itself always wins where
    // the two overlap.
    if let Some(piece) = landing {
        write_piece(&mut rows, piece, CellView::Landing);
    }
    if let Some(piece) = active {
        write_piece(&mut rows, piece, CellView::Filled(piece.kind));
    }

    // The cleared bands go on top of everything. They mark where the lines were
    // before the stack fell onto them, which is the only way the player can see
    // which lines actually went.
    for board_row in clearing_rows {
        let Some(visible_row) = board_row.checked_sub(BUFFER_HEIGHT) else {
            continue;
        };
        if let Some(row) = rows.get_mut(visible_row) {
            *row = [CellView::Clearing; BOARD_WIDTH];
        }
    }

    rows
}

fn write_piece(rows: &mut [[CellView; BOARD_WIDTH]], piece: &ActivePiece, view: CellView) {
    for (column, row) in piece.occupied_cells() {
        // Cells still inside the spawn buffer are above the visible field.
        let Ok(visible_row) = usize::try_from(row - BUFFER_HEIGHT as i32) else {
            continue;
        };
        let Ok(column) = usize::try_from(column) else {
            continue;
        };
        if let Some(cell) = rows.get_mut(visible_row).and_then(|row| row.get_mut(column)) {
            *cell = view;
        }
    }
}

/// The well, with everything currently in play.
pub fn well(
    theme: &Theme,
    metrics: &Metrics,
    board: &Board,
    active: Option<&ActivePiece>,
    landing: Option<&ActivePiece>,
    clearing_rows: &[usize],
) -> Stateful<Div> {
    let rows = compose(board, active, landing, clearing_rows);
    let cell = metrics.cell;
    let gap = metrics.cell_gap;

    div()
        .id("well")
        // One summary rather than two hundred labelled cells: a screen reader
        // can actually use "pieza T, columna 4, pila de 7 filas", while a
        // cell-by-cell tree would take minutes to walk and say nothing useful.
        .role(Role::Group)
        .aria_label("Tablero")
        .aria_description(describe(board, active))
        // No surface of its own: the grid of empty cells is what shows where
        // the playfield is, so nothing has to be drawn around it.
        .p(gap)
        .flex()
        .flex_col()
        .gap(gap)
        .children(rows.into_iter().map(move |row| {
            div()
                .flex()
                .gap(gap)
                .children(row.into_iter().map(move |view| block(theme, view, cell)))
        }))
}

/// One block of the well.
fn block(theme: &Theme, cell: CellView, size: Pixels) -> Div {
    // The corner radius follows the block so the shapes keep their proportions
    // whether the window is a narrow column or the whole screen.
    let base = div().w(size).h(size).rounded(size * 0.18);

    match cell {
        CellView::Empty => base.bg(theme.cell_empty),
        CellView::Landing => base
            .bg(theme.ghost_fill)
            .border_1()
            .border_color(theme.ghost_outline),
        CellView::Clearing => base.bg(theme.clear_flash),
        CellView::Filled(kind) => {
            // Every block is the same grey, so the outline is doing the work the
            // colours used to: it is what separates one block from its
            // neighbour and from the glass behind them.
            let filled = base
                .bg(theme.piece_fill)
                .border_1()
                .border_color(theme.piece_outline);

            if theme.high_contrast {
                // In high contrast each block carries its piece's letter. With a
                // single colour on the board that is now the only thing telling
                // the seven shapes apart once they have landed.
                filled
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(size * 0.5)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme.piece_letter())
                    .child(kind.letter())
            } else {
                filled
            }
        }
    }
}

/// A piece drawn on its own, for the "next" previews.
pub fn piece_preview(
    theme: &Theme,
    metrics: &Metrics,
    kind: PieceKind,
    position: usize,
) -> impl IntoElement {
    let size = kind.bounding_box_size() as usize;
    let cells = tetromino::cells(kind, Rotation::Spawn);
    let cell = metrics.preview_cell;
    let gap = metrics.cell_gap;

    div()
        .id(("preview", position))
        .role(Role::Group)
        .aria_position_in_set(position + 1)
        .aria_label(format!("Pieza {}", kind.letter()))
        .flex()
        .flex_col()
        .gap(gap)
        .children((0..size).map(move |row| {
            div()
                .flex()
                .gap(gap)
                .children((0..size).map(move |column| {
                    let occupied = cells.iter().any(|(cell_column, cell_row)| {
                        *cell_column == column as i32 && *cell_row == row as i32
                    });
                    if occupied {
                        block(theme, CellView::Filled(kind), cell)
                    } else {
                        // Empty preview cells are left transparent so the piece
                        // reads as a shape rather than as a grid with holes.
                        div().w(cell).h(cell)
                    }
                }))
        }))
}

/// A sentence describing the board, for assistive technology.
fn describe(board: &Board, active: Option<&ActivePiece>) -> String {
    let stack_height = stack_height(board);
    match active {
        Some(piece) => {
            let leftmost = piece
                .occupied_cells()
                .into_iter()
                .map(|(column, _)| column)
                .min()
                .unwrap_or(piece.column);
            format!(
                "Pieza {} en la columna {}. Pila de {stack_height} filas.",
                piece.kind.letter(),
                leftmost + 1
            )
        }
        None => format!("Pila de {stack_height} filas."),
    }
}

/// How many rows tall the locked stack is.
fn stack_height(board: &Board) -> usize {
    (BUFFER_HEIGHT..TOTAL_HEIGHT)
        .find(|row| (0..BOARD_WIDTH).any(|column| board.cell(column as i32, *row as i32).is_some()))
        .map_or(0, |highest| TOTAL_HEIGHT - highest)
}
