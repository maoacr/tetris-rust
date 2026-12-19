//! The player's ten best games.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::persistence::store::{self, StoreError};

/// How many records the table keeps.
pub const MAX_ENTRIES: usize = 10;

/// Longest player name the table will store, in characters.
///
/// The limit is counted in characters rather than bytes so that accented and
/// non-Latin names are not cut mid-letter.
pub const MAX_NAME_LENGTH: usize = 24;

/// The name used when a player leaves the field blank.
pub const DEFAULT_NAME: &str = "Anónimo";

/// One finished game worth remembering.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub name: String,
    pub score: u32,
    pub level: u32,
    pub lines: u32,
}

/// The ten best games, best first.
#[derive(Clone, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HighScores {
    entries: Vec<ScoreEntry>,
}

impl HighScores {
    /// Loads the saved table, or an empty one when there is nothing readable to
    /// load.
    ///
    /// Whatever is read is passed through the same validation as a fresh entry,
    /// so a hand-edited file cannot put impossible values or control characters
    /// on screen.
    pub fn load() -> Self {
        let Ok(path) = scores_path() else {
            return Self::default();
        };
        let stored: Self = store::read(&path).unwrap_or_default();
        stored.sanitized()
    }

    /// Writes the table to disk.
    pub fn save(&self) -> Result<(), StoreError> {
        store::write(&scores_path()?, self)
    }

    /// Deletes the saved table and empties this one.
    ///
    /// This is what the settings screen's "clear records" control calls, so it
    /// has to leave nothing behind on disk.
    pub fn clear(&mut self) -> Result<(), StoreError> {
        self.entries.clear();
        store::remove(&scores_path()?)
    }

    /// The records, best first.
    pub fn entries(&self) -> &[ScoreEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `score` is good enough to make the table.
    pub fn qualifies(&self, score: u32) -> bool {
        if score == 0 {
            return false;
        }
        if self.entries.len() < MAX_ENTRIES {
            return true;
        }
        self.entries
            .last()
            .is_none_or(|lowest| score > lowest.score)
    }

    /// Inserts a finished game and drops anything past the tenth place.
    ///
    /// Returns the position it landed in, or `None` when it did not qualify.
    /// Ties keep the older record ahead, so beating a record takes beating it.
    pub fn insert(&mut self, entry: ScoreEntry) -> Option<usize> {
        if !self.qualifies(entry.score) {
            return None;
        }
        let entry = sanitize_entry(entry);
        let position = self
            .entries
            .iter()
            .position(|existing| entry.score > existing.score)
            .unwrap_or(self.entries.len());
        self.entries.insert(position, entry);
        self.entries.truncate(MAX_ENTRIES);
        Some(position)
    }

    /// The same table with every entry validated and correctly ordered.
    fn sanitized(mut self) -> Self {
        self.entries = self.entries.into_iter().map(sanitize_entry).collect();
        // A hand-edited file may be out of order; sorting here means the rest of
        // the game can rely on "best first" without re-checking.
        self.entries
            .sort_by_key(|entry| std::cmp::Reverse(entry.score));
        self.entries.truncate(MAX_ENTRIES);
        self
    }
}

/// Trims a name to something safe to display.
///
/// Control characters are removed rather than escaped: they serve no purpose in
/// a player name and, left in, could reposition the cursor or hide text in any
/// terminal or log the name reaches.
pub fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return DEFAULT_NAME.to_owned();
    }
    trimmed.chars().take(MAX_NAME_LENGTH).collect()
}

fn sanitize_entry(entry: ScoreEntry) -> ScoreEntry {
    ScoreEntry {
        name: sanitize_name(&entry.name),
        score: entry.score,
        // A stored level or line count outside what play can produce means the
        // file was edited; clamping keeps the table's layout intact.
        level: entry.level.clamp(1, crate::game::scoring::MAX_LEVEL),
        lines: entry.lines,
    }
}

fn scores_path() -> Result<PathBuf, StoreError> {
    Ok(store::data_directory()?.join("scores.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, score: u32) -> ScoreEntry {
        ScoreEntry {
            name: name.to_owned(),
            score,
            level: 1,
            lines: 0,
        }
    }

    #[test]
    fn a_fresh_table_is_empty_and_accepts_any_real_score() {
        let scores = HighScores::default();
        assert!(scores.is_empty());
        assert!(scores.qualifies(1));
    }

    #[test]
    fn a_score_of_zero_never_makes_the_table() {
        let mut scores = HighScores::default();
        assert!(!scores.qualifies(0));
        assert_eq!(scores.insert(entry("Nadie", 0)), None);
        assert!(scores.is_empty());
    }

    #[test]
    fn entries_are_kept_in_descending_order() {
        let mut scores = HighScores::default();
        scores.insert(entry("Media", 500));
        scores.insert(entry("Alta", 900));
        scores.insert(entry("Baja", 100));

        let names: Vec<_> = scores.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Alta", "Media", "Baja"]);
    }

    #[test]
    fn insert_reports_the_position_the_score_landed_in() {
        let mut scores = HighScores::default();
        assert_eq!(scores.insert(entry("Primera", 500)), Some(0));
        assert_eq!(scores.insert(entry("Segunda", 100)), Some(1));
        assert_eq!(scores.insert(entry("Nueva mejor", 900)), Some(0));
    }

    #[test]
    fn the_table_never_grows_past_ten_entries() {
        let mut scores = HighScores::default();
        for score in 1..=25 {
            scores.insert(entry("Jugador", score * 100));
        }
        assert_eq!(scores.entries().len(), MAX_ENTRIES);
        assert_eq!(scores.entries()[0].score, 2_500);
        assert_eq!(scores.entries()[MAX_ENTRIES - 1].score, 1_600);
    }

    #[test]
    fn a_score_below_the_tenth_place_is_turned_away_once_the_table_is_full() {
        let mut scores = HighScores::default();
        for score in 1..=MAX_ENTRIES as u32 {
            scores.insert(entry("Jugador", score * 100));
        }
        assert!(!scores.qualifies(50));
        assert_eq!(scores.insert(entry("Tarde", 50)), None);
        assert_eq!(scores.entries().len(), MAX_ENTRIES);
    }

    #[test]
    fn matching_the_lowest_score_is_not_enough_to_displace_it() {
        let mut scores = HighScores::default();
        for score in 1..=MAX_ENTRIES as u32 {
            scores.insert(entry("Jugador", score * 100));
        }
        assert!(!scores.qualifies(100));
    }

    #[test]
    fn a_tie_leaves_the_older_record_ahead() {
        let mut scores = HighScores::default();
        scores.insert(entry("Primera", 500));
        assert_eq!(scores.insert(entry("Empate", 500)), Some(1));
        assert_eq!(scores.entries()[0].name, "Primera");
    }

    #[test]
    fn a_blank_name_becomes_the_default_one() {
        assert_eq!(sanitize_name(""), DEFAULT_NAME);
        assert_eq!(sanitize_name("   "), DEFAULT_NAME);
        assert_eq!(sanitize_name("\t\n"), DEFAULT_NAME);
    }

    #[test]
    fn control_characters_are_stripped_from_names() {
        assert_eq!(sanitize_name("Mario\u{1b}[31m"), "Mario[31m");
        assert_eq!(sanitize_name("linea\nrota"), "linearota");
        assert_eq!(sanitize_name("nulo\0byte"), "nulobyte");
    }

    #[test]
    fn long_names_are_cut_by_character_not_by_byte() {
        let name = "á".repeat(MAX_NAME_LENGTH + 10);
        let sanitized = sanitize_name(&name);
        assert_eq!(sanitized.chars().count(), MAX_NAME_LENGTH);
        // Cutting by bytes would have split a two-byte character in half.
        assert!(sanitized.chars().all(|character| character == 'á'));
    }

    #[test]
    fn accented_and_non_latin_names_are_preserved() {
        assert_eq!(sanitize_name("Mario Crespo"), "Mario Crespo");
        assert_eq!(sanitize_name("Ñandú"), "Ñandú");
        assert_eq!(sanitize_name("日本語"), "日本語");
    }

    #[test]
    fn names_from_disk_are_sanitized_on_the_way_in() {
        let scores = HighScores {
            entries: vec![ScoreEntry {
                name: "mal\u{7}nombre".to_owned(),
                score: 10,
                level: 1,
                lines: 0,
            }],
        }
        .sanitized();
        assert_eq!(scores.entries()[0].name, "malnombre");
    }

    #[test]
    fn an_impossible_level_from_disk_is_clamped_into_range() {
        let scores = HighScores {
            entries: vec![
                ScoreEntry {
                    name: "Trucho".to_owned(),
                    score: 10,
                    level: 9_999,
                    lines: 0,
                },
                ScoreEntry {
                    name: "Cero".to_owned(),
                    score: 5,
                    level: 0,
                    lines: 0,
                },
            ],
        }
        .sanitized();
        assert_eq!(scores.entries()[0].level, crate::game::scoring::MAX_LEVEL);
        assert_eq!(scores.entries()[1].level, 1);
    }

    #[test]
    fn a_file_with_too_many_entries_is_cut_back_to_ten() {
        let entries = (0..100)
            .map(|index| ScoreEntry {
                name: format!("Jugador {index}"),
                score: index,
                level: 1,
                lines: 0,
            })
            .collect();
        let scores = HighScores { entries }.sanitized();
        assert_eq!(scores.entries().len(), MAX_ENTRIES);
    }

    #[test]
    fn a_file_saved_out_of_order_is_sorted_on_load() {
        let scores = HighScores {
            entries: vec![entry("Baja", 10), entry("Alta", 900), entry("Media", 100)],
        }
        .sanitized();
        let names: Vec<_> = scores.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Alta", "Media", "Baja"]);
    }

    #[test]
    fn clearing_empties_the_table() {
        let mut scores = HighScores::default();
        scores.insert(entry("Jugador", 500));
        scores.entries.clear();
        assert!(scores.is_empty());
    }
}
