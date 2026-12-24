//! The stand-in camper in a mode with an artefact (`SRP_BENCH_CAMPER=<place>` in Catch the Artifact and in Artifact Hunt): the person who
//! keeps it. The bots among themselves have no such holder: in Catch theirs runs about the map with it (`plays::evade`), in the hunt theirs
//! brings it home.
//!
//! He keeps it in one of two ways ([`Keeps`]): in a corner, or on the move. The second is the hunt's: a man whose side leads walks about with
//! it and does not come home, so that who waits for him on his way home waits in vain.
//!
//! What he does was read from four live matches of 23 December 2026 against bots (18 holds of the people who won all four, and 17 lives begun after a death):
//! - **It lies: he goes for it** ([`Fetch`]), and takes it by the mode's own rule from the nearest floor that rule allows, with none of
//!   the margins the bots' play adds (`plays::press::stands_for`): a person takes it wherever the game lets him. The walk is the drive's,
//!   which ends none at the very edge of a floor and enters no zone that is on: with no other floor he waits as near to it as he can come.
//! - **He has it: to his spot, and there** ([`Hold`]). The live spots lay 0 to 26 m from where he took it (one of the 18 farther, 53 m), in most
//!   he was still within 9 s, and he was still for 78 % of the time he held it. He went back to the spot of an earlier hold whenever he took it that
//!   near to it again (4, 3, 2 and 2 holds a spot). So: the nearest spot he had if it is within [`NEAR_M`], else the best of the floors within
//!   that by the camper's own rule ([`pick_spot`]). A map of lone players has no human routes, by which that rule measures; the middles of
//!   its regions stand in for their points ([`ground_points`]). By them no floor near by is seen from fewer than the spot he took in 5 of the
//!   7 corners he settled in live. With `SRP_BENCH_CAMPER_SPOT_AT` his spot is that one before any other, if he
//!   took it no farther from it than he ever carried it to a spot live ([`CARRIED_M`]).
//! - **He watches the way in**, or the place of an enemy he knows (`SRP_BENCH_CAMPER_WATCH`), and answers from where he stands.
//! - **An enemy has it: he goes after him** ([`Errand::After`]) by the dot every map shows, at a run to the end, his view on the place for the
//!   last metres. Live he was 20 m from the bot that had it when that hold ended (median of 17) and took it himself after 12 of 22 of them.
//!   A fight on the way is his play's and his reflex's.
//! - **Nobody can have it yet, or a mate has it: he plays as any bot** of his tuning.
//!
//! After a death he goes straight on with what his world shows: back for it, or after the one who has it.
//!
//! He knows what a person knows: the artefact's place and its holder's dot, which every map shows, and what his own senses and memory
//! hold. His aim is the camper's (`SRP_BENCH_CAMPER_AIM`). Bench only: nothing of the release build changes.


use super::camper_move::nearest_known;
use super::standin_hunter::in_fight;
use super::*;
use crate::v026g::bots::control::Driver;
use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};
use crate::v026g::bots::path;
use crate::v026g::bots::plays::press::{PressFor, stands_for, view_on};
use crate::v026g::bots::plays::{Go, Intent, Look, Pace, UseOn};
use crate::v026g::bots::tactics::{Tactics, WayTo};
use crate::v026g::bots::think::Due;
use crate::v026g::bots::view::{ArtefactOnMap, MatchView, PlaceView, PutRule, TakeRule, still_eye};

/// His spot is this near where he took the artefact, metres.
const NEAR_M: f32 = 25.0;
/// The one of the settings may be this far, metres: the farthest of the 18 live ones.
const CARRIED_M: f32 = 53.0;
/// Any other is to be got to by a walk of at most this, metres, in the regions' own coarse measure.
const WALK_M: f32 = 50.0;
/// On the move his next place is this far from where he stands at least, metres (GUESS), and at most [`NEAR_M`].
const MOVE_M: f32 = 12.0;
/// The floors his spot is chosen among are this far apart, metres.
const APART_M: f32 = 2.5;
/// The points it is measured by are this far apart on one storey, metres.
const POINTS_APART_M: f32 = 6.0;
const STOREY_M: f32 = 2.5;
/// Where no floor to take it from is open he waits on the nearest that is, at most this far from it, metres, ...
const BESIDE_M: f32 = 25.0;
const BESIDE_WITHIN_M: f32 = 1.0;
/// ... and looks again so often, ms.
const LOOK_AGAIN_MS: u32 = 1_000;
/// He has his view on the place of the one who has it from here on, metres, and goes on till he is there.
const AFTER_LOOK_M: f32 = 15.0;
const AFTER_WITHIN_M: f32 = 2.0;
/// He looks at the artefact from here on, metres.
const LOOK_M: f32 = 5.0;
/// He is at the floor to take it from within this, metres.
const AT_FLOOR_M: f32 = 0.3;
/// On the way he presses only once the view takes it from this far beside his place too, metres: a body at a run is a few decimetres off
/// where it is reckoned to be. Standing he presses at once.
const MARGIN_M: f32 = 0.2;
/// A press shows in a world this much later than it, ms: if that one has the artefact lying there still, it missed.
const PRESS_SHOWS_MS: u32 = 300;
/// A floor is left for the next one after so long at it without a press, ms ...
const NO_PRESS_MS: u32 = 1_500;
/// ... and a way is given up after he has stood so long short of its end, ms, ...
const STOOD_MS: u32 = 8_000;
/// ... or, to his spot, has been so long on it. Live he was there within 9 s but once, in 37.
const CARRY_MS: u32 = 40_000;

/// Whether he gets on: by whether he moves, for a way that goes round leads away from its end at first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Headway {
    begun: u32,
    /// The place he has not left by a step yet, and since when.
    at: Vec3,
    since: u32,
}

impl Headway {
    const STEP_M: f32 = 1.0;

    fn new(feet: Vec3, now: u32) -> Self {
        Self { begun: now, at: feet, since: now }
    }

    /// How long he has stood, ms, now that he is at `feet`.
    fn stood_ms(&mut self, feet: Vec3, now: u32) -> u32 {
        if (feet - self.at).length() > Self::STEP_M {
            (self.at, self.since) = (feet, now);
        }
        now.saturating_sub(self.since)
    }
}

/// A floor he takes the artefact from, and how he stands there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TakeFrom {
    feet: Vec3,
    crouch: bool,
}

/// On his way to the artefact lying `at`.
#[derive(Clone, Debug, PartialEq)]
struct Fetch {
    at: Vec3,
    rule: TakeRule,
    /// How many floors he left again: a press missed from there, or he did not get there.
    left: usize,
    way: Way,
}

/// How he goes for it.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    /// To one of the floors open to him that he can take it from, the best first; never empty.
    Open { floors: Vec<TakeFrom>, headway: Headway },
    /// None of them is open: a zone is on there, or no way leads there. As near to it as he can come (none: nowhere near), and there
    /// he looks again at `again`.
    Shut { beside: Option<Vec3>, again: u32 },
}

impl Way {
    fn look(tactics: &Tactics, rule: TakeRule, at: Vec3, feet: Vec3, now: u32) -> Self {
        let open = open_to(tactics, feet, now);
        let floors = take_floors(tactics, &open, rule, at, feet);
        if floors.is_empty() {
            Self::Shut { beside: nearest_open(tactics, &open, at), again: now + LOOK_AGAIN_MS }
        } else {
            Self::Open { floors, headway: Headway::new(feet, now) }
        }
    }
}

impl Fetch {
    fn new(tactics: &Tactics, rule: TakeRule, at: Vec3, feet: Vec3, left: usize, now: u32) -> Self {
        Self { at, rule, left, way: Way::look(tactics, rule, at, feet, now) }
    }

    /// None: he can come nowhere near it, and plays on.
    fn intent(&mut self, tactics: &Tactics, me: &PlaceView, now: u32) -> Option<Intent> {
        // The floor he goes to is given up when he stands short of it, and all of them are looked at anew when it shuts.
        let shut = match &mut self.way {
            Way::Open { floors, headway } => {
                // Round and round: the artefact goes to another place within a minute.
                let floor = floors[self.left % floors.len()];
                let patience_ms = if me.feet.distance_xz(floor.feet) <= AT_FLOOR_M * 2.0 { NO_PRESS_MS } else { STOOD_MS };
                if headway.stood_ms(me.feet, now) > patience_ms {
                    self.left += 1;
                    true
                } else {
                    !tactics.world.grid.locate(floor.feet, 0.5).is_some_and(open_to(tactics, me.feet, now))
                }
            }
            Way::Shut { again, .. } => now >= *again,
        };
        if shut {
            self.way = Way::look(tactics, self.rule, self.at, me.feet, now);
        }
        let at = self.at;
        match &self.way {
            Way::Open { floors, .. } => {
                let floor = floors[self.left % floors.len()];
                let margin_m = if me.speed() < AT_REST_MPS { 0.0 } else { MARGIN_M };
                let go =
                    Intent::to(floor.feet, Pace::Run).within(AT_FLOOR_M).using_on_meet(UseOn::Press { press: PressFor::Take { at, rule: self.rule }, margin_m });
                if (at - me.eye()).length() > LOOK_M {
                    return Some(go);
                }
                let go = go.looking(Look::Use(at));
                Some(if floor.crouch { go.crouched() } else { go })
            }
            Way::Shut { beside, .. } => beside.map(|beside| {
                let there = me.feet.distance_xz(beside) <= BESIDE_WITHIN_M;
                Intent::to(beside, Pace::Run).within(BESIDE_WITHIN_M).looking(if there { Look::Around } else { Look::Path })
            }),
        }
    }
}

/// Which floors a man at `feet` can go to now: a plain way leads there, and no zone is on there as he comes.
fn open_to(tactics: &Tactics, feet: Vec3, now: u32) -> impl Fn(mapdata::NodeId) -> bool + '_ {
    let ways = tactics.world.grid.locate(feet, 1.5).map(|from| (from, tactics.reach(from, None, false)));
    move |node| {
        ways.as_ref().is_some_and(|(from, reach)| *from == node || reach.way(node) == WayTo::Plain)
            && tactics.allowed_on_arrival(node, feet, now, None, false)
    }
}

/// The `open` floor nearest to `at` a man can wait on, within [`BESIDE_M`] of it.
fn nearest_open(tactics: &Tactics, open: impl Fn(mapdata::NodeId) -> bool, at: Vec3) -> Option<Vec3> {
    let grid = &tactics.world.grid;
    grid.floors_in([at.x - BESIDE_M, at.z - BESIDE_M, at.x + BESIDE_M, at.z + BESIDE_M])
        .filter(|&node| tactics.walkable(node) && !tactics.near_lethal_zone(node) && open(node))
        .map(|node| grid.position(node))
        .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()))
}

/// How he goes after the one who has it, his dot at `at`, `far_m` off.
fn go_after(at: Vec3, far_m: f32) -> Intent {
    let go = Intent { go: Go::To { at, within_m: AFTER_WITHIN_M }, pace: Pace::Run, look: Look::Path, ..Intent::stay() };
    if far_m <= AFTER_LOOK_M { go.looking(Look::At(at)) } else { go }
}

/// His spot, and what he watches from it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    at: Vec3,
    /// A point along the way in; none: nobody can come into his sight.
    way_in: Option<Vec3>,
}

/// He has it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    /// Since here, and has no spot yet: the bench finds it outside the bots' poll ([`Holder::find_spot`]), whose cost it measures.
    Choosing { took: Vec3 },
    /// To his spot, and there.
    At { spot: Spot, headway: Headway },
}

/// How he is to his spot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Settled {
    There(Spot),
    OnTheWay,
    /// He does not get to it.
    Stuck(Vec3),
}

/// What he is about.
#[derive(Clone, Debug, PartialEq)]
enum Errand {
    /// Nobody can have it yet: he plays as any bot.
    Play,
    /// `by` has it: he goes after him.
    After {
        by: Place,
    },
    Fetch(Fetch),
    /// He pressed at `when`, and no world after it has come yet: a person sees at once that he has it.
    Pressed {
        at: Vec3,
        when: u32,
        hold: Hold,
    },
    Hold(Hold),
}

/// The stand-in who holds the artefact.
#[derive(Clone, Debug)]
pub(crate) struct Holder {
    options: CamperOptions,
    errand: Errand,
    /// The spots of his holds, in the order he found them, and those he did not get to: he tries none of them again.
    spots: Vec<Spot>,
    refused: Vec<Vec3>,
    /// On the move: the places he left in this hold, in their order. The first is where he took it.
    walked: Vec<Vec3>,
    /// The points a spot is measured by, once he looks for one.
    points: Vec<Vec3>,
    /// His side's base, where the mode has one.
    home: Option<Vec3>,
    /// The presses in a row that missed the artefact where it lies.
    missed: usize,
    /// Since when he holds the scope on the way in (`CamperOptions::scoped`).
    scoped_since: Option<u32>,
    /// For the log: his holds, and how far off each spot was that he chose, metres.
    holds: u32,
    carried_m: Vec<f32>,
}

/// What he does with the artefact while he has it (`SRP_BENCH_CAMPER_KEEPS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Keeps {
    /// He takes it to a corner and stays there.
    #[default]
    InACorner,
    /// He walks from place to place with it, none of them nearer to his base than where he took it.
    OnTheMove,
}

impl Keeps {
    /// Unset or `corner`: [`Self::InACorner`]; `moving`; anything else is refused.
    pub(crate) fn parse(value: Option<&str>) -> Result<Self, String> {
        match value {
            None | Some("corner") => Ok(Self::InACorner),
            Some("moving") => Ok(Self::OnTheMove),
            Some(other) => Err(format!("SRP_BENCH_CAMPER_KEEPS={other:?}: corner or moving")),
        }
    }
}

/// The artefact as the match shows it to him.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Artefact {
    Lies { at: Vec3, take: TakeRule },
    His,
    AMates,
    AnEnemys(Place),
}

impl Artefact {
    fn of(view: &MatchView, me: &PlaceView) -> Option<Self> {
        Some(match view.artefact()? {
            ArtefactOnMap::Lying { at, take, .. } => Self::Lies { at, take },
            ArtefactOnMap::Carried { by } if by == me.place => Self::His,
            ArtefactOnMap::Carried { by } if view.place(by).is_some_and(|other| other.side == me.side) => Self::AMates,
            ArtefactOnMap::Carried { by } => Self::AnEnemys(by),
        })
    }
}

/// What of the match his next errand hangs on.
struct Shown {
    artefact: Option<Artefact>,
    /// The time of the last press at the artefact where it lies.
    pressed: Option<u32>,
    /// The time of the last world.
    world_ms: u32,
}

impl Holder {
    /// Whether `mode` has an artefact to keep.
    pub(crate) fn plays_in(mode: Mode) -> bool {
        matches!(mode, Mode::Lone(LoneMode::CatchTheBattery) | Mode::Teams(TeamMode::ArtefactHunt))
    }

    pub(crate) fn new(options: CamperOptions) -> Self {
        Self {
            options,
            errand: Errand::Play,
            spots: Vec::new(),
            refused: Vec::new(),
            walked: Vec::new(),
            points: Vec::new(),
            home: None,
            missed: 0,
            scoped_since: None,
            holds: 0,
            carried_m: Vec::new(),
        }
    }

    /// What he is about now, from what he was about and what the match shows: every case of the two.
    fn turn(&mut self, shown: &Shown, me: &PlaceView, tactics: &Tactics, now: u32) {
        let fetch = |rule, at, missed| Errand::Fetch(Fetch::new(tactics, rule, at, me.feet, missed, now));
        self.errand = match (std::mem::replace(&mut self.errand, Errand::Play), shown.artefact) {
            (_, None) => Errand::Play,
            (Errand::Pressed { hold, .. }, Some(Artefact::His)) => {
                self.begin_hold();
                Errand::Hold(hold)
            }
            (Errand::Hold(hold), Some(Artefact::His)) => Errand::Hold(hold),
            (Errand::Play | Errand::After { .. } | Errand::Fetch(_), Some(Artefact::His)) => {
                self.begin_hold();
                Errand::Hold(Hold::Choosing { took: me.feet })
            }
            (_, Some(Artefact::AMates)) => Errand::Play,
            (_, Some(Artefact::AnEnemys(by))) => Errand::After { by },
            (Errand::Pressed { at, when, hold }, Some(Artefact::Lies { at: lies, .. }))
                if at == lies && shown.world_ms < when + PRESS_SHOWS_MS =>
            {
                Errand::Pressed { at, when, hold }
            }
            (Errand::Pressed { at, .. }, Some(Artefact::Lies { at: lies, take })) if at == lies => {
                self.missed += 1;
                fetch(take, at, self.missed)
            }
            (Errand::Fetch(going), Some(Artefact::Lies { at, .. })) if going.at == at => match shown.pressed {
                Some(when) => Errand::Pressed { at, when, hold: Hold::Choosing { took: me.feet } },
                None => Errand::Fetch(going),
            },
            (_, Some(Artefact::Lies { at, take })) => {
                self.missed = 0;
                fetch(take, at, 0)
            }
        };
    }

    fn begin_hold(&mut self) {
        self.holds += 1;
        self.walked.clear();
    }

    /// His think: true when it set his intent, false when his play goes on.
    pub(in crate::v026g::bots) fn drive(&mut self, due: &Due, bot: &mut Bot) -> bool {
        let Due { now, me, tactics, view, .. } = *due;
        let artefact = Artefact::of(view, me);
        let pressed = if let Some(Artefact::Lies { at, .. }) = artefact {
            bot.playing.use_pressed.filter(|press| press.were_at(at)).map(|press| press.last)
        } else {
            None
        };
        self.home = me.side.team().and_then(|team| view.put_by(team)).map(PutRule::base);
        let shown = Shown { artefact, pressed, world_ms: view.world_time };
        self.turn(&shown, me, tactics, now);
        let (options, enemy) = (self.options, nearest_known(bot.memory.tracks(), me.feet, now));
        let mut scoped = false;
        let intent = match &mut self.errand {
            Errand::Play => None,
            Errand::After { by } => {
                let dot = bot.memory.tracks().iter().find(|track| track.who == *by).map(|track| track.at);
                let open = |at: &Vec3| tactics.world.grid.locate(*at, 1.5).is_some_and(open_to(tactics, me.feet, now));
                dot.filter(|at| !in_fight(bot) && open(at)).map(|at| go_after(at, at.distance_xz(me.feet)))
            }
            Errand::Fetch(fetch) => {
                // The drive asks one press at a time: the last one missed, or was at another place.
                bot.playing.use_pressed = None;
                fetch.intent(tactics, me, now)
            }
            Errand::Pressed { hold, .. } | Errand::Hold(hold) => {
                let there = match hold.settle(me.feet, now) {
                    Settled::There(_) if options.keeps == Keeps::OnTheMove => {
                        *hold = Hold::Choosing { took: me.feet };
                        None
                    }
                    Settled::There(spot) => Some(spot),
                    Settled::OnTheWay => None,
                    Settled::Stuck(at) => {
                        self.refused.push(at);
                        *hold = Hold::Choosing { took: me.feet };
                        None
                    }
                };
                scoped = there.is_some() && options.watch != Watch::Around;
                Some(hold.intent(there, &options, enemy))
            }
        };
        self.scoped_since = scoped.then(|| self.scoped_since.unwrap_or(now));
        bot.reflex.bench_scoped(self.scoped_since.filter(|_| options.scoped));
        bot.control = if intent.is_some() { Driver::BenchCamper } else { Driver::Own };
        if let Some(intent) = intent {
            bot.set_intent(intent);
        }
        intent.is_some()
    }

    /// His spot for the hold he has just begun, or on the move his next place, if he has none yet.
    pub(crate) fn find_spot(&mut self, tactics: &Tactics, now: u32) {
        let (Errand::Pressed { hold, .. } | Errand::Hold(hold)) = &mut self.errand else {
            return;
        };
        let Hold::Choosing { took } = *hold else {
            return;
        };
        let spot = match self.options.keeps {
            Keeps::InACorner => self.corner(tactics, took),
            Keeps::OnTheMove => Spot { at: self.next_place(tactics, took).unwrap_or(took), way_in: None },
        };
        self.carried_m.push(spot.at.distance_xz(took));
        let (Errand::Pressed { hold, .. } | Errand::Hold(hold)) = &mut self.errand else {
            return;
        };
        *hold = Hold::At { spot, headway: Headway::new(took, now) };
    }

    /// His next place on the move from `here`: of the floors near by no nearer to his base than where he took it, the one farthest from where
    /// he last was; with none such, the one farthest from his base.
    fn next_place(&mut self, tactics: &Tactics, here: Vec3) -> Option<Vec3> {
        let home_m = |at: Vec3| self.home.map_or(0.0, |home| home.distance_xz(at));
        let last = self.walked.last().copied().unwrap_or(here);
        self.walked.push(here);
        let least_m = home_m(self.walked[0]);
        let near = floors_near(tactics, here).into_iter().map(|(at, _)| at);
        let open: Vec<Vec3> = near.filter(|at| at.distance_xz(here) >= MOVE_M && !self.refused.contains(at)).collect();
        let far_from_home = open.iter().copied().filter(|&at| home_m(at) >= least_m);
        far_from_home
            .max_by(|a, b| a.distance_xz(last).total_cmp(&b.distance_xz(last)))
            .or_else(|| open.iter().copied().max_by(|&a, &b| home_m(a).total_cmp(&home_m(b))))
    }

    /// The corner he keeps it in: the one of the settings, one he had, or the best near by.
    fn corner(&mut self, tactics: &Tactics, took: Vec3) -> Spot {
        if self.points.is_empty() {
            self.points = ground_points(tactics);
        }
        let far_m = |at: &Vec3| at.distance_xz(took);
        let open = |at: &Vec3| !self.refused.contains(at);
        let given = self.options.fixed.filter(|at| far_m(at) <= CARRIED_M && open(at));
        let had = || {
            let near = self.spots.iter().map(|spot| spot.at).filter(|at| far_m(at) <= NEAR_M && open(at));
            near.min_by(|a, b| far_m(a).total_cmp(&far_m(b)))
        };
        let near = || {
            let mut near = spots_near(tactics, &self.points, took, &self.options);
            near.retain(|(spot, _)| open(&spot.at));
            pick_near(self.options.rule, &near)
        };
        let at = given.or_else(had).or_else(near).unwrap_or(took);
        self.spots.iter().find(|spot| spot.at == at).copied().unwrap_or_else(|| {
            let spot = Spot { at, way_in: lane_look_among(tactics, &self.points, at, self.options.crouch) };
            self.spots.push(spot);
            spot
        })
    }

    /// The log line: what he did.
    pub(crate) fn line(&self) -> String {
        let spots: Vec<String> = self.spots.iter().map(|Spot { at, .. }| format!("({:.1}, {:.1}, {:.1})", at.x, at.y, at.z)).collect();
        let carried: Vec<String> = self.carried_m.iter().map(|m| format!("{m:.0}")).collect();
        format!("holds {}, spots {}, carried m {}, not got to {}", self.holds, spots.join(" "), carried.join(" "), self.refused.len())
    }
}

impl Hold {
    /// How a man at `feet` is to his spot.
    fn settle(&mut self, feet: Vec3, now: u32) -> Settled {
        let Self::At { spot, headway } = self else {
            return Settled::OnTheWay;
        };
        if feet.distance_xz(spot.at) <= CAMPER_WITHIN_M {
            // From here on a fight may take him a step off it, and he goes back.
            *headway = Headway::new(feet, now);
            return Settled::There(*spot);
        }
        let stuck = headway.stood_ms(feet, now) > STOOD_MS || now.saturating_sub(headway.begun) > CARRY_MS;
        if stuck { Settled::Stuck(spot.at) } else { Settled::OnTheWay }
    }

    /// `there`: his spot, if he is at it. He watches the enemy he knows, else the way in.
    fn intent(&self, there: Option<Spot>, options: &CamperOptions, enemy: Option<Vec3>) -> Intent {
        let Self::At { spot, .. } = self else {
            return Intent::stay();
        };
        let go = Intent { go: Go::To { at: spot.at, within_m: CAMPER_WITHIN_M }, pace: Pace::Run, ..Intent::stay() };
        let Some(Spot { way_in, .. }) = there else {
            return go.looking(Look::Path);
        };
        let known = enemy.filter(|_| options.watch == Watch::Known).map(|at| at + Vec3::new(0.0, KNOWN_LOOK_M, 0.0));
        let look = known.or(way_in).filter(|_| options.watch != Watch::Around);
        let hold = if look.is_some() { crate::v026g::drive::key::AIM } else { 0 };
        Intent { crouch: options.crouch, look: look.map_or(Look::Around, Look::At), hold, ..go }
    }
}

/// `Look::At` goes a metre over its point: this over a man's feet it is on his chest and head, metres.
const KNOWN_LOOK_M: f32 = 0.3;

/// Whether a man who stands at `feet`, or crouches there, takes the artefact lying at `at` by the mode's rule alone, his view on it.
fn takes_from(grid: &mapdata::WalkGrid, rule: TakeRule, feet: Vec3, crouch: bool, at: Vec3) -> bool {
    let eye = still_eye(feet, crouch);
    PressFor::Take { at, rule }.done_by(grid, eye, view_on(eye, at))
}

/// The `open` floors the mode's rule takes the artefact lying at `at` from, by the view as straight at it as a view goes down: standing
/// before crouched, then the nearest to `feet`.
fn take_floors(tactics: &Tactics, open: impl Fn(mapdata::NodeId) -> bool, rule: TakeRule, at: Vec3, feet: Vec3) -> Vec<TakeFrom> {
    let grid = &tactics.world.grid;
    let mut floors: Vec<TakeFrom> = grid
        .floors_in([at.x - TakeRule::REACH_M, at.z - TakeRule::REACH_M, at.x + TakeRule::REACH_M, at.z + TakeRule::REACH_M])
        .filter(|&node| tactics.walkable(node) && open(node))
        .flat_map(|node| {
            let floor = grid.position(node);
            // Where the drive ends a walk to it.
            let feet = path::off_lip(grid, floor).unwrap_or(floor);
            [false, true].map(|crouch| TakeFrom { feet, crouch })
        })
        .filter(|floor| takes_from(grid, rule, floor.feet, floor.crouch, at))
        .collect();
    let away = |floor: &TakeFrom| floor.feet.distance_xz(feet);
    floors.sort_by(|a, b| a.crouch.cmp(&b.crouch).then(away(a).total_cmp(&away(b))));
    let mut apart: Vec<TakeFrom> = Vec::new();
    for floor in floors {
        if !apart.iter().any(|other| other.crouch == floor.crouch && other.feet.distance_xz(floor.feet) < 0.8) {
            apart.push(floor);
        }
    }
    apart
}

/// Whether a man may stand on `node` for good and get away from it.
fn fit(tactics: &Tactics, node: mapdata::NodeId) -> bool {
    let grid = &tactics.world.grid;
    tactics.walkable(node)
        && grid.returns(node)
        && grid.can_stand(node)
        && tactics.past_fixed_zones(node)
        && !tactics.near_lethal_zone(node)
}

/// Those of `floors` that are `apart_m` from each other on one storey, the first ones kept.
fn thinned(floors: impl Iterator<Item = Vec3>, apart_m: f32) -> Vec<Vec3> {
    let mut kept: Vec<Vec3> = Vec::new();
    for at in floors {
        if !kept.iter().any(|other| (other.y - at.y).abs() < STOREY_M && other.distance_xz(at) < apart_m) {
            kept.push(at);
        }
    }
    kept
}

/// The places men come by on a map of lone players, which has no human routes: the middles of its regions.
fn ground_points(tactics: &Tactics) -> Vec<Vec3> {
    let (grid, regions) = (&tactics.world.grid, tactics.regions());
    let middles = (0..regions.len() as u32).map(|region| regions.middle(region));
    thinned(middles.filter(|&node| fit(tactics, node)).map(|node| grid.position(node)), POINTS_APART_M)
}

/// The floors within [`NEAR_M`] of `took` and a short walk from it, [`APART_M`] from each other, with that walk.
fn floors_near(tactics: &Tactics, took: Vec3) -> Vec<(Vec3, f32)> {
    let grid = &tactics.world.grid;
    let Some(from) = grid.locate(took, 1.5) else {
        return Vec::new();
    };
    let near = |node: &mapdata::NodeId| {
        let at = grid.position(*node);
        at.distance_xz(took) <= NEAR_M && fit(tactics, *node) && path::off_lip(grid, at).is_none()
    };
    let around = grid.floors_in([took.x - NEAR_M, took.z - NEAR_M, took.x + NEAR_M, took.z + NEAR_M]).filter(near);
    thinned(around.map(|node| grid.position(node)), APART_M)
        .into_iter()
        .filter_map(|at| {
            let walk_m = grid.locate(at, 0.5).and_then(|node| tactics.walk_estimate(from, node))?;
            // The regions' measure is coarse: it is never shorter than the straight way.
            (walk_m <= WALK_M).then(|| (at, walk_m.max((at - took).length())))
        })
        .collect()
}

/// [`floors_near`], each with what it sees of `points` and is seen from.
fn spots_near(tactics: &Tactics, points: &[Vec3], took: Vec3, options: &CamperOptions) -> Vec<(Candidate, f32)> {
    let (floors, walks): (Vec<Vec3>, Vec<f32>) = floors_near(tactics, took).into_iter().unzip();
    candidates_among(tactics, &floors, points, options.rule, options.crouch).into_iter().zip(walks).collect()
}

/// His spot among `near`, by the camper's rule; of the nooks the fewest see, the nearest.
fn pick_near(rule: SpotRule, near: &[(Candidate, f32)]) -> Option<Vec3> {
    if rule != SpotRule::Nook {
        let candidates: Vec<Candidate> = near.iter().map(|&(candidate, _)| candidate).collect();
        return pick_spot(rule, &candidates).map(|(at, _)| at);
    }
    let nooks = near.iter().filter(|(spot, _)| spot.sees > 0);
    nooks.min_by(|(a, a_m), (b, b_m)| a.seen.cmp(&b.seen).then(a_m.total_cmp(b_m))).map(|(spot, _)| spot.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::tactics::tests::{field, field_with_solids, solo_points};

    /// Where it lies in these tests: dropped on the field's floor, west of its wall.
    const AT: Vec3 = Vec3::new(20.0, 0.13, 12.0);

    fn lies(at: Vec3) -> Option<Artefact> {
        Some(Artefact::Lies { at, take: TakeRule::for_test() })
    }

    fn man(feet: Vec3) -> PlaceView {
        let mut scenario = crate::v026g::bots::plays::tests::Scenario::field(crate::v026g::bots::objective::Mode::Lone(
            crate::v026g::bots::objective::LoneMode::CatchTheBattery,
        ));
        scenario.bot(0, 0, feet);
        scenario.view.places[0].clone()
    }

    /// Every step of a hold: he goes for it, presses, goes off with it before a world says so, holds it, dies and goes for it again;
    /// a press that missed sends him to another floor; he goes after another who has it.
    #[test]
    fn he_fetches_it_holds_it_and_goes_back_for_it() {
        let tactics = Tactics::new(field(), 1.0);
        let mut he = Holder::new(CamperOptions::OFF);
        let me = man(Vec3::new(10.0, 0.0, 12.0));
        let turn = |he: &mut Holder, artefact, pressed, world_ms| {
            he.turn(&Shown { artefact, pressed, world_ms }, &me, &tactics, world_ms);
            he.errand.clone()
        };
        assert_eq!(turn(&mut he, None, None, 0), Errand::Play);
        assert!(matches!(turn(&mut he, lies(AT), None, 1_000), Errand::Fetch(Fetch { left: 0, .. })));
        // The world of the press itself shows it lying there still.
        for world_ms in [2_000, 2_100] {
            assert!(matches!(turn(&mut he, lies(AT), Some(2_000), world_ms), Errand::Pressed { when: 2_000, .. }));
        }
        assert!(matches!(turn(&mut he, lies(AT), None, 3_000), Errand::Fetch(Fetch { left: 1, .. })), "it missed: another floor");
        turn(&mut he, lies(AT), Some(4_000), 4_000);
        assert_eq!(turn(&mut he, Some(Artefact::His), None, 5_000), Errand::Hold(Hold::Choosing { took: me.feet }));
        he.find_spot(&tactics, 5_000);
        assert!(matches!(turn(&mut he, Some(Artefact::His), None, 6_000), Errand::Hold(Hold::At { .. })));
        // Dead and back, it lies where he fell; then another has it.
        let fell = Vec3::new(25.0, 0.13, 30.0);
        assert!(matches!(turn(&mut he, lies(fell), None, 20_000), Errand::Fetch(Fetch { at, left: 0, .. }) if at == fell));
        assert_eq!(turn(&mut he, Some(Artefact::AnEnemys(1)), None, 21_000), Errand::After { by: 1 });
        assert_eq!(turn(&mut he, Some(Artefact::AnEnemys(2)), None, 22_000), Errand::After { by: 2 });
        assert_eq!(turn(&mut he, Some(Artefact::AMates), None, 22_500), Errand::Play, "he leaves it to his mate");
        assert_eq!(he.holds, 1);
        assert_eq!(turn(&mut he, Some(Artefact::His), None, 23_000), Errand::Hold(Hold::Choosing { took: me.feet }));
    }

    /// He goes back to a spot he had when he takes it near by, looks for another where he takes it far off, and holds the one of the settings
    /// whenever he took it no farther from it than live.
    #[test]
    fn his_spot_is_near_where_he_took_it_and_the_same_again() {
        let tactics = Tactics::new(field(), 1.0);
        let spot_of = |he: &mut Holder, took: Vec3| {
            he.errand = Errand::Hold(Hold::Choosing { took });
            he.find_spot(&tactics, 0);
            let Errand::Hold(Hold::At { spot, .. }) = he.errand else { panic!("{:?}", he.errand) };
            spot.at
        };
        let mut he = Holder::new(CamperOptions::OFF);
        let first = spot_of(&mut he, Vec3::new(20.0, 0.0, 12.0));
        assert!(first.distance_xz(Vec3::new(20.0, 0.0, 12.0)) <= NEAR_M);
        assert_eq!(spot_of(&mut he, first + Vec3::new(2.0, 0.0, 0.0)), first);
        let far = Vec3::new(75.0, 0.0, 12.0);
        let second = spot_of(&mut he, far);
        assert!(second != first && second.distance_xz(far) <= NEAR_M, "{first:?} {second:?}");
        assert_eq!(spot_of(&mut he, first), first, "one he had before the last");
        assert_eq!(he.spots.iter().map(|spot| spot.at).collect::<Vec<_>>(), [first, second]);
        let given = Vec3::new(5.0, 0.0, 5.0);
        let mut he = Holder::new(CamperOptions { fixed: Some(given), ..CamperOptions::OFF });
        assert_eq!(spot_of(&mut he, Vec3::new(45.0, 0.0, 12.0)), given);
        assert_eq!(spot_of(&mut he, far), second, "too far from it");
        he.refused.push(given);
        assert_ne!(spot_of(&mut he, Vec3::new(45.0, 0.0, 12.0)), given, "he did not get there");
    }

    /// On the move he goes from place to place for as long as he has it, each a dozen metres on and more, and never nearer to his base than
    /// where he took it. In his next hold it is where he takes it then that counts.
    #[test]
    fn on_the_move_he_never_stands_and_never_comes_home() {
        let tactics = Tactics::new(field(), 1.0);
        let mut he = Holder::new(CamperOptions { keeps: Keeps::OnTheMove, ..CamperOptions::OFF });
        let home = Vec3::new(5.0, 0.0, 12.0);
        he.home = Some(home);
        for took in [Vec3::new(30.0, 0.0, 12.0), Vec3::new(20.0, 0.0, 30.0)] {
            he.begin_hold();
            let mut at = took;
            for _ in 0..20 {
                he.errand = Errand::Hold(Hold::Choosing { took: at });
                he.find_spot(&tactics, 0);
                let Errand::Hold(Hold::At { spot, .. }) = he.errand else { panic!("{:?}", he.errand) };
                assert!((MOVE_M..=NEAR_M).contains(&spot.at.distance_xz(at)), "{at:?} to {:?}", spot.at);
                assert!(spot.at.distance_xz(home) >= took.distance_xz(home), "{took:?}, {at:?} to {:?}", spot.at);
                at = spot.at;
            }
        }
    }

    /// At his spot he crouches and watches as the settings say; on his way there he runs.
    #[test]
    fn at_his_spot_he_watches_the_way_in() {
        let spot = Spot { at: Vec3::new(20.0, 0.0, 12.0), way_in: Some(Vec3::new(30.0, 0.5, 12.0)) };
        let options = CamperOptions { crouch: true, watch: Watch::Known, ..CamperOptions::OFF };
        let hold = Hold::At { spot, headway: Headway::new(spot.at, 0) };
        let on_the_way = hold.intent(None, &options, None);
        assert!(!on_the_way.crouch && on_the_way.look == Look::Path);
        let quiet = hold.intent(Some(spot), &options, None);
        assert!(quiet.crouch && quiet.look == Look::At(Vec3::new(30.0, 0.5, 12.0)) && quiet.hold != 0);
        let known = hold.intent(Some(spot), &options, Some(Vec3::new(20.0, 0.0, 20.0)));
        assert_eq!(known.look, Look::At(Vec3::new(20.0, KNOWN_LOOK_M, 20.0)));
        assert_eq!(hold.intent(Some(spot), &CamperOptions::OFF, None).look, Look::Around);
    }

    /// He gets on to his spot while he moves, though it be away from it; he does not once he stands, or takes too long. A step off it in a
    /// fight is no way he is stuck on.
    #[test]
    fn a_way_round_is_headway_and_standing_is_not() {
        let spot = Spot { at: Vec3::new(20.0, 0.0, 12.0), way_in: None };
        let at_x = |x: f32| Vec3::new(x, 0.0, 12.0);
        let hold = |now| Hold::At { spot, headway: Headway::new(at_x(10.0), now) };
        let mut round = hold(0);
        for s in 1..=12 {
            assert_eq!(round.settle(at_x(10.0 - 2.0 * s as f32), s * 1_000), Settled::OnTheWay, "{s} s");
        }
        assert_eq!(round.settle(at_x(-14.0), 12_000 + STOOD_MS + 1), Settled::Stuck(spot.at));
        assert_eq!(hold(0).settle(at_x(0.0), CARRY_MS + 1), Settled::Stuck(spot.at));
        let mut there = hold(0);
        assert_eq!(there.settle(spot.at, 5_000), Settled::There(spot));
        assert_eq!(there.settle(spot.at, 60_000), Settled::There(spot));
        assert_eq!(there.settle(at_x(21.2), 60_100), Settled::OnTheWay);
        assert_eq!(Hold::Choosing { took: spot.at }.settle(spot.at, 0), Settled::OnTheWay);
    }

    /// The floors to take it from, the nearest first, are no farther than the bots' own stands; with none open he waits by it, and looks again.
    #[test]
    fn he_takes_it_from_every_floor_the_rule_allows() {
        let world = field_with_solids(&[], solo_points);
        let tactics = Tactics::new(world, 1.0);
        let rule = TakeRule::for_test();
        let me = Vec3::new(10.0, 0.0, 12.0);
        let floors = take_floors(&tactics, |_| true, rule, AT, me);
        let stands = stands_for(&tactics, PressFor::Take { at: AT, rule });
        assert!(!floors.is_empty() && !floors[0].crouch, "{floors:?}");
        assert!(
            floors[0].feet.distance_xz(me) <= stands.iter().map(|stand| stand.feet.distance_xz(me)).fold(f32::INFINITY, f32::min) + 0.3
        );
        assert!(take_floors(&tactics, |_| false, rule, AT, me).is_empty());
        let up = AT + Vec3::new(0.0, 6.0, 0.0);
        let mut fetch = Fetch::new(&tactics, rule, up, me, 0, 0);
        let Way::Shut { beside: Some(beside), again: LOOK_AGAIN_MS } = fetch.way else { panic!("{:?}", fetch.way) };
        assert!(beside.distance_xz(up) < 1.0, "{beside:?}");
        assert_eq!(fetch.intent(&tactics, &man(me), 0).map(|intent| intent.go), Some(Go::To { at: beside, within_m: BESIDE_WITHIN_M }));
        fetch.at = AT;
        let go = fetch.intent(&tactics, &man(me), LOOK_AGAIN_MS).expect("a way is open now");
        assert!(go.use_on_meet.is_some() && matches!(fetch.way, Way::Open { .. }));
    }

    /// The nook the fewest see, and of two alike the nearer; one that sees nothing is none.
    #[test]
    fn a_nook_is_seen_from_few() {
        let of = |x: f32, sees, seen, walk_m| (Candidate { at: Vec3::new(x, 0.0, 0.0), sees, seen }, walk_m);
        let spots = [of(1.0, 9, 9, 0.0), of(2.0, 4, 2, 20.0), of(3.0, 2, 2, 10.0), of(4.0, 0, 0, 0.0)];
        assert_eq!(pick_near(SpotRule::Nook, &spots).map(|at| at.x), Some(3.0));
        assert_eq!(pick_near(SpotRule::Nook, &spots[3..]), None);
        assert_eq!(pick_near(SpotRule::Most, &spots).map(|at| at.x), Some(1.0));
    }
}
