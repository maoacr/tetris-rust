//! Tetris without a screen.
//!
//! [`game`] holds the rules and [`persistence`] holds everything that outlives a
//! session. Neither knows how the game is drawn, so both can be tested by
//! playing games out in memory.

#![forbid(unsafe_code)]

pub mod game;
pub mod persistence;
