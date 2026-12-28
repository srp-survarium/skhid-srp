//! The players who are actors of a short scene, `player_1` to `player_3` in its steps: what the server does where the
//! story says one of those names. Each player moves his own body ([`Command::Direct`]); the server says where to, what
//! motion, and makes a character's half of a motion of two with him.
//!
//! A step about an actor who is not there does nothing: one who left in the middle, and, in captions, everybody.

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use ::mission::cutscene::player_number;
use ::mission::story::{Deed, Pairing, Partners};
use ::mission::words::{Base, Gun};
use ::mission::{Mission, Name, Spot, Whereabouts};
use mapdata::Vec3;
use mission_rule::{Aim, Command, Direction, Gaze, Spot as Stand};
use mission_run::black::to_tell;
use mission_run::turn_first;

use super::{Game, People, named};
use crate::v026g::bots::kin::{forward, yaw_of};
use crate::v026g::bots::{Faced, STANDS_MPS};
use crate::v026g::game::story::Story;
use crate::v026g::missions::{PairAct, act_row, gesture_row, pair_act, pose_row, row_at};
use crate::v026g::missions::unseen::on_map;

/// A man's eyes over his feet, metres.
const EYES_M: f32 = 1.6;
/// What lies lower than this over an actor's feet is a mark on the ground: he looks level over it, not down at it.
const ON_THE_GROUND_M: f32 = 0.5;
/// The character of a motion of two with an actor is at his place when he is this near it, metres.
const AT_M: f32 = 0.2;

/// A character's half of a motion of two with an actor: he walks to the actor, who stands where his scene has him.
#[derive(Clone, Debug)]
struct HandOver {
    partners: Partners,
    man: usize,
    actor: usize,
    /// The character is the step's first, the actor its second.
    man_is_first: bool,
    act: PairAct,
    /// The story's time at which the step was reached, and at which it stops waiting.
    since: Duration,
    until: Duration,
    /// Where the character is to stand and look along; none before the actor is seen.
    stand: Option<(Vec3, Vec3)>,
    /// The story's time at which the motion that runs is over.
    over: Option<Duration>,
    /// The match has taken it on at least once: it is older than the orders of the round that asked for it.
    taken_on: bool,
    /// A teleport of one of the two has ended it.
    cut: bool,
}

/// What the match's actors have been told and are making.
#[derive(Default)]
pub(in crate::v026g::game) struct Acting {
    /// The places of the actors of the scene that holds the players, `player_1` first.
    actors: Vec<usize>,
    /// Those whom the games have as actors.
    pub(super) told: BTreeSet<usize>,
    /// Actors who have been dead or away since the scene began: nothing more is told them, back or not.
    pub(super) lost: BTreeSet<usize>,
    /// Where the actors who were last told to look are to look.
    pub(super) looks: BTreeMap<usize, Gaze>,
    /// Actors whose last directed stance is crouched.
    crouched: BTreeSet<usize>,
    /// Actors currently running a one-shot gesture/act via Command::Job (never persistent Pose clips).
    ephemeral_job: BTreeSet<usize>,
    hand_over: Option<HandOver>,
}

impl Acting {
    /// Nothing of a scene is left: the run begins anew, or the scene is over.
    pub fn clear(&mut self) {
        *self = Acting::default();
    }

    /// Gives up every actor whom `is_there` does not find. Gives those of them whom the games still have as actors.
    fn gives_up(&mut self, is_there: impl Fn(usize) -> bool) -> Vec<usize> {
        let gone = self.actors.iter().copied().filter(|&place| !is_there(place) && !self.lost.contains(&place));
        let gone: Vec<usize> = gone.collect();
        self.lost.extend(&gone);
        gone.into_iter().filter(|place| self.told.contains(place)).collect()
    }

    /// The place of the actor of this name. None: it is no actor's name. Some(None): nobody is that actor now.
    pub fn place(&self, name: &Name) -> Option<Option<usize>> {
        let number = player_number(name)?;
        let place = self.actors.get(usize::from(number) - 1).copied();
        Some(place.filter(|place| !self.lost.contains(place)))
    }

    /// Where the character of this number is to stand for a motion of two with an actor.
    pub fn stand_of(&self, man: usize) -> Option<(Vec3, Vec3)> {
        self.hand_over.as_ref().filter(|pair| pair.man == man)?.stand
    }

    /// Removes and returns every actor running a one-shot gesture/act not listed in `keep`.
    pub(super) fn take_ephemeral_jobs(&mut self, keep: &BTreeSet<usize>) -> Vec<usize> {
        let taken: Vec<usize> = self.ephemeral_job.iter().copied().filter(|p| !keep.contains(p)).collect();
        for p in &taken {
            self.ephemeral_job.remove(p);
        }
        taken
    }

    pub(super) fn hand_over_actor(&self) -> Option<usize> {
        self.hand_over.as_ref().map(|pair| pair.actor)
    }

    /// Places of `(actor, man)` when a hand-over is actively playing (`over.is_some() && !cut`).
    pub(super) fn running_hand_over_places(&self, men: &super::MenInPlaces) -> Option<(usize, usize)> {
        let pair = self.hand_over.as_ref().filter(|pair| pair.over.is_some() && !pair.cut)?;
        Some((pair.actor, men.place_of(pair.man)?))
    }
}

/// The way to look from the eyes at `from` to `to`.
fn gaze(from: Vec3, to: Vec3) -> Gaze {
    let over = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
    let height = to.y - from.y;
    let height = if height < ON_THE_GROUND_M { EYES_M } else { height };
    let up = (height - EYES_M).atan2(over.length());
    Gaze::toward(yaw_of([over.x, over.z]) / TAU, up.to_degrees())
}

/// Where the two of a motion of two stand: the character's place and way, by where the actor stands and looks.
fn stand_by(act: &PairAct, man_is_first: bool, feet: Vec3, yaw: f32) -> (Vec3, Vec3) {
    let [x, z] = forward(yaw);
    let faces = Vec3::new(x, 0.0, z);
    if man_is_first {
        // the actor is the second: the character stands so that the actor is ahead of him
        let way = -faces;
        (feet - act.offset(way), way)
    } else {
        (feet + act.offset(faces), -faces)
    }
}

impl People {
    /// The places of the players who are the actors of the scene that holds them.
    pub(in crate::v026g::game) fn actors(&self) -> &[usize] {
        &self.acting.actors
    }

    /// Where the eyes at `place` are to look for this spot; none: it is nowhere in this match.
    fn seen_spot(&self, at: &Whereabouts, feet: &[Option<Vec3>]) -> Option<Vec3> {
        let point = |name: &Name| Some(on_map(self.mission.map.points.get(name)?.position));
        let head = |place: usize| Some(feet.get(place).copied().flatten()? + Vec3::new(0.0, EYES_M, 0.0));
        let Whereabouts::At(spot) = at else { return None };
        match spot {
            Spot::Point(name) => point(name),
            Spot::Character(who) => match self.acting.place(who) {
                Some(actor) => head(actor?),
                None => head(self.men.place_of(self.mission.cast.man(who))?),
            },
            Spot::Crate(name) => point(self.mission.map.crates.get(name)?),
            Spot::Door(name) => point(&self.mission.doors[name].at),
            Spot::Thing(name) => point(self.mission.finds.get(name)?.place()),
        }
    }
}

impl Game {
    /// Takes in who the actors are now. With none, the scene is over, and the rule lets them go with the players.
    pub(in crate::v026g::game) fn casts(&mut self, actors: &[usize]) {
        self.with_people(|_, people| {
            if actors.is_empty() {
                return people.acting.clear();
            }
            if people.acting.actors != actors {
                // another scene's cast: what was of the last one's is nothing to it
                people.acting.clear();
                people.acting.actors = actors.to_vec();
            }
        });
    }

    /// Makes actors of those whom the games do not have as such yet.
    pub(in crate::v026g::game) fn tell_actors(&mut self, now: Instant) {
        self.with_people(|game, people| {
            for place in to_tell(&people.acting.actors, &people.acting.lost, &people.acting.told) {
                game.direct(people, place, Direction::default(), now);
            }
        });
    }

    fn direct(&mut self, people: &mut People, place: usize, direction: Direction, now: Instant) {
        people.acting.told.insert(place);
        match direction.aim {
            Aim::Look(gaze) => people.acting.looks.insert(place, gaze),
            Aim::Stay | Aim::Walk(_) => people.acting.looks.remove(&place),
        };
        if direction.crouched {
            people.acting.crouched.insert(place);
        } else {
            people.acting.crouched.remove(&place);
        }
        self.command(people, Command::Direct { place: named(place), direction: Some(direction) }, now);
    }

    /// An actor who has been set down stands where he is: the walk that he was on is over.
    /// `way`: the yaw of the point, radians. He looks that way, level, whatever an order of before had him look at from
    /// where he stood: the point is where the story has him, and a motion of two is stood by it.
    pub(in crate::v026g::game) fn actor_is_set_down(&mut self, people: &mut People, place: usize, way: Option<f32>, now: Instant) {
        if people.acting.told.contains(&place) && !people.acting.lost.contains(&place) {
            let aim = way.map_or(Aim::Stay, |yaw| Aim::Look(Gaze::toward(yaw / TAU, 0.0)));
            let crouched = people.acting.crouched.contains(&place);
            self.direct(people, place, Direction { aim, crouched }, now);
        }
    }

    /// Batches an actor's `Deed::Pose` onto `cut_batch` so `Stow`, `Job`, and `Direct` land together with the cut.
    pub(in crate::v026g::game) fn collect_cut_actor_pose(
        &mut self,
        mission: &Mission,
        who: &Name,
        bearing: &::mission::shared::Bearing,
        cut_batch: &mut super::teleports::CutBatch,
    ) -> bool {
        let Some(people) = self.own.people_mut() else {
            return false;
        };
        let Some(actor) = people.acting.place(who) else {
            return false;
        };
        if let Some(place) = actor {
            let pose = mission.shared.motions.poses.get(&bearing.pose);
            let stowed = bearing.gun.or(pose.and_then(|pose| pose.gun)) == Some(Gun::Hidden);
            let motion = pose_row(&mission.shared.motions, bearing.pose.as_str());
            let crouched = pose.is_some_and(|pose| pose.base == Base::Crouch);
            let aim = people.acting.looks.get(&place).copied().map_or(Aim::Stay, Aim::Look);
            people.acting.ephemeral_job.remove(&place);
            people.acting.told.insert(place);
            if crouched {
                people.acting.crouched.insert(place);
            } else {
                people.acting.crouched.remove(&place);
            }
            cut_batch.fresh_player_jobs.insert(place);
            cut_batch.direct_actors.insert(place);
            cut_batch.cut_motions.push(super::teleports::CutMotion {
                command: Command::Stow { place: named(place), stowed },
                bot: None,
            });
            cut_batch.cut_motions.push(super::teleports::CutMotion {
                command: Command::Job { place: named(place), motion },
                bot: None,
            });
            cut_batch.cut_motions.push(super::teleports::CutMotion {
                command: Command::Direct { place: named(place), direction: Some(Direction { aim, crouched }) },
                bot: None,
            });
        }
        true
    }

    /// The man at `place` is to stand elsewhere: the motion of two with an actor that he is in is over, whether it runs or
    /// he is still on his way to it, so that nobody walks back to it from where he is set down.
    pub(in crate::v026g::game) fn teleport_ends_a_hand_over(
        &mut self,
        people: &mut People,
        place: usize,
        batched: Option<&mut Vec<Command>>,
        now: Instant,
    ) {
        let Some(pair) = people.acting.hand_over.as_mut() else { return };
        let man_place = people.men.place_of(pair.man);
        let two = [Some(pair.actor), man_place];
        if pair.cut || !turn_first::cut_by_a_move(pair.taken_on, place, two) {
            return;
        }
        pair.cut = true;
        pair.stand = None;
        let (man, actor, runs) = (pair.man, pair.actor, pair.over.is_some());
        if runs {
            people.acting.ephemeral_job.remove(&actor);
            // Players run pair clips via Command::Job; cast men run them via Command::Motion.
            let c_job = Command::Job { place: named(actor), motion: None };
            let c_mot = man_place.map(|mp| Command::Motion { place: named(mp), motion: None });
            if let Some(cmds) = batched {
                cmds.push(c_job);
                cmds.extend(c_mot);
            } else {
                self.command(people, c_job, now);
                if let Some(c_mot) = c_mot {
                    self.command(people, c_mot, now);
                }
            }
        }
        self.has_new_duties(people, &[man]);
    }

    /// Gives up the actors whom `is_there` does not find, and lets them go in the games: a player's death or
    /// leaving releases nothing by itself.
    fn lets_go_of(&mut self, people: &mut People, is_there: impl Fn(usize) -> bool, now: Instant) {
        for place in people.acting.gives_up(is_there) {
            self.command(people, Command::Direct { place: named(place), direction: None }, now);
        }
    }

    /// The deed, if it is about an actor: true, and it is done. Any other is the caller's.
    pub(in crate::v026g::game) fn actor_deed(&mut self, mission: &Mission, deed: &Deed, at: Duration, now: Instant) -> bool {
        let bots_clock = self.bots_clock(self.clock(now));
        let knows_places = self.walkers.is_some();
        let feet: Vec<Option<Vec3>> = match self.walkers.as_ref() {
            Some(walkers) => {
                let view = walkers.bots.view(&bots_clock);
                view.places.iter().map(|seen| (seen.present && seen.alive).then_some(seen.feet)).collect()
            }
            None => Vec::new(),
        };
        let mut is_done = false;
        self.with_people(|game, people| {
            if knows_places {
                game.lets_go_of(people, |place| feet.get(place).is_some_and(Option::is_some), now);
            }
            is_done = game.does_with_actors(people, mission, deed, &feet, at, now);
        });
        is_done
    }

    /// Runs an actor `Deed::Face` using post-teleport projected feet where available so gaze vectors
    /// match where everyone lands instead of stale pre-teleport coordinates.
    pub(super) fn actor_face_with_feet(
        &mut self,
        people: &mut People,
        mission: &Mission,
        who: &Name,
        what: &Whereabouts,
        projected: &BTreeMap<usize, Vec3>,
        now: Instant,
    ) -> bool {
        let bots_clock = self.bots_clock(self.clock(now));
        let mut feet: Vec<Option<Vec3>> = match self.walkers.as_ref() {
            Some(walkers) => {
                let view = walkers.bots.view(&bots_clock);
                view.places.iter().map(|seen| (seen.present && seen.alive).then_some(seen.feet)).collect()
            }
            None => Vec::new(),
        };
        for (&place, &pos) in projected {
            if let Some(slot) = feet.get_mut(place) {
                *slot = Some(pos);
            } else {
                while feet.len() <= place {
                    feet.push(None);
                }
                feet[place] = Some(pos);
            }
        }
        let deed = Deed::Face { who: who.clone(), at: what.clone() };
        self.does_with_actors(people, mission, &deed, &feet, Duration::ZERO, now)
    }

    fn does_with_actors(&mut self, people: &mut People, mission: &Mission, deed: &Deed, feet: &[Option<Vec3>], at: Duration, now: Instant) -> bool {
        let place_of = |people: &People, name: &Name| people.acting.place(name);
        match deed {
            Deed::Face { who, at: what } => {
                if let Some(actor) = place_of(people, who) {
                    let seen = people.seen_spot(what, feet);
                    if let Some((place, (from, to))) = actor.and_then(|place| Some((place, feet.get(place).copied().flatten().zip(seen)?))) {
                        let crouched = people.acting.crouched.contains(&place);
                        self.direct(people, place, Direction { aim: Aim::Look(gaze(from, to)), crouched }, now);
                    }
                    return true;
                }
                let Whereabouts::At(Spot::Character(other)) = what else { return false };
                let Some(actor) = place_of(people, other) else { return false };
                let man = people.men.place_of(mission.cast.man(who));
                if let (Some(man), Some(actor), Some(walkers)) = (man, actor, self.walkers.as_mut()) {
                    walkers.bots.faces(man, Faced::Man(actor));
                }
                true
            }
            Deed::Act { who, act } => self.actor_works(people, who, act_row(&mission.shared.motions, act.as_str()).map(|(row, _)| row), now),
            Deed::Gesture { who, gesture } => {
                let row = gesture_row(&mission.shared.motions, gesture.gesture.as_str()).map(|(row, _)| row);
                self.actor_works(people, who, row, now)
            }
            // Of a pose an actor takes the gun's way, the stance and the clip, without the way into it.
            Deed::Pose { who, bearing } => {
                let Some(actor) = place_of(people, who) else { return false };
                if let Some(place) = actor {
                    let pose = mission.shared.motions.poses.get(&bearing.pose);
                    let stowed = bearing.gun.or(pose.and_then(|pose| pose.gun)) == Some(Gun::Hidden);
                    self.command(people, Command::Stow { place: named(place), stowed }, now);
                    let motion = pose_row(&mission.shared.motions, bearing.pose.as_str());
                    people.acting.ephemeral_job.remove(&place);
                    self.command(people, Command::Job { place: named(place), motion }, now);
                    let crouched = pose.is_some_and(|pose| pose.base == Base::Crouch);
                    let aim = people.acting.looks.get(&place).copied().map_or(Aim::Stay, Aim::Look);
                    self.direct(people, place, Direction { aim, crouched }, now);
                }
                true
            }
            Deed::Go { who, to, pace: _ } => {
                let Some(actor) = place_of(people, who) else { return false };
                if let (Some(place), Some(row)) = (actor, row_at(mission, to)) {
                    let crouched = people.acting.crouched.contains(&place);
                    self.direct(people, place, Direction { aim: Aim::Walk(row), crouched }, now);
                }
                true
            }
            Deed::Pair(pairing) => self.meets_an_actor(people, mission, pairing, at),
            _ => false,
        }
    }

    pub(super) fn actor_work_cmd(&mut self, people: &mut People, who: &Name, row: Option<mission_rule::MotionRow>) -> Option<(usize, Command)> {
        let actor = people.acting.place(who)?;
        if let (Some(place), Some(motion)) = (actor, row) {
            people.acting.ephemeral_job.insert(place);
            return Some((place, Command::Job { place: named(place), motion: Some(motion) }));
        }
        None
    }

    fn actor_works(&mut self, people: &mut People, who: &Name, row: Option<mission_rule::MotionRow>, now: Instant) -> bool {
        let Some(actor) = people.acting.place(who) else { return false };
        if let (Some(place), Some(motion)) = (actor, row) {
            people.acting.ephemeral_job.insert(place);
            self.command(people, Command::Job { place: named(place), motion: Some(motion) }, now);
        }
        true
    }

    fn meets_an_actor(&mut self, people: &mut People, mission: &Mission, pairing: &Pairing, at: Duration) -> bool {
        let Partners::Men(names) = &pairing.partners else { return false };
        let [first, second] = names.each_ref().map(|name| people.acting.place(name));
        let (man, actor, man_is_first) = match (first, second) {
            (None, Some(actor)) => (&names[0], actor, true),
            (Some(actor), None) => (&names[1], actor, false),
            _ => return false,
        };
        // the story waits for the step's time at the most, and goes on without what nobody can make
        let act = pair_act(&mission.shared.motions, pairing.motion.as_ref(), pairing.thing.as_ref());
        if let (Some(actor), Some(act)) = (actor, act) {
            let man = mission.cast.man(man);
            let until = at.saturating_add(pairing.within.duration());
            let partners = pairing.partners.clone();
            people.acting.hand_over = Some(HandOver { partners, man, actor, man_is_first, act, since: at, until, stand: None, over: None, taken_on: false, cut: false });
        }
        true
    }

    /// The motion of two with an actor that was asked for in the same round as a teleport of either: it is made from
    /// where the two land, and nobody walks into it. `lands`: each place that is moved, where its feet are then and which
    /// way they look.
    pub(super) fn pair_on_the_landing(&self, people: &People, lands: &[(usize, Vec3, f32)]) -> Option<LandedPair> {
        let pair = people.acting.hand_over.as_ref().filter(|pair| !pair.taken_on)?;
        let man_place = people.men.place_of(pair.man)?;
        let lands_at = |place: usize| lands.iter().find(|land| land.0 == place);
        let actor = lands_at(pair.actor)?;
        lands_at(man_place)?;
        let stand = stand_by(&pair.act, pair.man_is_first, actor.1, actor.2);
        let mut places = [named(man_place), named(pair.actor)];
        if !pair.man_is_first {
            places.reverse();
        }
        Some(LandedPair { command: Command::Pair { places, motions: pair.act.rows }, stand, man_place })
    }

    /// The pair's command has gone, to be done by the time `end`: it runs from then on.
    pub(super) fn begins_the_pair_of_a_landing(&mut self, people: &mut People, landed: LandedPair, end: u32, now: Instant) {
        let time = self.clock(now);
        let clock = self.bots_clock(time).clock;
        let Some(pair) = people.acting.hand_over.as_mut() else { return };
        let lasts = u32::try_from(pair.act.lasts.as_millis()).unwrap_or(u32::MAX);
        pair.stand = Some(landed.stand);
        pair.taken_on = true;
        pair.over = Some(pair.since + Duration::from_millis(end.saturating_sub(time).into()) + pair.act.lasts);
        let man = pair.man;
        // he lands at his own point: each game moves him on to the stand, and nobody walks there
        let (at, way) = landed.stand;
        let to = Stand::at([at.x, at.z], yaw_of([way.x, way.z]));
        let ease = Command::Ease { place: named(landed.man_place), to };
        self.command_from(people, ease, end, now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.plays_a_gesture(landed.man_place, clock, end.saturating_add(lasts));
            walkers.bots.stands_fast(landed.man_place, end.saturating_add(lasts));
        }
        self.has_new_duties(people, &[man]);
    }

    /// Takes the motion of two with an actor on: the character to his place, both into it, and out of it.
    pub(in crate::v026g::game) fn go_on_with_actors(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        let at = story.clock().at(time).duration();
        let bots_clock = self.bots_clock(time);
        let mut told = None;
        self.with_people(|game, people| {
            if let Some(walkers) = game.walkers.as_ref() {
                let view = walkers.bots.view(&bots_clock);
                let is_there = |place: usize| view.places.get(place).is_some_and(|seen| seen.present && seen.alive);
                game.lets_go_of(people, is_there, now);
            }
            told = game.hands_over(people, at, &bots_clock, now);
        });
        if let Some(partners) = told {
            story.pair_is_over(&partners, at);
        }
    }

    /// Who the two are, once the story is to go on.
    fn hands_over(&mut self, people: &mut People, at: Duration, bots_clock: &crate::v026g::bots::view::Clock, now: Instant) -> Option<Partners> {
        let mut pair = people.acting.hand_over.take()?;
        let is_lost = people.acting.lost.contains(&pair.actor);
        let view = self.walkers.as_ref()?.bots.view(bots_clock);
        let actor = view.places.get(pair.actor).filter(|seen| seen.present && seen.alive);
        let man_place = people.men.place_of(pair.man);
        let man = man_place.and_then(|place| view.places.get(place)).filter(|seen| seen.alive);
        let is_over = pair.over.is_some_and(|over| at >= over);
        let is_done = is_lost || is_over || at >= pair.until || pair.cut;
        pair.taken_on = true;
        let (Some(actor), Some(man), Some(man_place), false) = (actor, man, man_place, is_done) else {
            self.has_new_duties(people, &[pair.man]);
            return Some(pair.partners);
        };
        let told = people.acting.looks.get(&pair.actor).copied();
        let may_begin = turn_first::may_begin(told, actor.yaw / TAU, at.saturating_sub(pair.since));
        if pair.over.is_none() && may_begin {
            let stand = stand_by(&pair.act, pair.man_is_first, actor.feet, actor.yaw);
            let is_new = pair.stand.is_none_or(|(at, _)| (at - stand.0).length() > AT_M);
            if is_new {
                pair.stand = Some(stand);
                people.acting.hand_over = Some(pair.clone());
                self.has_new_duties(people, &[pair.man]);
            }
            let (there, way) = pair.stand?;
            let off = Vec3::new(man.feet.x - there.x, 0.0, man.feet.z - there.z).length();
            if off <= AT_M && man.speed() <= STANDS_MPS && actor.speed() <= STANDS_MPS {
                let mut places = [named(man_place), named(pair.actor)];
                if !pair.man_is_first {
                    places.reverse();
                }
                let after = self.command(people, Command::Pair { places, motions: pair.act.rows }, now);
                self.eases_onto(people, man_place, Some(pair.actor), there, yaw_of([way.x, way.z]), now);
                if let Some(walkers) = self.walkers.as_mut() {
                    let until = after.saturating_add(u32::try_from(pair.act.lasts.as_millis()).unwrap_or(u32::MAX));
                    walkers.bots.plays_a_gesture(man_place, bots_clock.clock, until);
                    walkers.bots.stands_fast(man_place, until);
                }
                pair.over = Some(at.saturating_add(pair.act.lasts));
            }
        }
        people.acting.hand_over = Some(pair);
        None
    }
}

/// A motion of two that begins on the tick at which its two are set down.
pub(super) struct LandedPair {
    pub(super) command: Command,
    /// Where the character stands for it, and the way he looks.
    stand: (Vec3, Vec3),
    man_place: usize,
}

impl LandedPair {
    pub(super) fn man_place(&self) -> usize {
        self.man_place
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mapdata::Vec3;

    use super::*;

    fn act() -> PairAct {
        let row = mission_rule::MotionRow::new(0).expect("a row");
        PairAct { rows: [row, row], lasts: Duration::from_secs(5), mark: Duration::from_secs(2), apart_m: 0.57, aside_m: 0.15, seated: false, waiting: None }
    }

    #[test]
    fn a_character_stands_to_an_actor_as_the_two_of_the_pair_do_to_each_other() {
        let feet = Vec3::new(2.0, 0.0, 3.0);
        for yaw in [0.0, 1.0, -2.5] {
            for man_is_first in [true, false] {
                let (there, way) = stand_by(&act(), man_is_first, feet, yaw);
                let [x, z] = forward(yaw);
                assert!((way + Vec3::new(x, 0.0, z)).length() < 1e-5, "they face each other");
                let (first, first_way, second) = if man_is_first { (there, way, feet) } else { (feet, -way, there) };
                assert!((first + act().offset(first_way) - second).length() < 1e-5, "{yaw} {man_is_first}");
            }
        }
    }

    #[test]
    fn an_actor_who_was_gone_once_is_told_nothing_more() {
        let name = |word: &str| Name::new(word).expect("a name");
        let mut acting = Acting { actors: vec![3, 0], ..Acting::default() };
        acting.gives_up(|place| place != 0);
        acting.gives_up(|_| true);
        assert_eq!(acting.place(&name("player_1")), Some(Some(3)));
        assert_eq!(acting.place(&name("player_2")), Some(None));
        assert_eq!(acting.place(&name("baker")), None);
    }

    #[test]
    fn a_gaze_goes_the_games_way() {
        let level = gaze(Vec3::ZERO, Vec3::new(0.0, EYES_M, 5.0));
        assert_eq!((level.yaw_turns(), level.pitch_deg()), (0.0, 0.0));
        let at_a_mark = gaze(Vec3::ZERO, Vec3::new(0.0, 0.1, 2.0));
        let at_a_table = gaze(Vec3::ZERO, Vec3::new(0.0, 0.8, 2.0));
        assert!(at_a_mark.pitch_deg() == 0.0 && at_a_table.pitch_deg() < -15.0);
        let to_the_side = gaze(Vec3::ZERO, Vec3::new(-5.0, EYES_M, 0.0));
        assert!((to_the_side.yaw_turns() - 0.25).abs() < 0.01);
    }
}
