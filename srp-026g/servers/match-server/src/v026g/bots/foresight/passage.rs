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
const SLACK_MS: u32 = 1_500;
/// Whoever goes from his place comes to see the way soon if he is this near to it, metres.
const NEAR_IT_M: f32 = 40.0;

/// A player who is to go, crouched.
pub(in super::super) struct Goer<'a> {
    him: &'a PlaceView,
    way: Route,
    mps: f32,
    /// Delay before he starts moving, ms (human players take `ANSWERS_MS`; the guide himself moves right away).
    starts_ms: u32,
}

impl<'a> Goer<'a> {
    pub(in super::super) fn new(him: &'a PlaceView, way: Route, kin: &Kinematics) -> Self {
        let starts_ms = if him.bot { 0 } else { ANSWERS_MS };
        Self { him, way, mps: kin.crouch[0], starts_ms }
    }

    /// From now until nobody has noticed him there for a while.
    fn takes_ms(&self) -> u32 {
        self.starts_ms + (self.way.length() / self.mps * 1000.0) as u32 + AFTER_MS
    }

    /// He, so long from now.
    fn at(&self, after_ms: u32) -> PlaceView {
        let gone = |ms: u32| self.way.point_at(self.mps * ms.saturating_sub(self.starts_ms) as f32 / 1000.0);
        let (feet, next) = (gone(after_ms), gone(after_ms + STEP_MS));
        let per_s = 1000.0 / STEP_MS as f32;
        PlaceView {
            feet,
            velocity: [(next.x - feet.x) * per_s, (next.z - feet.z) * per_s],
            keys: key::CROUCH,
            fix_feet: None,
            // The light where he will stand is not reckoned: he is taken to be seen as by day.
            by_night: Default::default(),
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
    /// The guard changes, and he has a part in it: he goes to another's place, or comes from his own.
    Relief,
}

impl Watcher<'_> {
    /// Whether he leaves his place in the steps that are known of him.
    pub(in super::super) fn walks(&self) -> bool {
        /// So far he may sway where he stands, metres.
        const SWAYS_M: f32 = 0.1;
        match &self.will {
            Will::Stand(stands) => stands.iter().any(|stand| stand.feet.distance_xz(self.man.feet) > SWAYS_M),
            Will::LookAnywhere | Will::Relief => false,
        }
    }

    /// Where he may stand and look when he sees somebody at `him`, so many steps from now.
    fn stands(&self, step: usize, him: Vec3) -> Vec<Stand> {
        let slack = (SLACK_MS / STEP_MS) as usize;
        match &self.will {
            Will::Stand(stands) => {
                let last = stands.len().saturating_sub(1);
                let half = slack / 2;
                [step.saturating_sub(slack), step.saturating_sub(half), step, step + half, step + slack]
                    .iter()
                    .filter_map(|&at| stands.get(at.min(last)))
                    .copied()
                    .collect()
            }
            Will::LookAnywhere | Will::Relief => {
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
pub(in super::super) struct Lines(HashMap<(HisPlace, [i32; 3]), bool>);

/// The place of a man's eyes. One who stands may do so for as long as the match lasts, at a corner perhaps: what is so a step beside him
/// is not said of him.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HisPlace {
    Stands([i32; 3]),
    Walks([i32; 3]),
}

impl HisPlace {
    fn of(eye: Vec3, walks: bool) -> Self {
        /// Places in one cube, so many metres wide, are one.
        const STANDS_M: f32 = 0.25;
        const WALKS_M: f32 = 1.0;
        if walks { Self::Walks(cube(eye, WALKS_M)) } else { Self::Stands(cube(eye, STANDS_M)) }
    }
}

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
        /// Somebody on it is looked for so often, ms.
        const EVERY_MS: u32 = 1_500;
        let sees_m = self.tuning.sense.sight_m;
        for hunter in self.hunters {
            for goer in &self.goers {
                for time in (0..goer.takes_ms()).step_by(EVERY_MS as usize) {
                    let him = goer.at(time);
                    let away = him.feet.distance_xz(hunter.feet);
                    if away <= NEAR_IT_M || away <= sees_m && lines.are_open(HisPlace::of(hunter.eye(), false), hunter, &him, self.sight, rays)? {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }

    fn notices(&self, watcher: &Watcher, goer: &Goer, lines: &mut Lines, rays: &mut u32) -> Result<bool, NotKnownYet> {
        let sense = &self.tuning.sense;
        let walks = watcher.walks();
        let mut gauge = Noticing::default();
        for step in 0..(goer.takes_ms() / STEP_MS + 1) {
            let time = step * STEP_MS;
            let him = goer.at(time);
            if matches!(watcher.will, Will::Relief) && him.feet.distance_xz(watcher.man.feet) <= NEAR_IT_M {
                return Ok(true);
            }
            let stands = watcher.stands(step as usize, him.feet).into_iter();
            let men: Vec<PlaceView> = stands.map(|stand| PlaceView { feet: stand.feet, yaw: stand.yaw, ..watcher.man.clone() }).collect();
            if men.iter().any(|man| watcher.senses.hears_him_walk(man, &him, sense)) {
                return Ok(true);
            }
            let Some((far, man)) = self.sees_best(watcher, walks, &men, &him, lines, rays)? else {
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
        walks: bool,
        men: &'a [PlaceView],
        him: &PlaceView,
        lines: &mut Lines,
        rays: &mut u32,
    ) -> Result<Option<(f32, &'a PlaceView)>, NotKnownYet> {
        let mut reach: Vec<(f32, &PlaceView)> = men.iter().filter_map(|man| Some((watcher.senses.far(man, him)?, man))).collect();
        reach.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        for (far, man) in reach {
            if lines.are_open(HisPlace::of(man.eye(), walks), man, him, self.sight, rays)? {
                return Ok(Some((far, man)));
            }
        }
        Ok(None)
    }
}

impl Lines {
    /// Whether some part of `him` that a calm man goes by lies open to the eyes of `man`.
    fn are_open(&mut self, his_place: HisPlace, man: &PlaceView, him: &PlaceView, sight: &RayTree, rays: &mut u32) -> Result<bool, NotKnownYet> {
        /// A player's places in one cube, so many metres wide, are one: his cover may be narrow.
        const A_PLAYERS_M: f32 = 0.5;
        let between = (his_place, cube(him.feet, A_PLAYERS_M));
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

#[cfg(test)]
mod tests {
    use super::*;
    use mission::words::Alert;
    use crate::v026g::bots::alert::Kind;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::path::Waypoint;
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::tuning::Positive;

    const MAN: Vec3 = Vec3::new(30.0, 0.0, 30.0);

    /// Whether one who goes crouched from side to side, so far to the north of a calm man who looks north, gets by.
    fn passes(north_m: f32) -> Gap {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(0, 0, MAN + Vec3::new(-4.0, 0.0, north_m));
        s.bot(1, 1, MAN).yaw = yaw_of([0.0, 1.0]);
        let corner = |x: f32| Waypoint { at: MAN + Vec3::new(x, 0.0, north_m), node: 0, jump: None, low: false };
        let notice = Positive::try_from(1.0_f32).expect("a factor");
        let eyes = Eyes::of(Alert::Calm, &Kind::ANY_MAN, notice, &s.tuning.alert.eyes).expect("a calm man's");
        let man = &s.view.places[1];
        let stands = vec![Stand { feet: man.feet, yaw: man.yaw }];
        let watchers = [Watcher { man, senses: Senses::by(Some(&eyes), true, &s.tuning), eyes, will: Will::Stand(stands) }];
        let goers = vec![Goer::new(&s.view.places[0], Route::new(vec![corner(-4.0), corner(4.0)]), &s.tuning.kin)];
        let (sight, leaves) = (&s.tactics.world.sight, &s.tactics.leaves);
        let passage = Passage { goers, watchers: &watchers, hunters: &[], sight, leaves, tuning: &s.tuning };
        passage.gap(&mut Lines::default(), &mut 10_000)
    }

    #[test]
    fn a_calm_man_notices_who_passes_before_him_and_not_who_passes_carefully_behind_his_back() {
        assert_eq!(passes(8.0), Gap::Shut);
        assert_eq!(passes(-8.0), Gap::Free);
    }
}
