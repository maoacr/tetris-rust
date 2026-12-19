//! Everything the game remembers between sessions.
//!
//! Both stores live in the application's own support directory and are written
//! the same careful way, so a crash or a full disk can never leave the player
//! with a half-written file where their records used to be.

pub mod scores;
pub mod settings;
mod store;

pub use store::{data_directory, StoreError};
