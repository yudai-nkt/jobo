//! The order of input events with one timestamp (Rule 4.14).

use crate::event::Input;

/// The place of an input in Rule 4.14's order: its group, then the key
/// or encoder index. Host events and the steps of one encoder share a
/// place, so the stable sort keeps their order of arrival.
fn place(i: &Input) -> (u8, u16) {
    match i {
        Input::Host(_) => (0, 0),
        Input::Release(k) => (1, k.0),
        Input::Step(e, _) => (2, e.0),
        Input::Press(k) => (3, k.0),
    }
}

/// Orders a batch of input events with one timestamp, given in the
/// order they arrived, as Rule 4.14 says. A stable insertion sort: a
/// batch is a handful of events.
pub fn order(batch: &mut [Input]) {
    for i in 1..batch.len() {
        let mut j = i;
        while j > 0 && place(&batch[j - 1]) > place(&batch[j]) {
            batch.swap(j - 1, j);
            j -= 1;
        }
    }
}
