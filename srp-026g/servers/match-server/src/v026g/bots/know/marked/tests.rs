use super::super::TeamKnowledge;
use super::super::super::view::{ArtefactShown, LoneShown};
use super::*;

/// The worlds of a walk along x, by second and metre, each with whether he stays after it.
fn stays_after(walk: impl IntoIterator<Item = (u32, f32)>) -> Vec<bool> {
    let mut trail = Trail::default();
    let after = |(s, x): (u32, f32)| {
        trail.world(s * 1_000, [x, 0.0]);
        trail.stays()
    };
    walk.into_iter().map(after).collect()
}

/// The second his stay began, if it did.
fn began(stays: &[bool]) -> Option<usize> {
    stays.iter().position(|&stays| stays)
}

#[test]
fn he_stays_after_ten_seconds_within_five_metres_of_where_he_is() {
    assert_eq!(began(&stays_after((0..=30).map(|s| (s, 0.0)))), Some(10));
    assert_eq!(began(&stays_after((0..=30).map(|s| (s, if s % 2 == 0 { 0.0 } else { 4.9 })))), Some(10));
    // He comes at a walk, and stops at 5 s.
    assert_eq!(began(&stays_after((0..=30).map(|s| (s, s.min(5) as f32 * 4.0)))), Some(14), "4 m off at 4 s");
}

#[test]
fn a_man_who_shifts_from_corner_to_corner_stays_after_twenty_seconds() {
    let shifts = stays_after((0..=60).map(|s| (s, if s / 8 % 2 == 0 { 0.0 } else { 6.0 })));
    assert_eq!(began(&shifts), Some(20));
    assert!(shifts[20..].iter().all(|&stays| stays), "{shifts:?}");
    let runs_through = stays_after((0..=60).map(|s| (s, s as f32)));
    assert_eq!(began(&runs_through), None);
}

#[test]
fn a_stay_ends_ten_metres_from_where_it_began() {
    let walk = |far: f32| stays_after((0..=20).map(|s| (s, 0.0)).chain([(21, 6.0), (22, 0.0), (23, far)]));
    assert_eq!(walk(10.0)[21..], [true, true, true]);
    assert_eq!(walk(10.1)[21..], [true, true, false]);
    // And begins again where he is then.
    let moved = stays_after((0..=40).map(|s| (s, if s <= 20 { 0.0 } else { 30.0 })));
    assert_eq!(moved.iter().rposition(|&stays| !stays), Some(30));
}

/// A hold of a recorded match (`tests/data/catch_holds.tsv`).
struct Recorded {
    a_match: usize,
    person: bool,
    died: bool,
    until: u32,
    dots: Vec<(u32, Dot)>,
}

fn recorded() -> impl Iterator<Item = Recorded> {
    let holds = include_str!("../../tests/data/catch_holds.tsv").lines().filter(|line| !line.starts_with('#'));
    holds.map(|line| {
        let fields: Vec<&str> = line.split('\t').collect();
        let [a_match, who, end, until, dots] = fields[..] else { panic!("five fields: {line}") };
        let dot = |dot: &str| {
            let numbers: Vec<f32> = dot.split(':').map(|number| number.parse().expect("a number")).collect();
            (numbers[0] as u32, [numbers[1], numbers[2]])
        };
        Recorded {
            a_match: a_match.parse().expect("a match's number"),
            person: who == "person",
            died: end == "died",
            until: until.parse().expect("ms"),
            dots: dots.split(' ').map(dot).collect(),
        }
    })
}

/// What the rule makes of four recorded matches, a match a row: the seconds held and stayed, the deaths with the artefact and those of
/// them while staying.
#[test]
fn what_the_rule_makes_of_four_recorded_matches() {
    let table = |person: bool| {
        let mut rows = [[0u32; 4]; 4];
        for hold in recorded().filter(|hold| hold.person == person) {
            let [held, stayed, died, died_staying] = &mut rows[hold.a_match - 1];
            let mut trail = Trail::default();
            let nexts = hold.dots.iter().skip(1).map(|&(at, _)| at).chain([hold.until]);
            for (&(now, dot), next) in hold.dots.iter().zip(nexts) {
                trail.world(now, dot);
                *held += next - now;
                *stayed += if trail.stays() { next - now } else { 0 };
            }
            *died += u32::from(hold.died);
            *died_staying += u32::from(hold.died && trail.stays());
        }
        rows.map(|[held, stayed, died, died_staying]| [(held + 500) / 1_000, (stayed + 500) / 1_000, died, died_staying])
    };
    assert_eq!(table(true), [[182, 120, 1, 0], [182, 123, 5, 4], [181, 127, 4, 2], [182, 122, 4, 3]], "a person");
    assert_eq!(table(false), [[0, 0, 0, 0], [79, 4, 7, 2], [96, 0, 7, 0], [83, 7, 7, 1]], "bots");
}

const HE: Place = 1;
const TAKEN: Vec3 = Vec3::new(20.0, 3.0, 30.0);

/// A world of single players in which each stands at [`TAKEN`]'s place on the map, 4 m over its height.
fn world(artefact: ArtefactShown) -> MatchView {
    let body = |place| PlaceView::for_test(place, Side::Lone(place), TAKEN + Vec3::new(0.0, 4.0, 0.0));
    let standing = Standing::Lone(LoneShown::catch_for_test(artefact, &[]));
    MatchView { standing, ..MatchView::for_test(0, vec![body(0), body(HE), body(2)]) }
}

/// Place 0's side after `worlds`, one a second, and where it says place `who` stays after the last.
fn told(who: Place, worlds: impl IntoIterator<Item = MatchView>) -> Option<Vec3> {
    let mut side = TeamKnowledge::default();
    let mut before = world(ArtefactShown::NotYet).standing;
    for (s, view) in (0..).zip(worlds) {
        side.mark(Side::Lone(0), &before, &view, s * 1_000);
        before = view.standing;
    }
    side.stays(who, 0, 0, 0.0)
}

fn lies() -> MatchView {
    world(ArtefactShown::Lying { at: TAKEN, returns_at: 60_000, rule: LoneShown::rule_for_test() })
}

fn has_it(by: Place) -> MatchView {
    world(ArtefactShown::Carried { by })
}

/// A side has the marked man at the height he took the artefact at: his own height is not on the map, and with none known he stays
/// nowhere.
#[test]
fn a_marked_man_stays_on_the_floor_he_took_it_on() {
    let holds = |seconds: usize| std::iter::repeat_with(|| has_it(HE)).take(seconds);
    assert_eq!(told(HE, [lies()].into_iter().chain(holds(11))), Some(TAKEN));
    assert_eq!(told(HE, [lies()].into_iter().chain(holds(10))), None, "9 s");
    assert_eq!(told(2, [lies()].into_iter().chain(holds(11))), None, "another man");
    assert_eq!(told(HE, holds(12)), None, "nobody knows on which floor");
}

/// Another man, his death and the side's own hold each end what the side knew of him.
#[test]
fn a_new_man_and_a_dead_one_start_afresh() {
    let after = |between: MatchView, seconds: usize| {
        let first = std::iter::repeat_with(|| has_it(HE)).take(11);
        let again = std::iter::repeat_with(|| has_it(HE)).take(seconds);
        told(HE, [lies()].into_iter().chain(first).chain([between, lies()]).chain(again))
    };
    let mut dead = has_it(HE);
    dead.places[HE].alive = false;
    for (between, what) in [(dead, "his death"), (has_it(2), "another man"), (has_it(0), "the side's own bot"), (lies(), "nobody")] {
        assert_eq!(after(between.clone(), 10), None, "{what}");
        assert_eq!(after(between, 11), Some(TAKEN), "{what}");
    }
    assert_eq!(told(0, [lies()].into_iter().chain(std::iter::repeat_with(|| has_it(0)).take(11))), None, "its own");
}
