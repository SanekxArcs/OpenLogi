use nutype::nutype;

/// The name of an icon of the [Lucide](https://lucide.dev) library, such as
/// `calendar-heart`.
///
/// Only the form is checked, lowercase words joined by hyphens, so a name is
/// always safe inside an asset path. Which names have a drawing is known to
/// the frontends that embed the library, not to the config.
#[nutype(
    validate(not_empty, predicate = is_icon_name),
    derive(Clone, Debug, PartialEq, Eq, Hash, AsRef, Display, TryFrom, Serialize, Deserialize),
)]
pub struct LucideIcon(String);

fn is_icon_name(name: &str) -> bool {
    name.bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
