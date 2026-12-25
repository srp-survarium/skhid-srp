//! Play 2, carrier interception, and the answer to a theft
//! (`player_bots_behaviour.md` §3 play 2, §4 "a battery the team picked up
//! disappears" and "an enemy steals from our container"): an enemy carrier
//! is slow, cannot shoot and is bound for his container. The bot meets him
//! at a point on his likely way home that it reaches 1-2 s before him
//! (drawn per run), else chases his last known place.
//!
//! - Where he is comes only through [`Ctx::known_place`]: the bot's
//!   memory, the thief cheat included. A theft whose thief is not known
//!   yet is answered from where the battery was last known.
//! - His likely way is the route from him to his container (off our spawn
//!   area, as his own routes are); points along it are tried from him on,
//!   the first one the bot reaches `lead` seconds before him is the meet.
//!   It is planned again every few seconds and once he is past it.
//! - Who goes is chosen by how well it can stop him (its *reach*, a
//!   factor on its score): a bot that gets ahead of him on his way (the
//!   straight way, cheap; the step plans the route) first; behind him,
//!   one whose weapon's band already reaches him; then one that gets into
//!   its band before he is home; last one that does not.
//! - A recent theft of ours is an alarm (rank Alarm) for the bots of the
//!   team that can stop him (reach `reach_closing` or better): two slot
//!   keys per theft, so at most two take it, the best placed first (the
//!   commander serves bots by their best score). Any other enemy carrier
//!   is an objective for one bot.
//! - **Commitment** (F3 of the owner's match 0x7298fb57, 706-752 s: six
//!   defenders 21-60 m from a carrier took Intercept, PairUp, Cut,
//!   HoldExit in turn, none stopped him): a running intercept is kept at
//!   its target and in the alarm band, so no fight or roam play replaces
//!   it, while he still carries, is short of his container and is known
//!   fairly: the team's own senses (seen, heard, told) placed him lately,
//!   or the theft is recent (the HUD's notice). It may keep either of the
//!   carry's two slots, so a better placed bot can still join it.
//! - It ends when he no longer carries (dropped, home, dead), gives up
//!   when he is lost, gets into his base, or after a time drawn per run.
//! - **A man of a mission who hunts** goes by the same posts for whoever carries its thing ([`hunt`]).
//! - **A man who can shoot** (Artifact Hunt's: his gun is in his hands) is not run at. As many go for him as the side's jobs say, each to a
//!   post of its own by its slot ([`armed`]): ahead of him it holds a point of his way that it reaches before him and fights from there,
//!   and one follows behind. One who stays where he is, or does not come, is attacked there ([`stays`]). Everyone's maps show him, so he
//!   is never lost, and his delivery is an alarm for every one of them.

mod armed;
mod hunt;
mod posts;
mod stays;

pub(crate) use hunt::Hunt;

use super::{
    Candidate, Ctx, Family, Has, Input, Intent, Look, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Score, Step, TargetRef, Vec3,
    considerations,
};
use super::at_stay::AtStay;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::know::Theft;
use crate::v026g::bots::path::RouteHeight;
use crate::v026g::bots::reflex::WeaponKind;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::BatteryState;

super::num::numbers! { Intercept {
    /// A theft this recent is an alarm.
    THEFT_RECENT_S = 30.0,
    /// A walk is the ground distance times this (as `Ctx::path_dist`).
    PATH_FACTOR = 1.25,
    /// The bot's speed on the way (sprinting where it may; GUESS between
    /// walk 3.5 and sprint 5.0 m/s) and a carrier's (he does not sprint, PROVEN:
    /// the battery's hands refuse it, 0x2DBF9B -> 0x397C20; see `collect`'s carry).
    MY_SPEED = 4.5,
    CARRIER_SPEED = 3.5,
    /// The bot is at the meet this long before him, drawn per run.
    LEAD_MIN_S = 1.0,
    LEAD_MAX_S = 2.0,
    /// Points along his way are tried this far apart.
    MEET_STEP_M = 4.0,
    MEET_REACH_M = 3.0,
    /// He is past the meet when this much nearer his home than it.
    PASSED_M = 3.0,
    REPLAN_S = 2.0,
    /// A meet planned again this near the last one keeps the last one.
    KEEP_M = 5.0,
    /// This near him it goes straight at him.
    CLOSE_M = 8.0,
    CHASE_REACH_M = 2.0,
    GIVE_UP_MIN_S = 45.0,
    GIVE_UP_MAX_S = 60.0,
    /// Commitment: the team's own senses placed him within this, seconds
    /// (else a theft of ours within `theft_recent_s`) ...
    COMMIT_KNOWN_S = 10.0,
    /// ... and he is farther than this from his container, metres.
    COMMIT_HOME_M = 5.0,
    /// The reach, a factor on the score: ahead of him on his way; behind
    /// him within its weapon's band; behind him and in band before he is
    /// home; he is home first. By the bench (F3, 20 seeds): 1, 0.9, 0.45,
    /// 0.15 left fewer bots on intercepts and the carriers killed fell by
    /// 19 of 248 (deliveries +48); these hold both.
    REACH_CUT = 1.0,
    REACH_IN_BAND = 1.0,
    REACH_CLOSING = 0.8,
    REACH_LATE = 0.5,
    /// A camping carrier (audit #6: the owner's match 0x4da3b51d, a carrier
    /// 8 m from his container for 4 minutes, 29 lone intercepts, 8 dead):
    /// the team's senses placed him for `camp_s` all within their error and
    /// `camp_m` of one point, past `camp_half` of the way from our container
    /// to his. He is no alarm and no commitment, and two bots are sent
    /// (`camp_pair` 1: both of the carry's slots offered), not one at a
    /// time. His score times `camp_cut` (1: off) was measured and left off
    /// (player_bots_behaviour.md §2.7).
    CAMP_S = 20.0,
    CAMP_M = 3.0,
    CAMP_HALF = 0.5,
    CAMP_CUT = 1.0,
    CAMP_PAIR = 1.0,
    /// A man who can shoot: no two posts lie nearer each other than this along his way ...
    POSTS_APART_M = 10.0,
    /// ... and none waits by his home (`objective::BASE_KEEP_M`) while he is farther from it than this: a bot that waits there for a man far
    /// off is no use to its side (GUESS).
    BASE_NEAR_M = 40.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: vec![
            considerations::near(200.0),
            considerations::health_above(0.25),
            considerations::personality(),
            considerations::modifier(Input::ObjectiveUrgency, 0.6),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Intercept,
    family: Family::Push,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    // Who has mates: a team, and a mission's party, whose men may hunt.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// Stale carrier position age thresholds for forward extrapolation along his route home (ms).
const STALE_AGE_MIN_MS: u32 = 500;
const STALE_AGE_MAX_MS: u32 = 6_000;

/// What a target stands for while an enemy carries the mode's item home: the item, and the
/// carrier if the view can tell (a theft's thief otherwise).
struct Carry {
    item: Carried,
    carrier: Option<Place>,
}

/// One item an enemy carries home, as this bot may know it ([`Ctx::enemy_carries`]).
struct EnemyCarry<'a> {
    carry: Carry,
    /// The theft of ours it came by, if a recent one did ([`n::THEFT_RECENT_S`]).
    theft: Option<&'a Theft>,
}

impl Ctx<'_> {
    fn intercept_is_enemy(&self, place: Place) -> bool {
        self.view
            .place(place)
            .is_some_and(|p| self.view.is_foe(self.me.side, p))
    }

    /// [Gap 2] The carrier of `battery` as this bot may know him: the view's (the world names every carrier) for its own
    /// team or with `cheats.batteries`; an enemy only if its team saw him carrying it or saw him take it
    /// (`TeamKnowledge::knew_carrying`), as a human knows an enemy carrier (in sight, the thief of his team's container,
    /// or a teammate's word). Else none, and a line for the log.
    fn intercept_known_carrier(&self, battery: usize, carrier: Option<Place>) -> Option<Place> {
        let carrier = carrier?;
        let known = !self.intercept_is_enemy(carrier) || self.tuning.cheats.batteries || self.team.knew_carrying(carrier, battery);
        if !known {
            let key = (battery as u64) << 8 | carrier as u64;
            self.lines.push(super::super::nav_log::Kind::Carry, Some(key), super::super::nav_log::hidden_carry_line(battery, carrier));
        }
        known.then_some(carrier)
    }

    /// What the enemies carry home: each battery carried by no mate, its carrier only as the team knows him ([Gap 2]); and the artefact,
    /// whose carrier everyone's maps show.
    fn enemy_carries(&self) -> impl Iterator<Item = EnemyCarry<'_>> {
        let recent = (self.num(n::THEFT_RECENT_S) * 1000.0) as u32;
        let artefact = self.view.artefact_carrier().filter(|&p| self.intercept_is_enemy(p));
        let artefact = artefact.map(|p| EnemyCarry { carry: Carry { item: Carried::Artefact, carrier: Some(p) }, theft: None });
        let batteries = self.view.batteries.iter().enumerate().filter_map(move |(battery, state)| {
            let BatteryState::Carried(carrier) = *state else {
                return None;
            };
            if carrier.is_some_and(|p| !self.intercept_is_enemy(p)) {
                return None;
            }
            let carry = Carry { item: Carried::Battery(battery), carrier: self.intercept_known_carrier(battery, carrier) };
            let theft = self
                .team
                .stolen.thefts
                .iter()
                .filter(|t| t.battery == battery && t.time + recent >= self.now)
                .max_by_key(|t| t.time);
            Some(EnemyCarry { carry, theft })
        });
        batteries.chain(artefact)
    }

    /// The theft a theft spot stands for: the newest there whose battery an enemy (or no one the bot knows) still carries.
    /// Every theft from one container is recorded at the container (`facts.rs`), so a spot can hold several: the newest
    /// alone may be a battery dropped or home again while an older one is still on its way, and the play would end at
    /// its first step on the one its candidate chased.
    fn intercept_theft(&self, at: Vec3) -> Option<&Theft> {
        self.team.stolen.thefts.iter().rev().filter(|t| t.at == at).find(|t| {
            matches!(self.view.batteries.get(t.battery), Some(BatteryState::Carried(carrier))
                if carrier.is_none_or(|p| self.intercept_is_enemy(p)))
        })
    }

    /// The carry the target stands for, while an enemy carries.
    fn intercept_carry(&self, target: TargetRef) -> Option<Carry> {
        if let Some(hunt) = self.hunt() {
            return self.hunt_carry(hunt).filter(|carry| carry.carrier.map(TargetRef::Place) == Some(target));
        }
        match target {
            TargetRef::Place(p) => self.enemy_carries().map(|it| it.carry).find(|carry| carry.carrier == Some(p)),
            TargetRef::Point(at) => {
                let theft = self.intercept_theft(at)?;
                let Some(BatteryState::Carried(carrier)) = self.view.batteries.get(theft.battery) else {
                    return None;
                };
                Some(Carry {
                    item: Carried::Battery(theft.battery),
                    carrier: self.intercept_known_carrier(theft.battery, *carrier).or(theft.thief),
                })
            }
            _ => None,
        }
    }

    /// Where the carrier is as far as the bot knows.
    fn intercept_him(&self, target: TargetRef, carry: &Carry) -> Option<Vec3> {
        let known = carry.carrier.and_then(|p| self.known_place(p));
        match target {
            TargetRef::Point(at) => Some(known.unwrap_or(at)),
            _ => known,
        }
    }

    /// Age of the carrier's known position in milliseconds (`0` when fresh or camping).
    fn intercept_him_age(&self, target: TargetRef, carry: &Carry) -> u32 {
        if self.intercept_camping(carry) {
            return 0;
        }
        if let Some(p) = carry.carrier
            && let Some(track) = self.memory.tracks().iter().find(|t| t.who == p)
        {
            return self.now.saturating_sub(track.time);
        }
        if let TargetRef::Point(at) = target
            && let Some(theft) = self.intercept_theft(at)
        {
            return self.now.saturating_sub(theft.time);
        }
        0
    }

    /// Where he brings it: his side's home; a thief's nobody knows, the home that is not ours.
    fn intercept_home(&self, carry: &Carry) -> Option<Vec3> {
        if let Some(hunt) = self.hunt() {
            return hunt.to;
        }
        match carry.carrier.and_then(|p| self.view.place(p)) {
            Some(him) => self.home_of(him.side),
            None => self.home_of(Side::Team(self.me.side.team()?.other())),
        }
    }

    /// Whether a run at `target` would fail at its first step, as
    /// [`step`] plans it: no meet ahead of him (the earliest lead drawn)
    /// or he is close, and the chase's goal (he) is in his base or a zone.
    fn intercept_fails_at_once(&self, target: TargetRef) -> bool {
        let num = |number| self.num(number);
        let Some(carry) = self.intercept_carry(target) else {
            return false;
        };
        let (Some(him), Some(home)) = (
            self.intercept_him(target, &carry),
            self.intercept_home(&carry),
        ) else {
            return false;
        };
        if self.tactics.fine_goal(him, self.now, self.bot.map_side) {
            return false;
        }
        let age_ms = self.intercept_him_age(target, &carry);
        self.me.feet.distance_xz(him) < num(n::CLOSE_M)
            || self
                .intercept_meet_by(him, home, num(n::LEAD_MIN_S), false, age_ms)
                .is_none()
    }

    /// The battery a (running) intercept's target is about: the one its
    /// carrier carries, or its theft's.
    fn intercept_battery(&self, target: TargetRef) -> Option<usize> {
        match target {
            TargetRef::Place(p) => self
                .view
                .batteries
                .iter()
                .position(|b| *b == BatteryState::Carried(Some(p))),
            TargetRef::Point(at) => self.intercept_theft(at).map(|t| t.battery),
            _ => None,
        }
    }

    /// Whether the bot's running intercept at `target` holds (commitment):
    /// he still carries, a run would not fail at once, he is short of his
    /// container, and he is known fairly: the team's own senses placed
    /// him within `commit_known_s`, or a theft of the battery is recent
    /// (`theft_recent`, the HUD's notice). No cheat counts.
    fn intercept_committed(&self, target: TargetRef, theft_recent: bool) -> bool {
        let num = |number| self.num(number);
        let Some(carry) = self.intercept_carry(target) else {
            return false;
        };
        if self.intercept_fails_at_once(target) {
            return false;
        }
        let (Some(him), Some(home)) = (
            self.intercept_him(target, &carry),
            self.intercept_home(&carry),
        ) else {
            return false;
        };
        if him.distance_xz(home) <= num(n::COMMIT_HOME_M) {
            return false;
        }
        let window = (num(n::COMMIT_KNOWN_S) * 1000.0) as u32;
        let sensed = carry
            .carrier
            .and_then(|p| self.memory.tracks().iter().find(|t| t.who == p))
            .and_then(|t| t.own)
            .is_some_and(|(_, time)| time + window >= self.now);
        sensed || theft_recent
    }

    /// Whether the carrier of `carry` camps deep in his ground (the
    /// numbers `camp_*`): the team's knowledge ([`TeamKnowledge::stays`])
    /// have him still, past `camp_half` of the way from our container to
    /// his.
    fn intercept_camping(&self, carry: &Carry) -> bool {
        let num = |number| self.num(number);
        let Some(who) = carry.carrier else {
            return false;
        };
        let Some(at) = self.team.stays(
            who,
            self.now,
            (num(n::CAMP_S) * 1000.0) as u32,
            num(n::CAMP_M),
        ) else {
            return false;
        };
        let (Some(ours), Some(his)) = (self.home_of(self.me.side), self.intercept_home(carry))
        else {
            return false;
        };
        let (dx, dz) = (his.x - ours.x, his.z - ours.z);
        let length = dx * dx + dz * dz;
        length >= 1.0 && ((at.x - ours.x) * dx + (at.z - ours.z) * dz) / length >= num(n::CAMP_HALF)
    }

    /// A candidate at `target` in the slot `key`, its score times how well the bot can stop him, with the inputs `given` taken as these
    /// values.
    fn intercept_candidate(&self, target: TargetRef, key: u32, reach: f32, given: &[(Input, f32)]) -> Option<Candidate> {
        let mut candidate = self.candidate_given(PlayKind::Intercept, target, Some(key), given)?;
        candidate.score = Score::new(candidate.score.get() * reach);
        (!candidate.score.is_zero()).then_some(candidate)
    }

    /// The top of the bot's weapon's band, metres (play 11's; its weapon 1,
    /// the rifle's where it is not known).
    fn intercept_band_top(&self) -> f32 {
        let kind = self.bot.weapon.unwrap_or(WeaponKind::Rifle);
        self.tuning.aim.combat.band(kind).1
    }

    /// How well the bot can stop the carrier the target stands for, a
    /// factor on its score: `reach_cut` if it gets ahead of him on his way
    /// (the straight way: cheap, for every bot at every commander tick);
    /// behind him, `reach_in_band` within its weapon's band,
    /// `reach_closing` if it gets into its band before he is home,
    /// `reach_late` if not. 1 when it cannot tell.
    fn intercept_reach(&self, target: TargetRef) -> f32 {
        let num = |number| self.num(number);
        let Some(carry) = self.intercept_carry(target) else {
            return 1.0;
        };
        let (Some(him), Some(home)) = (
            self.intercept_him(target, &carry),
            self.intercept_home(&carry),
        ) else {
            return 1.0;
        };
        let age_ms = self.intercept_him_age(target, &carry);
        if self
            .intercept_meet_by(him, home, num(n::LEAD_MIN_S), false, age_ms)
            .is_some()
        {
            return num(n::REACH_CUT);
        }
        self.intercept_reach_behind(him, home, num(n::CARRIER_SPEED))
    }

    /// [`Self::intercept_reach`] of a bot that does not get ahead of him, who walks home at `his_speed`.
    fn intercept_reach_behind(&self, him: Vec3, home: Vec3, his_speed: f32) -> f32 {
        let num = |number| self.num(number);
        let d = self.me.feet.distance_xz(him);
        let top = self.intercept_band_top();
        if d <= top {
            return num(n::REACH_IN_BAND);
        }
        let gain = (num(n::MY_SPEED) - his_speed).max(0.1);
        let his_s = him.distance_xz(home) * num(n::PATH_FACTOR) / his_speed.max(0.1);
        if (d - top) / gain < his_s {
            num(n::REACH_CLOSING)
        } else {
            num(n::REACH_LATE)
        }
    }

    /// The point on his way home the bot reaches `lead_s` before him, the
    /// first from him on (extrapolating forward when his known position is stale by `age_ms`).
    fn intercept_meet(&self, him: Vec3, home: Vec3, lead_s: f32, age_ms: u32) -> Option<Vec3> {
        self.intercept_meet_by(him, home, lead_s, true, age_ms)
    }

    /// [`Self::intercept_meet`], along his route if `routed`, else along
    /// the straight way with the detour factor.
    fn intercept_meet_by(&self, him: Vec3, home: Vec3, lead_s: f32, routed: bool, age_ms: u32) -> Option<Vec3> {
        let num = |number| self.num(number);
        let his_side = self.bot.map_side.and_then(|side| self.enemy_side(side));
        let step = num(n::MEET_STEP_M).max(0.5);
        let his_speed = num(n::CARRIER_SPEED);
        // Extrapolate stale carrier position forward along his way home so defenders cut off
        // the chokepoint ahead of him rather than tail-chasing where he was seconds ago.
        let advance_m = if age_ms > STALE_AGE_MIN_MS {
            (age_ms.min(STALE_AGE_MAX_MS) as f32 / 1000.0) * his_speed
        } else {
            0.0
        };
        // Points along his way from `start_s`: (his remaining metres to it, the point).
        let along = |start_s: f32, length: f32, at: &dyn Fn(f32) -> (f32, Vec3)| -> Vec<(f32, Vec3)> {
            let remaining = length - start_s;
            if remaining <= 0.0 {
                return Vec::new();
            }
            let n = (remaining / step).ceil() as usize;
            (1..=n)
                .map(|i| at((start_s + i as f32 * step).min(length)))
                .collect()
        };
        let route = if routed {
            self.memo.route(self.tactics, him, home, self.now, his_side)
        } else {
            None
        };
        let points = match route {
            Some(route) => {
                along(advance_m, route.length(), &|s| (s - advance_m, route.at(s, RouteHeight::Floor)))
            }
            None => {
                // No route known: the straight way, with a detour factor.
                let length = him.distance_xz(home);
                let factor = num(n::PATH_FACTOR);
                let start_s = advance_m / factor.max(0.1);
                along(start_s, length, &|s| {
                    ((s - start_s) * factor, him + (home - him) * (s / length))
                })
            }
        };
        self.intercept_first(points, his_speed, lead_s)
    }

    /// The first of `points`, each with his metres to it, that the bot reaches `lead_s` before a man at `his_speed`.
    fn intercept_first(&self, points: impl IntoIterator<Item = (f32, Vec3)>, his_speed: f32, lead_s: f32) -> Option<Vec3> {
        let my_speed = self.num(n::MY_SPEED);
        points
            .into_iter()
            .find(|&(his_m, q)| {
                self.path_dist(q) / my_speed + lead_s <= his_m / his_speed
                    && self.tactics.fine_goal(q, self.now, self.bot.map_side)
            })
            .map(|(_, q)| q)
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if let Some(hunt) = cx.hunt() {
        return hunt::candidates(cx, hunt, out);
    }
    if cx.view.objective().home().is_none() || cx.view.objective().carries(cx.me) || !cx.bot_can_offer(PlayKind::Intercept) {
        return;
    }
    let running = match cx.bot.current {
        Some((PlayKind::Intercept, target, _)) => Some(target),
        _ => None,
    };
    let scored = |target: TargetRef, slot: u32, reach: f32| cx.intercept_candidate(target, slot, reach, &[]);
    for EnemyCarry { carry, theft } in cx.enemy_carries() {
        let alarm = cx.view.objective().carrier_alarm(theft.is_some());
        let Carried::Battery(battery) = carry.item else {
            armed::candidates(cx, &carry, alarm, out);
            continue;
        };
        let keys = posts::pair(battery);
        // A camping carrier: no alarm, no commitment, a pair sent.
        let camp_cut = cx.num(n::CAMP_CUT);
        let camp_pair = cx.num(n::CAMP_PAIR) >= 0.5;
        let camping = (camp_cut < 1.0 || camp_pair) && cx.intercept_camping(&carry);
        let cut = if camping { camp_cut } else { 1.0 };
        // Its running intercept of this carry, committed: kept at its
        // target (a theft's spot does not turn into his place and back) in
        // the alarm band, on either of the carry's slots.
        if let Some(target) = running
            && !camping
            && cx.intercept_battery(target) == Some(battery)
            && cx.intercept_committed(target, theft.is_some())
        {
            let reach = cx.intercept_reach(target);
            for slot in keys {
                if let Some(mut candidate) = scored(target, slot, reach) {
                    candidate.rank = Rank::Alarm;
                    out.push(candidate);
                }
            }
            continue;
        }
        // His place if known, else the theft's spot.
        let target = match carry.carrier.filter(|&p| cx.known_place(p).is_some()) {
            Some(p) => TargetRef::Place(p),
            None => match theft {
                Some(theft) => TargetRef::Point(theft.at),
                None => continue,
            },
        };
        if cx.point_of(target).is_none() {
            continue;
        }
        // A chase that fails at its first step (he is in his base, with
        // no meet left on his way) is no candidate: else it is taken and
        // dropped again at once (27 times in the owner's match of
        // 2026-10-16).
        if cx.intercept_fails_at_once(target) {
            continue;
        }
        let reach = cx.intercept_reach(target) * cut;
        if !camping && alarm && reach >= cx.num(n::REACH_CLOSING) {
            for slot in keys {
                if let Some(mut candidate) = scored(target, slot, reach) {
                    candidate.rank = Rank::Alarm;
                    out.push(candidate);
                }
            }
        } else if camping && camp_pair {
            // Two at once, not one after another into his ground.
            for slot in keys {
                out.extend(scored(target, slot, reach));
            }
        } else {
            out.extend(scored(target, keys[0], reach));
        }
    }
}

/// What every step of a run keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    until: u32,
    lead_s: f32,
}

/// A run, by what its man's hands can do: he carries the same thing for as long as it lasts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// He cannot shoot.
    FullHands(FullHands, Run),
    /// He can.
    Armed(armed::State, Run),
    /// He hunts, and knows of no carrier to take a post at.
    Searching(hunt::Search, Run),
}

impl State {
    /// What it did at the stay of the man it goes for, if it is at one.
    pub(super) fn at_stay(&self) -> Option<&AtStay> {
        match self {
            Self::FullHands(..) | Self::Searching(..) => None,
            Self::Armed(doing, _) => doing.at_stay(),
        }
    }
}

/// What the bot does about a man who cannot shoot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FullHands {
    /// To the meet, ahead of him on his way.
    Cut { meet: Vec3, planned: u32 },
    /// At the meet, watching his way.
    Wait { meet: Vec3, planned: u32 },
    /// After him.
    Chase { planned: u32 },
}

pub(super) fn start(target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let num = |number| cx.num(number);
    let give_up = rng.range(num(n::GIVE_UP_MIN_S), num(n::GIVE_UP_MAX_S));
    let run = Run {
        until: cx.now + (give_up * 1000.0) as u32,
        lead_s: rng.range(num(n::LEAD_MIN_S), num(n::LEAD_MAX_S)),
    };
    if cx.hunt().is_some() && matches!(target, TargetRef::Point(_)) {
        State::Searching(hunt::Search::default(), run)
    } else if cx.intercept_carry(target).is_some_and(|carry| !carry.item.hands_full()) {
        State::Armed(armed::State::Sent, run)
    } else {
        // Planned at the first step.
        State::FullHands(FullHands::Chase { planned: 0 }, run)
    }
}

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let (State::FullHands(_, run) | State::Armed(_, run) | State::Searching(_, run)) = *state;
    if let State::Searching(search, _) = state {
        return match cx.hunt() {
            Some(_) if cx.now >= run.until => Step::Failed("he got away"),
            Some(hunt) => hunt::search(search, hunt, cx),
            None => Step::Done("the hunt is over"),
        };
    }
    let Some(carry) = cx.intercept_carry(target) else {
        return Step::Done("he no longer carries it");
    };
    if cx.now >= run.until {
        return Step::Failed("he got away");
    }
    match state {
        State::FullHands(doing, _) => cut_off(doing, run, target, &carry, cx),
        State::Armed(doing, _) => armed::step(doing, run, &carry, cx),
        State::Searching(..) => unreachable!("a search has returned above"),
    }
}

/// Against a man who cannot shoot: to a point of his way ahead of him, else after him.
fn cut_off(doing: &mut FullHands, run: Run, target: TargetRef, carry: &Carry, cx: &Ctx) -> Step {
    let num = |number| cx.num(number);
    let Some(him) = cx.intercept_him(target, carry) else {
        return Step::Failed("lost him");
    };
    let Some(home) = cx.intercept_home(carry) else {
        return Step::Failed("no home of his");
    };
    let age_ms = cx.intercept_him_age(target, carry);
    let replan_ms = (num(n::REPLAN_S) * 1000.0) as u32;
    let me = cx.me.feet;
    let close = me.distance_xz(him) < num(n::CLOSE_M);
    let past = |meet: Vec3| him.distance_xz(home) < meet.distance_xz(home) - num(n::PASSED_M);
    // Planned again: a meet, else the chase.
    let replan = |doing: &mut FullHands| {
        let last = match *doing {
            FullHands::Cut { meet, .. } | FullHands::Wait { meet, .. } => Some(meet),
            FullHands::Chase { .. } => None,
        };
        let planned_meet = cx.intercept_meet(him, home, run.lead_s, age_ms);
        if age_ms > STALE_AGE_MIN_MS {
            log::debug!(
                "intercept: bot {} extrapolates stale carrier ({} ms) -> meet {:?}",
                cx.me.place,
                age_ms,
                planned_meet
            );
        }
        *doing = match planned_meet {
            Some(meet) if !close => FullHands::Cut {
                // Kept if it hardly moved (the meet drifts as the bot
                // nears it).
                meet: last
                    .filter(|last| last.distance_xz(meet) <= num(n::KEEP_M) && !past(*last))
                    .unwrap_or(meet),
                planned: cx.now,
            },
            _ => FullHands::Chase { planned: cx.now },
        };
    };
    match *doing {
        FullHands::Cut { meet, planned } | FullHands::Wait { meet, planned }
            if close || past(meet) || cx.now >= planned + replan_ms =>
        {
            replan(doing);
        }
        FullHands::Chase { planned } if cx.now >= planned + replan_ms => replan(doing),
        _ => {}
    }
    if let FullHands::Cut { meet, planned } = *doing
        && me.distance_xz(meet) <= num(n::MEET_REACH_M)
    {
        *doing = FullHands::Wait { meet, planned };
    }
    match *doing {
        FullHands::Cut { meet, .. } => cut_to(meet, cx),
        FullHands::Wait { meet, .. } => wait_at(meet, him, cx),
        FullHands::Chase { .. } => {
            if !cx.tactics.fine_goal(him, cx.now, cx.bot.map_side) {
                return Step::Failed("he is in his base");
            }
            Step::Continue(Intent::to(him, Pace::Run).within(num(n::CHASE_REACH_M)))
        }
    }
}

/// To `meet`, a point of his way ahead of him.
fn cut_to(meet: Vec3, cx: &Ctx) -> Step {
    Step::Continue(Intent::to(meet, Pace::Run).within(cx.num(n::MEET_REACH_M) * 0.7).looking(Look::Path))
}

/// At `meet`, watching for him.
fn wait_at(meet: Vec3, him: Vec3, cx: &Ctx) -> Step {
    Step::Continue(Intent::to(meet, Pace::Walk).within(cx.num(n::MEET_REACH_M)).crouched().looking(Look::At(him)))
}

#[cfg(test)]
mod tests {
    use super::super::{Go, default_tuning};
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::know::{CheatKind, Source};
    use crate::v026g::bots::team::{Asking, Commit, Assignment, assign};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    const THIEF: Vec3 = Vec3::new(22.0, 0.0, 36.0);
    const THEIR_HOME: Vec3 = Vec3::new(68.0, 0.0, 30.0);

    /// An enemy (place 1) has just taken battery 0 from our container at
    /// (12, 30) and is at (22, 36), known by the thief cheat; the bot at
    /// (34, 0, 31) stands between him and his container.
    fn scene(theft: bool) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
        s.bot(0, 0, Vec3::new(34.0, 0.0, 31.0));
        s.enemy(1, 1, THIEF, Some(Source::Cheat(CheatKind::Thief)));
        s.view.places[1].carried = Carried::Battery(0);
        s.battery(BatteryState::Carried(Some(1)));
        if theft {
            s.team.stolen.thefts.push(Theft {
                battery: 0,
                at: Vec3::new(12.0, 0.0, 30.0),
                time: s.view.clock - 2_000,
                thief: Some(1),
            });
        }
        s
    }

    fn intercepts(s: &Scenario, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&s.cx(place), &mut out);
        out
    }

    #[test]
    fn a_theft_is_an_alarm_for_the_bots_that_can_stop_him_and_any_carrier_an_objective() {
        let s = scene(true);
        let found = intercepts(&s, 0);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found.iter().all(|c| c.rank == Rank::Alarm));
        assert!(found.iter().all(|c| c.target == TargetRef::Place(1)));
        assert_ne!(found[0].slot, found[1].slot);
        // No theft: an objective, one slot.
        let found = intercepts(&scene(false), 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rank, Rank::Objective);
        // Far behind him, near his home (the flanker's band 35 m): it
        // would be in its band only after he is home; no alarm, and its
        // score is cut to the reach.
        let mut s = scene(true);
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 31.0), Some(Source::Seen));
        s.bot(0, 0, Vec3::new(4.0, 0.0, 31.0));
        let late = intercepts(&s, 0);
        assert!(!late.is_empty() && late.iter().all(|c| c.rank == Rank::Objective));
        assert!(
            (s.cx(0).intercept_reach(TargetRef::Place(1)) - 0.5).abs() < 1e-6,
            "{late:#?}"
        );
        // A friend carrying, or a battery lying about: none.
        let mut s = scene(false);
        s.human(1, 0, THIEF);
        assert!(intercepts(&s, 0).is_empty());
        let mut s = scene(false);
        s.view.batteries[0] = BatteryState::Free(THIEF);
        assert!(intercepts(&s, 0).is_empty());
        // Not known and no theft: nothing to go on.
        let mut s = scene(false);
        s.memory = Default::default();
        assert!(intercepts(&s, 0).is_empty());
        // Not known, a theft: the theft's spot.
        let mut s = scene(true);
        s.memory = Default::default();
        let found = intercepts(&s, 0);
        assert!(
            found
                .iter()
                .all(|c| c.target == TargetRef::Point(Vec3::new(12.0, 0.0, 30.0))),
            "{found:#?}"
        );
    }

    /// A carrier in his base (his spawn area, x 75 here) with no meet
    /// left ahead of him: the chase would fail at its first step, so it is
    /// no candidate (it was taken and dropped at once, in bursts); once he
    /// is out, it is one again, and the step chases.
    #[test]
    fn a_carrier_in_his_base_is_no_candidate() {
        let mut s = scene(false);
        s.bot(0, 0, Vec3::new(50.0, 0.0, 31.0));
        s.enemy(1, 1, Vec3::new(72.0, 0.0, 30.0), Some(Source::Seen));
        let cx = s.cx(0);
        assert!(
            !cx.tactics
                .fine_goal(Vec3::new(72.0, 0.0, 30.0), s.view.clock, Some(0))
        );
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Place(1), &cx, &mut rng);
        assert_eq!(
            step(&mut state, TargetRef::Place(1), &cx, &mut rng),
            Step::Failed("he is in his base")
        );
        assert!(intercepts(&s, 0).is_empty());
        s.enemy(1, 1, Vec3::new(45.0, 0.0, 31.0), Some(Source::Seen));
        assert_eq!(intercepts(&s, 0).len(), 1);
    }

    /// Audit #6 (the owner's match 0x4da3b51d: a carrier 8 m from his
    /// container for 4 minutes, 29 lone intercepts, 8 dead): a carrier the
    /// team's senses have had still for 20 s (the thief cheat's places, 7 m
    /// off) past the middle, in his ground, is no alarm and is offered on
    /// both of the carry's slots (a pair; `camp_pair`), his score times
    /// `camp_cut`; one on the move, or still on our side, is as before.
    #[test]
    fn a_carrier_camping_in_his_ground_is_no_alarm_and_gets_a_pair() {
        let offsets = [(7.0f32, 0.0f32), (-5.0, 5.0), (0.0, -7.0), (4.0, 4.0), (-6.0, -3.0)];
        // (the bot, his places over 24 s from `from` to `to`, a theft, the
        // cut, the pair).
        let run = |me: Vec3, from: Vec3, to: Vec3, theft: bool, cut: f32, pair: f32| {
            let mut s = scene(theft);
            s.bot(0, 0, me);
            s.enemy(1, 1, to, Some(Source::Cheat(CheatKind::Thief)));
            let numbers = &mut s
                .tuning
                .plays
                .entry(PlayKind::Intercept)
                .or_insert_with(|| default_tuning(PlayKind::Intercept))
                .numbers;
            numbers.insert(n::CAMP_CUT.name().into(), cut);
            numbers.insert(n::CAMP_PAIR.name().into(), pair);
            for k in 0..9u32 {
                let (dx, dz) = offsets[k as usize % offsets.len()];
                let at = from + (to - from) * (k as f32 / 8.0) + Vec3::new(dx, 0.0, dz);
                let time = s.view.clock - 24_000 + k * 3_000;
                s.team.carrier_at(1, at, 10.0, time, |_| true);
            }
            let found = intercepts(&s, 0);
            assert!(!found.is_empty(), "{found:#?}");
            (found[0].rank, found[0].score.get(), found.len())
        };
        // Within its band of him.
        let me = Vec3::new(30.0, 0.0, 36.0);
        let camper = Vec3::new(50.0, 0.0, 33.0);
        // Both off: the theft's alarm on both slots.
        let (rank, full, n) = run(me, camper, camper, true, 1.0, 0.0);
        assert_eq!((rank, n), (Rank::Alarm, 2));
        // The pair (the default): both slots, no alarm, the score whole.
        assert_eq!(run(me, camper, camper, true, 1.0, 1.0), (Rank::Objective, full, 2));
        // The cut alone: one slot, the score cut.
        let (rank, cut, n) = run(me, camper, camper, true, 0.25, 0.0);
        assert_eq!((rank, n), (Rank::Objective, 1));
        assert!((cut - full * 0.25).abs() < 1e-4, "{cut} {full}");
        // On the move (30 m in 24 s): as before.
        let walking = run(me, Vec3::new(20.0, 0.0, 33.0), camper, true, 0.25, 1.0);
        assert_eq!(walking, (Rank::Alarm, full, 2));
        // Still, on our side of the middle: as before (one slot, no theft).
        let (me, ours) = (Vec3::new(4.0, 0.0, 31.0), Vec3::new(32.0, 0.0, 36.0));
        let near = run(me, ours, ours, false, 1.0, 0.0);
        assert_eq!(near.2, 1);
        assert_eq!(run(me, ours, ours, false, 0.25, 1.0), near);
    }

    #[test]
    fn at_most_two_bots_answer_a_theft() {
        let mut s = scene(true);
        s.bot(2, 0, Vec3::new(30.0, 0.0, 38.0));
        s.bot(3, 0, Vec3::new(40.0, 0.0, 36.0));
        let asking = [0, 2, 3]
            .into_iter()
            .map(|place| Asking {
                place,
                candidates: intercepts(&s, place),
                current: None,
                commit: Commit::Free,
            })
            .collect();
        let out = assign(asking, s.view.clock);
        assert_eq!(out.len(), 2, "{out:?}");
        assert_ne!(out[0].assignment.slot, out[1].assignment.slot);
    }

    /// F3 (the owner's match 0x7298fb57, 706-752 s): a running intercept
    /// is kept, at its target and in the alarm band, while he is known
    /// fairly and short of his container; PairUp at 0.98 (bot 7 at
    /// 709.1 s) does not replace it. A cheat's place, an old sight or his
    /// container near end it.
    #[test]
    fn a_running_intercept_is_kept_while_he_is_known_and_short_of_home() {
        // No theft: a carrier of a battery from the field, seen.
        let mut s = scene(false);
        s.enemy(1, 1, THIEF, Some(Source::Seen));
        assert!(intercepts(&s, 0).iter().all(|c| c.rank == Rank::Objective));
        s.current = Some((
            PlayKind::Intercept,
            TargetRef::Place(1),
            s.view.clock - 5_000,
        ));
        let kept = intercepts(&s, 0);
        assert_eq!(kept.len(), 2, "{kept:#?}");
        assert!(
            kept.iter()
                .all(|c| c.rank == Rank::Alarm && c.target == TargetRef::Place(1))
        );
        let current = Assignment {
            kind: PlayKind::Intercept,
            target: TargetRef::Place(1),
            slot: kept[0].slot,
            score: kept[0].score.get(),
            since: s.view.clock - 5_000,
            reason: "the best play",
        };
        let mut all = kept.clone();
        all.push(Candidate {
            kind: PlayKind::PairUp,
            target: TargetRef::Place(1),
            rank: Rank::Fight,
            score: Score::new(0.98),
            why: Default::default(),
            slot: None,
        });
        let out = assign(
            vec![Asking {
                place: 0,
                candidates: all,
                current: Some(&current),
                commit: Commit::Free,
            }],
            s.view.clock,
        );
        assert_eq!((out[0].assignment.kind, out[0].changed), (PlayKind::Intercept, false));
        // Known by the thief cheat alone: not committed.
        let mut cheat = scene(false);
        cheat.current = s.current;
        assert!(
            intercepts(&cheat, 0)
                .iter()
                .all(|c| c.rank == Rank::Objective)
        );
        // Seen 12 s ago, the cheat's place since: not committed.
        let mut old = scene(false);
        old.memory = Default::default();
        let now = old.view.clock;
        for (time, source) in [
            (now - 12_000, Source::Seen),
            (now, Source::Cheat(CheatKind::Thief)),
        ] {
            old.memory.update(
                &[crate::v026g::bots::know::Percept {
                    who: 1,
                    at: THIEF,
                    error_m: 0.0,
                    time,
                    source,
                    busy: false,
                }],
                time,
                |_| 200,
                3_000,
                20_000,
            );
        }
        old.current = s.current;
        assert!(
            intercepts(&old, 0)
                .iter()
                .all(|c| c.rank == Rank::Objective)
        );
        // By his container: not committed.
        let mut home = scene(false);
        home.enemy(1, 1, Vec3::new(64.0, 0.0, 30.0), Some(Source::Seen));
        home.current = s.current;
        assert!(intercepts(&home, 0).iter().all(|c| c.rank != Rank::Alarm));
    }

    /// Two thefts from one container (both recorded at it): the older battery still on its way, the newer dropped since.
    /// The spot stands for the one still carried, so the run its candidate offers holds at its first step (it ended
    /// there, "he no longer carries it", and was taken again every tick: 352 times in one Timed bench match).
    #[test]
    fn a_thefts_spot_stands_for_the_theft_still_carried() {
        let mut s = scene(true);
        s.memory = Default::default();
        let spot = Vec3::new(12.0, 0.0, 30.0);
        s.battery(BatteryState::Free(Vec3::new(30.0, 0.0, 30.0)));
        s.team.stolen.thefts.push(Theft { battery: 1, at: spot, time: s.view.clock - 500, thief: Some(1) });
        let found = intercepts(&s, 0);
        assert!(!found.is_empty() && found.iter().all(|c| c.target == TargetRef::Point(spot)), "{found:#?}");
        let cx = s.cx(0);
        assert_eq!(cx.intercept_battery(TargetRef::Point(spot)), Some(0));
        assert!(cx.intercept_carry(TargetRef::Point(spot)).is_some());
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Point(spot), &cx, &mut rng);
        assert!(
            !matches!(step(&mut state, TargetRef::Point(spot), &cx, &mut rng), Step::Done("he no longer carries it")),
            "the run ended at its first step"
        );
        // Both home or dropped: the spot stands for nothing.
        s.view.batteries[0] = BatteryState::Free(THIEF);
        assert_eq!(s.cx(0).intercept_battery(TargetRef::Point(spot)), None);
        assert!(intercepts(&s, 0).is_empty());
    }

    /// A run at a theft's spot (the thief not known yet) keeps that target
    /// once he is seen, while the theft is recent: no Point, Place, Point
    /// churn (bot 3 at 693.7-694.8 s).
    #[test]
    fn a_committed_run_at_a_thefts_spot_keeps_its_target() {
        let mut s = scene(true);
        s.memory = Default::default();
        let spot = TargetRef::Point(Vec3::new(12.0, 0.0, 30.0));
        assert!(intercepts(&s, 0).iter().all(|c| c.target == spot));
        s.current = Some((PlayKind::Intercept, spot, s.view.clock - 1_000));
        s.enemy(1, 1, THIEF, Some(Source::Seen));
        let kept = intercepts(&s, 0);
        assert_eq!(kept.len(), 2, "{kept:#?}");
        assert!(
            kept.iter()
                .all(|c| c.target == spot && c.rank == Rank::Alarm)
        );
        // Without the run: his place.
        s.current = None;
        assert!(
            intercepts(&s, 0)
                .iter()
                .all(|c| c.target == TargetRef::Place(1))
        );
    }

    /// The reach by weapon: behind him at 39 m a flanker's Uzi (band top
    /// 35 m) must close in, a support's AK-74U (50 m) has him in its band;
    /// a bot ahead of him on his way cuts him off whatever it carries.
    #[test]
    fn the_reach_reads_the_weapons_band_and_the_cut_off() {
        let mut s = scene(false);
        s.enemy(1, 1, Vec3::new(40.0, 0.0, 31.0), Some(Source::Seen));
        s.bot(0, 0, Vec3::new(1.0, 0.0, 31.0));
        let reach = |s: &Scenario| s.cx(0).intercept_reach(TargetRef::Place(1));
        s.personality = 0;
        assert_eq!(s.tuning.personalities[0].name, "flanker");
        assert!((reach(&s) - 0.8).abs() < 1e-6);
        s.personality = 1;
        assert_eq!(s.tuning.personalities[1].name, "support");
        assert!((reach(&s) - 1.0).abs() < 1e-6);
        // Further back the Uzi would be in band only after he is home.
        s.bot(0, 0, Vec3::new(2.0, 0.0, 31.0));
        s.personality = 0;
        s.enemy(1, 1, Vec3::new(55.0, 0.0, 31.0), Some(Source::Seen));
        assert!((reach(&s) - 0.5).abs() < 1e-6);
        s.personality = 2;
        s.enemy(1, 1, Vec3::new(40.0, 0.0, 31.0), Some(Source::Seen));
        s.bot(0, 0, Vec3::new(52.0, 0.0, 31.0));
        assert!((reach(&s) - 1.0).abs() < 1e-6);
    }

    /// The band follows the weapon the bot holds, not its role's name: a
    /// rusher with an SMG (tiers 9-10 and 13-15) reaches like the SMG, a
    /// rusher with its shotgun like the shotgun.
    #[test]
    fn the_reach_follows_the_weapon_held_not_the_personality() {
        let mut s = scene(false);
        s.enemy(1, 1, Vec3::new(40.0, 0.0, 31.0), Some(Source::Seen));
        s.bot(0, 0, Vec3::new(1.0, 0.0, 31.0));
        let reach = |s: &Scenario| s.cx(0).intercept_reach(TargetRef::Place(1));
        s.personality = 2;
        assert_eq!(s.tuning.personalities[2].name, "rusher");
        s.weapon = Some(WeaponKind::Smg);
        let smg = reach(&s);
        s.personality = 0;
        s.weapon = None;
        assert_eq!(s.tuning.personalities[0].name, "flanker");
        assert!((smg - reach(&s)).abs() < 1e-6, "{smg}");
        s.personality = 2;
        s.weapon = Some(WeaponKind::Shotgun);
        assert!(reach(&s) < smg, "the shotgun's band is shorter");
    }

    #[test]
    fn it_meets_him_ahead_on_his_way_and_watches_him_then_gives_up() {
        let mut s = scene(true);
        let steps = s.run(0, PlayKind::Intercept, TargetRef::Place(1), 300, 300, 4.5);
        let Some(Step::Continue(Intent {
            go: Go::To { at: meet, .. },
            ..
        })) = steps.first()
        else {
            panic!("{:?}", steps.first());
        };
        // Between him and his container.
        assert!(meet.distance_xz(THEIR_HOME) < THIEF.distance_xz(THEIR_HOME));
        assert!(steps.iter().any(|step| matches!(
            step,
            Step::Continue(Intent { crouch: true, look: Look::At(at), .. }) if at.distance_xz(THIEF) < 1.0
        )));
        assert_eq!(steps.last(), Some(&Step::Failed("he got away")));
    }

    #[test]
    fn behind_him_it_chases_and_it_ends_when_he_drops_it() {
        let mut s = scene(true);
        s.bot(0, 0, Vec3::new(18.0, 0.0, 39.0));
        let steps = s.run(0, PlayKind::Intercept, TargetRef::Place(1), 3, 300, 4.5);
        assert!(
            matches!(steps[0], Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at == THIEF),
            "{steps:?}"
        );
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Place(1), &s.cx(0), &mut rng);
        s.view.batteries[0] = BatteryState::Free(THIEF);
        assert_eq!(
            step(&mut state, TargetRef::Place(1), &s.cx(0), &mut rng),
            Step::Done("he no longer carries it")
        );
    }

    #[test]
    fn stale_carrier_age_extrapolates_meet_forward_toward_home() {
        let mut s = scene(true);
        // Defender positioned near the enemy-home chokepoint ahead of the carrier.
        s.bot(0, 0, Vec3::new(54.0, 0.0, 31.0));
        let cx = s.cx(0);
        let fresh_routed = cx
            .intercept_meet(THIEF, THEIR_HOME, 1.0, 0)
            .expect("fresh routed meet");
        let stale_routed = cx
            .intercept_meet(THIEF, THEIR_HOME, 1.0, 4_000)
            .expect("stale routed meet");
        assert!(
            stale_routed.distance_xz(THEIR_HOME) < fresh_routed.distance_xz(THEIR_HOME) - 5.0,
            "stale routed meet {stale_routed:?} should be significantly closer to home than fresh {fresh_routed:?}"
        );
        // Straight-line fallback also shifts forward with stale age and caps at STALE_AGE_MAX_MS.
        let fresh_straight = cx
            .intercept_meet_by(THIEF, THEIR_HOME, 1.0, false, 0)
            .expect("fresh straight meet");
        let stale_straight = cx
            .intercept_meet_by(THIEF, THEIR_HOME, 1.0, false, 4_000)
            .expect("stale straight meet");
        let capped_straight = cx
            .intercept_meet_by(THIEF, THEIR_HOME, 1.0, false, 6_000)
            .expect("capped straight meet");
        let over_cap_straight = cx
            .intercept_meet_by(THIEF, THEIR_HOME, 1.0, false, 20_000)
            .expect("over-cap straight meet");
        assert!(
            stale_straight.distance_xz(THEIR_HOME) < fresh_straight.distance_xz(THEIR_HOME) - 5.0,
            "stale straight meet {stale_straight:?} vs fresh {fresh_straight:?}"
        );
        assert_eq!(capped_straight, over_cap_straight, "extrapolation must cap at STALE_AGE_MAX_MS");
    }

    #[test]
    fn candidates_do_not_trigger_sync_route_while_step_does() {
        // Carrier outside base: candidates leaves tick_routes empty.
        let s = scene(true);
        let found = intercepts(&s, 0);
        assert!(!found.is_empty());
        assert_eq!(s.memo.tick_routes_len(), 0, "candidates must not call Memo::route");

        // Carrier inside his spawn/base (`fine_goal == false`): exercises `intercept_fails_at_once`'s
        // meet check without running `Memo::route`.
        let mut in_base = scene(false);
        in_base.bot(0, 0, Vec3::new(50.0, 0.0, 31.0));
        in_base.enemy(1, 1, Vec3::new(72.0, 0.0, 30.0), Some(Source::Seen));
        in_base.current = Some((PlayKind::Intercept, TargetRef::Place(1), in_base.view.clock - 1_000));
        let _ = intercepts(&in_base, 0);
        assert_eq!(
            in_base.memo.tick_routes_len(),
            0,
            "intercept_fails_at_once inside candidates must stay unrouted"
        );

        // Running intercept::step still uses routed pathing (`routed: true`).
        let cx = s.cx(0);
        let mut rng = Rng::new(1);
        let mut state = start(TargetRef::Place(1), &cx, &mut rng);
        let _ = step(&mut state, TargetRef::Place(1), &cx, &mut rng);
        assert!(s.memo.tick_routes_len() > 0, "step must still use routed Memo::route");
    }
}
