//! One entry of an Actions Ring: an action, or a folder of further entries.

use serde::{Deserialize, Serialize};

use super::{ActionRingIcon, LucideIcon, RingAction, RingColor};
use crate::binding::Action;

/// What an [`ActionRingItem`] does when chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionRingItemKind {
    /// Run an action.
    Action(RingAction),
    /// Open a nested ring of further items.
    Folder(Vec<ActionRingItem>),
}

/// The icon a user chose for an item: one or the other, never both.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ChosenIcon {
    BuiltIn(ActionRingIcon),
    Lucide(LucideIcon),
}

/// One populated position of an Actions Ring.
///
/// Keeping the action (or folder) and its presentation overrides in one value
/// makes an orphan icon or name impossible: removing an item removes all of
/// it.
///
/// In TOML an action item is `{ action = "Copy" }` and a folder is
/// `{ label = "Browser", folder = [ { action = "NewTab" }, ... ] }`; both
/// take the optional `icon` (or `lucide`, an icon by its Lucide name),
/// `image`, `label` and `color` overrides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ItemRepr", into = "ItemRepr")]
pub struct ActionRingItem {
    kind: ActionRingItemKind,
    icon: Option<ChosenIcon>,
    image: Option<String>,
    label: Option<String>,
    color: Option<RingColor>,
}

/// Why a stored ring item could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ActionRingItemError {
    /// Neither `action` nor `folder` was given.
    #[error("an Actions Ring item needs either an `action` or a `folder`")]
    Empty,
    /// Both `action` and `folder` were given.
    #[error("an Actions Ring item cannot hold both an `action` and a `folder`")]
    Ambiguous,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    action: Option<RingAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<ActionRingIcon>,
    /// Wins over `icon` in a file that holds both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lucide: Option<LucideIcon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<RingColor>,
    /// Last: TOML writes an array of tables after the item's plain keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<Vec<ActionRingItem>>,
}

impl TryFrom<ItemRepr> for ActionRingItem {
    type Error = ActionRingItemError;

    fn try_from(repr: ItemRepr) -> Result<Self, Self::Error> {
        let kind = match (repr.action, repr.folder) {
            (Some(action), None) => ActionRingItemKind::Action(action),
            (None, Some(items)) => ActionRingItemKind::Folder(items),
            (None, None) => return Err(ActionRingItemError::Empty),
            (Some(_), Some(_)) => return Err(ActionRingItemError::Ambiguous),
        };
        Ok(Self {
            kind,
            icon: repr
                .lucide
                .map(ChosenIcon::Lucide)
                .or_else(|| repr.icon.map(ChosenIcon::BuiltIn)),
            image: repr.image,
            label: repr.label,
            color: repr.color,
        })
    }
}

impl From<ActionRingItem> for ItemRepr {
    fn from(item: ActionRingItem) -> Self {
        let (action, folder) = match item.kind {
            ActionRingItemKind::Action(action) => (Some(action), None),
            ActionRingItemKind::Folder(items) => (None, Some(items)),
        };
        let (icon, lucide) = match item.icon {
            Some(ChosenIcon::BuiltIn(icon)) => (Some(icon), None),
            Some(ChosenIcon::Lucide(icon)) => (None, Some(icon)),
            None => (None, None),
        };
        Self {
            action,
            icon,
            lucide,
            image: item.image,
            label: item.label,
            color: item.color,
            folder,
        }
    }
}

impl ActionRingItem {
    /// An item that runs `action`, shown with the action's own icon and name.
    #[must_use]
    pub const fn new(action: RingAction) -> Self {
        Self {
            kind: ActionRingItemKind::Action(action),
            icon: None,
            image: None,
            label: None,
            color: None,
        }
    }

    /// An empty folder named `label`.
    #[must_use]
    pub const fn folder(label: String) -> Self {
        Self {
            kind: ActionRingItemKind::Folder(Vec::new()),
            icon: None,
            image: None,
            label: Some(label),
            color: None,
        }
    }

    /// What this item does.
    #[must_use]
    pub const fn kind(&self) -> &ActionRingItemKind {
        &self.kind
    }

    /// The action this item runs, or `None` for a folder.
    #[must_use]
    pub fn action(&self) -> Option<&Action> {
        match &self.kind {
            ActionRingItemKind::Action(action) => Some(action.action()),
            ActionRingItemKind::Folder(_) => None,
        }
    }

    /// The items inside this folder, or `None` for an action.
    #[must_use]
    pub fn children(&self) -> Option<&[Self]> {
        match &self.kind {
            ActionRingItemKind::Folder(items) => Some(items),
            ActionRingItemKind::Action(_) => None,
        }
    }

    pub(super) const fn children_mut(&mut self) -> Option<&mut Vec<Self>> {
        match &mut self.kind {
            ActionRingItemKind::Folder(items) => Some(items),
            ActionRingItemKind::Action(_) => None,
        }
    }

    /// Whether this item opens a folder.
    #[must_use]
    pub const fn is_folder(&self) -> bool {
        matches!(self.kind, ActionRingItemKind::Folder(_))
    }

    /// How many levels of folders this item opens: none for an action, one
    /// for a folder of actions.
    pub(super) fn folder_levels(&self) -> usize {
        self.children().map_or(0, |items| {
            1 + items.iter().map(Self::folder_levels).max().unwrap_or(0)
        })
    }

    /// User-selected built-in icon, or `None` when there is none.
    #[must_use]
    pub const fn custom_icon(&self) -> Option<ActionRingIcon> {
        match &self.icon {
            Some(ChosenIcon::BuiltIn(icon)) => Some(*icon),
            Some(ChosenIcon::Lucide(_)) | None => None,
        }
    }

    /// User-selected icon of the Lucide library, or `None` when there is
    /// none.
    #[must_use]
    pub const fn lucide_icon(&self) -> Option<&LucideIcon> {
        match &self.icon {
            Some(ChosenIcon::Lucide(icon)) => Some(icon),
            Some(ChosenIcon::BuiltIn(_)) | None => None,
        }
    }

    /// The built-in icon to draw when neither [`Self::custom_image`] nor
    /// [`Self::lucide_icon`] applies: the chosen icon, else the action's own, else a folder.
    #[must_use]
    pub fn icon(&self) -> ActionRingIcon {
        self.custom_icon().unwrap_or_else(|| match &self.kind {
            ActionRingItemKind::Action(action) => ActionRingIcon::for_action(action.action()),
            ActionRingItemKind::Folder(_) => ActionRingIcon::Folder,
        })
    }

    /// Path of a user-chosen picture (SVG, PNG or JPEG) drawn in place of the
    /// icon, or `None`.
    #[must_use]
    pub fn custom_image(&self) -> Option<&str> {
        self.image.as_deref()
    }

    /// User-provided display label, or `None` to derive one from the action.
    /// Free text: the overlay renders it verbatim.
    #[must_use]
    pub fn custom_label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// The color the user marked this item with, or `None`.
    #[must_use]
    pub const fn color(&self) -> Option<RingColor> {
        self.color
    }

    /// The color this item is drawn in where `around` is what its folder is
    /// drawn in: its own, else its folder's.
    #[must_use]
    pub fn color_within(&self, around: Option<RingColor>) -> Option<RingColor> {
        self.color.or(around)
    }

    pub(super) fn replace_action(&mut self, action: RingAction) {
        self.kind = ActionRingItemKind::Action(action);
    }

    /// A newly chosen icon takes the place of a picture, which would
    /// otherwise keep covering it.
    pub(super) fn set_icon(&mut self, icon: Option<ActionRingIcon>) {
        self.icon = icon.map(ChosenIcon::BuiltIn);
        if self.icon.is_some() {
            self.image = None;
        }
    }

    /// As [`Self::set_icon`], for an icon of the Lucide library.
    pub(super) fn set_lucide_icon(&mut self, icon: LucideIcon) {
        self.icon = Some(ChosenIcon::Lucide(icon));
        self.image = None;
    }

    pub(super) fn set_image(&mut self, image: Option<String>) {
        self.image = image;
    }

    pub(super) const fn set_color(&mut self, color: Option<RingColor>) {
        self.color = color;
    }

    pub(super) fn set_label(&mut self, label: Option<String>) {
        self.label = label;
    }
}
