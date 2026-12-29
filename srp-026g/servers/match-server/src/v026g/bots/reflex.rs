//! The combat reflex: a bot's second track (`player_bots_research.md` B1
//! point 2, Left 4 Dead's "Main" and "Legs"). The play decides where to be
//! and why; the reflex, at every think, picks a target, aims and fires,
//! turns to a sound, and may take the legs for a moment to survive or to
//! punish (research B1: it "may override movement to survive").
//!
//! The fairness rules hold by type: the reflex aims and fires only at a
//! `know::SeenTrack`, so never at what no sense gave, and never before the
//! noticing delay (but for its own last target, noticed already and back in
//! sight a moment after he was lost: `CombatTuning::reacquire_keep`); the
//! first shot waits a reaction delay more
//! (`AimTuning::reaction_ms`). Its aim is a human's: it starts off by
//! `AimTuning::error_deg` × 3 and settles toward its error over `settle_s`,
//! wanders slowly about the target as it tracks him (`wander_deg`); the
//! error never goes to 0 (a floor drawn every tick: no perfect recoil or
//! spread). Play 23 changes only the numbers that are aim or reaction
//! (`error_deg`, `wander_deg`, `settle_s`, `notice`, `reaction_ms`),
//! through `skill`, and the pull against the kick
//! (`CombatTuning::recoil_pull_low` to `recoil_pull`); every other number of
//! [`CombatTuning`] is the same at every skill.
//!
//! How it fires and stands, from the best players of the recorded matches
//! (`player_bots_behaviour.md` §5, `player_bots_weapons.md`): each weapon
//! by its kind, read from its config ([`super::guns::Handling`],
//! [`FireTuning`]): an automatic weapon in bursts whose length falls with
//! the distance (a rifle held to 35 m and mostly tapped past 60 m, a
//! submachine gun longer), a marksman rifle, pistol or semi-automatic
//! shotgun pressed at its cycle and later at range, a bolt action pressed
//! once, then the bolt and the sights brought back on him, never held;
//! down the sights at a seen target (always from 10 m on, always with a
//! bolt action); standing to aim it steps side to side, and a hit turns the
//! step (for some targets only with a bolt or a marksman rifle, a bolt
//! action still for its shot); crouched for some targets, by kind.
//!
//! The kick: every weapon's shots lift the view itself, and the bullet
//! with it ([`super::recoil`], as the client does it). The reflex keeps
//! its weapon's kick ([`Reflex::weapon_tick`], [`Reflex::sent`]): the view
//! it aims from is the base pitch and the kick, and while it aims at a
//! target its turn takes back the rise the kick will give the view that
//! tick (`recoil_pull`), as a player pulls the mouse down; the skill's
//! error and wander stay on top.
//!
//! What it does besides aiming and firing (`player_bots_behaviour.md` §3):
//! - **play 5, punish a reload:** an enemy seen within `punish_m` or heard
//!   within `punish_heard_m` reloading or switching weapons during a duel:
//!   the legs go at him for `punish_ms`;
//! - **play 6, turn to a sound:** a shot heard, nothing seen: look there;
//!   a step or a reload heard near from outside the view: a glance there
//!   ([`CombatTuning::glance_heard_m`]); a teammate's callout near
//!   (off by default, [`CombatTuning::glance_told_m`]);
//! - **hit by a shooter it did not sense** (off by default): the HUD's hit
//!   marker gives the direction (no distance, no shooter): it takes cover
//!   from that direction, looks there a moment and calls it out to its
//!   team ([`CombatTuning::hit_bearing`]);
//! - **outranged:** a short weapon against a seen sniper beyond its band
//!   does not step in at him; [FT1] nor at any enemy beyond its fire range
//!   who has shown he reaches it from there (he hit it lately from past the
//!   reach players of its weapon class land hits at, with a real share of
//!   his shot, or kills from the spot he stands on from beyond its range):
//!   from him it breaks sight and waits, with no peek back ([`OutrangedFact`]);
//! - **play 7, break sight and re-peek:** hit while in a duel: to a spot
//!   near by hidden from the enemy, wait 1-2 s, come back at a spot that
//!   sees him from another angle, never the one it last fought from;
//! - **play 10's other half:** between seen targets, a wounded one counts
//!   nearer (`wounded_bonus_m`);
//! - **worth ([`super::worth`]):** a seen carrier (his hands hold the battery), above all a thief of the
//!   team's battery, counts nearer still and takes the target from a plainer one at once; a wounded one is
//!   read from what the team saw land (every pool, pain included, mended as the game mends), not from his
//!   true body pool;
//! - **finish the hurt:** a bot that fired at a hurt enemy who broke sight within 30 m goes on his last
//!   place for a few seconds, two bots at most ([`Reflex::finish`]);
//! - **flank glance:** holding a target, a teammate's callout of an enemy outside the view is looked at
//!   for a moment ([`Reflex::flank_glance`]);
//! - **play 11, weapon matchup:** the distance band its weapon wants
//!   against the enemy's ([`preferred_band`]), stepped into while it duels;
//! - **play 19, spot:** a newly noticed enemy is spotted (bit 28, key down
//!   once, 3 s apart: the stock game's cooldown, kept as the bots' own
//!   pace since client patch 38 has none) once it is in the crosshair;
//! - **play 20, grenade before the peek:** rarely, at an enemy last seen
//!   holding an angle or at a place an enemy was sensed staying at, with
//!   grenades left (two a life), the grenade key held until the throw. The
//!   throw is the client's (`arc.rs`): aimed so that it comes down at the
//!   place, traced on the bullet mesh before the press and again at it, and
//!   not made where it lands in the thrower's own blast or a teammate's;
//!   the look is held, and the legs stand, until the grenade has left the
//!   hand;
//! - **play 21, trade (its reflex half):** the partner died within
//!   `trade_ms`: look at that spot, aiming down the sights.

mod aim;
mod at_mark;
mod cover;
mod fire;
mod gates;
mod grenade;
mod grenade_arc;
mod gun;
mod leash;
mod legs;
mod matchup;
mod smoke;
mod state;
mod stats;
mod tables;
mod target;

use mapdata::Vec3;
use survarium::v026g::weapons::{Optic, WeaponParams};

use crate::v026g::drive::key;
use super::aim_settle;
use super::guns::{
    Arms, Gun, Handling, MG_CATEGORY, PISTOL_CATEGORY, RIFLE_CATEGORY, SHOTGUN_CATEGORY, SMG_CATEGORY, SNIPER_CATEGORY,
    WeaponClass,
};
use super::know::{Memory, TeamKnowledge};
use super::pitch::Pitch;
use super::recoil::{Cadence, Recoil};
use super::rng::Rng;
use super::signals::{TacticsSkill, mix};
use super::tactics::Tactics;
use super::tuning::AimTuning;
use super::view::{MatchView, Place, PlaceView};
use super::worth::Known;
use aim::{SightsFrom, hip_cone_fits, off_by, zoom_error_factor};
use cover::{Cover, ReloadCover};
use fire::{FRIEND_NOTE_MS, SPRAY_FIRING_MS, blocked_gate, presses_more, ray_stops};
use matchup::PoolsHit;
use state::{
    ReflexAim, ReflexBrokenHands, ReflexBurst, ReflexCoverReload, ReflexEngage, ReflexFootwork, ReflexGating,
    ReflexGrenade, ReflexGun, ReflexHeal, ReflexHit, ReflexLook, ReflexManeuver, ReflexMirror, ReflexMoment, ReflexNote,
    ReflexOutrange, ReflexProtection, ReflexShot, ReflexSightsUp, ReflexSmoke, ReflexSpotting, ReflexSuppress,
    ReflexThrough, ReflexWait, ReflexWorth,
};

pub(super) use aim::{ClientGate, FireAim, Lapse, SIGHTS_CORNERS, SightsUp, SightsUpWindow, SightsYield, bearing_rate, lead};
#[cfg(test)]
pub(super) use cover::{HealNote, HealWhy};
#[cfg(any(test, feature = "client-test"))]
pub(super) use gates::Gates;
pub(super) use gates::{LOST_MS, gate};
#[cfg(test)]
pub(super) use gun::{ReloadNote, ReloadWhy};
pub(super) use leash::Leashed;
pub(super) use legs::{Legs, LegsWhy};
pub(crate) use matchup::{EnemyShot, OutrangedBy, players_hit_reach_m};
pub(super) use smoke::PincerEnd;
#[cfg(test)]
pub(super) use stats::{StrafeStats, ThroughStats, hit_marks};
pub(super) use stats::{BurstStats, EmptyReloads, GrenadeStats, OutrangedStats};
#[cfg(test)]
pub(super) use tables::{HeldGroups, HeldPoint};
pub(super) use tables::{BurstPause, BurstRow, HUMAN_SMOKE_HOLD_MS, HoldDraw, HumanBursts, WaitRow};
#[cfg(test)]
pub(super) use aim::sights_up_counts;
#[cfg(test)]
pub(super) use stats::burst_rays;

/// A weapon's kind as the matchup (play 11) reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum WeaponKind {
    Pistol,
    Smg,
    Shotgun,
    Rifle,
    Sniper,
    /// A gun of the snipers' classes with iron sights: a sniper's in all but the band, which is the rifles'. A
    /// [`Self::Sniper`] to who does not go by the sights ([`Self::read`]).
    IronSniper,
}

impl WeaponKind {
    /// A server bot's weapon 1 by its role (`survarium::v026g::loadouts::
    /// BotRole::name`): the Uzi, the AK-74U, the TOZ-34, the Mosin.
    pub(crate) fn of_role(role: &str) -> Option<Self> {
        Some(match role {
            "flanker" => Self::Smg,
            "support" => Self::Rifle,
            "rusher" => Self::Shotgun,
            "camper" => Self::Sniper,
            _ => return None,
        })
    }

    /// A weapon item's kind from its dictionary category and its
    /// `item_params` kind (`wpn_*`): category 13 is the sniper category
    /// and 14 the shotguns' (`loadouts.rs` tests); else by the kind (an
    /// SVD is `wpn_aslt` in the sniper category, so the category goes
    /// first). A kind this code does not know (a patch's new `wpn_*`
    /// type) takes its category's: [`Self::of_category`], so a new weapon
    /// has a band and is not one without a kind.
    pub(crate) fn of_item(kind: &str, category: u8) -> Option<Self> {
        Self::by_type(kind, category).or_else(|| Self::of_category(category))
    }

    /// The kind by the category and the `wpn_*` types this code knows; none
    /// for a type it does not.
    fn by_type(kind: &str, category: u8) -> Option<Self> {
        Some(match (category, kind) {
            (SNIPER_CATEGORY, _) => Self::Sniper,
            (SHOTGUN_CATEGORY, _) => Self::Shotgun,
            (_, "wpn_dbrl" | "wpn_stgn" | "wpn_asgn") => Self::Shotgun,
            (_, "wpn_bolt") => Self::Sniper,
            (_, "wpn_smg") => Self::Smg,
            (_, "wpn_pstl" | "wpn_rvlr" | "wpn_apst") => Self::Pistol,
            (_, "wpn_aslt") => Self::Rifle,
            _ => return None,
        })
    }

    /// The kind of a weapon of class `class`: the matchup's five kinds. A
    /// machine gun takes the rifles' band; the marksman and bolt classes the
    /// snipers'.
    pub(crate) fn of_class(class: WeaponClass) -> Self {
        match class {
            WeaponClass::Pistol => Self::Pistol,
            WeaponClass::Smg => Self::Smg,
            WeaponClass::Shotgun => Self::Shotgun,
            WeaponClass::Rifle | WeaponClass::MachineGun => Self::Rifle,
            WeaponClass::Marksman | WeaponClass::Bolt => Self::Sniper,
        }
    }

    /// The kind of a weapon of class `class` with the sights `optic`.
    fn of_sights(class: WeaponClass, optic: Optic) -> Self {
        match (Self::of_class(class), optic) {
            (Self::Sniper, Optic::Iron { .. }) => Self::IronSniper,
            (kind, _) => kind,
        }
    }

    /// The kind of `gun`, one a bot is armed with.
    pub(crate) fn of_gun(gun: &Gun) -> Self {
        Self::of_sights(gun.class, gun.optic)
    }

    /// The kind of `weapon`, as the game data has it.
    pub(crate) fn of_weapon(weapon: &WeaponParams) -> Self {
        Self::of_sights(WeaponClass::of(weapon), weapon.optic)
    }

    /// This kind to who goes by the sights, or without `by_sights` by the class alone. A bot's own gun ([`super::Bot::weapon`]) and
    /// the others' ([`super::Bots::set_weapon`]) are both read here, so the same gun is the same in every hand.
    pub(crate) fn read(self, by_sights: bool) -> Self {
        match self {
            Self::IronSniper if !by_sights => Self::Sniper,
            kind => kind,
        }
    }

    /// Whether it is a gun of the snipers' classes, whatever its sights.
    pub(crate) fn is_snipers(self) -> bool {
        matches!(self, Self::Sniper | Self::IronSniper)
    }

    /// The kind of this weapon came from its category, because its type is
    /// none this code knows ([`Self::of_item`]'s fallback): 0 of the 83 weapons
    /// of the live data. The count of these is the fallback's activity.
    pub(crate) fn by_fallback(kind: &str, category: u8) -> bool {
        Self::by_type(kind, category).is_none() && Self::of_category(category).is_some()
    }

    /// The kind a weapon of the dictionary category `category` has when
    /// its `wpn_*` type is none this code knows: the kind most of the
    /// category's weapons have (the 83 weapons of the live data: 8 rifles,
    /// 13 snipers, 14 shotguns, 15 SMGs, 16 machine guns taking a rifle's
    /// band, 17 pistols). `None` for a category that holds no weapons.
    pub(super) fn of_category(category: u8) -> Option<Self> {
        Some(match category {
            RIFLE_CATEGORY | MG_CATEGORY => Self::Rifle,
            SNIPER_CATEGORY => Self::Sniper,
            SHOTGUN_CATEGORY => Self::Shotgun,
            SMG_CATEGORY => Self::Smg,
            PISTOL_CATEGORY => Self::Pistol,
            _ => return None,
        })
    }
}

/// How the world reported hits on this bot to [`Reflex`]: either filtered by
/// `[Gap 14]` [`super::hit_kind::HitKind`] (enemy combat hits only, excluding
/// zone/anomaly/fall/bleed damage), or unfiltered (unit tests or worlds with
/// no statistics, where a drop in `me.health` counts as a hit).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum HitSource {
    /// No `HitKind` reading is available: fall back to raw `me.health` drops.
    #[default]
    HealthFallback,
    /// `[Gap 14]` `HitKind` read enemy `received_damage`: only a new enemy hit
    /// in the current life counts as a combat hit.
    EnemyOnly { enemy_hit_ms: Option<u32> },
}

/// Strictly fair match-tempo cues passed from the team commander/HUD to the combat reflex.
/// Defaults to neutral/zero so existing reflex behaviour and unit tests stay unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CombatTempo {
    /// True while this bot is actively executing a `Push::Commit` or `TdmStrike::Commit`.
    pub(super) in_push_commit: bool,
    /// True while a living teammate is fighting the same target (via team `fighting` callouts).
    pub(super) mate_fighting_same: bool,
    /// True while the current target is a `HeldLine` shooter in a post-frag flush window.
    pub(super) target_flushed: bool,
    /// True while the current target has an active fair [`super::know::VulnerableCue`].
    pub(super) target_vulnerable: bool,
    /// Enemy player pinned by this bot while teammates flank/push (O(1) role cue for `suppress_edge`).
    pub(super) pinning_target: Option<Place>,
    /// `MatchSignals::behind_late()` in `[0.0, 1.0]`.
    pub(super) behind_late: f32,
}

/// What the reflex reads at a think besides the bot and its memory.
#[derive(Clone, Copy)]
pub(super) struct Situation<'a> {
    pub(super) view: &'a MatchView,
    /// The map's spots (play 7); none before the map is ready.
    pub(super) tactics: Option<&'a Tactics>,
    /// The team's danger spots (play 21).
    pub(super) team: Option<&'a TeamKnowledge>,
    /// The bot's map side (spots off their spawn area).
    pub(super) side: Option<i32>,
    /// Its trade partner (play 21).
    pub(super) partner: Option<Place>,
    /// Its own weapon 1's kind (play 11).
    pub(super) weapon: Option<WeaponKind>,
    /// Every place's weapon 1 kind, by place, where known (play 11).
    pub(super) weapons: &'a [Option<WeaponKind>],
    /// [FT1] Every place's weapon in hands and its ammunition, by place, where known ([`EnemyShot`]): what share of his
    /// full shot a hit took.
    pub(super) shots: &'a [Option<EnemyShot>],
    /// [FT1] The bot's own health pools from its last world, where known; none: the body pool alone (`PlaceView::health`).
    pub(super) pools: Option<super::pools::Pools>,
    /// [FT1] The bot's own `ranged` armour on a hit box, by the box's name (its kit in use's worn items).
    pub(super) armour: &'a dyn Fn(&str) -> f32,
    /// What the bot's danger tests of cover go by (`Tuning::cover.rule()`): the hide spot is out of the enemy's
    /// fire, not only out of his sight.
    pub(super) cover: Option<super::tuning::CoverRule>,
    /// `[Gap 14]` Combat-hit telemetry source for `hit` / `hit_at`.
    pub(super) hit_source: HitSource,
    /// Fair match-tempo cues (push commit, paired duel, behind-late urgency).
    pub(super) tempo: CombatTempo,
    /// [Research] The unit's stands a capturer's play leashed it to (`plays::Leash`, `leash.rs`); none for every other play.
    pub(super) leashed: Option<Leashed<'a>>,
    /// The bot's skill as its tactics read it (`Bot::tactics_skill`): the grenade's roll ([`Reflex::grenade_roll`]).
    pub(super) tactics_skill: TacticsSkill,
}

/// What a think looks at: the bot, its situation (the match view, the team's claims), its memory of the enemies, the time.
#[derive(Clone, Copy)]
struct ThinkView<'a, 'b> {
    me: &'a PlaceView,
    sit: &'a Situation<'b>,
    memory: &'a Memory,
    now: u32,
}

/// What a tick looks at: the bot, the match, its memory of the enemies, the time.
#[derive(Clone, Copy)]
struct TickView<'a> {
    me: &'a PlaceView,
    view: &'a MatchView,
    memory: &'a Memory,
    now: u32,
}

/// No armour on any box ([`Situation::of`]).
#[cfg(test)]
fn no_armour(_: &str) -> f32 {
    0.0
}

impl<'a> Situation<'a> {
    /// The view alone: no map, no team, no weapons.
    #[cfg(test)]
    pub(super) fn of(view: &'a MatchView) -> Self {
        Self {
            view,
            tactics: None,
            team: None,
            side: None,
            partner: None,
            weapon: None,
            weapons: &[],
            shots: &[],
            pools: None,
            armour: &no_armour,
            cover: None,
            hit_source: HitSource::HealthFallback,
            tempo: CombatTempo::default(),
            leashed: None,
            tactics_skill: super::signals::LifeSkill::even(0.5).tactics,
        }
    }
}

/// [A324 measure] The kind of the reflex's last override on this thread (a bot's reflex tick runs just before its drive's): read by
/// the trap habit's count of looks called away (`traps::called`). Decisions are not touched.
#[cfg(test)]
pub(super) mod last_look {
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Kind {
        /// No look, no legs, no fire hold.
        None,
        /// A glance (`Override::glance`: a heard shot, a callout's place, a heard enemy, a threat not made by a hit).
        Glance,
        /// A look with the sights up (`key::AIM`: the partner's death spot, a heard or told enemy in the pre-aim range, the aim
        /// carried after a lost target).
        Aimed,
        /// Another look (where the last target was last seen, a fire through).
        Look,
        /// Legs or a fire hold, no look.
        LegsOrFire,
    }

    thread_local! {
        static LAST: Cell<Kind> = const { Cell::new(Kind::None) };
    }

    pub(super) fn set(over: &super::Override) {
        let kind = match over.look_at {
            Some(_) if over.glance => Kind::Glance,
            Some(_) if over.keys & super::key::AIM != 0 => Kind::Aimed,
            Some(_) => Kind::Look,
            None if over.legs.is_some() || over.fire => Kind::LegsOrFire,
            None => Kind::None,
        };
        LAST.with(|c| c.set(kind));
    }

    pub(crate) fn get() -> Kind {
        LAST.with(|c| c.get())
    }
}

impl Override {
    /// For a man who never leaves his post: the reflex's turn, aim and fire stay his own, and nothing of it walks him, steps
    /// him aside, has him jump or says how he stands there.
    pub(super) fn on_his_post(self) -> Self {
        Self { legs: None, strafe: 0, keys: self.keys & !super::key::JUMP, ..self }
    }
}

/// What the reflex wants of the motor this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Override {
    /// Look at this point (the aim, with its error), instead of the play's
    /// look.
    pub(super) look_at: Option<Vec3>,
    /// The yaw and pitch error added to the aim, radians.
    pub(super) error: (f32, f32),
    /// Added to the tick's pitch turn as it is: the predicted rise of the
    /// view by the kick taken back (`recoil_pull`), radians.
    pub(super) pull: f32,
    /// Hold fire this tick.
    pub(super) fire: bool,
    /// The turn's time constant while aiming, seconds.
    pub(super) turn_time_s: Option<f32>,
    /// Keys the reflex presses or holds this tick, OR'd into the decision:
    /// `SPOT` for one tick, `GRENADE` each tick until the throw starts,
    /// `AIM` while it watches a partner's death spot.
    pub(super) keys: u32,
    /// The legs instead of the play's (`None`: the play's).
    pub(super) legs: Option<Legs>,
    /// Play 11: the distance band to the target it prefers, metres (a hint
    /// for the plays; the reflex steps into it itself with `legs`).
    pub(super) band_m: Option<(f32, f32)>,
    /// The side step (`key::LEFT` or `key::RIGHT`, or 0) the legs take
    /// while the bot stands to aim at a seen target; the caller presses it
    /// only where the ground that side is clear.
    pub(super) strafe: u32,
    /// `strafe` is the step away from a teammate in the line of fire
    /// (`friend.away`), not the reflex's own run: the caller never turns it
    /// to the other side (that would step into him).
    pub(super) strafe_away: bool,
    /// `look_at` is a glance at a heard shot (play 6, or a threat not
    /// made by a hit), not an aim: the caller keeps the play's look when
    /// the play uses something or carries (a glance there broke the use
    /// and slowed the carrier: the bench lost a third of its deliveries
    /// once play 6 ran again).
    pub(super) glance: bool,
    /// The look's turn rate, yaw and pitch, radians a second, while it aims
    /// at a seen target (`turn_feed`): the motor's turn follows it.
    pub(super) track: Option<(f32, f32)>,
    /// [A393, `traps.look_over_heard`] `look_at` is the sights-up aim at an enemy only heard or told of: his track's place and
    /// when it was sensed.
    pub(super) heard_aim: Option<(Vec3, u32)>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Reflex {
    /// Whom it fights: the target, when it took or lost him, when an enemy was last seen.
    engage: ReflexEngage,
    /// What the enemies it knows of are worth shooting first.
    worth: ReflexWorth,
    /// The enemies it does not shoot at: who cannot be hurt now, and whom it is not to wake.
    protection: ReflexProtection,
    /// The aim at the target: its error and wander, the sights, the parts of him that show.
    aim: ReflexAim,
    /// The bursts: how long it fires and pauses, and their counts and records.
    bursts: ReflexBurst,
    /// The trigger: the press under way, the shots counted, whom they went at and whom it held fire for.
    shots: ReflexShot,
    /// The short bursts at the edge an enemy was last seen at (`suppress_edge`).
    suppress: ReflexSuppress,
    /// The fire through cover.
    through: ReflexThrough,
    /// Where it looks besides its target: sounds, threats, callouts, watched angles.
    looks: ReflexLook,
    /// [A393] The sights up at a heard or told enemy.
    sights_up: ReflexSightsUp,
    /// The smokes: the throw under way, what this life threw, the aim at a target lost behind one.
    smoke: ReflexSmoke,
    /// The holds it stands at: for a cloud, at a pincer's stage.
    waits: ReflexWait,
    /// The matchup of its weapon with the enemy's: who outranges it, and the band it fights in.
    outrange: ReflexOutrange,
    /// The hits it took and its health.
    hits: ReflexHit,
    /// What its legs do in the duel: the push on a hurt or busy enemy, the hide and the peek.
    maneuver: ReflexManeuver,
    /// Its body while it fires: the side step and the crouch, the sprint and the jump it last sent.
    footwork: ReflexFootwork,
    /// The enemies it calls out with the spot key.
    spotting: ReflexSpotting,
    /// The fragmentation grenades: the throw under way, the rolls, the orders and the claims.
    grenades: ReflexGrenade,
    /// The heal habit.
    pub(super) heal: ReflexHeal,
    /// What it carries and the gun ledger: its rounds, the reload or switch under way, the worlds laid against it.
    gun: ReflexGun,
    /// [reload in cover] Where it reloads.
    cover_reload: ReflexCoverReload,
    /// [Gap 7] Its hands' wounds and what they keep back.
    broken_hands: ReflexBrokenHands,
    /// [recoil] The mirror of the client's weapon: the kick and the shots it counts.
    mirror: ReflexMirror,
    /// [measure] The fire gates and their notes.
    pub(super) gating: ReflexGating,
    /// Its notes for the traces.
    pub(super) notes: ReflexNote,
    /// The life and the tick it is at, and what it was told of the match then.
    moment: ReflexMoment,
}

impl Reflex {
    /// A reflex for a bot carrying `arms` (`None`: [`Arms::fallback`]).
    pub(super) fn armed(arms: Option<&'static Arms>) -> Self {
        static BORN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        Self {
            gun: ReflexGun { arms, ..ReflexGun::default() },
            grenades: ReflexGrenade {
                grenade_stats: GrenadeStats {
                    born: BORN.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                    ..GrenadeStats::default()
                },
                ..ReflexGrenade::default()
            },
            ..Self::default()
        }
    }

    /// A reflex for a bot carrying `arms` with `carried` rounds of weapon
    /// 1 left in its kit.
    pub(super) fn armed_carrying(arms: Option<&'static Arms>, carried: u32) -> Self {
        let armed = Self::armed(arms);
        Self { gun: ReflexGun { carried: Some(carried), ..armed.gun }, ..armed }
    }

    pub(super) fn arms(&self) -> Option<&'static Arms> {
        self.gun.arms
    }

    #[cfg(test)]
    pub(super) fn tempo(&self) -> CombatTempo {
        self.moment.tempo
    }

    /// [A393] The debug lines since the last think (the think logs them at debug level with the bot's place).
    pub(super) fn take_debug_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes.debug_notes)
    }

    /// At a think, with the view alone: the target and the turn to a sound
    /// (the first form; [`Self::think_with`] does everything).
    #[cfg(test)]
    pub(super) fn think(
        &mut self,
        me: &PlaceView,
        memory: &Memory,
        now: u32,
        aim: &AimTuning,
        skill: f32,
        rng: &mut Rng,
    ) {
        self.new_life(me);
        self.choose(me, None, None, None, memory, now, aim, skill, rng);
    }

    /// At a think: the target, and plays 5, 7, 11, 19, 20 and 21. `skill` is the aim's and the
    /// reactions' (`Bot::skill`); the grenade's roll goes by the tactics' ([`Situation::tactics_skill`]).
    #[allow(clippy::too_many_arguments, reason = "the reflex's entry: inside, a think's inputs go as one `ThinkView`")]
    pub(super) fn think_with(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        aim: &AimTuning,
        skill: f32,
        rng: &mut Rng,
    ) {
        let c = &aim.combat;
        let look = ThinkView { me, sit, memory, now };
        self.new_life(me);
        self.moment.tempo = sit.tempo;
        let health_drop = self
            .hits.health
            .is_some_and(|before| me.health <= before - c.hit_drop);
        // [FT1] What this think's hits took from its pools (one shot's pellets land together).
        let pools = sit.pools.unwrap_or(super::pools::Pools::of_body(me.health));
        let (since, before) = self.hits.pools.replace((now, pools)).map_or((None, pools), |(at, before)| (Some(at), before));
        let felt = PoolsHit { before, after: pools };
        self.hits.health = Some(me.health);
        let hit = match sit.hit_source {
            HitSource::EnemyOnly { enemy_hit_ms } => {
                let fresh = enemy_hit_ms.filter(|&at| {
                    at >= me.spawned && self.hits.seen_enemy_hit_at.is_none_or(|prev| at > prev)
                });
                if let Some(at) = fresh {
                    self.hits.seen_enemy_hit_at = Some(at);
                    true
                } else {
                    if health_drop {
                        log::trace!(
                            "reflex: ignoring non-enemy health drop at {now} ms (enemy_hit_ms={enemy_hit_ms:?}, seen={:?})",
                            self.hits.seen_enemy_hit_at
                        );
                    }
                    false
                }
            }
            _ => health_drop,
        };
        if hit {
            self.hits.hit_at = Some(now);
        }
        self.worth.known = Known::of_enemies(sit.view, sit.team, (me.side, me.place), now, c.worth.told_ms);
        self.through.cover_rule = sit.cover;
        let hit_before = self.hits.hit_by;
        self.threats(me, sit.view, memory, now, hit, c);
        if hit {
            let range_m = c.fire_range_m(self.held_gun(), self.target_ceiling_m(aim));
            let reach_m = c.hit_reach_m(self.held_gun(), range_m);
            let beyond = self.weigh_hit(sit, &felt, (since, (range_m, reach_m), c.outranged_hit_share), now);
            let new = self.keep_hit(hit_before, now, c.outranged_hit_share);
            if let Some(new) = new.filter(|_| beyond && self.hits.hit_by != new) {
                let kind = sit.weapons.get(new.who).copied().flatten();
                self.outrange.outranged_stats.hits[OutrangedStats::kind_index(kind)][4] += 1;
            }
        }
        self.choose(me, Some(sit.view), sit.tactics, sit.team, memory, now, aim, skill, rng);
        self.glances(look, c);
        if self.engage.target.is_some() || hit {
            self.maneuver.duel_until = now + c.duel_ms;
        }
        self.trade_watch(sit, now, c);
        self.watch_enemies(sit.view, memory, now, c);
        // Dry (nothing to fire): no push at an enemy's reload; nor on a leash.
        if !self.dry() && sit.leashed.is_none() {
            self.punish(look, c, rng);
        }
        if !memory.all_seen(now, sit.view.clock).is_empty() {
            self.engage.last_seen = now;
        }
        if sit.leashed.is_none() {
            self.finish(look, c);
        }
        if let Some(push) = self.maneuver.push
            && sit.tactics.is_some_and(|t| !t.fine_goal(push.toward, now, sit.side))
        {
            log::trace!("reflex: cancelling {:?} push — target no longer fine_goal", push.why);
            self.maneuver.push = None;
        }
        if hit {
            // Shot at: the side step turns the other way at once.
            if self.engage.target.is_some() {
                self.step_aside(now, c, rng);
            }
            self.break_sight(look, true, true, c.hide_m, c, rng);
        }
        if let Some((wish, at)) = self.heal.heal_walk.take() {
            self.heal_cover(wish, at, look, c, rng);
        }
        // The magazine out with a target seen: out of sight to reload, else
        // reload where it stands. (Out of ammo too, it takes the pistol
        // where it stands: [`Self::reload`].)
        let empty = self.hands().held().needs_reload();
        if empty && self.engage.target.is_some() && !self.cover_reload.reload_here {
            self.break_sight(look, false, true, c.hide_m, c, rng);
            self.cover_reload.reload_here = !matches!(self.maneuver.cover, Cover::Hiding { .. });
        }
        self.reload_in_cover(look, c, rng);
        self.cover_steps(me, sit, now, c, rng);
        self.matchup(look, aim, rng);
        self.grenade_roll(look, aim, rng);
        if let Some(leashed) = sit.leashed {
            self.keep_on_leash(leashed);
        }
    }

    /// [bench] The mirror's kick after the last tick's turn, before its shots, and the shots it counted ([`Self::sent`]).
    #[cfg(test)]
    pub(super) fn seen(&self) -> (f32, u8) {
        self.mirror.seen
    }

    /// The kick of the weapon in hand: another weapon taken (the pistol)
    /// starts with none (0x2E2C21). The model is the held item's, so a weapon
    /// with no kick of its own keeps its stand-in kick between ticks (A224:
    /// rebuilt at every tick, it never pulled against the kick).
    fn in_hand(&mut self) {
        let gun = self.hands().held().gun;
        if self.mirror.recoil.held() != gun.item {
            self.mirror.recoil = Recoil::in_hand(gun.item);
            self.mirror.cadence = Cadence::default();
            self.mirror.ready_at = 0.0;
        }
        // [A307] The kit's recoil modifier on each shot's kick.
        self.mirror.recoil.scaled(gun.recoil_scale);
    }

    /// Scales aim error and wander angles for this bot (`None` defaults to `1.0`).
    pub(super) fn set_aim_spread(&mut self, spread: super::tuning::Positive) {
        self.aim.spread = Some(spread);
    }

    /// Enables brief hit-induced panic bloom on aim spread (mission enemies only; PvP and companions keep `false`).
    pub(super) fn set_panic_bloom(&mut self, panic_bloom: bool) {
        self.aim.panic_bloom = panic_bloom;
    }

    /// Aim spread including a brief first-shot panic bloom (`1.45x` for 1.2 s after taking a hit) for mission enemies
    /// only (`self.aim.panic_bloom == true`; PvP bots and companions keep `false` and stay bit-for-bit untouched).
    pub(super) fn aim_spread_at(&self, now: u32) -> f32 {
        let base = self.aim.spread.map_or(1.0, super::tuning::Positive::get);
        if !self.aim.panic_bloom {
            return base;
        }
        let panicked = |t: Option<u32>| t.is_some_and(|at| now >= at && now.saturating_sub(at) <= 1_200);
        if panicked(self.hits.hit_at) || panicked(self.hits.bullet_hit_at) {
            base * 1.45
        } else {
            base
        }
    }

    /// A new life: the per-life counts start again; what it carries stays,
    /// and the rounds its kit has left.
    fn new_life(&mut self, me: &PlaceView) {
        if self.moment.life != Some(me.spawned) {
            // [smoke] A smoke throw under way ends with the life: counted, so every throw begun has its exit.
            #[cfg(test)]
            if let Some(t) = self.smoke.smoke_throw {
                super::smoke::tally::died(me.side, t.plan.for_use);
            }
            #[cfg(test)]
            if let Some(h) = self.waits.cloud_hold {
                super::smoke::tally::wait(me.side, h.wait.waits_for, super::smoke::tally::Wait::Died, 1);
            }
            #[cfg(test)]
            if let Some(w) = self.smoke.crossing_watch {
                super::smoke::tally::wait(me.side, super::smoke::WaitsFor::Own(w.for_use), super::smoke::tally::Wait::CrossedNever, 1);
            }
            if self.moment.life.is_some() {
                // [TR2] A burst under way ends with the life: its record, and those not yet taken, go on to the trace.
                self.close_fired();
                let fired_notes = std::mem::take(&mut self.bursts.fired_notes);
                // [accuracy] So do its rounds by target not yet taken.
                let rounds_at = std::mem::take(&mut self.shots.rounds_at);
                let spread = self.aim.spread;
                let panic_bloom = self.aim.panic_bloom;
                *self = Self::armed_carrying(self.gun.arms, self.left());
                self.aim.spread = spread;
                self.aim.panic_bloom = panic_bloom;
                self.bursts.fired_notes = fired_notes;
                self.shots.rounds_at = rounds_at;
            }
            self.moment.life = Some(me.spawned);
        }
    }

    /// One tick: where to look, whether to fire, the keys and the legs.
    /// `fire_allowed`: the play's word (a carrier cannot shoot). The sights
    /// are let down while a round-by-round reload loads
    /// ([`Self::keep_loop_going`]).
    #[allow(clippy::too_many_arguments, reason = "the reflex's entry: inside, a tick's inputs go as one `TickView`")]
    pub(super) fn tick(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        fire_allowed: bool,
        aim: &AimTuning,
        skill: f32,
        rng: &mut Rng,
    ) -> Override {
        let mut over = self.combat_tick(TickView { me, view, memory, now }, fire_allowed, aim, skill, rng);
        self.keep_loop_going(&mut over, now, &aim.combat);
        self.heal_press(&mut over, me, now);
        self.hands_gate(&mut over, now);
        self.protection_gate(&mut over, now);
        self.gun.held_keys = over.keys & key::AIM != 0 || over.fire;
        #[cfg(test)]
        last_look::set(&over);
        over
    }

    /// [`Self::tick`] with the sights as the branches below ask for them.
    fn combat_tick(&mut self, look: TickView<'_>, fire_allowed: bool, aim: &AimTuning, skill: f32, rng: &mut Rng) -> Override {
        let TickView { me, view, memory, now } = look;
        let c = &aim.combat;
        self.new_life(me);
        self.moment.hands_full = me.carried.hands_full();
        self.count_rounds(now);
        // Ticks skipped (getting unstuck has the keys) had the trigger up.
        if self
            .moment.last_tick
            .is_none_or(|last| now.saturating_sub(last) > 100)
        {
            self.shots.held_ms = 0;
        }
        self.moment.tick_ms = self
            .moment.last_tick
            .map_or(50, |last| now.saturating_sub(last).clamp(1, 100));
        self.moment.last_tick = Some(now);
        self.shots.held_for = None;
        self.gate_tick(now);
        // The aim-in counts from the first tick of an unbroken press of the
        // aim (the input reaches the game within `aim_in_margin_ms`).
        let aim_since = self.aim.aim_since.take();
        let legs = self.legs(me.feet, now);
        let settle_s = mix(aim.settle_s, skill).max(0.05);
        // [A243] The gun's class takes its own factors on the aim's angles.
        let class = c.fire.class_of(self.hands().held().gun);
        let spread = self.aim_spread_at(now);
        let floor = (aim.angle(aim.error_deg, skill, class) * spread).to_radians();
        // Play 20: a throw under way has the look and the hands.
        if let Some(throw) = self.grenades.throw
            && let Some(over) = self.throwing(throw, look, c, settle_s, skill)
        {
            return over;
        }
        // [smoke] A smoke throw under way has them next.
        if let Some(over) = self.smoke_throwing(me, view, memory, now, c, settle_s) {
            return over;
        }
        // [A208] A hold for a cloud has them next.
        if let Some(over) = self.cloud_holding(me, view, memory, now, settle_s) {
            return over;
        }
        // [pincer] A hold at a pincer's stage next.
        if let Some(over) = self.pincer_holding(me, memory, now, settle_s) {
            return over;
        }
        #[cfg(test)]
        self.watch_crossing(me, view, now);
        // An enemy noticed since the last think (the noticing is its
        // track's own time, `know::Memory::seen`) is taken as the target at
        // once: the first shot waits its reaction, not the next think too
        // (the owner, 2026-10-23: a sighting to the first shot of ~400-450
        // ms at skill 1). Only a seen, noticed enemy in range, as a think
        // takes one.
        // Its own last target back in sight a moment after he was lost,
        // noticed already: taken back as it had him, before he is noticed
        // again (`reacquire_keep`).
        let ceiling_m = self.target_ceiling_m(aim);
        if self.engage.target.is_none()
            && memory
                .all_seen(now, view.clock)
                .iter()
                .any(|t| t.at().distance_xz(me.feet) <= ceiling_m)
        {
            self.choose(me, Some(view), None, None, memory, now, aim, skill, rng);
        } else if let Some(kept) = self
            .engage.target
            .and_then(|target| memory.seen(target, now, view.clock))
        {
            // Likewise an enemy noticed since the last think who presses
            // more than the target (a man stepping out beside it): him at
            // once, not a think later.
            let shoot_range_m = self.shoot_range_m(now, aim);
            let seen = memory.all_seen(now, view.clock);
            if seen.iter().any(|t| {
                t.who() != kept.who()
                    && t.at().distance_xz(me.feet) <= ceiling_m
                    && presses_more(me, &kept, t, shoot_range_m, c)
            }) {
                self.choose(me, Some(view), None, None, memory, now, aim, skill, rng);
            }
        }
        let seen = self
            .engage.target
            .and_then(|target| self.seen_target(memory, target, now, view.clock));
        if seen.is_some() {
            self.engage.last_seen = now;
        }
        let reload = self.reload(seen.is_some(), now, c);
        // A threat (a hit's shooter, a near shot from outside the view): a
        // moment's look, even from a target (`Self::threats`).
        if let Some(threat) = self.looks.threat.filter(|t| now < t.until) {
            self.gating.gates.bits |= gate::THREAT;
            self.gating.gates.target = self.engage.target;
            self.gating.on_since = None;
            self.footwork.strafe = 0;
            self.footwork.strafe_until = 0;
            // No new shot; a one-round press under way is held to its end
            // (its round is counted). The aim held through the look
            // (`aim_carry`).
            let fire = self.trigger(false, fire_allowed, now, c, 0.0, rng);
            let mut keys = reload;
            if aim_since.is_some() {
                self.aim.aim_since = aim_since;
                keys |= key::AIM;
            }
            return Override {
                look_at: Some(threat.at + Vec3::new(0.0, 1.4, 0.0)),
                fire,
                keys,
                legs,
                band_m: self.outrange.band,
                glance: !threat.hit || threat.bearing.is_some(),
                ..Override::default()
            };
        }
        let Some(track) = seen else {
            self.aim.lapse = self
                .engage.target
                .and_then(|target| view.place(target))
                .filter(|enemy| enemy.alive && enemy.present)
                .map(|enemy| Lapse {
                    band: super::polls::ping_band(enemy),
                    cut: self.shots.held_ms > 0,
                });
            self.lose_target(now);
            match self.engage.lost.filter(|(_, at)| now <= at + LOST_MS) {
                Some((who, _)) => {
                    self.gating.gates.bits |= gate::LOST;
                    self.gating.gates.target = Some(who);
                }
                None => self.gating.gates.bits |= gate::NO_TARGET,
            }
            self.gating.on_since = None;
            // The aim held while the target is lost a moment.
            let carry = aim_since.is_some()
                && self.engage.lost.is_some_and(|(_, at)| now <= at + c.aim_carry_ms);
            if carry {
                self.aim.aim_since = aim_since;
            }
            let reload = reload | if carry { key::AIM } else { 0 };
            self.footwork.strafe = 0;
            self.footwork.strafe_until = 0;
            // [reload in cover] On the way to the cover of a tactical reload: no look of its own and no aim key, so the walk
            // faces its way and may sprint (the weapon is not reloading yet).
            if matches!(self.cover_reload.reload_cover, ReloadCover::Going { .. })
                && matches!(self.maneuver.cover, Cover::Hiding { arrived: None, .. })
                && legs.is_some_and(|legs| legs.why == LegsWhy::BreakSight)
            {
                self.shots.held_ms = 0;
                self.ran_for_cover();
                self.aim.aim_since = None;
                return Override { keys: reload & !key::AIM, legs, ..Override::default() };
            }
            if let Some(over) = self.fire_through((me, view), now, fire_allowed, (aim, skill), (legs, reload, carry), rng) {
                return over;
            }
            if let Some(over) = self.suppress_edge((me, view), now, fire_allowed, (aim, aim_since, legs, reload), rng) {
                return over;
            }
            if let Some(over) = self.fire_at_mark((me, view), now, fire_allowed, (aim, skill), (aim_since, legs, reload), rng) {
                return over;
            }
            self.shots.held_ms = 0;
            // [fix-move, owner-16 rows 1-3] A riser, a sprint climb or a route jump close ahead: no look of its own and no aim key,
            // so the walk faces its way and may sprint (an aimed walk never sprints, `Motor::walk_aiming`, and the client refuses
            // the sprint while the sights are up or coming down, `can_sprint` 0x2E3A10). A human lowers the sights to run up a ledge.
            if let Some(_why) = self.sights_up.sights_yield {
                bench!(sights_up_counts::yielded(_why));
                self.aim.aim_since = None;
                return Override { keys: reload & !key::AIM, legs, ..Override::default() };
            }
            // Play 21: the partner's death spot within `trade_m`, weapon
            // up, unless a shot was heard lately (play 6 first: the killer
            // is there, not at the body); else play 6.
            let shot = self.looks.sound.is_some_and(|(_, until)| now < until);
            if let Some((at, _)) = self
                .looks.trade
                .filter(|(at, until)| now < *until && !shot && at.distance_xz(me.feet) <= c.trade_m)
            {
                self.aim.aim_since = Some(aim_since.unwrap_or(now));
                return Override {
                    look_at: Some(at + Vec3::new(0.0, 1.3, 0.0)),
                    keys: key::AIM | reload,
                    legs,
                    ..Override::default()
                };
            }
            return match self.looks.sound {
                Some((at, until)) if now < until => Override {
                    look_at: Some(at + Vec3::new(0.0, 1.4, 0.0)),
                    keys: reload,
                    legs,
                    glance: true,
                    ..Override::default()
                },
                _ => match self.looks.glance.filter(|(_, until)| now < *until) {
                    // A callout's place: a glance.
                    Some((at, _)) => Override {
                        look_at: Some(at + Vec3::new(0.0, 1.4, 0.0)),
                        keys: reload,
                        legs,
                        glance: true,
                        ..Override::default()
                    },
                    None => match self
                        .sights_up.sights_up_pick
                        .filter(|pick| !me.carried.hands_full() && now <= pick.until)
                    {
                        // [A393, fix-move] The enemy heard or told of, at the last corner: walked aimed at his bearing.
                        Some(SightsUp { at, sensed, from, .. }) => {
                            bench!(sights_up_counts::aimed(from));
                            if self.sights_up.sights_up_last.is_none_or(|last| now > last.saturating_add(1_000)) {
                                self.notes.debug_notes.push(format!(
                                    "sights up at a heard or told enemy {:.1} m off at ({:.1}, {:.1}), in sight from {}",
                                    at.distance_xz(me.feet),
                                    at.x,
                                    at.z,
                                    match from {
                                        SightsFrom::Eye => "the eye",
                                        SightsFrom::Corner => "a corner ahead",
                                    }
                                ));
                            }
                            self.sights_up.sights_up_last = Some(now);
                            self.aim.aim_since = Some(aim_since.unwrap_or(now));
                            Override {
                                look_at: Some(at + Vec3::new(0.0, 1.3, 0.0)),
                                keys: key::AIM | reload,
                                legs,
                                heard_aim: Some((at, sensed)),
                                ..Override::default()
                            }
                        }
                        None => Override {
                            // [aimpoint] Where the last target was last seen.
                            look_at: self.aim.sight.pre_aim(now),
                            keys: reload,
                            legs,
                            ..Override::default()
                        },
                    },
                },
            };
        };
        // The seen body where it is now (a seen enemy is tracked by eye).
        let body = view.place(track.who()).filter(|p| p.alive);
        let known = track.at() + Vec3::new(0.0, 1.3, 0.0);
        let point = body.map_or(known, PlaceView::chest);
        // [aimpoint] The part of him that shows (none: where he was last
        // seen, else where the memory has him); a shot only clear of the
        // world (the last test below). A spray into the smoke he just went
        // into: only fire already going at him.
        let aimed = self.aim.sight.aim(track.who(), body, point, known);
        let continuing = self
            .shots.last_fire
            .is_some_and(|(who, at)| who == track.who() && now <= at + SPRAY_FIRING_MS);
        let aimed = aimed.sprayed(continuing);
        // A spray begun or ended: one note each.
        let spraying = matches!(aimed, super::aimpoint::Aim::Spray(_));
        if spraying != self.smoke.spraying {
            let what = if spraying { "begins" } else { "ends" };
            self.smoke.smoke_notes
                .push(format!("spray at player {}'s last seen point {what}", track.who()));
            self.smoke.spraying = spraying;
        }
        // Where he will be at the tick decided: only a body seen.
        let led = body.filter(|_| aimed.sees_body());
        let point = led.map_or(aimed.point(), |body| aimed.point() + lead(body, now, c.lead_most_ms));
        // The error settles from its start toward the skill's, never to 0,
        // and wanders slowly about him as a player's tracking does.
        let t = now.saturating_sub(self.engage.since) as f32 / 1000.0;
        let fade = (-t / settle_s).exp();
        let settle = aim_settle::settles(self.hands().held().gun.optic);
        let wander_deg = aim_settle::wander_deg(
            settle,
            aim.angle(aim.wander_deg, skill, class) * spread,
            aim.angle(aim.settled_wander_deg, skill, class) * spread,
            mix(aim.settle_tau_s, skill),
            t,
        );
        self.wander_step(aim, wander_deg, rng);
        let gun = self.hands().held().gun;
        // The error angles go with the zoom of the sights: the aim progress is the time since the aim key went
        // down over the sights' aim time.
        let zoom = zoom_error_factor(
            gun.optic,
            aim_since.map_or(0.0, |since| now.saturating_sub(self.aim_from(since, c)) as f32 / gun.aim_ms.max(1) as f32),
        );
        let error = (
            (self.aim.error.0 * fade + self.aim.wander.0 + floor * (rng.unit() - 0.5)) * zoom,
            (self.aim.error.1 * fade + self.aim.wander.1 + floor * 0.5 * (rng.unit() - 0.5)) * zoom,
        );
        // [A241] The aim sway taken back, only where the client sways: the view held toward the smaller yaw (the shot leaves
        // toward the larger, `recoil::AIM_SWAY_DEG`) by the share of it its hand takes back of the kick. Uses `aim_from(since, c)` like the zoom factor above so pre-aim/re-acquire offsets match.
        let sway_deg = match aim_since {
            Some(since)
                if self.aim.client_sway == super::recoil::ClientSway::Live && super::recoil::sways(gun) =>
            {
                let from = self.aim_from(since, c);
                if from != since {
                    log::trace!(
                        "aim sway counter: using aim_from {from} ms (raw aim_since {since} ms, elapsed {} ms)",
                        now.saturating_sub(from)
                    );
                }
                super::recoil::aim_sway_deg(now.saturating_sub(from)) * mix((c.recoil_pull_low, c.recoil_pull), skill)
            }
            _ => 0.0,
        };
        let drawn = error;
        let error = (error.0 - sway_deg.to_radians(), error.1);
        // What a player knows of his own hand: the error to expect, not this tick's draw (`aim_settle`).
        let expected_deg = aim_settle::error_rms_deg(aim.angle(aim.error_deg, skill, class) * spread, fade, wander_deg, zoom);
        // [recoil] The kick's rise of the view this tick, taken back by the
        // turn (any weapon); what is not taken back lifts the view and the
        // shot with it. The share taken back grows with the skill.
        let pull = -mix((c.recoil_pull_low, c.recoil_pull), skill) * self.mirror.kick_step;
        // The kick is in the game's pitch unit; the aim below reckons in elevations (`pitch.rs`).
        let lift = Pitch::of_elevation(me.pitch).rise(self.mirror.kick_step + pull);
        let off = off_by(me, point, error);
        // Play 19: spot him once he is in the crosshair, the cooldown kept.
        let mut keys = reload;
        if off <= c.spot_within_deg.to_radians() && self.spotting.calls_out(track.who(), now, c.spot_cooldown_ms) {
            keys |= key::SPOT;
        }
        // Fire when the view is near the aim, a reaction after noticing,
        // with a round in the weapon: an automatic weapon in bursts, any
        // other at every cycle of its own (players press again as soon as
        // the weapon takes it); the weapon's trigger turns that into
        // presses and counts the rounds.
        let distance = point.distance_xz(me.feet);
        let within_deg = aim.fire_within_deg;
        let within = off <= within_deg.to_radians();
        let bolt = gun.handling == Handling::Bolt;
        // Down the sights at him, unless it runs for cover (a bolt action
        // always, else from `ads_near_m` or as drawn, and with
        // `aim_in_first` whenever the hip cone would not keep the shots
        // on him); no shot before the sights are up unless it would.
        let running = legs.is_some_and(|l| l.run);
        let hip_fits = hip_cone_fits(me, gun, self.footwork.strafe_fire, distance, c);
        let ads = !running && (bolt || distance >= c.ads_near_m || self.aim.ads_near || !hip_fits);
        self.aim.aim_since = ads.then(|| aim_since.unwrap_or(now));
        let aimed_in = self
            .aim.aim_since
            .is_some_and(|since| now >= self.aim_from(since, c) + gun.aim_ms + c.aim_in_margin_ms);
        // Hit lately: whoever shot it is answered out to the ceiling.
        let range_m = self.shoot_range_m(now, aim);
        // [friends] A teammate in the line of fire: no shot, a step aside.
        // Ignore teammates behind a solid wall via a lazy 1-ray visibility check.
        let lines = Self::fire_lines(me, view, (point, error, lift), now, &aim.friends);
        let friend = super::friends::blocking_with(
            me,
            view,
            &super::friends::Shot {
                dirs: &lines.0,
                distance,
                spread: aim.friends.spread(gun, super::friends::Sights::of(aimed_in, me.keys, self.footwork.strafe_fire)),
                ahead_s: lines.1,
            },
            &aim.friends,
            |from, to| self.aim.sight.line_clear(from, to),
        );
        // Held for a teammate: a thing of its side stops the shot too, but is nobody to wait for.
        self.shots.held_for = friend.and_then(|f| f.who).map(|who| super::friends::Held {
            who,
            ready: fire_allowed
                && within
                && self.hands().held().rounds > 0
                && distance <= range_m
                && (aimed_in || hip_fits),
            running,
        });
        // The shot waits for the aim to settle ([`aim_settle`]): a burst under way is held to its end, the first shot of one, and every shot of
        // another weapon, waits.
        let settling = now >= self.bursts.burst_until
            && aim_settle::waits(
                settle,
                expected_deg,
                distance,
                c.body_half_m,
                mix((c.settle_k_low, c.settle_k), skill) * aim.class_factor(skill, class),
                now.saturating_sub(self.engage.since),
                c.settle_max_wait_ms,
            );
        // [measure] Each gate that fails ([`gate`]); the play's word and the
        // jump hold are the bot's ([`Self::outer_gates`]).
        let mut failed = 0;
        for (fails, bit) in [
            (!within, gate::WITHIN),
            (
                now < self.engage.first_shot_at,
                if self.engage.reacquired { gate::REACTION_AGAIN } else { gate::REACTION },
            ),
            (now < self.gun.busy_until, self.gating.busy_why),
            (self.hands().held().rounds == 0, gate::ROUNDS),
            (distance > range_m, gate::RANGE),
            (!(aimed_in || hip_fits) && running, gate::RUNNING),
            (
                !(aimed_in || hip_fits) && !running,
                if self.engage.aimed_target == Some(track.who()) {
                    gate::AIMING_AGAIN
                } else {
                    gate::AIMING_IN
                },
            ),
            (settling, gate::SETTLING),
            (friend.is_some(), gate::FRIEND),
        ] {
            if fails {
                failed |= bit;
            }
        }
        if aimed_in {
            self.engage.aimed_target = Some(track.who());
        }
        let open = fire_allowed && failed == 0;
        // The shot leaves along the view (kick and all): the wall test is on
        // the view now and the one it turns to, each with the kick's lift
        // not taken back. Tested only when the rest let the shot go, unless
        // the gate tally wants every gate.
        let blocked = if open || self.gating.gate_tally {
            self.shot_blocked(me, &aimed, error, lift)
        } else {
            None
        };
        let burst = matches!(gun.handling, Handling::Burst(_));
        // [D8] A burst's trigger already held is not let go on the bot's own ray while a part of the target shows.
        let stops = ray_stops(blocked, burst && now < self.bursts.burst_until && self.shots.held_ms > 0, &aimed);
        if let Some(blocked) = stops {
            failed |= blocked_gate(blocked);
        }
        let mut wants = false;
        if open && stops.is_none() {
            if self.shot_wanted(gun, now, distance, (aim, skill), rng) {
                wants = true;
            } else {
                failed |= gate::PAUSE;
            }
        } else if burst && now < self.bursts.burst_until && self.shots.held_ms > 0 {
            failed |= gate::CUT;
        }
        let fire = self.trigger(wants, fire_allowed, now, c, distance, rng);
        if wants && !fire {
            failed |= gate::TRIGGER;
        }
        if fire {
            self.shots.last_fire = Some((track.who(), now));
            self.burst_fired(now, me.place, (track.who(), distance, "seen", spraying), c.fire.class_of(gun));
            self.aim.fire_aim = Some(FireAim {
                at: now,
                distance,
                off_deg: off.to_degrees(),
                within_deg,
                error_deg: drawn.0.abs().max(drawn.1.abs()).to_degrees(),
            });
            if sway_deg > 0.0 {
                self.aim.sway_taken.0 += 1;
                self.aim.sway_taken.1 += sway_deg;
            }
            #[cfg(test)]
            if spraying {
                super::smoke::tally::add(me.side, super::smoke::tally::Event::Spray);
                super::smoke::tally::sprayed(me.place, now);
            }
        }
        self.gating.gates.bits |= failed;
        self.gating.gates.target = Some(track.who());
        if self.notes.tracing {
            self.note_gates(
                me,
                (track.who(), distance, off, within_deg),
                (aimed_in, hip_fits, running, ads, range_m),
                (&aimed, error, lift, blocked),
                fire,
                now,
                aim,
            );
        }
        if self.notes.tracing
            && (fire || self.shots.held_for.is_some_and(|h| h.ready))
            && now >= self.notes.friend_noted + FRIEND_NOTE_MS
        {
            self.note_friend(
                me,
                view,
                &lines,
                (track.who(), distance),
                (gun, super::friends::Sights::of(aimed_in, me.keys, self.footwork.strafe_fire)),
                fire,
                now,
                &aim.friends,
            );
        }
        // Down the sights as above; crouched as drawn for its kind; the
        // side step while it stands to aim, for every target with an
        // automatic weapon, for some with a bolt or a marksman rifle, also
        // while it walks (`strafe_walking`, not while it runs); a bolt
        // action stands still for its aimed shot.
        let mut anti_preaim = self.footwork.anti_preaim_until.is_some_and(|until| now < until)
            && !bolt
            && self.reload_under_way(now).is_none();
        let stood_up = (self.footwork.crouch_fire || anti_preaim) && me.crouched() && !aimed.sees_body();
        if stood_up {
            log::trace!(
                "reflex: clearing crouch_fire/anti_preaim for target {} (crouched eye lost body sight)",
                track.who()
            );
            self.footwork.crouch_fire = false;
            self.footwork.anti_preaim_until = None;
            anti_preaim = false;
        }
        if ads {
            keys |= key::AIM;
        }
        if (self.footwork.crouch_fire || anti_preaim) && !running {
            keys |= key::CROUCH;
        }
        let mut strafe = 0;
        // A bolt action stands still for its aimed shot, and any gun with the view on him stands still while the shot waits for the aim to settle.
        let aiming_the_shot = (bolt && (fire || now + c.fire.bolt_still_ms >= self.shots.next_press)) || (settling && within);
        if !self.footwork.strafe_fire || aiming_the_shot {
            self.footwork.strafe = 0;
        } else if legs.is_none() || !running {
            strafe = self.side_step(now, c, rng);
        }
        if let Some(friend) = friend.filter(|_| !running) {
            strafe = friend.away;
        }
        let strafe_away = friend.is_some_and(|friend| !running && friend.away != 0);
        if aimed_in {
            let can_step = legs.is_none() || !running;
            let st = &mut self.footwork.strafe_stats;
            st.ticks += 1;
            if friend.is_some() && !running {
                st.friend_away += 1;
            } else if !self.footwork.strafe_fire {
                st.not_for_target += 1;
            } else if aiming_the_shot {
                st.bolt_holds += 1;
            } else if !can_step {
                st.legs_no_weave += 1;
            } else if strafe != 0 {
                st.running += 1;
            } else {
                st.stopped += 1;
            }
        }
        Override {
            look_at: Some(point),
            error,
            pull,
            fire,
            turn_time_s: Some(settle_s * 0.5),
            keys,
            legs,
            band_m: self.outrange.band,
            strafe,
            strafe_away,
            glance: false,
            track: body
                .filter(|_| aimed.sees_body())
                .map(|body| bearing_rate(me, point, body.velocity)),
            heard_aim: None,
        }
    }
}

#[cfg(test)]
mod tests;
