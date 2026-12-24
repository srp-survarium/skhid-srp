//! Whether players who set out now would be noticed on their way ([`Passage::gap`]). It is asked of what decides it when they go: the
//! senses of the men whom they pass, and the gauge that fills while one of these sees somebody (`know/noticing.rs`). So nobody is told to
//! go where he is then seen, unless something new turns a head.
//!
//! Noticed is whoever would be half noticed: at that a man already turns his head.

use std::collections::HashMap;

use mapdata::{RayTree, Vec3};

use super::super::aimpoint::{PartsLook, look_parts};
use super::super::alert::{Eyes, Gap};
use super::super::kin::{Kinematics, yaw_of};
use super::super::know::noticing::{GivenAway, Look, NEAR_M, Noticing, Open};
use super::super::leaves::Leaves;
use super::super::path::Route;
use super::super::sense::{Senses, figure};
use super::super::smoke::Veil;
use super::super::tuning::{Parts, Tuning};
use super::super::view::PlaceView;
use super::men::{STEP_MS, Stand};
use crate::v026g::drive::key;

/// Whoever is told to go sets out so long after it, ms.
const ANSWERS_MS: u32 = 1_500;
/// So long nobody is to notice him where he has come to, ms.
const AFTER_MS: u32 = 2_000;
/// A man may be so much sooner or later at what he does than it is reckoned, ms, and so may a player.
const SLACK_MS: u32 = 1_000;

/// A player who is to go, crouched.
pub(in super::super) struct Goer<'a> {
    him: &'a PlaceView,
    way: Route,
    mps: f32,
}

impl<'a> Goer<'a> {
    pub(in super::super) fn new(him: &'a PlaceView, way: Route, kin: &Kinematics) -> Self {
        Self { him, way, mps: kin.crouch[0] }
    }

    /// From now until nobody has noticed him there for a while.
    fn takes_ms(&self) -> u32 {
        ANSWERS_MS + (self.way.length() / self.mps * 1000.0) as u32 + AFTER_MS
    }

    /// He, so long from now.
    fn at(&self, after_ms: u32) -> PlaceView {
        let gone = |ms: u32| self.way.point_at(self.mps * ms.saturating_sub(ANSWERS_MS) as f32 / 1000.0);
        let (feet, next) = (gone(after_ms), gone(after_ms + STEP_MS));
        let per_s = 1000.0 / STEP_MS as f32;
        PlaceView {
            feet,
            velocity: [(next.x - feet.x) * per_s, (next.z - feet.z) * per_s],
            keys: key::CROUCH,
            fix_feet: None,
            ..self.him.clone()
        }
    }
}

/// A man whom they pass, who neither searches nor fights.
pub(in super::super) struct Watcher<'a> {
    pub(in super::super) man: &'a PlaceView,
    pub(in super::super) senses: Senses,
    pub(in super::super) eyes: Eyes,
    pub(in super::super) will: Will,
}

/// What a man will do.
pub(in super::super) enum Will {
    /// He is on his duty: now, and after every [`STEP_MS`] (`super::men`).
    Stand(Vec<Stand>),
    /// Something has drawn him from it. He may look anywhere from where he is.
    LookAnywhere,
}

impl Watcher<'_> {
    /// Where he may stand and look when he sees somebody at `him`, so many steps from now.
    fn stands(&self, step: usize, him: Vec3) -> Vec<Stand> {
        let slack = (SLACK_MS / STEP_MS) as usize;
        match &self.will {
            Will::Stand(stands) => {
                let last = stands.len().saturating_sub(1);
                [step.saturating_sub(slack), step, step + slack].iter().filter_map(|&at| stands.get(at.min(last))).copied().collect()
            }
            Will::LookAnywhere => {
                let feet = self.man.feet;
                vec![Stand { feet, yaw: yaw_of([him.x - feet.x, him.z - feet.z]) }]
            }
        }
    }
}

/// So many steps ahead the men have to be known for these.
pub(in super::super) fn steps_for<'a>(goers: impl Iterator<Item = &'a Goer<'a>>) -> usize {
    let longest = goers.map(Goer::takes_ms).max().unwrap_or(0);
    ((longest + SLACK_MS) / STEP_MS + 1) as usize
}

/// Which places lie open to each other, as it was asked before. The walls of a match do not move, so what is settled for a man's place and
/// a player's stays so: a man on his round comes to few places that he was not at before, whenever the players go.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Lines(HashMap<[[i32; 3]; 2], bool>);

/// The players of one stretch and the men who may see them on it.
pub(in super::super) struct Passage<'a> {
    pub(in super::super) goers: Vec<Goer<'a>>,
    pub(in super::super) watchers: &'a [Watcher<'a>],
    /// The enemies who search or fight.
    pub(in super::super) hunters: &'a [&'a PlaceView],
    pub(in super::super) sight: &'a RayTree,
    pub(in super::super) leaves: &'a Leaves,
    pub(in super::super) tuning: &'a Tuning,
}

/// The lines that one ask may have looked at anew are used up: it goes on with the next.
struct NotKnownYet;

impl Passage<'_> {
    /// `rays`: so many lines may still be looked at that no ask before has.
    pub(in super::super) fn gap(&self, lines: &mut Lines, rays: &mut u32) -> Gap {
        match self.is_loud(lines, rays) {
            Ok(true) => return Gap::Loud,
            Ok(false) => {}
            Err(NotKnownYet) => return Gap::NotKnownYet,
        }
        for watcher in self.watchers {
            for goer in &self.goers {
                match self.notices(watcher, goer, lines, rays) {
                    Ok(false) => {}
                    Ok(true) => return Gap::Shut,
                    Err(NotKnownYet) => return Gap::NotKnownYet,
                }
            }
        }
        Gap::Free
    }

    /// Whether an enemy who searches or fights is near the way, or sees some of it from where he is.
    fn is_loud(&self, lines: &mut Lines, rays: &mut u32) -> Result<bool, NotKnownYet> {
        /// He comes to see it soon if he is this near, metres.
        const NEAR_IT_M: f32 = 40.0;
        /// Somebody on it is looked for so often, ms.
        const EVERY_MS: u32 = 1_500;
        let sees_m = self.tuning.sense.sight_m;
        for hunter in self.hunters {
            for goer in &self.goers {
                for time in (0..goer.takes_ms()).step_by(EVERY_MS as usize) {
                    let him = goer.at(time);
                    let away = him.feet.distance_xz(hunter.feet);
                    if away <= NEAR_IT_M || away <= sees_m && lines.are_open(hunter, &him, self.sight, rays)? {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    fn notices(&self, watcher: &Watcher, goer: &Goer, lines: &mut Lines, rays: &mut u32) -> Result<bool, NotKnownYet> {
        let sense = &self.tuning.sense;
        let mut gauge = Noticing::default();
        for step in 0..(goer.takes_ms() / STEP_MS + 1) {
            let time = step * STEP_MS;
            let him = goer.at(time);
            let stands = watcher.stands(step as usize, him.feet).into_iter();
            let men: Vec<PlaceView> = stands.map(|stand| PlaceView { feet: stand.feet, yaw: stand.yaw, ..watcher.man.clone() }).collect();
            if men.iter().any(|man| watcher.senses.hears_him_walk(man, &him, sense)) {
                return Ok(true);
            }
            let Some((far, man)) = self.sees_best(watcher, &men, &him, lines, rays)? else {
                continue;
            };
            let near = (him.eye() - man.eye()).length() <= NEAR_M;
            let look = Look {
                who: him.place,
                at: him.feet,
                time,
                hidden: self.leaves.hidden(man.eye(), him.feet, true),
                open: Open::unseen(watcher.eyes.sure_after(far, figure(&him, false, sense), &self.tuning.alert.eyes)),
                given_away: if near { GivenAway::Plainly } else { GivenAway::Not },
                expected: false,
                fired: None,
            };
            if gauge.look(&look, false, sense.leaves_s) || gauge.glimpsed(him.place, time) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Of the ways in which the man may stand then, the one in which he sees `him` soonest, and how far off he is for him.
    fn sees_best<'a>(
        &self,
        watcher: &Watcher,
        men: &'a [PlaceView],
        him: &PlaceView,
        lines: &mut Lines,
        rays: &mut u32,
    ) -> Result<Option<(f32, &'a PlaceView)>, NotKnownYet> {
        let mut reach: Vec<(f32, &PlaceView)> = men.iter().filter_map(|man| Some((watcher.senses.far(man, him)?, man))).collect();
        reach.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        for (far, man) in reach {
            if lines.are_open(man, him, self.sight, rays)? {
                return Ok(Some((far, man)));
            }
        }
        Ok(None)
    }
}

impl Lines {
    /// Whether some part of `him` that a calm man goes by lies open to the eyes of `man`.
    fn are_open(&mut self, man: &PlaceView, him: &PlaceView, sight: &RayTree, rays: &mut u32) -> Result<bool, NotKnownYet> {
        /// Places in one cube, so many metres wide, are one: a man's, who goes about, and a player's, whose cover may be narrow.
        const HIS_PLACE_M: f32 = 1.0;
        const A_PLAYERS_M: f32 = 0.5;
        let between = [cube(man.eye(), HIS_PLACE_M), cube(him.feet, A_PLAYERS_M)];
        if let Some(&open) = self.0.get(&between) {
            return Ok(open);
        }
        *rays = rays.checked_sub(1).ok_or(NotKnownYet)?;
        let open = look_parts(Parts::ChestAndHead, man.eye(), him, sight, Veil::Clear, || true) == PartsLook::Shows;
        self.0.insert(between, open);
        Ok(open)
    }
}

fn cube(place: Vec3, metres: f32) -> [i32; 3] {
    [place.x, place.y, place.z].map(|at| (at / metres).round() as i32)
}
