//! What a seen enemy is worth shooting first, beyond how near he is (the fights analysis of the owner's
//! matches, 2026-10-28, R1 and R2), and what the team saw land on him.
//!
//! - **Worth** ([`Worth::of`]): metres of nearness an enemy counts for in `Reflex::choose`. An objective actor
//!   (in the battery modes a carrier: his hands hold the battery and cannot shoot back, `process_quick_slots`
//!   0x2D8DA0) and an enemy acting against the team's objective (a thief of its battery, on its HUD) are asked
//!   of the objective ([`super::objective::ObjectiveMap::carries`], the team's knowledge), never of a mode; a hurt
//!   enemy is one hit from dying. A lone rule's quarry ([`super::objective::ObjectiveMap::quarry`]) is the same kind of actor: his
//!   death takes the win from him. The Cologne steal: a carrier walked past ten bots for 22 s and the first shot at him
//!   came 11 s after the pickup.
//! - **Hurt, as seen** ([`Wounds`]): an estimate from the bullets the team saw land, not a read of an enemy's
//!   pools. A bot that fired at an enemy sees its own bullet hit him (a hit marker, a puff of blood) at once; its
//!   teammates know after a callout's delay (`told_ms`). Each hit takes the weapon's nominal damage
//!   (`bullet_damage` in the game data, a share of a body's pool, before armour and the part hit); a fall, a zone,
//!   bleeding or a teammate human's bullet are never counted. The estimate mends as the game's pools do, after
//!   their 8 s timeout (`body_part::regenerate` 0x32A4B0, PROVEN; `standin_damage.rs`).

use super::objective::Progress;
use super::side::Side;
use super::view::{MatchView, Place};

use super::know::TeamKnowledge;
#[cfg(test)]
use super::tuning::WorthTuning;

/// Fallback body regeneration timeout (ms) and speed (share/s) when `damage::human()` lacks a body part.
const FALLBACK_REGEN_TIMEOUT_MS: u32 = 8_000;
const FALLBACK_BODY_REGEN_PER_S: f32 = 0.03;
const BODY_REGEN_CAP: f32 = 0.5;
/// The hits of a wound kept, at most.
const HITS_KEPT: usize = 32;

/// Body pool's `(regeneration_timeout_ms, regeneration_speed_per_s)` read from the active game data
/// (`survarium::v026g::damage::human().part("body")`), matching live regeneration patches automatically.
fn body_regen_params() -> (u32, f32) {
    survarium::v026g::damage::human()
        .part("body")
        .map_or((FALLBACK_REGEN_TIMEOUT_MS, FALLBACK_BODY_REGEN_PER_S), |part| {
            ((part.regeneration_timeout * 1000.0).round() as u32, part.regeneration_speed)
        })
}

/// What a pool has mended `since_ms` after its last hit, by the game's rule: nothing for `timeout_ms`, then
/// `per_s` a second down to `floor`.
fn mended(missing: f32, since_ms: u32, timeout_ms: u32, per_s: f32, floor: f32) -> f32 {
    let mending_s = since_ms.saturating_sub(timeout_ms) as f32 / 1000.0;
    (missing - per_s * mending_s).max(floor.min(missing))
}

/// One bullet hit on an enemy that a bot of the team saw land: whose bullet, the share of a body's pool the weapon's
/// nominal damage is, and the world's time of the hit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    by: Place,
    share: f32,
    at: u32,
}

/// The hits the team saw land on one enemy in one life.
#[derive(Clone, Debug, PartialEq)]
struct Wound {
    who: Place,
    /// His life (`PlaceView::spawned`): a new life is a whole body.
    life: u32,
    hits: Vec<Hit>,
}

impl Wound {
    /// The hits `asker` knows at `now`: its own at once, a teammate's `told_ms` after it.
    fn known<'a>(&'a self, now: u32, asker: Place, told_ms: u32) -> impl Iterator<Item = &'a Hit> + 'a {
        self.hits
            .iter()
            .filter(move |h| h.by == asker || now >= h.at.saturating_add(told_ms))
    }

    /// How hurt he is at `now` as `asker` knows it, `[0, 1]`: the shares of the hits it knows, each mended as the game
    /// mends a body pool since the hit before it.
    fn hurt(&self, now: u32, asker: Place, told_ms: u32) -> f32 {
        let (timeout_ms, per_s) = body_regen_params();
        let mut missing = 0.0_f32;
        let mut last: Option<u32> = None;
        for h in self.known(now, asker, told_ms) {
            if let Some(last) = last {
                missing = mended(missing, h.at.saturating_sub(last), timeout_ms, per_s, 1.0 - BODY_REGEN_CAP);
            }
            missing = (missing + h.share).min(1.0);
            last = Some(h.at);
        }
        last.map_or(0.0, |last| {
            mended(missing, now.saturating_sub(last), timeout_ms, per_s, 1.0 - BODY_REGEN_CAP).clamp(0.0, 1.0)
        })
    }
}

/// A bot of the team going after a hurt enemy who broke sight.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pusher {
    victim: Place,
    by: Place,
    until: u32,
}

/// What a team saw land on its enemies, and who is going after them.
#[derive(Clone, Debug, Default)]
pub(super) struct Wounds {
    wounds: Vec<Wound>,
    pushers: Vec<Pusher>,
}

impl Wounds {
    /// A bullet hit by `by` on `who` (in his life `life`) at the world's time `at`, taking `share` of a body's pool at
    /// the weapon's nominal damage.
    pub(super) fn landed(&mut self, who: Place, life: u32, share: f32, by: Place, at: u32) {
        let hit = Hit { by, share, at };
        match self.wounds.iter_mut().find(|w| w.who == who) {
            Some(w) if w.life == life => {
                w.hits.push(hit);
                w.hits.sort_by_key(|h| h.at);
                if w.hits.len() > HITS_KEPT {
                    w.hits.remove(0);
                }
            }
            Some(w) => *w = Wound { who, life, hits: vec![hit] },
            None => self.wounds.push(Wound { who, life, hits: vec![hit] }),
        }
    }

    /// How hurt `asker` knows `who` got in his life `life`, `[0, 1]`; 0 if it knows of no hit.
    pub(super) fn hurt(&self, who: Place, life: u32, now: u32, asker: Place, told_ms: u32) -> f32 {
        self.wounds
            .iter()
            .find(|w| w.who == who && w.life == life)
            .map_or(0.0, |w| w.hurt(now, asker, told_ms))
    }

    /// When the last hit on `who` that `asker` knows landed, if it knows one in his life `life`.
    pub(super) fn last_hit(&self, who: Place, life: u32, now: u32, asker: Place, told_ms: u32) -> Option<u32> {
        self.wounds
            .iter()
            .find(|w| w.who == who && w.life == life)
            .and_then(|w| w.known(now, asker, told_ms).map(|h| h.at).max())
    }

    /// A bot of the team goes after `victim` until `until`.
    pub(super) fn push_claim(&mut self, victim: Place, by: Place, until: u32) {
        self.pushers.retain(|p| p.by != by);
        self.pushers.push(Pusher { victim, by, until });
    }

    /// Whether `by` may go after `victim` at `now`: fewer than `max` other bots of the team do.
    pub(super) fn may_push(&self, victim: Place, by: Place, now: u32, max: u8) -> bool {
        self.pushers
            .iter()
            .filter(|p| p.victim == victim && p.by != by && now < p.until)
            .count()
            < usize::from(max)
    }

    /// `by` goes after nobody now (its push ended, or it never began): its claim goes.
    pub(super) fn push_release(&mut self, by: Place) {
        self.pushers.retain(|p| p.by != by);
    }

    /// The enemy at `who` died or left: nothing of him stays.
    pub(super) fn forget(&mut self, who: Place) {
        self.wounds.retain(|w| w.who != who);
        self.pushers.retain(|p| p.victim != who);
    }

    /// Old claims and hits go.
    pub(super) fn forget_old(&mut self, now: u32) {
        self.pushers.retain(|p| now < p.until);
        self.wounds.retain_mut(|w| {
            w.hits.retain(|h| now < h.at.saturating_add(60_000));
            !w.hits.is_empty()
        });
    }
}

/// What a think read from the team about one enemy, for the choices between thinks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Known {
    who: Place,
    /// How hurt the asking bot knows him ([`Wounds::hurt`]), `[0, 1]`.
    hurt: f32,
    /// The rule makes him worth more than a kill: how near he is to winning by it, `[0, 1]`
    /// ([`super::objective::ObjectiveMap::quarry`]).
    quarry: Option<f32>,
}

impl Known {
    /// Every enemy of `mine` as the team's knowledge has him at `now`, for the bot `asker`.
    pub(super) fn of_enemies(
        view: &MatchView,
        team: Option<&TeamKnowledge>,
        (mine, asker): (Side, Place),
        now: u32,
        told_ms: u32,
    ) -> Vec<Self> {
        let objective = view.objective();
        view.enemies_of(mine)
            .filter(|enemy| enemy.alive)
            .map(|enemy| Self {
                who: enemy.place,
                hurt: team.map_or(0.0, |team| {
                    team.enemies.wounds.hurt(enemy.place, enemy.spawned, now, asker, told_ms)
                }),
                quarry: objective.quarry(view, enemy.place).map(Progress::share),
            })
            .collect()
    }
}

/// What the choice of a target reads: the view as of the choice, what the last think knew of the team, and
/// the numbers.
#[derive(Clone, Copy)]
pub(super) struct Worth<'a> {
    pub(super) view: &'a MatchView,
    pub(super) known: &'a [Known],
    /// Worth of a fully hurt enemy, metres (`CombatTuning::wounded_bonus_m`).
    pub(super) hurt_m: f32,
    /// Worth of a quarry about to win, metres (`WorthTuning::quarry_m`).
    pub(super) quarry_m: f32,
}

/// What made the worth of a chosen enemy, the first of these that applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    #[expect(dead_code, reason = "a column of the bench's line, zero since the rule it counted is gone")]
    Threat,
    /// A lone rule's quarry.
    Actor,
    Hurt,
}

impl Why {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Threat => "objective threat (thief of the team's battery)",
            Self::Actor => "objective actor (carrier)",
            Self::Hurt => "hurt as the team saw it",
        }
    }
}

/// [measure] What the worth, the push and the flank glance did in one life of a reflex (the bench's owner
/// counts add the lives up; nothing decides by them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WorthStats {
    /// A target taken (fresh or a switch) that the nearest enemy would not have been, by why.
    pub(super) threat: u32,
    pub(super) actor: u32,
    pub(super) hurt: u32,
    /// ... of them, taken from another target held.
    pub(super) switched: u32,
    /// [FT2] Targets that would have been taken for their worth, passed over for a nearer enemy who has the bot in his
    /// sights, when the one taken has the bot in his sights (`Reflex::choose`; a third enemy taken is only noted).
    pub(super) held_off: u32,
    /// Pushes on a hurt enemy begun, and how each ended: its time ran out, the enemy was the target again,
    /// another enemy became the target.
    pub(super) pushes: u32,
    pub(super) push_expired: u32,
    pub(super) push_seen_again: u32,
    pub(super) push_other_target: u32,
    /// Flank glances at a callout.
    pub(super) glances: u32,
    /// Targets taken (fresh or a switch) with an objective actor in range whom the reach of the weapon left out
    /// (`objective_in_band`).
    pub(super) out_of_reach: u32,
}

impl WorthStats {
    #[cfg(test)]
    pub(super) fn total(&self) -> u32 {
        self.threat + self.actor + self.hurt + self.held_off + self.pushes + self.glances
    }

    pub(super) fn count(&mut self, why: Why, switched: bool) {
        match why {
            Why::Threat => self.threat += 1,
            Why::Actor => self.actor += 1,
            Why::Hurt => self.hurt += 1,
        }
        self.switched += u32::from(switched);
    }

    #[cfg(test)]
    pub(super) fn add(&mut self, other: &Self) {
        self.threat += other.threat;
        self.actor += other.actor;
        self.hurt += other.hurt;
        self.switched += other.switched;
        self.held_off += other.held_off;
        self.pushes += other.pushes;
        self.push_expired += other.push_expired;
        self.push_seen_again += other.push_seen_again;
        self.push_other_target += other.push_other_target;
        self.glances += other.glances;
        self.out_of_reach += other.out_of_reach;
    }
}

impl Worth<'_> {
    /// Why `who` is worth more than his distance: the rule's quarry, or hurt as the team saw him get hurt.
    pub(super) fn why(&self, who: Place) -> Option<Why> {
        let _ = self.view.place(who)?;
        let known = self.known.iter().find(|k| k.who == who)?;
        if self.quarry_worth(known) > 0.0 {
            return Some(Why::Actor);
        }
        (self.hurt_m > 0.0 && known.hurt > 0.0).then_some(Why::Hurt)
    }

    /// Metres `known` counts nearer as the rule's quarry: half of `quarry_m` from the start (he must be stopped, and every player
    /// goes for him), all of it as he is about to win.
    fn quarry_worth(&self, known: &Known) -> f32 {
        known.quarry.map_or(0.0, |near| self.quarry_m * (1.0 + near) / 2.0)
    }

    /// Metres of nearness `who` counts for: his hurt, and the rule's quarry.
    pub(super) fn of(&self, who: Place) -> f32 {
        if self.view.place(who).is_none() {
            return 0.0;
        }
        self.known.iter().find(|k| k.who == who).map_or(0.0, |k| self.hurt_m * k.hurt + self.quarry_worth(k))
    }
}

/// No decision on an enemy the team has not seen or heard within this, ms (the fairness bound, [`super::fairness::UNSEEN_MS`]).
pub(super) const SENSED_WITHIN_MS: u32 = super::fairness::UNSEEN_MS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::view::PlaceView;

    const ME: Place = 0;
    const TOLD: u32 = 400;

    fn hurt(w: &Wounds, now: u32) -> f32 {
        w.hurt(3, 100, now, ME, TOLD)
    }

    #[test]
    fn a_hit_of_ones_own_is_known_at_once_a_mates_after_the_callout() {
        let mut w = Wounds::default();
        w.landed(3, 100, 0.4, ME, 10_000);
        w.landed(3, 100, 0.3, 5, 10_100);
        assert!((hurt(&w, 10_100) - 0.4).abs() < 1e-5, "the mate's hit is not known yet");
        assert!((hurt(&w, 10_500) - 0.7).abs() < 1e-5, "told 400 ms after");
        assert!((w.hurt(3, 100, 10_100, 6, TOLD)).abs() < 1e-5, "a third bot knows only its mate's, after the delay");
        assert!((w.hurt(3, 100, 10_400, 6, TOLD) - 0.4).abs() < 1e-5);
        assert_eq!(w.last_hit(3, 100, 10_100, ME, TOLD), Some(10_000));
        assert_eq!(w.last_hit(3, 100, 10_500, ME, TOLD), Some(10_100));
    }

    #[test]
    fn hurt_stays_for_the_timeout_then_mends_as_a_body_pool_does() {
        let mut w = Wounds::default();
        w.landed(3, 100, 0.9, ME, 10_000);
        assert!((hurt(&w, 10_000) - 0.9).abs() < 1e-5);
        assert!((hurt(&w, 18_000) - 0.9).abs() < 1e-5, "the 8 s timeout");
        assert!((hurt(&w, 20_000) - 0.84).abs() < 1e-4, "0.03 a second after it");
        assert!((hurt(&w, 100_000) - 0.5).abs() < 1e-4, "a body pool mends only to half");
        assert_eq!(w.hurt(3, 101, 10_000, ME, TOLD), 0.0, "another life is a whole body");
        assert_eq!(w.hurt(4, 100, 10_000, ME, TOLD), 0.0, "nothing seen of another");
    }

    #[test]
    fn hits_add_up_on_what_is_left_of_the_last() {
        let mut w = Wounds::default();
        w.landed(3, 100, 0.4, ME, 0);
        w.landed(3, 100, 0.4, ME, 1_000);
        assert!((hurt(&w, 1_000) - 0.8).abs() < 1e-5);
        w.landed(3, 100, 0.5, ME, 2_000);
        assert!((hurt(&w, 2_000) - 1.0).abs() < 1e-5, "capped at the whole pool");
    }

    #[test]
    fn the_push_is_capped_per_enemy_and_released_when_it_ends() {
        let mut w = Wounds::default();
        assert!(w.may_push(7, 1, 0, 2));
        w.push_claim(7, 1, 6_000);
        w.push_claim(7, 2, 6_000);
        assert!(!w.may_push(7, 3, 1_000, 2));
        assert!(w.may_push(7, 1, 1_000, 2), "a claim is its own bot's");
        assert!(w.may_push(8, 3, 1_000, 2), "another enemy");
        assert!(w.may_push(7, 3, 6_000, 2), "claims run out");
        w.push_release(1);
        assert!(w.may_push(7, 3, 1_000, 2), "a push that ended frees its place at once");
    }

    /// A lone rule's quarry counts nearer by half of the number from the start and all of it as he is about to win, over what his
    /// hurt is worth; with the number at 0 he is worth his hurt alone.
    #[test]
    fn a_quarry_is_worth_more_the_nearer_he_is_to_winning() {
        let view = MatchView::for_test(10_000, (0..4).map(|place| PlaceView::for_test(place, Side::Lone(place), mapdata::Vec3::ZERO)).collect());
        let known = |who, hurt, quarry| Known { who, hurt, quarry };
        let known = [known(1, 0.0, Some(0.0)), known(2, 0.5, Some(1.0)), known(3, 0.5, None)];
        let worth = |quarry_m| Worth { view: &view, known: &known, hurt_m: 20.0, quarry_m };
        assert_eq!([1, 2, 3].map(|who| worth(30.0).of(who)), [15.0, 40.0, 10.0]);
        assert_eq!([1, 2, 3].map(|who| worth(30.0).why(who)), [Some(Why::Actor), Some(Why::Actor), Some(Why::Hurt)]);
        assert_eq!([1, 2, 3].map(|who| worth(0.0).of(who)), [0.0, 10.0, 10.0]);
        assert_eq!([1, 2, 3].map(|who| worth(0.0).why(who)), [None, Some(Why::Hurt), Some(Why::Hurt)]);
    }

    #[test]
    fn the_default_numbers_are_valid() {
        assert!(WorthTuning::default().valid());
    }
}
