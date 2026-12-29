//! The brand accent — the one colour both GPUI processes paint with.
//!
//! It does *not* flip with the OS appearance: it is saturated enough to read on
//! the settings app's light card surfaces and on the overlay's near-black ring
//! panel alike, so a single constant serves both. That is why it lives here
//! rather than in either binary — the overlay cannot depend on
//! `openlogi-desktop`, and a local copy is how the ring ended up drawing a blue
//! of its own, five degrees of hue off the brand.
//!
//! The shades of an Actions Ring item's [`RingColor`] live here for the same
//! reason: the ring and its preview in the settings must match.
//!
//! Everything else stays with its owner: the settings app's status hues and its
//! appearance-derived surface and text colours are resolved from the active
//! `gpui-component` theme, which this crate deliberately does not depend on, and
//! the overlay never draws them.

use gpui::{Hsla, Rgba, rgb};
use openlogi_core::binding::RingColor;

/// Primary action / selection blue. The brand colour, identical in both
/// appearances.
pub const ACCENT_BLUE: u32 = 0x003b_82f6;

/// [`ACCENT_BLUE`] as an [`Hsla`], so callers stop re-`rgb()`-ing the constant.
#[must_use]
pub fn accent() -> Hsla {
    rgb(ACCENT_BLUE).into()
}

/// The accent at a different lightness, keeping its hue and saturation.
///
/// The overlay draws its ring on a near-black panel, where the brand lightness
/// sits too close to the white glyph the slot carries; the settings app never
/// needs to move it. Shifting only `l` is what keeps that a *shade of the
/// accent* rather than a second blue — the drift this module exists to prevent.
#[must_use]
pub fn accent_at_lightness(lightness: f32) -> Hsla {
    Hsla {
        l: lightness,
        ..accent()
    }
}

/// A grey: no hue, no saturation, at `lightness` with `alpha`.
///
/// The overlay's floating surfaces commit to fixed greys rather than follow a
/// theme, and each window picks its own lightness — but the shape of a grey is
/// one decision, kept here so the ring, the notices, and the key indicators
/// stop writing it out by hand (the `ui-neutral-owner` guard holds them to it).
/// The settings app never calls this: its greys come from the active theme.
#[must_use]
pub const fn neutral(lightness: f32, alpha: f32) -> Hsla {
    Hsla {
        h: 0.0,
        s: 0.0,
        l: lightness,
        a: alpha,
    }
}

/// WCAG minimum contrast for a non-text indicator, such as a glyph or the fill
/// marking a selected segment against the surface it rests on.
pub const MIN_NON_TEXT_CONTRAST: f32 = 3.;

/// The WCAG contrast of `foreground` over `background`, from 1 to 21.
#[must_use]
pub fn contrast_ratio(foreground: Hsla, background: Hsla) -> f32 {
    fn luminance(color: Rgba) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }

    let background = background.to_rgb();
    let foreground = background.blend(foreground.to_rgb());
    let (lighter, darker) = {
        let foreground = luminance(foreground);
        let background = luminance(background);
        if foreground > background {
            (foreground, background)
        } else {
            (background, foreground)
        }
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// `color` as it is when `readable` already, else the nearest shade of it that
/// is, going lighter (`step` above zero) or darker.
fn nearest_shade(mut color: Hsla, step: f32, readable: impl Fn(Hsla) -> bool) -> Hsla {
    while !readable(color) && (step < 0.0 && color.l > 0.0 || step > 0.0 && color.l < 1.0) {
        color.l = (color.l + step).clamp(0.0, 1.0);
    }
    color
}

/// The lightness the accent drops to under a white glyph: the brand's own sits
/// too close to it.
const RING_FILL_L: f32 = 0.48;
/// The lightness of the rim around a [`ring_fill`].
const RING_RIM_L: f32 = 0.78;

/// The solid fill of a chosen Actions Ring slot of `color`, or of an
/// uncolored one: deep enough for the white glyph it carries.
///
/// How light a hue may be under white differs by hue, so each color brings its
/// own lightness; yellow has to go the darkest. A custom color goes only as
/// dark as it must.
#[must_use]
pub fn ring_fill(color: Option<RingColor>) -> Hsla {
    let (degrees, s, l) = match color {
        None | Some(RingColor::Blue) => return accent_at_lightness(RING_FILL_L),
        Some(RingColor::Red) => (0.0, 0.78, 0.48),
        Some(RingColor::Orange) => (24.0, 0.95, 0.44),
        Some(RingColor::Yellow) => (46.0, 0.95, 0.35),
        Some(RingColor::Green) => (130.0, 0.65, 0.33),
        Some(RingColor::Teal) => (178.0, 0.85, 0.32),
        Some(RingColor::Purple) => (268.0, 0.75, 0.56),
        Some(RingColor::Pink) => (325.0, 0.80, 0.52),
        Some(RingColor::Custom(color)) => {
            return nearest_shade(rgb(color.packed()).into(), -0.01, |fill| {
                contrast_ratio(neutral(1.0, 1.0), fill) >= MIN_NON_TEXT_CONTRAST
            });
        }
    };
    Hsla {
        h: degrees / 360.0,
        s,
        l,
        a: 1.0,
    }
}

/// The bright rim around a [`ring_fill`] of the same `color`.
#[must_use]
pub fn ring_rim(color: Option<RingColor>) -> Hsla {
    Hsla {
        l: RING_RIM_L,
        ..ring_fill(color)
    }
}

/// How `color` draws a glyph or an outline straight on `surface`: a light
/// shade on a dark surface, a deep one on a light surface. A custom color
/// moves only as far as its glyph needs to stand out from [`ring_wash`].
#[must_use]
pub fn ring_ink(color: RingColor, surface: Hsla) -> Hsla {
    if let RingColor::Custom(color) = color {
        let step = if surface.l < 0.5 { 0.01 } else { -0.01 };
        return nearest_shade(rgb(color.packed()).into(), step, |ink| {
            contrast_ratio(ink, ring_wash(surface, ink)) >= MIN_NON_TEXT_CONTRAST
        });
    }
    let fill = ring_fill(Some(color));
    Hsla {
        l: if surface.l < 0.5 { 0.70 } else { fill.l * 0.85 },
        ..fill
    }
}

/// `surface` with a breath of `ink` in it, keeping its opacity: the resting
/// fill of a colored slot.
#[must_use]
pub fn ring_wash(surface: Hsla, ink: Hsla) -> Hsla {
    surface.blend(ink.alpha(0.18))
}

#[cfg(test)]
mod tests {
    use openlogi_core::color::Rgb;

    use super::*;

    /// A custom color that already reads is drawn exactly as picked.
    #[test]
    fn a_readable_custom_color_is_not_changed() {
        let picked = RingColor::Custom(Rgb::new(0xc0, 0x40, 0x10));
        let exact = Hsla::from(rgb(0x00c0_4010));
        assert_eq!(ring_fill(Some(picked)), exact);
        assert_eq!(ring_ink(picked, neutral(0.94, 1.0)), exact);
    }

    /// A glyph needs 3:1 to be told apart (WCAG 1.4.11): white on a chosen
    /// slot, and the color itself on a resting one, light or dark.
    #[test]
    fn every_ring_color_keeps_its_glyph_readable() {
        let white = neutral(1.0, 1.0);
        // The corners and faces of the color cube stand for every custom color.
        let levels = [0x00, 0x80, 0xff];
        let custom = levels.into_iter().flat_map(|r| {
            levels
                .into_iter()
                .flat_map(move |g| levels.map(move |b| RingColor::Custom(Rgb::new(r, g, b))))
        });
        for color in RingColor::PRESETS.into_iter().chain(custom) {
            let chosen = contrast_ratio(white, ring_fill(Some(color)));
            assert!(chosen >= 3.0, "{color:?} chosen: {chosen}");
            for lightness in [0.20, 0.94] {
                let surface = neutral(lightness, 1.0);
                let ink = ring_ink(color, surface);
                let resting = contrast_ratio(ink, ring_wash(surface, ink));
                assert!(resting >= 3.0, "{color:?} on {lightness}: {resting}");
            }
        }
    }

    /// The overlay derives both its selected-slot fill and that slot's border
    /// from [`accent_at_lightness`]. Pin that the derivation carries the brand
    /// hue and saturation through, so an edit there cannot quietly reintroduce
    /// the second accent this module replaced.
    #[test]
    fn accent_shades_keep_the_brand_hue_and_saturation() {
        let brand = accent();
        for lightness in [RING_FILL_L, RING_RIM_L] {
            let shade = accent_at_lightness(lightness);
            assert!(
                (shade.h - brand.h).abs() < f32::EPSILON,
                "hue drifted at l={lightness}: {} vs {}",
                shade.h,
                brand.h
            );
            assert!(
                (shade.s - brand.s).abs() < f32::EPSILON,
                "saturation drifted at l={lightness}: {} vs {}",
                shade.s,
                brand.s
            );
            assert!(
                (shade.l - lightness).abs() < f32::EPSILON,
                "lightness not applied: {}",
                shade.l
            );
        }
    }
}
