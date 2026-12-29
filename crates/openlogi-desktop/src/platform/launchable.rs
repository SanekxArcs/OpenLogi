//! The applications this computer can launch, each with the target an
//! [`OpenApplication`](openlogi_core::binding::Action::OpenApplication)
//! action opens.
//!
//! This is not the catalog profiles pick from. A profile wants the identity a
//! running application reports, so that catalog keeps one entry per
//! executable; a launcher wants every entry the system's own launcher lists,
//! including the ones that share an executable or have no path at all.

#[cfg(target_os = "windows")]
mod windows;

/// One application as the system's launcher lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LaunchableApp {
    pub(crate) name: String,
    /// A path or URL the system opens to launch it.
    pub(crate) target: String,
    /// Where it lives, to tell apart two applications of one name.
    pub(crate) location: String,
}

/// Every application the system lists, by name. Blocking: run it on the
/// background executor.
pub(crate) fn launchable_apps() -> anyhow::Result<Vec<LaunchableApp>> {
    #[cfg(target_os = "windows")]
    let mut apps = windows::start_menu_apps()?;
    // The registration is what the action opens: a macOS app bundle, or a
    // desktop entry, which the Linux injector launches with its arguments.
    #[cfg(not(target_os = "windows"))]
    let mut apps: Vec<_> = appcatalog::applications()?
        .into_iter()
        .map(|app| {
            let registration = app.registration.to_string_lossy().into_owned();
            LaunchableApp {
                name: app.name,
                target: registration.clone(),
                location: registration,
            }
        })
        .collect();
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.target.clone()));
    apps.dedup();
    Ok(apps)
}
