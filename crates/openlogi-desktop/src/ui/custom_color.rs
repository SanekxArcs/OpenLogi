//! The state behind a control that picks any color: palette, sliders and a hex
//! field in the stock [`ColorPicker`](gpui_kit::component::color_picker::ColorPicker),
//! written once an edit in it settles. The panel still renders the control
//! from [`CustomColorPicker::state`].

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, Hsla, Rgba, Subscription, Window,
};
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::slider::SliderEvent;
use openlogi_core::color::Rgb;
use regex::Regex;

/// A picker color as 8-bit RGB. What takes one has no alpha, so a
/// translucent pick counts at full color.
pub(crate) fn rgb_of(color: Hsla) -> Rgb {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0.0..=255.0 before the cast"
    )]
    fn channel(value: f32) -> u8 {
        (value.clamp(0., 1.) * 255.).round() as u8
    }
    let color = Rgba::from(color);
    Rgb::new(channel(color.r), channel(color.g), channel(color.b))
}

/// One report from the custom-color picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickerReport {
    /// It opened, closed or redrew, showing `shown`.
    Notified { shown: Option<Rgb> },
    /// Its color changed to this one.
    Changed(Rgb),
    /// A slider thumb was let go on this color.
    Released(Rgb),
    /// Its hex field was typed in.
    Typed,
    /// Its hex field lost focus, showing `shown`. Leaving the page does that
    /// too, by no longer drawing the field.
    FieldLeft { shown: Option<Rgb> },
}

/// Where an edit in the custom-color picker stands.
///
/// A palette pick or a hex commit closes the picker before it reports the
/// color, so a color a closed picker reports is final. A slider drag reports
/// every step while the picker stays open; its release writes it, the way
/// [`CommitSlider`](crate::ui::commit_slider::CommitSlider) does, because
/// leaving the page does not close the picker. A typed hex color is only previewed, so it is written on Enter, when the
/// picker is dismissed, or when the field loses focus — which leaving the
/// page does without closing the picker.
///
/// Those last two can come after the selection moved on: a deep link opens
/// another device before the old field stops drawing, and one panel serves
/// every device or item. A typed color therefore keeps the `Owner` it was
/// typed for, and is dropped unless that is still the selected one.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PickerEdit<Owner> {
    /// The picker is closed and holds nothing to write.
    Closed,
    /// The picker is open with nothing waiting to be written.
    Open,
    /// The picker is open on a color typed for `owner`, only previewed.
    Typed { owner: Owner },
}

impl<Owner: Clone + PartialEq> PickerEdit<Owner> {
    /// The edit after the picker, now `open` with `current` selected, sent
    /// `report`, and the color to write now, if any.
    fn next(self, open: bool, current: &Owner, report: PickerReport) -> (Self, Option<Rgb>) {
        let resting = if open { Self::Open } else { Self::Closed };
        match report {
            PickerReport::Changed(color) if !open => (Self::Closed, Some(color)),
            // A drag step; it replaces a typed color, and its release writes.
            PickerReport::Changed(_) => (Self::Open, None),
            PickerReport::Released(color) => (resting, Some(color)),
            PickerReport::Typed if open => (
                Self::Typed {
                    owner: current.clone(),
                },
                None,
            ),
            PickerReport::Typed => (Self::Closed, None),
            PickerReport::FieldLeft { shown } => (resting, self.typed_for(current, shown)),
            PickerReport::Notified { shown } => match (self, open) {
                (edit @ Self::Typed { .. }, false) => {
                    (Self::Closed, edit.typed_for(current, shown))
                }
                (Self::Closed, true) => (Self::Open, None),
                (edit, true) => (edit, None),
                (_, false) => (Self::Closed, None),
            },
        }
    }

    /// `shown`, when this edit is a color typed for `current`.
    fn typed_for(&self, current: &Owner, shown: Option<Rgb>) -> Option<Rgb> {
        match self {
            Self::Typed { owner } if owner == current => shown,
            _ => None,
        }
    }
}

/// What takes each settled color.
type OnPick = Box<dyn Fn(Rgb, &mut App)>;

/// A color picker and the edit in progress in it.
///
/// `Owner` names what the picked color goes to, such as a device's key; see
/// [`PickerEdit`].
pub(crate) struct CustomColorPicker<Owner> {
    state: Entity<ColorPickerState>,
    /// Only [`Self::reported`] moves it.
    edit: PickerEdit<Owner>,
    owner: Box<dyn Fn(&App) -> Owner>,
    on_pick: OnPick,
    _subscriptions: Vec<Subscription>,
}

impl<Owner: Clone + PartialEq + 'static> CustomColorPicker<Owner> {
    /// A picker that hands each settled color to `on_pick`, where `owner`
    /// tells what is selected to take it.
    pub(crate) fn new(
        owner: impl Fn(&App) -> Owner + 'static,
        on_pick: impl Fn(Rgb, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| ColorPickerState::new(window, cx));
        let (hex_input, sliders) = {
            let state = state.read(cx);
            (state.hex_input().clone(), state.sliders().clone())
        };
        // The stock field refuses a code pasted without its `#`.
        #[expect(clippy::expect_used, reason = "the pattern is a literal")]
        let hex_code = Regex::new("^#?[0-9a-fA-F]{0,8}$").expect("a valid pattern");
        hex_input.update(cx, |input, cx| input.set_pattern(hex_code, window, cx));
        let hex_focus = hex_input.read(cx).focus_handle(cx);
        let mut subscriptions = vec![
            cx.subscribe(&state, |this, _, event: &ColorPickerEvent, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event {
                    this.reported(PickerReport::Changed(rgb_of(*color)), cx);
                }
            }),
            // Opening and closing only notify.
            cx.observe(&state, |this, state, cx| {
                let shown = state.read(cx).displayed_color().map(rgb_of);
                this.reported(PickerReport::Notified { shown }, cx);
                // The panel draws the open popover.
                cx.notify();
            }),
            // Only a typed edit changes the field; the picker writes it
            // without an event. It reads only a code with its `#`, so hand
            // it one pasted without.
            cx.subscribe_in(&hex_input, window, |this, input, event, window, cx| {
                let bare = input.read(cx).value().parse::<Rgb>().ok();
                match event {
                    InputEvent::Change => {
                        if let Some(color) = bare {
                            this.state.update(cx, |state, cx| {
                                state.preview_hex(&format!("#{color}"), window, cx)
                            });
                        }
                        this.reported(PickerReport::Typed, cx);
                    }
                    InputEvent::PressEnter { .. } => {
                        if let Some(color) = bare {
                            this.state.update(cx, |state, cx| {
                                state.commit_hex(&format!("#{color}"), window, cx)
                            });
                        }
                    }
                    _ => {}
                }
            }),
            cx.on_blur(&hex_focus, window, |this, _, cx| {
                let shown = this.state.read(cx).displayed_color().map(rgb_of);
                this.reported(PickerReport::FieldLeft { shown }, cx);
            }),
        ];
        for slider in [
            sliders.hue(),
            sliders.saturation(),
            sliders.lightness(),
            sliders.alpha(),
        ] {
            // Each drag step already moved the picker's color, so it holds
            // the released one.
            subscriptions.push(cx.subscribe(slider, |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Release(_) = event
                    && let Some(color) = this.state.read(cx).value()
                {
                    this.reported(PickerReport::Released(rgb_of(color)), cx);
                }
            }));
        }
        Self {
            state,
            edit: PickerEdit::Closed,
            owner: Box::new(owner),
            on_pick: Box::new(on_pick),
            _subscriptions: subscriptions,
        }
    }

    /// The stock picker's state, to render its control from.
    pub(crate) const fn state(&self) -> &Entity<ColorPickerState> {
        &self.state
    }

    /// Whether the control shows keyboard focus, under the same
    /// keyboard-only rule as `focus_visible`.
    pub(crate) fn focus_visible(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).focus_handle(cx).is_focused(window) && window.last_input_was_keyboard()
    }

    /// Keep the closed picker on `color`, so it opens there after the
    /// selection or its color changed. An open one belongs to the user.
    pub(crate) fn sync(&self, color: Hsla, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if !state.is_open() && state.value() != Some(color) {
            self.state
                .update(cx, |state, cx| state.set_value(color, window, cx));
        }
    }

    /// Move the edit on a picker report, and hand on what it settles.
    fn reported(&mut self, report: PickerReport, cx: &mut Context<Self>) {
        let open = self.state.read(cx).is_open();
        let current = (self.owner)(cx);
        let (edit, write) =
            std::mem::replace(&mut self.edit, PickerEdit::Closed).next(open, &current, report);
        self.edit = edit;
        if let Some(color) = write {
            (self.on_pick)(color, cx);
        }
    }
}

#[cfg(test)]
mod tests;
