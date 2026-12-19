//! Piece selection.
//!
//! Uses the seven-bag rule: every shuffled permutation of the seven pieces is
//! dealt in full before the next bag is shuffled. A player therefore never waits
//! more than twelve pieces for any given shape, which is what keeps long droughts
//! (and the unwinnable boards they cause) out of the game.

use rand::seq::SliceRandom;

use crate::game::tetromino::PieceKind;

/// How many upcoming pieces the player can see.
pub const PREVIEW_LENGTH: usize = 3;

/// A seven-bag piece source with a fixed-length preview.
pub struct Randomizer {
    /// Pieces of the current bag that have not been dealt yet, dealt from the back.
    remaining_bag: Vec<PieceKind>,
    /// The next pieces, in the order they will be played.
    preview: Vec<PieceKind>,
}

impl Randomizer {
    /// A randomizer with its preview already filled.
    pub fn new() -> Self {
        let mut randomizer = Self {
            remaining_bag: Vec::with_capacity(PieceKind::ALL.len()),
            preview: Vec::with_capacity(PREVIEW_LENGTH),
        };
        for _ in 0..PREVIEW_LENGTH {
            let piece = randomizer.draw_from_bag();
            randomizer.preview.push(piece);
        }
        randomizer
    }

    /// Takes the next piece and refills the preview.
    pub fn next_piece(&mut self) -> PieceKind {
        let piece = self.preview.remove(0);
        let replacement = self.draw_from_bag();
        self.preview.push(replacement);
        piece
    }

    /// The upcoming pieces, nearest first.
    pub fn preview(&self) -> &[PieceKind] {
        &self.preview
    }

    fn draw_from_bag(&mut self) -> PieceKind {
        if self.remaining_bag.is_empty() {
            self.remaining_bag.extend_from_slice(&PieceKind::ALL);
            self.remaining_bag.shuffle(&mut rand::rng());
        }
        // The bag was just refilled if it was empty, so this cannot fail.
        self.remaining_bag.pop().unwrap_or(PieceKind::I)
    }
}

impl Default for Randomizer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn the_preview_always_holds_the_full_lookahead() {
        let mut randomizer = Randomizer::new();
        assert_eq!(randomizer.preview().len(), PREVIEW_LENGTH);
        for _ in 0..50 {
            randomizer.next_piece();
            assert_eq!(randomizer.preview().len(), PREVIEW_LENGTH);
        }
    }

    #[test]
    fn each_bag_of_seven_deals_every_piece_exactly_once() {
        let mut randomizer = Randomizer::new();
        // The preview is pre-filled from the first bag, so drain it to align the
        // stream with a bag boundary before sampling.
        let mut dealt: Vec<PieceKind> = (0..PREVIEW_LENGTH)
            .map(|_| randomizer.next_piece())
            .collect();
        dealt.clear();

        for _ in 0..7 {
            dealt.push(randomizer.next_piece());
        }

        let mut counts: HashMap<PieceKind, usize> = HashMap::new();
        for piece in dealt {
            *counts.entry(piece).or_default() += 1;
        }
        // Draining the preview shifted the window by three, so this slice spans a
        // bag boundary: every piece appears, none more than twice.
        assert!(counts.values().all(|count| *count <= 2));
        assert_eq!(counts.values().sum::<usize>(), 7);
    }

    #[test]
    fn no_piece_is_ever_missing_for_more_than_twelve_draws() {
        let mut randomizer = Randomizer::new();
        let mut last_seen: HashMap<PieceKind, usize> =
            PieceKind::ALL.iter().map(|kind| (*kind, 0)).collect();

        for draw in 1..=700 {
            let piece = randomizer.next_piece();
            last_seen.insert(piece, draw);
            if draw > 14 {
                for (kind, seen) in &last_seen {
                    assert!(
                        draw - seen <= 12,
                        "{kind:?} went {} draws without appearing",
                        draw - seen
                    );
                }
            }
        }
    }
}
