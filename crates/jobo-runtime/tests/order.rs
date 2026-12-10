//! The order of input events with one timestamp (Rule 4.14).

use jobo_runtime::{Dir, Encoder, HostEvent, HostLed, Input, Key, order};

#[test]
fn the_four_groups() {
    let mut batch = [
        Input::Press(Key(1)),
        Input::Release(Key(0)),
        Input::Host(HostEvent::Suspend),
        Input::Step(Encoder(0), Dir::Cw),
        Input::Press(Key(0)),
    ];
    order(&mut batch);
    assert_eq!(
        batch,
        [
            Input::Host(HostEvent::Suspend),
            Input::Release(Key(0)),
            Input::Step(Encoder(0), Dir::Cw),
            Input::Press(Key(0)),
            Input::Press(Key(1)),
        ]
    );
}

#[test]
fn host_events_keep_the_order_the_host_sent_them() {
    let mut batch = [
        Input::Host(HostEvent::Led(HostLed::Caps, true)),
        Input::Host(HostEvent::Resume),
    ];
    let before = batch;
    order(&mut batch);
    assert_eq!(batch, before);
}

#[test]
fn steps_of_one_encoder_keep_the_order_it_turned() {
    let mut batch = [
        Input::Step(Encoder(1), Dir::Ccw),
        Input::Step(Encoder(0), Dir::Cw),
        Input::Step(Encoder(1), Dir::Cw),
    ];
    order(&mut batch);
    assert_eq!(
        batch,
        [
            Input::Step(Encoder(0), Dir::Cw),
            Input::Step(Encoder(1), Dir::Ccw),
            Input::Step(Encoder(1), Dir::Cw),
        ]
    );
}

#[test]
fn releases_by_key_declaration() {
    let mut batch = [
        Input::Release(Key(3)),
        Input::Release(Key(1)),
        Input::Release(Key(2)),
    ];
    order(&mut batch);
    assert_eq!(
        batch,
        [
            Input::Release(Key(1)),
            Input::Release(Key(2)),
            Input::Release(Key(3))
        ]
    );
}
