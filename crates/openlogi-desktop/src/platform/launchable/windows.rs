//! The Start menu's "All apps" list, read from the shell's Applications
//! folder: desktop programs, Store apps and games under the names Start shows.
//!
//! Start Menu shortcuts alone would miss every Store app, and following them
//! to their executables would lose their arguments.

#![expect(unsafe_code, reason = "enumerating a shell folder through COM")]

use std::path::Path;

use anyhow::Context as _;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

use windows::core::{GUID, Interface as _, PWSTR};

use super::LaunchableApp;

/// Where the shell resolves an application by its ID.
const APPS_FOLDER: &str = r"shell:AppsFolder\";

/// `System.Link.TargetParsingPath`: the file a Start menu shortcut leads to.
const LINK_TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};

/// Shell folders belong to a single-threaded apartment, which a thread of the
/// shared pool may not be in, so the listing runs on a thread of its own.
pub(super) fn start_menu_apps() -> anyhow::Result<Vec<LaunchableApp>> {
    std::thread::Builder::new()
        .name("start-menu-apps".into())
        .spawn(|| {
            // SAFETY: a new thread enters its first apartment, with no reserved
            // parameter.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
            let apps = list();
            // SAFETY: balances the successful call above on the same thread,
            // after `list` released every interface it obtained.
            unsafe { CoUninitialize() };
            apps
        })?
        .join()
        .map_err(|_| anyhow::anyhow!("the Start menu listing panicked"))?
}

fn list() -> anyhow::Result<Vec<LaunchableApp>> {
    // SAFETY: COM is initialized on this thread; the folder ID is a constant
    // and no access token is passed.
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }
            .context("open the Applications folder")?;
    // SAFETY: `folder` is a live shell item and the handler ID is a constant.
    let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }
        .context("enumerate the Applications folder")?;
    let mut apps = Vec::new();
    loop {
        let mut next = [None];
        // SAFETY: `next` is writable storage for the one item asked for.
        unsafe { items.Next(&mut next, None) }.context("read the Applications folder")?;
        // An empty slot ends the list.
        let [Some(item)] = next else {
            return Ok(apps);
        };
        // An entry that cannot name itself cannot be offered; the rest can.
        if let (Ok(name), Ok(id)) = (
            display_name(&item, SIGDN_NORMALDISPLAY),
            display_name(&item, SIGDN_PARENTRELATIVEPARSING),
        ) {
            apps.push(LaunchableApp {
                name: name.trim().to_owned(),
                target: target(&id),
                // A Store app has no file to show; its ID names its publisher.
                location: link_target(&item).unwrap_or(id),
            });
        }
    }
}

fn display_name(item: &IShellItem, form: SIGDN) -> windows::core::Result<String> {
    // SAFETY: `item` is a live shell item.
    let name = unsafe { item.GetDisplayName(form) }?;
    // SAFETY: the shell handed this string over just above.
    Ok(unsafe { take_string(name) })
}

/// The file `item` leads to, if it is a shortcut to one.
fn link_target(item: &IShellItem) -> Option<String> {
    let item: IShellItem2 = item.cast().ok()?;
    // SAFETY: `item` is a live shell item and the key outlives the call.
    let path = unsafe { item.GetString(&LINK_TARGET) }.ok()?;
    // SAFETY: the shell handed this string over just above.
    Some(unsafe { take_string(path) }).filter(|path| !path.is_empty())
}

/// Copy and free a string the shell allocated for its caller.
///
/// # Safety
///
/// `text` must be a NUL-terminated string from the COM task allocator that
/// nothing else reads or frees.
unsafe fn take_string(text: PWSTR) -> String {
    // SAFETY: the caller hands over a live NUL-terminated string, which is
    // read before it is freed exactly once.
    unsafe {
        let copy = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.as_ptr().cast()));
        copy
    }
}

/// What opens the application `id` names. A link or a full path opens as it
/// is; any other ID means something only inside the Applications folder.
fn target(id: &str) -> String {
    if id.contains("://") || Path::new(id).is_absolute() {
        id.to_owned()
    } else {
        format!("{APPS_FOLDER}{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folder_relative_ids_go_through_the_applications_folder() {
        for (id, opens) in [
            ("Chrome", r"shell:AppsFolder\Chrome"),
            (
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            ),
            (
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\VideoLAN\VLC\vlc.exe",
                r"shell:AppsFolder\{6D809377-6AF0-444B-8957-A3773F02200E}\VideoLAN\VLC\vlc.exe",
            ),
            (r"C:\Tools\app.exe", r"C:\Tools\app.exe"),
            ("steam://rungameid/620", "steam://rungameid/620"),
        ] {
            assert_eq!(target(id), opens);
        }
    }

    /// Every Windows installation lists File Explorer in Start; its ID does
    /// not depend on the display language.
    #[test]
    fn the_start_menu_lists_named_targets_the_shell_resolves() {
        use windows::Win32::UI::Shell::SHCreateItemFromParsingName;
        use windows::core::HSTRING;

        let apps = start_menu_apps().expect("the Start menu is readable");
        assert!(apps.iter().all(|app| !app.name.is_empty()));
        let explorer = apps
            .iter()
            .find(|app| app.target.ends_with("Microsoft.Windows.Explorer"))
            .expect("File Explorer is listed");

        assert!(
            apps.iter().any(|app| Path::new(&app.location).is_file()),
            "desktop programs show the file they run"
        );

        let path = HSTRING::from(explorer.target.as_str());
        // SAFETY: a test thread enters and leaves its own apartment around one
        // lookup; the item is released before the apartment is left.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .expect("a COM apartment");
            let found = SHCreateItemFromParsingName::<_, _, IShellItem>(&path, None).map(drop);
            CoUninitialize();
            found.expect("the shell resolves the target");
        }
    }
}
