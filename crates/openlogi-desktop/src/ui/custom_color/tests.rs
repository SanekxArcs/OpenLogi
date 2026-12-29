use openlogi_core::color::Rgb;

use super::{PickerEdit, PickerReport};

/// A device's key, or no device.
type Owner = Option<String>;

const DRAGGED: Rgb = Rgb::new(0x11, 0x22, 0x33);
const TYPED: Rgb = Rgb::new(0x00, 0xff, 0xaa);

fn notified(shown: Rgb) -> PickerReport {
    PickerReport::Notified { shown: Some(shown) }
}

/// The device selected as `key`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "an `Owner` is what `PickerEdit::next` takes; `None` is no selection"
)]
fn device(key: &str) -> Owner {
    Some(key.to_string())
}

/// A color typed on the page of the device selected as `key`.
fn typed_on(key: &str) -> PickerEdit<Owner> {
    PickerEdit::Typed { owner: device(key) }
}

#[test]
fn a_color_reported_by_a_closed_picker_is_written_at_once() {
    // A palette pick or a hex commit closes the picker, then reports.
    for from in [PickerEdit::Closed, PickerEdit::Open, typed_on("a")] {
        assert_eq!(
            from.clone()
                .next(false, &device("a"), PickerReport::Changed(Rgb::WHITE)),
            (PickerEdit::Closed, Some(Rgb::WHITE)),
            "{from:?}"
        );
    }
}

#[test]
fn a_drag_is_written_on_release_and_the_picker_stays_open() {
    let a = device("a");
    let (edit, write) = PickerEdit::Closed.next(true, &a, notified(Rgb::WHITE));
    assert_eq!((edit.clone(), write), (PickerEdit::Open, None));
    let (edit, write) = edit.next(true, &a, PickerReport::Changed(Rgb::WHITE));
    assert_eq!((edit.clone(), write), (PickerEdit::Open, None));
    let (edit, write) = edit.next(true, &a, PickerReport::Changed(DRAGGED));
    assert_eq!((edit.clone(), write), (PickerEdit::Open, None));
    let (edit, write) = edit.next(true, &a, PickerReport::Released(DRAGGED));
    assert_eq!((edit.clone(), write), (PickerEdit::Open, Some(DRAGGED)));
    assert_eq!(
        edit.next(false, &a, notified(DRAGGED)),
        (PickerEdit::Closed, None),
        "closing does not write the released drag again"
    );
}

#[test]
fn a_typed_color_is_written_once_when_the_picker_is_dismissed() {
    let a = device("a");
    let (edit, write) = PickerEdit::Open.next(true, &a, PickerReport::Typed);
    assert_eq!((edit.clone(), write), (typed_on("a"), None));
    let (edit, write) = edit.next(true, &a, notified(TYPED));
    assert_eq!(
        (edit.clone(), write),
        (typed_on("a"), None),
        "a redraw keeps it"
    );
    let (edit, write) = edit.next(false, &a, notified(TYPED));
    assert_eq!((edit.clone(), write), (PickerEdit::Closed, Some(TYPED)));
    assert_eq!(
        edit.next(false, &a, notified(TYPED)),
        (PickerEdit::Closed, None)
    );
}

#[test]
fn a_typed_color_is_written_once_when_its_field_is_left() {
    let a = device("a");
    let left = PickerReport::FieldLeft { shown: Some(TYPED) };
    assert_eq!(
        typed_on("a").next(true, &a, left),
        (PickerEdit::Open, Some(TYPED)),
        "the picker stays open, with nothing left to write"
    );
    assert_eq!(
        PickerEdit::Open.next(false, &a, notified(TYPED)),
        (PickerEdit::Closed, None)
    );
    for from in [PickerEdit::Open, PickerEdit::Closed] {
        assert_eq!(
            from.clone().next(false, &a, left),
            (PickerEdit::Closed, None),
            "{from:?}"
        );
    }
}

/// A deep link can select another device before the typed-on page stops
/// drawing; the color typed for one device never lands on another.
#[test]
fn a_color_typed_for_another_device_is_dropped() {
    let b = device("b");
    let left = PickerReport::FieldLeft { shown: Some(TYPED) };
    assert_eq!(typed_on("a").next(true, &b, left), (PickerEdit::Open, None));
    assert_eq!(
        typed_on("a").next(false, &b, left),
        (PickerEdit::Closed, None)
    );
    assert_eq!(
        typed_on("a").next(false, &b, notified(TYPED)),
        (PickerEdit::Closed, None),
        "dismissing on the other device's page drops it too"
    );
    assert_eq!(
        typed_on("a").next(false, &None, notified(TYPED)),
        (PickerEdit::Closed, None),
        "with no device selected there is nothing to write it to"
    );
}

#[test]
fn typing_again_on_the_new_page_makes_the_color_its_own() {
    let b = device("b");
    let (edit, _) = typed_on("a").next(true, &b, PickerReport::Typed);
    assert_eq!(edit, typed_on("b"));
    assert_eq!(
        edit.next(false, &b, notified(TYPED)),
        (PickerEdit::Closed, Some(TYPED))
    );
}

#[test]
fn a_drag_after_typing_replaces_the_typed_color() {
    let a = device("a");
    let (edit, _) = typed_on("a").next(true, &a, PickerReport::Changed(DRAGGED));
    assert_eq!(edit, PickerEdit::Open);
    assert_eq!(
        edit.next(false, &a, notified(DRAGGED)),
        (PickerEdit::Closed, None)
    );
}

#[test]
fn closing_without_an_edit_writes_nothing() {
    for from in [PickerEdit::Open, PickerEdit::Closed] {
        assert_eq!(
            from.clone().next(false, &device("a"), notified(Rgb::WHITE)),
            (PickerEdit::Closed, None),
            "{from:?}"
        );
    }
}
