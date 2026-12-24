//! A player alone looking for a fight (every place its own side): what a person does alone in a deathmatch, all match long.
//!
//! - **Seek** a known enemy. Among those it knows of it goes for the one worth most ([`Worth`]): the chance that he is still there when
//!   it comes, times the chance to win, less what the walk costs. It changes to another only for one worth more by a margin. One in
//!   sight is closed in on to the distance its gun is good at; the reflex does the shooting. One every map shows staying where he is
//!   (Catch the Artifact's holder) is come at as a person comes at a man in a corner ([`super::at_stay`]).
//! - **Search** round his place when he is not in sight there: Hunt's rings of look spots (`search_area.rs`), less those whose ground it
//!   has seen since. It gives the search up once he is no longer worth it.
//! - **Sweep** when it knows of nobody worth the walk: from look spot to look spot (`ground.rs`), each valued by how long it has not seen
//!   that ground, less the walk. What it does at the match's start and after most kills. While a zone shuts every way on it stays on the
//!   floor it has and asks again: it gives itself up for no other play, which would find no way either.
//!
//! **No piling on one fight**, by two rules, both from what the bot itself heard (no bot counts other bots, nobody tells it anything):
//! a shooter it hears is taken into the choice only after a delay it draws ([`Prowling::think`]), so that a room of bots does not turn on
//! one tick; and a place is worth less the more shooters it has heard there, beyond two ([`crowd`]).
//!
//! It reads no enemy but through its own memory, and nothing that says who is a human. It takes no spot to wait at (no camping), but for
//! the moment it watches a man's place before it goes in to him. The
//! busy ground of the match is left out of the sweep on purpose: the busiest ground a bot knows is where it last fought, and that is
//! where the dead come back. Rank `Fight`; Roam's side-less arm is under it, for a bot with nothing left to fire.

use super::at_stay::{self, AtStay};
use super::goals;
use super::ground::{Eyes, LookSpots, Seen, walks_from};
use super::memo::STOREY_GAP_M;
use super::search_area::{Plan, SEARCH_MAX_M, SPOT_REACH_M, Search, Sensed, go_after, next_spot, search_radius, spot_floor, spot_line, walk_to};
use super::{
    Candidate, Ctx, Family, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, considerations,
};
use crate::v026g::bots::kin;
use crate::v026g::bots::know::{Memory, Source, Track};
use crate::v026g::bots::nav_log;
use crate::v026g::bots::protection::ShotsKnown;
use crate::v026g::bots::reflex::WeaponKind;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::stuck::ByWorlds;
use crate::v026g::bots::tactics::{Tactics, ZoneRule};
use crate::v026g::bots::view::{MatchView, Place, PlaceView};

super::num::numbers! { Prowl {
    /// Inside this of the place it goes to it walks (quiet), farther it runs, metres.
    NEAR_M = 20.0,
    /// How fast a man gets away from the place he was last known at, m/s: he stands, fights and walks on by turns. Some seconds after he
    /// was sensed the memory widens his place by itself too (`Memory::update`). GUESS.
    DRIFT_MPS = 1.5,
    /// The distance a fight is expected at, metres: humans' kills in Free for All are at a median of 13-17 m on every map.
    FIGHT_M = 15.0,
    /// The share of its rounds for a life under which it counts as short of them.
    ROUNDS_ENOUGH = 0.15,
    /// What a second of the walk to an enemy costs.
    WALK_COST = 0.01,
    /// What a point of the danger met on the way costs (`know::RegionField`: a loss 1.5, a heavy hit 0.9, a contact 0.6).
    DANGER_COST = 0.05,
    /// What a lone rule's quarry who is about to win is worth beside another man, in men (`ObjectiveMap::quarry`): half of it from the
    /// start.
    QUARRY = 2.0,
    /// An enemy worth less than this is not set out for.
    SEEK_MIN = 0.05,
    /// Another enemy is gone for instead only when he is worth this much more.
    SWITCH_MARGIN = 0.08,
    /// A shooter heard is taken into the choice this long after his first shot, seconds: drawn between the two.
    HEARD_MIN_S = 0.5,
    HEARD_MAX_S = 3.0,
    /// Shooters heard within this of a place, metres, and within the last so many seconds are shooters there ...
    CROWD_M = 25.0,
    CROWD_S = 10.0,
    /// ... and each beyond the second leaves this share of what the place is worth (1: no such rule).
    CROWD_SHARE = 0.6,
    /// Ground not seen for this long is worth half of what ground never seen is, seconds.
    STALE_S = 30.0,
    /// What a second of the walk to a look spot costs, against ground never seen (1).
    LOOK_WALK_COST = 0.02,
    /// How much of a look spot's value is drawn, so that two bots of one room sweep it in two ways.
    LOOK_DRAW = 0.15,
    /// A look spot is done with once its ground was seen from within this, metres.
    LOOK_DONE_M = 10.0,
    /// Not this much farther in so long, with nobody in sight: it gets nowhere, metres and seconds. The way is Roam's; the time is under
    /// two failed jumps at one rock, 5 to 9 s each: with 10 s half as many more bots stood for 8 s.
    HEADWAY_M = 3.0,
    HEADWAY_S = 6.0,
    /// A man who stays ([`super::super::at_stay`]): from this near him by the walk it goes to a floor that sees his place, metres; one
    /// between so near him and so far from him. GUESS, as the three below.
    AT_STAY_START_M = 40.0,
    AT_STAY_NEAR_M = 3.0,
    AT_STAY_FAR_M = 25.0,
    /// The last so many metres of the walk there, and of the walk in to him after, its view is on his place.
    AT_STAY_LOOK_M = 15.0,
    /// It watches his place for so long, seconds, and goes in then.
    AT_STAY_WATCH_S = 6.0,
}}

/// How many of the best look spots are asked for a way before the bot has nowhere to go.
const LOOKS_ASKED: usize = 24;
/// How many look spots stand for the way on from a place ([`Prowling::ways_off`]).
const LOOKS_OFF: usize = 3;
/// A bot shut in asks for a way on this often, ms.
const ASK_AGAIN_MS: u32 = 2_000;
/// A bot that got nowhere goes back the way it came for so long at most, ms, and so many places back ([`n::HEADWAY_M`] and more apart).
const STEP_BACK_MS: u32 = 5_000;
/// How far a step by the keys alone goes, metres: the stuck watch's own escapes' reach. And how near its end counts as there.
const STEP_OFF_M: f32 = crate::v026g::bots::stuck::ESCAPE_REACH;
const STEP_OFF_REACH_M: f32 = 0.3;
const TRAIL_KEPT: usize = 5;
/// A man no way led to is not gone for again for so long, ms, while he is known within so many metres of where he was: his next step or
/// shot does not open a way. GUESS.
const NO_WAY_MS: u32 = 8_000;
const NO_WAY_M: f32 = 10.0;

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![considerations::personality()],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Prowl,
    family: Family::Push,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    lone: true,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    match cx.me.side {
        Side::Lone(_) => out.extend(cx.candidate(PlayKind::Prowl, TargetRef::None, None)),
        Side::Team(_) => {}
    }
}

/// What a player alone keeps for its Prowl over the runs of the play and over its lives (`plays::memory::BotState`): the ground it has
/// seen, the shooters it has heard, the way it came in this life, and what it did at the last man's stay.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Prowling {
    seen: Seen,
    heard: Vec<Heard>,
    trail: Trail,
    at_stay: Option<Box<AtStay>>,
}

/// Where the bot got to, by its thinks. Kept here and not by what it goes for or by the run of the play: a player alone changes its goal
/// every few seconds, and the stuck watch ends the run of a body at a jump it cannot make as often. It would stand there for a minute,
/// each goal and each run its own few seconds.
#[derive(Clone, Debug, Default, PartialEq)]
struct Trail {
    at: Option<Stay>,
    /// The places before it, the latest last: the way it came.
    before: Vec<Vec3>,
}

/// The bot's stay at the place it got to last ([`n::HEADWAY_M`] on from the one before, across or up or down).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stay {
    at: Vec3,
    /// Its latest think there.
    thought: u32,
    /// How long it has prowled there with nobody in sight, ms, at that think and at the one before.
    tried_ms: u32,
    tried_before_ms: u32,
    seen: ByWorlds,
}

impl Trail {
    /// A think with the body last seen at `feet`, in the world of `world_ms`; `tries`: it has prowled since the last think
    /// ([`Watch::prowls`]), and nobody is in sight. The other time does not count and takes nothing back either.
    fn think(&mut self, (feet, world_ms): (Vec3, u32), tries: bool, now: u32, headway_m: f32) {
        match &mut self.at {
            // Up or down as far is on too: a stair about its well leads a storey on over a few metres of the map.
            Some(stay) if stay.at.distance_xz(feet) < headway_m && (stay.at.y - feet.y).abs() < headway_m => {
                stay.tried_before_ms = stay.tried_ms;
                stay.tried_ms += stay.seen.count(if tries { now.saturating_sub(stay.thought) } else { 0 }, tries, world_ms);
                stay.thought = now;
            }
            at => {
                if let Some(left) = at.replace(Stay { at: feet, thought: now, tried_ms: 0, tried_before_ms: 0, seen: ByWorlds::new(world_ms) }) {
                    self.before.push(left.at);
                    if self.before.len() > TRAIL_KEPT {
                        self.before.remove(0);
                    }
                }
            }
        }
    }

    /// At the think at which it has tried for another `ms` and got nowhere: how many times that is at this place.
    fn gets_nowhere(&self, ms: u32) -> Option<u32> {
        let (stay, ms) = (self.at?, ms.max(1));
        let times = stay.tried_ms / ms;
        (times > stay.tried_before_ms / ms).then_some(times)
    }
}

/// A shooter the bot knows by his shots.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heard {
    who: Place,
    /// From when on his sound is in the bot's choice.
    from: u32,
    /// His latest shot it heard or saw.
    last: u32,
}

/// What a think knows, for [`Prowling::think`].
pub(crate) struct Watch<'a> {
    pub(crate) now: u32,
    pub(crate) view: &'a MatchView,
    pub(crate) me: &'a PlaceView,
    pub(crate) tactics: &'a Tactics,
    pub(crate) memo: &'a super::memo::Memo,
    pub(crate) tuning: &'a super::Tuning,
    pub(crate) memory: &'a Memory,
    pub(crate) shots: &'a ShotsKnown,
    /// The run of this play under way, if any.
    pub(crate) run: Option<&'a State>,
    /// Whether it has meant to get on in one since its last think ([`State::means_to_walk`]): in another play it may stand by its will,
    /// and between two it has none (the pause after the stuck watch ended one).
    pub(crate) prowls: bool,
    /// Its feet in the latest world, and that world's time: between two worlds `me` is the server's own reckoning.
    pub(crate) seen_at: (Vec3, u32),
}

impl Prowling {
    /// A think of a player alone, after its memory took what it sensed: the ground it sees now, and the shooters it hears. One it has
    /// not heard for [`n::CROWD_S`] is heard anew, and taken into the choice after a delay the bot draws.
    pub(crate) fn think(&mut self, watch: &Watch<'_>, rng: &mut Rng) {
        let Watch { now, view, me, tactics, memo, tuning, memory, shots, run, prowls, seen_at } = *watch;
        let eyes = Eyes { me, view_deg: tuning.sense.view_deg, tactics, smoke: view.smoke.veil(view.clock, &tuning.smoke), leaves_s: tuning.sense.leaves_s };
        self.seen.look(memo.look_spots(tactics), &eyes, now);
        let in_sight = memory.tracks().iter().any(|t| t.sight_since.is_some());
        self.trail.think(seen_at, prowls && !in_sight, now, tuning.number(n::HEADWAY_M));
        if let Some(run) = run {
            self.at_stay.clone_from(&run.past().at_stay);
        }
        let fresh_ms = ms(tuning.number(n::CROWD_S));
        self.heard.retain(|h| now <= h.last.saturating_add(fresh_ms));
        for who in memory.tracks().iter().map(|t| t.who) {
            let Some(last) = shots.last(who).filter(|&last| now <= last.saturating_add(fresh_ms)) else {
                continue;
            };
            match self.heard.iter_mut().find(|h| h.who == who) {
                Some(heard) => heard.last = last,
                None => {
                    let delay_s = rng.range(tuning.number(n::HEARD_MIN_S), tuning.number(n::HEARD_MAX_S));
                    self.heard.push(Heard { who, from: now.saturating_add(ms(delay_s)), last });
                }
            }
        }
    }

    /// How often it stepped back from the place it is at, having got nowhere there.
    pub(crate) fn steps_back(&self, tuning: &super::Tuning) -> u32 {
        self.trail.at.map_or(0, |stay| stay.tried_ms / ms(tuning.number(n::HEADWAY_S)).max(1))
    }

    /// Where a way off from `feet` would lead: the places it came by (none at its spawn), and the [`LOOKS_OFF`] nearest look spots over
    /// `past_m` away.
    pub(crate) fn ways_off(&self, memo: &super::memo::Memo, tactics: &Tactics, feet: Vec3, past_m: f32) -> Vec<Vec3> {
        let mut looks: Vec<Vec3> = memo.look_spots(tactics).all().iter().map(|spot| spot.at).filter(|at| at.distance_xz(feet) > past_m).collect();
        looks.sort_by(|a, b| a.distance_xz(feet).total_cmp(&b.distance_xz(feet)));
        self.trail.before.iter().copied().chain(looks.into_iter().take(LOOKS_OFF)).collect()
    }

    /// A new life begins elsewhere: no way it came.
    pub(crate) fn new_life(&mut self) {
        self.trail = Trail::default();
        if let Some(at_stay) = &mut self.at_stay {
            at_stay.new_life();
        }
    }

    /// What it did at the last man's stay.
    #[cfg(test)]
    pub(super) fn at_stay(&self) -> Option<&AtStay> {
        self.at_stay.as_deref()
    }

    /// Whether `track` is in the bot's choice at `now`: a man it only heard, once the delay it drew for him is over.
    fn takes(&self, track: &Track, now: u32) -> bool {
        track.source != Source::Heard || self.heard.iter().all(|h| h.who != track.who || now >= h.from)
    }

    /// Whether `who` shot lately ([`n::CROWD_S`]), as far as the bot heard or saw.
    fn shot_lately(&self, who: Place) -> bool {
        self.heard.iter().any(|h| h.who == who)
    }
}

fn ms(seconds: f32) -> u32 {
    (seconds * 1000.0) as u32
}

/// A man the bot has done with for now, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aside {
    /// Its search of his place ended: till he is sensed anew.
    Searched(Sensed),
    /// It has no way to his place `at`: till `until`, or till he is known elsewhere ([`NO_WAY_M`]).
    NoWay { who: Place, at: Vec3, until: u32 },
}

impl Aside {
    fn no_way(cx: &Ctx, track: &Track) -> Self {
        Self::NoWay { who: track.who, at: track.at, until: cx.now.saturating_add(NO_WAY_MS) }
    }

    /// For this think alone: one in sight may step onto a floor with a way the next moment.
    fn no_way_now(cx: &Ctx, track: &Track) -> Self {
        Self::NoWay { who: track.who, at: track.at, until: cx.now.saturating_add(1) }
    }

    /// Whether it keeps the bot from going for `track` at `now`.
    fn holds(&self, track: &Track, now: u32) -> bool {
        match *self {
            Self::Searched(sensed) => sensed == (track.who, track.time),
            Self::NoWay { who, at, until } => who == track.who && now < until && (track.at - at).length() < NO_WAY_M,
        }
    }
}

/// What the bot has done with so far in this run.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Past {
    /// The men it has done with for now.
    aside: Vec<Aside>,
    /// The look spots it could not get to since it last got to one: not taken again next.
    left: Vec<usize>,
    /// What it did at the last man's stay, in this run and before ([`Prowling`]).
    at_stay: Option<Box<AtStay>>,
}

/// How a bot walks that has nothing to go for from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Walk {
    /// To a floor near by, by a way.
    Way(Vec3),
    /// To a place a step or two off, by the keys alone: every way from here fails its body (a rock whose jumps it does not make).
    /// A body the keys do not get on is caught by the stuck watch, whose hop and step down off a ledge need a body that means to
    /// walk: one that stands for want of a way is never caught.
    Keys { to: Vec3, off_edge: bool },
    /// Nowhere: it stands.
    Stand,
}

/// What the bot does now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Nothing chosen yet: the next step chooses.
    Choose { past: Past },
    /// To a known enemy's place `goal`.
    Seek { who: Place, goal: Vec3, past: Past },
    /// He is in sight: closing in on him, no nearer than the gun likes.
    Fight { who: Place, past: Past },
    /// He stays: to a floor that sees his place, and watching it from there ([`super::at_stay`]).
    AtStay { who: Place, past: Past },
    /// Round the place of one who is not in sight there.
    Search { search: Search, past: Past },
    /// Knowing of nobody worth the walk: to look spot `to` (its place in [`LookSpots::all`]), chosen at `since`.
    Sweep { to: usize, since: u32, past: Past },
    /// Nothing to go for from here: about near by, till it chooses again at `until`. Either no way leads on now (a zone round the
    /// place shuts them for a while), or it got nowhere and steps back the way it came.
    About { walk: Walk, until: u32, past: Past },
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    State::Choose { past: Past { at_stay: cx.bot.prowling.at_stay.clone(), ..Past::default() } }
}

/// What a known enemy is worth going for: `there` (the chance that he is still about his place when the bot comes, `[0, 1]`) times
/// `win` (the chance to win the fight, `[0, 1]`) times `prize` (what his death is worth: 1, more for the rule's quarry), less `cost`
/// (the walk).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Worth {
    there: f32,
    win: f32,
    prize: f32,
    cost: f32,
}

impl Worth {
    fn of(cx: &Ctx, track: &Track) -> Self {
        let num = |number| cx.num(number);
        let walk_s = cx.path_dist(track.at) / cx.tuning.kin.sprint;
        // Where he may be by then grows with the time since he was sensed and the bot's own walk to him: a search covers the inner part.
        let gone_s = cx.now.saturating_sub(track.time) as f32 / 1000.0 + walk_s;
        let off_m = track.error_m + num(n::DRIFT_MPS) * gone_s;
        Self {
            there: crowd(cx, track) * SEARCH_MAX_M / (SEARCH_MAX_M + off_m),
            win: win(cx, track),
            prize: prize(cx, track.who),
            cost: num(n::WALK_COST) * walk_s + num(n::DANGER_COST) * danger_on_the_way(cx, track.at),
        }
    }

    fn net(self) -> f32 {
        self.there * self.win * self.prize - self.cost
    }
}

/// The share of its worth a fight keeps for the shooters the bot heard there: all of it with two, less with each further one.
fn crowd(cx: &Ctx, track: &Track) -> f32 {
    let near = |t: &&Track| t.at.distance_xz(track.at) <= cx.num(n::CROWD_M);
    let shooters = cx.memory.tracks().iter().filter(near).filter(|t| cx.bot.prowling.shot_lately(t.who)).count();
    cx.num(n::CROWD_SHARE).powi(shooters.saturating_sub(2) as i32)
}

/// The chance to win against `track`'s man, `[0, 1]`: the bot's health, rounds and gun against his known wounds and gun, at the distance
/// they would fight at. Even: 0.5, as for a bot whose strike wins: it has no gun to weigh. A gun it does not know counts as one that
/// suits the distance.
fn win(cx: &Ctx, track: &Track) -> f32 {
    if cx.view.objective().wins_by_strike(cx.me) {
        return 0.5;
    }
    let at_m = if track.sight_since.is_some() { track.at.distance_xz(cx.me.feet) } else { cx.num(n::FIGHT_M) };
    let suits = |kind: Option<WeaponKind>| {
        let (low, high) = kind.map_or((0.0, f32::MAX), |kind| cx.tuning.aim.combat.band(kind));
        if at_m < low { at_m / low } else if at_m > high { high / at_m } else { 1.0 }
    };
    let rounds = (cx.bot.ammo.share() / cx.num(n::ROUNDS_ENOUGH)).min(1.0);
    let mine = cx.health() * rounds * suits(cx.bot.weapon);
    let life = cx.view.place(track.who).map_or(0, |p| p.spawned);
    let hurt = cx.team.enemies.wounds.hurt(track.who, life, cx.now, cx.me.place, 0);
    let his = (1.0 - hurt) * suits(cx.team.enemies.weapons.kind(track.who));
    if mine <= 0.0 { 0.0 } else { mine / (mine + his) }
}

/// What the death of `who` is worth, in men: one the rule makes more of counts for more, the nearer he is to winning by it.
fn prize(cx: &Ctx, who: Place) -> f32 {
    let quarry = cx.view.objective().quarry(cx.view, who);
    quarry.map_or(1.0, |progress| 1.0 + cx.num(n::QUARRY) * progress.quarry_share())
}

/// The danger the bot met on the straight way to `to`, a mean over the regions, its last [`n::FIGHT_M`] left out: he himself is there.
fn danger_on_the_way(cx: &Ctx, to: Vec3) -> f32 {
    const STEP_M: f32 = 8.0;
    let (from, grid, regions) = (cx.me.feet, &cx.tactics.world.grid, cx.tactics.regions());
    let way_m = from.distance_xz(to);
    let steps = ((way_m - cx.num(n::FIGHT_M)) / STEP_M).max(0.0) as usize;
    let danger = |k: usize| {
        let at = from + (to - from) * (k as f32 * STEP_M / way_m);
        grid.locate(at, 3.0).map_or(0.0, |node| cx.team.region_danger(regions.of(node)))
    };
    if steps == 0 { 0.0 } else { (1..=steps).map(danger).sum::<f32>() / steps as f32 }
}

/// The enemies the bot may go for, the one worth most first: those it knows of, less the ones it has done with for now and those it heard
/// a moment ago. The man it is `after` stays when he shoots: the delay is for turning to another. A body that wins by the strike leaves
/// out the men Strike could not get at too.
fn known<'a>(cx: &'a Ctx, past: &Past, after: Option<Place>) -> Vec<(&'a Track, Worth)> {
    let no_strike_at = |who: Place| cx.view.objective().wins_by_strike(cx.me) && cx.set_aside(PlayKind::Strike, TargetRef::Place(who));
    let mut known: Vec<(&Track, Worth)> = cx
        .threats()
        .into_iter()
        .filter(|t| (Some(t.who) == after || cx.bot.prowling.takes(t, cx.now)) && !past.aside.iter().any(|a| a.holds(t, cx.now)))
        .filter(|t| !no_strike_at(t.who))
        .map(|t| (t, Worth::of(cx, t)))
        .collect();
    known.sort_by(|a, b| b.1.net().total_cmp(&a.1.net()));
    known
}

impl State {
    /// What it has done with.
    fn past(&self) -> &Past {
        match self {
            Self::Choose { past }
            | Self::Seek { past, .. }
            | Self::Fight { past, .. }
            | Self::AtStay { past, .. }
            | Self::Search { past, .. }
            | Self::Sweep { past, .. }
            | Self::About { past, .. } => past,
        }
    }

    /// The enemy it is after.
    fn after(&self) -> Option<Place> {
        match self {
            Self::Seek { who, .. } | Self::Fight { who, .. } | Self::AtStay { who, .. } => Some(*who),
            Self::Search { search, .. } => Some(search.sensed.0),
            Self::Choose { .. } | Self::Sweep { .. } | Self::About { .. } => None,
        }
    }

    /// Whether it means to get on: it does not while it watches a man's place.
    pub(crate) fn means_to_walk(&self) -> bool {
        match self {
            Self::AtStay { past, .. } => !past.at_stay.as_deref().is_some_and(AtStay::watches),
            Self::Choose { .. } | Self::Seek { .. } | Self::Fight { .. } | Self::Search { .. } | Self::Sweep { .. } | Self::About { .. } => true,
        }
    }
}

/// Whom it goes for: the enemy it is `after`, while he is worth it, or another worth more by a margin; one it is not after yet has to be
/// worth setting out for.
fn target<'a>(cx: &'a Ctx, past: &Past, after: Option<Place>) -> Option<(&'a Track, Worth)> {
    let known = known(cx, past, after);
    let held = known.iter().find(|(t, worth)| Some(t.who) == after && worth.net() > 0.0).copied();
    let best = known.first().filter(|(_, worth)| worth.net() >= cx.num(n::SEEK_MIN)).copied();
    match (held, best) {
        (Some(held), Some(best)) if best.1.net() > held.1.net() + cx.num(n::SWITCH_MARGIN) => Some(best),
        (Some(held), _) => Some(held),
        (None, best) => best,
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    // A bot trying the ways out of a pocket (`escape.rs`) has that for its way on.
    if cx.trapped().is_none()
        && let Some(times) = cx.bot.prowling.trail.gets_nowhere(ms(cx.num(n::HEADWAY_S)))
    {
        *state = step_back(state, times, cx, rng);
    }
    if let State::About { walk, until, .. } = state
        && cx.now < *until
        && !walk.done(cx.me.feet)
        && !cx.threats().iter().any(|t| cx.memory.seen(t.who, cx.now, cx.view.clock).is_some())
    {
        return walk.step(cx, rng);
    }
    // A place searched through, or with no floor to look from, ends one choice and asks for the next: a man each time, so few.
    for _ in 0..3 {
        let mut past = state.past().clone();
        past.aside.retain(|a| cx.memory.tracks().iter().any(|t| a.holds(t, cx.now)));
        let Some((track, worth)) = target(cx, &past, state.after()) else {
            return sweep(state, past, cx, rng);
        };
        if state.after() != Some(track.who) {
            set_out_line(cx, track, worth);
        }
        match go_for(state, past, track, cx) {
            Ok(step) => return step,
            // The sweep under way goes on: a man on a roof heard at each think would else draw it a new goal each time.
            Err(done) => match state {
                State::Sweep { past, .. } => *past = done,
                State::Choose { .. }
                | State::Seek { .. }
                | State::Fight { .. }
                | State::AtStay { .. }
                | State::Search { .. }
                | State::About { .. } => {
                    *state = State::Choose { past: done };
                }
            },
        }
    }
    Step::Continue(Intent::stay())
}

/// It got nowhere for a while: what it went for is set aside, and it goes back the way it came, so that the next goal is not tried
/// through the same place at once: a body still at a spot that failed has no way round it, and the search then drops the rule
/// (`RouteFilter::avoiding`). The second of the `times` at one place and each after it goes by the keys.
fn step_back(state: &State, times: u32, cx: &Ctx, rng: &mut Rng) -> State {
    let mut past = state.past().clone();
    let man = cx.memory.tracks().iter().find(|t| Some(t.who) == state.after());
    past.aside.extend(man.map(|track| Aside::no_way(cx, track)));
    if let State::Sweep { to, .. } = state {
        past.left.push(*to);
    }
    let came_by = || cx.bot.prowling.trail.before.iter().filter_map(|&at| spot_floor(cx, at)).find(|&at| cx.can_go(at));
    let way = if times > 1 { None } else { came_by().or_else(|| shut_in_spot(cx, &walks(cx)?, rng)) };
    let walk = way.map_or_else(|| by_keys(cx, rng), Walk::Way);
    State::About { walk, until: cx.now.saturating_add(STEP_BACK_MS), past }
}

/// A step or two by the keys alone from a place no way leads off: down off its edge where a body lands unhurt on ground the ways go on
/// from, else to a side it walks to in a line, else to any, for the stuck watch; never into a zone that is on but the one it stands in
/// ([`ZoneRule`]).
fn by_keys(cx: &Ctx, rng: &mut Rng) -> Walk {
    const SIDES: u8 = 8;
    let (feet, turn) = (cx.me.feet, rng.range(0.0, std::f32::consts::TAU));
    let to_side = |k: u8| {
        let [x, z] = kin::forward(turn + f32::from(k) * std::f32::consts::TAU / f32::from(SIDES));
        feet + Vec3::new(x, 0.0, z) * STEP_OFF_M
    };
    let lets = |zone: &ZoneRule, to: Vec3| zone.lets_step(cx.tactics, feet, to, cx.now);
    let lands_well = |zone: &ZoneRule, to: Vec3| {
        let fall = cx.tactics.drop_free_step(feet, to);
        fall.is_some_and(|fall| zone.lets_land(cx.tactics, feet, to - Vec3::new(0.0, fall, 0.0), cx.now))
    };
    let (rules, sides) = (ZoneRule::stuck_rules(cx.me.side), (0..SIDES).map(to_side).collect::<Vec<Vec3>>());
    let keys = |off_edge: bool, fits: &dyn Fn(&ZoneRule, Vec3) -> bool| {
        let side = |zone: &ZoneRule| sides.iter().copied().find(|&to| lets(zone, to) && fits(zone, to));
        rules.iter().find_map(side).map(|to| Walk::Keys { to, off_edge })
    };
    let walk = keys(true, &lands_well)
        .or_else(|| keys(false, &|_, to| cx.tactics.clear_line_through_zones(feet, to, cx.bot.map_side, true)))
        .or_else(|| keys(false, &|_, _| true))
        .unwrap_or(Walk::Stand);
    let how = match walk {
        Walk::Keys { to, off_edge: true } => format!("goes by the keys down off its edge to {}", nav_log::at(to)),
        Walk::Keys { to, off_edge: false } => format!("goes by the keys to {}", nav_log::at(to)),
        Walk::Way(_) | Walk::Stand => "stands: every way steps into a zone".to_owned(),
    };
    cx.lines.push(nav_log::Kind::WalkOff, None, format!("{}prowl: no way from {}: {how}", nav_log::PREFIX, nav_log::at(feet)));
    walk
}

impl Walk {
    fn done(self, feet: Vec3) -> bool {
        match self {
            // On its own storey: the places it came by on a stair about its well lie over one another.
            Self::Way(at) => feet.distance_xz(at) <= SPOT_REACH_M && (feet.y - at.y).abs() < STOREY_GAP_M,
            Self::Keys { to, .. } => feet.distance_xz(to) <= STEP_OFF_REACH_M,
            Self::Stand => false,
        }
    }

    /// A step of it. A way the drive finds none for turns into the keys.
    fn step(&mut self, cx: &Ctx, rng: &mut Rng) -> Step {
        if matches!(*self, Self::Way(at) if cx.no_way_lately(at)) {
            *self = by_keys(cx, rng);
        }
        match *self {
            Self::Way(at) => look_on(cx, at),
            Self::Keys { to, off_edge } => {
                let intent = Intent::to(to, Pace::Walk).within(STEP_OFF_REACH_M).straight();
                Step::Continue(if off_edge { intent.off_edge() } else { intent })
            }
            Self::Stand => Step::Continue(Intent::stay()),
        }
    }
}

/// The walks from the bot to every region ([`walks_from`]); none: it stands on no floor.
fn walks(cx: &Ctx) -> Option<Vec<f32>> {
    let regions = cx.tactics.regions();
    cx.tactics.world.grid.locate(cx.me.feet, 1.5).map(|node| walks_from(regions, regions.of(node)))
}

/// A step after `track`'s man. `Err`: done with him for now (kept in the past handed back).
fn go_for(state: &mut State, mut past: Past, track: &Track, cx: &Ctx) -> Result<Step, Past> {
    let stay = cx.team.marked_stay().filter(|stay| stay.who == track.who);
    let in_sight = cx.memory.seen(track.who, cx.now, cx.view.clock).is_some();
    let step = match stay {
        // From where it watches his place it fights him too: the floor under him may be the foot of a drop.
        Some(_) if in_sight => {
            let stands = past.at_stay.as_ref().is_some_and(|at_stay| at_stay.stands_for(track.who, cx.me.feet));
            stands.then(|| Step::Continue(Intent::stay().looking(Look::At(track.at))))
        }
        Some(stay) => past.at_stay.get_or_insert_with(|| Box::new(AtStay::of(stay))).step(stay, cx),
        None => None,
    };
    if let Some(step) = step {
        *state = State::AtStay { who: track.who, past };
        return Ok(step);
    }
    let step = go_to(state, past, track, in_sight, cx)?;
    // In to a man who stays with the view on his place, as far as it does not see him.
    Ok(match stay {
        Some(stay) if !in_sight => at_stay::looking(step, stay, cx),
        _ => step,
    })
}

/// [`go_for`] to his place, or round it where he is not in sight there.
fn go_to(state: &mut State, mut past: Past, track: &Track, in_sight: bool, cx: &Ctx) -> Result<Step, Past> {
    let near_m = cx.num(n::NEAR_M);
    if in_sight {
        let Some(step) = close_in(cx, track) else {
            past.aside.push(Aside::no_way_now(cx, track));
            return Err(past);
        };
        *state = State::Fight { who: track.who, past };
        return Ok(step);
    }
    // On its way to him: the goal stays while he is known about it, so that a sound placed anew at each shot does not draw a new route.
    if let State::Seek { who, goal, past: kept } = state
        && *who == track.who
        && goal.distance_xz(track.at) <= search_radius(track)
        && cx.me.feet.distance_xz(*goal) > search_radius(track)
        && !cx.no_way_lately(*goal)
    {
        kept.at_stay = past.at_stay;
        return Ok(walk_to(cx, *goal, near_m));
    }
    // Searching for him: on, unless he was sensed off the area.
    if let State::Search { search, past: kept } = state
        && search.sensed.0 == track.who
        && !search.left_by(track)
    {
        let smoke = cx.view.smoke.veil(cx.view.clock, &cx.tuning.smoke);
        let eyes = Eyes { me: cx.me, view_deg: cx.tuning.sense.view_deg, tactics: cx.tactics, smoke, leaves_s: cx.tuning.sense.leaves_s };
        search.drop_spots(|at| eyes.see_ground(at));
        kept.at_stay.clone_from(&past.at_stay);
        return next_open_spot(cx, search).map(|at| walk_to(cx, at, near_m)).ok_or_else(|| {
            past.aside.push(Aside::Searched((track.who, track.time)));
            past
        });
    }
    match go_after(cx, track) {
        Plan::Walk(goal) if cx.search_refuses(goal, true) => {
            past.aside.push(Aside::no_way(cx, track));
            Err(past)
        }
        Plan::Walk(goal) => {
            *state = State::Seek { who: track.who, goal, past };
            Ok(walk_to(cx, goal, near_m))
        }
        Plan::Search(mut search) => {
            let Some(at) = next_open_spot(cx, &mut search) else {
                past.aside.push(Aside::no_way(cx, track));
                return Err(past);
            };
            let what = format!("searching round {} ({:.0} m), player {}'s place:", nav_log::at(search.centre), search.radius_m, track.who);
            spot_line(cx, "prowl", &what, search.next, search.spots.len(), at);
            *state = State::Search { search, past };
            Ok(walk_to(cx, at, near_m))
        }
        Plan::Searched(_) => {
            past.aside.push(Aside::no_way(cx, track));
            Err(past)
        }
    }
}

/// The next spot of `search` that the drive's own search would not refuse at once (it ends the play: `think::decide`).
fn next_open_spot(cx: &Ctx, search: &mut Search) -> Option<Vec3> {
    loop {
        let at = next_spot(cx, &search.spots, &mut search.next)?;
        if !cx.search_refuses(at, true) {
            return Some(at);
        }
        search.next += 1;
    }
}

/// An enemy in sight and noticed: nearer, to the distance fights are at as far as the gun in hand likes it, and no nearer. The reflex
/// fights, and takes the legs when it wants them. None: farther than that and no way leads to him; it goes on with something else and
/// shoots as it goes. A body that wins by the strike has no gun to fight with: it goes up to him, or on.
fn close_in(cx: &Ctx, track: &Track) -> Option<Step> {
    let (low, high) = cx.bot.weapon.map_or((0.0, f32::MAX), |kind| cx.tuning.aim.combat.band(kind));
    let near = cx.me.feet.distance_xz(track.at) <= cx.num(n::FIGHT_M).clamp(low, high);
    if near && !cx.view.objective().wins_by_strike(cx.me) {
        return Some(Step::Continue(Intent::stay().looking(Look::At(track.at))));
    }
    let at = spot_floor(cx, track.at).filter(|&at| !cx.search_refuses(at, true))?;
    Some(walk_to(cx, at, cx.num(n::NEAR_M)))
}

/// A step of the sweep: on to the look spot it goes to, or to the next one.
fn sweep(state: &mut State, mut past: Past, cx: &Ctx, rng: &mut Rng) -> Step {
    let spots = cx.memo.look_spots(cx.tactics);
    if let State::Sweep { to, since, .. } = state
        && let Some(spot) = spots.all().get(*to)
    {
        let far = cx.me.feet.distance_xz(spot.at);
        let seen = cx.bot.prowling.seen.last(*to).is_some_and(|at| at >= *since);
        let done = far <= SPOT_REACH_M || (seen && far <= cx.num(n::LOOK_DONE_M));
        if done {
            past.left.clear();
        } else if cx.no_way_lately(spot.at) {
            past.left.push(*to);
        } else {
            return look_on(cx, spot.at);
        }
    }
    let walks = walks(cx);
    let Some(to) = next_look(cx, spots, walks.as_deref(), &past.left, rng) else {
        past.left.clear();
        let way = out_of_pocket(cx, spots).or_else(|| shut_in_spot(cx, &walks?, rng));
        let mut walk = way.map_or(Walk::Stand, Walk::Way);
        let step = walk.step(cx, rng);
        *state = State::About { walk, until: cx.now.saturating_add(ASK_AGAIN_MS), past };
        return step;
    };
    *state = State::Sweep { to, since: cx.now, past };
    look_on(cx, spots.all()[to].at)
}

/// In a pocket of the grid: the nearest look spot, all of them out of it. No link leads there, so no way does ([`Ctx::can_go`]), but for a
/// goal out of the pocket the drive takes the pocket's own ways out (`escape.rs`). None once it has tried them all.
fn out_of_pocket(cx: &Ctx, spots: &LookSpots) -> Option<Vec3> {
    if !cx.in_pocket(cx.me.feet) || cx.trapped().is_some_and(|t| t.gave_up) {
        return None;
    }
    let far = |at: Vec3| at.distance_xz(cx.me.feet);
    spots.all().iter().map(|spot| spot.at).filter(|&at| !cx.no_way_lately(at)).min_by(|&a, &b| far(a).total_cmp(&far(b)))
}

/// Some floor near the bot that it can go to now, drawn: what a bot shut in has of the map.
fn shut_in_spot(cx: &Ctx, walks: &[f32], rng: &mut Rng) -> Option<Vec3> {
    let (grid, regions) = (&cx.tactics.world.grid, cx.tactics.regions());
    let mut near: Vec<(f32, u32)> = (0..regions.len() as u32)
        .filter(|&region| (SPOT_REACH_M..=SEARCH_MAX_M).contains(&walks[region as usize]))
        .map(|region| (rng.range(0.0, 1.0), region))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut floors = near.into_iter().take(LOOKS_ASKED).filter_map(|(_, region)| goals::drive_goal(grid, grid.position(regions.middle(region))));
    floors.find(|&at| cx.can_go(at))
}

/// The walk to a look spot: as Roam's, a run where no danger is known.
fn look_on(cx: &Ctx, at: Vec3) -> Step {
    Step::Continue(Intent::to(at, cx.pace_toward(at)).within(SPOT_REACH_M))
}

/// The look spot worth most that a way leads to, but `left`: how long the bot has not seen its ground, less the walk (`walks`: from the
/// bot to each region; none: it stands on no floor), and a share drawn.
fn next_look(cx: &Ctx, spots: &LookSpots, walks: Option<&[f32]>, left: &[usize], rng: &mut Rng) -> Option<usize> {
    let mut looks: Vec<(f32, usize)> = Vec::with_capacity(spots.all().len());
    for (k, spot) in spots.all().iter().enumerate() {
        let walk_m = walks.map_or(cx.me.feet.distance_xz(spot.at), |walks| walks[spot.region as usize]);
        let draw = rng.range(0.0, cx.num(n::LOOK_DRAW));
        // One at its feet is no walk: it was looked at from here.
        if walk_m.is_finite() && !left.contains(&k) && cx.me.feet.distance_xz(spot.at) > SPOT_REACH_M {
            let stale = cx.bot.prowling.seen.last(k).map_or(1.0, |at| {
                let unseen_s = cx.now.saturating_sub(at) as f32 / 1000.0;
                unseen_s / (unseen_s + cx.num(n::STALE_S))
            });
            looks.push((stale + draw - cx.num(n::LOOK_WALK_COST) * walk_m / cx.tuning.kin.sprint, k));
        }
    }
    looks.sort_by(|a, b| b.0.total_cmp(&a.0));
    looks.into_iter().take(LOOKS_ASKED).map(|(_, k)| k).find(|&k| cx.can_go(spots.all()[k].at))
}

/// The log's line for an enemy set out for (a nav line: the bench's decision hash leaves it out).
fn set_out_line(cx: &Ctx, track: &Track, worth: Worth) {
    let Worth { there, win, prize, cost } = worth;
    cx.lines.push(
        nav_log::Kind::Play,
        None,
        format!(
            "{}prowl: goes for player {} at {} ({:?} {:.1} s ago), worth {:.2}: there {there:.2}, wins {win:.2}, prize {prize:.1}, cost {cost:.2}",
            nav_log::PREFIX,
            track.who,
            nav_log::at(track.at),
            track.source,
            cx.now.saturating_sub(track.time) as f32 / 1000.0,
            worth.net(),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::ground::LookSpot;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::geom::yaw_to;
    use crate::v026g::bots::know::Percept;
    use crate::v026g::bots::objective::{LoneMode, TeamMode};
    use crate::v026g::bots::view::{LoneShown, Mode, Standing};

    /// The bot of place 0 at `feet`, a player alone, on the field.
    fn alone(feet: Vec3) -> Scenario {
        let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        s.weapon = Some(WeaponKind::Rifle);
        s.bot(0, 0, feet);
        s
    }

    /// A living man at `place`, standing at `feet`, whom the bot does not know of.
    fn man(s: &mut Scenario, place: Place, feet: Vec3) {
        s.human(place, 1, feet);
    }

    /// The field with deadly zones in a ring round `middle`, 6 m from it: always on until a test says else.
    fn ringed(middle: Vec3) -> std::sync::Arc<mapdata::World> {
        use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
        use crate::v026g::bots::tactics::tests::{field_with, solo_points};
        field_with(|map| {
            solo_points(map);
            // Each side's middle, from the ring's, and its half sizes.
            for (x, z, half_x, half_z) in [(0.0, -7.0, 8.0, 1.0), (0.0, 7.0, 8.0, 1.0), (-7.0, 0.0, 1.0, 8.0), (7.0, 0.0, 1.0, 8.0)] {
                let (center, half) = (middle + Vec3::new(x, 1.0, z), Vec3::new(half_x, 1.5, half_z));
                map.zones.push(Zone {
                    kind: ZoneKind::Damage,
                    name: "shock".into(),
                    team: -1,
                    position: center,
                    protection: None,
                    damage_type: "shock".into(),
                    damage: None,
                    shapes: vec![Shape { kind: ShapeKind::Box, center, rotation: Rotation::IDENTITY, half }],
                });
            }
        })
    }

    /// The bot senses the man at `who`: where, how, and whether he shot.
    fn sensed(s: &mut Scenario, who: Place, at: Vec3, source: Source, shot: bool) {
        let now = s.view.clock;
        s.memory.update(&[Percept { who, at, error_m: 1.0, time: now, source, busy: shot }], now, |_| 0, 5_000, 20_000);
    }

    /// What a think of the bot's begins with: it looks and hears. `run`: the run it has been in since the last think.
    fn watch(s: &mut Scenario, shots: &ShotsKnown, rng: &mut Rng, run: Option<&State>) {
        let prowls = run.is_some_and(State::means_to_walk);
        let mut prowling = std::mem::take(&mut s.prowling);
        let watch = Watch { now: s.view.clock, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, memo: &s.memo, tuning: &s.tuning, memory: &s.memory, shots, run, prowls, seen_at: (s.view.places[0].feet, s.view.clock) };
        prowling.think(&watch, rng);
        s.prowling = prowling;
    }

    /// `ms` in which the bot stands, in another play or in none, with a think each 250 ms.
    fn stand(s: &mut Scenario, shots: &ShotsKnown, rng: &mut Rng, ms: u32) {
        for _ in 0..ms / 250 {
            watch(s, shots, rng, None);
            s.view.clock += 250;
        }
    }

    /// A think of the bot's and a step, `ms` long: it walks straight to where the step sends it, at 5 m/s, and looks that way.
    fn think(s: &mut Scenario, shots: &ShotsKnown, state: &mut State, rng: &mut Rng, ms: u32) -> Step {
        // A run begins with the choice.
        watch(s, shots, rng, Some(&*state).filter(|state| !matches!(state, State::Choose { .. })));
        let step = step(state, TargetRef::None, &s.cx(0), rng);
        let me = &mut s.view.places[0];
        if let Step::Continue(Intent { go: Go::To { at, .. }, .. }) = step {
            let (far, walk) = (me.feet.distance_xz(at), 5.0 * ms as f32 / 1000.0);
            me.yaw = yaw_to(me.feet, at);
            me.feet = if far <= walk { at } else { me.feet + (at - me.feet) * (walk / far) };
        }
        s.view.clock += ms;
        s.memory.update(&[], s.view.clock, |_| 0, 5_000, 20_000);
        step
    }

    /// Where a step sends the bot.
    fn goal(step: &Step) -> Vec3 {
        match step {
            Step::Continue(Intent { go: Go::To { at, .. }, .. }) => *at,
            other => panic!("it stands: {other:?}"),
        }
    }

    /// A player alone is offered it over Roam, a dry one Roam alone; a bot of a team never.
    #[test]
    fn it_is_a_player_alones_play_and_a_dry_bots_never() {
        let offered = |s: &Scenario| s.candidates(0).iter().map(|c| c.kind).collect::<Vec<_>>();
        let mut s = alone(Vec3::new(30.0, 0.0, 30.0));
        man(&mut s, 1, Vec3::new(50.0, 0.0, 30.0));
        assert_eq!(offered(&s), [PlayKind::Prowl, PlayKind::Roam]);
        s.dry = true;
        assert_eq!(offered(&s), [PlayKind::Roam]);
        let mut team = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        team.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
        team.human(1, 1, Vec3::new(50.0, 0.0, 30.0));
        assert!(!offered(&team).contains(&PlayKind::Prowl));
    }

    /// Knowing of nobody it never stands: it goes from look spot to look spot, sees the whole field, and comes back to the ground it
    /// has not seen for the longest.
    #[test]
    fn with_nobody_known_it_sweeps_the_whole_map_and_never_stands() {
        let mut s = alone(Vec3::new(30.0, 0.0, 30.0));
        man(&mut s, 1, Vec3::new(50.0, 0.0, 5.0));
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        let mut goals: Vec<Vec3> = Vec::new();
        for _ in 0..400 {
            let at = goal(&think(&mut s, &shots, &mut state, &mut rng, 250));
            if goals.last() != Some(&at) {
                goals.push(at);
            }
        }
        let spots = s.memo.look_spots(&s.tactics).all();
        assert!(spots.len() >= 4, "{spots:?}");
        for (k, spot) in spots.iter().enumerate() {
            assert!(s.prowling.seen.last(k).is_some(), "{spot:?} never seen; walked {goals:?}");
            assert!(!s.tactics.in_spawn_area(spot.at, None), "{spot:?} is by a spawn point");
        }
        assert!(goals.len() >= 8, "it went on: {goals:?}");
        assert!(goals.iter().any(|g| g.x < 38.0) && goals.iter().any(|g| g.x > 42.0), "both sides of the wall: {goals:?}");
    }

    /// A look spot it faces in the open is seen by the next think, and one with a smoke cloud before it is not.
    #[test]
    fn the_ground_behind_smoke_is_not_seen() {
        use crate::v026g::bots::smoke::{Cloud, Clouds, MatchMs, Placed, SmokeGrenade};
        let looked = |smoke: bool| {
            let mut s = alone(Vec3::new(10.0, 0.0, 34.0));
            let spots = s.memo.look_spots(&s.tactics).all().to_vec();
            // Sixteen metres off a look spot, on the field and with nothing between.
            let off = [(16.0, 0.0), (-16.0, 0.0), (0.0, 16.0), (0.0, -16.0)];
            let in_line = |spot: &LookSpot| {
                let from = off.map(|(x, z)| spot.at + Vec3::new(x, 0.0, z));
                let up = Vec3::new(0.0, 1.5, 0.0);
                from.into_iter().find(|at| (3.0..77.0).contains(&at.x) && (3.0..37.0).contains(&at.z) && s.tactics.sees(*at + up, spot.at + up))
            };
            let (k, me) = spots.iter().enumerate().find_map(|(k, spot)| Some((k, in_line(spot)?))).expect("a look spot in the open");
            s.view.places[0].feet = me;
            s.view.places[0].yaw = yaw_to(me, spots[k].at);
            if smoke {
                let shape = SmokeGrenade::RDG_M.cloud;
                let pours = MatchMs(s.view.clock - 5_000);
                let centre = me + (spots[k].at - me) * 0.5;
                let thrown = MatchMs(pours.0 - shape.fuse_ms);
                s.view.smoke = Clouds::new(vec![Cloud { by: 1, side: Side::Lone(1), placed: Placed::Arc, centre, thrown, pours, shape }]);
            }
            let mut prowling = Prowling::default();
            let shots = ShotsKnown::default();
            let (view, tactics, memo, tuning, memory) = (&s.view, &s.tactics, &s.memo, &s.tuning, &s.memory);
            prowling.think(&Watch { now: view.clock, view, me: &view.places[0], tactics, memo, tuning, memory, shots: &shots, run: None, prowls: false, seen_at: (view.places[0].feet, view.clock) }, &mut Rng::new(1));
            prowling.seen.last(k).is_some()
        };
        assert!(looked(false), "in the open");
        assert!(!looked(true), "behind the cloud");
    }

    /// Shut in by zones that are on for now (level_03's antenna building): it keeps its play and walks about the floor it has, and is off
    /// once they let it.
    #[test]
    fn shut_in_it_walks_about_the_floor_it_has_until_a_way_opens() {
        use crate::v026g::bots::anomalies::Control;
        use crate::v026g::bots::hazards::Activity;
        let mut s = alone(Vec3::new(30.0, 0.0, 32.0));
        s.play_on(ringed(Vec3::new(30.0, 0.0, 32.0)));
        let opens = s.view.clock + 30_000;
        for zone in &mut s.tactics.hazards.zones {
            zone.control = Control::Timer;
            zone.activity = Activity::Spans(vec![(0, opens)]);
        }
        man(&mut s, 1, Vec3::new(50.0, 0.0, 5.0));
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        let inside = |at: Vec3| (24.0..36.0).contains(&at.x) && (26.0..38.0).contains(&at.z);
        let mut walked = 0.0;
        while s.view.clock < opens - 5_000 {
            let from = s.view.places[0].feet;
            think(&mut s, &shots, &mut state, &mut rng, 250);
            assert!(inside(s.view.places[0].feet), "into the zones: {state:?}");
            walked += s.view.places[0].feet.distance_xz(from);
        }
        assert!(walked > 25.0, "{walked} m in 25 s: {state:?}");
        while inside(s.view.places[0].feet) {
            assert!(s.view.clock < opens + 10_000, "still there: {state:?}");
            think(&mut s, &shots, &mut state, &mut rng, 250);
        }
    }

    /// Held where it is (a jump its body does not make): after six seconds it goes back the way it came, whatever it went
    /// for meanwhile, and not to the same look spot after.
    #[test]
    fn getting_nowhere_it_goes_back_the_way_it_came_and_then_elsewhere() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        let mut came: Vec<Vec3> = Vec::new();
        while came.len() < 16 {
            came.push(s.view.places[0].feet);
            think(&mut s, &shots, &mut state, &mut rng, 250);
        }
        let (held, from) = (s.view.places[0].feet, s.view.clock);
        let mut wanted = None;
        let back = loop {
            think(&mut s, &shots, &mut state, &mut rng, 250);
            s.view.places[0].feet = held;
            match state {
                State::Sweep { to, .. } => wanted = Some(to),
                State::About { walk: Walk::Way(to), .. } => break to,
                ref other => panic!("{other:?}"),
            }
        };
        let after = s.view.clock - from;
        assert!((5_500..=7_000).contains(&after), "{after} ms");
        assert!(back.distance_xz(held) >= 3.0 && came.iter().any(|at| at.distance_xz(back) < 2.0), "from {held:?} to {back:?}, came by {came:?}");
        let next = loop {
            think(&mut s, &shots, &mut state, &mut rng, 250);
            if let State::Sweep { to, .. } = state {
                break to;
            }
        };
        assert_ne!(Some(next), wanted, "to the same look spot at once");
    }

    /// Down a stair about its well it gets on, though the map shows it at one spot; hopping on that spot it does not.
    #[test]
    fn down_a_stair_about_its_well_it_gets_on() {
        let steps_back = |height: fn(u32) -> f32| {
            let mut trail = Trail::default();
            let at = |now: u32| Vec3::new(12.0 + (now as f32 / 1_000.0).sin(), height(now), 35.0 + (now as f32 / 1_000.0).cos());
            (0..80).map(|k| k * 250).any(|now| {
                trail.think((at(now), now), true, now, 3.0);
                trail.gets_nowhere(6_000).is_some()
            })
        };
        assert!(!steps_back(|now| 28.0 - now as f32 / 1_000.0), "a metre down a second");
        assert!(steps_back(|now| if now % 1_000 < 500 { 28.0 } else { 29.0 }), "hops");
    }

    /// Under the place it goes back to, on the storey below, it is not there yet.
    #[test]
    fn the_way_back_ends_on_its_own_storey() {
        let to = Vec3::new(12.0, 28.0, 35.0);
        let done = |down: f32| Walk::Way(to).done(to + Vec3::new(1.0, -down, 0.0));
        assert!(done(0.0) && done(1.0), "a step or two under it");
        assert!(!done(3.0), "a storey under it");
    }

    /// Its first two steps of getting nowhere, the body held at `held` whatever it does: how it walks in each.
    fn walks_when_held(s: &mut Scenario, held: Vec3) -> [Walk; 2] {
        let (mut state, mut rng, shots) = (start(TargetRef::None, &s.cx(0), &mut Rng::new(1)), Rng::new(7), ShotsKnown::default());
        let mut next = || {
            for _ in 0..100 {
                let was = matches!(state, State::About { .. });
                think(s, &shots, &mut state, &mut rng, 250);
                s.view.places[0].feet = held;
                if let (false, State::About { walk, .. }) = (was, &state) {
                    return *walk;
                }
            }
            panic!("it never gave up: {state:?}");
        };
        [next(), next()]
    }

    /// Where the way back gets it nowhere either (every way off is a jump its body gave up), it goes by the keys, so that the stuck
    /// watch has a body that means to walk.
    #[test]
    fn still_there_after_it_stepped_back_it_goes_by_the_keys() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let [first, second] = walks_when_held(&mut s, Vec3::new(12.0, 0.0, 35.0));
        assert!(matches!(first, Walk::Way(_)), "{first:?}");
        assert!(matches!(second, Walk::Keys { off_edge: false, .. }), "{second:?}");
    }

    /// Where it knows of no floor to go to at all it stands, and that counts as getting nowhere too: it goes by the keys.
    #[test]
    fn with_no_way_anywhere_it_stands_and_then_goes_by_the_keys() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let floors: Vec<Vec3> = (0..=80).flat_map(|x| (0..=40).map(move |z| Vec3::new(x as f32, 0.0, z as f32))).collect();
        let (mut state, mut rng, shots) = (start(TargetRef::None, &s.cx(0), &mut Rng::new(1)), Rng::new(7), ShotsKnown::default());
        let (held, from) = (s.view.places[0].feet, s.view.clock);
        let mut stood = false;
        while !matches!(state, State::About { walk: Walk::Keys { .. }, .. }) {
            assert!(s.view.clock < from + 8_000, "it stands: {state:?}");
            s.no_way_to = floors.iter().map(|&at| (at, s.view.clock + 1_000)).collect();
            think(&mut s, &shots, &mut state, &mut rng, 250);
            s.view.places[0].feet = held;
            stood |= matches!(state, State::About { walk: Walk::Stand, .. });
        }
        assert!(stood, "{state:?}");
    }

    /// The ways off a place: back by where it came from, and on to the nearest look spots that are some way off; at its spawn those alone.
    #[test]
    fn the_ways_off_are_its_trail_and_the_nearest_look_spots() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let feet = s.view.places[0].feet;
        let spawned = s.prowling.ways_off(&s.memo, &s.tactics, feet, 15.0);
        assert_eq!(spawned.len(), LOOKS_OFF);
        assert!(spawned.iter().all(|at| at.distance_xz(feet) > 15.0), "{spawned:?}");
        let farthest = spawned.iter().map(|at| at.distance_xz(feet)).fold(0.0, f32::max);
        let nearer = s.memo.look_spots(&s.tactics).all().iter().filter(|spot| (15.0..farthest).contains(&spot.at.distance_xz(feet))).count();
        assert!(nearer < LOOKS_OFF, "{nearer} are nearer than one of {spawned:?}");
        let (mut state, mut rng, shots) = (start(TargetRef::None, &s.cx(0), &mut Rng::new(1)), Rng::new(7), ShotsKnown::default());
        for _ in 0..8 {
            think(&mut s, &shots, &mut state, &mut rng, 250);
        }
        let there = s.view.places[0].feet;
        let walked = s.prowling.ways_off(&s.memo, &s.tactics, there, 15.0);
        assert!(walked.len() > LOOKS_OFF && walked[0].distance_xz(feet) < 3.0, "{walked:?}");
    }

    /// The same on a top 3 m up: down off its edge, not along it; and not into a zone that is on under it.
    #[test]
    fn on_a_ledge_with_no_way_it_steps_down_off_the_edge() {
        use crate::v026g::bots::tactics::tests::{field_with_solids, solo_points};
        use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
        let top = crate::v026g::bots::body::tests::floor(30.0, 0.0, 40.0, 40.0, 3.0);
        let feet = Vec3::new(31.0, 3.0, 10.0);
        let walks = |zone_below: bool| {
            let mut s = alone(feet);
            s.tactics = Tactics::new(
                field_with_solids(&top, |map| {
                    solo_points(map);
                    if zone_below {
                        let (center, half) = (Vec3::new(25.0, 1.0, 20.0), Vec3::new(5.0, 1.0, 20.0));
                        map.zones.push(Zone {
                            kind: ZoneKind::Damage,
                            name: "shock".into(),
                            team: -1,
                            position: center,
                            protection: None,
                            damage_type: "shock".into(),
                            damage: None,
                            shapes: vec![Shape { kind: ShapeKind::Box, center, rotation: Rotation::IDENTITY, half }],
                        });
                    }
                }),
                1.0,
            );
            man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
            walks_when_held(&mut s, feet)
        };
        let [_, down] = walks(false);
        assert!(matches!(down, Walk::Keys { to, off_edge: true } if to.x < 30.0), "{down:?}");
        let [_, kept] = walks(true);
        assert!(!matches!(kept, Walk::Keys { off_edge: true, .. }), "into the zone: {kept:?}");
    }

    /// Beside a wall it goes by the keys along it or away from it, not at it.
    #[test]
    fn by_the_keys_it_does_not_push_at_a_wall() {
        // The field's wall stands across x = 40 up to z = 25.
        let s = alone(Vec3::new(39.0, 0.0, 10.0));
        for seed in 0..32 {
            let walk = by_keys(&s.cx(0), &mut Rng::new(seed));
            assert!(matches!(walk, Walk::Keys { to, off_edge: false } if to.x < 40.0), "{walk:?}");
        }
    }

    /// Held in a slow zone it goes by the keys as anywhere, on the zone's own floors, never on into a deadly one beside it.
    #[test]
    fn in_a_zone_it_goes_by_the_keys_too() {
        use crate::v026g::bots::tactics::tests::{box_zone, field_with, solo_points};
        let mut s = alone(Vec3::new(24.0, 0.0, 20.0));
        s.play_on(field_with(|map| {
            solo_points(map);
            map.zones.push(box_zone("slow", Vec3::new(20.0, 0.0, 20.0), Vec3::new(5.0, 1.0, 10.0), 0.02));
            map.zones.push(box_zone("deadly", Vec3::new(30.0, 0.0, 20.0), Vec3::new(4.0, 1.0, 10.0), 1.0));
        }));
        for seed in 0..32 {
            let walk = by_keys(&s.cx(0), &mut Rng::new(seed));
            assert!(matches!(walk, Walk::Keys { to, off_edge: false } if to.x < 25.6), "{walk:?}");
        }
    }

    /// A bot that stood in another play (it healed, or lay at a trap) does not go back the way it came at Prowl's first step.
    #[test]
    fn the_time_it_stood_in_another_play_is_no_getting_nowhere() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let (mut rng, shots) = (Rng::new(7), ShotsKnown::default());
        stand(&mut s, &shots, &mut rng, 15_000);
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert!(matches!(state, State::Sweep { .. }), "{state:?}");
    }

    /// Thinks of the bot held where it is, its run at `state`, till it steps back or `ms` are over: how long it was, ms, and whether it did.
    fn held_for(s: &mut Scenario, shots: &ShotsKnown, state: &mut State, rng: &mut Rng, ms: u32) -> (u32, bool) {
        let (held, from) = (s.view.places[0].feet, s.view.clock);
        while s.view.clock < from + ms && !matches!(state, State::About { .. }) {
            think(s, shots, state, rng, 250);
            s.view.places[0].feet = held;
        }
        (s.view.clock - from, matches!(state, State::About { .. }))
    }

    /// The stuck watch ends the run of a body at a jump it does not make after a few seconds, and the next begins after a pause: it steps
    /// back all the same once it has tried for as long as in one run.
    #[test]
    fn runs_that_end_stuck_count_together_as_getting_nowhere() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let (mut rng, shots, mut tried) = (Rng::new(7), ShotsKnown::default(), 0);
        for run in 0.. {
            assert!(run < 5, "never back: tried for {tried} ms");
            let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
            let (ms, back) = held_for(&mut s, &shots, &mut state, &mut rng, 2_500);
            tried += ms;
            if back {
                assert!(run > 0);
                break;
            }
            stand(&mut s, &shots, &mut rng, 3_000);
        }
        assert!((5_500..=8_000).contains(&tried), "{tried} ms");
    }

    /// A man in sight stops its clock of getting nowhere (it fights) and does not set it back.
    #[test]
    fn a_man_in_sight_does_not_set_its_clock_of_getting_nowhere_back() {
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        let him = Vec3::new(12.0, 0.0, 5.0);
        man(&mut s, 1, him);
        let (mut rng, shots) = (Rng::new(7), ShotsKnown::default());
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        let held = s.view.places[0].feet;
        assert_eq!(held_for(&mut s, &shots, &mut state, &mut rng, 4_000), (4_000, false));
        for _ in 0..40 {
            sensed(&mut s, 1, him, Source::Seen, false);
            think(&mut s, &shots, &mut state, &mut rng, 250);
            s.view.places[0].feet = held;
            assert!(!matches!(state, State::About { .. }), "{state:?}");
        }
        s.memory = Memory::default();
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        let (ms, back) = held_for(&mut s, &shots, &mut state, &mut rng, 4_000);
        assert!(back && ms >= 1_000, "{ms} ms: {state:?}");
    }

    /// In a pit no link leads out of every look spot is refused. It goes for one all the same, so that the drive tries the pit's ways out,
    /// and for none once they are all tried.
    #[test]
    fn in_a_pocket_it_means_to_get_out() {
        use super::super::collect::tests::pit_world;
        use crate::v026g::bots::escape::Trapped;
        use crate::v026g::bots::tactics::tests::solo_points;
        let feet = Vec3::new(32.0, -3.0, 20.0);
        let mut s = alone(feet);
        let world = pit_world(3.0);
        let mut map = world.map.clone();
        solo_points(&mut map);
        s.play_on(std::sync::Arc::new(mapdata::World::assemble(map, world.grid.clone(), world.sight.clone())));
        man(&mut s, 1, Vec3::new(75.0, 0.0, 5.0));
        let in_pit = |at: Vec3| (30.0..34.0).contains(&at.x) && (18.0..22.0).contains(&at.z);
        let (mut rng, shots) = (Rng::new(7), ShotsKnown::default());
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        assert!(s.cx(0).in_pocket(feet));
        for _ in 0..40 {
            let at = goal(&think(&mut s, &shots, &mut state, &mut rng, 250));
            assert!(!in_pit(at), "{at:?}");
            s.view.places[0].feet = feet;
            // As the drive says from its first try on.
            s.tactics.escapes.set_trapped_for_test(0, Some(Trapped { since: s.view.clock, gave_up: false, shut: None }));
        }
        s.tactics.escapes.set_trapped_for_test(0, Some(Trapped { since: s.view.clock, gave_up: true, shut: None }));
        state = start(TargetRef::None, &s.cx(0), &mut rng);
        for _ in 0..40 {
            let step = think(&mut s, &shots, &mut state, &mut rng, 250);
            s.view.places[0].feet = feet;
            assert!(!matches!(step, Step::Continue(Intent { go: Go::To { at, .. }, .. }) if !in_pit(at)), "{step:?}");
        }
    }

    /// The enemy worth most: the nearer of two equal ones; the one it goes for stays its choice until another is worth more by the margin.
    #[test]
    fn it_goes_for_the_enemy_worth_most_and_does_not_flip() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let (near, far) = (Vec3::new(50.0, 0.0, 35.0), Vec3::new(73.0, 0.0, 35.0));
        man(&mut s, 1, far);
        man(&mut s, 2, near);
        sensed(&mut s, 1, far, Source::Heard, false);
        sensed(&mut s, 2, near, Source::Heard, false);
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert!(matches!(state, State::Seek { who: 2, .. }), "{state:?}");
        // A third, a little nearer than the second: not worth the change.
        let third = Vec3::new(31.0, 0.0, 17.0);
        man(&mut s, 3, third);
        sensed(&mut s, 3, third, Source::Heard, false);
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert!(matches!(state, State::Seek { who: 2, .. }), "{state:?}");
        // The bot hurt him badly: he is.
        for k in 0..3 {
            s.team.enemies.wounds.landed(3, 0, 0.3, 0, s.view.clock + k);
        }
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert!(matches!(state, State::Seek { who: 3, .. }), "{state:?}");
    }

    /// A shooter it only hears is taken into the choice after a delay drawn from the bot's own numbers, not at once.
    #[test]
    fn a_shot_heard_is_gone_for_after_a_delay_the_bot_draws() {
        let after = |seed: u64| {
            let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
            let at = Vec3::new(52.0, 0.0, 35.0);
            man(&mut s, 1, at);
            let (mut state, mut rng, mut shots) = (State::Choose { past: Past::default() }, Rng::new(seed), ShotsKnown::default());
            let from = s.view.clock;
            for _ in 0..100 {
                sensed(&mut s, 1, at, Source::Heard, true);
                shots.fired(1, s.view.clock);
                think(&mut s, &shots, &mut state, &mut rng, 100);
                if matches!(state, State::Seek { who: 1, .. }) {
                    return s.view.clock - 100 - from;
                }
            }
            panic!("never gone for: {state:?}");
        };
        let delays: Vec<u32> = (1..=8).map(after).collect();
        assert!(delays.iter().all(|&d| (500..=3_100).contains(&d)), "{delays:?}");
        assert!(delays.iter().min() < delays.iter().max(), "each its own: {delays:?}");
    }

    /// The delay is for a new choice: the man it goes for already stays its choice when he fires.
    #[test]
    fn the_man_it_goes_for_stays_its_choice_when_he_shoots() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let at = Vec3::new(65.0, 0.0, 35.0);
        man(&mut s, 1, at);
        let (mut state, mut rng, mut shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        sensed(&mut s, 1, at, Source::Heard, false);
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert!(matches!(state, State::Seek { who: 1, .. }), "known by a step: {state:?}");
        for _ in 0..12 {
            sensed(&mut s, 1, at, Source::Heard, true);
            shots.fired(1, s.view.clock);
            think(&mut s, &shots, &mut state, &mut rng, 250);
            assert!(matches!(state, State::Seek { who: 1, .. }), "he shoots: {state:?}");
        }
    }

    /// Searching round one man's place it goes on to another worth more, by that man's own place.
    #[test]
    fn another_man_is_not_looked_for_by_the_first_ones_spots() {
        let mut s = alone(Vec3::new(26.0, 0.0, 35.0));
        let place = Vec3::new(50.0, 0.0, 34.0);
        man(&mut s, 1, Vec3::new(5.0, 0.0, 5.0));
        s.memory.update(&[Percept { who: 1, at: place, error_m: 12.0, time: s.view.clock, source: Source::Heard, busy: false }], s.view.clock, |_| 0, 5_000, 20_000);
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        for _ in 0..40 {
            think(&mut s, &shots, &mut state, &mut rng, 250);
            if matches!(state, State::Search { .. }) {
                break;
            }
        }
        assert!(matches!(&state, State::Search { search, .. } if search.sensed.0 == 1), "{state:?}");
        // Another, wounded, heard inside the area.
        let him = place + Vec3::new(4.0, 0.0, 0.0);
        man(&mut s, 2, him);
        for k in 0..3 {
            s.team.enemies.wounds.landed(2, 0, 0.3, 0, s.view.clock + k);
        }
        sensed(&mut s, 2, him, Source::Heard, false);
        think(&mut s, &shots, &mut state, &mut rng, 250);
        assert_eq!(state.after(), Some(2), "{state:?}");
    }

    /// A place where it heard four shooters is worth less than one with a single shooter as far off.
    #[test]
    fn a_crowded_fight_is_worth_less() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let at = Vec3::new(52.0, 0.0, 35.0);
        for who in 1..=4 {
            man(&mut s, who, at);
        }
        let worth = |s: &mut Scenario, shooters: Place| {
            s.memory = Memory::default();
            s.prowling = Prowling::default();
            let mut shots = ShotsKnown::default();
            for who in 1..=shooters {
                sensed(s, who, at, Source::Heard, true);
                shots.fired(who, s.view.clock);
            }
            think(s, &shots, &mut State::Choose { past: Past::default() }, &mut Rng::new(3), 0);
            let cx = s.cx(0);
            Worth::of(&cx, cx.memory.tracks().iter().find(|t| t.who == 1).expect("heard")).there
        };
        let (one, two, three, four) = (worth(&mut s, 1), worth(&mut s, 2), worth(&mut s, 3), worth(&mut s, 4));
        assert_eq!(one, two, "he and one more are no crowd");
        assert!((three / two - 0.6).abs() < 1e-3 && (four / two - 0.36).abs() < 1e-3, "{two} {three} {four}");
    }

    /// Of two men known alike the nearer is gone for, unless the farther has the battery one strike from the win.
    #[test]
    fn the_rules_quarry_is_worth_a_longer_way() {
        let goes_for = |far_mans_kills: u8| {
            let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
            s.view.mode = Mode::Lone(LoneMode::ArmsRace);
            s.view.standing = Standing::Lone(LoneShown::Race { to_battery: 30, ladder_kills: vec![0, far_mans_kills, 29] });
            for (who, x) in [(1, 73.0), (2, 50.0)] {
                man(&mut s, who, Vec3::new(x, 0.0, 35.0));
                sensed(&mut s, who, Vec3::new(x, 0.0, 35.0), Source::Heard, false);
            }
            let mut state = State::Choose { past: Past::default() };
            think(&mut s, &ShotsKnown::default(), &mut state, &mut Rng::new(7), 250);
            state.after()
        };
        assert_eq!(goes_for(29), Some(2));
        assert_eq!(goes_for(30), Some(1));
    }

    /// A way it met danger on costs more than the same way without.
    #[test]
    fn danger_met_on_the_way_makes_a_man_worth_less() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let at = Vec3::new(73.0, 0.0, 35.0);
        man(&mut s, 1, at);
        sensed(&mut s, 1, at, Source::Heard, false);
        let worth = |s: &Scenario| {
            let cx = s.cx(0);
            Worth::of(&cx, &cx.memory.tracks()[0])
        };
        let before = worth(&s);
        let now = s.view.clock;
        let hits = [(Vec3::new(46.0, 0.0, 35.0), now - 200), (Vec3::new(52.0, 0.0, 35.0), now - 100)];
        s.team.combat.region_field.update(&s.tactics, now, &[], &[], &[], &hits);
        let after = worth(&s);
        assert_eq!((before.there, before.win, before.prize), (after.there, after.win, after.prize));
        assert!(after.cost > before.cost, "{before:?} {after:?}");
    }

    /// Not where he was known: it looks round the place, spot by spot, and goes on with its sweep once it has seen it all. It never
    /// stands and never goes back to the same sensing.
    #[test]
    fn a_man_gone_is_searched_for_round_his_place_and_then_let_go() {
        let mut s = alone(Vec3::new(26.0, 0.0, 35.0));
        let place = Vec3::new(50.0, 0.0, 34.0);
        man(&mut s, 1, Vec3::new(5.0, 0.0, 5.0));
        sensed(&mut s, 1, place, Source::Heard, false);
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        let mut did: Vec<&str> = Vec::new();
        for _ in 0..60 {
            goal(&think(&mut s, &shots, &mut state, &mut rng, 250));
            let now = match state {
                State::Choose { .. } => "choose",
                State::Seek { .. } => "seek",
                State::Fight { .. } => "fight",
                State::AtStay { .. } => "at a stay",
                State::Search { .. } => "search",
                State::Sweep { .. } => "sweep",
                State::About { .. } => "about",
            };
            if did.last() != Some(&now) {
                did.push(now);
            }
        }
        assert_eq!(did, ["seek", "search", "sweep"]);
    }

    /// A man no way leads to (on a roof: here inside a ring of zones that stay on), heard again at each think: the sweep goes on to its look
    /// spot and is not drawn anew at each sound of him: it leaves one for the next only from as near as it is done with it. In sight of
    /// him it does not stand either.
    #[test]
    fn a_man_no_way_leads_to_does_not_turn_the_sweep() {
        let roof = Vec3::new(60.0, 0.0, 30.0);
        let mut s = alone(Vec3::new(12.0, 0.0, 35.0));
        s.play_on(ringed(roof));
        man(&mut s, 1, roof);
        let done_m = s.tuning.number(n::LOOK_DONE_M);
        // In 6 s it does not come within the distance it fights at.
        for (source, thinks) in [(Source::Heard, 60), (Source::Seen, 24)] {
            s.view.places[0].feet = Vec3::new(12.0, 0.0, 35.0);
            let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
            // The look spot it went to after the last think, and the thinks it went to one.
            let (mut going, mut swept, mut walked): (Option<usize>, u32, f32) = (None, 0, 0.0);
            for k in 0..thinks {
                // Each sound of him is placed a little off the last.
                sensed(&mut s, 1, roof + Vec3::new((k % 3) as f32 - 1.0, 0.0, 0.0), source, false);
                let from = s.view.places[0].feet;
                think(&mut s, &shots, &mut state, &mut rng, 250);
                walked += s.view.places[0].feet.distance_xz(from);
                let goes = if let State::Sweep { to, .. } = state { Some(to) } else { None };
                if let (Some(left), Some(next)) = (going, goes)
                    && left != next
                {
                    let short = from.distance_xz(s.memo.look_spots(&s.tactics).all()[left].at);
                    assert!(short <= done_m, "{source:?}, think {k}: from look spot {left}, still {short} m off, to {next}");
                }
                (going, swept) = (goes, swept + u32::from(goes.is_some()));
            }
            assert!(swept > thinks / 2, "{source:?}: it swept in {swept} of {thinks} thinks: {state:?}");
            assert!(walked > 0.7 * thinks as f32, "{source:?}: {walked} m in {thinks} thinks: {state:?}");
        }
    }

    /// The same gun in both hands is an even fight: a bot reads its own and another's alike. A Winchester has a sniper's class and iron
    /// sights, and at 15 m the two readings are far apart.
    #[test]
    fn the_same_winchester_in_both_hands_is_an_even_fight() {
        use survarium::v026g::cowboy::Variation;
        use survarium::v026g::twist::Armed;
        use crate::v026g::bots::side::Side;
        let mut bots = crate::v026g::bots::tests::in_a_match_of(Armed::Cowboy(Variation::WinchesterAndColt), &[Side::Lone(0), Side::Lone(1)]);
        // The world shows his gun, as it is read of a live match and in the bench.
        let his = bots.bots[1].as_ref().expect("a bot").reflex.held_gun();
        assert_eq!(his.item, "winchester_1894");
        bots.set_weapon(1, Some(WeaponKind::of_gun(his)));

        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let him = Vec3::new(45.0, 0.0, 35.0);
        man(&mut s, 1, him);
        sensed(&mut s, 1, him, Source::Seen, false);
        s.weapon = bots.bots[0].as_ref().expect("a bot").weapon(&bots.features.weapons, &s.tuning);
        s.team.enemies.weapons.learn(1, bots.features.weapons[1], s.view.clock);
        let chance = win(&s.cx(0), &s.memory.tracks()[0]);
        assert!((chance - 0.5).abs() < 1e-6, "{chance}, {:?} against {:?}", s.weapon, bots.features.weapons[1]);
    }

    /// With the battery that wins Arms Race in its hands it never stands to face a man in sight: it goes up to him, and has nothing to do
    /// with one Strike could not get at.
    #[test]
    fn a_body_that_wins_by_the_strike_never_stands_to_face() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        s.view.mode = Mode::Lone(LoneMode::ArmsRace);
        let him = Vec3::new(40.0, 0.0, 35.0);
        man(&mut s, 1, him);
        sensed(&mut s, 1, him, Source::Seen, false);
        let step = |s: &Scenario| {
            let cx = s.cx(0);
            close_in(&cx, &cx.memory.tracks()[0])
        };
        assert!(matches!(step(&s), Some(Step::Continue(Intent { go: Go::Stay, .. }))), "with a gun it stands and shoots");
        s.view.places[0].carried = Carried::Battery(0);
        assert!(goal(&step(&s).expect("a way")).distance_xz(him) < 1.0, "{:?}", step(&s));
        let known_men = |s: &Scenario, aside: &[(PlayKind, TargetRef, u32)]| {
            let mut cx = s.cx(0);
            cx.bot.set_aside = aside;
            known(&cx, &Past::default(), None).len()
        };
        let aside = [(PlayKind::Strike, TargetRef::Place(1), s.view.clock + 5_000)];
        assert_eq!((known_men(&s, &[]), known_men(&s, &aside)), (1, 0));
        s.view.places[0].carried = Carried::Nothing;
        assert_eq!(known_men(&s, &aside), 1, "a gun's rung");
    }

    /// One in sight is closed in on to the distance fights are at, and faced there.
    #[test]
    fn a_man_in_sight_is_closed_in_on_and_then_faced() {
        let mut s = alone(Vec3::new(30.0, 0.0, 35.0));
        let him = Vec3::new(65.0, 0.0, 35.0);
        man(&mut s, 1, him);
        let (mut state, mut rng, shots) = (State::Choose { past: Past::default() }, Rng::new(7), ShotsKnown::default());
        let mut last = Step::Continue(Intent::stay());
        for _ in 0..40 {
            sensed(&mut s, 1, him, Source::Seen, false);
            last = think(&mut s, &shots, &mut state, &mut rng, 250);
        }
        let far = s.view.places[0].feet.distance_xz(him);
        assert!((13.0..=15.0).contains(&far), "{far}");
        assert!(matches!(last, Step::Continue(Intent { go: Go::Stay, look: Look::At(at), .. }) if at == him), "{last:?}");
    }
}
