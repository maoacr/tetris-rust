//! Levels, gravity speed, and the points a clear is worth.

use std::time::Duration;

/// Lines that must be cleared to advance one level.
pub const LINES_PER_LEVEL: u32 = 10;

/// The level at which gravity stops getting faster.
pub const MAX_LEVEL: u32 = 20;

/// The shortest gravity tick the game will schedule.
///
/// This machine's built-in display runs at 60 Hz, so a tick faster than one
/// frame could never be seen. Past that point extra speed is delivered by
/// dropping several rows per tick instead of ticking more often, which keeps the
/// timer from waking a thermally-constrained i9 thousands of times a second.
const MINIMUM_TICK: Duration = Duration::from_nanos(16_666_667);

/// How far and how often the active piece falls at a given level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GravityStep {
    /// Delay between two gravity ticks.
    pub interval: Duration,
    /// Rows the piece falls on each tick.
    pub rows: u32,
}

/// The level reached after clearing `total_lines`, starting at level 1.
pub fn level_for_lines(total_lines: u32) -> u32 {
    (1 + total_lines / LINES_PER_LEVEL).min(MAX_LEVEL)
}

/// Lines still needed to reach the next level.
pub fn lines_to_next_level(total_lines: u32) -> u32 {
    if level_for_lines(total_lines) >= MAX_LEVEL {
        return 0;
    }
    LINES_PER_LEVEL - (total_lines % LINES_PER_LEVEL)
}

/// Seconds the active piece takes to fall one row at `level`.
///
/// This is the standard Tetris curve: one second per row at level 1, tightening
/// to roughly a hundredth of a second by level 15.
fn seconds_per_row(level: u32) -> f64 {
    let level = level.clamp(1, MAX_LEVEL);
    let steps = f64::from(level - 1);
    (0.8 - steps * 0.007).powf(steps)
}

/// The gravity schedule for `level`.
pub fn gravity_step(level: u32) -> GravityStep {
    let seconds_per_row = seconds_per_row(level);
    let interval = Duration::from_secs_f64(seconds_per_row).max(MINIMUM_TICK);
    let rows = (interval.as_secs_f64() / seconds_per_row).round().max(1.0);
    GravityStep {
        interval,
        // `rows` is a rounded ratio of two positive, finite durations, so it is
        // always a small positive number well inside u32.
        rows: rows as u32,
    }
}

/// How long a piece may rest on the stack before it locks.
///
/// The delay is what lets a player slide a piece into a gap at the last moment.
/// It is deliberately independent of level: at high levels the piece arrives
/// faster, but the player still gets the same window to place it.
pub const LOCK_DELAY: Duration = Duration::from_millis(500);

/// How many moves may reset the lock delay before the piece locks anyway.
///
/// Without a cap, a player could keep a piece aloft forever by spinning it.
pub const MAX_LOCK_DELAY_RESETS: u32 = 15;

/// Points awarded for clearing `rows` rows at `level`.
///
/// `back_to_back` applies when this clear and the previous one were both
/// four-row clears, and `combo` counts consecutive placements that cleared at
/// least one row (zero on the first such placement).
pub fn clear_score(rows: usize, level: u32, back_to_back: bool, combo: u32) -> u32 {
    let base = match rows {
        0 => return 0,
        1 => 100,
        2 => 300,
        3 => 500,
        _ => 800,
    };

    let is_tetris = rows >= 4;
    let line_points = if is_tetris && back_to_back {
        base * 3 / 2
    } else {
        base
    };
    let combo_points = 50 * combo;

    (line_points + combo_points) * level
}

/// Points for soft-dropping `rows` rows, which the player chose to accelerate.
pub fn soft_drop_score(rows: u32) -> u32 {
    rows
}

/// Points for hard-dropping `rows` rows.
pub fn hard_drop_score(rows: u32) -> u32 {
    rows * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_advance_every_ten_lines_and_stop_at_the_cap() {
        assert_eq!(level_for_lines(0), 1);
        assert_eq!(level_for_lines(9), 1);
        assert_eq!(level_for_lines(10), 2);
        assert_eq!(level_for_lines(99), 10);
        assert_eq!(level_for_lines(10_000), MAX_LEVEL);
    }

    #[test]
    fn the_countdown_to_the_next_level_runs_from_ten_down_to_one() {
        assert_eq!(lines_to_next_level(0), 10);
        assert_eq!(lines_to_next_level(1), 9);
        assert_eq!(lines_to_next_level(9), 1);
        assert_eq!(lines_to_next_level(10), 10);
        assert_eq!(lines_to_next_level(10_000), 0);
    }

    #[test]
    fn gravity_never_slows_down_as_the_level_rises() {
        let mut previous = f64::MAX;
        for level in 1..=MAX_LEVEL {
            let current = seconds_per_row(level);
            assert!(
                current < previous,
                "level {level} is not faster than the level before it"
            );
            previous = current;
        }
    }

    #[test]
    fn level_one_falls_one_row_per_second() {
        let step = gravity_step(1);
        assert_eq!(step.rows, 1);
        assert!((step.interval.as_secs_f64() - 1.0).abs() < 0.001);
    }

    #[test]
    fn high_levels_drop_several_rows_per_tick_instead_of_ticking_faster() {
        let step = gravity_step(MAX_LEVEL);
        assert!(step.interval >= MINIMUM_TICK);
        assert!(
            step.rows > 1,
            "the cap should be reached by dropping more rows per tick"
        );
    }

    #[test]
    fn every_level_schedules_a_tick_the_display_can_show() {
        for level in 1..=MAX_LEVEL {
            let step = gravity_step(level);
            assert!(
                step.interval >= MINIMUM_TICK,
                "level {level} ticks too fast"
            );
            assert!(step.rows >= 1, "level {level} would not move the piece");
        }
    }

    #[test]
    fn clear_scores_follow_the_standard_table() {
        assert_eq!(clear_score(0, 5, false, 0), 0);
        assert_eq!(clear_score(1, 1, false, 0), 100);
        assert_eq!(clear_score(2, 1, false, 0), 300);
        assert_eq!(clear_score(3, 1, false, 0), 500);
        assert_eq!(clear_score(4, 1, false, 0), 800);
    }

    #[test]
    fn scores_scale_with_the_level() {
        assert_eq!(clear_score(4, 10, false, 0), 8_000);
    }

    #[test]
    fn back_to_back_tetrises_are_worth_half_again_as_much() {
        assert_eq!(clear_score(4, 1, true, 0), 1_200);
        // The bonus is for four-row clears only.
        assert_eq!(clear_score(1, 1, true, 0), 100);
    }

    #[test]
    fn consecutive_clears_add_a_combo_bonus() {
        assert_eq!(clear_score(1, 1, false, 1), 150);
        assert_eq!(clear_score(1, 2, false, 3), 500);
    }

    #[test]
    fn hard_drops_pay_twice_what_soft_drops_pay() {
        assert_eq!(soft_drop_score(7), 7);
        assert_eq!(hard_drop_score(7), 14);
    }
}
