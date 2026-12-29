//! Its weapon against the enemy's (play 11): the distance band it wants, the hits it took weighed by his weapon, and who outranges
//! it ([`OutrangedFact`]).

use mapdata::Vec3;

use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::know::SeenTrack;
use super::super::rng::Rng;
use super::super::tuning::{AimTuning, CombatTuning};
use super::super::view::{MatchView, Place, PlaceView, SoundKind};
use super::{Reflex, Situation, ThinkView, WeaponKind};
use super::cover::{Cover, Sought};
use super::legs::step_toward;
use super::stats::OutrangedStats;

/// How recently a bot of the team must have seen a target carrying a battery for play 11 to hold ground, ms.
const BAND_CARRIER_SEEN_MS: u32 = 500;

/// Play 11: the distance band to an enemy, metres, by the bot's weapon
/// (`own`) and his (`enemy`): its own weapon's band, then an enemy shotgun
/// kept at `keep_from_shotgun_m` (by any weapon but a shotgun) and an enemy
/// sniper closed on to `close_on_sniper_m`, unless that leaves less than
/// 5 m of band (its own weapon wins). No band without its own weapon's kind.
pub(super) fn preferred_band(
    own: Option<WeaponKind>,
    enemy: Option<WeaponKind>,
    tuning: &CombatTuning,
) -> Option<(f32, f32)> {
    let band = tuning.band(own?);
    let adjusted = match enemy {
        Some(WeaponKind::Shotgun) if own != Some(WeaponKind::Shotgun) => {
            (band.0.max(tuning.keep_from_shotgun_m), band.1)
        }
        Some(kind) if kind.is_snipers() => (band.0, band.1.min(tuning.close_on_sniper_m)),
        _ => band,
    };
    Some(if adjusted.1 - adjusted.0 >= 5.0 {
        adjusted
    } else {
        band
    })
}

/// How long an outranging sniper sighting is remembered after losing sight, ms.
pub(super) const OUTRANGED_MEMORY_MS: u32 = 5_000;

/// [smoke] A sniper that outranges the bot's held weapon (play 11's matchup):
/// who, where he was sensed, whether he was crouched *when sensed* (no live
/// posture read later), and the match clock at that sighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OutrangedBy {
    pub(crate) who: Place,
    pub(crate) at: Vec3,
    pub(crate) crouched: bool,
    pub(crate) seen_at: u32,
}

/// [FT1] The shooter sensed at the bot's last hit ([`Reflex::threats`]: the nearest enemy heard firing or seen at it, the
/// seen target too), and the think of that hit, ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HitBy {
    pub(super) who: Place,
    pub(super) at: u32,
    /// Where it sensed him at the hit.
    pub(super) from: Vec3,
    /// [FT1] How far that was from the bot at the hit, metres (3D): where the hit came from ([`outranged_fact`]'s reach).
    pub(super) at_m: f32,
    /// [FT1] The share of his full shot the hit took ([`EnemyShot::share_of`]): what the bot's pools lost at it over what
    /// his whole shot takes from them at that distance through its armour on the box it met. `None`: his weapon not known.
    pub(super) share: Option<f32>,
}

impl HitBy {
    /// [FT1] The hit the bot goes by after a new one, `new` (made at `now` by [`Reflex::threats`]): a new hit of the same
    /// shooter within [`OUTRANGED_MEMORY_MS`] whose share of his shot is under `min_share` (a graze) does not put itself
    /// over one before that was at least that (a hit that reached), which is kept as it was, its time too. A new hit that
    /// counts takes its place, with its own time. A weapon not known (`share` `None`) counts as a whole shot
    /// ([`outranged_fact`]).
    pub(super) fn kept(before: Option<Self>, new: Option<Self>, now: u32, min_share: f32) -> Option<Self> {
        let counts = |hit: &Self| hit.share.is_none_or(|share| share >= min_share);
        match (before, new) {
            (Some(before), Some(new))
                if new.at == now
                    && before.who == new.who
                    && now.saturating_sub(before.at) <= OUTRANGED_MEMORY_MS
                    && counts(&before)
                    && !counts(&new) =>
            {
                Some(before)
            }
            _ => new,
        }
    }
}

/// [FT2] How a seen enemy has the bot in his sights ([`Reflex::in_his_sights`]): then no enemy farther than him counts
/// nearer for what he is worth ([`Reflex::choose`]). The live matches of 2026-12-04: 127 targets taken for their hurt
/// over a nearer enemy; the bot was dead within 6 s after 26 of the 93 whose nearer one had the bot within 45 degrees
/// of his view (28.0 %), 7 of the 33 others (21.2 %), against 19.2 % for any second a bot fires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sights {
    /// He hit the bot this long ago, ms (within `threat_ms`, the marked shooter's time).
    HitMe { ago_ms: u32 },
    /// The bot lies in his view: his yaw this far off the line from him to the bot, radians.
    Faces { off: f32 },
}

impl std::fmt::Display for Sights {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::HitMe { ago_ms } => write!(f, "hit me {:.1} s ago", ago_ms as f32 / 1_000.0),
            Self::Faces { off } => write!(f, "faces me ({:.0} deg off)", off.to_degrees()),
        }
    }
}

/// [FT2] The shooter sensed at the bot's latest hit and the think of it, ms: every hit with a shooter sensed sets it, a
/// graze too. [`HitBy::kept`] keeps an earlier hit that reached over a graze of the same shooter, with its old time,
/// for the outranged rule; whether he has just hit the bot ([`Reflex::in_his_sights`]) goes by this one. (The concede
/// rule's `Reflex::last_hit` holds where the shooter was, not who he was.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LatestHit {
    pub(super) who: Place,
    pub(super) at: u32,
}

/// [FT2] A target choice the rule changed ([`Reflex::choose`]): the worth's pick it passed over, the nearer enemy with
/// the bot in his sights it passed him over for and how, and how the one taken has the bot in his sights (`None`: he
/// does not; a third enemy nearer than the worth's pick).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldOff {
    pub(super) by_worth: Place,
    pub(super) nearer: (Place, Sights),
    pub(super) taken_sights: Option<Sights>,
}

/// [FT2] How far, radians in `[0, π]`, a man at `him` whose view is `yaw` looks off the line from him to `me`.
pub(super) fn looks_off(yaw: f32, him: Vec3, me: Vec3) -> f32 {
    wrap(yaw - yaw_to(him, me)).abs()
}

/// [FT1] What an enemy beyond the bot's fire range did that shows he reaches it from there: the outranged rule by the fact,
/// not only by the enemy's weapon kind. An enemy beyond the trigger's range with the weapon in hand
/// ([`CombatTuning::fire_range_m`]) who hit the bot lately from past the reach players of its weapon class land hits at
/// ([`CombatTuning::hit_reach_m`]) with a real share of his shot, or who stands on a kill spot of his the team holds with a kill from
/// beyond that range, is not stepped in at (play 11); the bot breaks his sight with no peek back, and a hide from a hit drops
/// its peek. A man who is only far, and has shown nothing, is stepped in at as before. Always on (no switch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum OutrangedFact {
    /// He hit the bot this long ago, ms (the shooter sensed at its hit, within [`OUTRANGED_MEMORY_MS`]), from past
    /// `reach_m`, with a real share of his full shot ([`CombatTuning::outranged_hit_share`]).
    HitMe {
        ago_ms: u32,
        /// The share of his full shot the hit took ([`HitBy::share`]); `None`: his weapon not known.
        share: Option<f32>,
        /// The distance a hit had to come from, metres: the reach players of the bot's weapon class land hits at, or its
        /// trigger's range where that is longer ([`outranged_fact`]).
        reach_m: f32,
    },
    /// He stands on a kill spot of his the team holds ([`super::super::threat::HeldLine`], within [`super::super::threat::MERGE_M`] of
    /// it), whose longest kill was this far, metres.
    KilledFromThere { kill_m: f32 },
}

impl OutrangedFact {
    /// Its index in [`OutrangedStats::by_fact`].
    const fn index(self) -> usize {
        match self {
            Self::HitMe { .. } => 0,
            Self::KilledFromThere { .. } => 1,
        }
    }
}

impl std::fmt::Display for OutrangedFact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::HitMe { ago_ms, share, reach_m } => {
                write!(f, "hit me {:.1} s ago, ", ago_ms as f32 / 1_000.0)?;
                match share {
                    Some(share) => write!(f, "{share:.2} of his shot")?,
                    None => write!(f, "his weapon not known")?,
                }
                write!(f, ", past its reach of {reach_m:.0} m")
            }
            Self::KilledFromThere { kill_m } => write!(f, "killed from there at {kill_m:.0} m"),
        }
    }
}

/// [FT1] The reach players of a weapon class land hits at, metres: the class's p95 of the players' hit runs (trigger runs
/// that hit one enemy, at his distance), MEASURED over the top players' live matches. Source:
/// `srp-026g/docs/notes/player_bots_weapons.md`, the table under "p95, m. Hit runs in brackets", column "hit runs, p95
/// (n)" (a test reads that table and holds these to it): rifles 65 m, SMGs 58, shotguns 49, the automatic marksman rifles
/// 74, the bolt actions 105. The machine guns and the pistols had too few runs for a number: none. The bots' trigger
/// ranges (`CombatTuning::range_floor_*_m`) were set from the same column; #3180 cut the SMGs' to 40 m for the bots' own
/// fire, which leaves what players of the class reach as it was.
pub(crate) fn players_hit_reach_m(class: super::super::guns::WeaponClass) -> Option<f32> {
    use super::super::guns::WeaponClass;
    match class {
        WeaponClass::Rifle => Some(65.0),
        WeaponClass::Smg => Some(58.0),
        WeaponClass::Shotgun => Some(49.0),
        WeaponClass::Marksman => Some(74.0),
        WeaponClass::Bolt => Some(105.0),
        WeaponClass::MachineGun | WeaponClass::Pistol => None,
    }
}

/// [FT1] A break of sight for the outranged rule is begun at most once this often, ms: longer than the hide's longest wait
/// (`still_wait_ms`, 4 s), so a bot that waited out of his sight and goes on is not sent back at once.
const OUTRANGED_AGAIN_MS: u32 = 6_000;

/// [FT1] The longest kill of a held kill spot, metres: its reach is the longest kill plus [`super::super::threat::REACH_PLUS_M`]
/// (`ThreatSpots::died`), at least [`super::super::threat::REACH_FLOOR_M`]; a reach at the floor gives a kill shorter than any
/// weapon's fire range, so it never outranges.
fn longest_kill_m(line: &super::super::threat::HeldLine) -> f32 {
    line.reach_m - super::super::threat::REACH_PLUS_M
}

/// [FT1] A bot's health pools at two thinks, the hit (or hits) between them: what each pool lost, by the body data's names
/// ([`super::super::pools::Pools::by_part`]'s indexes into `survarium::v026g::damage::human`'s parts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PoolsHit {
    pub(super) before: super::super::pools::Pools,
    pub(super) after: super::super::pools::Pools,
}

impl PoolsHit {
    /// The pool named `pool` (its value before, its loss); `None`: not a pool the bot keeps.
    fn pool(&self, pool: &str) -> Option<(f32, f32)> {
        let parts = &survarium::v026g::damage::human().parts;
        let index = parts.iter().position(|part| part.name == pool)?;
        let value = |pools: &super::super::pools::Pools| pools.by_part().iter().find(|(i, _)| *i == index).map(|&(_, v)| v);
        let (before, after) = (value(&self.before)?, value(&self.after)?);
        Some((before, (before - after).max(0.0)))
    }

    /// What `pool` lost (0 for one the bot does not keep).
    fn lost(&self, pool: &str) -> f32 {
        self.pool(pool).map_or(0.0, |(_, lost)| lost)
    }

    /// Whether a hit on a box that feeds `pool` shows there: the pool lost, or it was empty already (a broken limb, which a
    /// hit takes nothing more from).
    fn shows(&self, pool: &str) -> bool {
        self.pool(pool).is_some_and(|(before, lost)| lost > 0.0 || before <= super::super::pools::LIMB_BROKEN)
    }
}

/// [FT1] An enemy's weapon in hands and the ammunition it fires, from the game data: what his shots carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EnemyShot {
    pub(super) weapon: &'static survarium::v026g::weapons::WeaponParams,
    pub(super) ammo: &'static survarium::v026g::damage::AmmoParams,
}

impl EnemyShot {
    /// The weapon in kit slot `slot` of kit `kit` of `profile`, with the ammunition of the slot after it (the weapon's first
    /// ammo slot: 8 for 7, 11 for 10) when it fits the weapon. `None`: no weapon there, no ammunition of it, or items the
    /// data does not know.
    pub(crate) fn of_profile(
        profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
        kit: usize,
        slot: usize,
    ) -> Option<Self> {
        let kit = profile.kits.get(kit)?;
        let item = |slot: usize| {
            let (index, _) = (*kit.slots.get(slot)?)?;
            profile.items.get(usize::from(index)).map(|item| item.dict_id)
        };
        let (weapon, ammo) = (item(slot)?, item(slot + 1)?);
        if !survarium::v026g::dictionary::Dictionary::shared().compatible(weapon, ammo) {
            return None;
        }
        Some(Self {
            weapon: survarium::v026g::weapons::weapon(weapon)?,
            ammo: survarium::v026g::damage::ammo().iter().find(|a| a.dict_id == ammo)?,
        })
    }

    /// By their `items_dict` names (the bench's kits).
    #[cfg(test)]
    pub(crate) fn named(weapon: &str, ammo: &str) -> Option<Self> {
        Some(Self {
            weapon: survarium::v026g::weapons::weapon_named(weapon)?,
            ammo: survarium::v026g::damage::ammo_named(ammo)?,
        })
    }

    /// What his whole shot (every pellet of it), `d` m off, hands a hit box whose `ranged` armour is `armor`: the game's
    /// rule (`survarium::v026g::damage`): the bullet's damage after its fall over `d`
    /// ([`survarium::v026g::damage::bullet_at`]), after the box's armour against its piercing
    /// ([`survarium::v026g::damage::after_armour`]), times the pellets. Each pool the box feeds takes this times its
    /// coefficient (`bdb_coeff`).
    pub(super) fn full_on(&self, d: f32, armor: f32) -> f32 {
        use survarium::v026g::damage;
        let bullet = damage::bullet_at(self.weapon, self.ammo, d);
        damage::after_armour(bullet.damage, bullet.arp, armor) * self.ammo.buck_shot.max(1) as f32
    }

    /// The share of his whole shot, `d` m off, that a hit took from the bot's pools (`hit`), its `ranged` armour on a box
    /// being `armour(box)`. Each hit box of the body data the hit shows on (its own pool, one that not every box feeds,
    /// lost or was empty: the torso's body pool, the head's, a leg's, a hand's) weighs it: the most any pool it feeds lost
    /// over that pool's part of his whole shot on the box (the coefficient times [`Self::full_on`] through the box's
    /// armour). The pain, which every box feeds, holds what an own pool emptied before the shot ended (a leg's 0.5) and
    /// sums a blast's pellets on other boxes; its coefficient is the largest of the boxes that share the box's own pool
    /// (a hip's 0.9, not its foot's 0.8: the boxes of one pool are not told apart). For the same reason its whole shot on
    /// a box is the most of those boxes' (the least armour of them: trousers armour the hips, not the feet). So it never
    /// weighs a hit above its share. The share is the most of the boxes'; 0 when no box shows the hit.
    pub(super) fn share_of(&self, d: f32, hit: &PoolsHit, armour: &dyn Fn(&str) -> f32) -> f32 {
        use survarium::v026g::damage::BodyPart;
        fn fed(part: &BodyPart) -> impl Iterator<Item = &(String, f32)> {
            part.feeds.iter().filter(|(_, c)| *c > 0.0)
        }
        let body = survarium::v026g::damage::human();
        let boxes = || body.parts.iter().filter(|part| part.hit_box);
        let shared = |pool: &str| boxes().all(|part| fed(part).any(|(p, _)| p == pool));
        let own = |part: &BodyPart, pool: &str| fed(part).any(|(p, _)| p == pool && !shared(p));
        // The coefficient into `pool` that weighs a hit on `part`: into its own pool, its own; into a shared one, the most
        // of the boxes that feed one of its own pools.
        let coefficient = |part: &BodyPart, pool: &str, c: f32| {
            if !shared(pool) {
                return c;
            }
            boxes()
                .filter(|other| fed(part).any(|(p, _)| own(other, p)))
                .flat_map(|other| fed(other).filter(|(p, _)| p == pool).map(|&(_, k)| k))
                .fold(c, f32::max)
        };
        // The boxes that share an own pool with `part` (itself among them): which of them was hit is not told apart.
        let group = |part: &BodyPart| boxes().filter(|other| fed(part).any(|(p, _)| own(other, p))).collect::<Vec<_>>();
        boxes()
            .filter(|part| fed(part).any(|(pool, _)| !shared(pool) && hit.shows(pool)))
            .filter_map(|part| {
                let full = group(part).iter().map(|other| self.full_on(d, armour(&other.name))).fold(0.0, f32::max);
                (full > 0.0).then(|| {
                    fed(part).map(|(pool, c)| hit.lost(pool) / (coefficient(part, pool, *c) * full)).fold(0.0, f32::max)
                })
            })
            .fold(0.0, f32::max)
    }
}

/// [FT1] Whether the enemy `who`, sensed at `him` `d` m off, outranges the bot by a fact: he is beyond `fire_range_m` (the
/// trigger's range with the weapon in hand, not the after-hit ceiling, which lasts `hit_shot_ms` only), and either he hit
/// it within [`OUTRANGED_MEMORY_MS`] (`hit_by`, at `now`) with at least `min_share` of his full shot (his weapon not
/// known: the hit counts) from beyond `hit_reach_m` too (where the hit came from, [`HitBy::at_m`]: the reach players of the bot's weapon class land hits at,
/// [`players_hit_reach_m`], or the trigger's range where that is longer: a player of its class answers a hit from within
/// it, he is not outranged), or he stands on a kill spot of his the team holds (`held`) whose longest kill was beyond the
/// trigger's range too. The hit comes first: it is the bot's own sense. A man who is only far is not one: he has shown
/// nothing; nor is one whose hit from there took a small share of his shot (a pellet or two of a blast).
pub(super) fn outranged_fact(
    (who, him, d): (Place, Vec3, f32),
    (fire_range_m, hit_reach_m): (f32, f32),
    (hit_by, min_share): (Option<HitBy>, f32),
    held: &[super::super::threat::HeldLine],
    now: u32,
) -> Option<OutrangedFact> {
    if d <= fire_range_m {
        return None;
    }
    if let Some(hit) = hit_by.filter(|h| {
        h.at_m > hit_reach_m
            && h.who == who
            && now.saturating_sub(h.at) <= OUTRANGED_MEMORY_MS
            && h.share.is_none_or(|share| share >= min_share)
    }) {
        return Some(OutrangedFact::HitMe { ago_ms: now.saturating_sub(hit.at), share: hit.share, reach_m: hit_reach_m });
    }
    held.iter()
        .filter(|line| line.shooter == who && line.kills > 0 && line.at.distance_xz(him) <= super::super::threat::MERGE_M)
        .map(longest_kill_m)
        .filter(|&kill_m| kill_m > fire_range_m)
        .max_by(f32::total_cmp)
        .map(|kill_m| OutrangedFact::KilledFromThere { kill_m })
}

impl Reflex {
    /// Nothing to fire: weapon 1 has no round in it nor to load, and no
    /// pistol with one (the kit's ammo lasts the match: dry until a spawn
    /// with another kit).
    /// [threat.concede, item 15] Its last hit from a shooter it sensed: where he was, where it stood, when (none in a new life:
    /// the reflex is new each life).
    pub(crate) fn last_hit(&self) -> Option<super::super::concede::Hit> {
        self.hits.last_hit
    }

    /// Whether the bot's last hit came from `who` no longer than `within_ms` ago, as the bot judges it ([`LatestHit`]: the nearest
    /// enemy it sensed firing then, who may be another than the one who hit).
    pub(crate) fn hit_by(&self, who: Place, now: u32, within_ms: u32) -> bool {
        self.hits.latest_hit.is_some_and(|hit| hit.who == who && now.saturating_sub(hit.at) <= within_ms)
    }

    /// [smoke] The sniper that outranges it, retained for [`OUTRANGED_MEMORY_MS`] with sensed posture.
    pub(crate) fn outranged_by(&self) -> Option<OutrangedBy> {
        self.outrange.outranged_by
    }

    /// After a hit at `now` ([`Self::threats`] set `hit_by` to its shooter, or left the one before if it sensed
    /// none): [FT2] the shooter sensed at it is the latest hit's ([`LatestHit`]), a graze too; [FT1] the hit the
    /// outranged rule goes by is [`HitBy::kept`] from `before`. Returns the new hit as `threats` made it.
    pub(super) fn keep_hit(&mut self, before: Option<HitBy>, now: u32, min_share: f32) -> Option<HitBy> {
        let new = self.hits.hit_by;
        if let Some(hit) = new.filter(|hit| hit.at == now) {
            self.hits.latest_hit = Some(LatestHit { who: hit.who, at: hit.at });
        }
        self.hits.hit_by = HitBy::kept(before, new, now, min_share);
        new
    }

    /// [FT2] Whether the seen enemy `t` has the bot in his sights: he hit it within `threat_ms` (the marked
    /// shooter's time; his latest hit, [`Self::latest_hit`], a graze too), or the bot lies in his view: his yaw in the
    /// world (as a player sees which way a man looks) within `threat_off_deg` (half the sense's view) of the line from
    /// him to the bot.
    pub(super) fn in_his_sights(
        &self,
        me: &PlaceView,
        view: Option<&MatchView>,
        t: &SeenTrack,
        now: u32,
        c: &CombatTuning,
    ) -> Option<Sights> {
        // A dead man has nobody in his sights, whatever his last hit.
        let him = view.and_then(|v| v.place(t.who()));
        if him.is_some_and(|him| !him.alive) {
            return None;
        }
        if let Some(hit) = self.hits.latest_hit.filter(|h| h.who == t.who() && now.saturating_sub(h.at) <= c.threat_ms) {
            return Some(Sights::HitMe { ago_ms: now.saturating_sub(hit.at) });
        }
        let him = him?;
        let off = looks_off(him.yaw, t.at(), me.feet);
        (off <= c.threat_off_deg.to_radians()).then_some(Sights::Faces { off })
    }

    /// [FT1] The share of his full shot the hit felt at `now` took ([`HitBy::share`]): `felt`, what its pools lost since the
    /// last think (one shot's pellets land together; the losses of the whole gap, so another hit in it, a zone's or another
    /// shooter's, only adds), weighed on the box it shows on against what his whole shot takes there at the distance it
    /// sensed him at (3D), through its own armour on that box ([`EnemyShot::share_of`], [`Situation::armour`]). His weapon
    /// not known: none.
    ///
    /// [FT1, measure] A hit from beyond `range_m` (the trigger's range with the weapon in hand; returned true) is counted by his weapon kind
    /// ([`OutrangedStats::hits`]): weighed, counted (`min_share`), counted by the body pool alone, counted with two or
    /// more of his shots heard since the last think (`since`); and noted with what each pool lost. Nothing decides by them.
    pub(super) fn weigh_hit(
        &mut self,
        sit: &Situation,
        felt: &PoolsHit,
        (since, (range_m, reach_m), min_share): (Option<u32>, (f32, f32), f32),
        now: u32,
    ) -> bool {
        let Some(hit) = self.hits.hit_by.as_mut().filter(|hit| hit.at == now) else {
            return false;
        };
        let Some(shot) = sit.shots.get(hit.who).copied().flatten() else {
            return false;
        };
        let d = hit.at_m;
        let share = shot.share_of(d, felt, sit.armour);
        hit.share = Some(share);
        if d <= range_m {
            return false;
        }
        let who = hit.who;
        let (before, after) = (felt.before, felt.after);
        let by_body = shot.share_of(d, &PoolsHit { before, after: super::super::pools::Pools { body: after.body, ..before } }, sit.armour);
        let shots = sit
            .view
            .sounds
            .iter()
            .filter(|s| s.kind == SoundKind::Shot && s.from == who && s.time <= now && since.is_none_or(|t| s.time > t))
            .count();
        let kind = sit.weapons.get(who).copied().flatten();
        let lost = |b: f32, a: f32| (b - a).max(0.0);
        let took = [
            lost(before.body, after.body),
            lost(before.head, after.head),
            lost(before.legs[0], after.legs[0]) + lost(before.legs[1], after.legs[1]),
            lost(before.hands[0], after.hands[0]) + lost(before.hands[1], after.hands[1]),
            lost(before.pain, after.pain),
        ];
        let counted = share >= min_share;
        let row = &mut self.outrange.outranged_stats.hits[OutrangedStats::kind_index(kind)];
        row[0] += 1;
        row[1] += u32::from(counted);
        row[2] += u32::from(counted && by_body >= min_share);
        row[3] += u32::from(counted && shots >= 2);
        if counted {
            let milli = |v: f32| (v * 1_000.0).round() as u32;
            let sum = &mut self.outrange.outranged_stats.hits_took_milli[OutrangedStats::kind_index(kind)];
            sum[0] += milli(took[4]);
            sum[1] += milli(took[0]);
        }
        let kind = kind.map_or_else(|| "weapon not known".to_owned(), |kind| format!("{kind:?}"));
        self.worth.worth_notes.push(format!(
            "hit by player {who} ({kind}, {d:.0} m, its range {range_m:.0} m, its reach {reach_m:.0} m): {share:.2} of his shot ({by_body:.2} by the body \
             pool alone), his shots heard since its last think {shots}; lost body {:.2} head {:.2} legs {:.2} hands {:.2} pain {:.2}",
            took[0], took[1], took[2], took[3], took[4]
        ));
        true
    }

    /// Play 11: the band against the target, and a step into it. Outranged (a seen sniper beyond the band, by his kind; or
    /// [FT1] any enemy beyond its fire range who has shown he reaches it from there, [`OutrangedFact`]): no step in at him,
    /// and by the fact out of his sight ([`Self::outranged_cover`]).
    pub(super) fn matchup(&mut self, look: ThinkView<'_, '_>, aim: &AimTuning, rng: &mut Rng) {
        let ThinkView { me, sit, memory, now } = look;
        let c = &aim.combat;
        self.outrange.band = None;
        self.outrange.range_step = None;
        // Retain `outranged_by` for `OUTRANGED_MEMORY_MS` so anti-sniper smoke
        // still remembers the sniper after ducking behind cover; expire on timeout,
        // kill-feed death, or when holding a sniper rifle ourselves.
        let own = if self.hands().pistol_out {
            Some(WeaponKind::Pistol)
        } else {
            sit.weapon
        };
        if own.is_some_and(WeaponKind::is_snipers) {
            self.outrange.outranged_by = None;
        } else if let Some(prev) = self.outrange.outranged_by {
            let expired = sit.view.clock.saturating_sub(prev.seen_at) > OUTRANGED_MEMORY_MS;
            let dead = super::super::smoke::died_since(
                &sit.view.deaths,
                prev.who,
                prev.seen_at,
                OUTRANGED_MEMORY_MS,
            );
            if expired || dead {
                self.outrange.outranged_by = None;
            }
        }
        let Some(track) = self
            .engage.target
            .and_then(|target| memory.seen(target, now, sit.view.clock))
        else {
            return;
        };
        let enemy = sit.weapons.get(track.who()).copied().flatten();
        let Some(band) = preferred_band(own, enemy, c) else {
            return;
        };
        self.outrange.band = Some(band);
        // Dry: no step at him.
        if self.dry() {
            return;
        }
        let d = track.at().distance_xz(me.feet);
        let short = own.filter(|own| !own.is_snipers());
        // Outranged by a sniper: no step in at him.
        let by_kind = short.is_some_and(|own| enemy.is_some_and(WeaponKind::is_snipers) && d > c.band(own).1 + c.band_slack_m);
        // [FT1] Outranged by what he did: beyond the trigger's range with the weapon in hand, he hit it lately or kills from
        // the spot he stands on from beyond that range. A bot with a sniper's weapon is never outranged (as by the kind).
        let fact = short
            .is_some()
            .then(|| {
                let held = sit.team.map_or(&[][..], |team| &team.orders.threat.held[..]);
                let range_m = c.fire_range_m(self.held_gun(), self.target_ceiling_m(aim));
                let reach_m = c.hit_reach_m(self.held_gun(), range_m);
                outranged_fact((track.who(), track.at(), d), (range_m, reach_m), (self.hits.hit_by, c.outranged_hit_share), held, now)
            })
            .flatten();
        if by_kind || fact.is_some() {
            let him = sit.view.place(track.who());
            if by_kind {
                let facing = him.is_some_and(|him| {
                    wrap(him.yaw - yaw_to(track.at(), me.feet)).abs() <= c.outranged_aimed_deg.to_radians()
                });
                self.outrange.outranged_stats.sightings += 1;
                self.outrange.outranged_stats.facing += u32::from(facing);
                self.outrange.outranged_stats.exposed += u32::from(!matches!(self.maneuver.cover, Cover::Hiding { .. }));
            }
            if let Some(fact) = fact {
                self.outranged_cover(look, (track.who(), enemy, d, fact), c, rng);
            }
            // Capture the posture while currently seen (no live posture read later).
            let crouched = him.is_some_and(PlaceView::crouched);
            self.outrange.outranged_by = Some(OutrangedBy {
                who: track.who(),
                at: track.at(),
                crouched,
                seen_at: sit.view.clock,
            });
            return;
        }
        // Who brings the mode's item home with a gun in his hands takes no step for its band: each man he sees beyond it would draw him off
        // his way, and in a fight on the way there is always one.
        if sit.view.objective().keeps_way(me) && !me.carried.hands_full() {
            return;
        }
        // A carrier cannot shoot: no step back from him. What he carries is what the team saw of him.
        let carrier = sit.team.is_some_and(|team| team.seen_carrying(track.who(), now, BAND_CARRIER_SEEN_MS));
        let along = if d < band.0 - c.band_slack_m {
            (!carrier).then_some(-c.band_step_m)
        } else if d > band.1 + c.band_slack_m {
            Some(c.band_step_m)
        } else {
            None
        };
        let fine = |at: &Vec3| sit.tactics.is_some_and(|tactics| tactics.fine_goal(*at, now, sit.side));
        let step = along.map(|m| step_toward(me.feet, track.at(), m));
        self.outrange.range_step = step.filter(fine);
    }

    /// [FT1] Outranged by `who` (his weapon kind as the match knows it, `d` m off) by `fact`: out of his sight, with no peek
    /// back (a peek would see him from where its trigger is shut). A hide under way (a hit's, play 7) keeps its wait and
    /// drops its peek. None is begun while it hides, within [`OUTRANGED_AGAIN_MS`] of the last one begun (the wait out of
    /// his sight is the hide's; then the play goes on), or while it acts on the objective (it keeps its way, as play 7's
    /// hide from a hit marker does). Counted ([`OutrangedStats`]); a note when a peek is dropped and when a hide is begun or
    /// found no spot.
    fn outranged_cover(
        &mut self,
        look: ThinkView<'_, '_>,
        (who, kind, d, fact): (Place, Option<WeaponKind>, f32, OutrangedFact),
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        let ThinkView { me, sit, now, .. } = look;
        self.outrange.outranged_stats.by_fact[fact.index()] += 1;
        self.outrange.outranged_stats.by_kind[OutrangedStats::kind_index(kind)] += 1;
        let kind = kind.map_or_else(|| "weapon not known".to_owned(), |kind| format!("{kind:?}"));
        let said = |what: &str| format!("outranged by player {who} ({kind}, {d:.0} m, {fact}): {what}");
        match self.maneuver.cover {
            Cover::Hiding { at, enemy, started, arrived, wait_ms, repeek: true } => {
                self.maneuver.cover = Cover::Hiding { at, enemy, started, arrived, wait_ms, repeek: false };
                self.outrange.outranged_stats.peeks_dropped += 1;
                self.worth.worth_notes.push(said("its hide waits, no peek back"));
                return;
            }
            Cover::Hiding { .. } => return,
            Cover::Open | Cover::Peeking { .. } => {}
        }
        if now < self.outrange.next_outranged {
            return;
        }
        if sit.view.objective().keeps_way(me) {
            self.outrange.outranged_stats.task_kept += 1;
            return;
        }
        self.outrange.next_outranged = now + OUTRANGED_AGAIN_MS;
        match self.break_sight(look, false, false, c.hide_m, c, rng) {
            Sought::Began => {
                self.outrange.outranged_stats.hides += 1;
                self.worth.worth_notes.push(said("out of his sight"));
            }
            why => {
                self.outrange.outranged_stats.no_hide += 1;
                self.worth.worth_notes.push(said(&format!("stays, no hide ({why:?})")));
            }
        }
    }
}
