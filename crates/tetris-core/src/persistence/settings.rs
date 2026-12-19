//! Player preferences: how the game looks and what it does to stay readable.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::persistence::store::{self, StoreError};

/// The colour the interface is built around.
///
/// Only the choice is stored here; turning it into actual colours is the
/// renderer's job, so the saved file stays meaningful even if the palette is
/// retuned later.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum AccentColor {
    /// Deep blue-green over black: the default look.
    #[default]
    UltramarineGreen,
    Emerald,
    Ultramarine,
    Amber,
    Magenta,
}

impl AccentColor {
    /// Every accent, in the order the settings screen lists them.
    pub const ALL: [AccentColor; 5] = [
        AccentColor::UltramarineGreen,
        AccentColor::Emerald,
        AccentColor::Ultramarine,
        AccentColor::Amber,
        AccentColor::Magenta,
    ];

    /// The name shown to the player.
    pub fn label(self) -> &'static str {
        match self {
            AccentColor::UltramarineGreen => "Verde ultramarino",
            AccentColor::Emerald => "Esmeralda",
            AccentColor::Ultramarine => "Ultramarino",
            AccentColor::Amber => "Ámbar",
            AccentColor::Magenta => "Magenta",
        }
    }

    /// The next accent in the list, wrapping around.
    pub fn next(self) -> AccentColor {
        let position = AccentColor::ALL
            .iter()
            .position(|accent| *accent == self)
            .unwrap_or(0);
        AccentColor::ALL[(position + 1) % AccentColor::ALL.len()]
    }
}

/// A percentage from 0 to 100, as a slider reports it.
///
/// Stored as a plain number so the settings file stays readable, and clamped on
/// the way in so a hand-edited file cannot produce a value the interface has no
/// way to draw.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Opacity(u8);

impl Opacity {
    pub const MIN: u8 = 0;
    pub const MAX: u8 = 100;

    /// An opacity of `percent`, clamped into range.
    pub const fn new(percent: u8) -> Self {
        Self(if percent > Self::MAX {
            Self::MAX
        } else {
            percent
        })
    }

    /// The value as the player sees it, from 0 to 100.
    pub const fn percent(self) -> u8 {
        self.0
    }

    /// The value as an alpha from 0.0 to 1.0.
    pub fn fraction(self) -> f32 {
        f32::from(self.0) / f32::from(Self::MAX)
    }

    /// The same opacity moved by `delta` points, clamped into range.
    pub fn adjusted(self, delta: i32) -> Self {
        let moved = i32::from(self.0) + delta;
        Self(moved.clamp(i32::from(Self::MIN), i32::from(Self::MAX)) as u8)
    }

    /// The same opacity raised to at least `floor`.
    ///
    /// High contrast uses this so a player who asked for maximum legibility
    /// cannot end up with blocks they are unable to see because the slider was
    /// left near zero.
    pub fn at_least(self, floor: u8) -> Self {
        Self(self.0.max(Self::new(floor).0))
    }

    /// The stored value brought back into range after being read from disk.
    fn sanitized(self) -> Self {
        Self::new(self.0)
    }
}

/// Whether the interface follows the system, or is pinned light or dark.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum AppearanceMode {
    /// Follow whatever macOS is set to, and switch along with it.
    #[default]
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    pub const ALL: [AppearanceMode; 3] = [
        AppearanceMode::System,
        AppearanceMode::Light,
        AppearanceMode::Dark,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AppearanceMode::System => "Según el sistema",
            AppearanceMode::Light => "Claro",
            AppearanceMode::Dark => "Oscuro",
        }
    }

    /// The next mode, wrapping around.
    pub fn next(self) -> AppearanceMode {
        let position = AppearanceMode::ALL
            .iter()
            .position(|mode| *mode == self)
            .unwrap_or(0);
        AppearanceMode::ALL[(position + 1) % AppearanceMode::ALL.len()]
    }

    /// Whether to draw dark, given what the system currently reports.
    pub fn resolve_is_dark(self, system_is_dark: bool) -> bool {
        match self {
            AppearanceMode::System => system_is_dark,
            AppearanceMode::Light => false,
            AppearanceMode::Dark => true,
        }
    }
}

/// Everything the player can configure.
///
/// `#[serde(default)]` is on the struct rather than on each field so that a
/// settings file written by an older build still loads: anything it does not
/// mention simply takes its default.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The colour the gradient and the interface are built around.
    ///
    /// The blocks themselves are always grey; this tints the surfaces, the
    /// selection and the focus marks around them.
    pub accent: AccentColor,

    /// Light, dark, or whatever the system is set to.
    pub appearance: AppearanceMode,

    /// How opaque the blocks are drawn, from 0 to 100.
    ///
    /// The blocks keep their outline at every setting, so even at zero they
    /// remain visible as wireframes rather than disappearing.
    pub piece_opacity: Opacity,

    /// How opaque the window itself is, from 0 to 100.
    ///
    /// At less than full the compositor's blur of whatever sits behind the
    /// window shows through the interface.
    pub window_opacity: Opacity,

    /// Whether to outline where the falling piece would land.
    ///
    /// On by default: it is the single largest help to players who find it hard
    /// to judge a falling piece's column, and it costs nothing to draw.
    pub show_ghost_piece: bool,

    /// Draws blocks with heavier outlines and brighter fills.
    ///
    /// Shape alone, not colour, then distinguishes the pieces, which is what
    /// makes the board readable for a colour-blind player.
    pub high_contrast: bool,

    /// Removes the non-essential animation.
    ///
    /// Some players get motion sick from movement they did not ask for, and
    /// others simply want the quietest possible board.
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: AccentColor::default(),
            appearance: AppearanceMode::default(),
            // Translucent enough to read as glass, opaque enough that the
            // board never competes with whatever is behind the window.
            piece_opacity: Opacity::new(80),
            window_opacity: Opacity::new(92),
            show_ghost_piece: true,
            high_contrast: false,
            reduce_motion: false,
        }
    }
}

impl Settings {
    /// Loads the saved settings, falling back to the defaults.
    pub fn load() -> Self {
        let Ok(path) = settings_path() else {
            return Self::default();
        };
        let stored: Self = store::read(&path).unwrap_or_default();
        stored.sanitized()
    }

    /// The same settings with every value brought back into range.
    fn sanitized(mut self) -> Self {
        self.piece_opacity = self.piece_opacity.sanitized();
        self.window_opacity = self.window_opacity.sanitized();
        self
    }

    /// Writes the settings to disk.
    pub fn save(&self) -> Result<(), StoreError> {
        store::write(&settings_path()?, self)
    }

    /// Restores every preference to its default and saves.
    pub fn reset(&mut self) -> Result<(), StoreError> {
        *self = Self::default();
        self.save()
    }
}

fn settings_path() -> Result<PathBuf, StoreError> {
    Ok(store::data_directory()?.join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_favour_readability() {
        let settings = Settings::default();
        assert_eq!(settings.accent, AccentColor::UltramarineGreen);
        assert_eq!(settings.appearance, AppearanceMode::System);
        assert_eq!(settings.piece_opacity, Opacity::new(80));
        assert_eq!(settings.window_opacity, Opacity::new(92));
        assert!(settings.show_ghost_piece);
        assert!(!settings.high_contrast);
        assert!(!settings.reduce_motion);
    }

    #[test]
    fn an_opacity_reads_back_as_the_percentage_it_was_given() {
        assert_eq!(Opacity::new(0).percent(), 0);
        assert_eq!(Opacity::new(42).percent(), 42);
        assert_eq!(Opacity::new(100).percent(), 100);
    }

    #[test]
    fn an_opacity_past_the_top_of_the_range_is_clamped() {
        assert_eq!(Opacity::new(200).percent(), Opacity::MAX);
        assert_eq!(Opacity::new(u8::MAX).percent(), Opacity::MAX);
    }

    #[test]
    fn the_fraction_spans_zero_to_one() {
        assert_eq!(Opacity::new(0).fraction(), 0.0);
        assert_eq!(Opacity::new(100).fraction(), 1.0);
        assert!((Opacity::new(50).fraction() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn adjusting_moves_by_the_delta_and_stops_at_the_ends() {
        assert_eq!(Opacity::new(50).adjusted(5).percent(), 55);
        assert_eq!(Opacity::new(50).adjusted(-5).percent(), 45);
        assert_eq!(Opacity::new(98).adjusted(5).percent(), 100);
        assert_eq!(Opacity::new(2).adjusted(-5).percent(), 0);
        // A delta far past either end must not wrap around.
        assert_eq!(Opacity::new(50).adjusted(10_000).percent(), 100);
        assert_eq!(Opacity::new(50).adjusted(-10_000).percent(), 0);
    }

    #[test]
    fn a_floor_only_ever_raises_an_opacity() {
        assert_eq!(Opacity::new(10).at_least(90).percent(), 90);
        assert_eq!(Opacity::new(95).at_least(90).percent(), 95);
    }

    #[test]
    fn an_out_of_range_opacity_from_disk_is_brought_back_in() {
        let decoded: Settings =
            serde_json::from_str(r#"{"piece_opacity":240,"window_opacity":155}"#).unwrap();
        let sanitized = decoded.sanitized();
        assert_eq!(sanitized.piece_opacity.percent(), Opacity::MAX);
        assert_eq!(sanitized.window_opacity.percent(), Opacity::MAX);
    }

    #[test]
    fn an_opacity_is_stored_as_a_plain_number() {
        let encoded = serde_json::to_string(&Opacity::new(64)).unwrap();
        assert_eq!(encoded, "64");
    }

    #[test]
    fn the_system_appearance_follows_the_system_and_the_others_do_not() {
        assert!(AppearanceMode::System.resolve_is_dark(true));
        assert!(!AppearanceMode::System.resolve_is_dark(false));
        assert!(AppearanceMode::Dark.resolve_is_dark(false));
        assert!(!AppearanceMode::Light.resolve_is_dark(true));
    }

    #[test]
    fn cycling_appearance_reaches_every_mode_and_wraps() {
        let mut seen = Vec::new();
        let mut mode = AppearanceMode::System;
        for _ in 0..AppearanceMode::ALL.len() {
            seen.push(mode);
            mode = mode.next();
        }
        assert_eq!(mode, AppearanceMode::System);
        for expected in AppearanceMode::ALL {
            assert!(seen.contains(&expected), "{expected:?} was never reached");
        }
    }

    #[test]
    fn every_appearance_has_a_name() {
        for mode in AppearanceMode::ALL {
            assert!(!mode.label().is_empty(), "{mode:?} has no label");
        }
    }

    #[test]
    fn cycling_through_the_accents_returns_to_the_start() {
        let mut accent = AccentColor::UltramarineGreen;
        for _ in 0..AccentColor::ALL.len() {
            accent = accent.next();
        }
        assert_eq!(accent, AccentColor::UltramarineGreen);
    }

    #[test]
    fn every_accent_is_reachable_by_cycling() {
        let mut seen = Vec::new();
        let mut accent = AccentColor::UltramarineGreen;
        for _ in 0..AccentColor::ALL.len() {
            seen.push(accent);
            accent = accent.next();
        }
        for expected in AccentColor::ALL {
            assert!(seen.contains(&expected), "{expected:?} was never reached");
        }
    }

    #[test]
    fn every_accent_has_a_name_to_show() {
        for accent in AccentColor::ALL {
            assert!(!accent.label().is_empty(), "{accent:?} has no label");
        }
    }

    #[test]
    fn settings_survive_a_round_trip_through_json() {
        let settings = Settings {
            accent: AccentColor::Magenta,
            appearance: AppearanceMode::Light,
            piece_opacity: Opacity::new(100),
            window_opacity: Opacity::new(0),
            show_ghost_piece: false,
            high_contrast: true,
            reduce_motion: true,
        };
        let encoded = serde_json::to_string(&settings).unwrap();
        let decoded: Settings = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, settings);
    }

    #[test]
    fn a_file_missing_newer_fields_still_loads() {
        let decoded: Settings = serde_json::from_str(r#"{"accent":"Emerald"}"#).unwrap();
        assert_eq!(decoded.accent, AccentColor::Emerald);
        assert_eq!(
            decoded.show_ghost_piece,
            Settings::default().show_ghost_piece
        );
    }

    #[test]
    fn an_empty_file_loads_as_the_defaults() {
        let decoded: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(decoded, Settings::default());
    }

    #[test]
    fn an_unknown_accent_is_rejected_rather_than_guessed() {
        // A bad value makes the whole file unparsable, which the store turns
        // into "use the defaults" rather than a wrong-looking interface.
        assert!(serde_json::from_str::<Settings>(r#"{"accent":"Neon"}"#).is_err());
    }

    #[test]
    fn every_preference_actually_differs_from_its_default() {
        // `reset` assigns the defaults, so it only means something if a
        // customised settings object differs from them in every field. This
        // checks that without touching the disk, which `reset` itself would.
        let customised = Settings {
            accent: AccentColor::Amber,
            appearance: AppearanceMode::Dark,
            piece_opacity: Opacity::new(10),
            window_opacity: Opacity::new(20),
            show_ghost_piece: false,
            high_contrast: true,
            reduce_motion: true,
        };
        let defaults = Settings::default();

        assert_ne!(customised.accent, defaults.accent);
        assert_ne!(customised.appearance, defaults.appearance);
        assert_ne!(customised.piece_opacity, defaults.piece_opacity);
        assert_ne!(customised.window_opacity, defaults.window_opacity);
        assert_ne!(customised.show_ghost_piece, defaults.show_ghost_piece);
        assert_ne!(customised.high_contrast, defaults.high_contrast);
        assert_ne!(customised.reduce_motion, defaults.reduce_motion);
    }
}
