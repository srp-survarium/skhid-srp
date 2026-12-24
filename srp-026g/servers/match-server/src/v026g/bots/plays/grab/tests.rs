//! Going for the artefact: whether, from where, and what a press leads to.

use std::sync::Arc;

use super::*;
use crate::v026g::bots::body::tests::{floor, wall_x};
use crate::v026g::bots::know::Source;
use crate::v026g::bots::objective::{LoneMode, Mode};
use crate::v026g::bots::plays::Go;
use crate::v026g::bots::plays::collect::UsePresses;
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::tactics::tests::{field_with_level, solo_points};

/// Where the artefact lies in these tests: dropped on the floor (`Params::dropped_at`).
const AT: Vec3 = Vec3::new(30.0, 0.13, 30.0);

fn lies(at: Vec3, returns_at: u32) -> ArtefactShown {
    ArtefactShown::Lying { at, returns_at, rule: LoneShown::rule_for_test() }
}

/// Catch the Artifact on the field: `artefact`, and by place the seconds `held`; the bot, 16 m from [`AT`], and a player it knows
/// nothing of.
fn catch(artefact: ArtefactShown, held: &[(usize, u32)]) -> Scenario {
    let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(artefact, held));
    s.bot(0, 0, Vec3::new(14.0, 0.0, 30.0));
    s.enemy(1, 1, Vec3::new(75.0, 0.0, 10.0), None);
    s.number(n::ON, 1.0);
    s
}

/// The score the play has for the bot, if it is offered.
fn score(s: &Scenario) -> Option<f32> {
    s.candidates(0).iter().find(|c| c.kind == PlayKind::Grab).map(|c| c.score.get())
}

#[test]
fn it_is_offered_while_the_artefact_lies_and_can_be_reached_in_time() {
    let mut s = catch(lies(AT, 360_000), &[]);
    assert!(score(&s).is_some());
    s.number(n::ON, 0.0);
    assert_eq!(score(&s), None, "the bench's switch");
    for artefact in [lies(AT, 301_000), ArtefactShown::NotYet, ArtefactShown::Carried { by: 1 }] {
        assert_eq!(score(&catch(artefact, &[])), None, "{artefact:?}");
    }
}

/// The nearer an enemy it knows of is to the artefact, the less the bot goes for it; with one there it is no objective any more.
/// One behind another on held time, or about to win, wants it more.
#[test]
fn its_worth_is_the_need_times_the_odds() {
    let alone = score(&catch(lies(AT, 360_000), &[])).unwrap();
    let with_enemy = |x: f32| {
        let mut s = catch(lies(AT, 360_000), &[]);
        s.enemy(1, 1, Vec3::new(x, 0.0, 30.0), Some(Source::Hud));
        score(&s).unwrap()
    };
    let (level, there) = (with_enemy(46.0), with_enemy(31.0));
    assert!((level / alone - 0.5).abs() < 0.01, "level: one time in two, {level} of {alone}");
    // `team::Bands`' floor: under it an objective competes with the roaming.
    assert!(there < 0.1, "{there}");
    let behind = score(&catch(lies(AT, 360_000), &[(1, 90)]));
    let near_the_goal = score(&catch(lies(AT, 360_000), &[(0, 170)]));
    assert!(behind > Some(alone) && near_the_goal > behind, "{alone} {behind:?} {near_the_goal:?}");
}

/// The take is the rule's own test with the level the view meets: at the reach's edge, behind a wall, past it.
#[test]
fn a_view_takes_by_the_rule() {
    let rule = LoneShown::rule_for_test();
    let takes = |tactics: &Tactics, eye: Vec3, to: Vec3| {
        let way = to - eye;
        view_takes(rule, &tactics.world.grid, eye, way * (1.0 / way.length()), AT)
    };
    let s = catch(ArtefactShown::NotYet, &[]);
    let eye = |away: f32| AT + Vec3::new(-away, 0.5, 0.0);
    assert!(takes(&s.tactics, eye(1.9), AT));
    assert!(!takes(&s.tactics, eye(2.4), AT), "out of the key's reach");
    assert!(!takes(&s.tactics, eye(1.0), AT + Vec3::new(0.0, 0.0, 0.8)), "the view passes it by");
    let walled = Tactics::new(field_with_level(&wall_x(29.5, 25.0, 35.0), |_| {}), 1.0);
    assert!(!takes(&walled, eye(1.5), AT), "a wall before it");
    // The game asks the walkers' level alone: a bush that stops bullets and sight is none of it.
    let field = Arc::try_unwrap(field_with_level(&[], |_| {})).ok().expect("a new world");
    let bush = mapdata::RayTree::build(&wall_x(29.5, 25.0, 35.0));
    let bushy = Tactics::new(mapdata::World::assemble(field.map, field.grid, bush.into()).into(), 1.0);
    assert!(!bushy.world.sight.visible(eye(1.5), AT) && takes(&bushy, eye(1.5), AT), "a bush before it");
}

/// With a margin the press waits: not at the reach's edge, nor with the view on the artefact's rim, where a body a little off its
/// reckoned place would miss.
#[test]
fn on_the_way_the_press_waits_for_a_margin() {
    let (rule, s) = (LoneShown::rule_for_test(), catch(ArtefactShown::NotYet, &[]));
    let takes = |away: f32, aim_off: f32, margin_m: f32| {
        let eye = AT + Vec3::new(-away, 0.5, 0.0);
        let way = AT + Vec3::new(0.0, 0.0, aim_off) - eye;
        view_takes_within(rule, &s.tactics.world.grid, eye, way * (1.0 / way.length()), AT, margin_m)
    };
    let edge = (0..100).map(|k| 1.5 + k as f32 * 0.01).take_while(|&away| takes(away, 0.0, 0.0)).last().expect("within reach");
    assert!(!takes(edge, 0.0, 0.2) && takes(edge - 0.25, 0.0, 0.2), "{edge}");
    assert!(takes(1.5, 0.25, 0.0) && !takes(1.5, 0.25, 0.2), "on its rim");
}

/// From every stand on open ground the rule takes it by the view on its middle, whatever other part would do; by a sure one a step
/// farther off too, the farthest are not sure. One right over it is a stand though a view goes no lower than to its rim. None for one that
/// lies too high.
#[test]
fn the_rule_takes_it_from_every_stand() {
    let s = catch(ArtefactShown::NotYet, &[]);
    let rule = LoneShown::rule_for_test();
    let all = stands(&s.tactics, rule, AT);
    let (lowest, mut over_it) = (Pitch::limits().0, 0);
    for stand in &all {
        let eye = still_eye(stand.feet, stand.crouch);
        let view = view_on(eye, stand.part);
        let takes = |back_m: f32| view_takes(rule, &s.tactics.world.grid, eye - view * back_m, view, AT);
        assert!(stand.part == AT && takes(0.0) && takes(AT_STAND_M) == stand.sure && view.y.asin() > lowest - 1e-3, "{stand:?}");
        over_it += u32::from((AT.y - eye.y).atan2(AT.distance_xz(eye)) < lowest);
    }
    assert!(over_it > 0);
    let away = |stand: &&Stand| (stand.feet.distance_xz(AT) * 1000.0) as u32;
    assert!(!all.iter().max_by_key(away).expect("open ground").sure && all.iter().filter(|stand| stand.sure).count() > all.len() / 2);
    assert!(stands(&s.tactics, rule, AT + Vec3::new(0.0, 5.0, 0.0)).is_empty());
}

/// On open ground the first stand is on the bot's side of it, standing. One that failed gives way to one elsewhere, those that are not sure
/// last. Once each had its turn each has another, and then there is none.
#[test]
fn a_stand_that_failed_waits_till_the_others_had_their_turn() {
    let s = catch(ArtefactShown::NotYet, &[]);
    let (cx, rule) = (s.cx(0), LoneShown::rule_for_test());
    let (mut failed, mut tried) = (Failed::default(), Vec::<Stand>::new());
    while let Some(next) = next_stand(&cx, rule, AT, &mut failed) {
        tried.push(next);
        failed.stands.push(next);
    }
    let (first, second) = tried.split_at(tried.len() / 2);
    assert!(first == second && first.len() > 3, "{tried:?}");
    assert!(!first[0].crouch && first[0].feet.x < AT.x && first.windows(2).all(|pair| pair[0].sure || !pair[1].sure), "{first:?}");
    assert!((0..first.len()).all(|k| !first[..k].iter().any(|other| other.is_by(&first[k]))), "{first:?}");
}

/// A box with its corners at `low` and `high`: its four sides and its top.
fn crate_of(low: Vec3, high: Vec3) -> Vec<mapdata::Triangle> {
    let top = floor(low.x, low.z, high.x, high.z, high.y);
    let side = |a: (f32, f32), b: (f32, f32)| {
        let at = |(x, z): (f32, f32), y: f32| Vec3::new(x, y, z);
        let (p, q, r, t) = (at(a, low.y), at(b, low.y), at(b, high.y), at(a, high.y));
        [[p, q, r], [p, r, t]].map(|v| mapdata::Triangle { v, walker: mapdata::WalkerBehaviour::BySlope })
    };
    let round = [(low.x, low.z), (high.x, low.z), (high.x, high.z), (low.x, high.z), (low.x, low.z)];
    top.into_iter().chain(round.windows(2).flat_map(|pair| side(pair[0], pair[1]))).collect()
}

/// On top of a narrow crate too high to jump onto the artefact is offered by the stands beside it, and those alone are tried; a stand the
/// drive proves no way to is left for another; shut from all of them it is not offered, and the play in hand ends.
#[test]
fn on_a_crate_it_is_taken_from_beside() {
    let (top, mut s) = (2.2, catch(ArtefactShown::NotYet, &[]));
    let on_top = Vec3::new(30.0, top + 0.13, 30.0);
    let solids = crate_of(Vec3::new(29.75, 0.0, 29.75), Vec3::new(30.25, top, 30.25));
    s.play_on(field_with_level(&solids, solo_points));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(lies(on_top, 360_000), &[]));
    let rule = LoneShown::rule_for_test();
    let beside: Vec<Stand> = open_stands(&s.cx(0), rule, on_top).collect();
    let first = next_stand(&s.cx(0), rule, on_top, &mut Failed::default()).expect("a stand beside it").feet;
    assert!(score(&s).is_some() && beside.iter().all(|stand| stand.feet.y < 0.1), "{beside:?}");
    let (target, mut rng) = (TargetRef::Point(on_top), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut goes = |s: &Scenario| match step(&mut state, target, &s.cx(0), &mut rng) {
        Step::Continue(Intent { go: Go::To { at, .. }, .. }) => Some(at),
        _ => None,
    };
    assert_eq!(goes(&s), Some(first));
    s.no_way_to = vec![(first, s.view.clock + 1_000)];
    let other = goes(&s).expect("another stand");
    assert!(s.cx(0).can_go(other), "{other:?}");
    s.no_way_to = beside.iter().map(|stand| (stand.feet, s.view.clock + 1_000)).collect();
    assert_eq!((score(&s), goes(&s)), (None, None));
}

/// It lies in a crate whose top is over its middle, so that no floor round it gives the middle: the bot looks at a part that shows.
#[test]
fn one_whose_middle_the_level_hides_is_taken_by_a_part_that_shows() {
    let (top, mut s) = (0.72, catch(ArtefactShown::NotYet, &[]));
    let (in_it, rule) = (Vec3::new(30.0, top - 0.27, 30.0), LoneShown::rule_for_test());
    let nobody_on_it = |face| mapdata::Triangle { walker: mapdata::WalkerBehaviour::DontWalk, ..face };
    let solids: Vec<_> = crate_of(Vec3::new(29.65, 0.0, 29.65), Vec3::new(30.35, top, 30.35)).into_iter().map(nobody_on_it).collect();
    s.play_on(field_with_level(&solids, solo_points));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(lies(in_it, 360_000), &[]));
    s.view.places[0].feet = Vec3::new(27.0, 0.0, 30.0);
    let all = stands(&s.tactics, rule, in_it);
    for stand in &all {
        let eye = still_eye(stand.feet, stand.crouch);
        let takes = |to: Vec3| view_takes(rule, &s.tactics.world.grid, eye, view_on(eye, to), in_it);
        assert!(takes(stand.part) && !takes(in_it), "{stand:?}");
    }
    assert!(!all.is_empty());
    let mut state = start(TargetRef::Point(in_it), &s.cx(0), &mut Rng::new(5));
    let State::Take { stand: Some(stand), .. } = state.clone() else { panic!("{state:?}") };
    let did = step(&mut state, TargetRef::Point(in_it), &s.cx(0), &mut Rng::new(5));
    assert!(matches!(did, Step::Continue(Intent { look: Look::Use(part), .. }) if part == stand.part), "{did:?} {stand:?}");
}

/// In a zone that is on all match it is gone for at a price the bot bears, the walk in and out with no stay there: not where the zone takes
/// too much, nor by one hurt too much for it. The walk in is the play's own choice; the bot in there goes on while its way out leaves it
/// enough.
#[test]
fn through_a_zone_on_all_match_it_is_gone_for_at_a_price() {
    use mapdata::{Damage, Rotation, Shape, ShapeKind, Zone, ZoneKind};
    let in_zone = |max_hit: f32, health: f32, feet: Vec3| {
        let mut s = catch(lies(AT, 360_000), &[]);
        s.play_on(crate::v026g::bots::tactics::tests::field_with(|map| {
            solo_points(map);
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "gas".into(),
                team: -1,
                position: AT,
                protection: None,
                damage_type: "toxic".into(),
                damage: Some(Damage { max_hit, interval_ms: 1_000, parts: 2, ..Damage::default() }),
                shapes: vec![Shape { kind: ShapeKind::Sphere, center: AT, rotation: Rotation::IDENTITY, half: Vec3::new(4.0, 4.0, 4.0) }],
            });
        }));
        s.bot(0, 0, feet).health = health;
        s
    };
    let (outside, inside) = (Vec3::new(14.0, 0.0, 30.0), Vec3::new(28.0, 0.0, 30.0));
    let harmless = 0.0;
    for (max_hit, health, feet, goes) in [
        (0.01, 1.0, outside, true),
        (0.01, 0.2, outside, false),
        (harmless, 0.2, outside, true),
        (1.0, 1.0, outside, false),
        (0.01, 0.2, inside, true),
        (0.01, 0.14, inside, false),
    ] {
        assert_eq!(score(&in_zone(max_hit, health, feet)).is_some(), goes, "a hit of {max_hit}, health {health}, at {feet:?}");
    }
    let s = in_zone(0.01, 1.0, outside);
    let mut state = start(TargetRef::Point(AT), &s.cx(0), &mut Rng::new(5));
    let did = step(&mut state, TargetRef::Point(AT), &s.cx(0), &mut Rng::new(5));
    assert!(matches!(did, Step::Continue(Intent { go: Go::To { at, .. }, zone_ok: true, .. }) if at.distance_xz(AT) < REACH), "{did:?}");
}

/// Shut from every stand, the log says whose search found no way to them: its own, or its crew's.
#[test]
fn a_shut_stand_names_whose_search_shut_it() {
    let mut s = catch(lies(AT, 360_000), &[]);
    let all = stands(&s.tactics, LoneShown::rule_for_test(), AT);
    s.no_way_to = all.iter().map(|stand| (stand.feet, s.view.clock + 1_000)).collect();
    let (n, none) = (all.len() as u32, ShutStands::default());
    for (by_crew, shut) in [(false, ShutStands { own_proof: n, ..none }), (true, ShutStands { crews_proof: n, ..none })] {
        s.no_ways_are_the_crews = by_crew;
        let cx = s.cx(0);
        let why = lying(&cx).and_then(|lying| offer(&cx, lying).err());
        assert_eq!(why, Some(Refusal::Shut(shut)));
        let said = format!("no way ever 0, no way by its own search {}, by its crew's {}, no route 0", shut.own_proof, shut.crews_proof);
        assert!(Refusal::Shut(shut).to_string().contains(&said), "{said}");
    }
}

/// In a zone that is on for a second in every 21 (the pulses at 295.75 and 316.95 s) the artefact is gone for whenever the zone is off as the
/// bot gets there, whatever it is now; and a search of another bot's that met it on keeps nobody away. Where no clock opens
/// a floor such a search counts.
#[test]
fn in_a_zone_that_goes_on_and_off_it_is_gone_for_between_the_pulses() {
    use crate::v026g::bots::anomalies::{Anomalies, tests::electra_map};
    let at = Vec3::new(20.0, 0.13, 20.0);
    let field = |zoned: bool| {
        let mut s = catch(lies(at, 360_000), &[]);
        s.play_on(crate::v026g::bots::tactics::tests::field_with(|map| {
            solo_points(map);
            if zoned {
                (map.zones, map.anomalies) = (electra_map().zones, electra_map().anomalies);
            }
        }));
        let cores = Anomalies::new(&s.tactics.world.map, 0x8000_0042);
        s.tactics.hazards.attach(cores);
        s
    };
    // Whether it is offered at `now`: without a search that found no way to its stands, and with one.
    let offered = |s: &mut Scenario, now: u32| {
        s.view.clock = now;
        s.tactics.hazards.advance(now);
        let found_none = stands(&s.tactics, LoneShown::rule_for_test(), at).iter().map(|stand| (stand.feet, now + 60_000)).collect();
        [Vec::new(), found_none].map(|proofs| {
            s.no_way_to = proofs;
            score(s).is_some()
        })
    };
    let mut pulsing = field(true);
    // It gets there 1.8 to 2.6 s from now, and the floor has to stay off for 4 s more. At 318 s the zone is on.
    for (now, off_then) in [(300_000, true), (313_000, false), (318_000, true)] {
        assert_eq!(offered(&mut pulsing, now), [off_then; 2], "{now}");
    }
    assert_eq!(offered(&mut field(false), 300_000), [true, false], "no zone: the search counts");
}

/// A stand is given up a moment after the bot is at it without a press, and sooner or later where it gets no nearer to it; not
/// while it walks up to it, nor far off.
#[test]
fn a_stand_is_given_up_without_headway() {
    let mut s = catch(lies(AT, 360_000), &[]);
    // By the metres left at each think, 500 ms apart: the thinks till it is given up.
    let mut thinks = |walk: &dyn Fn(usize) -> f32| {
        let mut headway = Headway::new(s.view.clock);
        (0..40).find(|&k| {
            s.view.clock += 500;
            headway.given_up(&s.cx(0), walk(k))
        })
    };
    let at_it = thinks(&|_| 0.2).expect("at the stand");
    let held_up = thinks(&|_| 2.0).expect("held up on the way");
    assert!((3..=5).contains(&at_it) && (10..=12).contains(&held_up), "{at_it} {held_up}");
    assert_eq!(thinks(&|_| 20.0), None);
    assert!(thinks(&|k| (4.0 - k as f32 * 0.4).max(0.2)).expect("then at it") > 9);
}

/// The way of a take: at a run to the stand with USE asked of the drive on the way; after the press away as the carrier goes,
/// without another press; a world that shows it lying there still sends it to the next stand; one that shows the bot with it ends
/// the play.
#[test]
fn after_a_press_it_goes_as_the_carrier_until_a_world_says() {
    let mut s = catch(lies(AT, 360_000), &[]);
    let (target, mut rng) = (TargetRef::Point(AT), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut go = |s: &Scenario| match step(&mut state, target, &s.cx(0), &mut rng) {
        Step::Continue(intent) => match intent.go {
            Go::To { at, .. } => (at, intent.use_on_meet, intent.look),
            Go::Stay => panic!("it never stands"),
        },
        end => panic!("{end:?}"),
    };
    let asked = Some(UseOn::Artefact { at: AT, rule: LoneShown::rule_for_test(), margin_m: 0.2 });
    let (stand, on_meet, look) = go(&s);
    assert!(stand.distance_xz(AT) < REACH && on_meet == asked && look == Look::Path);
    s.view.places[0].feet = Vec3::new(27.0, 0.0, 30.0);
    assert_eq!(go(&s).2, Look::Use(AT));
    // Pressed: no world since.
    let pressed = s.view.clock;
    s.use_pressed = Some(UsePresses { at: AT, first: pressed, last: pressed, count: 1 });
    let (away, on_meet, _) = go(&s);
    assert!(away.distance_xz(AT) > 10.0 && on_meet.is_none(), "{away:?}");
    s.use_pressed = None;
    s.view.clock += 400;
    assert_eq!(go(&s).1, None);
    // A world after the press shows it there still.
    s.view.clock += 1_000;
    s.view.world_time = pressed + 500;
    let (next, on_meet, _) = go(&s);
    assert!(on_meet == asked && next.distance_xz(AT) < REACH && next.distance_xz(stand) >= STANDS_APART_M, "{next:?}");
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(ArtefactShown::Carried { by: 0 }, &[]));
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done(_)));
}
