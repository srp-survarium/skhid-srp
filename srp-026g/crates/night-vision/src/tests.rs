use super::*;

const GIVEN: Event = Event::Told(Some(Issue { put_on: false }));
const PUT_ON_YOU: Event = Event::Told(Some(Issue { put_on: true }));

fn after(mut goggles: Goggles, events: &[(Event, u32)]) -> Goggles {
    for &(event, now) in events {
        goggles = goggles.step(event, now).0;
    }
    goggles
}

#[test]
fn the_key_does_nothing_until_the_story_gives_them() {
    assert_eq!(Goggles::None.step(Event::Pressed, 100), (Goggles::None, None));
    assert_eq!(picture(Goggles::None, true, 100), None);
    let had = after(Goggles::None, &[(GIVEN, 100)]);
    assert_eq!((had, had.had()), (Goggles::Up, true));
    assert_eq!(had.step(Event::Pressed, 200), (Goggles::Down { since: 200 }, Some(Click::On)));
}

#[test]
fn what_is_put_on_him_stays_as_he_leaves_it() {
    let (worn, click) = Goggles::None.step(PUT_ON_YOU, 40);
    assert_eq!((worn, click), (Goggles::Down { since: 40 }, Some(Click::On)));
    let up = after(worn, &[(PUT_ON_YOU, 60), (Event::Pressed, 80), (PUT_ON_YOU, 80 + DIE_MS)]);
    assert_eq!(up, Goggles::Up);
    assert_eq!(after(up, &[(PUT_ON_YOU, 10_000)]), Goggles::Up);
}

#[test]
fn taken_away_is_gone_and_given_again_is_new() {
    let worn = after(Goggles::None, &[(PUT_ON_YOU, 0)]);
    let gone = after(worn, &[(Event::Told(None), 20)]);
    assert_eq!(gone, Goggles::None);
    assert_eq!(after(gone, &[(PUT_ON_YOU, 40)]), Goggles::Down { since: 40 });
}

#[test]
fn the_tube_warms_and_dies_by_milliseconds_at_either_tick() {
    for tick in [20, 25] {
        let worn = Goggles::Down { since: 1000 };
        let power: Vec<f32> = (0..=40).map(|n| worn.tube(1000 + n * tick).unwrap().power).collect();
        assert_eq!(power[0], 0.0);
        assert!(power.windows(2).all(|pair| pair[1] >= pair[0]), "{power:?}");
        assert_eq!(worn.tube(1000 + WARM_MS), Some(Tube { power: 1.0, flash: 0.0 }));
        assert!(worn.tube(1000 + WARM_MS / 2).unwrap().flash > 0.5);

        let dying = worn.step(Event::Pressed, 3000).0;
        assert!(dying.tube(3000 + tick).unwrap().power < 1.0);
        assert_eq!(dying.tube(3000 + DIE_MS), None);
    }
}

#[test]
fn a_clock_that_wraps_goes_on() {
    let worn = Goggles::Down { since: u32::MAX - 10 };
    assert_eq!(worn.tube(WARM_MS), Some(Tube { power: 1.0, flash: 0.0 }));
}

#[test]
fn nobody_looks_through_them_when_dead_or_in_a_cutscene() {
    let worn = Goggles::Down { since: 0 };
    assert_eq!(picture(worn, false, 1000), None);
    assert!(picture(worn, true, 1000).is_some());
}

#[test]
fn a_recording_is_watched_through_them_while_the_squad_has_them() {
    let left_to_him = Some(Issue { put_on: false });
    assert_eq!(Goggles::None.step(Event::Told(watched(left_to_him)), 0).0, Goggles::Down { since: 0 });
    assert_eq!(watched(None), None);
}
