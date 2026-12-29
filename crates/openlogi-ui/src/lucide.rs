//! The whole [Lucide](https://lucide.dev) icon library, embedded for the icons
//! users pick for Actions Ring items.
//!
//! The settings app searches it and both frontends draw from it, so an icon
//! found in the settings is always one the ring can show.

use std::borrow::Cow;
use std::sync::LazyLock;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit_assets::AllAssets;
use openlogi_core::binding::LucideIcon;

use crate::action_icons::ActionIcons;

const FOLDER: &str = "icons/";

/// Every icon of the library, in alphabetical order.
static ICONS: LazyLock<Vec<LucideIcon>> = LazyLock::new(|| {
    let mut names: Vec<String> = AllAssets
        .list(FOLDER)
        .unwrap_or_default()
        .iter()
        .filter_map(|path| Some(path.strip_prefix(FOLDER)?.strip_suffix(".svg")?.to_owned()))
        .collect();
    names.sort_unstable();
    names
        .into_iter()
        .filter_map(|name| LucideIcon::try_new(name).ok())
        .collect()
});

/// The asset path that draws `icon`, or `None` when the library has no icon
/// of that name, so the caller can fall back to a built-in one.
#[must_use]
pub fn asset_path(icon: &LucideIcon) -> Option<SharedString> {
    ICONS
        .binary_search_by(|known| known.as_ref().cmp(icon.as_ref()))
        .ok()
        .map(|_| SharedString::from(format!("{FOLDER}{icon}.svg")))
}

/// The icons whose name holds every word of `query`, best match first: the
/// name itself, then names that start with it, then the rest, each in
/// alphabetical order. A blank query matches nothing.
#[must_use]
pub fn search(query: &str) -> Vec<&'static LucideIcon> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let name = words.join("-");
    let mut found: Vec<&LucideIcon> = ICONS
        .iter()
        .filter(|icon| words.iter().all(|word| icon.as_ref().contains(word)))
        .collect();
    found.sort_by_key(|icon| {
        let icon: &str = icon.as_ref();
        (icon != name, !icon.starts_with(&name))
    });
    found
}

/// What the ring draws from: the built-in glyphs, then the library.
pub struct RingAssets;

impl AssetSource for RingAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ActionIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = ActionIcons.list(path)?;
        paths.extend(AllAssets.list(path)?);
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(query: &str) -> Vec<&'static str> {
        search(query).into_iter().map(AsRef::as_ref).collect()
    }

    #[test]
    fn a_search_leads_with_the_closest_names() {
        let found = names("Calendar");
        assert_eq!(found[0], "calendar");
        assert!(found[1].starts_with("calendar-"), "{found:?}");
        assert_eq!(names("heart calendar"), ["calendar-heart"]);
        assert!(names("  ").is_empty());
        assert!(names("no such icon").is_empty());
    }

    #[test]
    fn every_found_icon_can_be_drawn() {
        assert!(ICONS.len() > 1500, "the whole library is embedded");
        for icon in ICONS.iter() {
            let path = asset_path(icon).expect("a listed icon has a path");
            assert!(matches!(RingAssets.load(&path), Ok(Some(_))), "{path}");
        }
    }

    #[test]
    fn an_unknown_name_has_no_path() {
        let unknown = LucideIcon::try_new("no-such-icon").expect("a valid name");
        assert_eq!(asset_path(&unknown), None);
    }
}
