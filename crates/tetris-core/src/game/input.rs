//! Key auto-repeat for held controls.
//!
//! The operating system also repeats held keys, but its first repeat lands
//! roughly half a second after the press and the rate is a system-wide user
//! preference. Tetris needs the piece to start sliding within a sixth of a
//! second and then move at a steady, game-defined rate, so the game times its
//! own repeats from key-down and key-up instead.

use std::time::Duration;

/// Delay before a held left or right key starts sliding the piece.
pub const HORIZONTAL_REPEAT_DELAY: Duration = Duration::from_millis(150);

/// Interval between slides once a held left or right key has started repeating.
pub const HORIZONTAL_REPEAT_INTERVAL: Duration = Duration::from_millis(40);

/// Interval between rows while the down key is held.
///
/// Soft drop uses the same value for its delay and its interval, so the piece
/// descends at one steady rate from the moment the key goes down.
pub const SOFT_DROP_INTERVAL: Duration = Duration::from_millis(50);

/// Tracks one held key and reports how many repeats it has earned.
///
/// The press itself is not a repeat: the caller acts on the key-down directly
/// and this type only answers for what the *hold* has earned since.
#[derive(Clone, Copy, Debug)]
pub struct AutoRepeat {
    delay: Duration,
    interval: Duration,
    /// How long the key has been held, or `None` when it is up.
    held_for: Option<Duration>,
    /// Repeats already handed to the caller during this hold.
    repeats_emitted: u32,
}

impl AutoRepeat {
    /// An auto-repeat that waits `delay` after the press, then repeats every
    /// `interval`.
    pub const fn new(delay: Duration, interval: Duration) -> Self {
        Self {
            delay,
            interval,
            held_for: None,
            repeats_emitted: 0,
        }
    }

    /// Starts a hold, discarding any previous one.
    pub fn press(&mut self) {
        self.held_for = Some(Duration::ZERO);
        self.repeats_emitted = 0;
    }

    /// Ends the hold.
    pub fn release(&mut self) {
        self.held_for = None;
        self.repeats_emitted = 0;
    }

    /// Whether the key is currently down.
    pub fn is_held(&self) -> bool {
        self.held_for.is_some()
    }

    /// Advances the hold by `elapsed` and returns how many repeats to perform.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        let Some(held_for) = self.held_for.as_mut() else {
            return 0;
        };
        *held_for += elapsed;

        let held_for = *held_for;
        let earned = if held_for < self.delay {
            0
        } else if self.interval.is_zero() {
            // A zero interval would divide by zero; treat it as one repeat per
            // advance so a misconfigured constant degrades instead of panicking.
            self.repeats_emitted + 1
        } else {
            let after_delay = held_for - self.delay;
            1 + (after_delay.as_nanos() / self.interval.as_nanos()) as u32
        };

        let due = earned.saturating_sub(self.repeats_emitted);
        self.repeats_emitted = earned;
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    fn horizontal() -> AutoRepeat {
        AutoRepeat::new(HORIZONTAL_REPEAT_DELAY, HORIZONTAL_REPEAT_INTERVAL)
    }

    #[test]
    fn a_key_that_was_never_pressed_never_repeats() {
        let mut repeat = horizontal();
        assert!(!repeat.is_held());
        assert_eq!(repeat.advance(Duration::from_secs(10)), 0);
    }

    #[test]
    fn the_hold_stays_quiet_until_the_delay_has_passed() {
        let mut repeat = horizontal();
        repeat.press();
        assert!(repeat.is_held());

        let mut elapsed = Duration::ZERO;
        while elapsed + FRAME < HORIZONTAL_REPEAT_DELAY {
            assert_eq!(repeat.advance(FRAME), 0);
            elapsed += FRAME;
        }
    }

    #[test]
    fn the_first_repeat_arrives_once_the_delay_is_reached() {
        let mut repeat = horizontal();
        repeat.press();
        assert_eq!(repeat.advance(HORIZONTAL_REPEAT_DELAY), 1);
    }

    #[test]
    fn repeats_keep_pace_with_the_interval() {
        let mut repeat = horizontal();
        repeat.press();
        repeat.advance(HORIZONTAL_REPEAT_DELAY);

        // One second of holding past the delay earns one repeat per interval.
        let mut repeats = 0;
        for _ in 0..(1_000 / 16) {
            repeats += repeat.advance(FRAME);
        }
        let expected = 1_000 / HORIZONTAL_REPEAT_INTERVAL.as_millis() as u32;
        assert!(
            repeats.abs_diff(expected) <= 1,
            "expected about {expected} repeats, got {repeats}"
        );
    }

    #[test]
    fn a_long_stall_is_paid_out_in_full_rather_than_dropped() {
        let mut repeat = horizontal();
        repeat.press();
        // A single late advance should owe every repeat the hold earned, so a
        // stalled frame does not quietly swallow the player's input.
        let due = repeat.advance(HORIZONTAL_REPEAT_DELAY + HORIZONTAL_REPEAT_INTERVAL * 5);
        assert_eq!(due, 6);
    }

    #[test]
    fn releasing_the_key_stops_the_repeats_and_clears_the_hold() {
        let mut repeat = horizontal();
        repeat.press();
        repeat.advance(HORIZONTAL_REPEAT_DELAY * 2);

        repeat.release();
        assert!(!repeat.is_held());
        assert_eq!(repeat.advance(Duration::from_secs(1)), 0);
    }

    #[test]
    fn pressing_again_restarts_the_delay() {
        let mut repeat = horizontal();
        repeat.press();
        repeat.advance(HORIZONTAL_REPEAT_DELAY);

        repeat.press();
        assert_eq!(repeat.advance(HORIZONTAL_REPEAT_DELAY / 2), 0);
    }

    #[test]
    fn soft_drop_starts_repeating_without_an_extra_wait() {
        let mut repeat = AutoRepeat::new(SOFT_DROP_INTERVAL, SOFT_DROP_INTERVAL);
        repeat.press();
        assert_eq!(repeat.advance(SOFT_DROP_INTERVAL), 1);
        assert_eq!(repeat.advance(SOFT_DROP_INTERVAL), 1);
    }
}
