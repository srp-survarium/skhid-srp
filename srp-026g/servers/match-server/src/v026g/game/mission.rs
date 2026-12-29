//! A mission's people in its match: what a world shows of them, and what the games are told so that they come in.

mod actors;
mod blame;
mod camp;
mod commands;
mod doors;
mod ease;
mod far_return;
mod hunt;
mod motions;
mod pairs;
mod posture;
mod quarry;
mod returns;
mod seated;
mod shown;
mod night;
mod worn;
mod switched;
pub(super) mod teleports;
mod thing;

pub(super) use thing::KeptThing;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ::mission::borrowed::Screen;
use ::mission::cast::{Changed, Man, Routine};
use ::mission::words::{Alert, Bark, GoPace, Noise, Relation, Word, WornThing};
use ::mission::map::Position;
use ::mission::shared::Bearing;
use ::mission::story::{BlastHarm, CarryTo, DoorWord, Order, Treats};
use ::mission::{Arrival, Company, Drawn, Mission, Name, Seconds, Who};
use mapdata::{Vec3, World};
use mission_rule::{Comes, Command, Heard, Life, MotionRow, PLACES, Place, SoundKind, Stance, State, TrapRow, Utterance, Value, Verdict};
use session::v026g::pvb;
use srp_validate::goggles::Switched;
use survarium::v026g::match_msgs::snapshot::Rules;

use commands::{Commanded, named, settled};
use doors::{Doors, HandDoes, ManNow};
use hunt::Hunting;
use posture::{Posture, Stows};
use quarry::Quarries;
use shown::ShownTargets;
use night::ToldNightVision;
use worn::ToldWorn;
use switched::SwitchedEffects;
use thing::{CarriedThing, Destination};

use super::ambush::InAmbush;
use super::driven::Walkers;
use super::reentry::EntryWait;
use super::story::Story;
use super::{Game, Settings, TICK_MS, TooLate};
use crate::v026g::beyond::Beyond;
use crate::v026g::bots::{Bots, Carry, CarryTask, CarryWay, Does, Duty, Ground, Job, Means, Post, Remembered, STANDS_MPS, Strike, Told};
use crate::v026g::bots::kin::forward;
use crate::v026g::bots::view::{MatchView, ThingStrike};
use crate::v026g::missions::ambush::Ambushes;
use crate::v026g::missions::{LyingThings, work_row};
use mission_run::carried::Things;
use mission_run::doors::DoorNow;
use crate::v026g::missions::story_clock::{StoryClock, StoryTime};
use crate::v026g::missions::{Claims, Spare};
use crate::v026g::missions::unseen::{Sight, can_be_at, goes_on, on_map, position, sees};
use mission_run::run::Plan;
use mission_run::refuge::Muster;
use mission_run::speech::Voiced;
use mission_run::watch::{Handled, ToldAFriend};
use mission_run::scene_hold::{Held, SceneHold};
use mission_run::word::{Friend, FriendWord, Orders};
use crate::v026g::missions::{
    APART, Asked, Bodies, InSteps, Calm, CalmHappens, CalmLook, Entry, Fallen, Far, Field, Footing, Guards, InsideLook, Lending, MenInPlaces, News, OnGuard, Posts, Presence, Seats,
    Looked, Meetings, Missed, Radio, ReliefLook, Reliefs, RollCalls, Said, Stands, Wave, BotNumbers, bots, comes_to, goes_to, laid_at_the_start, life_at, pairs,
    way_out,
    middle_of, posts_at_start, blast_of_step, smokes_at, sound_of_bell, sound_of_step, spots, starts_at, is_unwatched, who_wakes,
};
use crate::v026g::registry::Formed;
use crate::v026g::shown::{Body, Shown};

/// So near to the spot of his post a man stands at it.
const AT_POST_M: f32 = 1.5;
/// How far ahead a man whom a short scene holds where it took him looks, metres.
const SCENE_LOOKS_M: f32 = 20.0;
/// So near to the holder of a round the man who relieves him has come.
const MEET_M: f32 = 3.5;
/// And no higher or lower than this: there, and at a spot of his own.
const MEET_HEIGHT_M: f32 = 2.0;

/// Whether a man whose feet are here has come so near to a place, on its floor.
fn is_near(feet: Vec3, place: Vec3, metres: f32) -> bool {
    feet.distance_xz(place) <= metres && (feet.y - place.y).abs() <= MEET_HEIGHT_M
}

/// The people of a mission, each told by his place in its list ([`::mission::cast::Cast::men`]).
pub(super) struct People {
    mission: Arc<Drawn>,
    standing: Standing,
    /// They are laid with the match's first round, after its men are let in.
    traps: Vec<TrapRow>,
    /// When the games were told to lay them, by the match's clock.
    traps_laid_ms: u32,
    lying_things: LyingThings,
    /// None: the mission has not come to a checkpoint.
    traps_then: Option<TrapsThen>,
    /// The thing that is carried, if the mission has one.
    thing: Option<CarriedThing>,
    doors: Doors,
    /// The work of whose hands the games were told of last, by place.
    at_work: BTreeMap<usize, MotionRow>,
    /// The motions of two that the story has asked for.
    meetings: Meetings,
    teleporting: teleports::Teleporting,
    /// The players who are actors of a short scene.
    acting: actors::Acting,
    /// For a man who is to come to it in a player's steps.
    in_steps: InSteps,
    /// After a restart, until a player has set out.
    muster: Muster,
    /// The wait has ended, and those who waited have not been told yet.
    has_mustered: bool,
    men: MenInPlaces,
    lending: Lending,
    /// Who of the living may give up his body, and when.
    far: Far,
    /// What the man knew who has given up his body, until he has one again.
    remembered: BTreeMap<usize, Remembered>,
    numbers: BotNumbers,
    commanded: Commanded,
    /// The row of the pose that the games were last told a man takes, by his place. None: they were told of no pose of his, or
    /// something of him since that ends it or plays over it.
    posed: BTreeMap<usize, MotionRow>,
    /// The pose's row that each man was told who made a motion on his seat and sits on since, by his place.
    sat_through: BTreeMap<usize, MotionRow>,
    stows: Stows,
    /// The stop of his round at which each man who stands at one was last seen, by his place.
    at_stops: BTreeMap<usize, Vec3>,
    /// The newest world, until it has been looked at.
    news: Option<Trusted>,
    /// What the newest trusted world in which the rule read shows the players.
    view_seen: Option<mission_rule::View>,
    /// For tests: how many commands the games did not get, and were sent again.
    #[cfg(test)]
    commands_lost: usize,
    /// How often the run has begun anew. A world whose rule has had fewer restarts shows the run that ended.
    restarts: u8,
    /// The players who lie, by the newest trusted world in which the rule read, each with where.
    lying: BTreeMap<usize, Position>,
    /// The players whom that world's rule has let the game kill.
    killed: BTreeSet<usize>,
    /// The places that have a medkit by the last world that the match trusts.
    medkits: BTreeSet<usize>,
    sight: Sight,
    /// What the story's steps have said of how enemies treat friends of the players.
    treats: BTreeMap<Name, Treats>,
    /// How sides stand to each other where the story's steps have changed it.
    relations: Changed,
    /// The targets that the world shows.
    shown: ShownTargets,
    /// Its lamps, fires and smokes.
    switched: SwitchedEffects,
    night_vision: ToldNightVision,
    worn: ToldWorn,
}

/// How it stands with the people at a moment of their mission: all that is the mission's own of it. Which places they have, what their
/// games were told and what a player sees are the match's. What they wait for is kept in the story's time ([`StoryClock`]), so that an
/// earlier moment can be put back with the clock set back to it; the ticks at which a man was told to come in and came in are the
/// match's, as the worlds are.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Standing {
    bodies: Bodies,
    /// What the story has ordered each man, whether he has come yet or not. None: he lives his own life.
    orders: Vec<Orders>,
    /// The characters whom the short scene that is shown holds.
    scene_hold: SceneHold<(Vec3, f32)>,
    /// How the cast and the story have each man hold himself, by the mission's list.
    postures: Vec<Posture>,
    /// Where each man has his post. None: he has had none yet, goes a round or goes with somebody.
    stands_at: Vec<Option<Vec3>>,
    /// Who has which post of the mission's sites.
    holders: Posts,
    /// The groups that stay on guard.
    guards: Guards,
    /// None: the match has not begun to play.
    roll_calls: Option<RollCalls>,
    /// The changes of guard. None: the match has not begun to play.
    reliefs: Option<Reliefs>,
    /// The pastimes at the sites' gatherings.
    calm: Calm,
    /// What the groups were told of those whom they are to go at.
    quarries: Quarries,
    /// Which ambushes are sprung, and what their men do.
    ambushes: Ambushes,
    /// What the men who hunt the thing's carrier are told. None: nobody hunts.
    hunting: Option<Hunting>,
    /// Who is of another group than his own by now, as the cast has it too ([`::mission::Cast::join`]).
    joined: BTreeMap<usize, Name>,
    /// The story has ended the fight.
    fight_over: bool,
    /// Who sits where.
    seats: Seats,
}

impl Standing {
    /// As the mission begins in the match with this id.
    fn begin(mission: &Drawn, match_id: u32) -> Standing {
        let (holders, men) = (posts_at_start(mission), mission.cast.men().len());
        Standing {
            bodies: Bodies::begin(mission, &holders),
            orders: vec![Orders::default(); men],
            scene_hold: SceneHold::default(),
            postures: mission.cast.men().iter().map(|man| Posture::at_start(man.character.and_then(|character| character.starts.as_ref()))).collect(),
            stands_at: vec![None; men],
            holders,
            guards: Guards::default(),
            roll_calls: None,
            reliefs: None,
            calm: Calm::of(mission, match_id),
            quarries: Quarries::default(),
            ambushes: Ambushes::default(),
            hunting: None,
            joined: BTreeMap::new(),
            fight_over: false,
            seats: Seats::of_men(men),
        }
    }

    /// As a restart puts it back, taken at the story's time `at`. Every field is named: a new one has to be decided here.
    fn as_kept(&self, mission: &Mission, at: StoryTime) -> Standing {
        let Standing { bodies, orders, stands_at, holders, guards, roll_calls, reliefs, calm, quarries, ambushes, postures, hunting: _, joined, fight_over, seats, scene_hold: _ } = self;
        Standing {
            bodies: bodies.as_kept(),
            orders: orders.clone(),
            stands_at: stands_at.clone(),
            holders: holders.clone(),
            guards: guards.clone(),
            roll_calls: roll_calls.as_ref().map(|calls| calls.as_kept(mission, at)),
            reliefs: reliefs.clone(),
            calm: calm.clone(),
            quarries: quarries.as_kept(),
            ambushes: ambushes.as_kept(),
            postures: postures.clone(),
            // Where the thing was known is of the run that ends: the hunters are told anew where it is.
            hunting: None,
            joined: joined.clone(),
            fight_over: *fight_over,
            seats: seats.clone(),
            // no scene is on when a run begins anew
            scene_hold: SceneHold::default(),
        }
    }
}

/// Which traps lay armed at the last checkpoint. The worlds come seconds behind the match, so the server reads it from
/// the first world of the checkpoint's time or later. A trap that goes off or is disarmed between the two is taken for
/// one that was gone before.
#[derive(Clone)]
enum TrapsThen {
    /// No world of the time `from` or later has come.
    Awaited { from: u32 },
    Armed(Vec<TrapRow>),
}

/// A mission's men as the radio reaches them.
struct OnAir<'a> {
    people: &'a People,
    bots: &'a Bots,
    story: Option<&'a Story>,
}

impl OnAir<'_> {
    /// Those of the group who are in the match and live: each with where he stands and how worried he is.
    fn men(&self, group: &Name) -> impl Iterator<Item = (usize, Vec3, Alert)> {
        let men = self.people.mission.cast.men().into_iter().enumerate();
        let men: Vec<usize> = men.filter(|(_, man)| man.group == group).map(|(man, _)| man).collect();
        men.into_iter().filter_map(|man| {
            let (stands, alert) = self.bots.on_watch(self.people.men.place_of(man)?)?;
            Some((man, stands, alert))
        })
    }
}

impl Radio for OnAir<'_> {
    fn works(&self, at: &Name) -> bool {
        self.story.is_none_or(|story| story.has_radio_at(at))
    }

    fn callers(&self, group: &Name, at: &Name) -> Vec<usize> {
        let radio = self.people.mission.map.points[at].position;
        let is_free = |(man, _, alert): &(usize, Vec3, Alert)| self.people.is_free(*man) && *alert <= Alert::Wary;
        let away = |(_, stands, _): &(usize, Vec3, Alert)| position(*stands).distance(radio);
        let mut free: Vec<(usize, Vec3, Alert)> = self.men(group).filter(is_free).collect();
        free.sort_by(|one, other| away(one).total_cmp(&away(other)));
        free.into_iter().map(|(man, ..)| man).collect()
    }

    fn is_there(&self, man: usize) -> Option<bool> {
        self.bots.is_at_the_radio(self.people.men.place_of(man)?)
    }

    /// Whoever fights has no hand free.
    fn group(&self, group: &Name) -> Asked {
        if let Some((man, ..)) = self.men(group).find(|(.., alert)| *alert < Alert::Fighting) {
            return Asked::Answers(man);
        }
        let of_it = self.people.mission.cast.men().into_iter().enumerate().filter(|(_, man)| man.group == group);
        let of_it: Vec<usize> = of_it.map(|(man, _)| man).collect();
        // Who has given up his body lives, far from here: the group that he is of is not silent but away.
        let is_away = of_it.iter().any(|&man| self.people.standing.bodies.is_away(man));
        let mut was_there = of_it.iter().map(|&man| self.people.presence(man) == Presence::Dead || self.people.standing.bodies.has_body(man));
        if !is_away && was_there.any(|was| was) { Asked::IsSilent } else { Asked::IsNotHere }
    }
}

/// A world that the match trusts.
struct Trusted {
    time: u32,
    /// By the match's places.
    shown: Vec<Shown>,
    /// The places that are in the match, as a mask. At any other the world shows nobody, whatever it has there: he may
    /// have been let in and have got lost on the way.
    in_match: u32,
    /// The mission's rule. None: it did not read.
    rule: Option<State>,
}

impl Trusted {
    fn has(&self, place: usize) -> bool {
        self.in_match >> place & 1 == 1
    }

    fn of(&self, place: usize) -> Shown {
        let shown = self.shown.get(place).filter(|_| self.has(place));
        shown.copied().unwrap_or(Shown::Unseen)
    }

    fn stands(&self, place: usize) -> Stands {
        match self.of(place) {
            _ if !self.has(place) => Stands::Nowhere,
            Shown::Unseen => Stands::Unread,
            Shown::Dead => Stands::Dead,
            Shown::Alive(body) => Stands::At(position(feet(&body))),
        }
    }

    /// The living body of this place. None: he is dead, or the world does not say it.
    fn body(&self, place: usize) -> Option<Body> {
        match self.of(place) {
            Shown::Alive(body) => Some(body),
            Shown::Dead | Shown::Unseen => None,
        }
    }
}

impl People {
    /// Of the match `formed`, which plays this mission.
    pub(super) fn of(mission: Arc<Drawn>, mut men: MenInPlaces, numbers: BotNumbers, formed: &Formed, settings: &Settings) -> People {
        let standing = Standing::begin(&mission, formed.match_id);
        let tables = match &formed.beyond {
            Beyond::Mission { tables, .. } => Some(Arc::clone(tables)),
            Beyond::Plain | Beyond::Range(_) => None,
        };
        for (man, why) in standing.bodies.out() {
            log::info!("Match {:#x}: the mission's man {man} is not in yet: {why}", formed.match_id);
        }
        let mut lending = Lending::among(mission.cast.men().len());
        let start_now = Instant::now();
        let places: Vec<usize> = men.bodies().collect();
        for place in places {
            match men.man_at(place) {
                Some(man) if standing.bodies.presence(man) == Presence::Awaited => {
                    // Vacate before marking vacant so own_place stays preserved for lending.offers() reclamation
                    // without risking double-lending while the owner is still awaited.
                    men.vacate(man);
                    lending.leaves(place, start_now);
                }
                None => lending.leaves(place, start_now),
                Some(_) => {}
            }
        }
        People {
            commanded: Commanded::default(),
            posed: BTreeMap::new(),
            sat_through: BTreeMap::new(),
            stows: Stows::default(),
            meetings: Meetings::default(),
            teleporting: Default::default(),
            acting: Default::default(),
            at_stops: BTreeMap::new(),
            traps: laid_at_the_start(&mission).collect(),
            traps_laid_ms: 0,
            lying_things: LyingThings::of(&mission),
            traps_then: None,
            thing: CarriedThing::of(&mission),
            doors: Doors::of(&mission, tables.clone()),
            at_work: BTreeMap::new(),
            shown: ShownTargets::of(&mission, tables),
            switched: SwitchedEffects::of(&mission),
            night_vision: ToldNightVision::default(),
            worn: ToldWorn::default(),
            in_steps: InSteps::of(&mission),
            muster: Muster::default(),
            has_mustered: false,
            standing,
            lending,
            far: Far::of(mission.head.distances, mission.cast.men().len()),
            remembered: BTreeMap::new(),
            mission,
            men,
            numbers,
            news: None,
            view_seen: None,
            #[cfg(test)]
            commands_lost: 0,
            restarts: 0,
            lying: BTreeMap::new(),
            killed: BTreeSet::new(),
            medkits: BTreeSet::new(),
            sight: Sight::of(settings.maps.clone(), pvb::bot_project(formed.played.map()), formed.match_id),
            treats: BTreeMap::new(),
            relations: Changed::new(),
        }
    }

    /// Tells the bots how enemies treat each of the mission's people now.
    fn treats_them(&self, walkers: &mut Walkers) {
        for man in 0..self.mission.cast.men().len() {
            if let Some(place) = self.men.place_of(man) {
                walkers.bots.treat(place, self.treated(man));
            }
        }
    }

    /// What the targets that the world shows have taken since the last call, by the worlds that the match trusts.
    pub(super) fn take_shot_targets(&mut self) -> Vec<(Name, u32)> {
        self.shown.take()
    }

    /// The players' hits on things since the last call, as the bots are to hear them at `time` of their clock.
    pub(super) fn take_struck_things(&mut self, time: u32) -> Vec<ThingStrike> {
        self.shown.take_struck(time)
    }

    /// A world that the match trusts, of this time: each place as it shows it, and its rules.
    pub(super) fn world(&mut self, time: u32, shown: Vec<Shown>, rules: &Rules, armed: &[TrapRow]) {
        // The run that ended: its squad, still down there, is nobody's any more.
        if rules.own.mission().is_some_and(|rule| rule.restarts() < self.restarts) {
            return;
        }
        if matches!(self.traps_then, Some(TrapsThen::Awaited { from }) if time >= from) {
            self.traps_then = Some(TrapsThen::Armed(armed.to_vec()));
        }
        if let Some(rule) = rules.own.mission() {
            let places = shown.iter().enumerate();
            let places = places.filter(|&(place, _)| matches!(rule.stance(named(place)), Stance::Down { .. }));
            self.lying = places
                .filter_map(|(place, shown)| match shown {
                    Shown::Alive(body) => Some((place, position(feet(body)))),
                    Shown::Dead | Shown::Unseen => None,
                })
                .collect();
            self.killed = (0..shown.len()).filter(|&place| matches!(rule.stance(named(place)), Stance::Dying)).collect();
        }
        if let Some(rule) = rules.own.mission() {
            self.shown.seen(&rule);
            self.doors.seen(&rule);
            self.switched.seen(rule.restarts());
            self.night_vision.seen(rule.restarts());
            self.worn.seen(rule.restarts());
            self.lying_things.seen(rule.restarts());
        }
        // Before the thing is looked at anew: whoever takes it up was at it where it lay.
        let lies = self.thing.as_ref().and_then(CarriedThing::lies);
        for (place, shown) in shown.iter().enumerate() {
            let at = match shown {
                _ if rules.timelimit.players_mask >> place & 1 == 0 => None,
                Shown::Alive(body) => Some(feet(body)),
                Shown::Dead => None,
                Shown::Unseen => continue,
            };
            let is_player = self.men.man_at(place).is_none();
            if let Some(at) = at.filter(|_| is_player)
                && self.muster.sees(place, at.to_array())
            {
                self.has_mustered = true;
            }
            self.in_steps.sees(&self.mission.map, place, at, is_player, lies);
        }
        if let (Some(thing), Some(rule)) = (self.thing.as_mut(), rules.own.mission()) {
            thing.seen(&rule, rules.own.thing_position().map(|[x, y, z]| position(Vec3::new(x, y, z))));
        }
        let has_one = |shown: &Shown| matches!(shown, Shown::Alive(body) if body.medkit);
        self.medkits = shown.iter().enumerate().filter(|(_, shown)| has_one(shown)).map(|(place, _)| place).collect();
        self.teleporting.saw(time);
        if let Some(rule) = rules.own.mission() {
            self.view_seen = rule.view().map(|(view, _)| view);
        }
        self.news = Some(Trusted {
            time,
            shown,
            in_match: rules.timelimit.players_mask,
            rule: rules.own.mission(),
        });
    }

    /// The mission has come to a checkpoint at `time` of the match, `at` of the story's: how it stands with the people,
    /// as a restart puts it back. `is_start`: it is where the mission begins, and every trap lies.
    pub(super) fn keep(&mut self, time: u32, at: StoryTime, is_start: bool) -> (Standing, Option<KeptThing>) {
        self.traps_then = Some(if is_start || laid_at_the_start(&self.mission).next().is_none() {
            TrapsThen::Armed(laid_at_the_start(&self.mission).collect())
        } else {
            TrapsThen::Awaited { from: time }
        });
        let thing = self.thing.as_ref().map(|thing| thing.keep(&self.men));
        (self.standing.as_kept(&self.mission, at), thing)
    }

    /// Nothing of what the games were commanded matters any more.
    pub(super) fn give_commands_up(&mut self) {
        self.commanded.give_all_up();
    }

    pub(super) fn view_seen(&self) -> Option<mission_rule::View> {
        self.view_seen
    }

    /// Takes the newest world for a restart: how often its rule has begun anew, and what of the commands it lacks. None:
    /// no world has come since the last was taken, or its rule did not read.
    pub(super) fn take_restarts_shown(&mut self) -> Option<(u8, Vec<Command>)> {
        let news = self.news.take()?;
        let restarts = news.rule.as_ref()?.restarts();
        Some((restarts, self.lost(&news)))
    }

    /// The games have begun anew for the `nth` time: how it stands with the people is `standing` again, as the checkpoint
    /// kept it, no body is anybody's, and the friends who go with the players come in at the points of `group`. Gives the
    /// command that lays the thing as it was.
    pub(super) fn put_back(&mut self, standing: Standing, thing: Option<KeptThing>, doors: &BTreeMap<Name, DoorNow>, group: &Name, nth: u8, now: Instant) -> Vec<Command> {
        self.standing = standing;
        Arc::make_mut(&mut self.mission).set_joined(self.standing.joined.clone());
        // The last run's steps are no one's way in this one.
        self.in_steps = InSteps::of(&self.mission);
        // A friend under an order does not set out before the squad does.
        self.muster = Muster::begins();
        let points = self.mission.map.respawn_groups.get(group).cloned().unwrap_or_default();
        let goes_along = |orders: &Orders| matches!(orders.order(), Some(Order::Follow { .. } | Order::Walk { led: Some(_), .. }));
        let friends = self.standing.orders.iter().enumerate().filter(|(_, orders)| goes_along(orders));
        for ((man, _), point) in friends.zip(points.iter().cycle()) {
            self.standing.bodies.returns_at(man, point);
        }
        self.traps = match self.traps_then.clone() {
            Some(TrapsThen::Armed(armed)) => armed,
            // The restart came before a world of the checkpoint's time: every trap of the start lies.
            Some(TrapsThen::Awaited { .. }) | None => laid_at_the_start(&self.mission).collect(),
        };
        self.men.vacate_all();
        // What a man knew of the run that ends is nobody's news in this one.
        self.remembered.clear();
        self.lending = Lending::among(self.mission.cast.men().len());
        for place in self.men.bodies() {
            self.lending.leaves(place, now);
        }
        (self.news, self.restarts) = (None, nth);
        self.lying.clear();
        self.medkits.clear();
        // The rule begins anew with nobody in a pose, at work or without his gun: the games are told again.
        self.posed.clear();
        self.sat_through.clear();
        self.at_work.clear();
        self.stows = Stows::default();
        self.meetings.end_all();
        self.teleporting.clear();
        self.acting.clear();
        let thing = thing.and_then(|kept| Some(self.thing.as_mut()?.put_back(kept)));
        self.doors.put_back(doors).into_iter().chain(thing).collect()
    }

    /// Whether everybody who had a body at the checkpoint is in again, as far as the match has bodies for them.
    pub(super) fn is_everybody_back(&self) -> bool {
        let waiting: Vec<usize> = self.standing.bodies.returning().collect();
        let is_lent = waiting.iter().any(|&man| self.men.place_of(man).is_some());
        !is_lent && self.lending.offers(&waiting, &self.men).is_empty() && !self.standing.bodies.is_anybody_told()
    }

    /// The command that gives the thing back to whoever had it in his hands at the checkpoint, once he is there.
    pub(super) fn give_thing_back(&mut self, kept: KeptThing) -> Option<Command> {
        self.thing.as_mut()?.give_back(kept, &self.men)
    }

    /// What comes of the sites' gatherings at the story's time `at`. `now`: the match's clock, by which alarms run.
    /// The men of this gathering take this pastime up; with `kept`, no other until they are freed.
    pub(super) fn start_pastime(&mut self, gathering: &Name, pastime: &Name, kept: bool) {
        if let Some(kind) = self.mission.shared.pastimes.get(pastime) {
            self.standing.calm.start(gathering, pastime, kind, kept);
        }
    }

    /// The men of this gathering draw their pastimes by chance again.
    pub(super) fn free_pastimes(&mut self, gathering: &Name) {
        self.standing.calm.free(gathering);
    }

    pub(super) fn live_calm(&mut self, at: Duration, view: &MatchView, bots: &Bots, now: u32) -> Vec<CalmHappens> {
        let Self { mission, men, standing: Standing { bodies, calm, stands_at, holders, orders, guards, reliefs, .. }, .. } = self;
        let is_alive = |man: usize| bodies.presence(man) == Presence::Alive;
        let is_at_ease = |man: usize| men.place_of(man).and_then(|place| bots.is_at_ease(place, now)).unwrap_or(true);
        let is_at_his_post = |man: usize| {
            let Some(place) = men.place_of(man) else { return false };
            let is_relieving = reliefs.as_ref().is_some_and(|reliefs| reliefs.goes_to(man).is_some());
            if is_relieving || guards.of(mission, holders, man).is_some() || bots.is_counted_on(place) != Some(true) {
                return false;
            }
            match bodies.presence(man) {
                // He was killed and his group does not know it: to them he sits where he sat.
                Presence::Dead => true,
                Presence::Alive => {
                    let shown = view.places.get(place).zip(stands_at[man]).filter(|(shown, _)| shown.alive);
                    bodies.has_body(man) && shown.is_some_and(|(shown, post)| is_near(shown.feet, post, AT_POST_M))
                }
                Presence::Awaited | Presence::Coming | Presence::NeverCame | Presence::Dismissed => false,
            }
        };
        let is_sent_away = |man: usize| orders[man].order().is_some();
        calm.look(&CalmLook { at, posts: holders, is_at_ease: &is_at_ease, is_sent_away: &is_sent_away, is_at_his_post: &is_at_his_post, is_alive: &is_alive })
    }

    /// Where the mission's carried things are.
    /// How each of the mission's doors stands.
    pub(super) fn doors_now(&self) -> &BTreeMap<Name, DoorNow> {
        self.doors.now()
    }

    pub(super) fn things(&self) -> Things {
        self.thing.iter().map(CarriedThing::told).collect()
    }

    /// Where the player at this place of the match lies, if he has fallen.
    pub(super) fn lies(&self, place: usize) -> Option<Position> {
        self.lying.get(&place).copied()
    }

    pub(super) fn mission(&self) -> &Arc<Drawn> {
        &self.mission
    }

    /// What the story has ordered this man. None: he lives his own life.
    pub(super) fn order_of(&self, man: usize) -> Option<&Order> {
        self.standing.orders[man].order()
    }

    pub(super) fn ambushes(&self) -> &Ambushes {
        &self.standing.ambushes
    }

    pub(super) fn ambushes_mut(&mut self) -> &mut Ambushes {
        &mut self.standing.ambushes
    }

    /// What this man does in a fight by what he is to do now. None: nothing of its own.
    fn fights_as(&self, man: usize) -> Option<Does> {
        match self.in_ambush(man) {
            Some(InAmbush::Lies { .. }) => None,
            Some(InAmbush::Fights { ground, goes_at_them: true }) => Some(bots::does_attack(ground)),
            Some(InAmbush::Fights { ground, goes_at_them: false }) => Some(bots::does_hold(ground)),
            None => self.fights(man),
        }
    }

    pub(super) fn is_killed(&self, place: usize) -> bool {
        self.killed.contains(&place)
    }

    pub(super) fn has_medkit(&self, place: usize) -> bool {
        self.medkits.contains(&place)
    }

    /// The story wants these men in the match from this time on, at this place or where each of them belongs. Whoever cannot
    /// come in there unseen comes in elsewhere and goes there. Nothing changes for one who has a body already, waits for
    /// one or is dead.
    pub(super) fn bring(&mut self, men: &[usize], at: Option<&Arrival>, time: StoryTime) {
        let all = self.mission.cast.men();
        for &man in men {
            let points = comes_to(&self.mission, &all[man], at);
            let goes_to = goes_to(&self.mission, &all[man], at);
            if self.standing.bodies.bring(man, points.to_vec(), goes_to.cloned(), time) {
                log::info!("The story brings the mission's man {man} at {time}: he waits for an entry");
            }
        }
    }

    /// The story is done with these men for good.
    pub(super) fn dismiss(&mut self, men: &[usize]) {
        for &man in men {
            self.standing.bodies.dismiss(man);
        }
    }

    /// The players' enemies are done with the story. Whoever of them is in the match walks to a way out of the map, and
    /// goes once no player sees him. Gives who they are.
    fn break_off(&mut self) -> Vec<usize> {
        let mission = self.mission.clone();
        let cast = &mission.cast;
        let is_enemy = |man: &Man| cast.relation(&cast.players, &cast.groups[man.group].side) == Relation::Hostile;
        let men = cast.men().into_iter().enumerate();
        let enemies: Vec<usize> = men.filter(|(_, man)| is_enemy(man)).map(|(man, _)| man).collect();
        for &man in &enemies {
            let came_by = self.standing.bodies.entry_of(man);
            let way = came_by.and_then(|came_by| way_out(&mission.map, came_by));
            self.standing.orders[man] = Orders::of_the_story(way.cloned().map(|at| Order::Stay { at, pose: None }).as_ref());
        }
        self.dismiss(&enemies);
        enemies
    }

    /// Whether somebody who is out of the story is still in the match.
    fn is_anybody_leaving(&self) -> bool {
        self.standing.bodies.leaving().next().is_some()
    }

    /// The story sends the wave of this number at the time `time`; it comes from these entries, and after `entry_wait` by
    /// any other too. Without an `order` its men stay where they come in. A wave comes once.
    pub(super) fn send(&mut self, wave: u16, from: &[Name], start: Start, waits: Waits, order: Option<&Order>, time: StoryTime) {
        let due = match start {
            Start::After(after) => Some(time.saturating_add(after.map_or(0, millis))),
            Start::ByDirector => None,
        };
        let its_way = Wave { from: from.to_vec(), entry_wait: millis(waits.for_entry), body_wait: millis(waits.for_body), patient: false };
        let mut is_anybody_sent = false;
        for (man, member) in self.mission.cast.men().into_iter().enumerate() {
            if member.wave == Some(wave) && self.standing.bodies.send(man, &its_way, due) {
                match due {
                    Some(due) => log::info!("The story brings the mission's man {man} at {due}: he waits for an entry"),
                    None => log::info!("The story sends the mission's man {man}: he waits for the director"),
                }
                self.standing.quarries.is_ordered(member.group, order);
                self.standing.orders[man] = Orders::of_the_story(order);
                self.in_steps.forget(man);
                self.standing.postures[man].is_ordered(order);
                is_anybody_sent = true;
            }
        }
        if is_anybody_sent {
            self.hunt_anew(order);
        }
        if !is_anybody_sent {
            log::error!("The story sends the mission's wave {wave} at {time}, and nobody of it is left to come");
        }
    }

    /// The director lets the wave of this number come at the time `time`.
    pub(super) fn let_come(&mut self, wave: u16, time: StoryTime) {
        log::info!("The director lets the mission's wave {wave} come at {time}");
        for (man, member) in self.mission.cast.men().into_iter().enumerate() {
            if member.wave == Some(wave) {
                self.standing.bodies.let_come(man, time);
            }
        }
    }

    /// One more man of the wave of this number comes, at the time `time`.
    pub(super) fn let_one_come(&mut self, wave: u16, time: StoryTime) {
        let men = self.mission.cast.men();
        let next = men.iter().enumerate().find(|&(man, member)| member.wave == Some(wave) && self.standing.bodies.is_held(man));
        if let Some((man, _)) = next {
            log::info!("The pressure lets the mission's man {man} come at {time}");
            self.standing.bodies.let_come(man, time);
        }
    }

    /// Whoever of the wave of this number has not come yet never does.
    pub(super) fn call_off(&mut self, wave: u16) {
        for (man, member) in self.mission.cast.men().into_iter().enumerate() {
            if member.wave == Some(wave) {
                self.standing.bodies.call_off(man);
            }
        }
    }

    pub(super) fn is_held(&self, man: usize) -> bool {
        self.standing.bodies.is_held(man)
    }

    /// Whether somebody comes in as soon as a world shows that he can, or a world has to show what the games have.
    pub(super) fn need_world(&self) -> bool {
        let is_due = self.standing.bodies.is_anybody_waiting() || self.is_anybody_leaving() || self.is_anybody_away();
        let is_waiting = is_due && self.sight.has_map_data();
        let is_awaited = matches!(self.traps_then, Some(TrapsThen::Awaited { .. }));
        let is_moving = self.teleporting.need_world();
        self.standing.bodies.is_anybody_told() || !self.commanded.is_empty() || is_waiting || is_awaited || is_moving
    }

    /// Which of the mission's people has which place of the match.
    pub(super) fn men(&self) -> &MenInPlaces {
        &self.men
    }

    /// Who holds this post now and lives, by his number in the mission's list.
    pub(super) fn holder(&self, post: &Name) -> Option<usize> {
        let holder = self.standing.holders.values().find_map(|table| table.holder(post));
        holder.filter(|&man| self.presence(man) == Presence::Alive)
    }

    pub(super) fn presence(&self, man: usize) -> Presence {
        self.standing.bodies.presence(man)
    }

    /// A man without whom, as the cast says, the mission cannot be played, and who never comes: his games could not begin his
    /// life, or the server cannot tell what a player sees. None: everybody is there or may still come.
    pub(super) fn never_comes(&self) -> Option<usize> {
        let men = self.mission.cast.men().into_iter().enumerate();
        let is_needed = |man: &Man| man.character.is_some_and(|own| own.needed.is_some());
        let mut needed = men.filter(|(_, man)| is_needed(man)).map(|(man, _)| man);
        needed.find(|&man| self.presence(man) == Presence::NeverCame)
    }

    /// Where the man was who has given up his body. None: he has one, or has not given any up.
    pub(super) fn was_at(&self, man: usize) -> Option<Position> {
        let (_, point) = self.standing.bodies.away().find(|&(away, _)| away == man)?;
        Some(self.mission.map.points[point].position)
    }

    /// The match's map. None: it is still being read, or [`People::has_no_map`].
    pub(super) fn map(&mut self) -> Option<Arc<World>> {
        self.sight.map()
    }

    /// The server cannot read the match's map.
    pub(super) fn has_no_map(&self) -> bool {
        !self.sight.has_map_data()
    }

    /// Whether the games have the body of this place, or were told to let it in.
    pub(super) fn has_body(&self, place: usize) -> bool {
        self.men.man_at(place).is_some_and(|man| self.standing.bodies.has_body(man))
    }

    fn is_anybody_away(&self) -> bool {
        self.standing.bodies.away().next().is_some()
    }

    /// Whether the story has something for this man to do, or has him at a change of guard.
    fn is_asked_for(&self, man: usize) -> bool {
        let relieves = self.standing.reliefs.as_ref().is_some_and(|reliefs| reliefs.goes_to(man).is_some());
        !self.is_free(man) || relieves
    }

    /// How far the nearest player is from this man, who could give up his body: nobody speaks of him by name, the story has
    /// nothing for him, and he lives, stands and has nothing on. None: he keeps his body. `is_at_rest`: what the bots say of
    /// the man at a place.
    fn away_of(&self, man: usize, news: &Trusted, is_at_rest: &dyn Fn(usize) -> bool) -> Option<f64> {
        let place = self.men.place_of(man)?;
        let claims = Claims {
            is_in: self.standing.bodies.is_in(man),
            is_named: self.mission.cast.men()[man].character.is_some(),
            is_asked_for: self.is_asked_for(man),
            lies: self.lying.contains_key(&place),
            is_at_rest: is_at_rest(place),
        };
        if !claims.leave_him_free() {
            return None;
        }
        let at = position(feet(&news.body(place)?));
        let players = self.men.players().filter_map(|player| news.body(player));
        Some(players.map(|player| position(feet(&player)).distance(at)).fold(f64::INFINITY, f64::min))
    }

    /// Calls back who was away and is near a player again, or is asked for.
    fn call_back(&mut self, field: &Field, now: StoryTime) {
        let Some(near) = self.far.near() else { return };
        let away: Vec<(usize, Position)> = self.standing.bodies.away().map(|(man, at)| (man, field.map.points[at].position)).collect();
        for (man, at) in away {
            let is_near = field.players.iter().any(|player| player.distance(at) < near);
            let is_wanted = is_near || self.is_asked_for(man);
            self.standing.bodies.wakes(man, is_wanted, now);
        }
    }

    /// Who may give up his body, by what this world shows.
    fn spare(&self, news: &Trusted, field: &Field, look_on: &[Position], now: StoryTime) -> Spare {
        let men = self.mission.cast.men();
        let group_of = |man: usize| {
            let lives_in_one = self.standing.bodies.presence(man) == Presence::Alive && self.standing.bodies.has_body(man);
            lives_in_one.then(|| men[man].group)
        };
        let is_unseen = |man: usize| {
            let body = self.men.place_of(man).and_then(|place| news.body(place));
            body.is_some_and(|body| is_unwatched(position(feet(&body)), field, look_on))
        };
        self.far.spare(now, group_of, is_unseen)
    }

    /// He has given up his body: what is left of him is where he was, by the name of the point nearest to it.
    fn gives_up(&mut self, man: usize, news: &Trusted) {
        let body = self.men.place_of(man).and_then(|place| news.body(place));
        let Some(at) = body.map(|body| position(feet(&body))) else { return };
        let points = self.mission.map.points.iter();
        let nearest = points.min_by(|(_, one), (_, other)| one.position.distance(at).total_cmp(&other.position.distance(at)));
        if let Some((name, _)) = nearest {
            log::info!("The mission's man {man} is far from every player: he gives up his body by '{name}'");
            self.standing.bodies.gives_up(man, name.clone());
        }
    }

    /// The men who are wanted in the match and have no body, active scene actors/holders first.
    fn without_a_body(&self) -> Vec<usize> {
        let mut waiting: Vec<usize> = self.standing.bodies.wanted().filter(|&man| self.men.place_of(man).is_none()).collect();
        waiting.sort_by_key(|&man| self.standing.scene_hold.of(man).is_none());
        waiting
    }

    /// What is to be done now for the people to come and go. `present`: by the match's places, whether somebody has entered there and not
    /// left.
    fn round(&mut self, present: &[bool], fallen: &Fallen, is_at_rest: &dyn Fn(usize, u32) -> bool, enters: u32, clock: StoryClock, screen: Screen) -> Round {
        let (mut again, mut leaves) = (Vec::new(), Vec::new());
        let men = &self.men;
        let mut entries = self.standing.bodies.first(&|man| men.place_of(man).is_some(), enters);
        self.standing.bodies.waves_come(clock.at(enters));
        if !self.sight.has_map_data() {
            self.standing.bodies.shut();
        }
        if let Some(news) = self.news.take() {
            let of_men = News {
                time: news.time,
                story: clock.at(news.time),
                settled: settled(news.time),
                men: self.men.of_men().map(|place| place.map_or(Stands::Nowhere, |place| news.stands(place))).collect(),
            };
            self.lending.hear(&of_men);
            let waiting = self.without_a_body();
            // Whom a vacant place will go to, as soon as the games have played the leave of its last man.
            let promised = self.lending.offers(&waiting, &self.men);
            for man in waiting {
                let is_promised = promised.iter().any(|&(other, ..)| other == man);
                self.standing.bodies.has_nobody_for(man, of_men.story, is_promised);
            }
            let given_up = self.standing.bodies.hear(&of_men);
            // Whoever comes again is given a new life, and what is left of his old one would only hold it up.
            for place in given_up.into_iter().filter_map(|man| self.men.place_of(man)) {
                self.commanded.give_up(place);
            }
            again = self.lost(&news);
            let away: Vec<Option<f64>> = (0..self.mission.cast.men().len())
                .map(|man| self.away_of(man, &news, &|place| is_at_rest(place, news.time)))
                .collect();
            self.far.weighs(of_men.story, |man| away[man]);
            if let Some(map) = self.map_to_come_by(&news, present) {
                let by_then = enters.saturating_sub(news.time) as f32 / 1000.0;
                let players = self.men.players().filter_map(|player| news.body(player));
                let mission = self.mission.clone();
                let field = Field {
                    map: &mission.map,
                    players: players.flat_map(|player| can_be_at(&map, feet(&player), by_then)).map(position).collect(),
                    sees: &|player, man| sees(&map, player, man),
                    men: self.men.of_men().map(|place| Some(position(feet(&news.body(place?)?)))).collect(),
                };
                // A dead player still looks at the place where he fell.
                let dead = self.men.players().filter(|&player| present[player] && news.body(player).is_none());
                let looks_on = dead.filter_map(|player| (fallen.fell_at)(player)).collect::<Vec<_>>();
                leaves = who_go_unwatched(&mut self.standing.bodies, &self.men, &field, &looks_on);
                self.call_back(&field, of_men.story);
                let mut spare = self.spare(&news, &field, &looks_on, of_men.story);
                let waiting = self.without_a_body();
                let goes = self.lending.takes_away(&waiting, &leaves, &self.men, &mut spare, fallen, &field, &looks_on, of_men.story);
                leaves.extend(goes);
                for &man in spare.taken() {
                    self.gives_up(man, &news);
                }
                // One who borrows a body does not come where a short scene would show him come.
                let may_stand = |man: usize| self.men.own_place(man).is_some() || screen.lets_in(enters);
                let has_place = |man: usize| self.men.place_of(man).is_some() && may_stand(man);
                entries.extend(self.standing.bodies.round(&field, &has_place, enters));
            }
        }
        Round { again, entries, leaves }
    }

    /// How it stands at this time of the story with this man, who goes with the players. None: he does not.
    pub(super) fn friend(&self, man: usize, at: Duration) -> Option<Friend> {
        let friend = self.standing.orders[man].stand(at);
        (friend != Friend::default()).then_some(friend)
    }

    /// The story has given this man no order: he lives his own life.
    pub(super) fn is_free(&self, man: usize) -> bool {
        self.standing.orders[man].order().is_none()
    }

    /// True when this man wears the CoP blind dog body.
    pub(super) fn is_dog(&self, man: usize) -> bool {
        let look = &self.mission.shared.looks[&self.mission.cast.men()[man].person.look];
        look.wears.iter().any(|piece| piece.as_str() == "dog_blind_body")
    }

    /// Whose duty can change with an order to these men: theirs, that of every free man who does not live by himself, and that of
    /// whoever walks a route by himself. In a patrol, and on such a route, the man behind one who was ordered away walks behind the
    /// next.
    fn whom_it_concerns(&self, ordered: &[usize]) -> BTreeSet<usize> {
        let paired = pairs(&self.mission, &self.standing.holders, |_| true).into_iter().flatten().filter(|&mate| self.is_free(mate));
        let filed = (0..self.standing.orders.len()).filter(|&man| self.walks_alone(man).is_some());
        paired.chain(filed).chain(ordered.iter().copied()).collect()
    }

    /// The route that the story has this man walk with nobody to lead.
    fn walks_alone(&self, man: usize) -> Option<&Name> {
        match self.standing.orders[man].order() {
            Some(Order::Walk { route, led: None }) => Some(route),
            _ => None,
        }
    }

    /// The match's place of the man behind whom this one walks such a route. Men of one group who were told to walk the same way go
    /// in single file, as a patrol does: each by himself, they would stand in one spot at every stop.
    fn goes_behind(&self, man: usize) -> Option<usize> {
        let route = self.walks_alone(man)?;
        let men = self.mission.cast.men();
        let mut mates = (0..man).rev().filter(|&mate| men[mate].group == men[man].group && self.walks_alone(mate) == Some(route));
        mates.find_map(|mate| self.men.place_of(mate).filter(|&place| self.has_body(place)))
    }

    /// What this man does from his entry at the point `entry` on while nothing is wrong. The story's word comes first, then his place
    /// on guard, then the life of his group and his own line. Whoever has no place at all goes off the entry, so that the next one can come in,
    /// and looks the way that the entry does.
    fn duty(&mut self, man: usize, entry: &Name) -> Duty {
        if let Some(meets) = self.meets(man) {
            self.standing.stands_at[man] = None;
            return meets;
        }
        if let Some(held) = self.held_by_a_scene(man) {
            return held;
        }
        let waits_for_squad = self.muster.holds() && self.is_friend(man);
        if let Some(mut carry) = self.carry(man) {
            if waits_for_squad {
                carry.task = CarryTask::Stays;
            }
            self.standing.stands_at[man] = None;
            return Duty::Carry(carry);
        }
        if let Some(door) = self.doors.goes_to(man) {
            self.standing.stands_at[man] = None;
            return Duty::Post(Post { at: on_map(door), looks: Vec::new(), pace: None, pose: None, seat: None });
        }
        let world = self.sight.map();
        let map = &self.mission.map;
        let told = if self.standing.orders[man].waits() || waits_for_squad { Told::ToWait } else { Told::ToCome };
        // Who is to hold or to attack an area goes into it and has his post there.
        let mut ground = None;
        // Only a `go` of the story sets a pace, and it goes with the order to stay where he was sent.
        let pace = self.standing.orders[man].pace();
        let sent_to = match self.standing.orders[man].order() {
            Some(Order::Hunt(_)) => match &self.standing.hunting {
                Some(hunting) => {
                    self.standing.stands_at[man] = None;
                    return Duty::Hunt(hunting.told.clone());
                }
                None => self.standing.bodies.goes_to(man),
            },
            Some(Order::Follow { .. }) => {
                self.standing.stands_at[man] = None;
                return Duty::Follow(self.numbers.follow(man, told));
            }
            Some(Order::Walk { route, led: Some(led) }) => {
                self.standing.stands_at[man] = None;
                return Duty::Lead(bots::lead(&self.mission, man, route, led, told));
            }
            Some(Order::Walk { route, led: None }) => {
                self.standing.stands_at[man] = None;
                let footing = self.standing.guards.footing(&self.mission, man);
                return bots::round_of(&self.mission, man, footing, route, self.goes_behind(man));
            }
            Some(Order::Stay { at, pose: _ }) => Some(at),
            // By the thing: that is where he comes back to from what he finds there.
            Some(Order::Wreck { target, .. }) => Some(&self.mission.targets[target].at),
            Some(Order::Hold(area) | Order::Attack(area)) => {
                ground = Ground::of(map, area);
                None
            }
            // Where he was told that they are, or the area to attack until he is told; with neither he lives as before.
            Some(Order::AttackThem { .. }) => {
                ground = self.fights(man).and_then(|does| does.ground().map(|ground| Ground::clone(ground)));
                None
            }
            // What this server does not play refuses its mission as the server starts: given here all the same, such an order
            // moves nobody, and he goes as he would without it. So does one to carry a thing that is not laid yet.
            Some(Order::Ambush(_)) => match self.in_ambush(man) {
                Some(InAmbush::Lies { post }) => {
                    let (at, face) = (bots::at(map, &post.at), bots::at(map, &post.face));
                    let at = self.free_spot(world.as_deref(), man, Some(at), at);
                    self.standing.stands_at[man] = Some(at);
                    return Duty::LieInWait(Post { at, looks: vec![face], pose: None, pace: None, seat: None });
                }
                Some(InAmbush::Fights { ground: theirs, .. }) => {
                    ground = Some(theirs);
                    None
                }
                None => None,
            },
            Some(Order::Man(_) | Order::CallHelp { .. } | Order::Carry { .. })
            | None => self.standing.bodies.goes_to(man),
        };
        let footing = self.standing.guards.footing(&self.mission, man);
        let by_life = || bots::duty(&self.mission, &self.standing.holders, &self.men, footing, |mate| self.is_free(mate), man);
        let at_his_site = || self.duty_on_guard(man, world.as_deref()).or_else(|| self.duty_as_relief(man, world.as_deref()));
        let is_free = sent_to.is_none() && ground.is_none();
        let his = if is_free { at_his_site().or_else(by_life) } else { None };
        let mut duty = his.unwrap_or_else(|| {
            if let Some(ground) = &ground {
                let at = self.free_spot(world.as_deref(), man, None, ground.middle());
                return Duty::Post(Post { at, looks: Vec::new(), pace: None, pose: None, seat: None });
            }
            let men = self.mission.cast.men();
            let his_point = sent_to.or_else(|| starts_at(&men[man]));
            let point = his_point.map(|point| bots::at(map, point));
            let near = point.unwrap_or_else(|| bots::at(map, entry));
            let looks = bots::ahead(map, his_point.unwrap_or(entry));
            Duty::Post(Post { at: self.free_spot(world.as_deref(), man, point, near), looks: looks.into_iter().collect(), pace, pose: None, seat: None })
        });
        if let (Duty::Post(post), Some(pose)) = (&mut duty, &self.standing.postures[man].pose) {
            post.pose = Some(self.mission.shared.motions.poses[pose].base);
        }
        if let Duty::Post(post) = &mut duty {
            let of_pastime = self.standing.calm.bearing_of(man).map(|bearing| self.mission.shared.motions.poses[&bearing.pose].base);
            post.pose = post.pose.or(of_pastime);
        }
        let duty = self.sits_down(man, duty);
        self.standing.stands_at[man] = match &duty {
            Duty::Post(post) => Some(post.at),
            Duty::Round(_) | Duty::Follow(_) | Duty::Lead(_) | Duty::Carry(_) | Duty::LieInWait(_) | Duty::Hunt(_) | Duty::Meet(_) => None,
        };
        duty
    }

    /// What a man does whom a short scene holds: he stands where it has him, in the pose that he is told.
    fn held_by_a_scene(&mut self, man: usize) -> Option<Duty> {
        let map = &self.mission.map;
        let (at, looks) = match self.standing.scene_hold.of(man)? {
            &Held::Took((feet, yaw)) => {
                let ahead = forward(yaw);
                (feet, Some(feet + Vec3::new(ahead[0], 0.0, ahead[1]) * SCENE_LOOKS_M))
            }
            Held::Sent(point) => (bots::at(map, point), bots::ahead(map, point)),
        };
        let pose = self.standing.postures[man].pose.as_ref().map(|pose| self.mission.shared.motions.poses[pose].base);
        self.standing.stands_at[man] = Some(at);
        let duty = Duty::Post(Post { at, looks: looks.into_iter().collect(), pace: None, pose, seat: None });
        // He keeps a seat only where it is the one that the scene has him at: from anywhere else his own seat would
        // call him back to it.
        if self.has_his_seat_at(man, at) {
            return Some(self.sits_down(man, duty));
        }
        self.standing.seats.leaves(man);
        Some(duty)
    }

    /// Whether he is of the players' side.
    fn is_friend(&self, man: usize) -> bool {
        let cast = &self.mission.cast;
        cast.groups[cast.men()[man].group].side == cast.players
    }

    /// What this man is to wreck, by the story's order.
    fn job_of(&self, man: usize) -> Option<Job> {
        let Some(Order::Wreck { target, seconds }) = self.standing.orders[man].order() else {
            return None;
        };
        let at = bots::at(&self.mission.map, &self.mission.targets[target].at);
        let means = match seconds {
            Some(seconds) => Means::Work(seconds.duration()),
            None => Means::Fire { middle: middle_of(&self.mission, target) },
        };
        Some(Job { target: target.clone(), at, means })
    }

    /// What this man does about the mission's thing, if his order is to carry it.
    fn carry(&mut self, man: usize) -> Option<Carry> {
        let Some(Order::Carry { to, trail, .. }) = self.standing.orders[man].order().cloned() else {
            return None;
        };
        let Self { mission, men, standing, in_steps, sight, thing, .. } = self;
        let map = &mission.map;
        let to = to.as_ref().and_then(|to| Destination::of(mission, to));
        let place = men.place_of(man)?;
        thing.as_ref()?.carry(place, to, || {
            let Some(trail) = trail else {
                return CarryWay::Route(Vec::new());
            };
            let entry = || standing.bodies.entry_of(man).map(|entry| bots::at(map, entry)).unwrap_or_default();
            let from = in_steps.feet(place).unwrap_or_else(entry);
            let (way, why) = in_steps.way_of(man, &trail, map, sight.map().as_deref(), from);
            if let Some(why) = why {
                log::info!("The mission's man {man} goes by '{}', not in a player's steps: {why}", trail.fallback);
            }
            way
        })
    }

    /// The man at `place` could not walk a piece of a player's way: from where he stands he takes the fallback route. False:
    /// he has that route already.
    fn falls_back(&mut self, man: usize, place: usize) -> bool {
        let from = self.in_steps.feet(place);
        from.is_some_and(|from| self.in_steps.falls_back(man, &self.mission.map, from))
    }

    /// Where this man stands who belongs to the point `at`, or somewhere `near` it: there, or on the next spot round it that nobody has
    /// and where no trap is that does not spare him.
    fn free_spot(&self, world: Option<&World>, man: usize, at: Option<Vec3>, near: Vec3) -> Vec3 {
        let round = world.map(|world| spots::round(world, near));
        let mut spots = at.into_iter().chain(round.into_iter().flatten());
        let others = self.standing.stands_at.iter().enumerate().filter(|&(other, _)| other != man && self.standing.bodies.has_body(other));
        let taken: Vec<Vec3> = others.filter_map(|(_, post)| *post).collect();
        let side = &self.mission.cast.groups[self.mission.cast.men()[man].group].side;
        let is_free = |spot: &Vec3| {
            let spot = position(*spot);
            let is_taken = taken.iter().any(|other| spot.distance(position(*other)) < APART);
            !is_taken && !self.mission.has_trap_for(side, spot)
        };
        spots.find(is_free).unwrap_or(near)
    }

    /// None: his group does not stay on guard, or its site has no place for him.
    fn duty_on_guard(&self, man: usize, world: Option<&World>) -> Option<Duty> {
        match self.standing.guards.of(&self.mission, &self.standing.holders, man)? {
            OnGuard::At(post) => bots::at_post(&self.mission, &post, Footing::OnGuard, man),
            OnGuard::Beside { post, first } => {
                let spot = |point| self.free_spot(world, man, None, point);
                bots::beside_post(&self.mission, &post, Footing::OnGuard, man, self.men.place_of(first)?, spot)
            }
        }
    }

    /// None: he is not on his way to relieve anybody.
    fn duty_as_relief(&self, man: usize, world: Option<&World>) -> Option<Duty> {
        let (site, post) = self.standing.reliefs.as_ref()?.goes_to(man)?;
        let holder = self.standing.holders.get(site)?.holder(post)?;
        let post = self.mission.map.sites[site].posts.iter().find(|one| one.name == *post)?;
        let spot = |point| self.free_spot(world, man, None, point);
        bots::beside_post(&self.mission, post, Footing::Calm, man, self.men.place_of(holder)?, spot)
    }

    /// The changes of guard go on by what the bots know at `now` of the match's clock, which is `at` in the story's time.
    fn relieve(&mut self, view: &MatchView, bots: &Bots, now: u32, at: StoryTime, match_id: u32) -> Looked {
        let Self { mission, men, standing: Standing { bodies, orders, stands_at, holders, reliefs, .. }, .. } = self;
        let reliefs = reliefs.get_or_insert_with(|| Reliefs::of(mission, match_id, at.duration()));
        let has_a_body = |man: usize| matches!(bodies.presence(man), Presence::Alive | Presence::Dead);
        let is_at_ease = |man: usize| {
            let place = men.place_of(man).filter(|_| has_a_body(man) && orders[man].order().is_none());
            place.is_some_and(|place| bots.is_at_ease(place, now) == Some(true) && bots.is_counted_on(place) == Some(true))
        };
        let is_alive = |man: usize| bodies.presence(man) == Presence::Alive;
        let feet = |man: usize| view.places.get(men.place_of(man)?).map(|shown| shown.feet);
        // He has come to his own spot at the post. For a round he has no spot: to the holder while that one is shown, else to
        // where the round stops.
        let has_come = |one: usize, other: usize, site: &Name, post: &Name| {
            let Some(here) = feet(one) else { return false };
            if let Some(spot) = stands_at[one] {
                return is_near(here, spot, AT_POST_M);
            }
            if let Some(there) = feet(other).filter(|_| is_alive(other)) {
                return is_near(here, there, MEET_M);
            }
            let post = mission.map.sites[site].posts.iter().find(|one| one.name == *post);
            post.is_some_and(|post| bots::stops_of(&mission.map, post).any(|stop| is_near(here, stop, MEET_M)))
        };
        let missing = |man: usize| mission.cast.groups[mission.cast.men()[man].group].missing;
        let look = ReliefLook { at: at.duration(), is_at_ease: &is_at_ease, is_alive: &is_alive, has_come: &has_come, missing: &missing };
        reliefs.look(&look, holders)
    }

    /// The holder of a post says that the one who was to take it over does not come, and his group sends to look for him at `now`
    /// of the match's clock.
    fn misses(&self, missed: &Missed, bots: &mut Bots, now: u32, match_id: u32) {
        let Some((holder, mate)) = self.men.place_of(missed.by).zip(self.men.place_of(missed.mate)) else {
            return;
        };
        let post = self.mission.map.sites[&missed.site].posts.iter().find(|one| one.name == missed.from);
        let Some(at) = post.and_then(|post| bots::stops_of(&self.mission.map, post).next()) else {
            return;
        };
        log::info!("Match {match_id:#x}: the mission's man {} does not come to the post of the man {}", missed.mate, missed.by);
        bots.says(holder, Bark::Missing);
        bots.misses_a_mate(holder, mate, at, usize::try_from(missed.send).unwrap_or(1), now);
    }

    /// From when on, in the story's time, the man takes part in a change of guard. None: in none.
    fn relieved_from(&self, man: usize) -> Option<StoryTime> {
        let from = self.standing.reliefs.as_ref()?.takes_part(man, &self.standing.holders)?;
        Some(StoryTime(u32::try_from(from.as_millis()).unwrap_or(u32::MAX)))
    }

    /// Whoever sleeps inside and is needed, by what the bots know at `now` of the match's clock, comes in where his site's people do. `at`:
    /// that time as the story counts it.
    fn call_out(&mut self, bots: &Bots, now: u32, at: StoryTime, match_id: u32) {
        let Self { mission, men, standing: Standing { bodies, orders, .. }, .. } = self;
        let by_his_group = |man: usize, asked: &dyn Fn(usize) -> bool| men.place_of(man).is_some_and(asked);
        let look = InsideLook {
            is_ordered: &|man| orders[man].order().is_some(),
            fights: &|man| by_his_group(man, &|place| bots.is_raised(place, now)),
            stays_on_guard: &|man| by_his_group(man, &|place| bots.has_settled_on_guard(place, now)),
        };
        let all = mission.cast.men();
        for (man, why) in who_wakes(mission, bodies, &look) {
            log::info!("Match {match_id:#x}: the mission's man {man} comes out from inside at {now} ms: {why}");
            bodies.call_out(man, comes_to(mission, &all[man], None).to_vec(), at);
        }
    }

    /// The groups that have settled on guard for the rest of the run take their places. Gives the men of those whose places have changed,
    /// each with whether his own has. `bots`: what each group knows at `now` of the match's clock.
    fn take_places(&mut self, bots: &Bots, now: u32) -> Vec<(usize, bool)> {
        let mission = self.mission.clone();
        let men: Vec<(usize, Man)> = mission.cast.men().into_iter().enumerate().collect();
        let mut changed = Vec::new();
        // Who has joined a group stands among the men of another one in the list.
        for name in mission.cast.groups.keys() {
            let group: Vec<&(usize, Man)> = men.iter().filter(|(_, man)| man.group == name).collect();
            let numbers = || group.iter().map(|&&(man, _)| man);
            let place_of = |man: usize| self.men.place_of(man);
            if !numbers().find_map(place_of).is_some_and(|place| bots.has_settled_on_guard(place, now)) {
                continue;
            }
            let is_awake = |man: usize| self.standing.bodies.asleep().all(|sleeper| sleeper != man);
            let is_there = |&man: &usize| self.is_free(man) && is_awake(man) && place_of(man).is_some_and(|place| bots.is_counted_on(place) == Some(true));
            let there: Vec<usize> = numbers().filter(is_there).collect();
            let Standing { guards, holders, .. } = &mut self.standing;
            let Some(moved) = guards.take_places(&mission, holders, name, there) else {
                continue;
            };
            for &man in &moved {
                self.standing.stands_at[man] = None;
            }
            // The second man of a post looks for a spot beside the first, who has his by then.
            changed.extend(moved.iter().map(|&man| (man, true)));
            changed.extend(numbers().filter(|man| !moved.contains(man)).map(|man| (man, false)));
        }
        changed
    }

    /// What this world lacks of what the games were commanded, and no game can add any more.
    fn lost(&mut self, news: &Trusted) -> Vec<Command> {
        let rule = news.rule.as_ref();
        rule.map_or(Vec::new(), |rule| self.commanded.missing(news.time, rule))
    }

    /// The map by which one who waits can come in now. None: nobody waits; or nobody comes, while the world does not say where a player
    /// is or the map is not there to say what he could see.
    fn map_to_come_by(&mut self, news: &Trusted, present: &[bool]) -> Option<Arc<World>> {
        let is_lost = |player: usize| present[player] && news.of(player) == Shown::Unseen;
        let is_due = self.standing.bodies.is_anybody_waiting() || self.is_anybody_leaving() || self.is_anybody_away();
        if !is_due || self.men.players().any(is_lost) {
            return None;
        }
        self.sight.map()
    }
}

/// The places of the men who are out of the story and whom no player can see go. They have no body from now on.
fn who_go_unwatched(bodies: &mut Bodies, men: &MenInPlaces, field: &Field, look_on: &[Position]) -> Vec<usize> {
    let is_unwatched = |man: &usize| field.men[*man].is_some_and(|at| is_unwatched(at, field, look_on));
    let gone: Vec<usize> = bodies.leaving().filter(is_unwatched).collect();
    for &man in &gone {
        bodies.has_left(man);
    }
    gone.into_iter().filter_map(|man| men.place_of(man)).collect()
}

/// When a wave that the story sends comes.
pub(super) enum Start {
    /// So long after the story sends it; None: at once.
    After(Option<Seconds>),
    /// When the director lets it.
    ByDirector,
}

/// How long a wave waits, from when it is due.
pub(super) struct Waits {
    /// For one of its own entries, before any that nobody sees will do.
    pub for_entry: Seconds,
    /// For bodies of its men.
    pub for_body: Seconds,
}

/// What is to be done for a mission's people at one moment.
struct Round {
    /// What is commanded again.
    again: Vec<Command>,
    entries: Vec<Entry>,
    /// The places whose men leave the match: those whom the story has sent out, and dead ones, each for one who waits for a
    /// body.
    leaves: Vec<usize>,
}

/// As the match counts time. What is too long for that never comes.
fn millis(time: Seconds) -> u32 {
    u32::try_from(time.duration().as_millis()).unwrap_or(u32::MAX)
}

fn feet(body: &Body) -> Vec3 {
    let [x, y, z] = body.feet;
    Vec3::new(x, y, z)
}

/// The life with which the body at `index` comes in at this point of its mission's map, in its outfit of this number. None: its games
/// could not begin it, and a body that is in a match without a life ends every game of it, so this one stays out.
fn life_of(formed: &Formed, man: usize, index: usize, outfit: usize, at: &Name) -> Option<Life> {
    let Beyond::Mission { drawn: mission, tables, .. } = &formed.beyond else {
        return None;
    };
    let life = life_at(mission, tables, at, &mission.cast.men()[man], outfit, &formed.profiles[index]);
    let life = life.inspect_err(|why| {
        log::error!("Match {:#x}: player {index}, a body of the mission, stays out: {why}", formed.match_id);
    });
    life.ok()
}

impl Game {
    /// Lets in whoever of a mission's people comes now.
    pub(super) fn let_people_in(&mut self, now: Instant) {
        let Some((clock, corpses_fade, screen)) = self.own.story().map(|story| (story.clock(), story.corpses_fade(), story.screen())) else {
            return;
        };
        self.with_people(|game, people| {
            game.lend_vacant_places(people, now);
            let is_in = |index: usize| game.came_in(index) && !game.has_left(index);
            let present: Vec<bool> = (0..game.players()).map(is_in).collect();
            let enters = game.own_values_from(0, now) + Command::SPAWN_TICKS * TICK_MS;
            let bots = game.walkers.as_ref().map(|walkers| &walkers.bots);
            let fallen = Fallen {
                is_missed: &|place| bots.is_some_and(|bots| bots.is_still_to_be_found(place)),
                missed_dist: &|place| bots.and_then(|bots| bots.nearest_finder_dist(place)),
                fell_at: &|place| bots?.fell_at(place).map(position),
                fades_after: corpses_fade,
            };
            let is_at_rest = |place, time| bots.is_some_and(|bots| bots.can_give_up(place, time));
            let Round { again, entries, leaves } = people.round(&present, &fallen, &is_at_rest, enters, clock, screen);
            game.command_again(people, again, now);
            for place in leaves {
                game.takes_away(people, place, now);
            }
            let mut entered = Vec::new();
            for Entry { man, at } in entries {
                let body = people.men.place_of(man).zip(people.men.outfit(man));
                let Some((place, life)) = body.and_then(|(place, outfit)| Some((place, life_of(&game.formed, man, place, outfit, &at)?))) else {
                    people.standing.bodies.refuse(man);
                    continue;
                };
                let command = Command::Spawn { place: named(place), life, comes: Comes::New };
                let has_life = game.command(people, command, now);
                let enters = game.roster_change(None, place, true, has_life, now);
                people.standing.bodies.enters(man, enters);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.enters(place);
                }
                game.has_a_duty(people, man, &at);
                if let (Some(walkers), Some(remembered)) = (game.walkers.as_mut(), people.remembered.remove(&man)) {
                    walkers.bots.recalls(place, remembered);
                }
                entered.push((man, place));
                log::info!(
                    "Match {:#x}: the mission's man {man} enters at '{at}' at {enters} ms, as player {place}",
                    game.id
                );
            }
            // Behind the entries: the traps go on one body's lane, two values each, and his life's values would wait for them.
            if !people.traps.is_empty() {
                people.traps_laid_ms = game.own_values_from(0, now);
            }
            for trap in std::mem::take(&mut people.traps) {
                game.command(people, Command::LayTrap(trap), now);
            }
            // Once the traps are laid, whoever was told of one knows it as he knows his own.
            if let Some(walkers) = game.walkers.as_mut() {
                for (man, place) in entered {
                    for at in bots::traps_told_of(&people.mission, man) {
                        walkers.bots.man_knows_trap(place, on_map(at), people.traps_laid_ms);
                    }
                }
            }
            if let Some(command) = people.thing.as_mut().and_then(CarriedThing::lay_out) {
                game.command(people, command, now);
            }
            for command in people.doors.lay_out() {
                game.command(people, command, now);
            }
        });
    }

    /// The man at this place leaves the match: he is dead and another waits for a body, the story has sent him out, or he
    /// gives up his body.
    fn takes_away(&mut self, people: &mut People, place: usize, now: Instant) {
        if let Some(man) = people.men.man_at(place).filter(|&man| people.standing.bodies.is_away(man)) {
            let remembered = self.walkers.as_ref().and_then(|walkers| walkers.bots.remembers(place));
            people.remembered.extend(remembered.map(|remembered| (man, remembered)));
            people.men.vacate(man);
        }
        self.takes_away_at(people, place, self.leave_tick(place, now), now);
    }

    /// [`Game::takes_away`] at this tick of the match.
    pub(super) fn takes_away_at(&mut self, people: &mut People, place: usize, tick: u32, now: Instant) {
        let at = self.roster_change(None, place, false, tick, now);
        // What he was still to be told would only come to the next man of the place.
        people.commanded.give_up(place);
        people.stows.forgets(place);
        people.lending.leaves(place, now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.takes_away(place);
        }
        log::info!("Match {:#x}: player {place}, a man of the mission, leaves at {at} ms", self.id);
    }

    /// Whoever waits for a body gets a vacant one, as soon as no game has the last man of its place any more.
    fn lend_vacant_places(&mut self, people: &mut People, now: Instant) {
        for (man, place, since) in people.lending.offers(&people.without_a_body(), &people.men) {
            if let Some(wait) = self.entry_wait(place) {
                // A game that stands still is started again from a world without the last man, and has played his leave by then.
                if let (EntryWait::LeaveNotPlayed { behind }, Some(left_at)) = (wait, self.last_leave(place)) {
                    self.enter_past(&behind, now.saturating_duration_since(since), left_at, now);
                }
                continue;
            }
            people.lending.is_taken(place);
            people.men.lend(place, man);
            let outfit = people.men.outfit(man).expect("he is lent what he can have");
            let id = self.id;
            let (kind, treated) = (people.numbers.kind(man), people.treated(man));
            let is_armed = self.walkers.as_mut().and_then(|walkers| walkers.seat(&self.formed, &people.mission, &people.men, man, kind, treated));
            if let Some(Err(why)) = is_armed {
                log::error!("Match {id:#x}: the mission's man {man} never comes: the body of player {place} cannot be armed for him: {why}");
                people.standing.bodies.refuse(man);
            } else {
                log::info!("Match {id:#x}: the mission's man {man} has the body of player {place} from now on, in its outfit {outfit}");
            }
        }
    }

    /// Enemies treat the friends of the players as the story's steps have said so far.
    pub(super) fn treats_friends(&mut self, told: &BTreeMap<Name, Treats>) {
        self.with_people(|game, people| {
            if people.treats == *told {
                return;
            }
            people.treats = told.clone();
            if let Some(walkers) = game.walkers.as_mut() {
                people.treats_them(walkers);
            }
        });
    }

    /// The bots' sides stand to each other as the story's steps have left them.
    pub(super) fn stands_anew(&mut self, changed: &Changed) {
        self.with_people(|game, people| {
            if people.relations == *changed {
                return;
            }
            people.relations = changed.clone();
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.set_relations(bots::relations(&people.mission.cast, changed));
            }
        });
    }

    /// The story gives these men this order; None: they go back to their own lives. Whoever has not come yet does it once he comes.
    pub(crate) fn order(&mut self, men: &[usize], order: Option<&Order>) {
        if let Some(people) = self.own.people_mut() {
            men.iter().for_each(|&man| people.standing.scene_hold.lets_go(man));
        }
        self.gives(men, &Orders::of_the_story(order));
    }

    /// Sends them to the point, to stay there.
    pub(crate) fn walk_to(&mut self, men: &[usize], to: &Name, pace: Option<GoPace>) {
        if let Some(people) = self.own.people_mut() {
            for &man in men {
                people.standing.scene_hold.sends(man, to);
            }
        }
        self.gives(men, &Orders::going(to, pace));
    }

    fn gives(&mut self, men: &[usize], orders: &Orders) {
        self.with_people(|game, people| {
            // What a man was told to face where he stood is done with once he has something else to do.
            for &man in men {
                if let (Some(place), Some(walkers)) = (people.men.place_of(man), game.walkers.as_mut()) {
                    walkers.bots.unfaces(place);
                }
            }
            game.hands_an_order(people, men, orders);
        });
    }

    fn hands_an_order(&mut self, people: &mut People, men: &[usize], orders: &Orders) {
        for &man in men {
            people.standing.quarries.is_ordered(people.mission.cast.men()[man].group, orders.order());
            people.standing.orders[man] = orders.clone();
            people.standing.postures[man].is_ordered(orders.order());
            people.in_steps.forget(man);
        }
        people.hunt_anew(orders.order());
        self.has_new_duties(people, men);
    }

    /// These men do something else from now on: each who is in the match hears of his duty, and whoever's duty hangs on
    /// theirs too.
    pub(super) fn has_new_duties(&mut self, people: &mut People, men: &[usize]) {
        for man in people.whom_it_concerns(men) {
            if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                self.has_a_duty(people, man, &entry);
            }
        }
    }

    /// The short scene of this name is shown, or none: its characters are held, and those whom it let go take up their
    /// own duties again. Before the step's deeds, so that what they order a character of the scene is done.
    /// `parts`: who has each part, whom the scene holds as it holds its characters.
    pub(super) fn scene_holds(&mut self, cutscene: Option<&Name>, parts: &BTreeMap<Name, usize>, now: Instant) {
        let clock = self.bots_clock(self.clock(now));
        self.with_people(|game, people| {
            let cast = &people.mission.cast;
            let scene = cutscene.and_then(|name| people.mission.cutscenes.get(name));
            let actors = scene.into_iter().flat_map(|scene| &scene.actors).map(|name| cast.man(name));
            let holders = scene.into_iter().flat_map(|scene| scene.roles.keys()).filter_map(|role| parts.get(role).copied());
            let men: Vec<usize> = actors.chain(holders).collect();
            let view = game.walkers.as_ref().map(|walkers| walkers.bots.view(&clock));
            let here = |man: usize| {
                let seen = view.as_ref()?.places.get(people.men.place_of(man)?).filter(|seen| seen.present && seen.alive)?;
                Some((seen.feet, seen.yaw))
            };
            let changed = people.standing.scene_hold.casts(&men, here);
            game.has_new_duties(people, &changed);
        });
    }

    /// This man of the cast is to hold himself so from now on.
    pub(crate) fn has_him_pose(&mut self, man: usize, told: &Bearing) {
        self.with_people(|game, people| {
            let pose_gun = people.mission.shared.motions.poses.get(&told.pose).and_then(|pose| pose.gun);
            people.standing.postures[man].takes(told, pose_gun);
            game.has_new_duties(people, &[man]);
        });
    }

    /// Tells the games whose gun is not to be seen from now on and whose is again, and the server's bots who keeps his at the
    /// ready.
    pub(super) fn tell_how_guns_are_carried(&mut self, now: Instant) {
        self.with_people(|game, people| {
            let places: Vec<usize> = people.men.bodies().collect();
            for place in places {
                let man = people.men.man_at(place);
                let posture = man.map(|man| &people.standing.postures[man]);
                let away = posture.is_some_and(Posture::has_gun_away);
                let of_pastime = man.and_then(|man| people.pastime_bearing(man)?.gun);
                let ready = posture.is_some_and(|posture| posture.keeps_gun_ready(of_pastime));
                let held = man.is_some_and(|man| people.standing.scene_hold.of(man).is_some());
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.is_in_a_scene(place, held);
                    walkers.bots.keeps_gun_ready(place, ready);
                    walkers.bots.sees_gun(place, !away);
                }
                // A man who has no body yet is told of once he has one.
                if away && !people.has_body(place) {
                    continue;
                }
                if let Some(stowed) = people.stows.news(place, away) {
                    game.command(people, Command::Stow { place: named(place), stowed }, now);
                }
            }
        });
    }

    /// Nobody works on at a thing that is destroyed: whoever was to wreck it goes back to his own life.
    pub(super) fn call_off_the_wrecking(&mut self, is_destroyed: impl Fn(&Name) -> bool) {
        let Some(people) = self.own.people() else {
            return;
        };
        let is_at_it = |man: &usize| matches!(people.standing.orders[*man].order(), Some(Order::Wreck { target, .. }) if is_destroyed(target));
        let men: Vec<usize> = (0..people.standing.orders.len()).filter(is_at_it).collect();
        if !men.is_empty() {
            self.order(&men, None);
        }
    }

    /// The games show as destroyed what the story has destroyed.
    pub(super) fn show_destroyed(&mut self, is_destroyed: impl Fn(&Name) -> bool, now: Instant) {
        self.with_people(|game, people| {
            for command in people.shown.turns(is_destroyed) {
                game.command(people, command, now);
            }
        });
    }

    /// The mission's bots hold their fire and their throws for the things of their own side that still stand.
    pub(super) fn spare_the_things(&mut self, is_destroyed: impl Fn(&Name) -> bool) {
        self.with_people(|game, people| {
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.spare_things(people.shown.spared(is_destroyed));
            }
        });
    }

    /// The story has ended the fight. The games let nobody come to harm from now on and stop the time of whoever lies, no
    /// wave that is still to come does, the mission's people fight nobody and wreck nothing, and the players' enemies who
    /// are left go away.
    pub(super) fn end_fight(&mut self, now: Instant) {
        self.with_people(|game, people| {
            game.command(people, Command::FightEnded, now);
            people.standing.fight_over = true;
            let men = people.mission.cast.men();
            for (man, member) in men.iter().enumerate() {
                if member.wave.is_some() {
                    people.standing.bodies.call_off(man);
                }
            }
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.end_the_fight();
            }
            let broke_off = people.break_off();
            game.has_new_duties(people, &broke_off);
        });
        self.call_off_the_wrecking(|_| true);
    }

    /// A fight that was over at the checkpoint is over for the games and the bots that began anew.
    pub(super) fn tell_the_end_of_the_fight_again(&mut self, people: &mut People, now: Instant) {
        if !people.standing.fight_over {
            return;
        }
        self.command(people, Command::FightEnded, now);
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.end_the_fight();
        }
    }

    /// What a group does in a fight from now on. One of whom nobody has a place in this match does nothing.
    pub(super) fn plan(&mut self, plan: &Plan) {
        let Some(people) = self.own.people_mut() else {
            return;
        };
        people.standing.quarries.has_plan(plan);
        let men = people.mission.cast.men().into_iter().enumerate();
        let mut places = men.filter(|(_, man)| *man.group == plan.group).filter_map(|(man, _)| people.men.place_of(man));
        let place = places.next();
        if let (Some(walkers), Some(place)) = (self.walkers.as_mut(), place) {
            walkers.bots.plans(place, people.tasks_of(&plan.group, &plan.tasks));
            walkers.bots.has_haven(place, people.haven_of(plan));
            walkers.bots.has_order_back(place, people.order_back_of(plan));
        }
    }

    /// Has the hands of whoever is at `place` in the motion of this row from now on, or in none. The games are told when it
    /// changes.
    fn keep_at_work(&mut self, people: &mut People, place: usize, motion: Option<MotionRow>, now: Instant) {
        if people.at_work.get(&place).copied() == motion {
            return;
        }
        match motion {
            Some(row) => people.at_work.insert(place, row),
            None => people.at_work.remove(&place),
        };
        self.command(people, Command::Job { place: named(place), motion }, now);
    }

    /// The players who hold the key at a use with a motion, each with the work's name; all of them.
    pub(super) fn players_work(&mut self, working: &[(usize, Name)], now: Instant) {
        self.with_people(|game, people| {
            let mission = people.mission.clone();
            let ended = people.at_work.keys().copied().filter(|&place| {
                people.men.man_at(place).is_none() && working.iter().all(|&(of, _)| of != place)
            });
            for place in ended.collect::<Vec<_>>() {
                game.keep_at_work(people, place, None, now);
            }
            for (place, work) in working {
                game.keep_at_work(people, *place, work_row(&mission.shared.motions, work.as_str()), now);
            }
        });
    }

    /// Gives the mission's thing to the man who has been at it long enough, and takes it from him who has, where it is to
    /// be; and has whoever carries go by where it is now.
    pub(super) fn carry_things(&mut self, now: Instant) {
        // The games still hold the run that ends.
        if self.is_restart_unshown() {
            return;
        }
        let time = self.clock(now);
        self.with_people(|game, people| {
            if std::mem::take(&mut people.has_mustered) {
                game.sends_the_friends_on(people);
            }
            let mission = people.mission.clone();
            let men = people.standing.orders.iter().enumerate();
            let carriers: Vec<(usize, usize, Option<CarryTo>)> = men
                .filter_map(|(man, orders)| match orders.order() {
                    Some(Order::Carry { to, .. }) => Some((man, people.men.place_of(man)?, to.clone())),
                    _ => None,
                })
                .collect();
            let Some(walkers) = game.walkers.as_mut() else {
                return;
            };
            let moving: Vec<_> = carriers.iter().map(|(_, place, _)| (*place, walkers.bots.hands_move(*place, time))).collect();
            let lost: Vec<_> = carriers.iter().filter(|(_, place, _)| walkers.bots.has_lost_his_way(*place)).collect();
            let done: Vec<_> = carriers.iter().filter(|(_, place, _)| walkers.bots.has_done_with_the_thing(*place, time)).collect();
            // A man who is told something else than to carry is in no motion of the thing any more.
            let dropped = people.at_work.keys().copied().filter(|&place| {
                people.men.man_at(place).is_some() && moving.iter().all(|&(of, _)| of != place)
            });
            for (place, motion) in dropped.collect::<Vec<_>>().into_iter().map(|place| (place, None)).chain(moving) {
                game.keep_at_work(people, place, motion, now);
            }
            for (_, place, to) in done {
                let to = to.as_ref().and_then(|to| Destination::of(&mission, to));
                if let Some(command) = people.thing.as_mut().and_then(|thing| thing.done_by(*place, to)) {
                    log::info!("Match {:#x}: the player {place}, a mission's man, has done with its thing: {command:?}", game.id);
                    game.command(people, command, now);
                }
            }
            for &(man, place, _) in lost {
                if people.falls_back(man, place)
                    && let Some(entry) = people.standing.bodies.entry_of(man).cloned()
                {
                    log::info!("Match {:#x}: the player {place}, a mission's man, cannot walk the player's way: he falls back", game.id);
                    game.has_a_duty(people, man, &entry);
                }
            }
            let Some(thing) = people.thing.as_mut() else {
                return;
            };
            if !thing.has_news() {
                return;
            }
            let holder = thing.holder();
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.thing_is_in_hands(holder);
                people.treats_them(walkers);
            }
            for &(man, ..) in &carriers {
                if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                    game.has_a_duty(people, man, &entry);
                }
            }
        });
    }

    /// For the tests whose games run no rule: they take up the thing that they were told to give to somebody.
    #[cfg(test)]
    pub(crate) fn games_take_the_thing(&mut self) {
        self.with_people(|_, people| {
            if let Some(thing) = people.thing.as_mut() {
                thing.games_take_it();
            }
        });
    }

    /// Those who waited for the squad to set out have their duties again.
    fn sends_the_friends_on(&mut self, people: &mut People) {
        for man in 0..people.standing.orders.len() {
            if people.is_friend(man)
                && let Some(entry) = people.standing.bodies.entry_of(man).cloned()
            {
                self.has_a_duty(people, man, &entry);
            }
        }
    }

    /// What a player has done with the mission's thing by the use key.
    pub(super) fn handle_the_thing(&mut self, handled: &Handled, now: Instant) {
        self.with_people(|game, people| {
            if let Some(command) = people.thing.as_mut().and_then(|thing| thing.handled(handled)) {
                log::info!("Match {:#x}: {handled:?} of its thing: {command:?}", game.id);
                game.command(people, command, now);
            }
        });
    }

    /// A player tells a friend to wait where he is, or to come along, at this time of the story.
    pub(super) fn tell_a_friend(&mut self, told: &ToldAFriend, at: StoryTime) {
        let ToldAFriend { by, friend, word } = told;
        self.with_people(|game, people| {
            let man = people.mission.cast.man(friend);
            // He looks at who speaks to him, whether he does as told or not.
            if let (Some(walkers), Some(place)) = (game.walkers.as_mut(), people.men.place_of(man)) {
                walkers.bots.is_spoken_to(place, *by);
            }
            let does_it = people.standing.orders[man].hears(*word, *by, at.duration());
            if let Some(entry) = people.standing.bodies.entry_of(man).filter(|_| does_it).cloned() {
                log::info!("Match {:#x}: player {by} tells '{friend}': {word:?}", game.id);
                game.has_a_duty(people, man, &entry);
                if let (Some(walkers), Some(place)) = (game.walkers.as_mut(), people.men.place_of(man)) {
                    let answer = if *word == FriendWord::Wait {
                        Bark::WaitsHere
                    } else if walkers.bots.is_sheltering(place) {
                        Bark::PinnedDown
                    } else {
                        Bark::ComesAlong
                    };
                    walkers.bots.says(place, answer);
                }
            }
        });
    }

    /// The server's bot that plays this man, who came in at `entry`, does his duty from now on.
    pub(super) fn has_a_duty(&mut self, people: &mut People, man: usize, entry: &Name) {
        people.takes_a_post(man, self.id);
        let duty = people.duty(man, entry);
        if let (Some(walkers), Some(place)) = (self.walkers.as_mut(), people.men.place_of(man)) {
            let is_dog = people.is_dog(man);
            walkers.bots.give_duty(place, Some(duty));
            walkers.bots.orders_to_wreck(place, people.job_of(man));
            walkers.bots.has_an_order(place, !people.is_free(man));
            walkers.bots.is_told_to(place, people.fights_as(man));
            walkers.bots.set_dog(place, is_dog);
            walkers.bots.hold_dog(place, is_dog && !people.is_free(man));
            walkers.bots.treat(place, people.treated(man));
        }
        self.is_with_his_mates(people, man);
    }

    /// The bot that plays this man knows with whom he walks, sits or stands on his duty.
    fn is_with_his_mates(&mut self, people: &People, man: usize) {
        let mut mates: Vec<usize> = match people.standing.guards.mates(&people.mission, &people.standing.holders, man) {
            Some(mates) if people.is_free(man) => mates.into_iter().filter_map(|mate| people.men.place_of(mate)).collect(),
            _ => bots::beside(&people.mission, &people.standing.holders, &people.men, |mate| people.is_free(mate), man),
        };
        // While a post changes hands the two are mates: one who does not answer is missed.
        let other = people.standing.reliefs.as_ref().and_then(|reliefs| reliefs.changing_with(man, &people.standing.holders));
        let other = other.and_then(|other| people.men.place_of(other)).filter(|place| !mates.contains(place));
        mates.extend(other);
        if let (Some(walkers), Some(place)) = (self.walkers.as_mut(), people.men.place_of(man)) {
            walkers.bots.put_beside(place, mates);
        }
    }

    /// A man of a site walks over to relieve another, and the two change places once they have stood together.
    pub(super) fn relieve_guards(&mut self, now: Instant) {
        let Some(story_clock) = self.own.story().map(Story::clock) else {
            return;
        };
        let now = self.clock(now);
        let clock = self.bots_clock(now);
        self.with_people(|game, people| {
            let changed = game.walkers.as_mut().map(|walkers| {
                let view = walkers.bots.view(&clock);
                let looked = people.relieve(&view, &walkers.bots, now, story_clock.at(now), game.id);
                for missed in &looked.missed {
                    people.misses(missed, &mut walkers.bots, now, game.id);
                }
                looked.changed
            });
            for &man in changed.iter().flatten() {
                if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                    game.has_a_duty(people, man, &entry);
                }
            }
            let men = 0..people.mission.cast.men().len();
            // Those with whom a man stood or sat before are told too.
            if changed.is_some_and(|changed| !changed.is_empty()) {
                for man in men.clone().filter(|&man| people.is_free(man)) {
                    game.is_with_his_mates(people, man);
                }
            }
            for man in men {
                // The bots count by the match's clock.
                let from = people.relieved_from(man).map(|from| story_clock.match_time(from, now));
                if let (Some(walkers), Some(place)) = (game.walkers.as_mut(), people.men.place_of(man)) {
                    walkers.bots.expect_relief(place, from);
                }
            }
        });
    }

    /// The men of a mission take their places on guard and their patrols other ways, once their groups have settled to stay so for the rest
    /// of the run.
    pub(super) fn post_guards(&mut self, now: Instant) {
        let now = self.clock(now);
        self.with_people(|game, people| {
            let changed = game.walkers.as_ref().map(|walkers| people.take_places(&walkers.bots, now)).unwrap_or_default();
            for (man, is_moved) in changed {
                let entry = people.standing.bodies.entry_of(man).cloned();
                match entry.filter(|_| is_moved) {
                    Some(entry) => {
                        log::info!("Match {:#x}: the mission's man {man} has another place or way, for his group stays on guard", game.id);
                        game.has_a_duty(people, man, &entry);
                    }
                    None => game.is_with_his_mates(people, man),
                }
            }
        });
    }

    /// Whoever of a mission's people sleeps inside comes out if he is needed.
    pub(super) fn call_men_out(&mut self, now: Instant) {
        let now = self.clock(now);
        let (people, story) = self.own.people_and_story();
        let (Some(people), Some(story), Some(walkers)) = (people, story, self.walkers.as_ref()) else {
            return;
        };
        people.call_out(&walkers.bots, now, story.clock().at(now), self.id);
    }

    /// The games are told which of the rows over things that are looked for are gone, or are there again.
    pub(super) fn show_sought(&mut self, story: &Story, now: Instant) {
        self.with_people(|game, people| {
            for command in people.lying_things.turns(story.sought()) {
                game.command(people, command, now);
            }
        });
    }

    /// A step plays a sound: the games hear it from its point.
    pub(super) fn sound_from(&mut self, mission: &Mission, at: &Name, name: &Name, now: Instant) {
        self.with_people(|game, people| {
            if let Some(sound) = sound_of_step(mission, at, name) {
                log::info!("Match {:#x}: the sound '{name}' is played at the point '{at}'", game.id);
                game.command(people, Command::BeginSound(sound), now);
            }
        });
    }

    /// A step ends a sound that goes on at a point.
    pub(super) fn silences(&mut self, mission: &Mission, at: &Name, name: &Name, now: Instant) {
        self.with_people(|game, people| {
            if let Some(sound) = sound_of_step(mission, at, name) {
                game.command(people, Command::EndSound(sound), now);
            }
        });
    }

    /// The man of this place makes a noise: the games hear it from him. A man who does not live makes none.
    pub(super) fn makes_a_noise(&mut self, people: &mut People, place: usize, noise: Noise, now: Instant) {
        let alive = people.men.man_at(place).is_some_and(|man| people.presence(man) == Presence::Alive);
        let kind = SoundKind::named(noise.written()).expect("every noise of the language is a sound of the game");
        if alive {
            let said = Utterance { place: named(place), heard: Heard::Noise(kind) };
            self.command(people, Command::Say(said), now);
        }
    }

    /// Men begin to say recorded lines: the games play each from the man who says it. A man who does not live says nothing.
    pub(super) fn says_lines(&mut self, lines: &[Voiced], now: Instant) {
        self.with_people(|game, people| {
            for &Voiced { man, speaker, kind, take } in lines {
                let alive = people.presence(man) == Presence::Alive;
                let Some(place) = people.men().place_of(man).filter(|_| alive) else { continue };
                let heard = Heard::Line { speaker, kind, take };
                game.command(people, Command::Say(Utterance { place: named(place), heard }), now);
            }
        });
    }

    /// A step sets off a blast: the games show it at its point, and hurt by it if it hurts.
    pub(super) fn blast_at(&mut self, mission: &Mission, at: &Name, harm: BlastHarm, now: Instant) {
        self.with_people(|game, people| {
            if let Some(blast) = blast_of_step(mission, at, harm) {
                log::info!("Match {:#x}: a blast goes off at the point '{at}'", game.id);
                game.command(people, Command::Blast(blast), now);
                let time = game.clock(now);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.goes_off(bots::at(&mission.map, at), time);
                }
            }
        });
    }

    /// The games show the lamps, fires and smokes as the story has switched them, and the mission's bots see no farther
    /// through a smoke that is on than a player does.
    pub(super) fn show_effects(&mut self, story: &Story, now: Instant) {
        let time = self.clock(now);
        self.with_people(|game, people| {
            for command in people.switched.turns(story.effects()) {
                game.command(people, command, now);
            }
            let smokes = smokes_at(&people.mission, story.effects());
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.mission_smokes(&smokes, time);
            }
        });
    }

    /// The games give the squad its night vision, or take it away, as the story last said, and are told who has his
    /// goggles down: the players as their games say, and the mission's men who wear goggles, who see by night from now on.
    pub(super) fn show_night_vision(&mut self, story: &Story, now: Instant) {
        let time = self.clock(now);
        self.with_people(|game, people| {
            if let Some(command) = people.night_vision.says(story.night_vision()) {
                log::info!("Match {:#x}: {command:?}", game.id);
                game.command(people, command, now);
            }
            let (mut worn, mut up) = (Vec::new(), Vec::new());
            for man in 0..people.mission.cast.men().len() {
                let Some(place) = people.men.place_of(man) else { continue };
                let wears = story.has_night_vision(man);
                let is_up = wears && story.has_goggles_up(man);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.sees_in_dark(place, wears && !is_up);
                }
                if wears {
                    let place = u8::try_from(place).ok().and_then(Place::new);
                    worn.extend(place);
                    up.extend(place.filter(|_| is_up));
                }
            }
            people.night_vision.wear(worn.into_iter().collect(), up.into_iter().collect());
            let is_in = |index: usize| game.came_in(index) && !game.has_left(index);
            if let Some(command) = people.night_vision.shows(is_in, time) {
                game.command(people, command, now);
            }
            let bags = (0..PLACES).filter(|&place| {
                people.men.man_at(usize::from(place)).is_some_and(|man| story.wears(man) == Some(WornThing::GogglesBag))
            });
            if let Some(command) = people.worn.says(bags.filter_map(Place::new).collect()) {
                log::info!("Match {:#x}: {command:?}", game.id);
                game.command(people, command, now);
            }
        });
    }

    /// The game of the player at `index` has switched its goggles: its place in the match is told at the story's next
    /// look.
    pub(super) fn goggles_switched(&mut self, index: usize, switched: Switched) {
        let Some(peer) = self.peers.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        if !switched.follows(peer.goggles_newest) {
            return;
        }
        peer.goggles_newest = Some(switched.number);
        self.with_people(|_, people| people.night_vision.hears(index, switched.down));
    }

    /// A bell of a mission's site is struck: the games let it ring from where it hangs, and the log says when on the match's clock.
    pub(super) fn sound_struck_bells(&mut self, now: Instant) {
        self.with_people(|game, people| {
            let strikes = game.walkers.as_mut().map(|walkers| walkers.bots.take_strikes()).unwrap_or_default();
            for Strike { at, ms } in strikes {
                log::info!("Match {:#x}: the bell at {:.1} {:.1} {:.1} is struck at {ms} ms", game.id, at.x, at.y, at.z);
                if let Some(bell) = sound_of_bell(&people.mission.map, at) {
                    game.command(people, Command::BeginSound(bell), now);
                }
            }
        });
    }

    /// Raises every group living at `site` to fighting alarm immediately, and rings its bell if it has one.
    pub(super) fn alarm_site(&mut self, site: &Name, now: Instant) {
        let ms = self.clock(now);
        self.with_people(|game, people| {
            let Some(site_def) = people.mission.map.sites.get(site) else {
                return;
            };
            let cast = &people.mission.cast;
            let has_living = cast
                .men()
                .into_iter()
                .enumerate()
                .any(|(man, member)| {
                    matches!(&cast.groups[member.group].life, Some(Routine::Site(s)) if s == site)
                        && people.standing.bodies.presence(man) == Presence::Alive
                });
            if !has_living {
                log::info!("Match {:#x}: site '{site}' alarm skipped (no living members)", game.id);
                return;
            }
            let scopes: Vec<_> = cast
                .groups
                .iter()
                .filter(|(_, group)| matches!(&group.life, Some(Routine::Site(s)) if s == site))
                .map(|(group_name, _)| crate::v026g::missions::bots::scope_of(cast, group_name))
                .collect();
            let point = site_def.alarm.as_ref().unwrap_or(&site_def.center);
            let at = people.mission.map.points[point].position;
            let at_v = Vec3::new(at.x as f32, at.y as f32, at.z as f32);
            log::info!("Match {:#x}: site '{site}' raised by alarm at {ms} ms", game.id);
            if let Some(walkers) = game.walkers.as_mut() {
                walkers.bots.alarm_site(&scopes, at_v, ms);
            }
            if site_def.alarm.is_some()
                && let Some(bell) = sound_of_bell(&people.mission.map, at_v)
            {
                game.command(people, Command::BeginSound(bell), now);
            }
        });
    }

    /// The men at the radios ask the groups that are elsewhere. A group that does not answer puts the one that asked on guard, and a man of
    /// that goes to look for it.
    pub(super) fn make_roll_calls(&mut self, now: Instant) {
        let now = self.clock(now);
        let (people, story) = self.own.people_and_story();
        let (Some(people), Some(story), Some(walkers)) = (people, story, self.walkers.as_mut()) else {
            return;
        };
        let at = story.clock().at(now);
        let mission = people.mission.clone();
        let begun = people.standing.roll_calls.take();
        let mut calls = begun.unwrap_or_else(|| RollCalls::begin(&mission, at, self.id));
        let on_air = OnAir { people: &*people, bots: &walkers.bots, story: Some(story) };
        let said = calls.step(&mission, at, &on_air);
        // A camp with a radio that works tells of its fight to those who are too far to hear it.
        let men = mission.cast.men();
        let radios: Vec<(usize, bool)> = mission
            .cast
            .groups
            .iter()
            .filter_map(|(name, group)| {
                let Some(Routine::Site(site)) = &group.life else {
                    return None;
                };
                let radio = mission.map.sites[site].radio.as_ref()?;
                let man = (0..men.len()).find(|&man| men[man].group == name && people.presence(man) == Presence::Alive)?;
                Some((people.men.place_of(man)?, on_air.works(radio)))
            })
            .collect();
        for (place, works) in radios {
            walkers.bots.has_radio(place, works);
        }
        walkers.bots.hears_of_radios(|radio| story.has_radio_at(radio), |man| people.presence(man) == Presence::Alive);
        people.standing.roll_calls = Some(calls);
        for said in said {
            let Some(place) = people.men.place_of(said.man()) else {
                continue;
            };
            match said {
                Said::GoesTo { at, .. } => walkers.bots.speaks_at(place, Some(bots::at(&mission.map, &at))),
                Said::Leaves(_) => walkers.bots.speaks_at(place, None),
                Said::Asks(_) => walkers.bots.says(place, Bark::RollCall),
                Said::Answers(_) => walkers.bots.says(place, Bark::RollAnswer),
                Said::HearsNothing { group, places, .. } => {
                    log::info!("Match {:#x}: the group '{group}' does not answer the radio", self.id);
                    walkers.bots.says(place, Bark::Missing);
                    walkers.bots.hears_no_answer(place, places.iter().map(|point| bots::at(&mission.map, point)).collect(), now);
                }
            }
        }
    }

    /// Tells the games which of a mission's men goes calmly from now on and which no more, and the server's own reckoning of them the
    /// same, for the tick in which the games have it.
    pub(super) fn tell_who_is_calm(&mut self, now: Instant) {
        self.with_people(|game, people| {
            let mut news = game.walkers.as_ref().map(|walkers| walkers.bots.calm_to_tell()).unwrap_or_default();
            news.retain(|&(place, _)| people.has_body(place));
            for (place, calm) in news {
                let after = game.command(people, Command::Calm { place: named(place), calm }, now);
                if let Some(walkers) = game.walkers.as_mut() {
                    walkers.bots.tell_calm(place, after - TICK_MS, calm);
                }
            }
        });
    }

    /// Has each man whose post has a pose play its motion while he holds it, and end it when he does so no more. A trouble ends
    /// it by itself: a man who is calm no more plays no motion.
    pub(super) fn tell_who_holds_a_pose(&mut self, now: Instant) {
        let clock = self.bots_clock(self.clock(now)).clock;
        self.with_people(|game, people| {
            game.look_to_the_seats(people);
            let places: Vec<usize> = people.men.bodies().filter(|&place| people.has_body(place)).collect();
            for place in places {
                let holds = game.walkers.as_ref().is_some_and(|walkers| walkers.bots.holds_pose(place));
                // a motion that he is making is not to be played over: the pose comes back once it has ended
                if holds && game.walkers.as_ref().is_some_and(|walkers| walkers.bots.is_playing(place, clock)) {
                    continue;
                }
                let pose = people.pose_of(place).filter(|_| holds);
                let pose = people.as_he_sits_on(place, pose);
                if pose == people.posed.get(&place).copied() {
                    continue;
                }
                game.command(people, Command::Motion { place: named(place), motion: pose }, now);
                if let Some(row) = pose {
                    people.posed.insert(place, row);
                }
            }
        });
    }

    /// The man with whom a talk is held turns to who talks with him.
    pub(super) fn turn_to_the_talker(&mut self, talk: Option<(Name, usize)>) {
        let held = talk.and_then(|(man, player)| {
            let people = self.own.people()?;
            Some((people.men.place_of(people.mission.cast.man(&man))?, player))
        });
        if let Some(walkers) = self.walkers.as_mut() {
            walkers.bots.talks_with(held);
        }
    }

    /// The games are told this word of a door.
    pub(crate) fn tell_door(&mut self, door: &Name, word: DoorWord, now: Instant) {
        self.with_people(|game, people| match people.doors.tell(door, word) {
            Some(command) => {
                log::info!("Match {:#x}: the door '{door}': {word:?}", game.id);
                game.command(people, command, now);
            }
            None => log::error!("Match {:#x}: the mission has no door '{door}'", game.id),
        });
    }

    /// The man of this name is to open or shut the door with his own hands.
    pub(super) fn has_him_turn(&mut self, man: &Name, door: &Name, word: DoorWord, now: Instant) {
        let time = self.clock(now);
        self.with_people(|game, people| {
            let man = people.mission.cast.man(man);
            people.doors.sends(door, word, man, time);
            if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                game.has_a_duty(people, man, &entry);
            }
        });
    }

    /// The hands at doors: a man who is at his door takes the handle, and the leaf of one whose motion has come so far
    /// moves. Returns the doors that men have opened, each with who did.
    pub(super) fn work_doors(&mut self, found: &BTreeSet<Name>, now: Instant) -> Vec<(Name, Who)> {
        let time = self.clock(now);
        let clock = self.bots_clock(time);
        let mut opened = Vec::new();
        self.with_people(|game, people| {
            let map = people.map();
            let Some(walkers) = game.walkers.as_mut() else { return };
            // Notify bots of doors opened since the last tick (`S-14` / `S-28`).
            for (row, at, starts_open, by_man) in people.doors.take_newly_opened() {
                let by_place = by_man.and_then(|man| people.men.place_of(man));
                walkers.bots.note_door_opened(row, on_map(at), starts_open, by_place, time);
            }
            // Bots that stand at a door ask for it; the hands below open it.
            for (place, row) in walkers.bots.take_door_asks() {
                if let (Some(man), Some(door)) = (people.men.man_at(place), people.doors.named(row).cloned()) {
                    people.doors.asks(&door, DoorWord::Open, man, time);
                }
            }
            let cast = people.mission.cast.men();
            let bodies: Vec<(usize, &Name)> = cast
                .iter()
                .enumerate()
                .filter_map(|(man, of)| Some((people.men.place_of(man)?, &people.mission.cast.groups[of.group].side)))
                .collect();
            walkers.bots.doors_stand(&people.doors.of_bots(&people.mission, found, &bodies));
            let view = walkers.bots.view(&clock);
            let (men, bots) = (&people.men, &walkers.bots);
            let man = |man: usize| {
                let place = men.place_of(man)?;
                let seen = view.places.get(place).filter(|seen| seen.alive)?;
                let is_calm = bots.is_told_calm(place) && bots.is_at_ease(place, clock.clock) != Some(false);
                Some(ManNow { feet: position(seen.feet), yaw: seen.yaw, stands_still: seen.speed() <= STANDS_MPS, fights: !is_calm })
            };
            let walks = |from: Position, to: Position| {
                let from = on_map(from);
                map.as_deref().is_none_or(|map| goes_on(map, from, on_map(to) - from).is_some())
            };
            for does in people.doors.hands(time, &people.mission.shared.motions, man, walks) {
                match does {
                    HandDoes::IsFree { man } => {
                        if let Some(entry) = people.standing.bodies.entry_of(man).cloned() {
                            game.has_a_duty(people, man, &entry);
                        }
                    }
                    HandDoes::Steps { man, to } => {
                        if let Some(place) = people.men.place_of(man) {
                            game.steps_to_a_door(place, &to);
                        }
                    }
                    HandDoes::Begins { man, at, motion, lasts } => {
                        if let Some(place) = people.men.place_of(man) {
                            game.works_at_a_door(people, place, &at, motion, lasts, now);
                        }
                    }
                    HandDoes::LetsGo { man, plays } => {
                        if let Some(place) = people.men.place_of(man) {
                            game.lets_a_door_go(people, place, plays, now);
                        }
                    }
                    HandDoes::Moves { man, door, word } => {
                        if let Some(command) = people.doors.turn(&door, word) {
                            log::info!("Match {:#x}: man {man} at the door '{door}': {word:?}", game.id);
                            if word.is_opening() {
                                people.doors.note_opened_by(&door, man);
                            }
                            game.command(people, command, now);
                            let man = &people.mission.cast.men()[man];
                            let who = man.character.map_or_else(
                                || Who::Company(Company::Group(man.group.clone())),
                                |character| Who::Character(character.name.clone()),
                            );
                            if word.is_opening() {
                                opened.push((door, who));
                            }
                        }
                    }
                }
            }
        });
        opened
    }
    /// Tells the games how the mission has ended, and nothing else any more. The match is over when they have shown it for a
    /// while: by this server's clock, whatever their worlds say, for one that is not believed would hold the end up.
    pub(super) fn end_mission(&mut self, verdict: Verdict, now: Instant) {
        let told = self.with_people(|game, people| {
            people.commanded.give_all_up();
            game.command(people, Command::End(verdict), now)
        });
        let Some(told) = told else {
            return;
        };
        let at = told + self.settings.timing.mission_end_delay_ms;
        log::info!("Match {:#x}: its mission has ended ({verdict:?}); the match is over at {at} ms", self.id);
        self.mode_end_at = Some(at);
    }

    /// The games are told of the mission's end again if a world shows that it got lost.
    pub(super) fn tell_end_again(&mut self, now: Instant) {
        self.with_people(|game, people| {
            if let Some(news) = people.news.take() {
                let again = people.lost(&news);
                game.command_again(people, again, now);
            }
        });
    }

    /// For the tests: where this group was told that one of those is whom `of` names.
    #[cfg(test)]
    pub(crate) fn told_where(&self, group: &Name, of: &::mission::Who) -> Option<Vec3> {
        self.own.people()?.standing.quarries.told_where(group, of)
    }

    /// For the tests: whether the enemies pick the man at this place last.
    #[cfg(test)]
    pub(crate) fn is_chosen_last(&self, place: usize) -> bool {
        self.walkers.as_ref().is_some_and(|walkers| walkers.bots.is_chosen_last(place))
    }

    /// For the tests: the place of the man behind whom the man at `place` walks a route by himself.
    #[cfg(test)]
    pub(crate) fn file_of(&self, place: usize) -> Option<usize> {
        let people = self.own.people()?;
        people.goes_behind(people.men.man_at(place)?)
    }

    /// For the tests: where this man has his post.
    /// What the story has ordered the man of the mission with this number.
    #[cfg(test)]
    pub(crate) fn order_of(&self, man: usize) -> Option<Order> {
        self.own.people()?.standing.orders[man].order().cloned()
    }

    #[cfg(test)]
    pub(crate) fn post_of(&self, man: usize) -> Option<::mission::map::Position> {
        self.own.people()?.standing.stands_at[man].map(position)
    }

    /// For the tests: how many of the mission's men the match had no body for, so that their wave came without them.
    #[cfg(test)]
    pub(crate) fn men_who_never_came(&self) -> usize {
        let Some(people) = self.own.people() else { return 0 };
        let men = 0..people.mission.cast.men().len();
        men.filter(|&man| people.presence(man) == Presence::NeverCame).count()
    }

    /// For the tests: how many commands were lost, and sent again.
    #[cfg(test)]
    pub(crate) fn commands_lost(&self) -> usize {
        self.own.people().map_or(0, |people| people.commands_lost)
    }

    fn command_again(&mut self, people: &mut People, lost: Vec<Command>, now: Instant) {
        #[cfg(test)]
        {
            people.commands_lost += lost.len();
        }
        for command in lost {
            log::warn!("Match {:#x}: the games did not get {command:?}: it is sent again", self.id);
            self.command(people, command, now);
        }
    }

    /// Commands the games. Gives the time after the last value of the command: a body whose life it is may enter then.
    pub(super) fn command(&mut self, people: &mut People, command: Command, now: Instant) -> u32 {
        self.command_from(people, command, 0, now)
    }

    /// Lanes on which `commands` can all be done on one tick, one lane each while there are enough, and the time by
    /// which the latest of them would be there: [`Game::command_on`] sends each to it.
    pub(super) fn lanes_together(&self, people: &People, commands: &[Command], now: Instant) -> (Vec<Option<usize>>, u32) {
        let bodies: Vec<usize> = people.men.bodies().collect();
        let mut lanes: Vec<Option<usize>> = Vec::new();
        for &command in commands {
            let is_free = |lane: &usize| !lanes.contains(&Some(*lane));
            let own = people.commanded.lane_of(command, &bodies);
            // Place-less commands (Hold, Music, Light, etc.) and player commands (not in `bodies`) pick the
            // least-busy free body lane instead of piling onto `bodies[0]`.
            let is_shared = command.place().is_none_or(|p| !bodies.contains(&usize::from(p.get())));
            let lane = if is_shared {
                bodies.iter().copied().filter(is_free).min_by_key(|&l| self.own_lane_from(l, 0, now)).or(own)
            } else {
                own.filter(is_free).or_else(|| bodies.iter().copied().filter(is_free).min_by_key(|&l| self.own_lane_from(l, 0, now))).or(own)
            };
            lanes.push(lane);
        }
        let ends = commands.iter().zip(&lanes).map(|(command, lane)| {
            let values = u32::try_from(command.values().count()).expect("a command's few values");
            lane.map_or(0, |lane| self.own_lane_from(lane, 0, now) + values * TICK_MS)
        });
        let end = ends.max().unwrap_or(0);
        (lanes, end)
    }

    /// Sends `command` on `lane` so that it is all there by the time `end` and not before it has to be.
    pub(super) fn command_on(&mut self, people: &mut People, command: Command, lane: Option<usize>, end: u32, now: Instant) -> u32 {
        let values = u32::try_from(command.values().count()).expect("a command's few values");
        self.sends_command(people, command, lane, end.saturating_sub(values * TICK_MS), now)
    }

    /// [`Game::command`] with no value of it before the tick `free_from`.
    pub(super) fn command_from(&mut self, people: &mut People, command: Command, free_from: u32, now: Instant) -> u32 {
        let bodies: Vec<usize> = people.men.bodies().collect();
        let is_shared = command.place().is_none_or(|p| !bodies.contains(&usize::from(p.get())));
        let lane = if is_shared && !bodies.is_empty() && !matches!(command, Command::Keep(_)) {
            bodies.iter().copied().min_by_key(|&l| self.own_lane_from(l, free_from, now))
        } else {
            people.commanded.lane_of(command, &bodies)
        };
        self.sends_command(people, command, lane, free_from, now)
    }

    fn sends_command(&mut self, people: &mut People, command: Command, lane: Option<usize>, free_from: u32, now: Instant) -> u32 {
        let Some(lane) = lane else {
            log::error!("Match {:#x}: {command:?} is of no body of the mission, and its games are not told it", self.id);
            return self.own_values_from(0, now);
        };
        let after = self.relay_own(lane, command.values().map(Value::byte), free_from, TooLate::IsGivenUp, now);
        people.commanded.add(after, command);
        if let Command::Motion { place, .. } | Command::Calm { place, calm: None } | Command::Spawn { place, .. } = command {
            people.posed.remove(&usize::from(place.get()));
        }
        if let Command::Pair { places, .. } = command {
            for place in places {
                people.posed.remove(&usize::from(place.get()));
            }
        }
        after
    }
}
