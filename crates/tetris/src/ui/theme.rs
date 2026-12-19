//! Colours.
//!
//! Every colour the interface draws comes from here, derived from the player's
//! settings and the system appearance, so changing either restyles the whole
//! game and nothing can hard-code a shade that ignores it.
//!
//! The palette is built for a translucent window: the surfaces are tints laid
//! over whatever macOS blurs behind the glass, not opaque fills. That is why
//! almost everything here carries an alpha.

use gpui::{Hsla, Rgba, rgb, rgba};
use tetris_core::persistence::settings::{AccentColor, Settings};

/// The colours of one screen's worth of interface.
#[derive(Clone, Copy)]
pub struct Theme {
    /// Top of the tint laid over the blurred backdrop.
    pub glass_top: Hsla,
    /// Bottom of that tint, carrying the accent.
    pub glass_bottom: Hsla,
    /// The accent, used for emphasis and for marking the selection.
    pub accent: Hsla,
    /// A raised translucent surface.
    pub surface: Hsla,
    /// The same surface, lifted further, for the control under the selection.
    pub surface_strong: Hsla,
    /// An empty cell of the well.
    pub cell_empty: Hsla,
    /// Hairline separating glass from glass.
    pub hairline: Hsla,
    /// Body text.
    pub text: Hsla,
    /// Labels and secondary readings.
    pub text_muted: Hsla,
    /// Fill of a locked or falling block, already carrying the player's opacity.
    pub piece_fill: Hsla,
    /// Outline of a block.
    ///
    /// Every block is the same grey, so the outline is what keeps one block
    /// from melting into the next and into the background behind the glass.
    pub piece_outline: Hsla,
    /// Fill of the landing preview.
    pub ghost_fill: Hsla,
    /// Outline of the landing preview.
    pub ghost_outline: Hsla,
    /// The band that marks a line as it is cleared.
    pub clear_flash: Hsla,
    /// Dims the board behind the pause message.
    pub scrim: Hsla,
    /// Whether the dark palette is in use.
    pub is_dark: bool,
    /// Whether blocks should be drawn with their piece's letter.
    pub high_contrast: bool,
}

impl Theme {
    /// The theme described by `settings`, given what the system currently
    /// reports.
    pub fn new(settings: &Settings, system_is_dark: bool) -> Self {
        let is_dark = settings.appearance.resolve_is_dark(system_is_dark);
        let high_contrast = settings.high_contrast;

        // High contrast overrides both sliders from below: a player who asked
        // for maximum legibility should not end up with a window and blocks
        // they can barely see because a slider was left near zero.
        let piece_alpha = if high_contrast {
            settings.piece_opacity.at_least(90).fraction()
        } else {
            settings.piece_opacity.fraction()
        };
        let window_alpha = if high_contrast {
            settings.window_opacity.at_least(95).fraction()
        } else {
            settings.window_opacity.fraction()
        };

        let accent = accent_color(settings.accent, is_dark);
        let wash = accent_wash(settings.accent, is_dark);

        if is_dark {
            Self {
                glass_top: rgb(0x05080C).alpha(window_alpha).into(),
                glass_bottom: wash.alpha(window_alpha).into(),
                accent,
                surface: rgba(0xFFFFFF0F).into(),
                surface_strong: rgba(0xFFFFFF1F).into(),
                cell_empty: rgba(0xFFFFFF0A).into(),
                hairline: rgba(0xFFFFFF1F).into(),
                text: rgb(0xF4F7F7).into(),
                text_muted: if high_contrast {
                    rgb(0xD8E0DF).into()
                } else {
                    rgb(0x97A6A3).into()
                },
                // A grey that sits above the dark glass rather than sinking into
                // it: still clearly a dark grey, still readable at low opacity.
                piece_fill: rgb(0x2B313A).alpha(piece_alpha).into(),
                piece_outline: rgba(0xFFFFFF4F).into(),
                ghost_fill: rgba(0xFFFFFF0A).into(),
                ghost_outline: rgba(0xFFFFFF3D).into(),
                clear_flash: rgba(0xFFFFFFD9).into(),
                scrim: rgba(0x05080CD9).into(),
                is_dark,
                high_contrast,
            }
        } else {
            Self {
                glass_top: rgb(0xF7FAFA).alpha(window_alpha).into(),
                glass_bottom: wash.alpha(window_alpha).into(),
                accent,
                surface: rgba(0xFFFFFF8C).into(),
                surface_strong: rgba(0xFFFFFFD9).into(),
                cell_empty: rgba(0x0B14130F).into(),
                hairline: rgba(0x0B141324).into(),
                text: rgb(0x111C1A).into(),
                text_muted: if high_contrast {
                    rgb(0x2B3836).into()
                } else {
                    rgb(0x5D6D6A).into()
                },
                piece_fill: rgb(0x3C434C).alpha(piece_alpha).into(),
                piece_outline: rgba(0x0B141347).into(),
                ghost_fill: rgba(0x0B14130D).into(),
                ghost_outline: rgba(0x0B141347).into(),
                clear_flash: rgba(0x111C1ACC).into(),
                scrim: rgba(0xF7FAFAD9).into(),
                is_dark,
                high_contrast,
            }
        }
    }

    /// The text drawn inside a block in high contrast.
    pub fn piece_letter(&self) -> Hsla {
        if self.is_dark {
            rgba(0xFFFFFFD9).into()
        } else {
            rgba(0xFFFFFFE6).into()
        }
    }
}

/// The bright accent for `accent`, tuned for the palette in use.
///
/// The dark palette needs a luminous accent to read against near-black; the
/// light one needs a deeper tone to keep its contrast against near-white.
fn accent_color(accent: AccentColor, is_dark: bool) -> Hsla {
    let color: Rgba = if is_dark {
        match accent {
            AccentColor::UltramarineGreen => rgb(0x2BE6B0),
            AccentColor::Emerald => rgb(0x3FDD85),
            AccentColor::Ultramarine => rgb(0x6D95FF),
            AccentColor::Amber => rgb(0xFFB42E),
            AccentColor::Magenta => rgb(0xFF61AC),
        }
    } else {
        match accent {
            AccentColor::UltramarineGreen => rgb(0x0C8E6C),
            AccentColor::Emerald => rgb(0x158A4C),
            AccentColor::Ultramarine => rgb(0x2E55C9),
            AccentColor::Amber => rgb(0x9A6500),
            AccentColor::Magenta => rgb(0xB82A69),
        }
    };
    color.into()
}

/// The accent-tinted end of the glass gradient, before the window opacity is
/// applied.
fn accent_wash(accent: AccentColor, is_dark: bool) -> Rgba {
    if is_dark {
        match accent {
            AccentColor::UltramarineGreen => rgb(0x07322B),
            AccentColor::Emerald => rgb(0x06301C),
            AccentColor::Ultramarine => rgb(0x0B1E4A),
            AccentColor::Amber => rgb(0x33230A),
            AccentColor::Magenta => rgb(0x340C2A),
        }
    } else {
        match accent {
            AccentColor::UltramarineGreen => rgb(0xC9E9DF),
            AccentColor::Emerald => rgb(0xCDE9D4),
            AccentColor::Ultramarine => rgb(0xD3DEF7),
            AccentColor::Amber => rgb(0xF4E5C7),
            AccentColor::Magenta => rgb(0xF4D7E6),
        }
    }
}
