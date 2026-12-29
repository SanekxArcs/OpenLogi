//! Picks an installed application for a ring item to open.

use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollStrategy, Styled as _, Subscription, Task, UniformListScrollHandle,
    Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::component::{
    Icon, IconName,
    button::Button,
    input::{InputEvent, InputState},
    popover::{Popover, PopoverState},
};

use super::ActionRingPanel;
use crate::features::binding_editor::compact_panel;
use crate::features::profiles::{ApplicationIconState, app_list, app_row, catalog_message};
use crate::platform::launchable::{LaunchableApp, launchable_apps};
use crate::ui::components::{control_input, localize_placeholder};
use crate::ui::theme::Palette;

/// The installed applications as last read.
enum Catalog {
    Loading,
    Ready(Rc<Vec<LaunchableApp>>),
    Failed,
}

/// The picker's search field and the applications it searches.
pub(super) struct AppPicker {
    search: Entity<InputState>,
    catalog: Catalog,
    pub(super) discover: fn() -> anyhow::Result<Vec<LaunchableApp>>,
    scroll: UniformListScrollHandle,
    /// The read in progress; dropping it drops its result.
    discovery: Option<Task<()>>,
    _search_changes: Subscription,
}

impl AppPicker {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr!("profiles.search_applications")));
        let search_changes = cx.subscribe(&search, |picker, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                picker.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        });
        Self {
            search,
            catalog: Catalog::Loading,
            discover: launchable_apps,
            scroll: UniformListScrollHandle::new(),
            discovery: None,
            _search_changes: search_changes,
        }
    }

    /// Start a fresh search and read the applications again, so one installed
    /// since the last time is there. The last list shows until then.
    fn opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        let discover = self.discover;
        self.discovery = Some(cx.spawn(async move |picker, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { discover() })
                .await;
            let _ = picker.update(cx, |picker, cx| {
                match found {
                    Ok(apps) => picker.catalog = Catalog::Ready(Rc::new(apps)),
                    Err(error) => {
                        tracing::warn!(%error, "could not list the installed applications");
                        if !matches!(picker.catalog, Catalog::Ready(_)) {
                            picker.catalog = Catalog::Failed;
                        }
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

/// The applications whose name contains every word of `query`.
fn matching(apps: &[LaunchableApp], query: &str) -> Vec<LaunchableApp> {
    let query = query.to_lowercase();
    apps.iter()
        .filter(|app| {
            let name = app.name.to_lowercase();
            query.split_whitespace().all(|word| name.contains(word))
        })
        .cloned()
        .collect()
}

/// The button that opens the searchable list of installed applications.
pub(super) fn app_picker_button(
    view: &Entity<ActionRingPanel>,
    picker: &Entity<AppPicker>,
    pal: Palette,
) -> impl IntoElement {
    let (view, opened, shown) = (view.clone(), picker.clone(), picker.clone());
    Popover::new("ring-app-picker")
        // `compact_panel` is the surface.
        .appearance(false)
        .trigger(
            Button::new("ring-choose-app")
                .debug_selector(|| "ring-choose-app".into())
                .compact()
                .label(tr!("action_ring.choose_app")),
        )
        .on_open_change(move |open, window, cx| {
            if *open {
                opened.update(cx, |picker, cx| {
                    picker.opened(window, cx);
                    // After the popover has taken focus for itself.
                    let search = picker.search.clone();
                    window.defer(cx, move |window, cx| {
                        search.focus_handle(cx).focus(window, cx);
                    });
                });
            }
        })
        .content(move |_, window, cx| picker_content(&view, &shown, pal, window, cx))
}

fn picker_content(
    view: &Entity<ActionRingPanel>,
    picker: &Entity<AppPicker>,
    pal: Palette,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> gpui::Div {
    let popover = cx.entity().downgrade();
    let search = picker.read(cx).search.clone();
    localize_placeholder(&search, tr!("profiles.search_applications"), window, cx);
    let query = search.read(cx).value();
    let scroll = picker.read(cx).scroll.clone();
    let (rows, message) = match &picker.read(cx).catalog {
        Catalog::Loading => (Vec::new(), Some(tr!("profiles.loading_applications"))),
        Catalog::Failed => (
            Vec::new(),
            Some(tr!("profiles.application_catalog_unavailable")),
        ),
        Catalog::Ready(apps) => {
            let rows = matching(apps, &query);
            let none = rows
                .is_empty()
                .then(|| tr!("profiles.no_applications_found"));
            (rows, none)
        }
    };
    let view = view.clone();
    compact_panel(pal)
        .debug_selector(|| "ring-app-picker".into())
        .w(px(320.))
        .gap_1p5()
        .child(
            div().debug_selector(|| "ring-app-search".into()).child(
                control_input(&search)
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).text_color(pal.text_muted)),
            ),
        )
        .when_some(message, |panel, message| {
            panel.child(catalog_message(message, pal))
        })
        .child(app_list(
            "ring-app-list",
            rows.len(),
            &scroll,
            move |index, _| {
                let app = rows[index].clone();
                let (view, popover) = (view.clone(), popover.clone());
                app_row(
                    ("ring-app", index),
                    app.name.clone(),
                    app.location.clone(),
                    ApplicationIconState::Missing,
                    pal,
                    move |window, cx| {
                        view.update(cx, |panel, cx| {
                            panel.commit_application(&app.target, &app.name, cx);
                        });
                        let _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
                    },
                )
                .debug_selector(move || format!("ring-app-{index}"))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_matches_words_of_the_name_in_any_order_and_case() {
        let apps = ["Google Chrome", "Visual Studio Code", "Обліковка"].map(|name| LaunchableApp {
            name: name.to_owned(),
            target: "chrome-target".to_owned(),
            location: "chrome-location".to_owned(),
        });
        let names = |query| {
            matching(&apps, query)
                .into_iter()
                .map(|app| app.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names("chrome"),
            ["Google Chrome"],
            "a target is not searched"
        );
        assert_eq!(names(" code  visual "), ["Visual Studio Code"]);
        assert_eq!(names("ОБЛІК"), ["Обліковка"]);
        assert_eq!(names("").len(), 3);
        assert!(names("firefox").is_empty());
    }
}
