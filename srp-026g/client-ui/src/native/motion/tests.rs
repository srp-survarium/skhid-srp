//! The expected numbers are the ActionScript's: its tween classes and the
//! movies' own formulas, run step by step outside this code.
use super::*;
use std::time::Duration;

const fn at(ms: u64) -> Moment {
    Moment::at(ms)
}

const fn start(origin: u64, frame: u64) -> TweenStart {
    TweenStart {
        origin: at(origin),
        at: at(frame),
    }
}

#[test]
fn eases_are_the_old_ones_to_the_last_bit() {
    let parts = [0., 0.1, 0.25, 0.5, 0.7, 1.];
    for (ease, expected) in [
        (Ease::Linear, parts),
        (
            Ease::OutSquare,
            [
                0.,
                0.18999999999999995,
                0.4375,
                0.75,
                0.9099999999999999,
                1.,
            ],
        ),
        (
            Ease::OutStrong,
            [0., 0.4095099999999998, 0.7626953125, 0.96875, 0.99757, 1.],
        ),
        (
            Ease::OutBack,
            [
                2.220446049250313e-16,
                0.4088279800000001,
                0.8174096875000001,
                1.0876975,
                1.08019954,
                1.,
            ],
        ),
        (
            Ease::Smooth,
            [
                0.,
                0.028000000000000004,
                0.15625,
                0.5,
                0.7839999999999999,
                1.,
            ],
        ),
    ] {
        assert_eq!(parts.map(|part| ease.at(part)), expected, "{ease:?}");
    }
}

/// The sign-in form: 0.8 s after 0.5 s, from the movie's first moment.
#[test]
fn a_tween_in_seconds_waits_moves_and_ends_once() {
    let span = Span::seconds(start(0, 0), 0.8).after(0.5);
    let mut form = Some(Tween::new(span, Ease::OutSquare, 0., 1.));
    for (ms, expected) in [
        (0, None),
        (499, None),
        (500, Some(0.)),
        (501, Some(0.002498437499999895)),
        (700, Some(0.4375)),
        (900, Some(0.75)),
        (1299, Some(0.9999984375)),
        (1300, Some(1.)),
        (1333, None),
    ] {
        assert_eq!(step(&mut form, at(ms)), expected, "at {ms} ms");
        assert_eq!(form.is_none(), ms >= 1300, "at {ms} ms");
    }
}

/// The same 75 units in 0.2 s. Where the movie's first tween began decides
/// the last bits, and 52.99999999999999 is drawn at 52.95.
#[test]
fn seconds_count_from_the_movies_first_tween() {
    for (origin, expected) in [
        (0, [31.99999999999999, 52.99999999999999, 68.]),
        (57, [31.99999999999999, 53.00000000000001, 68.]),
        (
            12345,
            [31.999999999999492, 53.00000000000003, 67.99999999999977],
        ),
    ] {
        let span = Span::seconds(start(origin, origin), 0.2);
        let slide = Tween::new(span, Ease::OutSquare, 5., 80.);
        let values = [40, 80, 120].map(|ms| slide.at(at(origin + ms)));
        assert_eq!(values, expected.map(Step::Running), "from {origin} ms");
    }
}

/// Chat's lines and the lists: 500 ms from the frame before, or a delay.
#[test]
fn a_tween_in_milliseconds_moves_from_the_frame_after_its_start() {
    let line = Tween::new(Span::millis(at(40), 500.), Ease::OutStrong, 30., 20.);
    assert_eq!(line.at(at(40)), Step::Waiting);
    assert_eq!(line.at(at(73)), Step::Running(27.10778661347424));
    assert_eq!(line.at(at(290)), Step::Running(20.3125));
    assert_eq!(line.at(at(539)), Step::Running(20.00000000000032));
    assert_eq!(line.at(at(540)), Step::Finished(20.));
    assert_eq!(line.at(at(9000)), Step::Finished(20.));

    let span = Span::millis(at(0), 500.).after(150.);
    let row = Tween::new(span, Ease::Linear, 0., 1.);
    assert_eq!(row.at(at(150)), Step::Waiting);
    assert_eq!(row.at(at(151)), Step::Running(0.002));
    assert_eq!(row.at(at(400)), Step::Running(0.5));
    assert_eq!(row.at(at(650)), Step::Finished(1.));
}

/// Ammunition's tab: narrow in 0.2 s, then wide in 0.3 s.
#[test]
fn one_tween_after_another_is_never_late_nor_skipped() {
    let narrow = Tween::new(
        Span::seconds(start(1000, 1000), 0.2),
        Ease::OutSquare,
        15.,
        5.,
    );
    let tab = [narrow, narrow.then(0.3, 5., 90.)];
    for (ms, expected) in [
        (1033, Step::Running(11.972250000000006)),
        (1199, Step::Running(5.000249999999999)),
        (1200, Step::Running(5.)),
        (1233, Step::Running(22.671500000000044)),
        (1499, Step::Running(89.99905555555556)),
        (1500, Step::Finished(90.)),
        // A frame that jumps over the end of the first.
        (1350, Step::Running(68.75000000000003)),
    ] {
        assert_eq!(in_turn(&tab, at(ms)), expected, "at {ms} ms");
    }
}

/// Research's units while the player aims: 200 ms out, turned round half
/// way, 300 ms back from the alpha the picture had.
#[test]
fn a_reversal_starts_from_where_it_is() {
    let out = Tween::new(Span::millis(at(20), 200.), Ease::Smooth, 1., 0.);
    assert_eq!(out.at(at(120)), Step::Running(0.5));
    let mut back = Some(Tween::new(
        Span::millis(at(120), 300.),
        Ease::Smooth,
        0.5,
        1.,
    ));
    let now = [120, 220, 419, 420, 500].map(|ms| step(&mut back, at(ms)));
    assert_eq!(
        now,
        [
            None,
            Some(0.6296296296296297),
            Some(0.9999833703703703),
            Some(1.),
            None
        ]
    );
}

#[test]
fn values_that_move_together_share_one_tween() {
    let window = Tween::new(
        Span::seconds(start(57, 57), 0.1),
        Ease::OutSquare,
        [0.9, 0., 40.],
        [1., 1., 10.],
    );
    let Step::Running([scale, alpha, x]) = window.at(at(106)) else {
        panic!("still opening");
    };
    assert_eq!((scale, alpha, x), (0.97399, 0.7399, 17.803));
}

/// `TweenLite.delayedCall`: in seconds, and at the frame that reaches it.
#[test]
fn a_delayed_call_is_a_span_of_no_length() {
    let card = Span::seconds(start(1000, 1000), 0.).after(0.3);
    assert!(!card.over(at(1299)));
    assert!(card.over(at(1300)));
}

#[test]
fn a_pulse_is_full_gone_and_full_again() {
    let alert = Pulse::new(at(100), 2000);
    assert_eq!(
        [100, 600, 1100, 1700, 2100, 2600].map(|ms| alert.alpha(at(ms))),
        [1., 0.5, 0., 0.6000000000000001, 1., 0.5]
    );
}

#[test]
fn a_notice_comes_stays_and_goes() {
    let notice = Notice::show(None, at(1000), Some(4000));
    assert_eq!(
        [1000, 1250, 1500, 5000, 5250, 5499, 5500].map(|ms| notice.alpha(at(ms))),
        [
            Some(0.),
            Some(0.5),
            Some(1.),
            Some(1.),
            Some(0.5),
            Some(0.0020000000000000018),
            None
        ]
    );
    // Told again on its way out it comes back without a dip.
    let again = Notice::show(Some(notice), at(5250), Some(4000));
    assert_eq!(
        [5250, 5500, 9250, 9750].map(|ms| again.alpha(at(ms))),
        [Some(0.5), Some(1.), Some(1.), None]
    );
    // Without an end until it is told to go, once.
    let kept = Notice::show(Some(notice), at(1250), None);
    assert_eq!(kept.alpha(at(99_999)), Some(1.));
    let going = kept.leave(at(100_000)).leave(at(100_200));
    assert_eq!(
        [100_000, 100_250, 100_500].map(|ms| going.alpha(at(ms))),
        [Some(1.), Some(0.5), None]
    );
}

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn a_deadline_passes_after_its_time_and_never_at_once() {
    let half = Deadline::after(ms(100), ms(500));
    assert!(!half.passed(ms(600)));
    assert!(half.passed(ms(600) + Duration::from_micros(1)));
    // Ten milliseconds are the least.
    let none = Deadline::after(ms(0), ms(0));
    assert!(!none.passed(ms(10)));
    assert!(none.passed(ms(11)));
    let mut slot = Some(half);
    assert!(slot.take_if(|due| due.passed(ms(600))).is_none());
    assert_eq!(slot.take_if(|due| due.passed(ms(601))), Some(half));
    assert!(slot.is_none());
}

#[test]
fn an_interval_makes_up_for_a_long_frame_and_keeps_its_beat() {
    let mut every = Interval::every(ms(0), ms(200));
    assert_eq!(every.fired(ms(200)), 0);
    assert_eq!(every.fired(ms(201)), 1);
    assert_eq!(every.fired(ms(201)), 0);
    // Due at 400, 600, 800 and 1000: the last is not behind the clock yet.
    assert_eq!(every.fired(ms(1000)), 3);
    assert_eq!(every.fired(ms(1001)), 1);
    assert_eq!(every.fired(ms(1200)), 0);
    let mut least = Interval::every(ms(0), ms(0));
    assert_eq!(least.fired(ms(100)), 9);
}

#[test]
fn a_held_button_repeats_after_seven_tenths_of_a_second() {
    let mut held = HeldRepeat::pressed(ms(0));
    assert_eq!(held.fired(ms(500)), 0);
    // The repeats count from the frame that ended the wait.
    assert_eq!(held.fired(ms(510)), 0);
    assert_eq!(held.fired(ms(710)), 0);
    assert_eq!(held.fired(ms(711)), 1);
    assert_eq!(held.fired(ms(1111)), 2);
}
