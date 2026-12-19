//! The rules of Tetris, with no rendering or storage mixed in.
//!
//! Everything here is plain data and plain functions, so the whole game can be
//! played out in tests without opening a window.

pub mod board;
pub mod input;
pub mod randomizer;
pub mod scoring;
pub mod state;
pub mod tetromino;
