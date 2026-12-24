//! Going for the artefact: whether, from where, and what a press leads to.

use super::*;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::know::Source;
use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};
use crate::v026g::bots::plays::collect::UsePresses;
use crate::v026g::bots::plays::press::{STANDS_APART_M, stands_for, view_on};
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::plays::{Go, Intent, Look, Running, UseOn};
use crate::v026g::bots::tactics::tests::{field_with_level, solo_points};
use crate::v026g::bots::view::{HuntArtefact, LoneShown, RoundShown, Standing, still_eye};
use mapdata::{Damage, Rotation, Shape, ShapeKind, Zone, ZoneKind};

/// Where the artefact lies in these tests: dropped on the floor (`Params::dropped_at`).
const AT: Vec3 = Vec3::new(30.0, 0.13, 30.0);

fn lies(at: Vec3, until: u32) -> Option<ArtefactOnMap> {
    Some(ArtefactOnMap::Lying { at, until, take: TakeRule::for_test() })
}

/// Catch the Artifact on the field: `artefact`, and by place the seconds `held`; the bot, 16 m from [`AT`], and a player it knows
/// nothing of.
fn catch(artefact: Option<ArtefactOnMap>, held: &[(usize, u32)]) -> Scenario {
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
    for artefact in [lies(AT, 301_000), None, Some(ArtefactOnMap::Carried { by: 1 })] {
        assert_eq!(score(&catch(artefact, &[])), None, "{artefact:?}");
    }
}

/// Artifact Hunt on the field, whose bases stand at x 16 and x 64: the artefact at [`AT`], the bot where [`catch`] has it, `bots` of its team
/// alive with it, and a player it knows nothing of.
fn hunt(bots: usize) -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    s.bot(0, 0, Vec3::new(14.0, 0.0, 30.0));
    for mate in 1..bots {
        s.bot(mate, 0, Vec3::new(8.0, 0.0, 26.0 + mate as f32));
    }
    s.enemy(bots, 1, Vec3::new(75.0, 0.0, 10.0), None);
    shows(&mut s, lies(AT, 360_000).expect("it lies"));
    s
}

/// The hunt's maps show `artefact`.
fn shows(s: &mut Scenario, artefact: ArtefactOnMap) {
    let Some(RoundShown::Play { of, .. }) = s.view.hunt.as_mut().map(|hunt| &mut hunt.round) else { panic!("a round is played") };
    *of = HuntArtefact::OnMap(artefact);
}

/// A team sends for it as many as its jobs say by how many of its bots live, a slot each, and it is worth its whole to each; a player alone goes
/// by his need, with no slot.
#[test]
fn a_team_sends_so_many_for_it() {
    let slots = |s: &Scenario| -> Vec<Option<u32>> {
        s.candidates(0).iter().filter(|c| c.kind == PlayKind::Grab).map(|c| c.slot.map(|slot| slot.key)).collect()
    };
    let mut team = hunt(8);
    for (bots, want) in [(1, &[Some(0)][..]), (3, &[Some(0)]), (4, &[Some(0), Some(1)]), (8, &[Some(0), Some(1)])] {
        for place in 0..8 {
            team.view.places[place].alive = place < bots;
        }
        assert_eq!(slots(&team), want, "{bots} alive");
    }
    let alone = catch(lies(AT, 360_000), &[]);
    assert_eq!(slots(&alone), [None]);
    let (alone, sent) = (score(&alone).unwrap(), score(&team).unwrap());
    assert!((alone / sent - n::NEED_LEAST.default_value()).abs() < 0.01, "{alone} {sent}");
}

/// A team's taker stays at it for a second press, then goes home, asking for nothing, until a world says; one that shows it lying there still
/// sends him back.
#[test]
fn a_teams_taker_goes_home_after_the_press() {
    let mut s = hunt(4);
    s.view.places[0].feet = Vec3::new(29.0, 0.0, 30.0);
    let (target, mut rng) = (TargetRef::Point(AT), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    let mut goes = |s: &Scenario| match step(&mut state, target, &s.cx(0), &mut rng) {
        Step::Continue(Intent { go: Go::To { at, .. }, use_on_meet, .. }) => (at, use_on_meet.is_some()),
        other => panic!("{other:?}"),
    };
    assert!(goes(&s).1);
    let pressed = s.view.clock;
    s.use_pressed = Some(UsePresses { at: AT, first: pressed, last: pressed, count: 1 });
    let home = Vec3::new(16.0, 0.0, 30.0);
    let (at, asks) = goes(&s);
    assert!(at.distance_xz(AT) <= TakeRule::REACH_M && asks, "{at:?}");
    s.view.clock += PRESSES_MS;
    let (at, asks) = goes(&s);
    assert!(at.distance_xz(home) <= TakeRule::REACH_M && !asks, "{at:?}");
    s.use_pressed = None;
    s.view.clock += 1_400;
    s.view.world_time = pressed + 500;
    let (at, asks) = goes(&s);
    assert!(at.distance_xz(AT) <= TakeRule::REACH_M && asks, "{at:?}");
    shows(&mut s, ArtefactOnMap::Carried { by: 0 });
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done(_)));
}

/// A team's taker finishes a take that is a few metres off, and one he has pressed for until a world says, before another play has him. A
/// player alone does not, nor does one who is still on his way.
#[test]
fn a_teams_taker_finishes_the_take() {
    let mut s = hunt(4);
    let (target, slot, mut rng) = (TargetRef::Point(AT), Some(SlotKey { kind: PlayKind::Grab, key: 0 }), Rng::new(5));
    let mut running = Running::Grab(start(target, &s.cx(0), &mut rng));
    assert!(!running.finishing(target, slot, &s.cx(0)), "on his way");
    s.view.places[0].feet = Vec3::new(27.0, 0.0, 30.0);
    assert!(running.finishing(target, slot, &s.cx(0)));
    assert!(!running.finishing(target, None, &s.cx(0)), "a player alone");
    s.use_pressed = Some(UsePresses { at: AT, first: s.view.clock, last: s.view.clock, count: 1 });
    s.view.clock += PRESSES_MS;
    let Running::Grab(state) = &mut running else { panic!("{running:?}") };
    step(state, target, &s.cx(0), &mut rng);
    s.view.places[0].feet = Vec3::new(20.0, 0.0, 30.0);
    assert!(running.finishing(target, slot, &s.cx(0)), "pressed, and no world since");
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
    let (top, mut s) = (2.2, catch(None, &[]));
    let on_top = Vec3::new(30.0, top + 0.13, 30.0);
    let solids = crate_of(Vec3::new(29.75, 0.0, 29.75), Vec3::new(30.25, top, 30.25));
    s.play_on(field_with_level(&solids, solo_points));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(lies(on_top, 360_000), &[]));
    let press = PressFor::Take { at: on_top, rule: TakeRule::for_test() };
    let beside: Vec<Vec3> = stands_for(&s.tactics, press).iter().map(|stand| stand.feet).filter(|&feet| s.cx(0).can_go(feet)).collect();
    let first = Approach::begin(&s.cx(0), press).stand(&s.cx(0), press).expect("a stand beside it").feet;
    assert!(score(&s).is_some() && beside.iter().all(|feet| feet.y < 0.1), "{beside:?}");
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
    s.no_way_to = beside.iter().map(|&feet| (feet, s.view.clock + 1_000)).collect();
    assert_eq!((score(&s), goes(&s)), (None, None));
}

/// It lies in a crate whose top is over its middle, so that no floor round it gives the middle: the bot looks at a part that shows.
#[test]
fn one_whose_middle_the_level_hides_is_taken_by_a_part_that_shows() {
    let (top, mut s) = (0.72, catch(None, &[]));
    let in_it = Vec3::new(30.0, top - 0.27, 30.0);
    let press = PressFor::Take { at: in_it, rule: TakeRule::for_test() };
    let nobody_on_it = |face| mapdata::Triangle { walker: mapdata::WalkerBehaviour::DontWalk, ..face };
    let solids: Vec<_> = crate_of(Vec3::new(29.65, 0.0, 29.65), Vec3::new(30.35, top, 30.35)).into_iter().map(nobody_on_it).collect();
    s.play_on(field_with_level(&solids, solo_points));
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(lies(in_it, 360_000), &[]));
    s.view.places[0].feet = Vec3::new(27.0, 0.0, 30.0);
    let all = stands_for(&s.tactics, press);
    for stand in &all {
        let eye = still_eye(stand.feet, stand.crouch);
        let takes = |to: Vec3| press.done_by(&s.tactics.world.grid, eye, view_on(eye, to));
        assert!(takes(stand.part) && !takes(in_it), "{stand:?}");
    }
    assert!(!all.is_empty());
    let mut state = start(TargetRef::Point(in_it), &s.cx(0), &mut Rng::new(5));
    let did = step(&mut state, TargetRef::Point(in_it), &s.cx(0), &mut Rng::new(5));
    assert!(matches!(did, Step::Continue(Intent { look: Look::Use(part), .. }) if all.iter().any(|stand| stand.part == part)), "{did:?}");
}

/// The field with gas that is on all match, of `max_hit` a second for each of two parts, in a shape of `half` about `center`.
fn gas(kind: ShapeKind, center: Vec3, half: Vec3, max_hit: f32, more: impl FnOnce(&mut mapdata::MapData)) -> std::sync::Arc<mapdata::World> {
    crate::v026g::bots::tactics::tests::field_with(|map| {
        more(map);
        map.zones.push(Zone {
            kind: ZoneKind::Damage,
            name: "gas".into(),
            team: -1,
            position: center,
            protection: None,
            damage_type: "toxic".into(),
            damage: Some(Damage { max_hit, interval_ms: 1_000, parts: 2, ..Damage::default() }),
            shapes: vec![Shape { kind, center, rotation: Rotation::IDENTITY, half }],
        });
    })
}

/// Where it lies at the far edge of a wide zone the way in is short and the way home is not. A player alone, who brings it nowhere, goes by the
/// way in and out. A team's bot goes only if it bears the way home with it as well: one in full health does where one that is hurt does not,
/// and then that one is sent. Who has lost too much on his way there leaves it.
#[test]
fn a_team_sends_for_it_who_bears_the_way_home_through_the_zone() {
    // From x 20 to 32 across the whole field: the bots come from the one side, their base is on the other.
    let (center, half) = (Vec3::new(26.0, 0.0, 20.0), Vec3::new(6.0, 4.0, 20.0));
    let from = Vec3::new(36.0, 0.0, 30.0);
    let goes = |s: &Scenario, place: usize| s.candidates(place).iter().any(|c| c.kind == PlayKind::Grab);
    let alone = |max_hit: f32, health: f32| {
        let mut s = catch(lies(AT, 360_000), &[]);
        s.play_on(gas(ShapeKind::Box, center, half, max_hit, solo_points));
        s.bot(0, 0, from).health = health;
        s
    };
    let team = |max_hit: f32| {
        let mut s = hunt(4);
        s.play_on(gas(ShapeKind::Box, center, half, max_hit, |_| {}));
        s.bot(0, 0, from);
        s.bot(1, 0, from + Vec3::new(0.0, 0.0, 2.0)).health = 0.75;
        s
    };
    let hits: Vec<f32> = (1..20).map(|k| k as f32 * 0.01).collect();
    let ask = |&hit: &f32| {
        let team = team(hit);
        [goes(&alone(hit, 0.75), 0), goes(&team, 0), goes(&team, 1)]
    };
    let asked: Vec<[bool; 3]> = hits.iter().map(ask).collect();
    assert!(asked.iter().all(|[alone, _, hurt]| *alone || !hurt), "{asked:?}");
    let k = asked.iter().position(|asked| *asked == [true, true, false]).unwrap_or_else(|| panic!("{asked:?}"));
    // On his way there a man shot him.
    let mut s = team(hits[k]);
    let (target, mut rng) = (TargetRef::Point(AT), Rng::new(5));
    let mut state = start(target, &s.cx(0), &mut rng);
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Continue(_)));
    s.view.places[0].health = 0.75;
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Failed(_)));
}

/// For an artefact that no floor the bots walk to takes, here high over all of them, nobody is sent.
#[test]
fn nobody_is_sent_for_one_out_of_the_bots_reach() {
    let high = AT + Vec3::new(0.0, 8.0, 0.0);
    let mut s = hunt(4);
    let sent = |s: &Scenario| s.candidates(0).iter().any(|c| c.kind == PlayKind::Grab);
    for (artefact, goes) in [(lies(AT, 360_000), true), (lies(high, 360_000), false)] {
        let artefact = artefact.expect("it is on the maps");
        shows(&mut s, artefact);
        assert_eq!(sent(&s), goes, "{artefact:?}");
    }
}

/// Who let go of one with which he found no way home is not sent for it for a while.
#[test]
fn who_found_no_way_home_with_it_leaves_it_for_a_while() {
    let mut s = hunt(4);
    let home = s.cx(0).home_of(s.view.places[0].side).expect("ground at his base");
    let until = s.view.clock + 1_000;
    s.set_aside = vec![(PlayKind::Bring, TargetRef::Point(home), until)];
    assert_eq!(score(&s), None);
    s.view.clock = until;
    assert!(score(&s).is_some());
}

/// Where the plays offered to bot 0 lead it at their first step, each begun some times for what it draws.
fn leads(s: &mut Scenario) -> Vec<(PlayKind, Vec3)> {
    const DRAWS: u64 = 20;
    let mut goals = Vec::new();
    for offered in s.candidates(0) {
        (s.slot, s.current) = (offered.slot, Some((offered.kind, offered.target, s.view.clock)));
        for mut rng in (0..DRAWS).map(Rng::new) {
            let cx = s.cx(0);
            let mut running = super::super::start(offered.kind, offered.target, offered.slot, &cx, &mut rng);
            if let Step::Continue(Intent { go: Go::To { at, .. }, .. }) = super::super::step(&mut running, offered.target, &cx, &mut rng) {
                goals.push((offered.kind, at));
            }
        }
    }
    (s.slot, s.current) = (None, None);
    goals
}

/// The places of the built maps (`hunt_spots::tests::each_built_map`) that no floor of the bots' takes. While the artefact lies there a bot of
/// either side, at its spawn and on the walked floor nearest to it, is not sent for it, and no play leads it to a floor that nobody walks to.
/// Once an enemy has it there he is gone for as any carrier: he has a way home, and the bots posts on it, on floors they walk to. Prints how
/// many plays led where, and how many such places there were: with none it has shown nothing.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn real_places_out_of_reach() {
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::hunt_spots::tests::each_built_map;
    use crate::v026g::bots::path::goal_floor;
    use crate::v026g::bots::side::{Side, TEAMS};
    use crate::v026g::bots::view::PutRule;
    const NEAR_M: f32 = 8.0;
    const HIM: usize = 1;
    const MATES: std::ops::Range<usize> = 2..9;
    let (mut maps, mut places) = (0, 0);
    each_built_map(|map, rule, tactics| {
        maps += 1;
        let mut s = hunt_on(map, tactics.unwrap_or_else(|why| panic!("{}: {why}", map.project)));
        for (k, at) in rule.places().into_iter().enumerate() {
            if !stands_for(&s.tactics, PressFor::Take { at, rule }).is_empty() {
                continue;
            }
            places += 1;
            // By the floor the drive goes to for such a goal.
            let astray = |s: &Scenario, goals: &[(PlayKind, Vec3)]| -> Vec<(PlayKind, Vec3)> {
                let walked = |point| goal_floor(&s.tactics.world.grid, point).is_some_and(|node| s.tactics.walkable(node));
                goals.iter().copied().filter(|&(_, goal)| !walked(goal)).collect()
            };
            let grid = &s.tactics.world.grid;
            let up_there = grid.position(grid.locate(at, 1.5).expect("the floor it lies on"));
            let near = grid.floors_in([at.x - NEAR_M, at.z - NEAR_M, at.x + NEAR_M, at.z + NEAR_M]).filter(|&node| s.tactics.walkable(node));
            let below = near.map(|node| grid.position(node)).min_by(|a, b| a.distance_xz(at).total_cmp(&b.distance_xz(at))).expect("a walked floor");
            for team in TEAMS {
                s.side = Some(PutRule::side_of(team));
                let spawn = s.tactics.spawns.of_side(s.side).next().expect("a spawn point").position;
                for feet in [spawn, below] {
                    let name = format!("{} place {k}, side {}, from {feet:?}", map.project, team.index());
                    for mate in MATES {
                        s.bot(mate, team.index() as u8, spawn);
                    }
                    s.bot(0, team.index() as u8, feet);
                    s.enemy(HIM, team.other().index() as u8, up_there, None);
                    shows(&mut s, ArtefactOnMap::Lying { at, until: 900_000, take: rule });
                    let goals = leads(&mut s);
                    assert!(!goals.is_empty() && goals.iter().all(|(kind, _)| *kind != PlayKind::Grab), "{name}: {goals:?}");
                    let off = astray(&s, &goals);
                    assert!(off.is_empty(), "{name}, it lies there: {off:?}");

                    s.enemy(HIM, team.other().index() as u8, up_there, Some(Source::Hud));
                    s.view.places[HIM].carried = Carried::Artefact;
                    shows(&mut s, ArtefactOnMap::Carried { by: HIM });
                    let his_home = s.memo.home_of(&s.tactics, &s.view, Side::Team(team.other())).expect("his base");
                    let his_side = Some(PutRule::side_of(team.other()));
                    assert!(s.memo.lanes_home(&s.tactics, up_there, his_home, his_side).is_some(), "{name}: no way home for him");
                    let after = leads(&mut s);
                    let sent = after.iter().filter(|(kind, _)| *kind == PlayKind::Intercept).count();
                    let off = astray(&s, &after);
                    assert!(sent > 0 && off.is_empty(), "{name}, he has it there, {sent} sent at him: {off:?}");
                    println!("{name}: {} first steps while it lies there; {} once he has it, {sent} at him", goals.len(), after.len());
                    s.view.places[HIM].carried = Carried::Nothing;
                    s.memory = Default::default();
                }
            }
        }
    });
    println!("{places} places out of reach on {maps} maps");
}

/// A round of the hunt on the built map `map`, as its load leaves `tactics`.
fn hunt_on(map: &survarium::v026g::maps::MapMode, tactics: crate::v026g::bots::tactics::Tactics) -> Scenario {
    let mut s = hunt(1);
    s.tuning = Default::default();
    s.tactics = tactics;
    s.memo = Default::default();
    let numbers = crate::v026g::bots::view::HuntMap::of_map(map).expect("the mode's numbers");
    s.view.hunt.as_mut().expect("the hunt's field has its picture").map = numbers;
    s
}

/// What the offer costs the commanders at the places of the built maps that lie in zones on all match (`hunt_spots::tests::each_built_map`): the
/// artefact has just appeared, eight bots a side stand at their spawns, each in a kit of its own, and all are asked at each pass, as the polls
/// between give their budgets. Prints the longest pass, by the thread's time, and the longest of the polls between; what no budget holds: in how
/// many searches for a way into the zone the floors to start from were looked for in one poll, and the searches of the passes over the whole
/// map; what each question took of all of them, asked by itself in the offer's order; and what a bot that is sent takes to choose its stand.
#[test]
#[ignore = "a measurement; needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn real_places_in_zones_cost() {
    use crate::v026g::bots::cpu_time::thread;
    use crate::v026g::bots::hunt_spots::{bots_armours, tests::each_built_map};
    use crate::v026g::bots::path;
    use crate::v026g::bots::plays::{collect::WalkThrough, memo};
    use crate::v026g::bots::side::TEAMS;
    use crate::v026g::bots::view::PutRule;
    const BOTS: usize = 16;
    const PASSES: usize = 20;
    const POLLS_A_PASS: u32 = 5;
    const POLL_MS: u32 = 50;
    let (mut maps, mut places) = (0, 0);
    each_built_map(|map, rule, tactics| {
        maps += 1;
        let kits = bots_armours();
        let mut s = hunt_on(map, tactics.unwrap_or_else(|why| panic!("{}: {why}", map.project)));
        for (place, team) in (0..BOTS).map(|place| (place, TEAMS[place * TEAMS.len() / BOTS])) {
            let spawns: Vec<Vec3> = s.tactics.spawns.of_side(Some(PutRule::side_of(team))).map(|spawn| spawn.position).collect();
            s.bot(place, team.index() as u8, spawns[place % spawns.len()]);
        }
        let dressed = |s: &mut Scenario, place: usize| {
            s.side = Some(PutRule::side_of(TEAMS[place * TEAMS.len() / BOTS]));
            s.zone_armour = kits[place * kits.len() / BOTS].clone();
        };
        for (k, at) in rule.places().into_iter().enumerate() {
            let press = PressFor::Take { at, rule };
            let stands = stands_for(&s.tactics, press);
            if !stands.iter().any(|stand| stand.through_zones) {
                continue;
            }
            places += 1;
            shows(&mut s, ArtefactOnMap::Lying { at, until: 900_000, take: rule });
            // The stands and the ways home from them are the load's.
            for place in [0, BOTS - 1] {
                dressed(&mut s, place);
                let home = s.cx(place).home_of(s.view.places[place].side).expect("a home");
                stands.iter().for_each(|stand| drop(s.tactics.carrier_static_way(stand.feet, home, s.side, true)));
            }
            let ms = |since: std::time::Duration| thread().saturating_sub(since).as_secs_f32() * 1000.0;
            let begun = || memo::entry_steps_counts::take().1;
            // The longest of the polls to the next pass and the most searches begun in one, and those begun in the last, which the pass is in.
            let between = |s: &mut Scenario| {
                s.view.clock += POLLS_A_PASS * POLL_MS;
                (0..POLLS_A_PASS).fold((0.0f32, 0, 0), |(longest, most, _), _| {
                    let since = thread();
                    s.memo.new_poll(Some(&s.tactics), memo::ENTRY_POPS_A_POLL);
                    let (took, begun) = (ms(since), begun());
                    (longest.max(took), most.max(begun), begun)
                })
            };
            s.memo = Default::default();
            s.memo.press_stands(&s.tactics, press);
            begun();
            let before = path::searches();
            let (mut passes, mut offered, mut longest_poll, mut most_begun) = ([0.0f32; PASSES], 0, 0.0f32, 0);
            for pass in &mut passes {
                let (longest, most, last) = between(&mut s);
                longest_poll = longest_poll.max(longest);
                offered = 0;
                for place in 0..BOTS {
                    dressed(&mut s, place);
                    let (cx, mut out, since) = (s.cx(place), Vec::new(), thread());
                    candidates(&cx, &mut out);
                    *pass += ms(since);
                    offered += usize::from(!out.is_empty());
                }
                most_begun = most_begun.max(most).max(last + begun());
            }
            let (longest, most) = passes.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).expect("a pass");
            let (name, last) = (format!("{} place {k}, {} stands", map.project, stands.len()), passes[PASSES - 1]);
            println!("{name}: pass {longest} is the longest, {most:.1} ms, the last {last:.1}; offered to {offered} of {BOTS}");
            let (searched, spent_ms) = (path::searches().searches - before.searches, (path::searches().cpu_us - before.cpu_us) / 1000.0);
            println!("  the longest poll between {longest_poll:.1} ms; in one poll {most_begun} searches begun at most");
            println!("  {searched} searches over the whole map in all passes, {spent_ms:.1} ms");
            s.memo = Default::default();
            s.memo.press_stands(&s.tactics, press);
            let (mut asked, [mut far, mut walk, mut home, mut way, mut drive]) = (0, [0.0f32; 5]);
            for _ in 0..PASSES {
                between(&mut s);
                for place in 0..BOTS {
                    dressed(&mut s, place);
                    let cx = s.cx(place);
                    let timed = |part: &mut f32, ask: &dyn Fn() -> bool| {
                        let since = thread();
                        let answer = ask();
                        *part += ms(since);
                        answer
                    };
                    timed(&mut far, &|| cx.path_dist(at) * first(&cx, at) > 0.0);
                    for stand in &stands {
                        asked += 1;
                        if timed(&mut walk, &|| cx.walk_through(stand.feet) == WalkThrough::Borne)
                            && timed(&mut home, &|| cx.bears_carry_home(stand.feet, &mut None))
                            && timed(&mut way, &|| !cx.no_way_lately(stand.feet))
                            && timed(&mut drive, &|| !cx.search_refuses(stand.feet, true))
                        {
                            break;
                        }
                    }
                }
            }
            let parts = format!("how far {far:.1} ms, the walk in {walk:.1}, the way home {home:.1}, a proof {way:.1}, the drive's search {drive:.1}");
            println!("  {PASSES} passes, {asked} stands asked: {parts}");
            dressed(&mut s, 0);
            let (cx, since) = (s.cx(0), thread());
            begun();
            start(TargetRef::Point(at), &cx, &mut Rng::new(5));
            println!("  a stand chosen in {:.1} ms, {} searches begun", ms(since), begun());
        }
    });
    println!("{places} places in zones on {maps} maps");
}

/// The places of the built maps that lie in zones on all match (`hunt_spots::tests::each_built_map` says which maps, and by what variables), and
/// of the points in `SRP_HUNT_LIES` (`x,y,z`, `;`-joined: where a match's artefact lay) those that do. For each side from its spawn, in each of
/// the bots' kits: a man in full health goes where the map build's check says that he does. One who has four tenths of every pool goes there only
/// in a suit through which the zones take nothing, and after his medkit and his antitoxin wherever the man in full health does. Prints in how
/// many kits each goes, and for a kit that keeps the man in full health away the walk in to each stand.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps); run alone"]
fn real_places_in_zones() {
    use crate::v026g::bots::hunt_spots::{bots_armours, tests::each_built_map};
    use crate::v026g::bots::plays::collect::HealthyMan;
    use crate::v026g::bots::plays::heal::ITEMS;
    use crate::v026g::bots::pools::Pools;
    use crate::v026g::bots::side::TEAMS;
    use crate::v026g::bots::stock::Drug;
    use crate::v026g::bots::view::PutRule;
    const LEFT: f32 = 0.4;
    let full = Pools::FULL;
    let hurt = Pools { body: full.body * LEFT, head: full.head * LEFT, pain: full.pain * LEFT, infection: full.infection * LEFT, ..full };
    let mut mended = hurt;
    for item in ITEMS.iter().filter(|item| matches!(item.drug, Drug::Medkit | Drug::Antitoxin)) {
        item.treats.iter().chain(item.also).for_each(|&(pool, amount)| mended.add(pool, amount));
    }
    let lies = std::env::var("SRP_HUNT_LIES").unwrap_or_default();
    let lies = lies.split(';').filter(|point| !point.is_empty()).map(|point| {
        let axes: Vec<f32> = point.split(',').map(|axis| axis.trim().parse().expect("a number")).collect();
        let &[x, y, z] = &axes[..] else { panic!("{point}: not x,y,z") };
        Vec3::new(x, y, z)
    });
    let lies: Vec<Vec3> = lies.collect();
    let (mut maps, mut places) = (0, 0);
    each_built_map(|map, rule, tactics| {
        maps += 1;
        let kits = bots_armours();
        let mut s = hunt_on(map, tactics.unwrap_or_else(|why| panic!("{}: {why}", map.project)));
        for (k, at) in rule.places().into_iter().chain(lies.iter().copied()).enumerate() {
            let stands = stands_for(&s.tactics, PressFor::Take { at, rule });
            if !stands.iter().any(|stand| stand.through_zones) {
                continue;
            }
            places += 1;
            shows(&mut s, ArtefactOnMap::Lying { at, until: 900_000, take: rule });
            for team in TEAMS {
                s.side = Some(PutRule::side_of(team));
                let spawn = s.tactics.spawns.of_side(s.side).next().expect("a spawn point").position;
                let name = format!("{} place {k} at ({:.1}, {:.1}, {:.1}), side {}", map.project, at.x, at.y, at.z, team.index());
                let mut kits_of = [0; 3];
                for (n, kit) in kits.iter().enumerate() {
                    s.zone_armour = kit.clone();
                    let goes = [full, hurt, mended].map(|pools| {
                        s.pools = Some(pools);
                        s.bot(0, team.index() as u8, spawn).health = pools.body;
                        s.candidates(0).iter().any(|c| c.kind == PlayKind::Grab)
                    });
                    let home = s.cx(0).home_of(s.view.places[0].side).expect("a home");
                    let man = HealthyMan { armour: kit, tuning: &s.tuning, pace: s.cx(0).carrier_pace() };
                    let fetches = stands.iter().any(|stand| man.fetches(&s.memo, &s.tactics, stand.feet, home, s.side));
                    let unharmed = stands.iter().all(|stand| {
                        let floor = s.tactics.world.grid.locate(stand.feet, 0.1).expect("a floor's own place");
                        s.tactics.hazards.cost_per_s(floor, Some(kit)).most() == 0.0
                    });
                    assert_eq!(goes, [fetches, fetches && unharmed, fetches], "{name}, kit {n}: in full health, hurt, mended");
                    if !fetches {
                        let cx = s.cx(0);
                        let walk = |feet| cx.memo.crossing_ask(cx.tactics, feet, s.side, 0.0, Some(kit), cx.rules());
                        println!("{name}, kit {n} stays away: {:?}", stands.iter().map(|stand| walk(stand.feet)).collect::<Vec<_>>());
                    }
                    kits_of.iter_mut().zip(goes).for_each(|(count, goes)| *count += usize::from(goes));
                }
                let [healthy, hurt, mended] = kits_of;
                println!("{name}: goes in full health in {healthy} of {} kits, hurt in {hurt}, mended in {mended}", kits.len());
            }
        }
    });
    println!("{places} places in zones on {maps} maps");
}

/// Where one lay its whole minute on a built map (`hunt_spots::tests::each_built_map`), every floor that takes it at the edge of a zone on all
/// match: a man in full health is sent for it from either side's spawn, in most of the bots' kits. Prints in how many.
#[test]
#[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built maps), level_04's among them; run alone"]
fn real_one_at_the_edge_of_a_zone_is_gone_for() {
    use crate::v026g::bots::hunt_spots::{bots_armours, tests::each_built_map};
    use crate::v026g::bots::side::TEAMS;
    use crate::v026g::bots::view::PutRule;
    const LEVEL: &str = "level_04/";
    const LAY: Vec3 = Vec3::new(22.89, 2.27, 1.38);
    let mut looked = 0;
    each_built_map(|map, rule, tactics| {
        if !map.project.starts_with(LEVEL) {
            return;
        }
        looked += 1;
        let (kits, mut s) = (bots_armours(), hunt_on(map, tactics.unwrap_or_else(|why| panic!("{}: {why}", map.project))));
        let stands = stands_for(&s.tactics, PressFor::Take { at: LAY, rule });
        assert!(!stands.is_empty() && stands.iter().all(|stand| stand.through_zones), "{stands:?}");
        s.pools = Some(crate::v026g::bots::pools::Pools::FULL);
        shows(&mut s, ArtefactOnMap::Lying { at: LAY, until: 900_000, take: rule });
        for team in TEAMS {
            s.side = Some(PutRule::side_of(team));
            let spawn = s.tactics.spawns.of_side(s.side).next().expect("a spawn point").position;
            s.bot(0, team.index() as u8, spawn);
            let mut sent = 0;
            for kit in &kits {
                s.zone_armour = kit.clone();
                sent += usize::from(s.candidates(0).iter().any(|c| c.kind == PlayKind::Grab));
            }
            println!("{}, side {}: {} stands, sent in {sent} of {} kits", map.project, team.index(), stands.len(), kits.len());
            assert!(2 * sent > kits.len(), "side {}: sent in {sent} of {} kits", team.index(), kits.len());
        }
    });
    assert!(looked > 0, "no {LEVEL} among the built maps");
}

/// In a zone that is on all match it is gone for at a price the bot bears, the walk in and out with no stay there: not where the zone takes
/// too much, nor by one hurt too much for it. The walk in is the play's own choice; the bot in there goes on while its way out leaves it
/// enough.
#[test]
fn through_a_zone_on_all_match_it_is_gone_for_at_a_price() {
    let in_zone = |max_hit: f32, health: f32, feet: Vec3| {
        let mut s = catch(lies(AT, 360_000), &[]);
        s.play_on(gas(ShapeKind::Sphere, AT, Vec3::new(4.0, 4.0, 4.0), max_hit, solo_points));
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
    let s = in_zone(1.0, 1.0, outside);
    let cx = s.cx(0);
    let why = lying(&cx).and_then(|lying| offer(&cx, lying, need(&cx)).err()).expect("a refusal").to_string();
    assert!(why.contains("a walk through zones too dear") && !why.contains("too dear 0"), "{why}");
    let s = in_zone(0.01, 1.0, outside);
    let mut state = start(TargetRef::Point(AT), &s.cx(0), &mut Rng::new(5));
    let did = step(&mut state, TargetRef::Point(AT), &s.cx(0), &mut Rng::new(5));
    assert!(matches!(did, Step::Continue(Intent { go: Go::To { at, .. }, zone_ok: true, .. }) if at.distance_xz(AT) < TakeRule::REACH_M), "{did:?}");
}

/// However far a zone on all match reaches round it, it is gone for where the zone does no harm: with dry ground in reach of it, from the zone's
/// edge, and from deep inside.
#[test]
fn a_harmless_zone_of_any_width_round_it_keeps_nobody_away() {
    for tenths in (12..48).step_by(3) {
        let mut s = catch(lies(AT, 360_000), &[]);
        s.play_on(gas(ShapeKind::Sphere, AT, Vec3::new(1.0, 1.0, 1.0) * (tenths as f32 / 10.0), 0.0, solo_points));
        s.bot(0, 0, Vec3::new(14.0, 0.0, 30.0));
        assert!(score(&s).is_some(), "a zone of {tenths} dm round it");
    }
}

/// Shut from every stand, the log says whose search found no way to them: its own, or its crew's.
#[test]
fn a_shut_stand_names_whose_search_shut_it() {
    let mut s = catch(lies(AT, 360_000), &[]);
    let all = stands_for(&s.tactics, PressFor::Take { at: AT, rule: TakeRule::for_test() });
    s.no_way_to = all.iter().map(|stand| (stand.feet, s.view.clock + 1_000)).collect();
    for (by_crew, [own, crews]) in [(false, [all.len(), 0]), (true, [0, all.len()])] {
        s.no_ways_are_the_crews = by_crew;
        let cx = s.cx(0);
        let why = lying(&cx).and_then(|lying| offer(&cx, lying, need(&cx)).err()).expect("a refusal").to_string();
        let said = format!("no way ever 0, no way by its own search {own}, by its crew's {crews}, no route 0");
        assert!(why.contains(&said), "{why}, not {said}");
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
        let found_none = stands_for(&s.tactics, PressFor::Take { at, rule: TakeRule::for_test() }).iter().map(|stand| (stand.feet, now + 60_000)).collect();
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
    let asked = Some(UseOn::Press { press: PressFor::Take { at: AT, rule: TakeRule::for_test() }, margin_m: 0.2 });
    let (stand, on_meet, look) = go(&s);
    assert!(stand.distance_xz(AT) < TakeRule::REACH_M && on_meet == asked && look == Look::Path);
    s.view.places[0].feet = Vec3::new(27.0, 0.0, 30.0);
    assert_eq!(go(&s).2, Look::Use(AT));
    // Pressed, on a step ahead of this think: it is off at once, and no world has come since.
    let pressed = s.view.clock + 50;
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
    assert!(on_meet == asked && next.distance_xz(AT) < TakeRule::REACH_M && next.distance_xz(stand) >= STANDS_APART_M, "{next:?}");
    s.view.standing = Standing::Lone(LoneShown::catch_for_test(Some(ArtefactOnMap::Carried { by: 0 }), &[]));
    assert!(matches!(step(&mut state, target, &s.cx(0), &mut rng), Step::Done(_)));
}
