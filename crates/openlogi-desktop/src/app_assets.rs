//! The settings app's GPUI [`AssetSource`].
//!
//! Composes what the ring draws from ([`openlogi_ui::lucide::RingAssets`]) with
//! the one source only this app has: its embedded logo. The ring's Lucide
//! library also holds every icon behind gpui-component's `IconName`.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use openlogi_ui::lucide::RingAssets;

/// Asset path [`AppAssets`] resolves to the embedded app logo.
pub const LOGO: &str = "openlogi.png";

/// The 512×512 export of the app icon, embedded into the binary.
///
/// Not the 1024×1024 master: GPUI draws an image by sampling its
/// full-resolution texture bilinearly, without mipmaps, so a source many times
/// larger than the drawn size aliases rather than looking sharper. The largest
/// draw is the 96 pt About logo, 288 px at 3×; 512 px covers that and keeps
/// 0.5 MB out of the binary.
const LOGO_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../design/icon/openlogi-512.png"
));

/// GPUI asset source: the app logo, then the shared ring glyphs and the
/// Lucide library for everything else.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_BYTES)));
        }
        RingAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        RingAssets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_ring_and_kit_assets_remain_available() {
        let logo = AppAssets.load(LOGO).unwrap().unwrap();
        assert!(logo.starts_with(b"\x89PNG\r\n\x1a\n"));

        for path in [
            openlogi_ui::action_icons::RING_CANCEL_ICON,
            "icons/check.svg",
            "icons/chevron-down.svg",
            crate::features::audio::AUDIO_ICON,
        ] {
            let bytes = AppAssets.load(path).unwrap().unwrap();
            assert!(
                std::str::from_utf8(&bytes).unwrap().contains("<svg"),
                "missing SVG content for {path}"
            );
        }
    }
}
