//! Play 3, escort (`player_bots_behaviour.md` §3 play 3; §4 "we killed an
//! enemy carrier: the nearest bot picks it up, one escorts"): our carrier,
//! bot or human, brings the mode's item home. Bots go ahead of him on his
//! way there, looking down that way; one stays behind him, looking back.
//!
//! - Each slot is a post ([`Post`]). Which posts there are is his hands'
//!   ([`Post::at`]). One whose hands are full cannot shoot: one bot goes
//!   ahead and one guards his back. One who can shoot needs his way
//!   cleared, as deep as the enemies stand in it: up to three go ahead,
//!   each nearer home than the one before, and one behind. Those ahead
//!   stand on the way he walks (`Memo::lanes_home`), not on the straight
//!   line, so that no two come to one spot. How many of them are offered
//!   is the mode's ([`ObjectiveMap::jobs`]); where there is no place for
//!   one, the next is offered instead.
//! - The target is the carrier's place; for the one behind a carrier with
//!   a battery it is the battery (both stand for where he is; a teammate's
//!   place is known, the HUD shows it).
//! - Behind a carrier with full hands comes first (the owner's word after
//!   the first match against the real game, 2026-10-16: the bot that
//!   should have guarded his carry walked ahead to the base): any such
//!   carrier of ours, human or bot, gets it at [`Rank::Alarm`], above every
//!   battery to collect, so one bot always takes it. Every other post is an
//!   extra of the objective band.
//! - The one behind looks back at where the enemies are: the nearest the
//!   team knows within [`ENEMY_LOOK_M`] of him, else back along his way.
//! - Where in its post's band a bot stands is drawn per run, so two escorts do not
//!   look alike; a post that is no goal (an enemy spawn area, off the
//!   floors) is pulled in toward him, one on his way only as far as its
//!   band goes. When he is on floors that are no goal
//!   themselves (a zone's), it is pulled to the nearest dry floor that sees
//!   him ([`Ctx::escort_post`]), and a carrier no dry floor sees gets no
//!   escort.
//! - None for a carrier near home (`near_home_m`): it ends there, when he
//!   no longer carries, or after a time drawn per run.
//!
//! [`ObjectiveMap::jobs`]: crate::v026g::bots::objective::ObjectiveMap::jobs

use super::{
    Candidate, Ctx, Family, Has, Input, Intent, Look, Pace, Place, PlaceView, Play, PlayKind, PlayTuning, Rank, Rng, SlotKey, Step,
    Tactics, TargetRef, Vec3, considerations,
};
use crate::v026g::bots::body::Carried;

/// An enemy the team knows this near the carrier is where the escort
/// behind him looks.
const ENEMY_LOOK_M: f32 = 40.0;

/// A post off the line is looked for this far from the carrier at most, metres (the look-back's near half: it still
/// sees him and his way).
const POST_SEARCH_M: f32 = 16.0;
/// ... at these distances from him, metres, in this many directions.
const POST_RINGS_M: [f32; 5] = [3.0, 5.0, 8.0, 12.0, POST_SEARCH_M];
const POST_DIRECTIONS: usize = 16;
/// A post on his way is looked for in steps of this, metres.
const WAY_STEP_M: f32 = 1.0;
/// Why a carrier gets no escort off his way.
const UNSEEN: &str = "no dry floor sees him";

super::num::numbers! { Escort {
    /// The post ahead of him on his way home, metres, drawn per run.
    AHEAD_MIN_M = 10.0,
    AHEAD_MAX_M = 15.0,
    /// Where several go ahead, each this much nearer home than the one before.
    APART_M = 15.0,
    /// The post behind him.
    BEHIND_MIN_M = 6.0,
    BEHIND_MAX_M = 10.0,
    /// Where the escorts look: this far ahead of the post ahead, this far
    /// behind him.
    LOOK_AHEAD_M = 25.0,
    LOOK_BACK_M = 25.0,
    /// A carrier this near home needs no escort (the owner's word,
    /// 2026-10-16: none for a battery picked up close to the base), and an
    /// escort ends there.
    NEAR_HOME_M = 25.0,
    /// The post ahead stays this far short of home at least (half of it).
    HOME_M = 8.0,
    WITHIN_M = 3.0,
    /// Farther than this from its post it hurries (`Ctx::pace_toward`);
    /// nearer, it walks at his pace.
    CATCH_UP_M = 15.0,
    GIVE_UP_MIN_S = 80.0,
    GIVE_UP_MAX_S = 110.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(150.0),
            considerations::personality(),
            considerations::health_above(0.3),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Escort,
    family: Family::Support,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: NUMBERS,
};

/// An escort's post at its carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Post {
    /// Ahead of him on his way home.
    Ahead,
    /// Behind him, looking back.
    Behind,
    /// Ahead of the one ahead.
    Deeper,
    /// Ahead of that one.
    Deepest,
}

impl Post {
    /// Every post, in the order of the slots' keys.
    const ALL: [Self; 4] = [Self::Ahead, Self::Behind, Self::Deeper, Self::Deepest];

    /// The posts at a carrier, the one that is needed most first.
    fn at(carried: Carried) -> &'static [Self] {
        if carried.hands_full() {
            &[Self::Ahead, Self::Behind]
        } else {
            &[Self::Ahead, Self::Deeper, Self::Behind, Self::Deepest]
        }
    }

    /// The slot of this post at `carrier`.
    fn key(self, carrier: Place) -> u32 {
        (carrier * Self::ALL.len() + self as usize) as u32
    }

    /// The post `slot` stands for; ahead with none (no escort is offered without one).
    fn of(slot: Option<SlotKey>) -> Self {
        slot.map_or(Self::Ahead, |slot| Self::ALL[slot.key as usize % Self::ALL.len()])
    }

    /// The carrier `slot` is at.
    #[cfg(test)]
    fn carrier_of(slot: SlotKey) -> Place {
        slot.key as usize / Self::ALL.len()
    }

    /// How many posts lie between him and this one on his way home; none for the one behind, which is not on it.
    fn posts_before(self) -> Option<u8> {
        match self {
            Self::Ahead => Some(0),
            Self::Deeper => Some(1),
            Self::Deepest => Some(2),
            Self::Behind => None,
        }
    }

    /// The least and the most of its distance from him, metres.
    fn band(self, cx: &Ctx) -> (f32, f32) {
        match self.posts_before() {
            Some(before) => {
                let further = f32::from(before) * cx.num(n::APART_M);
                (cx.num(n::AHEAD_MIN_M) + further, cx.num(n::AHEAD_MAX_M) + further)
            }
            None => (cx.num(n::BEHIND_MIN_M), cx.num(n::BEHIND_MAX_M)),
        }
    }
}

/// Where an escort stands, and where it looks from there while it knows no enemy near him.
#[derive(Clone, Copy, Debug)]
struct Stand {
    at: Vec3,
    look: Vec3,
}

/// `from` moved `metres` along `dir`, a unit direction on the ground.
fn along(from: Vec3, dir: (f32, f32), metres: f32) -> Vec3 {
    Vec3::new(from.x + dir.0 * metres, from.y, from.z + dir.1 * metres)
}

/// The unit direction from `from` to `to` on the ground, and how far that is, metres (1 at least).
fn way_to(from: Vec3, to: Vec3) -> ((f32, f32), f32) {
    let far = from.distance_xz(to).max(1.0);
    (((to.x - from.x) / far, (to.z - from.z) / far), far)
}

impl Ctx<'_> {
    /// The teammates doing the scoring action now, as the HUD shows them: in the battery modes the carriers (none in
    /// deathmatch). The escort's post is asked about where such a body is ([`Self::escort_post`] takes a position), so a mode
    /// whose actors are others (bodies in a capture zone) answers here and the post code stays as it is.
    fn objective_actors(&self) -> impl Iterator<Item = &PlaceView> {
        self.view
            .mates_of(self.me.scope())
            .filter(|p| p.place != self.me.place && self.view.objective().escorted(p))
    }

    /// Our carrier the target stands for, alive and carrying.
    fn escort_carrier(&self, target: TargetRef) -> Option<&PlaceView> {
        match target {
            TargetRef::Place(place) => self.objective_actors().find(|p| p.place == place),
            TargetRef::Battery(battery) => self.objective_actors().find(|p| p.carried.battery() == Some(battery)),
            _ => None,
        }
    }

    /// `from` moved `m` metres along `dir` (a unit xz direction), pulled in
    /// toward `from` while that is no goal; when `from` itself is none (the
    /// carrier stands on a zone's floors), the dry floor that sees him
    /// nearest that post ([`ring_post`], kept by the carrier's floor,
    /// `HazardTuning::escort_dry_post`; off: his own feet, which no route leads
    /// to). `None`: no dry floor that a walk reaches sees him.
    pub(super) fn escort_post(&self, from: Vec3, dir: (f32, f32), m: f32) -> Option<Vec3> {
        let mut at = m;
        while at > 1.0 {
            if self.escort_goal(along(from, dir, at)) {
                return Some(along(from, dir, at));
            }
            at *= 0.5;
        }
        if self.escort_goal(from) {
            return Some(from);
        }
        let target = along(from, dir, m);
        self.memo.escort_post(self.tactics, from, target, self.now, self.bot.map_side, || {
            ring_post(self.tactics, from, target, self.now, self.bot.map_side)
        })
    }

    /// Where the bot in `post` at `carrier` stands while he goes to `home`, `share` of the way through its band; or why it has no place now.
    fn escort_stand(&self, carrier: &PlaceView, home: Vec3, post: Post, share: f32) -> Result<Stand, &'static str> {
        let him = carrier.feet;
        let (least_m, most_m) = post.band(self);
        let drawn_m = least_m + (most_m - least_m) * share;
        let (to_home, left_m) = way_to(him, home);
        if post.posts_before().is_none() {
            let back = (-to_home.0, -to_home.1);
            let at = self.escort_post(him, back, drawn_m).ok_or(UNSEEN)?;
            return Ok(Stand { at, look: along(him, back, self.num(n::LOOK_BACK_M)) });
        }
        if !carrier.carried.hands_full() {
            return self.escort_on_his_way(him, home, (least_m, most_m), drawn_m).ok_or("no place for it on his way");
        }
        let at = self.escort_post(him, to_home, drawn_m.min(left_m - self.num(n::HOME_M) * 0.5)).ok_or(UNSEEN)?;
        Ok(Stand { at, look: along(at, to_home, self.num(n::LOOK_AHEAD_M)) })
    }

    /// The goal on the way he at `him` walks to `home`, from `least_m` to `most_m` ahead of him, that is nearest to `drawn_m`; none where that
    /// stretch has none, or is too near his home.
    fn escort_on_his_way(&self, him: Vec3, home: Vec3, (least_m, most_m): (f32, f32), drawn_m: f32) -> Option<Stand> {
        let lanes = self.memo.lanes_home(self.tactics, him, home, self.bot.map_side)?;
        let ahead = |metres: f32| lanes.first.point_ahead(him, home, metres);
        let (way_m, _) = lanes.first.ahead(him, home).last()?;
        let last_m = most_m.min(way_m - self.num(n::HOME_M) * 0.5);
        let marks = (0..).map(|k| least_m + k as f32 * WAY_STEP_M).take_while(|&metres| metres <= last_m);
        let goals = marks.filter_map(|metres| Some((metres, ahead(metres).filter(|&at| self.escort_goal(at))?)));
        let (metres, at) = goals.min_by(|(a, _), (b, _)| (a - drawn_m).abs().total_cmp(&(b - drawn_m).abs()))?;
        Some(Stand { at, look: ahead(metres + self.num(n::LOOK_AHEAD_M)).unwrap_or(home) })
    }

    /// Whether an escort may be sent to `point`.
    fn escort_goal(&self, point: Vec3) -> bool {
        self.tactics.fine_goal(point, self.now, self.bot.map_side) && self.reaches(point)
    }

    /// Whether a walk gets to `point` over floors no zone on all match marks (`Tactics::past_fixed_zones`): a dry island or a
    /// stand inside such zones is a floor, and no goal a route leads to.
    fn reaches(&self, point: Vec3) -> bool {
        let grid = &self.tactics.world.grid;
        grid.locate(point, 2.0).is_some_and(|node| self.tactics.past_fixed_zones(node))
    }
}

/// The dry floor nearest `target` within [`POST_SEARCH_M`] of `from` that a walk reaches (`walkable`, past the zones on
/// all match: a dry island in a swamp is none) and from which the carrier at `from` is seen: eye to eye, both standing and
/// holding still ([`still_eye`], the game's bullet origin, 1.46 m measured; the post is kept by the carrier's floor, not his
/// stance; was a guessed 1.5 m).
fn ring_post(tactics: &Tactics, from: Vec3, target: Vec3, now: u32, side: Option<i32>) -> Option<Vec3> {
    use crate::v026g::bots::view::still_eye;
    let grid = &tactics.world.grid;
    POST_RINGS_M
        .iter()
        .flat_map(|&r| {
            (0..POST_DIRECTIONS).map(move |k| {
                let a = k as f32 * std::f32::consts::TAU / POST_DIRECTIONS as f32;
                Vec3::new(from.x + r * a.cos(), from.y, from.z + r * a.sin())
            })
        })
        .filter_map(|p| grid.locate(p, 2.0))
        .filter(|&node| {
            let p = grid.position(node);
            tactics.fine_goal(p, now, side)
                && tactics.past_fixed_zones(node)
                && (p.y - from.y).abs() < 3.0
                && tactics.sees(still_eye(p, false), still_eye(from, false))
        })
        .map(|node| grid.position(node))
        .min_by(|a, b| a.distance_xz(target).total_cmp(&b.distance_xz(target)))
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.view.objective().carries(cx.me) {
        return;
    }
    let Some(home) = cx.home_of(cx.me.side) else {
        return;
    };
    let home_m = cx.num(n::NEAR_HOME_M);
    // Where the mode divides a side among its jobs, as many as go for a carrier; else every post.
    let jobs = cx.view.objective().jobs(cx.view, cx.me.scope(), &cx.tuning.hunt.jobs);
    let sent = jobs.map_or(Post::ALL.len(), |jobs| usize::from(jobs.for_carrier));
    // A bot that stands in a pocket of zones on all match walks to no post outside it.
    if !cx.reaches(cx.me.feet) {
        return;
    }
    for carrier in cx.objective_actors() {
        if carrier.feet.distance_xz(home) < home_m {
            continue;
        }
        // A carrier who gave up getting out of his pocket goes nowhere: no
        // escort walks in to him (`escape.rs`).
        if cx.teammate_trapped(carrier.place).is_some_and(|t| t.gave_up) {
            continue;
        }
        // Nor to one on a zone's floors that no dry floor sees: it would end at once, "no way to its goal". Each
        // candidate asks its own post.
        let has_place = |post: &Post| cx.escort_stand(carrier, home, *post, 0.0).is_ok();
        for post in Post::at(carrier.carried).iter().copied().filter(has_place).take(sent) {
            // Behind a carrier with a battery, by the battery: above the batteries to collect.
            let guarded = carrier.carried.battery().filter(|_| post == Post::Behind);
            let target = guarded.map_or(TargetRef::Place(carrier.place), TargetRef::Battery);
            let Some(mut candidate) = cx.candidate(PlayKind::Escort, target, Some(post.key(carrier.place))) else {
                continue;
            };
            if guarded.is_some() {
                candidate.rank = Rank::Alarm;
            }
            out.push(candidate);
        }
    }
}

/// Its post is its slot's at every step: when a mate falls, the slot it has at the same carrier may become another.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    /// Where in its post's band it stands, `[0, 1]`: 0 at the nearest to him.
    share: f32,
    until: u32,
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    #[cfg(test)]
    count_post(cx);
    let until = cx.now + (rng.range(cx.num(n::GIVE_UP_MIN_S), cx.num(n::GIVE_UP_MAX_S)) * 1000.0) as u32;
    State { share: rng.unit(), until }
}

/// The post a play begun gets, for the bench's tally (`hazards::damage_zone_fixes`): on the line to the post, pulled to a dry
/// floor that sees the carrier, or none.
#[cfg(test)]
fn count_post(cx: &Ctx) {
    use crate::v026g::bots::hazards::damage_zone_fixes::{Ev, count};
    let (Some(slot), Some(home)) = (cx.bot.slot, cx.home_of(cx.me.side)) else {
        return;
    };
    let Some(carrier) = cx.escort_carrier(TargetRef::Place(Post::carrier_of(slot))) else {
        return;
    };
    let fine = |at: Vec3| cx.tactics.fine_goal(at, cx.now, cx.bot.map_side);
    crate::v026g::bots::hazards::damage_zone_fixes::asked_by(cx.me.side.byte(), || {
        match cx.escort_stand(carrier, home, Post::of(cx.bot.slot), 0.0).map(|stand| stand.at) {
            Err(_) => count(Ev::PostNone),
            Ok(at) if (fine(at) && fine(carrier.feet)) || at.distance_xz(carrier.feet) <= 0.01 => count(Ev::PostLine),
            Ok(_) => count(Ev::PostPulled),
        }
    })
}

/// The enemy the team knows nearest to our carrier at `him`, within [`ENEMY_LOOK_M`].
fn nearest_enemy_to(cx: &Ctx, him: Vec3) -> Option<Vec3> {
    let far = |at: Vec3| at.distance_xz(him);
    cx.memory.tracks().iter().map(|track| track.at).filter(|&at| far(at) < ENEMY_LOOK_M).min_by(|&a, &b| far(a).total_cmp(&far(b)))
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    let Some(carrier) = cx.escort_carrier(target) else {
        return Step::Done("he is home or down");
    };
    let Some(home) = cx.home_of(cx.me.side) else {
        return Step::Failed("no home of ours");
    };
    let him = carrier.feet;
    if him.distance_xz(home) < num(n::NEAR_HOME_M) {
        return Step::Done("he is home");
    }
    if cx.now >= state.until {
        return Step::Done("escorted long enough");
    }
    let post = Post::of(cx.bot.slot);
    let stand = match cx.escort_stand(carrier, home, post, state.share) {
        Ok(stand) => stand,
        Err(why) => return Step::Failed(why),
    };
    let enemy = if post == Post::Behind { nearest_enemy_to(cx, him) } else { None };
    let pace = if cx.me.feet.distance_xz(stand.at) > num(n::CATCH_UP_M) {
        cx.pace_toward(stand.at)
    } else {
        Pace::Walk
    };
    Step::Continue(
        Intent::to(stand.at, pace)
            .within(num(n::WITHIN_M))
            .looking(Look::At(enemy.unwrap_or(stand.look))),
    )
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::team::{Asking, Commit, assign};
    use crate::v026g::bots::objective::{Mode, TeamMode};
    use crate::v026g::bots::view::BatteryState;

    const CARRIER: Vec3 = Vec3::new(45.0, 0.0, 33.0);

    /// Our human (place 1) carries battery 0 at (50, 32), home is (12, 30);
    /// bots 0 and 2 stand near him.
    fn scene() -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(50.0, 0.0, 35.0));
        s.human(1, 0, CARRIER).carried = Carried::Battery(0);
        s.bot(2, 0, Vec3::new(47.0, 0.0, 38.0));
        s.battery(BatteryState::Carried(Some(1)));
        s
    }

    /// The scene with the slot of `post` at the carrier, for `Scenario::run`.
    fn at_post(mut s: Scenario, post: Post) -> Scenario {
        s.slot = Some(SlotKey { kind: PlayKind::Escort, key: post.key(1) });
        s
    }

    fn escorts(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn a_carrier_of_ours_away_from_home_gets_an_escort_ahead_and_one_behind() {
        let s = scene();
        let found = escorts(&s, 0);
        let targets: Vec<TargetRef> = found.iter().map(|c| c.target).collect();
        assert_eq!(targets, [TargetRef::Place(1), TargetRef::Battery(0)]);
        // The slot says the post the target does.
        let posts: Vec<Post> = found.iter().map(|c| Post::of(c.slot)).collect();
        assert_eq!(posts, [Post::Ahead, Post::Behind]);
        // Behind him first: above the batteries; ahead an extra.
        let ranks: Vec<Rank> = found.iter().map(|c| c.rank).collect();
        assert_eq!(ranks, [Rank::Objective, Rank::Alarm]);
        // Nobody carries: none.
        let mut s = scene();
        s.view.places[1].carried = Carried::Nothing;
        assert!(escorts(&s, 0).is_empty());
        // The carrier escorts nobody, himself least.
        let mut s = scene();
        s.view.places[1].carried = Carried::Nothing;
        s.view.places[2].carried = Carried::Battery(0);
        assert!(escorts(&s, 2).is_empty());
        assert_eq!(escorts(&s, 0).len(), 2);
        // Nearly home: none.
        let mut s = scene();
        s.view.places[1].feet = Vec3::new(16.0, 0.0, 30.0);
        assert!(escorts(&s, 0).is_empty());
        // An enemy carrier is not ours to escort.
        let mut s = scene();
        s.view.places[1].side = Side::SECOND;
        assert!(escorts(&s, 0).is_empty());
    }

    #[test]
    fn two_bots_take_the_two_posts() {
        let s = scene();
        let asking = [0, 2]
            .into_iter()
            .map(|place| Asking {
                place,
                candidates: escorts(&s, place),
                current: None,
                commit: Commit::Free,
            })
            .collect();
        let out = assign(asking, s.view.clock);
        let mut targets: Vec<String> = out
            .iter()
            .map(|d| format!("{:?}", d.assignment.target))
            .collect();
        targets.sort();
        assert_eq!(targets, ["Battery(0)", "Place(1)"]);
    }

    /// The one behind him comes before a battery lying near the bot: the
    /// best of all its plays.
    #[test]
    fn behind_a_carrier_comes_before_a_battery_to_collect() {
        let mut s = scene();
        s.battery(BatteryState::Free(Vec3::new(48.0, 0.0, 36.0)));
        let best = &s.candidates(0)[0];
        assert_eq!(
            (best.kind, best.target, best.rank),
            (PlayKind::Escort, TargetRef::Battery(0), Rank::Alarm)
        );
    }

    /// Our human (place 1) has the artefact at `at`, his base at (16, 30); `bots` bots of ours stand near him.
    fn armed_scene(at: Vec3, bots: usize) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
        s.bot(0, 0, at + Vec3::new(0.0, 0.0, 5.0));
        s.human(1, 0, at).carried = Carried::Artefact;
        for place in 2..=bots {
            s.bot(place, 0, at + Vec3::new(place as f32, 0.0, 5.0));
        }
        s
    }

    /// In the opening of the field, 34 m from his base with nothing between.
    const IN_THE_OPEN: Vec3 = Vec3::new(50.0, 0.0, 30.0);

    /// Where bot 0 stands in `post` at the man of `s`, and where it looks from there.
    fn stands(s: Scenario, post: Post) -> (Vec3, Vec3) {
        match at_post(s, post).run(0, PlayKind::Escort, TargetRef::Place(1), 1, 300, 3.5)[0] {
            Step::Continue(Intent { go: Go::To { at, .. }, look: Look::At(look), .. }) => (at, look),
            ref other => panic!("{post:?}: {other:?}"),
        }
    }

    /// A carrier who can shoot has his way cleared: two go ahead of him, one nearer home than the other, before one goes behind. As many
    /// as the mode sends for its carrier, all of them extras, and the target of each is the carrier.
    #[test]
    fn a_carrier_who_can_shoot_gets_his_escorts_ahead_first() {
        let order = [Post::Ahead, Post::Deeper, Post::Behind, Post::Deepest];
        for (bots, sent) in [(2, 1), (4, 2), (6, 3), (8, 4)] {
            let mut s = armed_scene(IN_THE_OPEN, bots);
            s.number(n::APART_M, 8.0); // The field is short: all three have room ahead of him.
            let found = escorts(&s, 0);
            assert_eq!(found.iter().map(|c| Post::of(c.slot)).collect::<Vec<_>>(), order[..sent], "{bots} bots");
            assert!(found.iter().all(|c| (c.target, c.rank) == (TargetRef::Place(1), Rank::Objective)), "{bots} bots: {found:?}");
        }
    }

    /// 20 m from his base there is room for one ahead of him: the second of two goes behind.
    #[test]
    fn a_post_that_would_lie_past_his_base_goes_to_the_next() {
        let mut s = armed_scene(Vec3::new(36.0, 0.0, 30.0), 4);
        s.number(n::NEAR_HOME_M, 10.0);
        assert_eq!(escorts(&s, 0).iter().map(|c| Post::of(c.slot)).collect::<Vec<_>>(), [Post::Ahead, Post::Behind]);
    }

    /// Those ahead stand one before the other on his way home and look down it, and the one behind looks back.
    #[test]
    fn the_escorts_ahead_stand_one_before_the_other() {
        let [ahead, deeper, behind] = [Post::Ahead, Post::Deeper, Post::Behind].map(|post| stands(armed_scene(IN_THE_OPEN, 8), post));
        // His base lies toward the smaller x.
        assert!(ahead.0.x < IN_THE_OPEN.x - 5.0 && ahead.1.x < ahead.0.x, "{ahead:?}");
        assert!(deeper.0.distance_xz(ahead.0) > 7.0 && deeper.0.x < ahead.0.x && deeper.1.x < deeper.0.x, "{ahead:?} {deeper:?}");
        assert!(behind.0.x > IN_THE_OPEN.x + 5.0 && behind.1.x > behind.0.x, "{behind:?}");
    }

    /// The wall is between him, a man of the other side, and his base at (64, 30), and the way round it leads over (40, 25): 30 m of it do not
    /// come to where 25 m of the straight line through the wall end. He is not of our side because the field's wall has one
    /// face: from behind it, where our man would be, the grid has jumps through it.
    #[test]
    fn the_escorts_ahead_stand_on_the_way_he_walks() {
        let behind_the_wall = Vec3::new(30.0, 0.0, 4.0);
        let mut s = armed_scene(behind_the_wall, 8);
        s.side = Some(1);
        s.view.places.iter_mut().for_each(|body| body.side = Side::SECOND);
        let (deeper, _) = stands(s, Post::Deeper);
        assert!(deeper.x < 47.0 && deeper.z > 20.0, "{deeper:?}");
    }

    /// The first ahead of him falls, and the commander gives his slot to the one behind him in the same play: it goes to that post.
    #[test]
    fn an_escort_goes_to_the_post_of_the_slot_it_has_now() {
        // 10 m behind him is still off the ground of the enemies' spawns.
        let him = Vec3::new(46.0, 0.0, 30.0);
        let mut s = at_post(armed_scene(him, 8), Post::Behind);
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut Rng::new(5));
        let mut goes_to = |s: &Scenario| match step(&mut state, TargetRef::Place(1), &s.cx(0), &mut Rng::new(5)) {
            Step::Continue(Intent { go: Go::To { at, .. }, .. }) => at.x,
            other => panic!("{other:?}"),
        };
        assert!(goes_to(&s) > him.x + 5.0);
        s = at_post(s, Post::Ahead);
        assert!(goes_to(&s) < him.x - 5.0);
    }

    /// Behind him it looks at the nearest enemy the team knows near him,
    /// not along his way.
    #[test]
    fn behind_looks_at_a_known_enemy_near_him() {
        let enemy = Vec3::new(52.0, 0.0, 20.0);
        let mut s = at_post(scene(), Post::Behind);
        s.enemy(5, 1, enemy, Some(crate::v026g::bots::know::Source::Seen));
        let steps = s.run(2, PlayKind::Escort, TargetRef::Battery(0), 1, 300, 3.5);
        let Step::Continue(Intent {
            look: Look::At(look),
            ..
        }) = steps[0]
        else {
            panic!("{:?}", steps[0]);
        };
        assert!(look.distance_xz(enemy) < 0.5, "{look:?}");
    }

    #[test]
    fn ahead_goes_on_toward_home_and_behind_looks_back_and_both_end() {
        let mut s = at_post(scene(), Post::Ahead);
        let steps = s.run(0, PlayKind::Escort, TargetRef::Place(1), 30, 300, 3.5);
        let Step::Continue(Intent {
            go: Go::To { at: post, .. },
            look: Look::At(look),
            ..
        }) = steps[0]
        else {
            panic!("{:?}", steps[0]);
        };
        assert!(
            post.x < CARRIER.x - 9.0 && look.x < post.x,
            "{post:?} {look:?}"
        );
        let mut s = at_post(scene(), Post::Behind);
        let steps = s.run(2, PlayKind::Escort, TargetRef::Battery(0), 30, 300, 3.5);
        let Step::Continue(Intent {
            go: Go::To { at: post, .. },
            look: Look::At(look),
            ..
        }) = steps[0]
        else {
            panic!("{:?}", steps[0]);
        };
        assert!(
            post.x > CARRIER.x + 5.0 && look.x > post.x,
            "{post:?} {look:?}"
        );
        assert!(steps.iter().all(|s| matches!(s, Step::Continue(_))));
        // It ends when he is home, after its drawn time otherwise.
        let mut s = at_post(scene(), Post::Ahead);
        s.view.places[1].feet = Vec3::new(16.0, 0.0, 30.0);
        let steps = s.run(0, PlayKind::Escort, TargetRef::Place(1), 3, 300, 3.5);
        assert_eq!(steps.last(), Some(&Step::Done("he is home")));
        let mut s = at_post(scene(), Post::Behind);
        let start_clock = s.view.clock;
        let steps = s.run(2, PlayKind::Escort, TargetRef::Battery(0), 200, 1_000, 3.5);
        assert_eq!(steps.last(), Some(&Step::Done("escorted long enough")));
        let took = s.view.clock - start_clock;
        assert!((80_000..=111_000).contains(&took), "{took}");
    }

    /// The field with a harsh zone (always on) of radius `r` round the carrier's feet, a sphere on the floor.
    fn carrier_in_a_zone(r: f32) -> Scenario {
        use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
        let mut s = scene();
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: CARRIER,
                protection: None,
                damage_type: "toxic".into(),
                damage: None,
                shapes: vec![Shape {
                    kind: ShapeKind::Sphere,
                    center: Vec3::new(CARRIER.x, 1.0, CARRIER.z),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(r, r, r),
                }],
            });
        });
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s
    }

    /// A carrier on the floors of a zone: the post is the dry floor that sees him nearest the post on his line
    /// (before, his own feet, which no route leads to: "no way to its goal" 18 and 54 times in a match); one a zone
    /// covers all round within the search gets no escort.
    #[test]
    fn a_post_for_a_carrier_in_a_zone_is_the_nearest_dry_floor_that_sees_him() {
        let s = carrier_in_a_zone(3.0);
        let cx = s.cx(0);
        assert!(!s.tactics.fine_goal(CARRIER, cx.now, cx.bot.map_side), "he stands in the zone");
        let back = (1.0, 0.0);
        // A post 2 m along his line is in the zone too: the nearest dry floor that sees him, near it.
        let post = cx.escort_post(CARRIER, back, 2.0).expect("a post");
        assert!(s.tactics.fine_goal(post, cx.now, cx.bot.map_side), "{post:?}");
        assert!(post.distance_xz(CARRIER) > 3.5 && post.distance_xz(CARRIER) < 7.0, "{post:?}");
        // One on the line outside the zone is the line's.
        let far = cx.escort_post(CARRIER, back, 8.0).expect("a post");
        assert!(far.distance_xz(Vec3::new(CARRIER.x + 8.0, 0.0, CARRIER.z)) < 0.01, "{far:?}");
        assert_eq!(escorts(&s, 0).len(), 2);
        // A zone wider than the search: no dry floor sees him, so no escort is offered.
        let mut wide = carrier_in_a_zone(POST_SEARCH_M + 6.0);
        assert_eq!(wide.cx(0).escort_post(CARRIER, back, 8.0), None);
        assert!(escorts(&wide, 0).is_empty());
        let steps = wide.run(0, PlayKind::Escort, TargetRef::Place(1), 1, 300, 3.5);
        assert_eq!(steps[0], Step::Failed(UNSEEN));
    }

    /// A dry island ringed by zones on all match (4 x 4 m of floor in a ring of boxes): the carrier stands on it.
    fn carrier_on_an_island() -> Scenario {
        use mapdata::{Rotation, Shape, ShapeKind, Zone, ZoneKind};
        let island = Vec3::new(50.0, 0.0, 10.0);
        let mut s = scene();
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            for (x, z, hx, hz) in [(46.0, 10.0, 1.0, 5.0), (54.0, 10.0, 1.0, 5.0), (50.0, 6.0, 5.0, 1.0), (50.0, 14.0, 5.0, 1.0)] {
                map.zones.push(Zone {
                    kind: ZoneKind::Damage,
                    name: format!("ring {x} {z}"),
                    team: -1,
                    position: Vec3::new(x, 0.0, z),
                    protection: None,
                    damage_type: "toxic".into(),
                    damage: None,
                    shapes: vec![Shape {
                        kind: ShapeKind::Box,
                        center: Vec3::new(x, 1.0, z),
                        rotation: Rotation::IDENTITY,
                        half: Vec3::new(hx, 1.0, hz),
                    }],
                });
            }
        });
        s.tactics = crate::v026g::bots::tactics::Tactics::new(world, 1.0);
        s.view.places[1].feet = island;
        s
    }

    /// A carrier on a dry island inside zones on all match: a post on his line that is on the island is a goal no walk reaches,
    /// so the post is the dry floor outside the ring that sees him (the zone's edge). A bot standing on the island itself walks
    /// to no post outside it.
    #[test]
    fn a_post_for_a_carrier_on_a_dry_island_is_outside_the_zones_when_the_escort_must_reach_it() {
        let island = Vec3::new(50.0, 0.0, 10.0);
        let on = carrier_on_an_island();
        let cx_on = on.cx(0);
        let new = cx_on.escort_post(island, (1.0, 0.0), 1.5).expect("a post outside");
        assert!(cx_on.reaches(new) && cx_on.tactics.fine_goal(new, cx_on.now, cx_on.bot.map_side), "{new:?}");
        assert!(new.distance_xz(island) > 4.0, "outside the ring: {new:?}");
        // Bot 0 stands outside: offered with the reachable post; one standing on the island is offered none.
        assert_eq!(escorts(&on, 0).len(), 2);
        let mut inside = carrier_on_an_island();
        inside.view.places[0].feet = Vec3::new(49.0, 0.0, 9.0);
        assert!(escorts(&inside, 0).is_empty(), "a bot on the island walks to no post outside it");
    }
}
