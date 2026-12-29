use super::*;
use super::landings::Footing;
use super::walks::OWN_FAILS_KEPT_MS;
use crate::v026g::bots::dead_links::FailedKind;
use crate::v026g::bots::path::Waypoint;

/// A body that landed from a fall of 6 m or more cannot move for about 8 s (the J0 worlds): with `think.fall_lock`
/// the walk-keys-held watch keeps quiet that long and says stuck only after it; off, it says so 3 s after the
/// landing, as it did. A fall of 3 m locks nothing.
#[test]
fn a_body_that_landed_hard_is_not_stuck_while_it_cannot_move() {
    let first_stuck = |on: bool, from: f32| {
        let mut stuck = Stuck::default();
        for i in 0..100u32 {
            let time = 1_000 + i * 150;
            let y = match i {
                0 => from,
                1 => from - 2.5,
                2 => from - 5.0,
                _ => 3.0,
            };
            let feet = Vec3::new(0.0, y.max(3.0), 0.0);
            stuck.track_fall(time, feet, on);
            if stuck.walking(time, feet, Some(0.0), key::FORWARD).is_some() {
                return Some(time - 1_000);
            }
        }
        None
    };
    let off = first_stuck(false, 9.5).expect("stuck after the landing");
    let on = first_stuck(true, 9.5).expect("stuck once the lock ends");
    assert!(off < 4_500 && on >= off + 5_000, "{off} {on}");
    let short = first_stuck(true, 6.0).expect("a 3 m fall locks nothing");
    assert!(short < 4_500, "{short}");
}

/// The lock needs only two worlds, the last before the fall and the first to show it: at the bench's one world a second
/// and the live one every 2 s, where the old rule (a height still dropping and the body landed, in a window of 2 s)
/// never fired. Off, nothing; a fall of 5 m, a stream with a gap past [`FIX_GAP_MS`], and a new life lock nothing.
#[test]
fn a_hard_fall_between_two_worlds_locks_at_any_cadence() {
    let locked = |every: u32, from: f32, to: f32, on: bool| {
        let mut stuck = Stuck::default();
        stuck.track_fall(10_000, Vec3::new(0.0, from, 0.0), on);
        stuck.track_fall(10_000 + every, Vec3::new(0.0, to, 0.0), on);
        stuck.fall_lock_until > 0
    };
    for every in [150, 1_000, 2_000, 2_900] {
        assert!(locked(every, 9.5, 3.0, true), "{every} ms apart");
        assert!(!locked(every, 9.5, 3.0, false), "{every} ms apart, off");
        assert!(!locked(every, 9.5, 4.5, true), "{every} ms apart: 5 m");
    }
    assert!(!locked(4_000, 9.5, 3.0, true), "4 s apart: not known to be a fall");
    // The lock runs from the world that showed the fall; the watch is quiet through it and speaks after.
    let mut stuck = Stuck::default();
    stuck.track_fall(10_000, Vec3::new(0.0, 9.5, 0.0), true);
    let feet = Vec3::new(0.0, 3.0, 0.0);
    stuck.track_fall(11_000, feet, true);
    assert_eq!(stuck.fall_lock_until, 11_000 + FALL_LOCK_MS);
    for t in (11_000..11_000 + FALL_LOCK_MS).step_by(1_000) {
        stuck.track_fall(t + 1_000, feet, true);
        assert!(stuck.walking(t, feet, Some(0.0), key::FORWARD).is_none(), "{t}");
    }
    // A new life forgets the last one's heights (a spawn lower than the death is no fall).
    let mut stuck = Stuck::default();
    stuck.track_fall(10_000, Vec3::new(0.0, 9.5, 0.0), true);
    stuck.forget_heights();
    stuck.track_fall(11_000, Vec3::new(0.0, 3.0, 0.0), true);
    assert_eq!(stuck.fall_lock_until, 0);
}

/// (iii): the landing of a jump the motor gave up is shut to the body's
/// searches for as long as the motor refuses the jump, and a floor within
/// the motor's "same jump" of it is shut with it; no other floor, nor
/// after the lockout.
/// A body that walks without gaining on its route is stopped after the window and the leg is kept clear of; a gain, the route's
/// end and a new route start the window again; keys let go pause it ([loops]).
#[test]
fn a_body_that_walks_without_gaining_on_its_route_is_stopped() {
    let goal = Vec3::new(40.0, 0.0, 0.0);
    let leg = Vec3::new(11.0, 0.0, 0.0);
    let walk = |stuck: &mut Stuck, time: u32, s: f32, keys: u32, length: f32| stuck.no_progress(time, s, keys, goal, length, 6_000, leg);
    let mut stuck = Stuck::default();
    // Round a post: 10 to 10.6 m along, back and forth, keys held.
    let mut fired = None;
    for k in 0..20u32 {
        let s = 10.0 + 0.6 * (k % 2) as f32;
        if walk(&mut stuck, 1_000 + k * 500, s, key::FORWARD, 40.0) {
            fired = Some(1_000 + k * 500);
            break;
        }
    }
    assert_eq!(fired, Some(7_000), "six seconds after the window began");
    assert!(stuck.near_spot(7_000, leg), "the leg is kept clear of");
    // The window began again: nothing for six seconds more.
    assert!(!walk(&mut stuck, 7_500, 10.0, key::FORWARD, 40.0));
    // A gain of PROGRESS_M starts it again.
    let mut stuck = Stuck::default();
    assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
    assert!(!walk(&mut stuck, 5_000, 11.6, key::FORWARD, 40.0));
    assert!(!walk(&mut stuck, 7_000, 11.7, key::FORWARD, 40.0), "the window is 2 s old");
    assert!(walk(&mut stuck, 11_000, 11.8, key::FORWARD, 40.0));
    // [loops] Keys let go pause it: only the held time counts.
    let mut stuck = Stuck::default();
    assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
    assert!(!walk(&mut stuck, 5_000, 10.0, 0, 40.0), "4 s let go: not counted");
    assert!(!walk(&mut stuck, 7_500, 10.0, key::FORWARD, 40.0), "2.5 s held");
    assert!(walk(&mut stuck, 11_000, 10.0, key::FORWARD, 40.0), "6 s held in all");
    // [loops] A body that lets go every other world at a point it never leaves: caught once its held worlds add up to the
    // window (they restarted it before, so it never was).
    let mut stuck = Stuck::default();
    let mut fired = None;
    for k in 0..60u32 {
        let keys = if k % 2 == 0 { key::FORWARD } else { 0 };
        if walk(&mut stuck, 1_000 + k * 500, 10.2, keys, 40.0) {
            fired = Some(1_000 + k * 500);
            break;
        }
    }
    assert_eq!(fired, Some(13_000), "12 held half-seconds of 24");
    // Standing on purpose (no key at all) is never a stall.
    let mut stuck = Stuck::default();
    for k in 0..60u32 {
        assert!(!walk(&mut stuck, 1_000 + k * 500, 10.0, 0, 40.0));
    }
    // At the route's end holding keys is no stall.
    let mut stuck = Stuck::default();
    assert!(!walk(&mut stuck, 1_000, 39.0, key::FORWARD, 40.0));
    assert!(!walk(&mut stuck, 8_000, 39.0, key::FORWARD, 40.0));
    // Another route (its length) starts it again.
    let mut stuck = Stuck::default();
    assert!(!walk(&mut stuck, 1_000, 10.0, key::FORWARD, 40.0));
    assert!(!walk(&mut stuck, 8_000, 10.0, key::FORWARD, 52.0));
}

#[test]
fn the_evidence_tags_of_a_note_are_cut_off() {
    let plain = "is stuck at [1.0, 0.0, 2.0]: BackOff";
    assert_eq!(without_evidence(plain), plain);
    let tagged = format!("{plain} [meant 3.2 m] [fix gap 7000 ms] [beside enemy place 1, 0.8 m] [route none]");
    assert_eq!(without_evidence(&tagged), plain);
    let off = "was 13.9 m off its reckoning; plans again to [2.2, 16.3, 105.7] [fix gap 4000 ms]";
    assert_eq!(without_evidence(off), "was 13.9 m off its reckoning; plans again to [2.2, 16.3, 105.7]");
}

/// [unreached take-off] v65 C batt-m5-s4 place 7: its route's jump from level 5 day 2's take-off (6.625, 6.577, 11.164) to
/// (6.625, 7.782, 11.914) given up with the feet at (6.6, 6.09, 11.6), on the slope under that narrow top. The take-off's floor
/// is shut to this body's searches for the jump's time, beside the landing, and only for it: the match is told the jump alone.
/// A body that gave the jump up standing on the take-off's floor shuts the landing only.
#[test]
fn a_take_off_is_reached_from_its_own_floor_not_from_under_its_ledge() {
    use crate::v026g::bots::body::tests::floor;
    // A ground at 0 for x 0-10 and a deck 1.0 m up for x 10-20: the deck is no walk from the ground (a Jump link).
    let mut tris = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    tris.extend(floor(10.0, 0.0, 20.0, 10.0, 1.0));
    let grid = mapdata::WalkGrid::build(&tris, [0.0, 0.0, 20.0, 10.0], 0.25, mapdata::Body::client());
    let take_off = Vec3::new(14.125, 1.0, 5.125);
    assert!(!take_off_unreached(&grid, take_off, take_off), "on the take-off");
    // Lining up a press's lead back on its floor, level or a step aside: reached.
    for feet in [Vec3::new(13.375, 1.0, 5.125), Vec3::new(12.125, 1.0, 4.375)] {
        assert!(!take_off_unreached(&grid, feet, take_off), "{feet:?}");
    }
    // On the ground under the deck's edge: the take-off is no walk from there.
    assert!(take_off_unreached(&grid, Vec3::new(9.625, 0.0, 5.125), take_off));
}

#[test]
fn a_jump_given_up_from_under_its_take_off_shuts_the_take_off_for_this_body() {
    let (take_off, landing) = (Vec3::new(6.625, 6.577, 11.164), Vec3::new(6.625, 7.782, 11.914));
    let feet = Vec3::new(6.6, 6.09, 11.6);
    // level_05 day_2's take-off 143074: the feet on 143681, north of it, whose walk-in the walk check marked (the port and
    // the exe alike: the client's walk does not reach the take-off from there); 143075's walk-in reaches it, unmarked.
    assert_eq!(Footing::of(143_681, 143_074, false), Footing::Off, "on the slope's floor, its walk-in marked");
    assert_eq!(Footing::of(143_074, 143_074, false), Footing::OnTakeOff, "on the take-off's own floor");
    assert_eq!(Footing::of(143_075, 143_074, true), Footing::WalksOn, "a straight walk the client walks");
    let mut stuck = Stuck::default();
    stuck.failed_jump(54_900, take_off, Some(landing));
    stuck.unreached_take_off(54_900, take_off);
    let shut: Vec<Shut> = stuck.shut_landings_from(55_000, feet, true).collect();
    assert!(shut.iter().any(|s| s.covers(take_off)), "the take-off's floor: {shut:?}");
    assert!(shut.iter().any(|s| s.covers(landing)), "the landing, as before");
    assert!(!shut.iter().any(|s| s.covers(Vec3::new(6.875, 6.235, 11.164))), "the floor below it, east, stays open");
    assert!(stuck.shut_landings_from(54_900 + JUMP_SHUT_MS + 1, feet, true).next().is_none(), "for the jump's time only");
    let told = stuck.tell_failed_links();
    assert_eq!(told.len(), 1, "the match is told the jump alone: {told:?}");
    assert_eq!(told[0].landing, landing);
}

/// [unstick.link_made] A jump the motor gave up that a world then showed the body up: its shut lifted, its failure not
/// told, the link told as made once; another landing's shut stays.
#[test]
fn a_jump_a_world_showed_made_is_not_failed() {
    let mut stuck = Stuck::default();
    let (take_off, landing) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.2, 0.0));
    let other = Vec3::new(20.0, 1.0, 0.0);
    stuck.failed_jump(1_000, take_off, Some(landing));
    stuck.failed_jump(1_000, Vec3::new(19.0, 0.0, 0.0), Some(other));
    assert!(stuck.link_made(take_off + Vec3::new(0.2, 0.0, 0.0), landing));
    let told = stuck.tell_failed_links();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].landing, other);
    assert!(!stuck.shut_landings.iter().any(|s| s.covers(landing)), "its shut lifted");
    assert!(stuck.shut_landings.iter().any(|s| s.covers(other)), "the other's stays");
    assert!(!stuck.link_made(take_off, landing), "nothing more to take back");
    assert_eq!(stuck.tell_made_links().len(), 1, "told once");
    assert!(stuck.tell_made_links().is_empty());
}

/// A drop that caught the body is shut to its searches with those beside it, one way and for its time, and the floors they land on stay
/// open. The match hears of the one it took. A no-way with them shut proves nothing: the search without them does.
#[test]
fn a_drop_that_caught_the_body_is_shut_and_its_landing_stays_open() {
    let (top, ground) = (Vec3::new(5.0, 6.0, 5.0), Vec3::new(6.0, 2.0, 5.0));
    let mut stuck = Stuck::default();
    stuck.caught_on_drop(2_000, (top, ground), vec![(1, 7), (2, 8)], 45_000);
    let shut = stuck.shut_walks(46_999).expect("for its time");
    assert_eq!(shut.shut_walk_pairs(), [(1, 7), (2, 8)]);
    assert_eq!(stuck.shut_landings(2_000).count(), 0);
    assert!(!stuck.no_way_is_proof(46_999) && stuck.has_reopenable_walks(46_999));
    assert!(stuck.shut_walks(47_000).is_none() && stuck.no_way_is_proof(47_000) && !stuck.has_reopenable_walks(47_000));
    let told = stuck.tell_failed_links();
    assert_eq!(told, [super::super::dead_links::FailedLink { kind: FailedKind::Drop, take_off: top, landing: ground }]);
}

/// [unstick.dead_links] A failed jump and a failed drop are told to the match once (the drop as its route's own link,
/// not the drops beside it); the match's dead links shared to a body are shut to its searches for the match, with its
/// own, make its no-way no proof until the search without them fails too, and are lifted with its drops for the last
/// resort.
#[test]
fn failed_links_go_to_the_match_and_its_dead_links_come_back() {
    use super::super::dead_links::FailedLink;
    let mut stuck = Stuck::default();
    let (take_off, up) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.5));
    stuck.failed_jump(1_000, take_off, Some(up));
    let (top, ground, beside) = (Vec3::new(5.0, 6.0, 5.0), Vec3::new(6.0, 2.0, 5.0), Vec3::new(6.0, 2.0, 6.0));
    stuck.failed_drop(2_000, top, &[ground, beside], 45_000, Some((top, ground)));
    assert_eq!(
        stuck.tell_failed_links(),
        [
            FailedLink { kind: FailedKind::Jump, take_off, landing: up },
            FailedLink { kind: FailedKind::Drop, take_off: top, landing: ground },
        ]
    );
    assert!(stuck.tell_failed_links().is_empty(), "told once");

    let mut mate = Stuck::default();
    let far = Vec3::new(40.0, 1.0, 40.0);
    mate.share_dead(vec![Shut::for_match(ShutKind::Drop, ground), Shut::for_match(ShutKind::Jump, far)]);
    let late = 10_000_000;
    assert_eq!(mate.shut_landings(late).count(), 2, "for the match");
    assert!(!mate.no_way_is_proof(late), "the search without them proves it");
    let landings: Vec<Shut> = mate.shut_landings(late).collect();
    assert_eq!(mate.last_resort(&landings), Some(Vec::new()), "the last resort lifts them");
    // A body's own jump shut stays shut in the last resort, as before.
    mate.failed_jump(late, take_off, Some(up));
    let landings: Vec<Shut> = mate.shut_landings(late).collect();
    assert_eq!(mate.last_resort(&landings).map(|l| l.len()), Some(1));
    // Off (nothing shared): only its own.
    mate.share_dead(Vec::new());
    assert_eq!(mate.shut_landings(late).count(), 1);
    assert!(mate.no_way_is_proof(late), "a jump's shut keeps today's rule");
}

/// A jump slowed bodies gave up is shut to each of them, and the match hears nothing: however many they are, it stays open to a body
/// at its full pace. Two of those shut it for the match, as ever.
#[test]
fn a_jump_slowed_bodies_gave_up_is_not_counted_against_it_for_others() {
    let (take_off, landing) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.5));
    let tuning = super::super::tuning::DeadLinksTuning::default();
    let mut dead = super::super::dead_links::DeadLinks::default();
    let mut gives_up = |place: usize, full_pace: bool| {
        let time = 1_000 * place as u32;
        let mut stuck = Stuck::default();
        if full_pace {
            stuck.failed_jump(time, take_off, Some(landing));
        } else {
            stuck.failed_jump_slowed(time, take_off, Some(landing));
        }
        assert!(stuck.shut_landings(time).any(|shut| shut.covers(landing)), "shut to itself");
        dead.learn(time, place, &stuck.tell_failed_links(), &tuning);
        (dead.failing_landings().len(), dead.shut().len())
    };
    for carrier in 0..3 {
        assert_eq!(gives_up(carrier, false), (0, 0), "slowed body {carrier}");
    }
    assert_eq!(gives_up(3, true), (1, 0));
    assert_eq!(gives_up(4, false), (1, 0));
    assert_eq!(gives_up(5, true).1, 1, "the second at its full pace");
}

#[test]
fn a_failed_jumps_landing_is_shut_for_the_motors_lockout() {
    let (take_off, landing) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.5));
    let mut stuck = Stuck::default();
    assert_eq!(stuck.shut_landings(1_000).count(), 0);
    stuck.failed_jump(1_000, take_off, Some(landing));
    let shut: Vec<Shut> = stuck.shut_landings(1_000 + JUMP_SHUT_MS - 1).collect();
    assert_eq!(shut, [Shut { kind: ShutKind::Jump, landing, lasts: Lasts::Until(1_000 + JUMP_SHUT_MS) }]);
    let on = shut[0];
    assert!(on.covers(landing));
    assert!(on.covers(landing + Vec3::new(0.25, 0.1, 0.0)));
    assert!(!on.covers(landing + Vec3::new(0.5, 0.0, 0.0)), "another cell");
    assert!(!on.covers(landing + Vec3::new(0.0, 1.0, 0.0)), "another floor");
    assert_eq!(stuck.shut_landings(1_000 + JUMP_SHUT_MS).count(), 0, "the lockout ends");
    // The motor's lockout is the same number of seconds.
    assert_eq!(JUMP_SHUT_MS as f32 / 1000.0, super::super::motor::TRY_KEPT_S);
    // The spot is avoided as before; a jump with no landing on the route
    // shuts nothing.
    let mut other = Stuck::default();
    other.failed_jump(1_000, take_off, None);
    assert_eq!(other.shut_landings(1_000).count(), 0);
    assert_eq!(other.tell(), [(take_off, true)]);
}

/// `unstick.drop_shut_from_top` (A251): a drop's landing is kept off a search from the top it was shut at, and not from
/// its own height or under it (the body got down anyway and walks there); a jump's landing stays shut wherever the body is.
#[test]
fn a_shut_drops_landing_is_kept_off_only_from_above_it_with_drop_shut_from_top() {
    let top = Vec3::new(12.5, 12.6, -29.0);
    let landing = Vec3::new(12.5, 11.59, -30.5);
    let mut stuck = Stuck::default();
    stuck.failed_drop(1_000, top, &[landing], 45_000, None);
    stuck.failed_jump(1_000, top, Some(Vec3::new(14.0, 11.59, -30.5)));
    let shut = |feet: Vec3, from_top: bool| stuck.shut_landings_from(2_000, feet, from_top).count();
    assert_eq!(shut(top, true), 2, "at the top: both");
    let down = Vec3::new(12.5, 11.6, -29.0);
    assert_eq!(shut(down, false), 2, "off: both, wherever the body is");
    assert_eq!(shut(down, true), 1, "at the landing's height: the jump's only");
    assert_eq!(shut(Vec3::new(12.5, 11.0, -29.0), true), 1, "under it too");
}

/// [held fail-fast] The rev-75 generator spot (the f3 table's walk links 185159 -> 183624 / 185156 / 186672, the grid's own
/// walker failing each): the first two held walks there fail fast, each shutting the steps one way for `WALK_SHUT_MS` (the way
/// back open, no spot kept clear) and [held link] telling the match nothing; the third within `AGAIN_MS` is left to the world's
/// watch; after `AGAIN_MS` the count starts again.
#[test]
fn a_held_walk_shuts_its_steps_one_way_twice_then_the_ladder_takes_it() {
    let feet = Vec3::new(-65.93, 19.73, -0.35);
    let steps = [(185_159, 183_624), (185_159, 185_156), (185_159, 186_672)];
    let mut stuck = Stuck::default();
    assert!(stuck.shut_walks(608_000).is_none(), "none shut: the search as it was");
    assert_eq!(stuck.held_walk(608_000, feet, &steps), Some(1));
    let shut = stuck.shut_walks(608_100).expect("shut");
    assert!(steps.iter().all(|&(a, b)| shut.shut_walk_is(a, b) && !shut.shut_walk_is(b, a)), "one way: {shut:?}");
    assert_eq!(stuck.avoided(608_100).count(), 0, "no spot kept clear");
    assert!(stuck.tell_failed_links().is_empty(), "a fast fail tells the match nothing");
    assert!(stuck.shut_walks(608_000 + WALK_SHUT_MS).is_none(), "for the shut's time");
    assert_eq!(stuck.held_walk(612_000, feet + Vec3::new(0.1, 0.0, 0.1), &steps), Some(2));
    assert_eq!(stuck.held_walk(615_000, feet, &steps), None, "past the fast tries: the ladder's");
    assert_eq!(stuck.held_walk(615_000 + AGAIN_MS + 1, feet, &steps), Some(1), "a new run of tries");
    assert!(stuck.tell_failed_links().is_empty(), "a fast fail tells the match nothing");
    // The match's dead walks are shut with its own; a step it shares is told once.
    stuck.share_dead_walks(vec![(161_582, 160_036)], 0);
    let shut = stuck.shut_walks(615_000 + AGAIN_MS + 2).expect("shut");
    assert!(shut.shut_walk_is(161_582, 160_036) && shut.shut_walk_is(185_159, 183_624));
}

/// [dead drops kept] The rev-75 owner test's Vector Laboratory drop (31.4, 22.0, -14.1) -> (32.0, 21.0, -14.5), shut for the
/// match: a body planning from the floor under it (feet 20.8, off the landing) keeps off it, where its own drop shut of the
/// same landing is lifted (A251); on the landing's own floor the match's is lifted too. The kept one is told for the line.
#[test]
fn a_match_dead_drop_stays_shut_from_below() {
    let landing = Vec3::new(32.0, 21.0, -14.5);
    let mut stuck = Stuck::default();
    stuck.share_dead(vec![Shut::for_match(ShutKind::Drop, landing)]);
    let under = Vec3::new(31.0, 20.8, -15.5);
    let shut: Vec<Shut> = stuck.shut_landings_from(130_250, under, true).collect();
    assert_eq!(shut, vec![Shut::for_match(ShutKind::Drop, landing)], "kept from below");
    assert_eq!(stuck.dead_drops_kept_from(130_250, under, true).count(), 1, "told");
    assert_eq!(stuck.dead_drops_kept_from(130_250, under, false).count(), 0, "with the switch off nothing was lifted");
    let on_it = landing + Vec3::new(0.1, 0.0, 0.1);
    assert_eq!(stuck.shut_landings_from(130_250, on_it, true).count(), 0, "on its landing: lifted");
    assert_eq!(stuck.dead_drops_kept_from(130_250, on_it, true).count(), 0);
    let top = Vec3::new(31.4, 22.0, -14.1);
    assert_eq!(stuck.shut_landings_from(130_250, top, true).count(), 1, "from the top, as before");
    assert_eq!(stuck.dead_drops_kept_from(130_250, top, true).count(), 0, "not a lift's");
    // The body's own shut of the same landing is lifted from below; the match's stays.
    stuck.failed_drop(120_000, top, &[landing], 45_000, None);
    let shut: Vec<Shut> = stuck.shut_landings_from(130_250, under, true).collect();
    assert_eq!(shut, vec![Shut::for_match(ShutKind::Drop, landing)]);
}

/// A drop the body was held at the top of: its landings shut for the tuned time, beside a jump's of the same place
/// (a kind of its own: one does not lengthen the other), the top a fall's spot for the team; the watch counts what
/// followed.
#[test]
fn a_held_drops_landings_are_shut_for_their_time_and_the_top_is_a_fall() {
    let top = Vec3::new(108.6, 11.5, 73.8);
    let landings = [Vec3::new(108.4, 6.6, 73.4), Vec3::new(108.4, 6.6, 73.9)];
    let mut stuck = Stuck::default();
    stuck.failed_jump(1_000, top, Some(landings[0]));
    stuck.failed_drop(2_000, top, &landings, 45_000, None);
    let shut: Vec<Shut> = stuck.shut_landings(2_000).collect();
    assert_eq!(shut.len(), 3, "the jump's landing and the two drops'");
    assert_eq!(shut.iter().filter(|s| s.kind == ShutKind::Drop).count(), 2);
    assert_eq!(stuck.shut_landings(1_000 + JUMP_SHUT_MS).count(), 2, "the jump's ends first");
    assert_eq!(stuck.shut_landings(47_000).count(), 0, "the drops' after their time");
    // Shut again: the time is lengthened, not a second entry.
    stuck.failed_drop(30_000, top, &landings[..1], 45_000, None);
    assert_eq!(stuck.shut_landings(74_999).count(), 1);
    assert!(stuck.tell().iter().all(|&(at, fell)| at == top && fell));
    // The watch: stuck again at the spot within 10 s.
    let before = drop_shuts::counts();
    stuck.watch_drop(31_000, top, true);
    assert_eq!(drop_shuts::counts()[drop_shuts::AGAIN] - before[drop_shuts::AGAIN], 1);
    // Down off the top: left.
    stuck.failed_drop(40_000, top, &landings, 45_000, None);
    stuck.watch_drop(41_000, top + Vec3::new(0.0, -5.0, 0.0), false);
    assert!(drop_shuts::counts()[drop_shuts::LEFT] > before[drop_shuts::LEFT]);
}

/// A body that holds a drop it shut proves no goal has no way (its search failed for its own landings); one with only a
/// jump's shut, or none, does, as before.
#[test]
fn a_held_drops_shut_makes_no_no_way_proof() {
    let top = Vec3::new(108.6, 11.5, 73.8);
    let mut stuck = Stuck::default();
    assert!(stuck.no_way_is_proof(1_000));
    stuck.failed_jump(1_000, top, Some(Vec3::new(108.6, 12.7, 73.0)));
    assert!(stuck.no_way_is_proof(1_000), "a jump's shut keeps today's rule");
    stuck.failed_drop(2_000, top, &[Vec3::new(108.4, 6.6, 73.6)], 45_000, None);
    assert!(!stuck.no_way_is_proof(2_000));
    assert!(!stuck.no_way_is_proof(46_999));
    assert!(stuck.no_way_is_proof(47_000), "the drop's shut has ended");
}

/// With `unstick.drop_shut_last_resort` a search that found no way while the body holds drops it shut is made again with
/// its jumps' shut landings only; with no drop's shut there is no second search (it would be the same one).
#[test]
fn the_last_resort_search_keeps_the_jumps_shut_and_opens_the_drops() {
    let top = Vec3::new(65.4, 6.5, 62.9);
    let jump = Vec3::new(65.0, 7.6, 61.0);
    let mut stuck = Stuck::default();
    stuck.failed_jump(1_000, top, Some(jump));
    let landings: Vec<Shut> = stuck.shut_landings(1_000).collect();
    assert_eq!(stuck.last_resort(&landings), None, "a jump's shut only: no second search");
    stuck.failed_drop(2_000, top, &[Vec3::new(66.0, 3.9, 61.8), Vec3::new(66.5, 3.9, 61.8)], 45_000, None);
    let landings: Vec<Shut> = stuck.shut_landings(2_000).collect();
    assert_eq!(landings.len(), 3);
    let open = stuck.last_resort(&landings).expect("drops shut: a second search");
    assert_eq!(open.len(), 1);
    assert!(open.iter().all(|shut| shut.kind == ShutKind::Jump && shut.landing == jump));
    assert_eq!(stuck.last_resort(&[]), None);
}

/// [jump loop] The combined checks' level_06 TDM pit (seed 3, bot 14): the jump (47.3, 29.9, 106.6) -> (48.1, 30.9, 105.4)
/// given up by this body is the match's dead link. After its own shut ends, the last resort keeps that dead link shut for
/// it (its motor fails a route over it at once), lifts it for a mate whose motor never gave it up, and lifts it for this
/// body again once a world shows it up the jump (its motor's tries begun again).
#[test]
fn the_last_resort_keeps_a_dead_link_over_a_jump_this_body_gave_up() {
    let (take_off, landing) = (Vec3::new(47.3, 29.9, 106.6), Vec3::new(48.1, 30.9, 105.4));
    let dead = vec![Shut::for_match(ShutKind::Jump, Vec3::new(48.15, 30.95, 105.45))];
    let mut stuck = Stuck::default();
    stuck.failed_jump(46_700, take_off, Some(landing));
    stuck.share_dead(dead.clone());
    let later = 46_700 + JUMP_SHUT_MS + 1;
    let landings: Vec<Shut> = stuck.shut_landings(later).collect();
    assert_eq!(landings, dead, "its own shut has ended: the dead link alone");
    let before = super::super::dead_links::tally::counts()[super::super::dead_links::tally::KEPT_SPENT];
    assert_eq!(stuck.last_resort(&landings), None, "kept shut: no second search");
    assert!(super::super::dead_links::tally::counts()[super::super::dead_links::tally::KEPT_SPENT] > before, "counted");
    let mut mate = Stuck::default();
    mate.share_dead(dead.clone());
    assert_eq!(mate.last_resort(&landings), Some(Vec::new()), "a mate's last resort lifts it");
    stuck.link_made(take_off, landing);
    assert_eq!(stuck.last_resort(&landings), Some(Vec::new()), "up it: its tries begin again");
}

/// [jump loop v2] A body whose only shut is a dead link over a jump its motor gave up: its no-way is proof (the last resort
/// would keep that link shut: the same search), so the play gives the goal up; a mate holding the same dead link has no proof
/// (its last resort lifts it), nor the body once a world shows it up the jump; and a zone's way out made apart from the body
/// (`spent_covers` over `spent_landings`) keeps that landing shut for it alone.
#[test]
fn a_dead_link_over_a_jump_this_body_gave_up_is_a_no_way_proof() {
    let (take_off, landing) = (Vec3::new(6.8, 13.8, -1.3), Vec3::new(5.3, 13.9, 0.2));
    let dead = vec![Shut::for_match(ShutKind::Jump, landing)];
    let mut stuck = Stuck::default();
    stuck.failed_jump(131_950, take_off, Some(landing));
    stuck.share_dead(dead.clone());
    let later = 131_950 + JUMP_SHUT_MS + 1;
    assert!(stuck.no_way_is_proof(later), "its own spent link: proof");
    assert!(spent_covers(&stuck.spent_landings(), &dead[0]), "a way out keeps it shut");
    let mut mate = Stuck::default();
    mate.share_dead(dead.clone());
    assert!(!mate.no_way_is_proof(later), "a mate's dead link: its last resort proves it");
    assert!(!spent_covers(&mate.spent_landings(), &dead[0]), "a mate's way out lifts it");
    stuck.link_made(take_off, landing);
    assert!(!stuck.no_way_is_proof(later), "up it: no longer spent");
}

/// F4: a forward jump up the ledge a stuck body is held by, else the
/// escape keys; [fix-move, owner-16 row 30] no jump without a ledge ahead, at any stop.
#[test]
fn a_stop_at_a_ledge_jumps_forward_and_any_other_backs_off() {
    let escape = key::BACK | key::LEFT;
    let forward_jump = key::FORWARD | key::JUMP;
    for recovery in [Recovery::BackOff, Recovery::Sidestep] {
        assert_eq!(unstick_keys(recovery, true, escape, false), forward_jump);
    }
    assert_eq!(unstick_keys(Recovery::GiveUp, true, escape, false), escape);
    for recovery in [Recovery::BackOff, Recovery::Sidestep, Recovery::GiveUp] {
        assert_eq!(unstick_keys(recovery, false, escape, false), escape, "{recovery:?}: no jump with nothing to jump up");
    }
}

/// [NV1] The hop's step jumps the hop's way before its escape keys; any other step keeps its escape keys while it has any,
/// and hops only where it has none (before, it pressed nothing: the live wedges held FORWARD alone through the ladder). With
/// no hop that lands, the keys are the escape's, none included.
#[test]
fn the_hops_step_jumps_and_a_step_with_no_escape_hops_rather_than_press_nothing() {
    let escape = key::BACK | key::LEFT;
    assert_eq!(unstick_keys(Recovery::Hop, false, escape, true), key::FORWARD | key::JUMP);
    assert_eq!(unstick_keys(Recovery::Hop, false, escape, false), escape);
    for recovery in [Recovery::BackOff, Recovery::Sidestep, Recovery::GiveUp] {
        assert_eq!(unstick_keys(recovery, false, escape, true), escape, "{recovery:?}: its escape keys first");
        assert_eq!(unstick_keys(recovery, false, 0, true), key::FORWARD | key::JUMP, "{recovery:?}");
        assert_eq!(unstick_keys(recovery, false, 0, false), 0, "{recovery:?}: nothing lands, nothing to press");
    }
    // The ledge's jump stays the back-off's and the side step's.
    assert_eq!(unstick_keys(Recovery::BackOff, true, 0, true), key::FORWARD | key::JUMP);
}

/// [NV1] A hop's turn budget: the bot's own turn and half again and two ticks, at most the cap.
#[test]
fn a_hops_turn_budget_is_its_turn_and_half_again_within_the_cap() {
    assert_eq!(hop_turn_budget(0), 2);
    assert_eq!(hop_turn_budget(12), 20);
    assert_eq!(hop_turn_budget(30), HOP_TURN_CAP_TICKS);
}

/// [NV1] The hop goes straight forward: no back key and no side key; it is tried straight on first, then turned 45, 90 and
/// 135 deg to each side, then about.
#[test]
fn the_hop_goes_straight_forward() {
    assert_eq!(HOP_KEYS, key::FORWARD);
    assert_eq!(HOP_KEYS & (key::BACK | key::LEFT | key::RIGHT), 0);
    let turns = hop_yaws(0.3).map(|y| super::super::kin::wrap(y - 0.3).to_degrees().round() as i32);
    assert_eq!(turns, [0, 45, -45, 90, -90, 135, -135, 180]);
}

/// [NV1] batt-m1-s1's spot shape: a body on a strip's end facing 135 deg off the only way that lands (along the strip,
/// its back-left) turns to that way; on a pillar's top no way lands and there is no hop.
#[test]
fn a_hop_turns_to_the_one_way_that_lands_and_none_on_a_pillar() {
    use crate::v026g::bots::body::tests::floor;
    use crate::v026g::bots::tactics::tests::field_with_solids;
    let strip = floor(29.7, 26.0, 30.3, 31.2, 3.0);
    let world = field_with_solids(&strip, |_| {});
    let feet = Vec3::new(30.0, 3.0, 30.9);
    let yaw = std::f32::consts::FRAC_PI_4; // forward (-x, +z): off the strip's end and side
    let along = hop_way(&world.grid, feet, yaw, |_| true).expect("the way along the strip");
    assert!((super::super::kin::wrap(along - std::f32::consts::PI)).abs() < 1e-4, "along the strip (-z): {along}");
    assert!((super::super::kin::wrap(along - yaw).to_degrees().abs() - 135.0).abs() < 1e-3, "its back-left");
    assert_eq!(hop_way(&world.grid, feet, yaw, |_| false), None, "a zone on every way");
    let pillar = floor(30.0, 30.0, 30.6, 30.6, 3.0);
    let world = field_with_solids(&pillar, |_| {});
    assert_eq!(hop_way(&world.grid, Vec3::new(30.3, 3.0, 30.3), yaw, |_| true), None, "a pillar's top");
}

/// [NV1] The third catch at a spot is the hop's step and the road to hopeless is as long as before (five catches: BackOff,
/// Sidestep, Hop, GiveUp, GiveUp; before, BackOff, Sidestep and three GiveUps). A body the back-off freed is not caught
/// there again, and never reaches the hop.
#[test]
fn the_third_catch_hops_and_hopeless_comes_at_the_fifth_as_before() {
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let rule = UnstickTuning::default();
    let mut stuck = Stuck::default();
    let mut steps = Vec::new();
    for k in 0..HOPELESS_TIMES {
        let at = 10_000 + k * 3_000;
        assert_eq!(walk_in(&mut stuck, at, spot, &rule), None);
        steps.push(walk_in(&mut stuck, at + 1_600, spot, &rule).expect("caught"));
        let hopeless = stuck.hopeless(at + 1_600, 0);
        assert_eq!(hopeless.is_some(), k + 1 == HOPELESS_TIMES, "catch {}", k + 1);
    }
    use Recovery::{BackOff, GiveUp, Hop, Sidestep};
    assert_eq!(steps, [BackOff, Sidestep, Hop, GiveUp, GiveUp]);
    // Freed by the back-off: the next world shows it off the spot, and a catch there 25 s on begins a new run.
    let mut stuck = Stuck::default();
    assert_eq!(walk_in(&mut stuck, 10_000, spot, &rule), None);
    assert_eq!(walk_in(&mut stuck, 11_600, spot, &rule), Some(BackOff));
    assert_eq!(stuck.seen(12_600, Vec3::new(14.0, 0.0, 10.0)), None, "no hop made");
    stuck.reset();
    assert_eq!(walk_in(&mut stuck, 35_000, spot, &rule), None);
    assert_eq!(walk_in(&mut stuck, 36_600, spot, &rule), Some(BackOff));
}

/// [NV2] Cologne 523b7c79 bot 12: a body that stands within the spot through the gaps between its catches keeps its run
/// whatever the gaps (there 21.05 s lapsed it, and hopeless came 46 s later), and stays hopeless while it stands there; a
/// body that left the spot and came back after the gap begins a new run, as before. The note of the catch that makes it
/// hopeless says so.
#[test]
fn a_body_that_never_left_its_spot_keeps_its_run_over_long_gaps() {
    let rule = UnstickTuning::default();
    let spot = Vec3::new(40.0, 33.67, 27.5);
    let catch = |stuck: &mut Stuck, at: u32| {
        assert_eq!(walk_in(stuck, at, spot, &rule), None);
        let caught = walk_in(stuck, at + 1_600, spot, &rule);
        assert!(caught.is_some(), "caught at {at}");
        stuck.reset();
        caught
    };
    let mut still = Stuck::default();
    let mut left = Stuck::default();
    let mut time = 100_000;
    for k in 0..HOPELESS_TIMES {
        for stuck in [&mut still, &mut left] {
            catch(stuck, time);
        }
        // Worlds between the catches: one body stands within 0.6 m, the other walks 5 m off and back.
        for w in 1..=20 {
            still.seen(time + 1_600 + w * 1_000, spot + Vec3::new(0.3, 0.0, 0.3));
            left.seen(time + 1_600 + w * 1_000, if w == 5 { spot + Vec3::new(5.0, 0.0, 0.0) } else { spot });
        }
        let caught = time + 1_600;
        let note = still.hopeless_note(caught, spot);
        if k + 1 < HOPELESS_TIMES {
            assert_eq!(still.hopeless(caught, 0), None, "catch {}", k + 1);
            assert_eq!(note, "");
        } else {
            assert_eq!(still.hopeless(caught, 0), Some(Hopeless { since: 101_600, why: HopelessWhy::Ladder(spot) }));
            assert_eq!(note, "; hopeless (Ladder): 5 catches over 84.0 s at one spot, kept over a gap of 21.0 s by a body that never left it");
        }
        assert_eq!(left.spot_at(spot).map(|s| s.times), Some(1), "a new run at each catch 21 s apart");
        assert_eq!(left.hopeless(caught, 0), None);
        time += 21_000;
    }
    // Still there 60 s on: still hopeless; off the spot, the run ends AGAIN_MS after its last catch, as before.
    let last = time - 21_000 + 1_600;
    assert!(still.hopeless(last + 60_000, 0).is_some());
    still.seen(last + 60_000, spot + Vec3::new(0.0, 0.0, 3.0));
    assert_eq!(still.hopeless(last + 60_000, 0), None);
}

/// [NV1] A hop at a spot that a later world shows the body off is told once, how long after it; a hop that left the body at the
/// spot is told by no world.
#[test]
fn a_hop_that_got_the_body_off_its_spot_is_told_once() {
    let rule = UnstickTuning::default();
    let spot = Vec3::new(6.23, 5.44, 11.79);
    let mut stuck = Stuck::default();
    assert_eq!(walk_in(&mut stuck, 10_000, spot, &rule), None);
    assert!(walk_in(&mut stuck, 11_600, spot, &rule).is_some());
    stuck.hopped(11_600, spot);
    assert_eq!(stuck.seen(12_800, spot + Vec3::new(0.2, 0.0, 0.0)), None, "still at the spot");
    let freed = stuck.seen(14_000, spot + Vec3::new(-2.5, 0.0, 0.0)).expect("off the spot");
    assert_eq!(freed.after_ms, 2_400);
    assert!((freed.moved_m - 2.5).abs() < 1e-3);
    assert_eq!(stuck.seen(15_000, spot + Vec3::new(-4.0, 0.0, 0.0)), None, "told once");
    // A hop the body stayed at the spot after, caught there again, then off it: the catch's escape freed it, not the hop.
    let mut again = Stuck::default();
    assert_eq!(walk_in(&mut again, 10_000, spot, &rule), None);
    assert!(walk_in(&mut again, 11_600, spot, &rule).is_some());
    again.hopped(11_600, spot);
    again.reset();
    assert_eq!(walk_in(&mut again, 13_000, spot, &rule), None);
    assert!(walk_in(&mut again, 14_600, spot, &rule).is_some());
    assert_eq!(again.seen(16_000, spot + Vec3::new(-2.5, 0.0, 0.0)), None, "a catch after the hop");
}

/// [NV1] A hop lands on floor the grid knows: along a top and up onto a ledge a standing jump gets up; not off the top's
/// edge (a 3 m drop, with a deck over it or not) nor off a 0.5 m rail's side; a ledge over the jump's top past its first half
/// metre is a face that ends the hop's way there.
#[test]
fn a_hop_lands_on_floor_and_never_off_an_edge() {
    use crate::v026g::bots::body::tests::floor;
    use crate::v026g::bots::tactics::tests::field_with_solids;
    let (east, west, north) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let top = floor(30.0, 0.0, 40.0, 40.0, 3.0);
    let world = field_with_solids(&top, |_| {});
    let feet = Vec3::new(31.0, 3.0, 10.0);
    assert!(hop_lands(&world.grid, feet, east), "along the top");
    assert!(hop_lands(&world.grid, feet, north), "across it");
    assert!(!hop_lands(&world.grid, feet, west), "over its edge");
    // Off the same edge with a deck 3 m over the feet past it and the ground 3 m under them: an edge, not a face.
    let mut solids = top.to_vec();
    solids.extend(floor(20.0, 0.0, 30.0, 40.0, 0.0));
    solids.extend(floor(26.0, 0.0, 29.8, 40.0, 6.0));
    let world = field_with_solids(&solids, |_| {});
    assert!(!hop_lands(&world.grid, feet, west), "off the edge under a deck");
    // A ledge 0.8 m up right beside the feet over a 3 m gap (batt-m6-s3): not got up from rest.
    let mut solids = floor(30.0, 0.0, 31.2, 40.0, 3.0).to_vec();
    solids.extend(floor(31.35, 0.0, 40.0, 40.0, 3.8));
    solids.extend(floor(20.0, 0.0, 40.0, 40.0, 0.0));
    let world = field_with_solids(&solids, |_| {});
    assert!(!hop_lands(&world.grid, feet, east), "a ledge up over a gap beside the feet");
    // A ledge 1.1 m ahead, 0.9 m up: the hop lands on it; 1.14 m up (the Fort take-off): its face ends the way short of it.
    for rise in [0.9, 1.14] {
        let mut solids = top.to_vec();
        solids.extend(floor(32.1, 0.0, 40.0, 40.0, 3.0 + rise));
        let world = field_with_solids(&solids, |_| {});
        assert!(hop_lands(&world.grid, feet, east), "a ledge of {rise} m");
        assert!(!hop_lands(&world.grid, feet, west), "the top's edge behind it");
    }
    // A 0.5 m rail 3 m up: along it, not off its side.
    let rail = floor(50.0, 9.75, 60.0, 10.25, 3.0);
    let world = field_with_solids(&rail, |_| {});
    let feet = Vec3::new(52.0, 3.0, 10.0);
    assert!(hop_lands(&world.grid, feet, east), "along the rail");
    assert!(!hop_lands(&world.grid, feet, north), "off its side");
    assert!(!hop_lands(&world.grid, feet, Vec3::new(-std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2)), "back-diagonal off it");
}

/// [`Stuck::walking_in`] under `rule`, the way [`walk`] asks [`Stuck::walking`].
fn walk_in(stuck: &mut Stuck, time: u32, feet: Vec3, rule: &UnstickTuning) -> Option<Recovery> {
    stuck.walking_in(time, feet, None, None, key::FORWARD, rule).map(|(recovery, _)| recovery)
}

/// [`Stuck::walking`]: with `meant == None`, passes a walk key so `unknown_meant_needs_keys` fires.
fn walk(stuck: &mut Stuck, time: u32, feet: Vec3, meant: Option<f32>) -> Option<Recovery> {
    let keys = if meant.is_none() { key::FORWARD } else { 0 };
    stuck
        .walking(time, feet, meant, keys)
        .map(|(recovery, _)| recovery)
}

/// A body whose walk keys the worlds show held, and that stays put,
/// is stuck after [`HELD_AFTER_MS`] though its reckoning meant no
/// walk (it walked into the same wall on the grid); not if a world
/// shows it moved, or one shows no walk key.
#[test]
fn walk_keys_held_and_no_move_is_stuck_without_the_reckoning() {
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let walking =
        |stuck: &mut Stuck, time, feet, keys| stuck.walking(time, feet, Some(0.0), keys);
    let mut stuck = Stuck::default();
    assert_eq!(walking(&mut stuck, 0, spot, key::FORWARD), None);
    assert_eq!(walking(&mut stuck, 1_000, spot, key::FORWARD), None);
    assert_eq!(walking(&mut stuck, 2_000, spot, key::FORWARD), None);
    assert_eq!(
        walking(
            &mut stuck,
            3_000,
            spot + Vec3::new(0.3, 0.0, 0.0),
            key::FORWARD | key::SPRINT
        ),
        Some((Recovery::BackOff, true))
    );
    // A world with no walk key starts it again.
    let mut stuck = Stuck::default();
    walking(&mut stuck, 0, spot, key::FORWARD);
    walking(&mut stuck, 1_000, spot, key::FIRE);
    assert_eq!(walking(&mut stuck, 3_000, spot, key::LEFT), None);
    assert_eq!(walking(&mut stuck, 4_000, spot, key::LEFT), None);
    assert!(walking(&mut stuck, 6_000, spot, key::LEFT).is_some());
    // A side step out and back between the worlds' ends is a move.
    let mut stuck = Stuck::default();
    walking(&mut stuck, 0, spot, key::LEFT);
    walking(
        &mut stuck,
        1_500,
        spot + Vec3::new(1.0, 0.0, 0.0),
        key::RIGHT,
    );
    assert_eq!(walking(&mut stuck, 3_000, spot, key::LEFT), None);
    // So is a fall.
    let mut stuck = Stuck::default();
    walking(&mut stuck, 0, spot + Vec3::new(0.0, 3.0, 0.0), key::FORWARD);
    assert_eq!(walking(&mut stuck, 3_000, spot, key::FORWARD), None);
    // 0x6da44bbb bot 4, 285.8-288.8 s: in a 1 m trench, forward held
    // (sprint in some worlds) and a jump up its side every second that
    // never got it up, the feet 0.08 m off at most; it stood 88 s with
    // no stuck note (`player_bots_stuck.md` §8.8).
    let mut stuck = Stuck::default();
    let worlds = [
        (285_800, Vec3::new(-48.95, 21.44, -82.03), key::FORWARD),
        (
            286_800,
            Vec3::new(-48.97, 21.44, -82.02),
            key::FORWARD | key::SPRINT,
        ),
        (287_800, Vec3::new(-48.97, 21.51, -82.02), key::FORWARD),
        (
            288_800,
            Vec3::new(-48.97, 21.44, -82.03),
            key::FORWARD | key::SPRINT,
        ),
    ];
    let told: Vec<_> = worlds
        .iter()
        .map(|&(time, feet, keys)| walking(&mut stuck, time, feet, keys))
        .collect();
    assert_eq!(told[..3], [None, None, None]);
    assert_eq!(told[3], Some((Recovery::BackOff, true)));
}

/// A resting body whose reckoning is unknown at some world of the window
/// (a burst of worlds newer than every tick it decided) is flagged stuck by
/// the old rule (School 12a83438 2:38.2); with `unknown_meant_needs_keys` it
/// is not, while one that shows a walk key held still is, and a window
/// whose ways are known is judged as ever.
#[test]
fn an_unknown_way_at_rest_is_not_stuck_when_the_rule_asks_for_the_keys() {
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let rule = UnstickTuning::default();
    let run = |keys: u32, meant: Option<f32>| {
        let mut stuck = Stuck::default();
        // The first world starts the watch; the second has no reckoning.
        let first = stuck.walking_in(0, spot, Some(0.0), None, keys, &rule);
        let second = stuck.walking_in(1_000, spot, meant, None, keys, &rule);
        let third = stuck.walking_in(1_600, spot, Some(0.0), None, keys, &rule);
        assert_eq!((first, second), (None, None));
        third.map(|(recovery, _)| recovery)
    };
    // No key held in the world, no walk.
    assert_eq!(run(0, None), None);
    // A key held in the worlds is a walk.
    assert_eq!(run(key::FORWARD, None), Some(Recovery::BackOff));
    // Known ways are judged as ever.
    assert_eq!(run(0, Some(0.0)), None);
    assert_eq!(run(key::FORWARD, Some(2.0)), Some(Recovery::BackOff));
}

/// The window that was let go is counted, and a stuck at the same spot
/// soon after it is the harm.
#[test]
fn a_window_let_go_is_counted_and_a_stuck_after_it_at_the_spot_is_harm() {
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let rule = UnstickTuning::default();
    let before = unknown_meant::counts();
    let mut stuck = Stuck::default();
    stuck.walking_in(0, spot, Some(0.0), None, 0, &rule);
    stuck.walking_in(1_000, spot, None, None, 0, &rule);
    assert_eq!(stuck.walking_in(1_600, spot, Some(0.0), None, 0, &rule), None);
    assert!(stuck.ended_at.is_some());
    // Walk keys held at the spot for 3 s: stuck by the keys.
    for time in [2_000, 3_000, 4_000] {
        assert_eq!(stuck.walking_in(time, spot, Some(0.0), None, key::FORWARD, &rule), None);
    }
    assert!(stuck.walking_in(5_000, spot, Some(0.0), None, key::FORWARD, &rule).is_some());
    let after = unknown_meant::counts();
    // Other tests run at once and count too: at least ours.
    assert!(after[0] > before[0] && after[1] > before[1], "{before:?} {after:?}");
}

#[test]
fn a_body_that_does_not_move_is_stuck_and_each_time_more_is_done() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 10.0);
    // Walking along: not stuck.
    assert_eq!(
        walk(&mut stuck, 1_000, Vec3::new(0.0, 0.0, 0.0), None),
        None
    );
    assert_eq!(
        walk(&mut stuck, 2_000, Vec3::new(3.0, 0.0, 0.0), None),
        None,
        "too soon to tell"
    );
    assert_eq!(
        walk(&mut stuck, 2_600, Vec3::new(5.0, 0.0, 0.0), None),
        None
    );
    // Caught: two worlds 1.5 s apart, 0.2 m between them.
    stuck.reset();
    assert_eq!(walk(&mut stuck, 10_000, spot, None), None);
    assert_eq!(
        walk(&mut stuck, 11_600, Vec3::new(10.2, 0.0, 10.0), None),
        Some(Recovery::BackOff)
    );
    // Again there: more each time.
    assert_eq!(walk(&mut stuck, 14_000, spot, None), None);
    assert_eq!(
        walk(&mut stuck, 15_500, spot, None),
        Some(Recovery::Sidestep)
    );
    assert_eq!(walk(&mut stuck, 17_000, spot, None), None);
    // [NV1] The third time there, the hop's step.
    assert_eq!(walk(&mut stuck, 18_500, spot, None), Some(Recovery::Hop));
    // Elsewhere, or long after: a first time again.
    assert_eq!(walk(&mut stuck, 19_000, Vec3::ZERO, None), None);
    assert_eq!(
        walk(&mut stuck, 20_500, Vec3::ZERO, None),
        Some(Recovery::BackOff)
    );
    assert!(stuck.near_spot(30_000, spot), "caught there three times");
    assert!(!stuck.near_spot(30_000, Vec3::ZERO), "caught there once");
    assert!(!stuck.near_spot(18_500 + SPOT_KEPT_MS, spot));
}

/// The stuck note says where the body was steering: the leg, the next
/// waypoint, how far the heading is from it, and how many spots are kept.
#[test]
fn the_route_tail_of_a_stuck_note_says_where_the_body_steered() {
    let route = Route::new(
        [(0.0, 0.0), (20.0, 0.0)]
            .iter()
            .map(|&(x, z)| Waypoint {
                at: Vec3::new(x, 0.0, z),
                node: 0,
                jump: None,
                low: false,
            })
            .collect(),
    );
    let feet = Vec3::ZERO;
    let towards = crate::v026g::bots::kin::yaw_of([1.0, 0.0]);
    assert_eq!(
        route_note(Some(&route), feet, Some(towards), 2),
        " [route leg 0/2 next 20.0,0.0,0.0 20.0 m, heading off +0 deg, 2 kept]"
    );
    assert!(route_note(Some(&route), feet, Some(0.0), 0).contains("heading off -90 deg"));
    assert!(route_note(Some(&route), feet, None, 0).contains("heading off ? deg"));
    assert_eq!(route_note(None, feet, None, 0), " [route none]");
    assert_eq!(without_evidence("is stuck at [1.0]: BackOff [route none]"), "is stuck at [1.0]: BackOff");
}

#[test]
fn a_route_through_a_spot_is_not_clear() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 0.3);
    for time in [0, 1_500, 3_000, 4_500] {
        walk(&mut stuck, time, spot, None);
    }
    let route = |to: (f32, f32)| {
        Route::new(
            [(0.0, 0.0), to]
                .iter()
                .map(|&(x, z)| Waypoint {
                    at: Vec3::new(x, 0.0, z),
                    node: 0,
                    jump: None,
                    low: false,
                })
                .collect(),
        )
    };
    assert!(!stuck.clear(5_000, &route((20.0, 0.0))));
    assert!(stuck.clear(5_000, &route((0.0, 20.0))));
    assert!(stuck.clear(4_500 + SPOT_KEPT_MS, &route((20.0, 0.0))));
}

/// A fall from a spot of a walkway: it is avoided there, not on the
/// floor under it, and a route along the walkway is not clear; a
/// second fall there keeps it longer.
#[test]
fn a_spot_fallen_from_is_avoided_on_its_floor() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 3.0, 0.3);
    stuck.fell(0, spot);
    assert!(stuck.near_spot(1_000, spot));
    stuck.fell(30_000, spot + Vec3::new(0.5, 0.0, 0.0));
    assert!(stuck.near_spot(SPOT_KEPT_MS + 1_000, spot));
    assert!(
        !stuck.near_spot(31_000, Vec3::new(10.0, 0.0, 0.3)),
        "the floor under"
    );
    let route = |y: f32| {
        Route::new(
            [0.0, 20.0]
                .iter()
                .map(|&x| Waypoint {
                    at: Vec3::new(x, y, 0.0),
                    node: 0,
                    jump: None,
                    low: false,
                })
                .collect(),
        )
    };
    assert!(!stuck.clear(31_000, &route(3.0)));
    assert!(stuck.clear(31_000, &route(0.0)));
    assert!(!stuck.near_spot(30_000 + SPOT_KEPT_MS, spot));
}

/// A body that did not move while its keys meant to move it nowhere
/// (standing to aim, waiting with a route in hand) is not stuck; one
/// whose keys meant a walk is.
#[test]
fn only_a_body_that_meant_to_walk_is_stuck() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 10.0);
    assert_eq!(walk(&mut stuck, 0, spot, None), None);
    assert_eq!(walk(&mut stuck, 800, spot, Some(0.2)), None);
    assert_eq!(
        walk(&mut stuck, 1_600, spot, Some(0.3)),
        None,
        "meant 0.5 m"
    );
    assert_eq!(walk(&mut stuck, 2_400, spot, Some(1.5)), None, "too soon");
    assert_eq!(
        walk(&mut stuck, 3_200, spot, Some(1.5)),
        Some(Recovery::BackOff),
        "meant 3 m"
    );
}

/// Each time again at the spot it backs off another way.
#[test]
fn each_time_at_a_spot_it_gets_off_another_way() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let mut ways = Vec::new();
    let mut time = 0;
    for _ in 0..4 {
        walk(&mut stuck, time, spot, None);
        time += STUCK_AFTER_MS;
        assert!(walk(&mut stuck, time, spot, None).is_some());
        ways.push(stuck.escape(key::LEFT, key::RIGHT));
        time += 100;
    }
    assert_eq!(
        ways,
        [
            key::BACK | key::LEFT,
            key::BACK | key::RIGHT,
            key::RIGHT,
            key::LEFT
        ]
    );
}

/// Spot B of 0x60aeff4f (Cologne, (-15.0, 35.1, 37.5)): bots 1, 5, 11,
/// 12, 13 and 14 caught there 14 times, each learning it alone. Two
/// bots' stucks there make every bot of the team keep clear of it for
/// the match; one does not.
#[test]
fn a_spot_two_bots_stuck_at_is_kept_clear_of_by_the_team() {
    let spot_b = Vec3::new(-15.0, 35.1, 37.5);
    let goal = Vec3::new(40.0, 33.0, 30.0);
    let mut team = TeamSpots::default();
    let mut first = Stuck::default();
    first.told.push((spot_b, false));
    team.learn(724_000, &first.tell());
    assert!(first.tell().is_empty(), "told once");
    let mut third = Stuck::default();
    third.share(team.avoided());
    assert_eq!(third.avoided_for(730_000, goal).count(), 0, "caught once");
    let mut second = Stuck::default();
    second
        .told
        .push((spot_b + Vec3::new(0.6, 0.0, -0.4), false));
    team.learn(740_000, &second.tell());
    third.share(team.avoided());
    let spots: Vec<Vec3> = third.avoided_for(860_000, goal).collect();
    assert_eq!(spots, [spot_b]);
    // Kept for the match, past a bot's own keep.
    assert!(third.avoided(860_000 + SPOT_KEPT_MS).next().is_none());
    assert_eq!(third.avoided_for(860_000 + SPOT_KEPT_MS, goal).count(), 1);
    // On another floor, or as the goal itself: not kept clear of.
    assert!(!near(spot_b, spot_b + Vec3::new(0.0, -4.0, 0.0)));
    assert_eq!(
        third
            .avoided_for(860_000, spot_b + Vec3::new(1.5, 0.0, 1.0))
            .count(),
        0
    );
}

/// 0x60aeff4f: bots 9 and 5 (team 0) walked off pit A's stair 4 s
/// apart, at (-53.0, 34.9, 16.2): one fall makes the spot the team's.
#[test]
fn a_fall_is_kept_clear_of_by_the_team_at_once() {
    let edge = Vec3::new(-53.0, 34.9, 16.2);
    let mut team = TeamSpots::default();
    let mut nine = Stuck::default();
    nine.fell(116_400, edge);
    team.learn(116_500, &nine.tell());
    let mut five = Stuck::default();
    five.share(team.avoided());
    assert_eq!(
        five.avoided_for(117_000, Vec3::new(-53.0, 37.1, 25.8))
            .collect::<Vec<_>>(),
        [edge]
    );
    // A failed jump is a fall's spot too.
    let mut team = TeamSpots::default();
    let mut jumper = Stuck::default();
    jumper.failed_jump(1_000, edge, None);
    team.learn(1_000, &jumper.tell());
    assert_eq!(team.avoided(), [edge]);
}

/// The team keeps [`TEAM_SPOTS_MAX`] spots; a new one pushes out the
/// least lately hit that is not kept clear of first.
#[test]
fn the_team_keeps_its_spots_to_a_bound() {
    let mut team = TeamSpots::default();
    let kept = Vec3::new(500.0, 0.0, 0.0);
    team.learn(0, &[(kept, true)]);
    for i in 0..TEAM_SPOTS_MAX as u32 {
        team.learn(1 + i, &[(Vec3::new(10.0 * i as f32, 0.0, 50.0), false)]);
    }
    assert_eq!(team.spots.len(), TEAM_SPOTS_MAX);
    assert_eq!(team.avoided(), [kept]);
}

/// A way round is taken when at most 1.5 times the way through plus
/// 10 m; the way through is searched only when the way round may be
/// longer than that against the straight line.
#[test]
fn a_way_round_is_taken_when_not_much_longer() {
    assert!(worth_round(13.7, 13.6));
    assert!(worth_round(28.4, 25.7));
    assert!(!worth_round(60.0, 30.0));
    let (from, to) = (Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0));
    assert!(!may_be_long(40.0, from, to));
    assert!(may_be_long(41.0, from, to));
}

/// Nothing left to try on the ladder: [`HOPELESS_TIMES`] catches at one
/// spot (BackOff, Sidestep, the hop's step and [`Recovery::GiveUp`] twice;
/// the old rules' ladder), each within [`AGAIN_MS`] of the one before; since the first
/// stuck there. Not at
/// another spot, not after a break in the run, not before the life.
#[test]
fn five_catches_at_one_spot_are_nothing_left_to_try() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let t0 = 10_000;
    assert_eq!(stuck.hopeless(t0, 0), None);
    for k in 0..5 {
        let at = t0 + k * 3_000;
        assert_eq!(walk(&mut stuck, at, spot, None), None);
        assert!(walk(&mut stuck, at + 1_600, spot, None).is_some());
        let hopeless = stuck.hopeless(at + 1_600, 0);
        if k < 4 {
            assert_eq!(hopeless, None, "stuck {} times: BackOff, Sidestep, Hop, GiveUp", k + 1);
        } else {
            assert_eq!(
                hopeless,
                Some(Hopeless { since: t0 + 1_600, why: HopelessWhy::Ladder(spot) })
            );
        }
    }
    let last = t0 + 4 * 3_000 + 1_600;
    // [NV2] A body still at the spot stays hopeless; one a world showed off it, the run ends when it is not caught again
    // within AGAIN_MS.
    assert!(stuck.hopeless(last + AGAIN_MS, 0).is_some());
    assert_eq!(stuck.seen(last + 1_000, Vec3::new(14.0, 0.0, 10.0)), None);
    assert!(stuck.hopeless(last + AGAIN_MS - 1, 0).is_some());
    assert_eq!(stuck.hopeless(last + AGAIN_MS, 0), None);
    // A run of an earlier life is not this one's.
    assert_eq!(stuck.hopeless(last, last), None);
    // A spot a fall marked is no ladder.
    let mut fallen = Stuck::default();
    for k in 0..5 {
        fallen.fell(t0 + k * 3_000, spot);
    }
    assert_eq!(fallen.hopeless(t0 + 12_000, 0), None);
}

/// [ladder after a fall] batt-m1's pit (-9.5, 14.6, 35.5): fallen in, jumps out failed (each a mark at the spot), the ladder's
/// catches before the last mark do not count; [`HOPELESS_TIMES`] catches after it are nothing left to try, since the first
/// of them. A mark among them starts the count again.
#[test]
fn a_marked_spot_counts_its_catches_after_the_last_mark() {
    let spot = Vec3::new(-9.5, 14.6, 35.5);
    let catch = |stuck: &mut Stuck, at: u32| {
        assert_eq!(walk(stuck, at, spot, None), None);
        assert!(walk(stuck, at + 1_600, spot, None).is_some(), "caught at {at}");
    };
    let mut stuck = Stuck::default();
    stuck.fell(65_400, spot);
    stuck.failed_jump(79_100, spot, None);
    for k in 0..4 {
        catch(&mut stuck, 80_000 + k * 3_000);
    }
    // Four catches after the mark at 79.1 s, then a genuine route fall: a fresh fall resets the catches.
    assert_eq!(stuck.hopeless(91_600, 0), None);
    stuck.fell(91_600, spot);
    assert_eq!(stuck.spot_at(spot).map(|s| s.mark), Some(Mark::Marked(None)));
    for k in 0..HOPELESS_TIMES {
        let at = 92_000 + k * 3_000;
        catch(&mut stuck, at);
        let hopeless = stuck.hopeless(at + 1_600, 0);
        if k + 1 < HOPELESS_TIMES {
            assert_eq!(hopeless, None, "{} catches after the mark", k + 1);
        } else {
            assert_eq!(hopeless, Some(Hopeless { since: 93_600, why: HopelessWhy::Ladder(spot) }));
        }
    }
    assert_eq!(
        stuck.spot_at(spot).map(|s| s.mark),
        Some(Mark::Marked(Some(Caught { first: 93_600, times: HOPELESS_TIMES })))
    );
}

#[test]
fn failed_jump_and_failed_drop_preserve_caught_catches() {
    let spot = Vec3::new(-9.5, 14.6, 35.5);
    let landing = Vec3::new(-9.5, 12.0, 36.5);
    let catch = |stuck: &mut Stuck, at: u32| {
        assert_eq!(walk(stuck, at, spot, None), None);
        assert!(walk(stuck, at + 1_600, spot, None).is_some(), "caught at {at}");
    };

    // Failed jumps interleaved with catches preserve Mark::Marked(Some(Caught)) and still reach Hopeless.
    let mut stuck = Stuck::default();
    stuck.fell(65_400, spot);
    for k in 0..HOPELESS_TIMES {
        let at = 70_000 + k * 3_000;
        catch(&mut stuck, at);
        stuck.failed_jump(at + 1_600, spot, Some(landing));
        let hopeless = stuck.hopeless(at + 1_600, 0);
        if k + 1 < HOPELESS_TIMES {
            assert_eq!(hopeless, None);
        } else {
            assert_eq!(hopeless, Some(Hopeless { since: 71_600, why: HopelessWhy::Ladder(spot) }));
        }
    }
    assert_eq!(
        stuck.spot_at(spot).map(|s| s.mark),
        Some(Mark::Marked(Some(Caught { first: 71_600, times: HOPELESS_TIMES })))
    );

    // Same-tick walking_in() + failed_drop() (as in bots/mod.rs) transitions Unmarked -> Marked(None) on the
    // first catch, then preserves Caught across subsequent catches until Hopeless is reached.
    let mut drop_stuck = Stuck::default();
    for k in 0..=HOPELESS_TIMES {
        let at = 10_000 + k * 3_000;
        catch(&mut drop_stuck, at);
        drop_stuck.failed_drop(at + 1_600, spot, &[landing], 45_000, Some((spot, landing)));
        let hopeless = drop_stuck.hopeless(at + 1_600, 0);
        if k < HOPELESS_TIMES {
            assert_eq!(hopeless, None, "catch {k}");
        } else {
            assert_eq!(hopeless, Some(Hopeless { since: 14_600, why: HopelessWhy::Ladder(spot) }));
        }
    }

    // Link failures alone without walking_in() catches never trigger Hopeless.
    let mut jumps_only = Stuck::default();
    for k in 0..HOPELESS_TIMES + 2 {
        jumps_only.failed_jump(10_000 + k * 1_000, spot, Some(landing));
    }
    assert_eq!(jumps_only.hopeless(20_000, 0), None);
}

/// The owner's rule: the defaults with the 60 s on.
fn rule() -> UnstickTuning {
    UnstickTuning { suicide_after_ms: Some(crate::v026g::bots::tuning::SUICIDE_AFTER_OWNER_MS), ..UnstickTuning::default() }
}

fn facts() -> Facts {
    Facts {
        now: 100_000,
        hopeless: Some(Hopeless { since: 30_000, why: HopelessWhy::Ladder(Vec3::ZERO) }),
        quiet_ms: u32::MAX,
        hit_quiet_ms: u32::MAX,
        life_ms: 90_000,
        match_ms: 200_000,
        carrying: false,
        tickets: None,
        comes_back: true,
        since_last_ms: None,
        team_last_minute: 0,
    }
}

fn sends(state: SelfKill, facts: &Facts) -> bool {
    matches!(
        self_kill_step(state, facts, &rule()),
        (SelfKill::Sent { tries: 1, .. }, Some(SelfKillAct::Send { again: false }))
    )
}

/// [shut pocket] The owner's rule of 2026-11-24: a bot in a pocket with no way out (proven shut or gave up after
/// trying every exit) goes 10 s after its escape gave up, with an enemy sensed or hit just now and the match young
/// (Vector Laboratory batteries' pit: 77 s and 90 s before); the rest of the rules hold; a non-pocket ladder spot
/// still waits its 60 s and the quiet; off (`shut_pocket_kill_ms` none), pockets wait too.
#[test]
fn a_bot_in_a_proven_shut_pocket_kills_itself_after_10_s_in_a_fight_too() {
    let shut = |since| Facts {
        now: 60_000,
        hopeless: Some(Hopeless { since, why: HopelessWhy::ShutPocket(176_493) }),
        quiet_ms: 0,
        hit_quiet_ms: 0,
        match_ms: 60_000,
        life_ms: 58_000,
        ..facts()
    };
    assert!(sends(SelfKill::Ready, &shut(50_000)), "10 s in a shut pocket, an enemy near, the match 60 s old");
    assert_eq!(shut(50_001).refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "9.999 s");
    assert_eq!(Facts { carrying: true, ..shut(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::Carrying));
    assert_eq!(Facts { life_ms: 19_999, ..shut(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::LifeYoung));
    let ladder = Facts { hopeless: Some(Hopeless { since: 50_000, why: HopelessWhy::Ladder(Vec3::ZERO) }), ..shut(50_000) };
    assert_eq!(ladder.refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "a ladder spot waits its 60 s");
    let off = UnstickTuning { shut_pocket_kill_ms: None, ..rule() };
    assert_eq!(shut(50_000).refusal(&off, false), Some(SelfKillRefusal::HopelessShort), "off: waits suicide_after_ms");
}

/// A bot in a pocket where `Escape` already tried every exit and gave up (`HopelessWhy::Pocket`) uses
/// `shut_pocket_kill_ms` (bypassing `Fight` and `MatchYoung`) instead of standing motionless for 90 s.
#[test]
fn a_bot_in_a_gave_up_pocket_kills_itself_after_shut_pocket_kill_ms() {
    let pocket = |since| Facts {
        now: 60_000,
        hopeless: Some(Hopeless { since, why: HopelessWhy::Pocket }),
        quiet_ms: 0,
        hit_quiet_ms: 0,
        match_ms: 60_000,
        life_ms: 58_000,
        ..facts()
    };
    assert!(sends(SelfKill::Ready, &pocket(50_000)), "10 s in a gave-up pocket, enemy near, match young");
    assert_eq!(pocket(50_001).refusal(&rule(), false), Some(SelfKillRefusal::HopelessShort), "9.999 s");
    assert_eq!(Facts { carrying: true, ..pocket(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::Carrying));
    assert_eq!(Facts { life_ms: 19_999, ..pocket(50_000) }.refusal(&rule(), false), Some(SelfKillRefusal::LifeYoung));
    let off = UnstickTuning { shut_pocket_kill_ms: None, ..rule() };
    assert_eq!(pocket(50_000).refusal(&off, false), Some(SelfKillRefusal::HopelessShort));
}

/// The owner's rule: 60 s of nothing left to try, no enemy or hit in
/// 15 s, nothing carried, the life 20 s and the match 120 s old, in
/// Team Deathmatch above 5 tickets, one a bot in 3 minutes, two a team a
/// minute: each one alone stops it, and all of them together let it.
#[test]
fn a_bot_kills_itself_only_when_every_rule_lets_it() {
    let ok = facts();
    assert_eq!(
        self_kill_step(SelfKill::Ready, &ok, &rule()),
        (SelfKill::Sent { at: 100_000, tries: 1 }, Some(SelfKillAct::Send { again: false }))
    );
    let hopeless = |since| Facts { hopeless: Some(Hopeless { since, why: HopelessWhy::Ladder(Vec3::ZERO) }), ..ok };
    let stops: Vec<(&str, Facts)> = vec![
        ("no run", Facts { hopeless: None, ..ok }),
        ("59.9 s", hopeless(40_001)),
        ("a hit or an enemy 14.9 s ago", Facts { quiet_ms: 14_999, ..ok }),
        ("carrying", Facts { carrying: true, ..ok }),
        ("a life of 19.9 s", Facts { life_ms: 19_999, ..ok }),
        ("a match of 119.9 s", Facts { match_ms: 119_999, ..ok }),
        ("5 tickets", Facts { tickets: Some(5), ..ok }),
        ("its side's dead stay down", Facts { comes_back: false, ..ok }),
        ("the last one 179.9 s ago", Facts { since_last_ms: Some(179_999), ..ok }),
        ("two a minute already", Facts { team_last_minute: 2, ..ok }),
    ];
    for (what, facts) in &stops {
        assert!(!sends(SelfKill::Ready, facts), "{what}");
    }
    for (what, facts) in [
        ("60 s", hopeless(40_000)),
        ("an enemy 15 s ago", Facts { quiet_ms: 15_000, ..ok }),
        ("a life of 20 s", Facts { life_ms: 20_000, ..ok }),
        ("a match of 120 s", Facts { match_ms: 120_000, ..ok }),
        ("6 tickets", Facts { tickets: Some(6), ..ok }),
        ("the last one 180 s ago", Facts { since_last_ms: Some(180_000), ..ok }),
        ("one a minute", Facts { team_last_minute: 1, ..ok }),
    ] {
        assert!(sends(SelfKill::Ready, &facts), "{what}");
    }
    // The setting at 0 is never.
    let off = UnstickTuning { suicide_after_ms: None, ..rule() };
    assert_eq!(self_kill_step(SelfKill::Ready, &ok, &off), (SelfKill::Ready, None));
    // [self-kill facts] The log names the rule that stopped each one, and none where all let it.
    let named = [
        SelfKillRefusal::NotHopeless,
        SelfKillRefusal::HopelessShort,
        SelfKillRefusal::Fight,
        SelfKillRefusal::Carrying,
        SelfKillRefusal::LifeYoung,
        SelfKillRefusal::MatchYoung,
        SelfKillRefusal::Tickets,
        SelfKillRefusal::NoReturn,
        SelfKillRefusal::BotGap,
        SelfKillRefusal::TeamCap,
    ];
    for ((what, facts), refusal) in stops.iter().zip(named) {
        assert_eq!(facts.refusal(&rule(), false), Some(refusal), "{what}");
    }
    assert_eq!(ok.refusal(&rule(), false), None);
    assert_eq!(ok.refusal(&off, false), Some(SelfKillRefusal::Off));
    // A second try is not held back by the caps.
    assert_eq!(Facts { team_last_minute: 2, ..ok }.refusal(&rule(), true), None);
}

/// [self-kill facts] Each GiveUp is told once, with the spot the ladder reads there: its first catch, its count, and the
/// mark a fall or a failed jump or drop leaves (a marked spot's ladder counts its catches after the last mark only). [NV1]
/// The first GiveUp is the fourth catch (BackOff, Sidestep, Hop before it).
#[test]
fn each_give_up_is_told_once_with_its_spot() {
    let mut stuck = Stuck::default();
    let spot = Vec3::new(10.0, 0.0, 10.0);
    let t0 = 10_000;
    for k in 0..4 {
        let at = t0 + k * 3_000;
        assert_eq!(walk(&mut stuck, at, spot, None), None);
        assert!(walk(&mut stuck, at + 1_600, spot, None).is_some());
        assert_eq!(stuck.take_give_up(), (k == 3).then_some((at + 1_600, spot)), "stuck {} times", k + 1);
        assert_eq!(stuck.take_give_up(), None, "told once");
    }
    assert_eq!(stuck.spot_at(spot), Some(SpotWord { first: t0 + 1_600, times: 4, mark: Mark::Unmarked }));
    stuck.fell(t0 + 12_000, spot);
    assert_eq!(stuck.spot_at(spot).map(|s| s.mark), Some(Mark::Marked(None)));
    assert_eq!(stuck.spot_at(Vec3::new(30.0, 0.0, 10.0)), None);
}

/// [A302] Enemies sensed all round keep a hopeless bot alive only so long: hopeless 60 + 30 s, with no hit to it in 5 s, the
/// quiet rule is waived (Cologne 0x151faf3d, player 6: pinned 135 s, a heard or told enemy every few seconds). A hit
/// lately still stops it, and every other rule holds; off, the quiet rule always does.
#[test]
fn a_long_hopeless_bot_is_not_kept_alive_by_the_noise_around_it() {
    // Sensed 2 s ago, hit never; hopeless since `since`, now 100 s.
    let loud = |since, hit_quiet_ms| Facts {
        hopeless: Some(Hopeless { since, why: HopelessWhy::Ladder(Vec3::new(38.4, 33.7, 28.2)) }),
        quiet_ms: 2_000,
        hit_quiet_ms,
        ..facts()
    };
    assert!(!sends(SelfKill::Ready, &loud(10_001, u32::MAX)), "89.9 s hopeless: the quiet rule holds");
    assert!(sends(SelfKill::Ready, &loud(10_000, u32::MAX)), "90 s hopeless, no hit: waived");
    assert!(!sends(SelfKill::Ready, &loud(10_000, 4_999)), "a hit 4.9 s ago: a fight");
    assert!(sends(SelfKill::Ready, &loud(10_000, 5_000)), "a hit 5 s ago");
    assert!(!sends(SelfKill::Ready, &Facts { carrying: true, ..loud(10_000, u32::MAX) }), "the other rules hold");
    let off = UnstickTuning { suicide_loud: None, ..rule() };
    assert_eq!(self_kill_step(SelfKill::Ready, &loud(0, u32::MAX), &off), (SelfKill::Ready, None), "off: never while loud");
}

/// After the bit the world has 4 s to show the body dead; if it does not,
/// the bit goes once more (the caps are not counted twice), and then the
/// bot is barred for the life. A fight or a battery since the first try
/// gives the second up: it may ask again later.
#[test]
fn the_bit_is_sent_again_once_and_then_the_bot_is_barred() {
    let rule = rule();
    let sent = SelfKill::Sent { at: 100_000, tries: 1 };
    let at = |now| Facts { now, since_last_ms: Some(now - 100_000), team_last_minute: 2, ..facts() };
    assert_eq!(self_kill_step(sent, &at(103_999), &rule), (sent, None), "the world is not due");
    assert_eq!(
        self_kill_step(sent, &at(104_000), &rule),
        (SelfKill::Sent { at: 104_000, tries: 2 }, Some(SelfKillAct::Send { again: true }))
    );
    let second = SelfKill::Sent { at: 104_000, tries: 2 };
    assert_eq!(self_kill_step(second, &at(107_999), &rule), (second, None));
    assert_eq!(self_kill_step(second, &at(108_000), &rule), (SelfKill::Barred, None));
    assert_eq!(self_kill_step(SelfKill::Barred, &at(900_000), &rule), (SelfKill::Barred, None));
    // An enemy came in view meanwhile: no second try.
    let fight = Facts { quiet_ms: 1_000, ..at(104_000) };
    assert_eq!(self_kill_step(sent, &fight, &rule), (SelfKill::Ready, None));
    let carrying = Facts { carrying: true, ..at(104_000) };
    assert_eq!(self_kill_step(sent, &carrying, &rule), (SelfKill::Ready, None));
}

#[test]
fn walk_passed_rejects_stationary_jitter_backward_and_accepts_real_crossings() {
    let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
    let triangles = [
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
    ];
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
    let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
    let (b, _) = grid
        .links(a)
        .find(|&(to, k)| k == mapdata::LinkKind::Walk && grid.position(to).x > grid.position(a).x + 0.1)
        .expect("east walk link");
    let (p, q) = (grid.position(a), grid.position(b));
    let make_stuck = || {
        let mut st = Stuck::default();
        st.share_dead_walks(vec![(a, b)], 0);
        st
    };

    // 1. 0.000 m stationary at `p`: must NOT reopen.
    let mut st = make_stuck();
    assert_eq!(st.walk_passed(&grid, u32::MAX, p, p), 0, "stationary must not reopen");
    assert!(st.tell_made_links().is_empty());

    // 2. < 0.25 m jitter around `p`: must NOT reopen.
    let mut st = make_stuck();
    assert_eq!(st.walk_passed(&grid, u32::MAX, p, p + Vec3::new(0.20, 0.0, 0.0)), 0, "< 0.25 m jitter must not reopen");

    // 3. Backward motion `q -> p`: must NOT reopen.
    let mut st = make_stuck();
    assert_eq!(st.walk_passed(&grid, u32::MAX, q + Vec3::new(0.5, 0.0, 0.0), p - Vec3::new(0.5, 0.0, 0.0)), 0, "backward motion must not reopen");

    // 4. Normal 4.0 m 1-second crossing across the 0.5 m walk step: MUST reopen!
    let mut st = make_stuck();
    assert_eq!(
        st.walk_passed(&grid, u32::MAX, p - Vec3::new(1.0, 0.0, 0.0), p + Vec3::new(3.0, 0.0, 0.0)),
        1,
        "4.0 m 1 s crossing must reopen"
    );
    assert_eq!(st.tell_made_links().len(), 1);

    // 5. Slow 0.5 m crossing ending right at `q`: MUST reopen!
    let mut st = make_stuck();
    assert_eq!(st.walk_passed(&grid, u32::MAX, p, q), 1, "slow p -> q crossing must reopen");

    // [held link] A match's dead walk shared at 5,000 ms (and again at 6,000 ms: the first time stays) that this body failed
    // itself at 5,500 ms (a fast fail): only a way from a world after the later of the two reopens it. One it never failed (a
    // mate's crossing straddling the sharing) is reopened by any way across.
    let mut st = Stuck::default();
    st.share_dead_walks(vec![(a, b)], 5_000);
    st.held_walk(5_500, p, &[(a, b)]);
    st.share_dead_walks(vec![(a, b)], 6_000);
    assert_eq!(st.walk_passed(&grid, 4_900, p, q), 0, "seen before it was shared");
    assert_eq!(st.walk_passed(&grid, 5_200, p, q), 0, "seen after the sharing, before its own failure");
    assert_eq!(st.walk_passed(&grid, 5_500, p, q), 1, "seen since both: its own shut and the match's, one step");
    let mut mate = Stuck::default();
    mate.share_dead_walks(vec![(a, b)], 5_000);
    assert_eq!(mate.walk_passed(&grid, 4_900, p, q), 1, "never failed by this body: any way across");

    // [held link] A way along the step's face (across its line, a few cm toward it) passing near its middle does not cross it.
    let mut st = make_stuck();
    let mid = (p + q) * 0.5;
    let (side_a, side_b) = (mid + Vec3::new(-0.02, 0.0, 0.33), mid + Vec3::new(0.02, 0.0, 1.2));
    assert_eq!(st.walk_passed(&grid, u32::MAX, side_a, side_b), 0, "a walk along the face");

    // [held link] A body held short of the landing (a post a cell on) crossed the step's middle, not the step.
    let mut st = make_stuck();
    let short = p + (q - p) * 0.8;
    assert_eq!(st.walk_passed(&grid, u32::MAX, p - Vec3::new(1.0, 0.0, 0.0), short), 0, "held short of the landing");
    // [held link] Nor a way that ends just past the landing along the step but 0.12 m to its side.
    let mut st = make_stuck();
    let side = Vec3::new(0.0, 0.0, 0.12);
    assert_eq!(st.walk_passed(&grid, u32::MAX, p - Vec3::new(0.3, 0.0, 0.0) + side, q + Vec3::new(0.05, 0.0, 0.0) + side), 0, "beside the landing");
}

/// [slid step] A body before the walk step `a` -> `b` of a flat field, sliding to and fro 0.3 m on its near side while its keys mean 4.5 m.
struct Slope {
    grid: mapdata::WalkGrid,
    from: Waypoint,
    next: Waypoint,
    /// The way over the step, a metre of it.
    way: Vec3,
}

impl Slope {
    fn new() -> Self {
        let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
        let (o, x, z, xz) = (Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 10.0), Vec3::new(10.0, 0.0, 10.0));
        let grid = mapdata::WalkGrid::build(&[tri(o, x, xz), tri(o, xz, z)], [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
        let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("a floor");
        let (b, _) = grid.links(a).find(|&(_, kind)| kind == mapdata::LinkKind::Walk).expect("a walk");
        let point = |node| Waypoint { at: grid.position(node), node, jump: None, low: false };
        let (from, next) = (point(a), point(b));
        let way = (next.at - from.at) * (1.0 / next.at.distance_xz(from.at));
        Self { grid, from, next, way }
    }

    /// Worlds each 2 s from `start` on, the ladder catching the body `catches` times: the give-ups that shut the step, by their catch.
    fn slides(&self, stuck: &mut Stuck, rule: &UnstickTuning, start: u32, catches: u32) -> Vec<u32> {
        let (mut caught, mut shut) = (0, Vec::new());
        for k in 0.. {
            if caught == catches {
                break;
            }
            let (time, feet) = (start + 2_000 * k, self.from.at - self.way * if k % 2 == 0 { 0.0 } else { 0.3 });
            stuck.seen(time, feet);
            let Some((recovery, by_keys)) = stuck.walking_in(time, feet, Some(4.5), None, key::FORWARD, rule) else {
                continue;
            };
            caught += 1;
            assert!(!by_keys, "the reckoned watch catches it");
            let yaw = super::super::kin::yaw_of([self.way.x, self.way.z]);
            stuck.caught_before(time, feet, self.next.node);
            let held = stuck.held_at_step(time, feet, self.next.node, by_keys);
            if recovery == Recovery::GiveUp && stuck.shut_walk_on_give_up(time, &self.grid, feet, self.from, self.next, held, None, None, Some(yaw)) {
                shut.push(caught);
            }
        }
        shut
    }
}

/// [slid step] A body that slides to and fro before a step it does not make: its give-ups from the fifth catch on shut the step to it, for the
/// match, until a world shows it across.
#[test]
fn a_body_that_slides_before_a_step_shuts_it_once_the_spot_is_hopeless() {
    let slope = Slope::new();
    let step = (slope.from.node, slope.next.node);
    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let mut stuck = Stuck::default();
    assert_eq!(slope.slides(&mut stuck, &rule, 10_000, 4), Vec::<u32>::new(), "four catches: the fast ways out come first");
    assert!(stuck.shut_walks(30_000).is_none());
    let mut stuck = Stuck::default();
    assert_eq!(slope.slides(&mut stuck, &rule, 10_000, 5), vec![5]);
    assert_eq!(stuck.take_own_failed(), vec![step]);
    assert!(stuck.shut_walks(3_600_000).is_some_and(|walks| walks.shut_walk_is(step.0, step.1)), "for the match");
    let (p, q) = (slope.from.at, slope.next.at);
    assert_eq!(stuck.walk_passed(&slope.grid, 60_000, p - (q - p), q + (q - p)), 1, "seen across it: open again");
    assert!(stuck.shut_walks(61_000).is_none());
}

/// [slid step] A fall off the spot starts its catches anew, those before a step too: two before it and one after are not three.
#[test]
fn a_fall_starts_the_catches_before_a_step_anew() {
    let slope = Slope::new();
    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let mut stuck = Stuck::default();
    assert_eq!(slope.slides(&mut stuck, &rule, 10_000, 4), Vec::<u32>::new());
    stuck.fell(26_000, slope.from.at);
    let caught = stuck.spots.iter().map(|spot| spot.before.len()).sum::<usize>();
    assert_eq!(caught, 0);
    assert_eq!(slope.slides(&mut stuck, &rule, 28_000, 5), vec![5], "the fifth catch after the fall");
}

/// [slid step] With the route's next point floors on (a pulled leg) the steps blamed are those round the feet, and a body that slides may stand
/// short of the face: it blames none. Standing still at it does, as before.
#[test]
fn a_body_that_slides_blames_no_step_of_a_pulled_leg() {
    let near = Slope::new();
    let node = near.grid.locate(near.next.at + near.way * 1.5, 0.5).expect("a floor");
    let far = Slope { next: Waypoint { at: near.grid.position(node), node, jump: None, low: false }, ..near };
    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let mut stuck = Stuck::default();
    assert_eq!(far.slides(&mut stuck, &rule, 10_000, 12), Vec::<u32>::new());
    assert!(stuck.take_own_failed().is_empty() && stuck.tell_failed_links().is_empty() && stuck.shut_walks(60_000).is_none());
    let yaw = Some(super::super::kin::yaw_of([far.way.x, far.way.z]));
    stuck.shut_walk_on_give_up(60_000, &far.grid, far.from.at, far.from, far.next, Some(HeldBy::Keys), None, None, yaw);
    assert!(!stuck.tell_failed_links().is_empty());
}

/// [slid step] Level 1's step in small: a straight leg over a step 0.6 m up, its ends more than a floor off it. The body slides at the foot: of
/// that leg the one step is shut that climbs over it, none of the level ones before it.
#[test]
fn a_body_that_slides_under_a_pulled_leg_shuts_the_step_that_climbs() {
    let (grid, _) = super::super::path::lane_step_route(false);
    let point = |x: f32, y: f32| {
        let node = grid.locate(Vec3::new(x, y, 5.125), 0.05).expect("a floor");
        Waypoint { at: grid.position(node), node, jump: None, low: false }
    };
    let (from, next) = (point(9.375, 0.0), point(10.875, 0.6));
    assert!(super::super::path::straight(&grid, from.node, next.node), "one leg");
    assert!(grid.links(from.node).all(|(to, _)| to != next.node), "no link of its own");
    let way = (next.at - from.at) * (1.0 / next.at.distance_xz(from.at));
    let slope = Slope { grid, from, next, way: Vec3::new(way.x, 0.0, way.z) };
    let (foot, top) = super::super::drive::climb_over(&slope.grid, from.node, next.node, from.at).expect("the step");
    assert!(slope.grid.position(foot).y < 0.3 && slope.grid.position(top).y > 0.3);
    assert!(slope.grid.links(foot).any(|(to, kind)| to == top && kind == mapdata::LinkKind::Walk));

    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let mut stuck = Stuck::default();
    slope.slides(&mut stuck, &rule, 10_000, 4);
    assert!(stuck.take_own_failed().is_empty(), "four catches: the fast ways out come first");
    let mut stuck = Stuck::default();
    slope.slides(&mut stuck, &rule, 10_000, 5);
    assert_eq!(stuck.take_own_failed(), vec![(foot, top)]);
    assert_eq!(stuck.tell_failed_links().len(), 1);
    assert!(stuck.shut_walks(3_600_000).is_some_and(|walks| walks.shut_walk_is(foot, top)), "for the match");
}

/// [slid step] A leg that climbs nowhere over the body, or only far from it, says nothing of what holds it.
#[test]
fn a_climb_far_from_the_body_is_not_blamed() {
    let (grid, _) = super::super::path::lane_step_route(false);
    let floor = |x: f32, y: f32| grid.locate(Vec3::new(x, y, 5.125), 0.05).expect("a floor");
    let (near, far, top) = (floor(8.625, 0.0), floor(3.125, 0.0), floor(10.875, 0.6));
    let climb = super::super::drive::climb_over;
    assert!(climb(&grid, near, top, grid.position(near)).is_some());
    assert_eq!(climb(&grid, far, near, grid.position(far)), None, "level");
    assert_eq!(climb(&grid, near, top, grid.position(top)), None, "the body is up");
    assert_eq!(climb(&grid, near, top, grid.position(near) - Vec3::new(0.0, 0.5, 0.0)), None, "the leg starts over it");
    assert_eq!(climb(&grid, near, top, Vec3::new(10.625, 0.0, 5.125)), None, "over the step, at the foot of what is past it");
    assert_eq!(climb(&grid, near, near, grid.position(near)), None, "no length");
    let point = |node| Waypoint { at: grid.position(node), node, jump: None, low: false };
    let (from, next) = (point(far), point(top));
    let yaw = Some(super::super::kin::yaw_of([1.0, 0.0]));
    let mut stuck = Stuck::default();
    stuck.shut_walk_on_give_up(10_000, &grid, from.at, from, next, Some(HeldBy::Slides), None, None, yaw);
    assert!(stuck.tell_failed_links().is_empty(), "6.75 m before the step");
    stuck.shut_walk_on_give_up(20_000, &grid, Vec3::new(9.2, 0.0, 5.125), from, next, Some(HeldBy::Slides), None, None, yaw);
    assert_eq!(stuck.tell_failed_links().len(), 1, "at its foot, the leg's start 6 m back");
}

/// [slid step] A slope gets over the feet too, a little with each step: the one that passes 0.3 m is no face, and is not blamed.
#[test]
fn a_slope_has_no_step_that_climbs_over_the_body() {
    let quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let (a, b, c, d) = (Vec3::new(x0, y0, 0.0), Vec3::new(x1, y1, 0.0), Vec3::new(x1, y1, 10.0), Vec3::new(x0, y0, 10.0));
        [[a, b, c], [a, c, d]].map(|v| mapdata::Triangle { v, walker: mapdata::WalkerBehaviour::BySlope })
    };
    let triangles = [quad(0.0, 0.0, 4.0, 0.0), quad(4.0, 0.0, 6.0, 1.0), quad(6.0, 1.0, 10.0, 1.0)].concat();
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.25, mapdata::Body::default());
    let floor = |x: f32, y: f32| grid.locate(Vec3::new(x, y, 5.125), 0.05).expect("a floor");
    let (foot, top) = (floor(3.625, 0.0), floor(6.375, 1.0));
    assert!(super::super::path::straight(&grid, foot, top) && grid.position(top).y - grid.position(foot).y > 0.9, "one leg up the slope");
    assert_eq!(super::super::drive::climb_over(&grid, foot, top, grid.position(foot)), None);
}

/// [slid step] A body that turns between three goals at one spot is caught before another step each time: none of them holds it, though the spot
/// is hopeless. The step it is caught before the third time does.
#[test]
fn a_step_caught_before_once_or_twice_is_not_shut() {
    let slope = Slope::new();
    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let steps: Vec<_> = slope.grid.links(slope.from.node).filter(|&(_, kind)| kind == mapdata::LinkKind::Walk).map(|(to, _)| to).take(3).collect();
    assert_eq!(steps.len(), 3);
    let (mut stuck, mut caught) = (Stuck::default(), 0);
    let held = (0..14).filter_map(|k| {
        let (time, feet) = (10_000 + 2_000 * k, slope.from.at - slope.way * if k % 2 == 0 { 0.0 } else { 0.3 });
        let (_, by_keys) = stuck.walking_in(time, feet, Some(4.5), None, key::FORWARD, &rule)?;
        let to = steps[caught % 3];
        caught += 1;
        stuck.caught_before(time, feet, to);
        Some(stuck.held_at_step(time, feet, to, by_keys).is_some())
    });
    assert_eq!(held.collect::<Vec<bool>>(), [false, false, false, false, false, false, true]);
}

/// [slid step] A body that does get on shuts no step, however often it is caught before it: each time it got over, its next catches begin anew.
#[test]
fn a_body_that_gets_on_never_shuts_the_step_it_slid_before() {
    let slope = Slope::new();
    let rule = crate::v026g::bots::tuning::Tuning::all_off().unstick;
    let beyond = slope.next.at + slope.way * 3.0;
    let mut stuck = Stuck::default();
    for pass in 0..10 {
        let start = 10_000 + 60_000 * pass;
        assert_eq!(slope.slides(&mut stuck, &rule, start, 4), Vec::<u32>::new(), "pass {pass}");
        stuck.seen(start + 20_000, beyond);
        assert_eq!(stuck.walking_in(start + 20_000, beyond, Some(4.5), None, key::FORWARD, &rule), None);
    }
    assert!(stuck.shut_walks(600_000).is_none() && stuck.take_own_failed().is_empty() && stuck.tell_failed_links().is_empty());
}

#[test]
fn give_up_shuts_walk_leg_only_for_genuine_geometry_never_for_enemy_capsule() {
    let tri = |a, b, c| mapdata::Triangle { v: [a, b, c], walker: mapdata::WalkerBehaviour::BySlope };
    let triangles = [
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0)),
        tri(Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(0.0, 0.0, 10.0)),
    ];
    let grid = mapdata::WalkGrid::build(&triangles, [0.0, 0.0, 10.0, 10.0], 0.5, mapdata::Body::default());
    let a = grid.locate(Vec3::new(4.25, 0.0, 5.25), 0.5).expect("node a");
    let (b, _) = grid
        .links(a)
        .find(|&(_, k)| k == mapdata::LinkKind::Walk)
        .expect("walk link");
    let from = crate::v026g::bots::path::Waypoint { at: grid.position(a), node: a, jump: None, low: false };
    let next = crate::v026g::bots::path::Waypoint { at: grid.position(b), node: b, jump: None, low: false };
    let feet = from.at;
    let toward = |to: Vec3| Some(super::super::kin::yaw_of([to.x - feet.x, to.z - feet.z]));
    let enemy_beside = Some(crate::v026g::bots::view::Beside { place: 2, distance_m: 0.85, enemy: true });

    // Enemy capsule blocking: MUST NOT shut the walk leg.
    let mut st = Stuck::default();
    assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, Some(HeldBy::Keys), enemy_beside, None, toward(next.at)));
    assert!(st.shut_walks(10_000).is_none());
    assert!(st.tell_failed_links().is_empty());

    // Recent combat hit (< 2 s): MUST NOT shut the walk leg.
    assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, Some(HeldBy::Keys), None, Some(8_500), toward(next.at)));

    // Not held: MUST NOT shut.
    assert!(!st.shut_walk_on_give_up(10_000, &grid, feet, from, next, None, None, None, toward(next.at)));

    // [held link] A mate's capsule beside: shut for this body for the give-up's time, nothing counted.
    let mate_beside = Some(crate::v026g::bots::view::Beside { place: 3, distance_m: 0.85, enemy: false });
    let mut mate = Stuck::default();
    assert!(mate.shut_walk_on_give_up(10_000, &grid, feet, from, next, Some(HeldBy::Keys), mate_beside, None, toward(next.at)));
    assert!(mate.shut_walk_on_give_up(20_000, &grid, feet, from, next, Some(HeldBy::Keys), mate_beside, None, toward(next.at)));
    assert!(mate.tell_failed_links().is_empty(), "a give-up next to a body is not counted");
    assert!(mate.take_own_failed().is_empty());

    // [held link] Facing away from its next point (120 degrees off), or with no yaw: nothing counted.
    let mut away = Stuck::default();
    let off = toward(next.at).map(|yaw| yaw + 2.1);
    assert!(away.shut_walk_on_give_up(10_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, off));
    assert!(away.shut_walk_on_give_up(15_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, None));
    assert!(away.tell_failed_links().is_empty() && away.take_own_failed().is_empty(), "facing away: not counted");

    // Genuine geometry `by_keys` give-up with no body beside and hit quiet >= 2 s: shut locally and [held link] told to the
    // match as the leg's walk failed.
    assert!(st.shut_walk_on_give_up(10_000, &grid, feet, from, next, Some(HeldBy::Keys), None, Some(7_000), toward(next.at)));
    assert!(st.shut_walks(10_000).is_some());
    assert!(st.give_up_shut_walks(10_000).is_some());
    assert!(!st.has_reopenable_walks(10_000), "give-up walk shuts must not be marked reopenable");
    let told = st.tell_failed_links();
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].kind, told[0].take_off, told[0].landing), (super::super::dead_links::FailedKind::Walk, from.at, next.at));

    // A subsequent `held_walk` on the same GiveUp step does NOT downgrade GiveUp to HeldFast.
    assert!(st.held_walk(10_500, feet, &[(a, b)]).is_some());
    assert!(st.give_up_shut_walks(10_500).is_some());
    assert!(!st.has_reopenable_walks(10_500));

    // A `held_walk` on another step makes `has_reopenable_walks` true while keeping `(a, b)` in `give_up_shut_walks`.
    let other = (b, a);
    assert!(st.held_walk(10_500, feet, &[other]).is_some());
    assert!(st.has_reopenable_walks(10_500));
    assert!(st.give_up_shut_walks(10_500).is_some());

    // [held link] A second give-up alone at the step: shut to this body for the match, reopenable as a last resort; told to the
    // match again (the match counts it once a bot).
    assert!(st.shut_walk_on_give_up(30_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert_eq!(st.take_own_failed(), vec![(a, b)]);
    assert!(st.shut_walks(30_000 + 3_600_000).is_some_and(|w| w.shut_walk_is(a, b)), "for the match");
    assert!(st.has_reopenable_walks(30_000 + 3_600_000), "reopenable as a last resort");
    assert_eq!(st.tell_failed_links().len(), 1);
    // A way across it after its shut opens it, and its count starts again.
    let (p, q) = (grid.position(a), grid.position(b));
    let way = |d: f32| (p - (q - p) * d, q + (q - p) * d);
    let (w0, w1) = way(1.0);
    assert_eq!(st.walk_passed(&grid, 31_000, w0, w1), 1);
    assert!(st.shut_walks(32_000).is_none());
    assert!(st.shut_walk_on_give_up(40_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(st.take_own_failed().is_empty(), "one give-up since: not shut for the match");

    // [held link] A step the match knows a body walked (a human or a mate, `DeadLinks::made_walks`): its own match-long shut is
    // lifted, and its give-ups there are not counted. Give-ups more than `OWN_FAILS_KEPT_MS` apart do not add up.
    let mut taught = Stuck::default();
    assert!(taught.shut_walk_on_give_up(50_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(taught.shut_walk_on_give_up(55_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert_eq!(taught.take_own_failed(), vec![(a, b)]);
    taught.share_made_walks(vec![(a, b)]);
    assert!(taught.shut_walks(70_000).is_none(), "lifted");
    assert!(taught.shut_walk_on_give_up(80_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(taught.shut_walk_on_give_up(85_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(taught.take_own_failed().is_empty(), "made: not counted");
    let mut slow = Stuck::default();
    assert!(slow.shut_walk_on_give_up(100_000, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(slow.shut_walk_on_give_up(100_000 + OWN_FAILS_KEPT_MS + 1, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(slow.take_own_failed().is_empty(), "two give-ups a minute apart: not shut");

    // [held link] A pulled leg (its next point 2 m on, no grid link of its own): nothing shut for this body, the step it pushes
    // across toward the next point told to the match.
    let far_node = grid.locate(from.at + Vec3::new(2.0, 0.0, 0.0), 0.3).expect("a floor 2 m east");
    let far = crate::v026g::bots::path::Waypoint { at: grid.position(far_node), node: far_node, jump: None, low: false };
    let mut pulled = Stuck::default();
    assert!(!pulled.shut_walk_on_give_up(20_000, &grid, feet, from, far, Some(HeldBy::Keys), None, None, toward(far.at)), "no step of its own to shut");
    assert!(pulled.shut_walks(20_000).is_none());
    let told = pulled.tell_failed_links();
    assert!(!told.is_empty());
    assert!(told.iter().all(|t| t.landing.x > feet.x && (t.take_off - feet).length() <= grid.body().radius + 1e-3), "{told:?}");
    // [held link] A leg to its own floor (a trap's stand a step off): nothing counted, nothing shut.
    let mut own_floor = Stuck::default();
    assert!(!own_floor.shut_walk_on_give_up(20_000, &grid, feet, from, from, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert!(own_floor.tell_failed_links().is_empty() && own_floor.shut_walks(20_000).is_none());

    // [held link] A give-up at a spot the ladder holds hopeless (its fifth catch there) counts as both of this body's give-ups:
    // shut to it for the match at once; told to the match once.
    let rule = UnstickTuning::default();
    let mut hopeless = Stuck::default();
    let mut time = 100_000;
    for _ in 0..HOPELESS_TIMES {
        assert_eq!(walk_in(&mut hopeless, time, feet, &rule), None);
        time += 1_600;
        assert!(walk_in(&mut hopeless, time, feet, &rule).is_some(), "caught at {time}");
        hopeless.reset();
        time += 3_000;
    }
    let caught = time - 3_000;
    assert!(hopeless.hopeless_note(caught, feet).contains("hopeless (Ladder)"), "the fifth catch");
    assert!(hopeless.shut_walk_on_give_up(caught, &grid, feet, from, next, Some(HeldBy::Keys), None, None, toward(next.at)));
    assert_eq!(hopeless.take_own_failed(), vec![(a, b)], "shut to it at once");
    let told = hopeless.tell_failed_links();
    assert_eq!(told.len(), 1, "told once: {told:?}");
    let mut links = super::super::dead_links::DeadLinks::default();
    let dead_tuning = super::super::tuning::DeadLinksTuning::default();
    assert!(links.learn(caught, 0, &told, &dead_tuning).is_empty(), "one bot does not shut a walk for the match");
    assert!(links.learn(caught + 5_000, 0, &told, &dead_tuning).is_empty(), "not by telling it again");
    assert_eq!(links.learn(caught + 9_000, 1, &told, &dead_tuning).len(), 1, "a second bot does");
}

/// Vector Laboratory b5 (`608bc6fb`): an earlier `Unmarked` stuck catch (`873400`) followed later by a
/// nearby `failed_jump` (`910600`) must preserve the catch count/start time without inflating `Spot::times`
/// or erasing the spot back to `Mark::Marked(None)`.
#[test]
fn failed_jump_after_unmarked_catch_preserves_catch_and_reaches_hopeless() {
    let spot = Vec3::new(61.6, 20.7, -22.3);
    let take_off = Vec3::new(60.8, 20.8, -20.8);
    let landing = Vec3::new(61.5, 21.8, -18.8);
    let catch = |stuck: &mut Stuck, at: u32| {
        assert_eq!(walk(stuck, at, spot, None), None);
        walk(stuck, at + 1_600, spot, None).expect("caught")
    };

    let mut stuck = Stuck::default();
    assert_eq!(catch(&mut stuck, 871_800), Recovery::BackOff);
    stuck.failed_jump(910_600, take_off, Some(landing));

    let word = stuck.spot_at(spot).expect("spot exists");
    assert_eq!(word.times, 1, "failed_jump must not inflate Spot::times");
    assert_eq!(word.mark, Mark::Marked(Some(Caught { first: 873_400, times: 1 })));

    // Catch 2 gives Sidestep (not premature GiveUp) and increments Caught to 2.
    assert_eq!(catch(&mut stuck, 913_050), Recovery::Sidestep);
    for k in 2..HOPELESS_TIMES {
        let at = 913_050 + (k - 1) * 3_000;
        // [NV1] The third catch is the hop's step, the rest GiveUps.
        assert_eq!(catch(&mut stuck, at), if k == 2 { Recovery::Hop } else { Recovery::GiveUp });
        if k + 1 < HOPELESS_TIMES {
            assert_eq!(stuck.hopeless(at + 1_600, 0), None);
        } else {
            assert_eq!(
                stuck.hopeless(at + 1_600, 0),
                Some(Hopeless { since: 873_400, why: HopelessWhy::Ladder(spot) })
            );
        }
    }
}

/// Shutting ledge siblings immediately on `failed_jump` shuts parallel jumps on the same ledge for this bot
/// for `JUMP_SHUT_MS` (without poisoning `failed_links` or `spent`), while `last_resort` lifts `JumpSibling`
/// if no walk detour exists (keeping the spent jump itself shut).
#[test]
fn failed_jump_shuts_ledge_siblings_locally_with_last_resort_safety() {
    let mut stuck = Stuck::default();
    let take_off = Vec3::new(9.9, 0.0, 5.0);
    let landing = Vec3::new(10.4, 1.0, 5.0);
    let sib_a = super::super::dead_links::FailedLink {
        kind: FailedKind::Jump,
        take_off: Vec3::new(9.9, 0.0, 5.7),
        landing: Vec3::new(10.4, 1.0, 5.7),
    };
    let sib_b = super::super::dead_links::FailedLink {
        kind: FailedKind::Jump,
        take_off: Vec3::new(9.9, 0.0, 4.3),
        landing: Vec3::new(10.4, 1.0, 4.3),
    };
    stuck.failed_jump(10_000, take_off, Some(landing));
    stuck.shut_jump_siblings(10_000, &[sib_a, sib_b]);

    // Only the failed jump itself is reported to the match's DeadLinks (siblings are local to this bot).
    assert_eq!(stuck.tell_failed_links().len(), 1);
    let active: Vec<Shut> = stuck.shut_landings(10_500).collect();
    assert_eq!(active.len(), 3);
    assert!(active.iter().any(|s| s.kind == ShutKind::Jump && s.covers(landing)));
    assert!(active.iter().any(|s| s.kind == ShutKind::JumpSibling && s.covers(sib_a.landing)));
    assert!(active.iter().any(|s| s.kind == ShutKind::JumpSibling && s.covers(sib_b.landing)));

    // Last resort lifts `JumpSibling` so the bot is never trapped when no detour exists, while keeping spent `Jump` shut.
    assert!(!stuck.no_way_is_proof(10_500), "must run last_resort before proving no_way");
    let open = stuck.last_resort(&active).expect("last_resort must lift JumpSibling shuts");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].kind, ShutKind::Jump);
    assert!(open[0].covers(landing));

    // Expires after JUMP_SHUT_MS.
    assert!(stuck.shut_landings(10_000 + JUMP_SHUT_MS).next().is_none());
}
