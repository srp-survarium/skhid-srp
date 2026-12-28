extern crate std;

use super::*;

const GIVEN: Event = Event::Told(Some(Issue { put_on: false }));
const PUT_ON_YOU: Event = Event::Told(Some(Issue { put_on: true }));
const EYES: Sees = Sees { scene: false, alive: true };
const DEAD: Sees = Sees { scene: false, alive: false };

fn after(mut goggles: Goggles, events: &[(Event, u32)]) -> Goggles {
    for &(event, now) in events {
        goggles = goggles.step(event, now).0;
    }
    goggles
}

#[test]
fn the_key_does_nothing_until_the_story_gives_them() {
    assert_eq!(Goggles::None.step(Event::Pressed, 100), (Goggles::None, None));
    assert_eq!(picture(Goggles::None, EYES, 100), None);
    let had = after(Goggles::None, &[(GIVEN, 100)]);
    assert_eq!((had, had.had()), (Goggles::Up { waiting: true }, true));
    assert_eq!(had.step(Event::Pressed, 200), (Goggles::Down { since: 200 }, Some(Click::On)));
}

#[test]
fn what_is_put_on_him_stays_as_he_leaves_it() {
    let (worn, click) = after(Goggles::None, &[(PUT_ON_YOU, 40)]).step(Event::Seen, 60);
    assert_eq!((worn, click), (Goggles::Down { since: 60 }, Some(Click::On)));
    let up = after(worn, &[(PUT_ON_YOU, 80), (Event::Pressed, 100), (PUT_ON_YOU, 100 + DIE_MS)]);
    assert_eq!(up, Goggles::Up { waiting: false });
    assert_eq!(after(up, &[(PUT_ON_YOU, 10_000)]), Goggles::Up { waiting: false });
}

#[test]
fn the_tube_gets_power_with_the_first_frame_his_own_eyes_see() {
    for tick in [20, 25] {
        // handed to him and put on while a scene's camera holds the picture for seconds
        let mut worn = after(Goggles::None, &[(GIVEN, 0), (PUT_ON_YOU, 40 * tick)]);
        for n in 40..400 {
            let (next, click) = worn.step(PUT_ON_YOU, n * tick);
            assert_eq!((next, click, next.tube(n * tick)), (Goggles::Donned, None, None));
            worn = next;
        }
        let first = 400 * tick;
        let (worn, click) = worn.step(Event::Seen, first);
        assert_eq!(click, Some(Click::On));
        assert_eq!(picture(worn, EYES, first), Some(Tube { power: 0.0, flash: 0.0 }), "black first");
        assert_eq!(worn.step(Event::Seen, first + tick), (worn, None));
        assert_eq!(worn.tube(first + WARM_MS), Some(Tube { power: 1.0, flash: 0.0 }));
    }
}

#[test]
fn one_who_has_them_up_has_them_put_on_him_unless_he_had_them_down_himself() {
    let given = after(Goggles::None, &[(GIVEN, 0)]);
    assert_eq!(after(given, &[(PUT_ON_YOU, 20)]), Goggles::Donned);
    let his_own = after(given, &[(Event::Pressed, 20), (Event::Pressed, 40), (GIVEN, 40 + DIE_MS)]);
    assert_eq!(after(his_own, &[(PUT_ON_YOU, 10_000)]), Goggles::Up { waiting: false });
}

#[test]
fn taken_away_is_gone_and_given_again_is_new() {
    let worn = after(Goggles::None, &[(PUT_ON_YOU, 0)]);
    let gone = after(worn, &[(Event::Told(None), 20)]);
    assert_eq!(gone, Goggles::None);
    assert_eq!(after(gone, &[(PUT_ON_YOU, 40)]), Goggles::Donned);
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
fn what_befalls_their_wearer_does_not_put_them_out() {
    for tick in [20, 25] {
        let worn = Goggles::Down { since: 0 };
        // hit and lying he is alive; then dead, and looked at from outside until he is reborn
        for n in 50..600 {
            let sees = if n < 300 { EYES } else { DEAD };
            assert_eq!(picture(worn, sees, n * tick), Some(Tube { power: 1.0, flash: 0.0 }), "{sees:?}");
        }
    }
}

#[test]
fn a_scenes_camera_does_not_look_through_them() {
    let worn = Goggles::Down { since: 0 };
    for alive in [true, false] {
        assert_eq!(picture(worn, Sees { scene: true, alive }, 1000), None);
    }
}

#[test]
fn only_a_living_mans_own_eyes_give_new_goggles_their_first_light() {
    assert!(EYES.own_eyes());
    assert!(!DEAD.own_eyes());
    assert!(!Sees { scene: true, alive: true }.own_eyes());
}

const HAD: Option<Issue> = Some(Issue { put_on: false });

fn man(place: u8, down: bool) -> Option<Man> {
    Some(Man { place, down })
}

#[test]
fn a_watcher_sees_as_the_man_he_looks_through_does() {
    let (up, click) = Watched::default().step(HAD, man(3, false), 1_000);
    assert_eq!((up.goggles(), click), (Goggles::Up { waiting: false }, None));
    // another, who has them down: as he is, warm already and with no click
    let (other, click) = up.step(HAD, man(5, true), 2_000);
    assert_eq!((other.goggles().tube(2_000), click), (Some(Tube { power: 1.0, flash: 0.0 }), None));
    let (back, _) = other.step(HAD, man(3, false), 3_000);
    assert_eq!(back.goggles().tube(3_000), None);
    assert_eq!(Watched::default().step(Some(Issue { put_on: true }), man(3, false), 0).0.goggles(), Goggles::Up { waiting: false });
}

#[test]
fn a_watcher_sees_the_switch_warm_and_die() {
    for tick in [20, 25] {
        let mut watched = Watched::default().step(HAD, man(0, false), 0).0;
        let mut clicks = std::vec::Vec::new();
        for now in (tick..=4_000).step_by(tick as usize) {
            let (next, click) = watched.step(HAD, man(0, (1_000..3_000).contains(&now)), now);
            watched = next;
            clicks.extend(click.map(|click| (click, now)));
            match now {
                1_000 => assert_eq!(watched.goggles().tube(now).map(|tube| tube.power), Some(0.0)),
                2_000 => assert_eq!(watched.goggles().tube(now), Some(Tube { power: 1.0, flash: 0.0 })),
                3_000 => assert!(watched.goggles().tube(now).is_some()),
                4_000 => assert_eq!(watched.goggles(), Goggles::Up { waiting: false }),
                _ => {}
            }
        }
        assert_eq!(clicks, [(Click::On, 1_000), (Click::Off, 3_000)]);
    }
}

#[test]
fn a_watcher_with_no_man_or_no_night_vision_sees_his_own_eyes_view() {
    let worn = Watched::default().step(HAD, man(2, true), 100).0;
    assert_eq!(worn.step(None, man(2, true), 200).0.goggles(), Goggles::None);
    assert_eq!(worn.step(HAD, None, 200).0.goggles(), Goggles::None);
}

#[test]
fn a_switch_is_told_at_once_and_again_until_the_world_shows_it() {
    for tick in [20, 25] {
        // the world shows what it was told half a second later, but loses the first telling
        let (mut telling, mut known, mut arrives) = (Telling::default(), false, None);
        let mut sent = std::vec::Vec::new();
        for now in (0..=5_000).step_by(tick as usize) {
            let down = now >= 1_000;
            if let Some(said) = telling.due(down, known, now) {
                telling = Telling::told(said, now);
                sent.push((said, now));
                arrives = (sent.len() > 1).then_some((said, now + 500));
            }
            if let Some((said, at)) = arrives.filter(|&(_, at)| now >= at) {
                (known, arrives) = (said, None);
                assert_eq!(at, now);
            }
        }
        assert_eq!(sent, [(true, 1_000), (true, 2_000)]);
    }
}

#[test]
fn a_quick_switch_back_is_told_after_the_gap_and_nothing_is_told_of_what_stands() {
    assert_eq!(Telling::default().due(false, false, 0), None);
    let told = Telling::told(true, 1_000);
    assert_eq!(told.due(false, false, 1_000 + TELL_GAP_MS - 1), None);
    assert_eq!(told.due(false, false, 1_000 + TELL_GAP_MS), Some(false));
    assert_eq!(told.due(true, true, 60_000), None);
    assert_eq!(Telling::default().due(false, true, 0), Some(false), "the world has him wrong as he comes back");
}
