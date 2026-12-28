//! The story's `teleport`: who is meant and where they stand, when the games are told and what is done when they do not
//! get it ([`mission_run::teleport`]), and what the man's bot and his pairs make of it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use ::mission::map::Position;
use ::mission::{Mission, Name, Who};
use mapdata::{Vec3, World};
use mission_run::teleport::{Feet, Move, Moved, Now, Sight, Teleports, Word};
use mission_rule::{Aside, Command, Landing, PLACES, PointRow};

use super::{Game, People, TICK_MS, named};
use crate::v026g::game::receipts::Receipt;
use crate::v026g::bots::view::PlaceView;
use crate::v026g::missions::row_at;
use crate::v026g::missions::unseen::goes_on;

/// A point a man is to stand at: the tables' row of it, and where that is.
#[derive(Clone, Copy, Debug)]
pub(in crate::v026g::game) struct Spot {
    row: PointRow,
    feet: Feet,
    /// The way the point looks, radians.
    yaw: f32,
}

/// A gesture/act scheduled on the same tick as a camera cut so it batches onto `lanes_together` with `Command::Hold`.
pub(in crate::v026g::game) struct CutMotion {
    pub command: Command,
    pub bot: Option<(usize, Duration)>,
}

/// Optional cut-seam batching and deferred faces computed in the same round as teleports.
#[derive(Default)]
pub(in crate::v026g::game) struct CutBatch {
    pub cut_motions: Vec<CutMotion>,
    pub fresh_player_jobs: BTreeSet<usize>,
    pub fresh_bot_motions: BTreeSet<usize>,
    pub direct_actors: BTreeSet<usize>,
    pub deferred_faces: Vec<(Name, ::mission::Whereabouts)>,
}
/// A step's `teleport`, as the story did it.
#[derive(Clone, Debug)]
pub(in crate::v026g::game) struct Ordered {
    pub who: Who,
    pub at: Vec<Name>,
    pub black: bool,
}

/// Those of the mission's matches who are to be set down, and those who have just been.
#[derive(Default)]
pub(in crate::v026g::game) struct Teleporting {
    waiting: Teleports<Spot>,
    /// The places whose men have been told of, and the tick at which each stands at his point.
    landing: BTreeMap<usize, u32>,
    /// What last went to the games about each place.
    sent: BTreeMap<usize, Receipt>,
    /// The time of the newest world that the match trusts.
    seen: u32,
}

impl Teleporting {
    /// Nothing waits any more: the run begins anew.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.landing.clear();
        self.sent.clear();
    }

    /// The match trusts a world of this time.
    pub fn saw(&mut self, time: u32) {
        self.seen = time;
    }

    /// Whether a world has to show where those stand whose moves are on their way.
    pub fn need_world(&self) -> bool {
        self.waiting.is_on_its_way()
    }
}

impl People {
    /// Whether a scene has to wait at `time` for a man of its own to be set down.
    pub(in crate::v026g::game) fn holds_a_scene(&self, time: u32) -> bool {
        self.teleporting.waiting.holds_a_scene(time)
    }
}

/// So long after the story has ordered him set down a man stands fast, at the most, unless he has landed by then, ms.
const ORDERED_FAST_MS: u32 = 3_000;
/// And so long after he has landed, ms: by then his game has shown him there.
const LANDED_FAST_MS: u32 = 1_500;

/// How far off the level of a point the ground beside it may be, metres.
const LEVEL_M: f32 = 0.5;

/// Where the living body at a place is; None: there is nobody alive there. `lies`: where its player lies, if he has
/// fallen: the bots take him for dead, and he is moved as anybody else.
fn stands(seen: &PlaceView, lies: Option<Position>) -> Option<Feet> {
    if !seen.present {
        return None;
    }
    if seen.alive {
        return Some([seen.feet.x, seen.feet.y, seen.feet.z].map(f64::from));
    }
    lies.map(|at| [at.x, at.y, at.z])
}

/// Where a move puts its man's feet.
fn on_the_ground(one: &Moved<Spot>) -> Vec3 {
    let at = one.aside.of(one.to.feet.map(|part| part as f32));
    Vec3::new(at[0], at[1], at[2])
}

/// The place so far beside the spot, if a man can walk there from it.
fn beside(map: &World, spot: Spot, aside: Aside) -> Option<Feet> {
    let point = spot.feet.map(|part| part as f32);
    let from = Vec3::new(point[0], point[1], point[2]);
    let at = aside.of(point);
    let there = goes_on(map, from, Vec3::new(at[0], at[1], at[2]) - from)?;
    ((there.y - from.y).abs() <= LEVEL_M).then_some(at.map(f64::from))
}

fn spot(mission: &Mission, point: &Name) -> Option<Spot> {
    let at = mission.map.points.get(point)?;
    let position = at.position;
    let yaw = at.yaw.map_or(0.0, |yaw| -yaw.0.to_radians() as f32);
    Some(Spot { row: row_at(mission, point)?, feet: [position.x, position.y, position.z], yaw })
}

/// Whether teleports and landings under this sight freeze bots, snap landing pairs, and wake yaw.
fn freezes_for_cut(sight: Sight) -> bool {
    matches!(sight, Sight::Camera | Sight::Black { .. })
}

impl Game {
    /// Hears of what was sent before, takes the orders of this round, with what the players see after it, and tells the games of
    /// whoever goes now. `parts`: who plays each part.
    #[allow(clippy::too_many_arguments)] // keeps teleport inputs explicit at the call site
    pub(in crate::v026g::game) fn do_teleports(
        &mut self,
        mission: &Mission,
        parts: &BTreeMap<Name, usize>,
        ordered: &[Ordered],
        moving_men: &BTreeSet<usize>,
        cut_batch: CutBatch,
        sight: Sight,
        cut: Option<Command>,
        now: Instant,
    ) {
        let time = self.clock(now);
        let bots_clock = self.bots_clock(time);
        let mut cut_batch = cut_batch;
        self.with_people(|game, people| {
            let Some(walkers) = game.walkers.as_ref() else {
                cut.into_iter().for_each(|cut| _ = game.command(people, cut, now));
                return;
            };
            let view = walkers.bots.view(&bots_clock);
            let living: Vec<Option<Feet>> =
                (0..usize::from(PLACES)).map(|place| stands(view.places.get(place)?, people.lies(place))).collect();
            let bodies: Vec<usize> = people.men.bodies().collect();
            let players: Vec<usize> = (0..living.len()).filter(|place| living[*place].is_some() && !bodies.contains(place)).collect();
            game.tries_lost_moves_anew(people, &Now { time, sight, players: &players, seen: people.teleporting.seen, living: &living }, now);
            let mut projected_feet: BTreeMap<usize, Vec3> = BTreeMap::new();
            let mut ended_hand_over_cmds: Vec<Command> = Vec::new();
            for order in ordered {
                let actor = match &order.who {
                    Who::Character(name) => people.acting.place(name),
                    _ => None,
                };
                if let Some(place) = actor.flatten() {
                    let way = order.at.first().and_then(|point| spot(mission, point)).map(|spot| spot.yaw);
                    if cut_batch.direct_actors.contains(&place) {
                        if people.acting.told.contains(&place) && !people.acting.lost.contains(&place) {
                            let aim = way.map_or(mission_rule::Aim::Stay, |yaw| {
                                mission_rule::Aim::Look(mission_rule::Gaze::toward(yaw / std::f32::consts::TAU, 0.0))
                            });
                            match aim {
                                mission_rule::Aim::Look(gaze) => {
                                    people.acting.looks.insert(place, gaze);
                                }
                                mission_rule::Aim::Stay | mission_rule::Aim::Walk(_) => {
                                    people.acting.looks.remove(&place);
                                }
                            }
                            let target_place = named(place);
                            for cm in &mut cut_batch.cut_motions {
                                if let Command::Direct { place: p, direction: Some(dir) } = &mut cm.command
                                    && *p == target_place
                                {
                                    dir.aim = aim;
                                }
                            }
                        }
                    } else {
                        game.actor_is_set_down(people, place, way, now);
                    }
                }
                let targets: Vec<(Option<usize>, Option<usize>)> = match &order.who {
                    _ if actor.is_some() => {
                        let place = actor.flatten().filter(|place| living.get(*place).is_some_and(Option::is_some));
                        vec![(place, place.and_then(|place| people.men.man_at(place)))]
                    }
                    Who::Humans => players.iter().map(|&place| (Some(place), people.men.man_at(place))).collect(),
                    who => super::super::story::meant(&mission.cast, parts, who)
                        .into_iter()
                        .map(|man| {
                            let place = people.men.place_of(man).filter(|place| living.get(*place).is_some_and(Option::is_some));
                            (place, Some(man))
                        })
                        .collect(),
                };
                for (&(place, _), point) in targets.iter().zip(&order.at) {
                    if let (Some(place), Some(s)) = (place, spot(mission, point)) {
                        projected_feet.insert(place, Vec3::new(s.feet[0] as f32, s.feet[1] as f32, s.feet[2] as f32));
                    }
                }
                for &(place, man) in &targets {
                    let Some(place) = place else { continue };
                    game.teleport_ends_a_hand_over(
                        people,
                        place,
                        freezes_for_cut(sight).then_some(&mut ended_hand_over_cmds),
                        now,
                    );
                    // under a scene's camera or black the wait may take a while: meanwhile he sets out for nowhere,
                    // unless this very tick also ordered him to walk (`at 0 { go ... }`)
                    if freezes_for_cut(sight) && !man.is_some_and(|man| moving_men.contains(&man)) {
                        game.holds_fast(place, time.saturating_add(ORDERED_FAST_MS));
                    }
                }
                // A character of a short scene is held where it sets him down, not where he was; pair before filtering living bodies.
                for (&(_, man), point) in targets.iter().zip(&order.at) {
                    if let Some(man) = man
                        && people.standing.scene_hold.sends(man, point)
                    {
                        game.has_new_duties(people, &[man]);
                    }
                }
                let moves: Vec<Move<Spot>> = targets
                    .into_iter()
                    .zip(&order.at)
                    .filter_map(|((place, _), point)| Some(Move { place: place?, to: spot(mission, point)? }))
                    .collect();
                for place in people.teleporting.waiting.order(&moves, &players, order.black, sight, time) {
                    game.blacks_out(people, place, time, now);
                }
            }
            let map = people.map();
            let stands_beside = |spot, aside| beside(map.as_deref()?, spot, aside);
            let moved = people.teleporting.waiting.due(time, &living, |spot| spot.feet, stands_beside);
            let landing = |one: &Moved<Spot>| Command::Teleport { place: named(one.place), to: Some(Landing { point: one.to.row, aside: one.aside }) };
            for one in &moved {
                game.leaves_his_work(people, one.place, now);
            }
            // Under a scene's camera or black the men of a shot land on the tick of its cut, and a motion of two that was asked for
            // with them begins on it, from where they land.
            let mut commands: Vec<Command> = moved.iter().map(landing).collect();
            commands.extend(ended_hand_over_cmds);
            let pair = freezes_for_cut(sight).then(|| {
                let lands = moved.iter().map(|one| (one.place, on_the_ground(one), one.to.yaw));
                game.pair_on_the_landing(people, &lands.collect::<Vec<_>>())
            });
            let pair = pair.flatten();
            let has_cut = cut.is_some();
            commands.extend(pair.as_ref().map(|pair| pair.command));
            commands.extend(cut);
            let mut cancelled_bot_poses: Vec<(usize, Option<mission_rule::MotionRow>)> = Vec::new();
            let mut batched_bot_motions: Vec<(usize, Duration)> = Vec::new();
            if has_cut {
                let mut keep_players = cut_batch.fresh_player_jobs;
                let mut keep_bots = BTreeSet::new();
                let moved_places: BTreeSet<usize> = moved.iter().map(|m| m.place).collect();
                if pair.is_some() {
                    if let Some(actor) = people.acting.hand_over_actor() {
                        keep_players.insert(actor);
                    }
                    if let Some(p) = pair.as_ref() {
                        keep_bots.insert(p.man_place());
                    }
                } else if let Some((actor, man_place)) = people.acting.running_hand_over_places(&people.men)
                    && !moved_places.contains(&actor)
                    && !moved_places.contains(&man_place)
                {
                    keep_players.insert(actor);
                    keep_bots.insert(man_place);
                }
                for two in people.meetings.playing_pairs() {
                    let [Some(a), Some(b)] = two.map(|m| people.men.place_of(m)) else { continue };
                    if !moved_places.contains(&a) && !moved_places.contains(&b) {
                        keep_bots.insert(a);
                        keep_bots.insert(b);
                    }
                }
                for place in people.acting.take_ephemeral_jobs(&keep_players) {
                    commands.push(Command::Job { place: named(place), motion: None });
                }
                let body_places: Vec<usize> = people.men.bodies().filter(|&p| people.has_body(p)).collect();
                for place in body_places {
                    if cut_batch.fresh_bot_motions.contains(&place) || keep_bots.contains(&place) {
                        continue;
                    }
                    let playing = game.walkers.as_ref().is_some_and(|w| w.bots.is_playing(place, bots_clock.clock));
                    if !playing {
                        continue;
                    }
                    let holds = game.walkers.as_ref().is_some_and(|w| w.bots.holds_pose(place));
                    let pose = people.as_he_sits_on(place, people.pose_of(place).filter(|_| holds));
                    cancelled_bot_poses.push((place, pose));
                    commands.push(Command::Motion { place: named(place), motion: pose });
                }
            }
            for cm in cut_batch.cut_motions {
                if let Some(bot) = cm.bot {
                    batched_bot_motions.push(bot);
                }
                commands.push(cm.command);
            }
            let batch = freezes_for_cut(sight);
            let (lanes, end) = if batch { game.lanes_together(people, &commands, now) } else { (Vec::new(), 0) };
            if has_cut && end > 0 {
                game.hold_panels_until(end);
            }
            let send = |game: &mut Game, people: &mut People, at: usize| match lanes.get(at) {
                Some(&lane) => game.command_on(people, commands[at], lane, end, now),
                None => game.command(people, commands[at], now),
            };
            for (at, one) in moved.iter().enumerate() {
                projected_feet.insert(one.place, on_the_ground(one));
                log::info!("Match {:#x}: player {} is set down by {:?}", game.id, one.place, commands[at]);
                let (after, receipt) = game.receipted(|game| send(game, people, at));
                people.teleporting.waiting.landing_sent(one.place, time, after - TICK_MS);
                people.teleporting.sent.insert(one.place, receipt);
                people.teleporting.landing.insert(one.place, after);
                // where the server has him is behind until his game shows him landed: steering by that walks him off,
                // unless this very tick also ordered him to walk (`at 0 { go ... }`)
                if freezes_for_cut(sight) {
                    let walks_on_cut = people.men.man_at(one.place).is_some_and(|man| moving_men.contains(&man));
                    if !walks_on_cut {
                        game.holds_fast(one.place, after.saturating_add(LANDED_FAST_MS));
                    }
                    game.wake_yaw_at(one.place, after.saturating_sub(TICK_MS));
                }
            }
            for at in moved.len()..commands.len() {
                send(game, people, at);
            }
            for (place, pose) in cancelled_bot_poses {
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.breaks_gesture(place);
                }
                match pose {
                    Some(row) => {
                        people.posed.insert(place, row);
                    }
                    None => {
                        people.posed.remove(&place);
                    }
                }
            }
            for (place, lasts) in batched_bot_motions {
                if let Some(walkers) = game.walkers.as_mut() {
                    let until = end.saturating_add(u32::try_from(lasts.as_millis()).unwrap_or(u32::MAX));
                    walkers.bots.plays_a_gesture(place, time, until);
                }
            }
            if let Some(pair) = pair {
                game.begins_the_pair_of_a_landing(people, pair, end, now);
            }
            // Apply deferred Deed::Face deeds after teleports so gaze vectors use post-teleport landing feet.
            for (who, what) in cut_batch.deferred_faces {
                if game.actor_face_with_feet(people, mission, &who, &what, &projected_feet, now) {
                    continue;
                }
                let man = super::super::story::meant_man(&mission.cast, parts, &who);
                if let (Some(place), Some(faced)) = (people.men.place_of(man), people.faced(&what))
                    && let Some(walkers) = game.walkers.as_mut()
                {
                    walkers.bots.faces(place, faced);
                }
            }
            // His bot forgets where he was going and what it saw there, once he stands there.
            let landed: Vec<usize> = people.teleporting.landing.iter().filter(|(_, at)| **at <= time).map(|(place, _)| *place).collect();
            for place in landed {
                people.teleporting.landing.remove(&place);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.set_down(place);
                }
            }
        });
    }

    /// The bot at `place` neither walks nor turns until `until`; 0: no longer. A player moves himself.
    pub(super) fn holds_fast(&mut self, place: usize, until: u32) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.stands_fast(place, until);
        }
    }

    /// Schedules one tiny wake turn for the bot at `place` at or after `at` so clients apply a teleported yaw.
    pub(super) fn wake_yaw_at(&mut self, place: usize, at: u32) {
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.wake_yaw_at(place, at);
        }
    }

    /// Tells the games that the picture of the player at `place` goes black.
    fn blacks_out(&mut self, people: &mut People, place: usize, time: u32, now: Instant) {
        let command = Command::Teleport { place: named(place), to: None };
        let (after, receipt) = self.receipted(|game| game.command(people, command, now));
        people.teleporting.waiting.black_sent(place, time, after - TICK_MS);
        people.teleporting.sent.insert(place, receipt.only(place));
    }

    /// Takes each move whose words the games did not get as a new step, or gives it up.
    fn tries_lost_moves_anew(&mut self, people: &mut People, heard: &Now<'_>, now: Instant) {
        let Teleporting { waiting, sent, .. } = &mut people.teleporting;
        let word = |place| sent.get(&place).map_or(Word::Had, |receipt| self.word_of(receipt));
        let again = waiting.hear(heard, word, |spot: Spot| spot.feet);
        for place in again.tried {
            log::warn!("Match {:#x}: the games did not get the move of player {place}: it is done anew", self.id);
            people.commanded.lost_one(place);
            // Where he was going is not forgotten by a landing that did not come.
            people.teleporting.landing.remove(&place);
        }
        for place in again.blacked {
            self.blacks_out(people, place, heard.time, now);
        }
        for place in again.given_up {
            people.teleporting.landing.remove(&place);
            log::error!("Match {:#x}: fault: the games did not get the move of player {place}, who stays where he is", self.id);
        }
    }

    /// What the man at `place` was about where he stood is over, on the server's side: his pair and his hand at a door.
    fn leaves_his_work(&mut self, people: &mut People, place: usize, now: Instant) {
        self.part_pairs_of(people, place, now);
        let Some(man) = people.men.man_at(place) else { return };
        if people.doors.is_taken_away(man) {
            self.command(people, Command::Job { place: named(place), motion: None }, now);
        }
        self.has_new_duties(people, &[man]);
    }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::side::{Part, Side};

    #[test]
    fn a_player_who_has_fallen_is_moved_and_the_dead_and_the_absent_are_not() {
        let mut seen = PlaceView {
            place: 0,
            side: Side::of_byte(0),
            part: Part::Whole,
            bot: false,
            present: true,
            alive: true,
            feet: Vec3::new(1.0, 0.0, 2.0),
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 1,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        };
        assert_eq!(stands(&seen, None), Some([1.0, 0.0, 2.0]));
        seen.alive = false;
        assert_eq!(stands(&seen, None), None, "dead");
        let there = Position { x: 3.0, y: 0.0, z: 4.0 };
        assert_eq!(stands(&seen, Some(there)), Some([3.0, 0.0, 4.0]), "fallen");
        seen.present = false;
        assert_eq!(stands(&seen, Some(there)), None, "gone");
    }

    #[test]
    fn black_and_camera_sights_both_freeze_bots_for_a_cut() {
        assert!(freezes_for_cut(Sight::Camera));
        assert!(freezes_for_cut(Sight::Black { since: 100 }));
        assert!(!freezes_for_cut(Sight::Own));
    }
}
