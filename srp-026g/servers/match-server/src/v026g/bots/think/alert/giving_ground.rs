//! How a group of a mission gives ground: what it knows is told to the rule (`camp_tactics::retreat`), and each man is
//! told what the rule has him do. The rule is the crate's; here the match is only read.

use std::collections::BTreeSet;
use std::sync::Arc;

use camp_tactics::Spot;
use camp_tactics::retreat::{Man as Standing, Nerve, Order, Retreat, Situation};
use camp_tactics::way::{Bounder, Turns};
use mapdata::Vec3;
use mission::words::Bark;

use super::super::super::alert::{Bearing, Ground, Time, Where};
use super::super::super::geom::view_dir;
use super::super::super::know::{Percept, Source};
use super::super::super::side_states::ScopeBots;
use super::super::super::tuning::Tuning;
use super::super::super::view::{MatchView, Place, PlaceView, SoundKind};
use super::super::Due;
use super::{Watch, passes};

/// A foe this near whom he sees is fought before anything else: nobody turns his back on him, metres.
const FOE_CLOSE_M: f32 = 15.0;
/// An enemy whom a man of the group saw or heard within this long is one that it believes in.
const BELIEVED_MS: u32 = 60_000;
/// How far off a shooter is taken to be of whom a man knows only the side that he was hit from, metres.
const UNSEEN_M: f32 = 100.0;
/// A shot this recent is fire that is still on them, in milliseconds.
const UNDER_FIRE_MS: u32 = 5_000;
/// A man who has come no farther than this in this time stands.
const STANDS_M: f32 = 0.7;
const STANDS_MS: u32 = 1_000;

/// Where the mission's author has a group give ground to, and how easily.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Haven {
    pub(crate) ground: Arc<Ground>,
    pub(crate) nerve: Nerve,
    /// Its boss: with him dead less is needed.
    pub(crate) boss: Option<Place>,
}

/// What a group with a haven keeps.
#[derive(Clone, Debug)]
pub(super) struct Camp {
    haven: Haven,
    retreat: Retreat,
    /// Whom it counted on when it was last asked: who is missing from that has been lost.
    counted: BTreeSet<Place>,
    /// Where it believes it is shot at from, and when it last was.
    shooter: Option<Vec3>,
    shot_ms: u32,
    /// Whose turn it is to move.
    turns: Turns,
    /// Where each stood a moment ago: who has not moved since is at rest.
    stood: Vec<(Place, Spot)>,
    stood_ms: u32,
}

/// What a man does while his group gives ground.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Withdrawal {
    pub(crate) order: Order,
    pub(crate) haven: Arc<Ground>,
    /// Where its enemies are believed to be, the one who shoots first.
    pub(crate) threats: Arc<[Vec3]>,
    /// It is his turn to move; else he covers those who do.
    pub(crate) moves: bool,
    pub(crate) is_under_fire: bool,
    pub(crate) is_hurt: bool,
    /// Another camp has called his group back: with no enemy that it believes in, he goes by no covers.
    pub(crate) is_called: bool,
}

pub(crate) fn spot(at: Vec3) -> Spot {
    Spot::new(at.x, at.z)
}

impl Watch {
    /// The group has this haven from now on; none: it gives no ground.
    pub(crate) fn has_haven(&mut self, haven: Option<Haven>) {
        // An order back stands above the group's own plan.
        if self.ordered.is_some() || self.camp.as_ref().map(|camp| &camp.haven) == haven.as_ref() {
            return;
        }
        self.camp = haven.map(|haven| Camp { retreat: Retreat::new(haven.nerve), haven, counted: BTreeSet::new(), shooter: None, shot_ms: 0, turns: Turns::default(), stood: Vec::new(), stood_ms: 0 });
    }

    /// The man at `man` has left the group alive, for another one: he is neither one of its men nor one that it lost.
    pub(crate) fn lets_go(&mut self, man: Place) {
        self.has_no_more(man);
        if let Some(camp) = self.camp.as_mut() {
            camp.counted.remove(&man);
        }
    }

    /// The group goes to its haven now and stays there; `from`: where the trouble is taken to be that it leaves.
    pub(super) fn leaves_for_good(&mut self, from: Vec3) {
        if let Some(camp) = &mut self.camp {
            camp.retreat.is_ordered(spot(from));
        }
    }

    /// Where the group believes it is shot at from.
    pub(super) fn shot_from(&self) -> Option<Vec3> {
        self.camp.as_ref().and_then(|camp| camp.shooter)
    }

    /// Where the group is falling back to, if it gives ground.
    pub(crate) fn falls_back_to(&self) -> Option<Vec3> {
        let camp = self.camp.as_ref().filter(|camp| camp.retreat.cause().is_some())?;
        Some(camp.haven.ground.middle())
    }

    /// Takes in what a man of it has just sensed of fire at him: a loud gun whose bullet passes him, or a shooter whom he
    /// senses as he is hit. He has him where his own senses put him.
    pub(super) fn hears_fire(&mut self, due: &Due, percepts: &[Percept], hit: Option<Where>) {
        let Some(camp) = self.camp.as_mut() else {
            return;
        };
        let passing_m = due.tuning.alert.hears.passing_shot_m;
        let is_at_him = |percept: &&Percept| {
            let is_loud_shot = due.view.sounds.iter().any(|sound| {
                sound.from == percept.who && sound.time == percept.time && sound.kind == SoundKind::Shot && !sound.is_quiet_shot()
            });
            let passing = due.view.place(percept.who).and_then(|shooter| passes(due, shooter));
            percept.source == Source::Heard && is_loud_shot && passing.is_some_and(|by| by <= passing_m)
        };
        let shot = percepts.iter().find(is_at_him).or_else(|| percepts.last().filter(|_| hit.is_some()));
        if let Some(percept) = shot {
            (camp.shooter, camp.shot_ms) = (Some(percept.at), percept.time);
            camp.retreat.is_shot_at(percept.time, spot(percept.at));
        } else if let Some(hit) = hit {
            // Nothing told him how far: he only knows the side, and it is no shot that the rule can measure.
            camp.shot_ms = due.view.clock;
            camp.shooter = Some(match hit {
                Where::At(place) => place,
                Where::Towards(Bearing(yaw)) => due.me.feet + view_dir(yaw, 0.0) * UNSEEN_M,
            });
        }
    }

    /// Steps the rule and tells each man of `bots` what it has him do. Whether it has just been called.
    pub(crate) fn gives_ground(&mut self, now: u32, view: &MatchView, tuning: &Tuning, bots: &mut ScopeBots) {
        let Some(mut camp) = self.camp.take() else {
            return;
        };
        let time = Time::of_clock(now);
        let runner = self.help.and_then(|help| help.signal.runner());
        let mut men = Vec::new();
        let mut foes = BTreeSet::new();
        let mut believed_at = Vec::new();
        let mut is_answered = false;
        for bot in bots.iter() {
            let tracks = bot.told().iter();
            let believed = tracks.filter(|track| track.own.is_some_and(|(_, ms)| now.saturating_sub(ms) <= BELIEVED_MS));
            for track in believed {
                if foes.insert(track.who) {
                    believed_at.extend(track.own.map(|(at, _)| at));
                }
            }
            let Some(mate) = self.mate(bot, time) else {
                continue;
            };
            let reach_m = bot.reflex.fires_to_m(&tuning.aim);
            let sees = |enemy: &&PlaceView| enemy.alive && bot.memory.seen(enemy.place, now, view.clock).is_some();
            let nearest_m = view.enemies_of(bot.side).filter(sees).map(|enemy| enemy.feet.distance_xz(mate.stands));
            let nearest_m = nearest_m.min_by(f32::total_cmp);
            is_answered |= nearest_m.is_some_and(|away| away <= reach_m);
            let state = &bot.features.alert;
            let has_errand = state.radio.is_some() || state.road.is_some() || state.help.is_some() || state.bell.is_some() || state.report.is_some();
            men.push(Standing {
                id: mate.man,
                at: spot(mate.stands),
                reach_m,
                is_hurt: view.place(mate.man).is_some_and(|him| him.alive && him.health < tuning.alert.bell.badly_hurt.get()),
                is_inside: camp.haven.ground.has(mate.stands),
                // Ordered back for good, nobody keeps to his post.
                stays: !mate.kind.may_leave() && self.ordered.is_none() || mate.has_an_order || has_errand || Some(mate.man) == runner,
                has_foe_close: nearest_m.is_some_and(|away| away <= FOE_CLOSE_M),
            });
        }

        let counted: BTreeSet<Place> = men.iter().map(|man| man.id).collect();
        for _ in camp.counted.difference(&counted) {
            camp.retreat.loses(now, camp.shooter.map(spot), is_answered);
        }
        let boss_is_dead = camp.haven.boss.is_some_and(|boss| !self.group.counts_on(boss));
        camp.counted = counted;
        let situation = Situation { now_ms: now, men: &men, boss_is_dead, foes: foes.len() };
        let (orders, is_called) = camp.retreat.step(&situation);
        if is_called {
            log::info!("A group gives ground: {:?}", camp.retreat.cause());
            self.to_say = Some(Bark::FallsBack);
        }
        let threats: Arc<[Vec3]> = camp.shooter.into_iter().chain(believed_at).collect();
        let is_under_fire = now.saturating_sub(camp.shot_ms) <= UNDER_FIRE_MS;
        let going = |man: &&Standing| matches!(orders.get(&man.id), Some(Order::FallBack { .. })) && !man.is_inside;
        let bounders: Vec<Bounder> = men
            .iter()
            .filter(going)
            .map(|man| {
                let from_m = camp.shooter.map_or(0.0, |shooter| man.at.metres_to(spot(shooter)));
                let stood = camp.stood.iter().find(|(id, _)| *id == man.id);
                let is_resting = stood.is_some_and(|(_, was)| was.metres_to(man.at) < STANDS_M);
                Bounder { id: man.id, is_hurt: man.is_hurt, from_m, is_resting }
            })
            .collect();
        let movers = camp.turns.step(now, &bounders).clone();
        if now.saturating_sub(camp.stood_ms) >= STANDS_MS {
            camp.stood = men.iter().map(|man| (man.id, man.at)).collect();
            camp.stood_ms = now;
        }
        for bot in bots.iter_mut() {
            let order = orders.get(&bot.place);
            let is_hurt = men.iter().any(|man| man.id == bot.place && man.is_hurt);
            bot.features.alert.withdraws = order.map(|&order| Withdrawal {
                order,
                haven: camp.haven.ground.clone(),
                threats: threats.clone(),
                moves: movers.contains(&bot.place),
                is_under_fire,
                is_hurt,
                is_called: self.ordered.as_ref().is_some_and(|ordered| ordered.is_called),
            });
        }
        self.camp = Some(camp);
    }
}
