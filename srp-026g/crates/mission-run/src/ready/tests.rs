use std::collections::BTreeSet;
use std::time::Duration;

use super::{Stands, Tally, WITHOUT_THE_REST_AFTER, said};

const COUNTDOWN: Duration = Duration::from_secs(10);

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn of(places: &[usize]) -> BTreeSet<usize> {
    places.iter().copied().collect()
}

/// Looks at the tally every `step` ms from `from` on until the squad sets out, and says when that was.
fn sets_out_at(tally: &mut Tally, playing: &BTreeSet<usize>, from: u64, step: u64) -> Option<u64> {
    let mut looks = (0..200_000 / step).map(|look| from + look * step);
    looks.find(|&at| tally.look(playing, COUNTDOWN, ms(at)) == Stands::SetOut)
}

#[test]
fn one_alone_sets_out_at_once() {
    let mut tally = Tally::default();
    assert_eq!(tally.look(&of(&[3]), COUNTDOWN, ms(0)), Stands::Waiting);
    tally.says(3, true, ms(10));
    assert_eq!(tally.look(&of(&[3]), COUNTDOWN, ms(10)), Stands::SetOut);
}

#[test]
fn more_than_half_start_the_countdown() {
    for (playing, needs) in [(of(&[0, 1]), 2), (of(&[0, 1, 2]), 2), (of(&[0, 1, 2, 3]), 3)] {
        let mut tally = Tally::default();
        for place in 0..needs {
            assert_eq!(tally.look(&playing, COUNTDOWN, ms(1_000)), Stands::Waiting, "{place} of {}", playing.len());
            tally.says(place, true, ms(1_000));
        }
        assert_eq!(tally.look(&playing, COUNTDOWN, ms(1_000)), Stands::Counting { until: ms(11_000) });
    }
}

#[test]
fn the_countdown_takes_its_time_at_either_tick() {
    for step in [25, 20] {
        let mut tally = Tally::default();
        tally.says(0, true, ms(500));
        tally.says(1, true, ms(500));
        assert_eq!(sets_out_at(&mut tally, &of(&[0, 1, 2]), 500, step), Some(10_500), "{step} ms");
    }
}

#[test]
fn without_the_rest_the_countdown_starts_after_a_while() {
    for step in [25, 20] {
        let mut tally = Tally::default();
        tally.says(0, true, ms(2_000));
        let waited = WITHOUT_THE_REST_AFTER.as_millis() as u64;
        let at = sets_out_at(&mut tally, &of(&[0, 1, 2]), 2_000, step);
        assert_eq!(at, Some(2_000 + waited + 10_000), "{step} ms");
    }
}

#[test]
fn a_press_taken_back_is_not_counted_and_the_wait_begins_anew() {
    let playing = of(&[0, 1, 2]);
    let mut tally = Tally::default();
    tally.says(0, true, ms(0));
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(50_000)), Stands::Waiting);
    tally.says(0, false, ms(50_000));
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(100_000)), Stands::Waiting);
    tally.says(1, true, ms(100_000));
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(189_999)), Stands::Waiting);
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(190_000)), Stands::Counting { until: ms(200_000) });
}

#[test]
fn once_the_countdown_runs_nothing_stops_it() {
    let playing = of(&[0, 1]);
    let mut tally = Tally::default();
    tally.says(0, true, ms(0));
    tally.says(1, true, ms(0));
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(0)), Stands::Counting { until: ms(10_000) });
    tally.says(0, false, ms(1_000));
    assert_eq!(tally.look(&of(&[0, 1, 2, 3, 4]), COUNTDOWN, ms(5_000)), Stands::Counting { until: ms(10_000) });
    assert_eq!(tally.look(&playing, COUNTDOWN, ms(10_000)), Stands::SetOut);
}

#[test]
fn somebody_who_leaves_recounts_it() {
    let mut tally = Tally::default();
    tally.says(0, true, ms(0));
    assert_eq!(tally.look(&of(&[0, 1, 2]), COUNTDOWN, ms(0)), Stands::Waiting);
    assert_eq!(tally.look(&of(&[0, 1]), COUNTDOWN, ms(20)), Stands::Waiting, "1 of 2 is no majority");
    assert_eq!(tally.look(&of(&[0]), COUNTDOWN, ms(40)), Stands::SetOut, "he is alone");
}

#[test]
fn the_press_of_one_who_is_gone_is_dropped() {
    let mut tally = Tally::default();
    tally.says(2, true, ms(0));
    assert_eq!(tally.look(&of(&[0, 1]), COUNTDOWN, ms(20)), Stands::Waiting);
    assert_eq!(tally.ready().count(), 0);
}

#[test]
fn a_panel_says_ready_or_not() {
    assert_eq!(said("J 1"), Some(true));
    assert_eq!(said("J 0"), Some(false));
    assert_eq!(said("X"), None);
}
