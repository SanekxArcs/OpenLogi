use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::color::Rgb;

/// A color the user marks an Actions Ring item with, so it is recognized
/// before its name is read: one of a few far-apart presets, or any other.
///
/// Written as the preset's name (`"teal"`) or as `"#rrggbb"`. The frontends own
/// the shades each is drawn in, which keep its glyph readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum RingColor {
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Teal.
    Teal,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
    /// A color of the user's own.
    Custom(Rgb),
}

/// A ring color that is neither a preset's name nor `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("invalid ring color {input:?}: expected a name such as \"teal\" or \"#rrggbb\"")]
pub struct RingColorParseError {
    /// The rejected input.
    input: String,
}

impl RingColor {
    /// Every preset, in the order the settings offer them.
    pub const PRESETS: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Teal,
        Self::Blue,
        Self::Purple,
        Self::Pink,
    ];

    /// The catalog key of the color's name.
    #[must_use]
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::Red => "action_ring.color_red",
            Self::Orange => "action_ring.color_orange",
            Self::Yellow => "action_ring.color_yellow",
            Self::Green => "action_ring.color_green",
            Self::Teal => "action_ring.color_teal",
            Self::Blue => "action_ring.color_blue",
            Self::Purple => "action_ring.color_purple",
            Self::Pink => "action_ring.color_pink",
            Self::Custom(_) => "lighting.custom_color",
        }
    }
}

impl fmt::Display for RingColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Custom(color) => return write!(f, "#{color}"),
        })
    }
}

impl FromStr for RingColor {
    type Err = RingColorParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.strip_prefix('#') {
            Some(hex) => hex.parse().ok().map(Self::Custom),
            None => Self::PRESETS
                .into_iter()
                .find(|preset| preset.to_string() == text),
        }
        .ok_or_else(|| RingColorParseError { input: text.into() })
    }
}

impl TryFrom<String> for RingColor {
    type Error = RingColorParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<RingColor> for String {
    fn from(color: RingColor) -> Self {
        color.to_string()
    }
}
