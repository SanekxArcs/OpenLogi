//! The thumb wheel's sensitivity row, shown in the Pointer tab's Scrolling
//! card beside the main wheel's settings.
//!
//! It is a per-device override of the app-wide default in Settings → General:
//! dragging writes this mouse's own value, and a mouse without one shows the
//! default.

use gpui::{Context, IntoElement, ParentElement, Render, Styled, Subscription, Window};
use gpui_kit::component::{slider::Slider, v_flex};
use openlogi_core::config::ThumbwheelSensitivity;

use crate::state::{AppState, DeviceRecord, SmartShiftLoad, StateEvent, StateEvents};
use crate::ui::commit_slider::{CommitSlider, SliderRange};
use crate::ui::slider_row::SliderRow;

pub struct ThumbWheelPanel {
    slider: CommitSlider<ThumbwheelSensitivity>,
    _state_obs: Subscription,
}

impl ThumbWheelPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // Persist on release only; a drag just moves the numeric label.
        let slider = CommitSlider::new(
            SliderRange::new(ThumbwheelSensitivity::MIN, ThumbwheelSensitivity::MAX),
            ThumbwheelSensitivity::DEFAULT,
            cx,
            |_, sensitivity, cx| {
                AppState::apply(cx, |state| {
                    state
                        .current_record()
                        .and_then(DeviceRecord::settings_key)
                        .map_or_else(StateEvents::none, |key| {
                            state.commit_device_thumbwheel_sensitivity(&key, sensitivity)
                        })
                });
            },
        );
        let state_obs = AppState::repaint_on(cx, |event| {
            matches!(
                event,
                StateEvent::SmartShiftChanged(_) | StateEvent::DeviceConfigChanged(_)
            )
        });
        Self {
            slider,
            _state_obs: state_obs,
        }
    }
}

impl Render for ThumbWheelPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The row has always shown for the mice whose SmartShift reads back,
        // the wheel family that carries a thumb wheel; keep that gate.
        let committed = AppState::try_read(cx).and_then(|state| {
            let record = state.current_record()?;
            matches!(
                state.smartshift_load_for(&record.device_key()),
                SmartShiftLoad::Ready(_)
            )
            .then(|| state.device_thumbwheel_sensitivity(&record.config_key))
        });
        let Some(committed) = committed else {
            return v_flex();
        };
        // Re-seat the thumb on a device switch or an external config change,
        // never mid-drag.
        self.slider.sync(committed, window, cx);
        let display = self.slider.shown(committed);
        // Its own top padding stands in for the card's row gap, so a mouse
        // without the row leaves no gap behind.
        v_flex().w_full().pt_4().child(
            SliderRow::new(
                tr!("pointer.thumb_wheel_sensitivity"),
                Slider::new(self.slider.slider()).horizontal(),
            )
            .value(
                display.to_string(),
                [ThumbwheelSensitivity::MAX.to_string()],
            )
            .description(tr!("pointer.thumbwheel_sensitivity_description")),
        )
    }
}
