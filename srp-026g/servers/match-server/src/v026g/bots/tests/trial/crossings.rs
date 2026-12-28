//! The quiet guide played on a mission's own map, many times over, the rounds drawn anew each time: does any player who goes only on
//! his word get noticed, and how long does the guide wait? Two players stand with the guide, and follow in his steps as he goes: he
//! leaves no place before he has said "now".

use std::collections::BTreeMap;
use std::sync::Arc;

use mission::map::Position;
use mission::trial::Trial;
use mission::words::Alert;
use mission::{Mission, Name};
use survarium::v026g::maps::MapId;

use super::super::encode::{Decision, Encoder};
use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::maps::{AtLoad, Maps};
use super::acted::{Acted, vector};
use super::eyes::level;
use super::real_maps;
use super::*;
use crate::v026g::missions::Folder;

/// The players follow this far behind the guide on his way, metres, and begin so near to him.
const BEHIND_M: [f32; 2] = [0.9, 1.8];
/// A player is at a place of the guide's way when so near, metres.
const THERE_M: f32 = 0.3;
/// The guide stands when he has moved no further than this since he last did, metres.
const STANDS_M: f32 = 0.5;
/// A crossing that has not ended by then is given up, ms.
const LONGEST_MS: u32 = 600_000;
/// The longest that the guide may wait at one cover, ms.
const WAIT_MOST_MS: u32 = 45_000;

/// Where the crossing is played: the names come from whoever runs it.
struct Way {
    stage: Name,
    guide: Name,
    end: Name,
}

/// What came of one crossing.
struct Crossing {
    seed: u64,
    /// The man who was first to notice somebody: his group, where the guide was, and how far he was from the nearest of the three.
    noticed: Option<(String, String, f32)>,
    /// The longest that the guide stood at one place after he had set out, and the place.
    waited: (u32, String),
    is_across: bool,
    took_ms: u32,
}

struct Follower {
    behind_m: f32,
    /// How many places of the guide's way he has passed.
    passed: usize,
    encoder: Encoder,
}

impl Follower {
    /// Crouched, he walks the guide's way up to so far behind him.
    fn plays(&mut self, tick: u32, body: &Body, trail: &[Vec3]) -> Option<PlayerInput> {
        let mut behind = 0.0;
        let mut ends = trail.len();
        while ends > 1 && behind < self.behind_m {
            behind += trail[ends - 1].distance_xz(trail[ends - 2]);
            ends -= 1;
        }
        while self.passed < ends && trail[self.passed].distance_xz(body.feet) <= THERE_M {
            self.passed += 1;
        }
        let decision = match trail[..ends].get(self.passed) {
            Some(&to) => Decision { keys: key::CROUCH | key::FORWARD, turn: (wrap(yaw_to(body.feet, to) - body.yaw), level(body)) },
            None => Decision { keys: key::CROUCH, turn: (0.0, level(body)) },
        };
        self.encoder.encode(tick, decision).0
    }
}

/// The mission's stop that is nearest to a place.
fn nearest(mission: &Mission, at: Vec3) -> String {
    let far = |place: Position| vector(place).distance_xz(at);
    let points = mission.map.points.iter();
    let nearest = points.min_by(|(_, one), (_, other)| far(one.position).total_cmp(&far(other.position)));
    nearest.map_or_else(String::new, |(name, _)| name.to_string())
}

fn cross(map: MapId, mission: &Mission, way: &Way, seed: u64, maps: Arc<Maps>) -> Crossing {
    let mut mission = mission.clone();
    // A mission begins in its first stage.
    mission.head.stages.sort_by_key(|stage| *stage != way.stage);
    let level = mission.head.difficulties[0].clone();
    let trial = Trial {
        humans: 2,
        level,
        seed,
        draws: Vec::new(),
        lies: Vec::new(),
        from: Some(way.stage.clone()),
        acts: Vec::new(),
        posts: Vec::new(),
        routes: Vec::new(),
        stages: Vec::new(),
        expect: Vec::new(),
    };
    let mut game = Acted::begins(map, mission, &trial, maps);
    let guide = game.place_of(game.story().0, &way.guide);
    let end = vector(game.story().0.map.points[&way.end].position);
    while !(game.shows_everybody() && game.game.bodies[guide].alive) {
        game.step(|_, _, _| None);
        assert!(game.clock() < 60_000, "the guide does not come");
    }
    let start = game.game.bodies[guide].feet;
    for (player, behind_m) in BEHIND_M.into_iter().enumerate() {
        let beside = start + Vec3::new(behind_m, 0.0, 0.0);
        let floor = game.game.world.grid.locate(beside, 2.0).unwrap_or_else(|| panic!("no floor beside the guide at {start:?}"));
        game.game.bodies[player].feet = game.game.world.grid.position(floor);
    }
    let mut followers = BEHIND_M.map(|behind_m| Follower { behind_m, passed: 0, encoder: Encoder::default() });
    let mut trail = vec![start];
    let began = game.clock();
    let (mut moved_at, mut moved_from, mut waited) = (None, start, (0, String::new()));
    loop {
        game.step(|game, place, tick| followers[place].plays(tick, &game.game.bodies[place], &trail));
        let clock = game.clock();
        let at = game.game.bodies[guide].feet;
        if at.distance_xz(*trail.last().expect("a way")) >= STANDS_M {
            trail.push(at);
        }
        if at.distance_xz(moved_from) >= STANDS_M {
            if let Some(since) = moved_at
                && clock - since > waited.0
            {
                waited = (clock - since, nearest(game.story().0, moved_from));
            }
            (moved_at, moved_from) = (Some(clock), at);
        }
        let noticed = noticed_by(&game, guide);
        let is_across = at.distance_xz(end) <= 2.0
            && (0..BEHIND_M.len()).all(|player| game.game.bodies[player].feet.distance_xz(at) <= 5.0);
        if noticed.is_some() || is_across || clock - began >= LONGEST_MS {
            // He who does not get on has waited too.
            if let Some(since) = moved_at
                && !is_across
                && clock - since > waited.0
            {
                waited = (clock - since, nearest(game.story().0, moved_from));
            }
            return Crossing { seed, noticed, waited, is_across, took_ms: clock - began };
        }
    }
}

/// The first man who is no longer calm.
fn noticed_by(game: &Acted, guide: Place) -> Option<(String, String, f32)> {
    let bots = game.bots()?;
    let mission = game.story().0;
    let groups: BTreeSet<&Name> = mission.cast.men().into_iter().map(|man| man.group).collect();
    let squad = [0, 1, guide];
    for group in groups {
        for man in game.places_of(mission, group) {
            let level = bots.bots[man].as_ref().and_then(|bot| bot.features.alert.level());
            if man == guide || !game.game.bodies[man].alive || level.is_none_or(|level| level == Alert::Calm) {
                continue;
            }
            let feet = game.game.bodies[man].feet;
            let near = squad.iter().map(|&one| game.game.bodies[one].feet.distance_xz(feet)).fold(f32::MAX, f32::min);
            return Some((group.to_string(), nearest(mission, game.game.bodies[guide].feet), near));
        }
    }
    None
}

#[test]
#[ignore = "needs SRP_MISSIONS (compiled missions), SRP_GAME_DATA, SRP_MAPDATA_DIR, SRP_MAPDATA_BUILT and the SRP_QUIET_ names; run alone"]
fn the_quiet_way_of_a_mission_crossed_many_times() {
    let set = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let named = |name: &str| Name::new(&set(name)).expect("a name");
    let way = Way { stage: named("SRP_QUIET_STAGE"), guide: named("SRP_QUIET_GUIDE"), end: named("SRP_QUIET_END") };
    let seeds: u64 = std::env::var("SRP_QUIET_CROSSINGS").map_or(50, |seeds| seeds.parse().expect("a number of crossings"));
    let title = set("SRP_QUIET_MISSION");
    let maps = real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = set("SRP_MAPDATA_BUILT");
    let maps = crate::v026g::bot_maps(maps, 1, 1, Some(built.into()), &Tuning::default(), AtLoad::Refuse);
    let folder = Folder::from_env(|_, _| Ok(()));
    let (map, mission) = folder.missions.by_map().find(|(_, mission)| mission.head.name.to_string() == title).expect("the mission");
    let (mut noticed, mut waits) = (BTreeMap::<(String, String), u32>::new(), Vec::new());
    let (mut across, mut long) = (0, 0);
    for seed in 1..=seeds {
        let crossing = cross(map, mission, &way, seed, maps.clone());
        let Crossing { waited: (wait_ms, at), took_ms, .. } = &crossing;
        eprintln!(
            "crossing {}: across {}, {took_ms} ms, longest wait {wait_ms} ms at {at}, noticed {:?}",
            crossing.seed, crossing.is_across, crossing.noticed
        );
        across += u32::from(crossing.is_across);
        long += u32::from(*wait_ms > WAIT_MOST_MS);
        waits.push(*wait_ms);
        if let Some((group, place, _)) = crossing.noticed {
            *noticed.entry((group, place)).or_default() += 1;
        }
    }
    waits.sort_unstable();
    eprintln!("across unnoticed: {across} of {seeds}; a wait over {} s in {long}", WAIT_MOST_MS / 1000);
    eprintln!("longest waits: median {} ms, the longest of all {} ms", waits[waits.len() / 2], waits[waits.len() - 1]);
    for ((group, place), times) in noticed {
        eprintln!("noticed {times} times by {group}, the guide near {place}");
    }
}
