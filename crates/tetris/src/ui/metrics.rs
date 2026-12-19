//! Sizes derived from the window.
//!
//! Nothing in the interface has a fixed size. The board is measured from the
//! space actually available, so the game is equally at home filling the screen
//! and tucked into a narrow column beside something else. Everything else —
//! the readings, the previews, the type — is measured from the board, which
//! keeps the proportions intact at every size.

use gpui::{Pixels, Size, px};
use tetris_core::game::board::{BOARD_WIDTH, VISIBLE_HEIGHT};

/// Smallest a block may become before the board stops being readable.
const MIN_CELL: f32 = 11.0;

/// Largest a block may become.
///
/// Past this the board stops gaining anything from a bigger window and simply
/// grows into a wall of rectangles, so the extra space becomes margin instead.
const MAX_CELL: f32 = 48.0;

/// Space kept clear around the whole layout.
const MIN_MARGIN: f32 = 20.0;

/// Space kept clear when only the board is on screen.
///
/// With nothing else competing for the window there is no reason to spend much
/// of it on margin.
const MINIMAL_MARGIN: f32 = 10.0;

/// At or below this width the readings are dropped and only the board is drawn.
const MINIMAL_WIDTH: f32 = 430.0;

/// At or below this height the same happens.
const MINIMAL_HEIGHT: f32 = 520.0;

/// Below this window width the readings move under the board instead of beside
/// it, and the least important of them are dropped.
const NARROW_WIDTH: f32 = 520.0;

/// The sizes one frame is laid out with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Side length of one block in the well.
    pub cell: Pixels,
    /// Gap between blocks.
    pub cell_gap: Pixels,
    /// Side length of one block in a piece preview.
    pub preview_cell: Pixels,
    /// Width of the column holding the readings.
    pub panel_width: Pixels,
    /// Space between the board and the readings.
    pub gutter: Pixels,
    /// Size of the large readings, such as the score.
    pub reading_size: Pixels,
    /// Size of the screen headings.
    pub heading_size: Pixels,
    /// Whether the readings sit under the board rather than beside it.
    pub stacked: bool,
    /// Whether the window is small enough that only the board is drawn.
    ///
    /// At this size anything beside the board is taking space the board needs,
    /// so the score, the previews and the key reference all step aside and the
    /// game is just the well.
    pub minimal: bool,
    /// Whether the window is too small to spend space on the controls
    /// reference and the secondary readings.
    pub compact: bool,
}

impl Metrics {
    /// The sizes that fit `viewport`.
    pub fn for_viewport(viewport: Size<Pixels>) -> Self {
        let width = f32::from(viewport.width).max(1.0);
        let height = f32::from(viewport.height).max(1.0);

        let minimal = width < MINIMAL_WIDTH || height < MINIMAL_HEIGHT;
        let stacked = !minimal && width < NARROW_WIDTH;
        let margin = if minimal { MINIMAL_MARGIN } else { MIN_MARGIN };
        // Beside the board the readings take a share of the width; under it
        // they take a share of the height instead.
        let panel_share = if stacked || minimal { 0.0 } else { 0.30 };
        let gutter = (width * 0.035).clamp(14.0, 40.0);

        let width_for_board = if stacked || minimal {
            width - margin * 2.0
        } else {
            width * (1.0 - panel_share) - margin * 2.0 - gutter
        };
        let height_for_board = if stacked {
            // The readings sit underneath, so they need a share of the height.
            height * 0.68 - margin * 2.0
        } else {
            height - margin * 2.0
        };

        // A block has to satisfy both axes, so the tighter one decides.
        let gap = 2.0;
        let by_width = (width_for_board - gap * (BOARD_WIDTH as f32 + 1.0)) / BOARD_WIDTH as f32;
        let by_height =
            (height_for_board - gap * (VISIBLE_HEIGHT as f32 + 1.0)) / VISIBLE_HEIGHT as f32;
        let cell = by_width.min(by_height).clamp(MIN_CELL, MAX_CELL);

        let panel_width = if stacked {
            width - margin * 2.0
        } else {
            (cell * 7.0).clamp(150.0, 260.0)
        };

        Self {
            cell: px(cell),
            cell_gap: px(gap),
            preview_cell: px((cell * 0.44).clamp(7.0, 18.0)),
            panel_width: px(panel_width),
            gutter: px(gutter),
            reading_size: px((cell * 0.78).clamp(17.0, 30.0)),
            heading_size: px((cell * 1.05).clamp(22.0, 40.0)),
            stacked,
            minimal,
            // Under roughly this height there is no room for the key reference
            // without squeezing the board, and the board matters more.
            compact: minimal || height < 620.0 || cell <= 16.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn metrics(width: f32, height: f32) -> Metrics {
        Metrics::for_viewport(size(px(width), px(height)))
    }

    /// The height the well needs at a given block size.
    fn board_height(metrics: &Metrics) -> f32 {
        let cell = f32::from(metrics.cell);
        let gap = f32::from(metrics.cell_gap);
        VISIBLE_HEIGHT as f32 * cell + gap * (VISIBLE_HEIGHT as f32 + 1.0)
    }

    /// The width the well needs at a given block size.
    fn board_width(metrics: &Metrics) -> f32 {
        let cell = f32::from(metrics.cell);
        let gap = f32::from(metrics.cell_gap);
        BOARD_WIDTH as f32 * cell + gap * (BOARD_WIDTH as f32 + 1.0)
    }

    #[test]
    fn the_board_fits_inside_every_reasonable_window() {
        let sizes = [
            (380.0, 560.0),
            (520.0, 700.0),
            (720.0, 820.0),
            (1100.0, 900.0),
            (1512.0, 945.0),
            (2400.0, 1400.0),
        ];
        for (width, height) in sizes {
            let metrics = metrics(width, height);
            assert!(
                board_height(&metrics) <= height,
                "board is {} tall in a {width}x{height} window",
                board_height(&metrics)
            );
            assert!(
                board_width(&metrics) <= width,
                "board is {} wide in a {width}x{height} window",
                board_width(&metrics)
            );
        }
    }

    #[test]
    fn a_bigger_window_never_gives_a_smaller_board_within_one_layout() {
        // Across a layout change the board deliberately trades size for the
        // readings that appear with it, so the comparison only holds while the
        // layout stays the same.
        let mut previous: Option<Metrics> = None;
        for step in 0..40 {
            let width = 360.0 + step as f32 * 60.0;
            let height = 540.0 + step as f32 * 40.0;
            let current = metrics(width, height);
            if let Some(previous) = previous
                && (previous.minimal, previous.stacked) == (current.minimal, current.stacked)
            {
                assert!(
                    current.cell >= previous.cell,
                    "the board shrank growing the window to {width}x{height}"
                );
            }
            previous = Some(current);
        }
    }

    #[test]
    fn growing_out_of_the_board_only_layout_trades_size_for_the_readings() {
        // Documented on purpose: the board gives up some size the moment the
        // score and the previews come back, which is what the player asked for
        // by making the window big enough to hold them.
        let board_only = metrics(MINIMAL_WIDTH - 1.0, 700.0);
        let with_readings = metrics(MINIMAL_WIDTH + 1.0, 700.0);
        assert!(board_only.minimal && !with_readings.minimal);
        assert!(with_readings.cell <= board_only.cell);
    }

    #[test]
    fn blocks_stay_within_the_readable_range() {
        for (width, height) in [(120.0, 160.0), (4000.0, 3000.0)] {
            let cell = f32::from(metrics(width, height).cell);
            assert!(
                (MIN_CELL..=MAX_CELL).contains(&cell),
                "{width}x{height} produced a block of {cell}"
            );
        }
    }

    #[test]
    fn a_narrow_window_moves_the_readings_under_the_board() {
        assert!(metrics(470.0, 760.0).stacked);
        assert!(!metrics(900.0, 760.0).stacked);
    }

    #[test]
    fn the_smallest_windows_show_only_the_board() {
        assert!(metrics(380.0, 700.0).minimal);
        assert!(metrics(700.0, 460.0).minimal);
        assert!(!metrics(700.0, 760.0).minimal);
    }

    #[test]
    fn showing_only_the_board_never_stacks_readings_that_are_not_drawn() {
        let metrics = metrics(380.0, 700.0);
        assert!(metrics.minimal);
        assert!(!metrics.stacked);
    }

    #[test]
    fn dropping_the_readings_gives_their_space_to_the_board() {
        // Same window, once just above the threshold and once just below it.
        let with_readings = metrics(MINIMAL_WIDTH + 1.0, 700.0);
        let board_only = metrics(MINIMAL_WIDTH - 1.0, 700.0);
        assert!(!with_readings.minimal && board_only.minimal);
        assert!(
            board_only.cell >= with_readings.cell,
            "the board should not shrink when it gains the whole window"
        );
    }

    #[test]
    fn a_short_window_drops_the_secondary_content() {
        assert!(metrics(900.0, 480.0).compact);
        assert!(!metrics(900.0, 900.0).compact);
    }

    #[test]
    fn an_absurd_viewport_does_not_produce_nonsense() {
        let metrics = metrics(0.0, 0.0);
        assert!(f32::from(metrics.cell) >= MIN_CELL);
        assert!(f32::from(metrics.panel_width) > 0.0);
    }
}
