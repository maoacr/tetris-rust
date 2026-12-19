//! The seven tetrominoes and their Super Rotation System (SRS) geometry.
//!
//! Cell coordinates are expressed inside each piece's bounding box with `y`
//! growing downward, matching the playfield's row indexing. The bounding box is
//! 4x4 for `I` and 3x3 for every other piece, which is what places `I` across
//! four columns on spawn and the rest across three.

/// The seven distinct tetromino shapes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PieceKind {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl PieceKind {
    /// Every kind in the canonical order used by the seven-bag randomizer.
    pub const ALL: [PieceKind; 7] = [
        PieceKind::I,
        PieceKind::O,
        PieceKind::T,
        PieceKind::S,
        PieceKind::Z,
        PieceKind::J,
        PieceKind::L,
    ];

    /// Single-letter name, as players know the pieces.
    pub fn letter(self) -> &'static str {
        match self {
            PieceKind::I => "I",
            PieceKind::O => "O",
            PieceKind::T => "T",
            PieceKind::S => "S",
            PieceKind::Z => "Z",
            PieceKind::J => "J",
            PieceKind::L => "L",
        }
    }

    /// Width and height of the rotation bounding box, in cells.
    pub fn bounding_box_size(self) -> i32 {
        match self {
            PieceKind::I => 4,
            _ => 3,
        }
    }
}

/// One of the four orientations a piece can occupy.
///
/// `Spawn` is the orientation a piece appears in; the others follow clockwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rotation {
    Spawn,
    Right,
    Two,
    Left,
}

impl Rotation {
    /// The orientation reached by rotating 90 degrees clockwise.
    pub fn clockwise(self) -> Rotation {
        match self {
            Rotation::Spawn => Rotation::Right,
            Rotation::Right => Rotation::Two,
            Rotation::Two => Rotation::Left,
            Rotation::Left => Rotation::Spawn,
        }
    }
}

/// Offset of one filled cell inside a piece's bounding box.
pub type CellOffset = (i32, i32);

/// The four filled cells of `kind` in orientation `rotation`.
pub fn cells(kind: PieceKind, rotation: Rotation) -> [CellOffset; 4] {
    match kind {
        PieceKind::I => match rotation {
            Rotation::Spawn => [(0, 1), (1, 1), (2, 1), (3, 1)],
            Rotation::Right => [(2, 0), (2, 1), (2, 2), (2, 3)],
            Rotation::Two => [(0, 2), (1, 2), (2, 2), (3, 2)],
            Rotation::Left => [(1, 0), (1, 1), (1, 2), (1, 3)],
        },
        // The O piece is rotationally symmetric, so every orientation shares one
        // layout. Sitting in columns 1 and 2 of the box spawns it centred.
        PieceKind::O => [(1, 0), (2, 0), (1, 1), (2, 1)],
        PieceKind::T => match rotation {
            Rotation::Spawn => [(1, 0), (0, 1), (1, 1), (2, 1)],
            Rotation::Right => [(1, 0), (1, 1), (2, 1), (1, 2)],
            Rotation::Two => [(0, 1), (1, 1), (2, 1), (1, 2)],
            Rotation::Left => [(1, 0), (0, 1), (1, 1), (1, 2)],
        },
        PieceKind::S => match rotation {
            Rotation::Spawn => [(1, 0), (2, 0), (0, 1), (1, 1)],
            Rotation::Right => [(1, 0), (1, 1), (2, 1), (2, 2)],
            Rotation::Two => [(1, 1), (2, 1), (0, 2), (1, 2)],
            Rotation::Left => [(0, 0), (0, 1), (1, 1), (1, 2)],
        },
        PieceKind::Z => match rotation {
            Rotation::Spawn => [(0, 0), (1, 0), (1, 1), (2, 1)],
            Rotation::Right => [(2, 0), (1, 1), (2, 1), (1, 2)],
            Rotation::Two => [(0, 1), (1, 1), (1, 2), (2, 2)],
            Rotation::Left => [(1, 0), (0, 1), (1, 1), (0, 2)],
        },
        PieceKind::J => match rotation {
            Rotation::Spawn => [(0, 0), (0, 1), (1, 1), (2, 1)],
            Rotation::Right => [(1, 0), (2, 0), (1, 1), (1, 2)],
            Rotation::Two => [(0, 1), (1, 1), (2, 1), (2, 2)],
            Rotation::Left => [(1, 0), (1, 1), (0, 2), (1, 2)],
        },
        PieceKind::L => match rotation {
            Rotation::Spawn => [(2, 0), (0, 1), (1, 1), (2, 1)],
            Rotation::Right => [(1, 0), (1, 1), (1, 2), (2, 2)],
            Rotation::Two => [(0, 1), (1, 1), (2, 1), (0, 2)],
            Rotation::Left => [(0, 0), (1, 0), (1, 1), (1, 2)],
        },
    }
}

/// Candidate offsets tried, in order, when rotating `kind` clockwise out of
/// `from`.
///
/// These are the standard SRS wall-kick tables with the vertical component
/// negated, because SRS publishes them with `y` growing upward while the
/// playfield indexes rows downward. The first offset that leaves the piece in a
/// legal position wins; if none do, the rotation is rejected.
pub fn clockwise_kicks(kind: PieceKind, from: Rotation) -> &'static [CellOffset] {
    match kind {
        // A symmetric piece never needs to be nudged out of a wall.
        PieceKind::O => &[(0, 0)],
        PieceKind::I => match from {
            Rotation::Spawn => &[(0, 0), (-2, 0), (1, 0), (-2, 1), (1, -2)],
            Rotation::Right => &[(0, 0), (-1, 0), (2, 0), (-1, -2), (2, 1)],
            Rotation::Two => &[(0, 0), (2, 0), (-1, 0), (2, -1), (-1, 2)],
            Rotation::Left => &[(0, 0), (1, 0), (-2, 0), (1, 2), (-2, -1)],
        },
        _ => match from {
            Rotation::Spawn => &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
            Rotation::Right => &[(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],
            Rotation::Two => &[(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
            Rotation::Left => &[(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_orientation_has_exactly_four_cells_inside_its_bounding_box() {
        for kind in PieceKind::ALL {
            let size = kind.bounding_box_size();
            for rotation in [
                Rotation::Spawn,
                Rotation::Right,
                Rotation::Two,
                Rotation::Left,
            ] {
                let cells = cells(kind, rotation);
                let mut unique = cells.to_vec();
                unique.sort_unstable();
                unique.dedup();
                assert_eq!(unique.len(), 4, "{kind:?} {rotation:?} has repeated cells");
                for (column, row) in cells {
                    assert!(
                        (0..size).contains(&column) && (0..size).contains(&row),
                        "{kind:?} {rotation:?} leaves its bounding box at ({column}, {row})"
                    );
                }
            }
        }
    }

    #[test]
    fn four_clockwise_rotations_return_to_the_spawn_orientation() {
        let mut rotation = Rotation::Spawn;
        for _ in 0..4 {
            rotation = rotation.clockwise();
        }
        assert_eq!(rotation, Rotation::Spawn);
    }

    #[test]
    fn rotating_preserves_the_cell_count_for_every_piece() {
        for kind in PieceKind::ALL {
            let mut rotation = Rotation::Spawn;
            for _ in 0..4 {
                rotation = rotation.clockwise();
                assert_eq!(cells(kind, rotation).len(), 4);
            }
        }
    }

    #[test]
    fn the_first_kick_candidate_is_always_the_identity() {
        for kind in PieceKind::ALL {
            for rotation in [
                Rotation::Spawn,
                Rotation::Right,
                Rotation::Two,
                Rotation::Left,
            ] {
                assert_eq!(clockwise_kicks(kind, rotation)[0], (0, 0));
            }
        }
    }
}
