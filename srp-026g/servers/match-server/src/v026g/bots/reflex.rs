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

use mapdata::Vec3;
use serde::{Deserialize, Serialize};
use survarium::v026g::weapons::Optic;

use super::aim_settle;
use super::arc;
use super::guns::{
    Arms, AutoClass, Gun, GunAt, GunReads, GunWorld, Handling, Hands, Kept, KeptReload, LoopEnd, MG_CATEGORY,
    ModCounts, PISTOL_CATEGORY, RIFLE_CATEGORY, Reload, ReloadClip, SHOTGUN_CATEGORY, SMG_CATEGORY, SNIPER_CATEGORY,
    WeaponClass,
};
use super::kin::{forward, wrap, yaw_of};
use super::pitch::Pitch;
use super::aimpoint::PartsLook;
use super::know::{LookOutcome, Memory, Miss, SeenTrack, Source, TeamKnowledge};
use super::plays::heal::Wish as HealWish;
use super::recoil::{Cadence, Kicks, Recoil, hold_of};
use super::rng::Rng;
use super::signals::mix;
use super::tactics::{SpotQuery, Tactics};
use super::tuning::{AimTuning, SenseTuning};
use super::view::{CHEST, MatchView, Place, PlaceView, SoundKind, still_eye};
use super::worth::{Known, Worth, WorthStats};
use crate::v026g::drive::key;

/// A weapon's kind as the matchup (play 11) reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponKind {
    Pistol,
    Smg,
    Shotgun,
    Rifle,
    Sniper,
}

impl WeaponKind {
    /// A server bot's weapon 1 by its role (`survarium::v026g::loadouts::
    /// BotRole::name`): the Uzi, the AK-74U, the TOZ-34, the Mosin.
    pub fn of_role(role: &str) -> Option<Self> {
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
    pub fn of_item(kind: &str, category: u8) -> Option<Self> {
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
    pub fn of_class(class: WeaponClass) -> Self {
        match class {
            WeaponClass::Pistol => Self::Pistol,
            WeaponClass::Smg => Self::Smg,
            WeaponClass::Shotgun => Self::Shotgun,
            WeaponClass::Rifle | WeaponClass::MachineGun => Self::Rifle,
            WeaponClass::Marksman | WeaponClass::Bolt => Self::Sniper,
        }
    }

    /// The kind of this weapon came from its category, because its type is
    /// none this code knows ([`Self::of_item`]'s fallback): 0 of the 83 weapons
    /// of the live data. The count of these is the fallback's activity.
    pub fn by_fallback(kind: &str, category: u8) -> bool {
        Self::by_type(kind, category).is_none() && Self::of_category(category).is_some()
    }

    /// The kind a weapon of the dictionary category `category` has when
    /// its `wpn_*` type is none this code knows: the kind most of the
    /// category's weapons have (the 83 weapons of the live data: 8 rifles,
    /// 13 snipers, 14 shotguns, 15 SMGs, 16 machine guns taking a rifle's
    /// band, 17 pistols). `None` for a category that holds no weapons.
    pub fn of_category(category: u8) -> Option<Self> {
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

/// The factor on the error angles with the sights `optic` at aim progress `progress` (0 not aimed, 1 aimed in): the
/// camera's zoom `1 + (target - 1) x progress` (every sight's: scopes and iron sights).
pub fn zoom_error_factor(optic: Optic, progress: f32) -> f32 {
    let target = match optic {
        Optic::Scope { zoom } | Optic::Iron { zoom } => zoom,
    };
    1.0 + (target - 1.0) * progress.clamp(0.0, 1.0)
}

/// How recently a bot of the team must have seen a target carrying a battery for play 11 to hold ground, ms.
pub const BAND_CARRIER_SEEN_MS: u32 = 500;

/// The reflex's numbers besides the aim (`AimTuning::combat`). None of
/// them is mixed by skill but the pull against the kick (`recoil_pull_low`
/// to `recoil_pull`): play 23 changes only aim and reaction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CombatTuning {
    /// Play 10: between seen targets, one at no health counts this much
    /// nearer (half health, half of it), metres.
    pub wounded_bonus_m: f32,
    /// A duel lasts this long after the last target or hit, ms.
    pub duel_ms: u32,
    /// Play 5: a reload or switch seen within `punish_m`, or heard within
    /// `punish_heard_m` (the sense's reload range × the hearing cheat),
    /// at most `punish_window_ms` old, sends the legs at the enemy for
    /// `punish_ms`, with this chance.
    pub punish_m: f32,
    pub punish_heard_m: f32,
    pub punish_window_ms: u32,
    pub punish_ms: u32,
    pub punish_chance: f32,
    /// Play 7: a health drop of at least this since the last think is a
    /// hit.
    pub hit_drop: f32,
    /// A hiding spot this far from the bot, metres.
    pub hide_m: (f32, f32),
    /// Waited there, ms (drawn).
    pub hide_wait_ms: (u32, u32),
    /// Not there by this, ms: given up.
    pub hide_give_up_ms: u32,
    /// The re-peek spot this far from the hiding spot, metres.
    pub peek_m: (f32, f32),
    /// Another angle than the last peek's: its bearing from the enemy
    /// differs by `repeek_min_deg`, or it lies `repeek_min_m` from it.
    pub repeek_min_deg: f32,
    pub repeek_min_m: f32,
    /// Going to it at most this long, ms.
    pub peek_ms: u32,
    /// Play 11: the distance band each weapon wants, metres. The SMG's, the
    /// rifle's, the sniper's and the shotgun's from where the top players
    /// fight with them (matches of 6+ players, 2026-10-16..22: SMG 17/26/38
    /// m, rifle 21/33/45, bolt action 45/65/85, shotgun 12/19/27, the
    /// quartiles; `docs/notes/player_bots_weapons.md`).
    pub band_pistol: (f32, f32),
    pub band_smg: (f32, f32),
    pub band_shotgun: (f32, f32),
    pub band_rifle: (f32, f32),
    pub band_sniper: (f32, f32),
    /// Keep an enemy shotgun at least this far; close on an enemy sniper
    /// to at most this, metres.
    pub keep_from_shotgun_m: f32,
    pub close_on_sniper_m: f32,
    /// Out of the band by more than this, it steps `band_step_m` back in.
    pub band_slack_m: f32,
    pub band_step_m: f32,
    /// Play 19: the bots' own spacing of spots, ms (the stock game's 3 s
    /// cooldown; client patch 38 has none); the same enemy is spotted
    /// again only after `spot_again_ms`; spotted once the view is within
    /// `spot_within_deg` of him; with this chance per new enemy.
    pub spot_cooldown_ms: u32,
    pub spot_again_ms: u32,
    pub spot_within_deg: f32,
    pub spot_chance: f32,
    /// Play 20: grenades in the kit per life (`loadouts::BOT_GRENADE`).
    pub grenades: u8,
    /// A throw is weighed this often while nothing is seen, and made with
    /// this chance.
    pub grenade_roll_ms: u32,
    pub grenade_chance: f32,
    /// At a place this far, metres. The least is the landing's floor too:
    /// the RGD-5's blast reaches 10 m (`splash_radius`, PROVEN) and the
    /// thrower is to stand 2 m outside it. The most is under the longest
    /// throw ([`arc::max_range`], about 30 m from the eye). The throw is
    /// aimed at the place ([`arc::pitch_for`]), and not made where no pitch
    /// lands it.
    pub grenade_m: (f32, f32),
    /// The key's hold once the view is on the throw, ms: drawn as the live humans hold it ([`HoldDraw`]), at the roll, and
    /// the throw planned with it (its launch, [`arc::launch_after_ms`]).
    pub grenade_hold: HoldDraw,
    /// A smoke's key hold, ms: the live humans' median ([`HUMAN_SMOKE_HOLD_MS`]; no draw, the smoke's plan is made with
    /// it).
    pub smoke_hold_ms: u32,
    pub grenade_within_deg: f32,
    /// Not with a teammate's feet this near where the grenade may land and go
    /// off, metres: its landing zone by the usual spread
    /// ([`arc::Spread::Usual`], [`arc::Landing::blast_distance`]): the slide
    /// from the first contact to the flown rest, and along the heading from
    /// [`arc::REST_BEHIND_M`] short of the rest to [`arc::REST_AHEAD_M`]
    /// past it, widened by [`arc::REST_ACROSS_M`] across it (the flown rest's
    /// measured P10, P90 and across P90; a rectangle on the ground with
    /// square ends. One landing in four falls outside it in some direction,
    /// one in ten past its far end: an accepted risk, as P95's 8.92 m would
    /// hold back throws at held spots, where a teammate is often near). The
    /// client's blast measures to a body's transform origin
    /// (0x3396D3..0x33971A), the player's `m_transform` (+40Ch, given to the
    /// hit body at 0x2D948A..0x2D94A9 and 0x2DACC3..0x2DACD5), whose
    /// translation is his feet
    /// (`client_patch.md`, "A player's transform is his feet"). A hurt
    /// teammate dies farther out than a whole one (one at half health
    /// within this distance). The default is where the
    /// bots' grenade's blast falls to half a body's health
    /// ([`arc::Grenade::half_health_m`]: the client's law is linear from the
    /// middle to the edge, 0x339736..0x339750, PROVEN; the RGD-5's
    /// `splash_radius` 10 m, damage 1.3 to 0.05 give 6.4 m). Half a body's
    /// health is the rule's own line, as the live record asks for one: the
    /// bots' frags killed more teammates (470) than enemies (367) in 4,286
    /// (`thrown_and_placed.md`).
    pub grenade_friend_m: f32,
    /// How far ahead a teammate's velocity is followed, s: to the blast,
    /// 4 s after the press (`ttl_ms`, PROVEN: 80 of 82 recorded blasts at
    /// the press + 4000 ms), where the bots know a teammate by his place
    /// and velocity alone (a bot's route is not shared). The whole line
    /// counts, as he may stop on it. GUESS: a straight walk of 4 s is a
    /// cautious reading (it was 1.5 s, when the blast was thought to follow
    /// the let-go by 4 s).
    pub grenade_lead_s: f32,
    /// The look is held, and the legs stand, this long after the launch,
    /// ms. GUESS: the fit's error and a tick more.
    pub grenade_look_after_ms: u32,
    /// The first contact is at least this far from the thrower, metres
    /// (his chest; or the rest point). The blast's 10 m (PROVEN) and 2 m
    /// more (GUESS: the hand's place, the guessed 0.3 m under the eye, and
    /// the view's error are metres of range).
    pub grenade_land_m: f32,
    /// A first contact on a steep wall ([`arc::Contact::is_wall`]) beyond
    /// `grenade_land_m` and nearer than this to the thrower: not thrown,
    /// metres (a wall or a ceiling within `grenade_land_m` is the
    /// thrower's blast already). GUESS: the grenade falls at a wall's foot
    /// (restitution 0, PROVEN), it does not come back as in YaPB, which
    /// refuses a steep wall hit outright; kept as a margin for the model's
    /// hand and edge errors. In the smoke it decided none of 19 refused
    /// places (17 were the thrower's blast, 1 the place, 1 a floor);
    /// `grenade_wall_m=0` turns it off for a paired bench.
    pub grenade_wall_m: f32,
    /// The first contact farther than this from the place the throw is at:
    /// not thrown, metres (the arc met something on its way). GUESS: the
    /// blast's lethal reach is 2.4 m and its 10 m splash is wide, the
    /// roll's median is 2 m.
    pub grenade_off_m: f32,
    /// How many places a roll weighs, nearest first, before it gives the
    /// throw up: the first that passes every check is thrown at, none that
    /// fails is loosened. One arc trace a weighing. GUESS: the places are
    /// few (a held angle and a camp or two) and the nearest is often
    /// behind a wall or a ceiling near the thrower (18 of 31 in a smoke);
    /// YaPB tries up to 12 predicted places for the same reason. 1: the
    /// nearest only.
    pub grenade_places: u32,
    /// ... sensed no longer ago than this, ms: 4 s. H, LIKELY: of the
    /// aimed human throws whose aimed-at enemy had been seen in the
    /// previous 5 s, 90 % saw him within 3 s (record 9); Half-Life 2's
    /// Combine soldiers flush up to 3 s. Swept: 3 s and 6 s arms.
    pub grenade_track_ms: u32,
    /// ... no nearer than this, ms: 500. G: `Memory::seen` takes 400 ms, so
    /// a sensed place younger than that is a sight, not a place. Not
    /// swept: it only separates a target from a place by a tick or two.
    pub grenade_track_gap_ms: u32,
    /// ... with an error of at most this, metres: 8. G: inside the blast's
    /// 10 m (C, PROVEN); a track's error grows 0.5 m a step once it fades
    /// (`Memory::update`). Swept: 5 m and 12 m arms (the bench's
    /// `places` and refusals by source say what it admits).
    pub grenade_track_error_m: f32,
    /// ... within 3 m of a held angle or a camp is that place already:
    /// `camp_m`, the camp's own radius (C: the existing 3 m).
    ///
    /// The chance of a roll whose nearest place is such a track
    /// (`grenade_chance` 0.15 for a held angle or a camp): 0.08. H,
    /// LIKELY: humans threw 1.0-1.3 grenades a minute with an enemy within
    /// 8-30 m, 0.067-0.087 a 4 s roll with a place always at hand; kept at
    /// the top because a bot has a place only part of the time. Swept:
    /// 0.04 and 0.15 arms.
    pub grenade_track_chance: f32,
    /// [A170] A grenade at a held threat spot (`threat::HeldLine`): chance at a roll.
    pub grenade_at_held: f32,
    /// ... the landing within this of the place, metres: 5. G: the blast
    /// is linear, 0.68 of a body's health at 5 m, 0.30 at 8 m, lethal
    /// within 2.4 m (C, PROVEN); the flat arc's own limit is `grenade_off_m`
    /// 8 (the existing one). The recordings have no per-throw target, so
    /// there is no human figure. Swept: 8 m and 3 m arms.
    pub grenade_search_off_m: f32,
    /// ... at most this many traces a place: 64. G, a CPU cap: the full
    /// pitch x yaw scan took ~10 ms (release, the analysis probe); 64 is
    /// ~3 ms. Swept: 32 and 128 arms, with ms/s and poll tails paired.
    pub grenade_search_traces: u32,
    /// ... 8 m: C, PROVEN: the blast's damage at 8 m is 0.3 of a body's
    /// health (linear to 10 m). G for the exact value; swept: 5 m and 12 m.
    pub grenade_claim_m: f32,
    /// ... 6 s: C, PROVEN: the fuse is 4 s from the press; G: 2 s for the
    /// flush that follows. Swept: 4 s and 10 s.
    pub grenade_claim_ms: u32,
    /// The view not on the throw by this, ms: given up.
    pub grenade_give_up_ms: u32,
    /// After a throw, the legs go at the place from/until this, ms.
    pub grenade_push_ms: (u32, u32),
    /// ... and this long after the blast, ms. GUESS: the blast's own
    /// moment and a tick.
    pub grenade_push_after_ms: u32,
    /// An enemy seen crouched, aiming and slower than this (m/s) holds an
    /// angle; remembered this long, ms.
    pub held_speed: f32,
    pub held_memory_ms: u32,
    /// An enemy sensed this long within `camp_m` (plus the sense's error)
    /// of one place camps there, ms.
    pub camp_ms: u32,
    pub camp_m: f32,
    /// Play 21: the partner's death spot is looked at this long, ms.
    pub trade_ms: u32,
    /// ... if it lies within this, metres (farther, the bot could do
    /// nothing there; a shot heard, play 6, comes first).
    pub trade_m: f32,
    /// A tactical reload: no enemy seen for `reload_idle_ms` and at least
    /// this share of the magazine fired (one round at least). The reload
    /// of an empty weapon needs no number: its rounds are counted
    /// ([`super::guns`]), and it comes at the first moment with no seen
    /// target or out of sight (breaking sight first when a target is
    /// seen); its time is the weapon's. The top players reload soon after
    /// a burst (41 % of their SMG bursts within 3 s, a median 300 ms after;
    /// 1.6 reloads a minute against 1.0 of the others).
    pub reload_idle_ms: u32,
    pub reload_some_share: f32,
    /// A weapon that fires one round a press: the trigger held this long,
    /// ms, and never past half its shot (so it is up before the fire state
    /// is over, [`super::guns`]); the next press after the weapon's cycle
    /// and `press_gap_ms` more.
    pub press_ms: u32,
    pub press_gap_ms: u32,
    /// The kick ([`super::recoil`]): while it aims at a target, this share
    /// of the view's rise its weapon's kick will give it this tick (or of
    /// the fall as the kick comes back) is taken back by the tick's turn,
    /// as the best players pull the mouse down against it; any weapon.
    pub recoil_pull: f32,
    pub recoil_pull_low: f32,
    /// Aiming down the sights at a seen target: always from `ads_near_m`
    /// on, nearer with this chance (drawn per target); with a bolt action
    /// always.
    pub ads_near_m: f32,
    pub ads_near_chance: f32,
    pub aim_in_margin_ms: u32,
    pub hip_cone_share: f32,
    pub aim_carry_ms: u32,
    /// The players' range by weapon class, metres: no bot shoots farther
    /// than the players land hits.
    pub range_floor_rifle_m: f32,
    pub range_floor_smg_m: f32,
    pub range_floor_shotgun_m: f32,
    pub range_floor_pistol_m: f32,
    pub range_floor_mg_m: f32,
    pub range_floor_marksman_m: f32,
    pub range_floor_bolt_m: f32,
    pub body_half_m: f32,
    /// Standing to aim at a seen target, the legs step side to side: runs
    /// of `strafe_run_ms` one way then the other, a still moment of
    /// `strafe_still_ms` between with `strafe_still_chance`; a hit turns
    /// the step at once.
    pub strafe_run_ms: (u32, u32),
    pub strafe_still_chance: f32,
    pub strafe_still_ms: (u32, u32),
    /// With a bolt-action weapon, it crouches to fire at a target with
    /// this chance (drawn per target); other weapons: `fire.crouch_*`.
    pub sniper_crouch_chance: f32,
    /// How each kind of weapon is fired ([`FireTuning`]).
    pub fire: FireTuning,
    /// What a seen enemy is worth shooting first beyond his distance, and the push on a hurt one who broke
    /// sight ([`super::worth`]).
    pub worth: super::worth::WorthTuning,
    /// The target kept while seen gives way to another seen enemy nearer
    /// than `switch_share` of its distance, or nearer than
    /// `switch_near_m` and `switch_margin_m` nearer than it.
    pub switch_share: f32,
    pub switch_near_m: f32,
    pub switch_margin_m: f32,
    /// [A393] Sights up at the last corner ([`SightsUpWindow`]).
    pub sights_up: SightsUpWindow,
    /// [fx-grid aim gates] The client's gates on the sights ([`ClientGate`]).
    pub gate_from_client: ClientGate,
    /// The lead's most, ms (a view older than that is not led on).
    pub lead_most_ms: u32,
    /// The settle policy's number (`settle_k` at skill 1, `settle_k_low` at skill 0) and cap.
    pub settle_k: f32,
    pub settle_k_low: f32,
    pub settle_max_wait_ms: u32,
    /// The turn to a threat, even with a target: hit, at the nearest enemy
    /// it sensed firing in the last `threat_shot_ms` (seen, or heard: where
    /// it heard him); not hit, at a shot heard within `threat_heard_m`
    /// more than `threat_off_deg` off its view and nearer than its target.
    /// It looks there `threat_ms`, and not again for `threat_again_ms`
    /// after (unless hit); an enemy seen within `threat_match_m` (and the
    /// place's error) of the threat is the shooter and its target. Only
    /// what a player gets: its own sight and hearing (no damage record of
    /// the world names the shooter).
    pub threat_shot_ms: u32,
    pub threat_heard_m: f32,
    pub threat_off_deg: f32,
    pub threat_ms: u32,
    pub threat_again_ms: u32,
    pub threat_match_m: f32,
    /// Play 6 (no target): a heard shot is looked at `sound_ms`, and no
    /// other before `sound_again_ms` more.
    pub sound_ms: u32,
    pub sound_again_ms: u32,
    /// A glance at a fresh heard track of any sound (a sprint, a jump, a
    /// reload, a use: match 0x15aa5b99, a bot aimed at a bot 80 m away
    /// with the owner sprinting up 4-11 m behind it) within
    /// `glance_heard_m`, from outside the view, nearer than
    /// `glance_heard_share` of the target's distance (any, with no
    /// target): a threat not made by a hit, looked at `glance_ms`.
    pub glance_heard_m: f32,
    pub glance_heard_share: f32,
    /// No target: a teammate's "shot from there" callout (`hit_told_m`) at most
    /// `glance_told_fresh_ms` old, from outside the view, is glanced at for
    /// `glance_ms`, at most once every `glance_told_every_ms`.
    pub glance_told_fresh_ms: u32,
    pub glance_told_every_ms: u32,
    pub glance_ms: u32,
    /// `hit_shot_ms` is how long after a hit the trigger's range is the ceiling,
    /// not the weapon class's ([`Self::range_by_weapon`]).
    pub hit_bearing_error_deg: f32,
    pub hit_shot_ms: u32,
    pub hit_aim_deg: f32,
    /// A seen enemy within this of the marker's direction is the shooter.
    pub hit_match_deg: f32,
    /// Cover from the marker's direction: a spot whose rays from the standing
    /// eyes along it meet cover within `hit_cover_m`, metres.
    pub hit_cover_m: f32,
    /// Fire through cover (P4b; the owner, 2026-10-28: "yes, but capped").
    pub fire_through_ms: u32,
    pub fire_through_share: f32,
    pub fire_through_gap_ms: u32,
    /// The look along the marker's direction is at a point this far,
    /// metres (a fixed one: no distance is known).
    pub hit_look_m: f32,
    /// A teammate's "shot from there" callout made within this of the bot,
    /// metres, is glanced along once (no target), while
    /// `glance_told_fresh_ms` old.
    pub hit_told_m: f32,
    /// A hide with no re-peek (from a marker's direction, or outranged)
    /// waits this long there, ms (drawn).
    pub still_wait_ms: (u32, u32),
    pub outranged_aimed_deg: f32,
    /// [FT1] A hit from beyond the reach players of the bot's weapon class land hits at ([`CombatTuning::hit_reach_m`])
    /// outranges it ([`OutrangedFact::HitMe`]) when it took at least this share of
    /// the shooter's full shot at that distance through the bot's armour on the box it met ([`EnemyShot::share_of`]). One
    /// third: a shotgun's blast is 10 pellets in the game data, so a third is four of them landed, a blast that reaches;
    /// one or two pellets at the cone's edge is a graze the bot closes on. A rifle's or a bolt's single bullet is its whole
    /// shot (1).
    pub outranged_hit_share: f32,
}

/// An enemy sensed firing lately ([`Reflex::threats`]): who, where, the place's error, seen now.
type Sensed = (Place, Vec3, f32, bool);

/// [hold] The live humans' frag-key holds, ms, as `(share, hold)` knots of their distribution: the frag throws of the
/// live recordings (PvB and PvP, matches of 6+ players) whose press and release the relayed keys hold, 5,959 throws
/// (`docs/notes/thrown_and_placed.md`, Counted; the s7-thrown tables): 86 % are taps of at most 400 ms (the launch at the
/// press + 900, whatever the hold), the rest a cook. The top 1 % is left out: held past 2,621 ms (38 of the 5,959 past
/// 3,500 ms, the grenade going off in the hand). The bots' own, 500-800 ms drawn evenly, launched 100-400 ms later than a
/// human's tap.
pub const HUMAN_FRAG_HOLD_MS: [(f32, u32); 16] = [
    (0.0, 50),
    (0.05, 100),
    (0.1, 100),
    (0.2, 150),
    (0.3, 150),
    (0.4, 150),
    (0.5, 150),
    (0.6, 200),
    (0.7, 200),
    (0.75, 250),
    (0.8, 250),
    (0.85, 350),
    (0.9, 1_150),
    (0.95, 1_800),
    (0.97, 2_100),
    (0.99, 2_621),
];

/// [hold] The live humans' median smoke-key hold, ms: the smoke throws of the same recordings, 1,457 throws (P10 100, P90
/// 250).
pub const HUMAN_SMOKE_HOLD_MS: u32 = 150;

/// [hold] A frag's key hold, drawn as the humans hold it: the inverse of their distribution, linear between its knots
/// `(share, ms)`. The shares rise from 0; the last may be under 1, the draw then staying under it (the top left out); the
/// holds do not fall. Parsed once ([`HoldDraw::new`]): a table that is not such a distribution is refused at the tuning's
/// load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<(f32, u32)>", into = "Vec<(f32, u32)>")]
pub struct HoldDraw(Vec<(f32, u32)>);

impl TryFrom<Vec<(f32, u32)>> for HoldDraw {
    type Error = String;

    fn try_from(knots: Vec<(f32, u32)>) -> Result<Self, String> {
        Self::new(knots)
    }
}

impl From<HoldDraw> for Vec<(f32, u32)> {
    fn from(draw: HoldDraw) -> Self {
        draw.0
    }
}

impl HoldDraw {
    /// The knots, if they are a distribution's: two at least, the first share 0, the last at most 1, the shares rising and
    /// the holds not falling.
    pub fn new(knots: Vec<(f32, u32)>) -> Result<Self, String> {
        let ends = knots.first().is_some_and(|k| k.0 == 0.0) && knots.last().is_some_and(|k| k.0 <= 1.0);
        let rising = knots.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1);
        if knots.len() >= 2 && ends && rising {
            Ok(Self(knots))
        } else {
            Err(format!("grenade_hold: not a distribution's knots (shares from 0 rising to at most 1, holds not falling): {knots:?}"))
        }
    }

    /// The live humans' ([`HUMAN_FRAG_HOLD_MS`]).
    pub fn humans() -> Self {
        Self::new(HUMAN_FRAG_HOLD_MS.to_vec()).expect("the humans' knots are a distribution's")
    }

    /// A hold drawn: a share drawn under the last knot's, the hold between the two knots around it.
    pub fn draw(&self, rng: &mut Rng) -> u32 {
        log_hold_model(self);
        let top = self.0[self.0.len() - 1].0;
        let u = rng.unit() * top;
        let hi = self.0.iter().position(|&(p, _)| u < p).unwrap_or(self.0.len() - 1).max(1);
        let ((p0, v0), (p1, v1)) = (self.0[hi - 1], self.0[hi]);
        (v0 as f32 + (v1 as f32 - v0 as f32) * (u - p0) / (p1 - p0)).round() as u32
    }
}

/// [hold] Once: the hold the bots draw, and whose table it is.
fn log_hold_model(draw: &HoldDraw) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let whose = if *draw == HoldDraw::humans() {
            "the live humans', 5,959 throws, the top 1 % left out"
        } else {
            "the tuning's own table, not the humans'"
        };
        log::info!(
            "bots: a frag's key hold is drawn from the knots (share, ms) {:?} ({whose}), the throw planned with it",
            draw.0
        );
    });
}

/// A row of an automatic weapon's bursts: up to `up_to_m` (the first row
/// whose distance the target is within), a tap (`FireTuning::tap_ms`) with
/// `tap_chance`, else a hold drawn in `hold_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurstRow {
    pub up_to_m: f32,
    pub tap_chance: f32,
    pub hold_ms: (u32, u32),
}

/// A row of a one-round weapon's wait after its cycle: up to `up_to_m`,
/// drawn in `extra_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitRow {
    pub up_to_m: f32,
    pub extra_ms: (u32, u32),
}

/// A row of the best players' pause between two bursts at the same target (register C2): from `from_m` on, the quartiles of the
/// pause, ms (`q1`, median, `q3`; `player_bots_weapons.md` and `fact-fire-human-rule.md` §1, rifle and SMG in the owner's bands).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseRow {
    pub from_m: f32,
    pub q: [u32; 3],
}

/// The best players' pause between two bursts (register C2, `FireTuning::burst_pause`): drawn through their quartiles for the
/// target's distance, inverse CDF linear between the floor (0), `q1` (.25), the median (.5), `q3` (.75) and the top (1).
/// `Default` and [`Self::players`] are the players' numbers, so `{"burst_pause": {}}` turns it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BurstPause {
    pub floor_ms: u32,
    pub top_ms: u32,
    pub smg: Vec<PauseRow>,
    pub rifle: Vec<PauseRow>,
}

impl BurstPause {
    /// The best players' pause: 20-40 m is their 15-30 m row, 40+ their 30+ m row (their bands end at 5 / 15 / 30 m).
    pub fn players() -> Self {
        Self {
            floor_ms: 100,
            top_ms: 700,
            smg: vec![PauseRow { from_m: 20.0, q: [100, 250, 500] }, PauseRow { from_m: 40.0, q: [100, 200, 450] }],
            rifle: vec![PauseRow { from_m: 20.0, q: [100, 200, 462] }, PauseRow { from_m: 40.0, q: [100, 200, 350] }],
        }
    }
}

impl Default for BurstPause {
    fn default() -> Self {
        Self::players()
    }
}

/// [range-fire] One point of the live humans' bursts: at `at_m` (the median distance of the bursts of the band it stands for),
/// the held ms of a burst at the shares [`HELD_SHARES`] (`q`, never falling): the deciles 0, 10, ... 90 %, then 95 and 99 %
/// so the top tenth is read through its tail, not as a line to the group's single longest burst, then 100 %.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldPoint {
    pub at_m: f32,
    pub q: [u32; 13],
}

/// [range-fire] The shares of the bursts at or under each of a [`HeldPoint`]'s `q`.
pub const HELD_SHARES: [f32; 13] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.99, 1.0];

/// [range-fire] The bursts of two groups of live accounts with one weapon class, by distance ([`HumanBursts`]): `typical` is
/// the median group by hit rate (skill 0), `best` the top tenth (skill 1). Each list is in rising `at_m`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldGroups {
    pub typical: Vec<HeldPoint>,
    pub best: Vec<HeldPoint>,
}

/// [range-fire] **Switch (default on).** An automatic SMG's or rifle's burst drawn from the live humans' held ms of a burst
/// (`FireTuning::burst_human`) instead of the best players' tap-or-hold rows (`FireTuning::smg`, `rifle`). The classes the
/// data has no group for (a machine gun, an automatic pistol or shotgun) keep the rows.
///
/// The data: every burst with a class of the accounts of 150+ bullets of the class, humans against humans (the live sets
/// A 190, 2026-10-16..22, and A 50, 2026-11-01..04, pooled); a burst is a run of 50 ms ticks with the fire key held in the
/// client's own inputs (PROVEN keys), its band the median distance to the nearest enemy over its fire ticks with both
/// positions linear between two alive worlds ([0, 10), [10, 20), [20, 40), 40+ m). The groups by each
/// account's hit rate over every bullet of the class: rifles' (machine guns apart) median group 14.0-15.5 % (25 accounts), top
/// tenth 18.0 %+ (12); SMGs' 14.4-16.0 % (21-22), 20.0 %+ (11). The AK-74U is an SMG here as in the bots' class
/// ([`WeaponClass::of`]). The machine guns' own groups are thin (3 accounts in the top tenth, under 100 bursts a band): they
/// keep the rows.
///
/// The draw ([`Self::held_ms`]): each decile is linear in distance between the points (flat beyond the ends) and mixed by
/// the skill between the two groups, so the length moves smoothly with both and has no step at a band's edge; one uniform
/// draw a burst reads the mixed deciles (linear between two). A length of one cycle of the weapon or less is a tap
/// (`FireTuning::tap_ms`). Why (the rifle range trace): at skill 0.3 the bots held the best players' long bursts with 35 %
/// of the kick left on the view, so a rifle's later rounds rose over the target at 40+ m (AKS-74U 16.2 % one round, 10.2 %
/// at 11+); the humans hold shorter there (rifle 40+ m median held 450 ms, the top tenth 250 ms).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HumanBursts {
    pub smg: HeldGroups,
    pub rifle: HeldGroups,
}

impl HumanBursts {
    /// The live humans' numbers (routes' held ms over every burst, by class, band and group), the rifles without the machine
    /// guns, their groups ranked among the rifles alone (117 accounts: median group 14.0-15.5 %, 25 accounts; top tenth 18.0
    /// %+, 12). Two band rules: both positions linear between two alive worlds (linear), or else a world held up to 5.3 s
    /// (current). Where their deciles agree within one 50 ms tick (SMG median and top 20-40 m, median 40+ m; rifle median
    /// 20-40 m, median and top 40+ m) the band is proven to that margin and the cell is the linear one. Where they do not (0-20
    /// m: 40-60 % of those bursts have no linear position, mostly a shooter's last fire before his death; SMG top 40+ m 350
    /// ms at its 0 %, 150 ms within 10-90 %; rifle top 20-40 m 100 ms) the cell is the set nearer today's rows (the mean
    /// gap of the 10-90 % deciles to `smg` / `rifle`'s draw at the cell's middle): the linear rule drops those bursts, a
    /// biased sample, and the current one holds a position, so neither is proven there and the bots change least:
    /// current for the SMG median 0-10 m and the rifle 0-10, 10-20 m and top 20-40 m; linear for the SMG top 0-10, both
    /// 10-20 m and top 40+ m (`pick_cells.py`, the other set beside each in the PR).
    pub fn humans() -> Self {
        let p = |at_m, q| HeldPoint { at_m, q };
        Self {
            rifle: HeldGroups {
                typical: vec![
                    p(6.8, [50, 150, 450, 600, 700, 800, 900, 1050, 1250, 1550, 1850, 2500, 3300]),
                    p(15.4, [50, 100, 300, 550, 650, 800, 900, 1100, 1350, 1650, 1900, 2550, 3550]),
                    p(28.8, [50, 100, 150, 250, 450, 650, 800, 950, 1200, 1600, 1950, 2600, 3300]),
                    // Capped upper tail at 40+ m for rev-80 shot-by-shot recoil climb.
                    p(49.7, [50, 50, 100, 150, 200, 300, 400, 500, 600, 700, 800, 900, 1000]),
                ],
                best: vec![
                    p(6.8, [50, 100, 150, 300, 500, 650, 800, 900, 1100, 1400, 1700, 1900, 3250]),
                    p(15.6, [50, 100, 200, 350, 500, 650, 800, 950, 1150, 1500, 1750, 2800, 3500]),
                    p(28.9, [50, 100, 150, 250, 500, 600, 700, 900, 1100, 1550, 1800, 2400, 3100]),
                    p(51.5, [50, 100, 100, 150, 200, 250, 300, 400, 450, 550, 650, 750, 850]),
                ],
            },
            smg: HeldGroups {
                typical: vec![
                    p(6.9, [50, 250, 500, 600, 700, 800, 900, 1050, 1200, 1500, 1800, 2450, 2850]),
                    p(15.2, [50, 200, 350, 500, 600, 750, 850, 1000, 1250, 1600, 1800, 2200, 3100]),
                    p(28.4, [50, 150, 300, 500, 600, 750, 850, 1050, 1250, 1600, 1850, 2350, 2900]),
                    p(50.8, [50, 100, 150, 250, 350, 450, 500, 600, 700, 800, 900, 1000, 1100]),
                ],
                best: vec![
                    p(6.6, [50, 300, 400, 500, 600, 750, 800, 950, 1250, 1550, 1800, 2200, 2500]),
                    p(14.8, [50, 250, 400, 500, 650, 750, 900, 1050, 1350, 1700, 2200, 2700, 2750]),
                    p(28.3, [50, 150, 350, 500, 600, 700, 850, 1000, 1300, 1600, 1900, 2500, 2850]),
                    p(52.4, [50, 100, 150, 200, 300, 350, 450, 500, 600, 700, 800, 900, 1000]),
                ],
            },
        }
    }

    fn groups(&self, class: AutoClass) -> &HeldGroups {
        match class {
            AutoClass::Smg => &self.smg,
            AutoClass::Rifle => &self.rifle,
        }
    }

    /// The quantiles ([`HELD_SHARES`]) of a burst's held ms at `distance` metres and `skill` (0 the median group, 1 the top
    /// tenth), never falling: each group's linear in distance between its points, then mixed by the skill one by one.
    pub fn deciles(&self, class: AutoClass, distance: f32, skill: f32) -> [f32; 13] {
        let groups = self.groups(class);
        let (typical, best) = (at_distance(&groups.typical, distance), at_distance(&groups.best, distance));
        std::array::from_fn(|k| mix((typical[k], best[k]), skill))
    }

    /// A burst's held ms at `distance` and `skill` for the uniform draw `u`: the mixed quantiles read at `u`, linear between
    /// the two shares around it.
    pub fn held_ms(&self, class: AutoClass, distance: f32, skill: f32, u: f32) -> f32 {
        let q = self.deciles(class, distance, skill);
        let u = u.clamp(0.0, 1.0);
        let k = HELD_SHARES[1..].iter().position(|&share| u <= share).unwrap_or(HELD_SHARES.len() - 2);
        let (s0, s1) = (HELD_SHARES[k], HELD_SHARES[k + 1]);
        q[k] + (q[k + 1] - q[k]) * (u - s0) / (s1 - s0)
    }

    /// Each list has a point, its points in strictly rising `at_m` (finite, not negative), each point's deciles above 0 and
    /// never falling.
    pub fn valid(&self) -> bool {
        let list = |points: &[HeldPoint]| {
            !points.is_empty()
                && points.iter().all(|p| p.at_m.is_finite() && p.at_m >= 0.0 && p.q[0] > 0 && p.q.windows(2).all(|w| w[0] <= w[1]))
                && points.windows(2).all(|w| w[0].at_m < w[1].at_m)
        };
        [&self.smg, &self.rifle].iter().all(|g| list(&g.typical) && list(&g.best))
    }
}

impl Default for HumanBursts {
    fn default() -> Self {
        Self::humans()
    }
}

/// One group's deciles at `distance`: linear between the two points around it, the nearest point's beyond the ends.
fn at_distance(points: &[HeldPoint], distance: f32) -> [f32; 13] {
    let as_f32 = |p: &HeldPoint| p.q.map(|v| v as f32);
    match points.iter().position(|p| distance <= p.at_m) {
        Some(0) => as_f32(&points[0]),
        Some(i) => {
            let (a, b) = (&points[i - 1], &points[i]);
            let t = (distance - a.at_m) / (b.at_m - a.at_m);
            std::array::from_fn(|k| mix((a.q[k] as f32, b.q[k] as f32), t))
        }
        None => points.last().map_or([0.0; 13], as_f32),
    }
}

/// [range-fire] The bursts begun by bots, as the match-end line (`the bots' bursts: ...`): by class (SMG, rifle) and routes'
/// band (0-10, 10-20, 20-40, 40+ m, a tally's bins only): bursts drawn from the humans' deciles, of them taps, their planned
/// ms summed; bursts drawn from the best players' rows (the switch off); and the pull against the kick in effect, summed in
/// thousandths over every burst begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BurstStats {
    pub human: [[u32; 4]; 2],
    pub taps: [[u32; 4]; 2],
    pub planned_ms: [[u64; 4]; 2],
    pub rows: [[u32; 4]; 2],
    pub pull_milli: u64,
    pub bursts: u32,
    /// The bursts that fired, by class and band, and their realised length summed, ms: from the first tick to the last tick
    /// the trigger was pressed, one tick (50 ms) more. The bot also stops on its own reasons (the target dead or hidden, the
    /// magazine out), which the humans' held time already holds: the planned ms against these shows the gap.
    pub realised: [[u32; 4]; 2],
    pub realised_ms: [[u64; 4]; 2],
}

/// [measure] [range-fire] A burst begun and not yet ended ([`BurstStats::realise`]): its class (0 SMG, 1 rifle), band, first
/// tick, and the last tick the trigger was pressed in it (none yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenBurst {
    pub class: usize,
    pub band: usize,
    pub first: u32,
    pub last: Option<u32>,
}

/// [TR2] [measure] With `tracing`: the burst being fired at one target, for one trace record when it ends
/// ([`Reflex::take_fired_notes`]). It ends at the first decided tick with the trigger up more than a tick after its last
/// press, at a press at another target or by another path, or after a gap of more than [`FIRED_GAP_MS`] between presses.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FiredBurst {
    place: Place,
    target: Place,
    distance: f32,
    class: WeaponClass,
    /// `seen`, `through` or `suppress`: the path that fired it.
    how: &'static str,
    /// `seen` only: the aim sprayed at his last seen point, the server's clouds hiding him.
    smoke: bool,
    first: u32,
    last: u32,
    presses: u32,
    rounds: u32,
}

/// [TR2] Presses further apart than this, ms, are two bursts (one decided tick missed is the same burst).
const FIRED_GAP_MS: u32 = 100;

impl FiredBurst {
    /// The trace record: `t` the first press, `fired` what it was (`hold_ms` as [`BurstStats::realise`]: first to last
    /// press and a tick).
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "t": self.first,
            "bot": self.place,
            "fired": {
                "target": self.target,
                // In f64: an f32 tenth (31.4) reads 31.399999618530273 in the JSON.
                "distance": (f64::from(self.distance) * 10.0).round() / 10.0,
                "rounds": self.rounds,
                "presses": self.presses,
                "hold_ms": self.last.saturating_sub(self.first) + 50,
                "class": format!("{:?}", self.class),
                "how": self.how,
                "smoke": self.smoke,
            }
        })
    }
}

impl BurstStats {
    /// The tally's bin of `distance`: routes' bands.
    pub fn band(distance: f32) -> usize {
        [10.0, 20.0, 40.0].iter().filter(|&&edge| distance >= edge).count()
    }

    /// A burst ended: when it fired, its realised length.
    pub fn realise(&mut self, open: OpenBurst) {
        if let Some(last) = open.last {
            self.realised[open.class][open.band] += 1;
            self.realised_ms[open.class][open.band] += u64::from(last.saturating_sub(open.first) + 50);
        }
    }

    pub fn add(&mut self, other: &Self) {
        let add = |a: &mut [[u32; 4]; 2], b: &[[u32; 4]; 2]| a.iter_mut().flatten().zip(b.iter().flatten()).for_each(|(a, b)| *a += b);
        add(&mut self.human, &other.human);
        add(&mut self.taps, &other.taps);
        add(&mut self.rows, &other.rows);
        add(&mut self.realised, &other.realised);
        self.planned_ms.iter_mut().flatten().zip(other.planned_ms.iter().flatten()).for_each(|(a, b)| *a += b);
        self.realised_ms.iter_mut().flatten().zip(other.realised_ms.iter().flatten()).for_each(|(a, b)| *a += b);
        self.pull_milli += other.pull_milli;
        self.bursts += other.bursts;
    }

    /// `smg [h/t/ms ...] rifle [...] rows [...] pull mean`: per band, bursts from the humans' deciles / taps / mean planned ms.
    pub fn line(&self) -> String {
        let class = |c: usize| {
            (0..4)
                .map(|b| {
                    let n = self.human[c][b];
                    let mean = if n == 0 { 0 } else { self.planned_ms[c][b] / u64::from(n) };
                    format!("{n}/{}/{mean}", self.taps[c][b])
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let realised = |c: usize| {
            (0..4)
                .map(|b| {
                    let n = self.realised[c][b];
                    format!("{n}/{}", if n == 0 { 0 } else { self.realised_ms[c][b] / u64::from(n) })
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let pull = if self.bursts == 0 { 0.0 } else { self.pull_milli as f64 / 1000.0 / f64::from(self.bursts) };
        format!(
            "human bursts/taps/mean ms by band 0-10 10-20 20-40 40+: smg [{}] rifle [{}]; from the rows (switch off, or a class with no human data: machine gun, automatic pistol or shotgun): smg {:?} rifle {:?}; realised bursts/mean ms (first to last press): smg [{}] rifle [{}]; pull in effect mean {pull:.3} over {} bursts",
            class(0),
            class(1),
            self.rows[0],
            self.rows[1],
            realised(0),
            realised(1),
            self.bursts
        )
    }
}

/// How the bots fire each kind of weapon ([`super::guns::Handling`], read
/// from the weapon's config), from the best players of the 631 recorded
/// matches of 6+ players of 2026-10-16..22 (`player_bots_weapons.md` §3,
/// §4: the trigger runs that hurt one enemy, his distance from the
/// uploaded worlds).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FireTuning {
    /// Submachine guns' bursts by distance: held long to 35 m (top
    /// players' holds 600-800 ms median, taps 9-21 %), more taps at 35-60
    /// m (36 %) and most beyond (65 %): the matches after weapon balance 1
    /// (revision 21, 2026-10-18), which cut the SR-2M's and the PP-2000's
    /// rate of fire; before it they held to 60 m.
    pub smg: Vec<BurstRow>,
    /// Rifles' and machine guns' bursts: held to 35 m (700 ms, taps 15-19
    /// %), then a third taps at 35-60 m and most beyond 60 m (36 %, 61 %;
    /// median 500 and 150 ms).
    pub rifle: Vec<BurstRow>,
    /// The pause after a burst is drawn from the best players' quartiles for the target's distance (inverse CDF through the floor,
    /// `q1`, the median, `q3` and the top) instead of `aim.pause_ms`'s flat draw, at the distances the rows cover.
    pub burst_pause: BurstPause,
    /// [range-fire] A burst's length drawn from the live humans' bursts by class, distance and skill ([`HumanBursts`]).
    pub burst_human: HumanBursts,
    /// A tap's hold, ms.
    pub tap_ms: (u32, u32),
    /// A one-round weapon without a bolt (marksman rifles, pistols,
    /// semi-automatic shotguns): pressed again this long after its cycle,
    /// by distance (top players: +30 ms within 20 m, +100 at 20-35, +200
    /// at 35-60, +500 beyond, medians).
    pub semi_wait: Vec<WaitRow>,
    /// A bolt action: after the shot and the bolt, the sights brought
    /// back on him before the next press, ms (top players: 0.6 / 1.1 /
    /// 1.9 s past the config's cycle; nobody presses within 0.4 s of it).
    pub bolt_reaim_ms: (u32, u32),
    /// A bolt action that side-steps between shots stands still this long
    /// before its next press, ms (a choice: the press is aimed).
    pub bolt_still_ms: u32,
    /// Two barrels: the second press this long after the cycle, ms (top
    /// players: 300-350 ms press to press against a 250 ms cycle).
    pub barrels_wait_ms: (u32, u32),
    /// A bolt action fires out to this, metres (top players hit at 52 /
    /// 80 / 96 m with the SV-98); any other weapon to `AimTuning::range_m`.
    pub bolt_range_m: f32,
    /// Crouched to fire at a target, drawn per target (share of the top
    /// players' fire ticks crouched): automatic weapons 16 %, machine guns
    /// (category 16) 36 %, marksman rifles (one round a press, category 8
    /// or 13) 32 %, pistols and shotguns 10-18 %.
    pub crouch_auto: f32,
    pub crouch_machine_gun: f32,
    pub crouch_marksman: f32,
    pub crouch_other: f32,
    /// Side-steps while it fires at a target, drawn per target, with a bolt
    /// action or a marksman rifle (top players: a side key on 51 % of their
    /// fire ticks with either; 75-84 % with automatic weapons, which always
    /// side-step).
    pub strafe_bolt: f32,
    pub strafe_marksman: f32,
}

impl Default for FireTuning {
    fn default() -> Self {
        let burst = |up_to_m, tap_chance, hold_ms| BurstRow {
            up_to_m,
            tap_chance,
            hold_ms,
        };
        let wait = |up_to_m, extra_ms| WaitRow { up_to_m, extra_ms };
        Self {
            smg: vec![
                burst(20.0, 0.11, (400, 1_150)),
                burst(35.0, 0.2, (450, 1_350)),
                burst(60.0, 0.36, (450, 1_500)),
                burst(f32::MAX, 0.65, (300, 900)),
            ],
            rifle: vec![
                burst(20.0, 0.16, (400, 1_200)),
                burst(35.0, 0.19, (400, 1_200)),
                burst(60.0, 0.36, (300, 1_100)),
                burst(f32::MAX, 0.61, (250, 650)),
            ],
            burst_pause: BurstPause::players(),
            burst_human: HumanBursts::humans(),
            tap_ms: (100, 200),
            semi_wait: vec![
                wait(20.0, (0, 150)),
                wait(35.0, (30, 210)),
                wait(60.0, (110, 500)),
                wait(f32::MAX, (280, 1_000)),
            ],
            bolt_reaim_ms: (600, 1_700),
            bolt_still_ms: 300,
            barrels_wait_ms: (50, 300),
            bolt_range_m: 120.0,
            crouch_auto: 0.16,
            crouch_machine_gun: 0.35,
            crouch_marksman: 0.3,
            crouch_other: 0.15,
            strafe_bolt: 0.5,
            strafe_marksman: 0.5,
        }
    }
}

/// A marksman rifle: one round a press, of the rifle or marksman class.
fn marksman(gun: &Gun) -> bool {
    gun.handling == Handling::Semi
        && matches!(gun.class, WeaponClass::Rifle | WeaponClass::Marksman)
}

impl FireTuning {
    /// The class of `gun` the bots go by (from the game data).
    pub fn class_of(&self, gun: &Gun) -> WeaponClass {
        gun.class_for(true)
    }

    /// The bursts' table `gun` takes: the data class'.
    pub fn auto_class(&self, gun: &Gun, _legacy: AutoClass) -> AutoClass {
        gun.class.auto_class()
    }

    /// An automatic weapon's next burst at `distance` metres, ms: a tap or
    /// a hold.
    pub fn burst_ms(
        &self,
        class: AutoClass,
        distance: f32,
        fallback: (u32, u32),
        rng: &mut Rng,
    ) -> u32 {
        let rows = match class {
            AutoClass::Smg => &self.smg,
            AutoClass::Rifle => &self.rifle,
        };
        let draw =
            |range: (u32, u32), rng: &mut Rng| rng.range(range.0 as f32, range.1 as f32) as u32;
        match rows
            .iter()
            .find(|row| distance <= row.up_to_m)
            .or(rows.last())
        {
            Some(row) if rng.unit() < row.tap_chance => draw(self.tap_ms, rng),
            Some(row) => draw(row.hold_ms, rng),
            None => draw(fallback, rng),
        }
    }

    /// The pause after an automatic weapon's burst at `distance` metres, ms, from the best players' quartiles (`burst_pause`), or none
    /// (off, or a distance no row covers: the flat `aim.pause_ms`). Inverse CDF, linear between the floor (0), `q1` (.25), the median
    /// (.5), `q3` (.75) and the top (1).
    pub fn pause_ms(&self, class: AutoClass, distance: f32, rng: &mut Rng) -> Option<u32> {
        let pause = &self.burst_pause;
        let rows = match class {
            AutoClass::Smg => &pause.smg,
            AutoClass::Rifle => &pause.rifle,
        };
        let row = rows.iter().rev().find(|row| distance >= row.from_m)?;
        let at = [
            (0.0, pause.floor_ms as f32),
            (0.25, row.q[0] as f32),
            (0.5, row.q[1] as f32),
            (0.75, row.q[2] as f32),
            (1.0, pause.top_ms as f32),
        ];
        let u = rng.unit();
        let hi = at.iter().position(|&(p, _)| u < p).unwrap_or(at.len() - 1).max(1);
        let ((p0, v0), (p1, v1)) = (at[hi - 1], at[hi]);
        Some((v0 + (v1 - v0) * (u - p0) / (p1 - p0)).max(pause.floor_ms as f32) as u32)
    }

    /// A one-round weapon's wait after its cycle before the next press at
    /// `distance` metres, ms.
    pub fn wait_ms(&self, gun: &Gun, distance: f32, rng: &mut Rng) -> u32 {
        let draw =
            |range: (u32, u32), rng: &mut Rng| rng.range(range.0 as f32, range.1 as f32) as u32;
        match gun.handling {
            Handling::Bolt => draw(self.bolt_reaim_ms, rng),
            Handling::Barrels => draw(self.barrels_wait_ms, rng),
            Handling::Semi => self
                .semi_wait
                .iter()
                .find(|row| distance <= row.up_to_m)
                .or(self.semi_wait.last())
                .map_or(0, |row| draw(row.extra_ms, rng)),
            Handling::Burst(_) => 0,
        }
    }

    /// The chance it crouches to fire at a target with `gun`
    /// (`sniper` for a bolt action).
    pub fn crouch_chance(&self, gun: &Gun, sniper: f32) -> f32 {
        match gun.handling {
            Handling::Bolt => sniper,
            Handling::Burst(_) if self.class_of(gun) == WeaponClass::MachineGun => {
                self.crouch_machine_gun
            }
            Handling::Burst(_) => self.crouch_auto,
            _ if marksman(gun) => self.crouch_marksman,
            _ => self.crouch_other,
        }
    }

    /// The chance it side-steps while it fires at a target with `gun`.
    pub fn strafe_chance(&self, gun: &Gun) -> f32 {
        match gun.handling {
            Handling::Bolt => self.strafe_bolt,
            _ if marksman(gun) => self.strafe_marksman,
            _ => 1.0,
        }
    }
}

impl Default for CombatTuning {
    fn default() -> Self {
        Self {
            wounded_bonus_m: 20.0,
            duel_ms: 3_000,
            punish_m: 25.0,
            punish_heard_m: 12.5,
            punish_window_ms: 1_500,
            punish_ms: 1_500,
            punish_chance: 0.8,
            hit_drop: 0.03,
            hide_m: (2.0, 10.0),
            hide_wait_ms: (1_000, 2_000),
            hide_give_up_ms: 4_000,
            peek_m: (2.0, 8.0),
            repeek_min_deg: 15.0,
            repeek_min_m: 4.0,
            peek_ms: 4_000,
            band_pistol: (0.0, 20.0),
            band_smg: (10.0, 35.0),
            band_shotgun: (5.0, 25.0),
            band_rifle: (15.0, 50.0),
            band_sniper: (40.0, 95.0),
            keep_from_shotgun_m: 15.0,
            close_on_sniper_m: 30.0,
            band_slack_m: 3.0,
            band_step_m: 6.0,
            spot_cooldown_ms: 3_000,
            spot_again_ms: 15_000,
            spot_within_deg: 8.0,
            spot_chance: 1.0,
            grenades: 2,
            grenade_roll_ms: 4_000,
            // The habit of the live players (A159, "Measure, then match"): the bots with a frag throw 42 per 100 carrying
            // lives, the players 54.5; with the old 0.15 / 4.0 s / 12 m / 18 m they threw 8 (bench, v5, 56 pairs).
            grenade_chance: 0.6,
            grenade_m: (12.0, 27.0),
            grenade_hold: HoldDraw::humans(),
            smoke_hold_ms: HUMAN_SMOKE_HOLD_MS,
            grenade_within_deg: 6.0,
            grenade_friend_m: arc::Grenade::bots().half_health_m(),
            grenade_lead_s: 2.5,
            grenade_look_after_ms: 300,
            grenade_land_m: 10.0,
            grenade_wall_m: 10.0,
            grenade_off_m: 8.0,
            grenade_places: 3,
            grenade_track_ms: 4_000,
            grenade_track_gap_ms: 500,
            grenade_track_error_m: 8.0,
            grenade_track_chance: 0.45,
            grenade_at_held: 1.0,
            grenade_search_off_m: 5.0,
            grenade_search_traces: 12,
            grenade_claim_m: 8.0,
            grenade_claim_ms: 6_000,
            grenade_give_up_ms: 1_500,
            grenade_push_ms: (1_500, 3_500),
            grenade_push_after_ms: 300,
            held_speed: 0.3,
            held_memory_ms: 5_000,
            camp_ms: 8_000,
            camp_m: 3.0,
            trade_ms: 3_000,
            trade_m: 40.0,
            reload_idle_ms: 400,
            reload_some_share: 0.4,
            press_ms: 100,
            press_gap_ms: 50,
            recoil_pull: 1.0,
            recoil_pull_low: 0.78,
            ads_near_m: 10.0,
            ads_near_chance: 0.85,
            aim_in_margin_ms: 50,
            hip_cone_share: 0.58,
            aim_carry_ms: LOST_MS,
            range_floor_rifle_m: 65.0,
            range_floor_smg_m: 40.0,
            range_floor_shotgun_m: 49.0,
            range_floor_pistol_m: NO_FLOOR_M,
            range_floor_mg_m: NO_FLOOR_M,
            range_floor_marksman_m: 74.0,
            range_floor_bolt_m: 105.0,
            body_half_m: 0.25,
            strafe_run_ms: (250, 700),
            strafe_still_chance: 0.5,
            strafe_still_ms: (150, 450),
            sniper_crouch_chance: 0.25,
            fire: FireTuning::default(),
            worth: super::worth::WorthTuning::default(),
            switch_share: 0.65,
            switch_near_m: 25.0,
            switch_margin_m: 5.0,
            sights_up: SightsUpWindow::default(),
            gate_from_client: ClientGate { sprint_out_ms: 300, jump_ms: 1_200 },
            lead_most_ms: 300,
            settle_k: 1.0,
            settle_k_low: 2.0,
            settle_max_wait_ms: 5_000,
            threat_shot_ms: 1_000,
            threat_heard_m: 25.0,
            // Half the sense's view (`SenseTuning::view_deg`).
            threat_off_deg: 45.0,
            threat_ms: 1_000,
            threat_again_ms: 1_500,
            threat_match_m: 6.0,
            sound_ms: 1_000,
            sound_again_ms: 1_500,
            glance_heard_m: 10.0,
            glance_heard_share: 0.5,
            glance_told_fresh_ms: 3_000,
            glance_told_every_ms: 4_000,
            glance_ms: 1_000,
            hit_bearing_error_deg: 8.0,
            hit_shot_ms: 3_000,
            hit_aim_deg: 8.0,
            hit_match_deg: 15.0,
            hit_cover_m: 30.0,
            fire_through_ms: 750,
            fire_through_share: 0.8,
            fire_through_gap_ms: 1_000,
            hit_look_m: 30.0,
            hit_told_m: 40.0,
            still_wait_ms: (2_000, 4_000),
            outranged_aimed_deg: 180.0,
            outranged_hit_share: 1.0 / 3.0,
        }
    }
}

impl CombatTuning {
    /// [PR C] The players' floor of a weapon class ([`Gun::class`]).
    pub fn range_floor_m(&self, class: &str) -> f32 {
        match class {
            "smg" => self.range_floor_smg_m,
            "shotgun" => self.range_floor_shotgun_m,
            "pistol" => self.range_floor_pistol_m,
            "mg" => self.range_floor_mg_m,
            "marksman" => self.range_floor_marksman_m,
            "bolt" => self.range_floor_bolt_m,
            _ => self.range_floor_rifle_m,
        }
    }

    /// [PR C] The trigger's range with `gun` in hand, under the ceiling `ceiling_m`.
    pub fn fire_range_m(&self, gun: &Gun, ceiling_m: f32) -> f32 {
        self.range_floor_m(self.fire.class_of(gun).name()).min(ceiling_m)
    }

    /// [FT1] The distance an enemy's hit must come from to outrange a bot with `gun` in hand ([`OutrangedFact::HitMe`]):
    /// the reach players of its weapon class land hits at ([`players_hit_reach_m`]), or `range_m` (its trigger's range now)
    /// where that is longer or the class has no measured reach.
    pub fn hit_reach_m(&self, gun: &Gun, range_m: f32) -> f32 {
        players_hit_reach_m(self.fire.class_of(gun)).map_or(range_m, |reach_m| reach_m.max(range_m))
    }

    pub fn band(&self, kind: WeaponKind) -> (f32, f32) {
        match kind {
            WeaponKind::Pistol => self.band_pistol,
            WeaponKind::Smg => self.band_smg,
            WeaponKind::Shotgun => self.band_shotgun,
            WeaponKind::Rifle => self.band_rifle,
            WeaponKind::Sniper => self.band_sniper,
        }
    }
}

/// [PR C] A class with no players' range ([`CombatTuning::range_floor_m`]):
/// past every ceiling, so the ceiling holds.
pub const NO_FLOOR_M: f32 = 1_000.0;

/// Play 11: the distance band to an enemy, metres, by the bot's weapon
/// (`own`) and his (`enemy`): its own weapon's band, then an enemy shotgun
/// kept at `keep_from_shotgun_m` (by any weapon but a shotgun) and an enemy
/// sniper closed on to `close_on_sniper_m`, unless that leaves less than
/// 5 m of band (its own weapon wins). No band without its own weapon's kind.
pub fn preferred_band(
    own: Option<WeaponKind>,
    enemy: Option<WeaponKind>,
    tuning: &CombatTuning,
) -> Option<(f32, f32)> {
    let band = tuning.band(own?);
    let adjusted = match enemy {
        Some(WeaponKind::Shotgun) if own != Some(WeaponKind::Shotgun) => {
            (band.0.max(tuning.keep_from_shotgun_m), band.1)
        }
        Some(WeaponKind::Sniper) => (band.0, band.1.min(tuning.close_on_sniper_m)),
        _ => band,
    };
    Some(if adjusted.1 - adjusted.0 >= 5.0 {
        adjusted
    } else {
        band
    })
}

/// How long an outranging sniper sighting is remembered after losing sight, ms.
pub const OUTRANGED_MEMORY_MS: u32 = 5_000;

/// [smoke] A sniper that outranges the bot's held weapon (play 11's matchup):
/// who, where he was sensed, whether he was crouched *when sensed* (no live
/// posture read later), and the match clock at that sighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutrangedBy {
    pub who: Place,
    pub at: Vec3,
    pub crouched: bool,
    pub seen_at: u32,
}

/// [FT1] The shooter sensed at the bot's last hit ([`Reflex::threats`]: the nearest enemy heard firing or seen at it, the
/// seen target too), and the think of that hit, ms.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HitBy {
    who: Place,
    at: u32,
    /// Where it sensed him at the hit.
    from: Vec3,
    /// [FT1] How far that was from the bot at the hit, metres (3D): where the hit came from ([`outranged_fact`]'s reach).
    at_m: f32,
    /// [FT1] The share of his full shot the hit took ([`EnemyShot::share_of`]): what the bot's pools lost at it over what
    /// his whole shot takes from them at that distance through its armour on the box it met. `None`: his weapon not known.
    share: Option<f32>,
}

impl HitBy {
    /// [FT1] The hit the bot goes by after a new one, `new` (made at `now` by [`Reflex::threats`]): a new hit of the same
    /// shooter within [`OUTRANGED_MEMORY_MS`] whose share of his shot is under `min_share` (a graze) does not put itself
    /// over one before that was at least that (a hit that reached), which is kept as it was, its time too. A new hit that
    /// counts takes its place, with its own time. A weapon not known (`share` `None`) counts as a whole shot
    /// ([`outranged_fact`]).
    fn kept(before: Option<Self>, new: Option<Self>, now: u32, min_share: f32) -> Option<Self> {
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
enum Sights {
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
struct LatestHit {
    who: Place,
    at: u32,
}

/// [FT2] A target choice the rule changed ([`Reflex::choose`]): the worth's pick it passed over, the nearer enemy with
/// the bot in his sights it passed him over for and how, and how the one taken has the bot in his sights (`None`: he
/// does not; a third enemy nearer than the worth's pick).
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldOff {
    by_worth: Place,
    nearer: (Place, Sights),
    taken_sights: Option<Sights>,
}

/// [FT2] How far, radians in `[0, π]`, a man at `him` whose view is `yaw` looks off the line from him to `me`.
fn looks_off(yaw: f32, him: Vec3, me: Vec3) -> f32 {
    wrap(yaw - bearing(him, me)).abs()
}

/// [FT1] What an enemy beyond the bot's fire range did that shows he reaches it from there: the outranged rule by the fact,
/// not only by the enemy's weapon kind. An enemy beyond the trigger's range with the weapon in hand
/// ([`CombatTuning::fire_range_m`]) who hit the bot lately from past the reach players of its weapon class land hits at
/// ([`CombatTuning::hit_reach_m`]) with a real share of his shot, or who stands on a kill spot of his the team holds with a kill from
/// beyond that range, is not stepped in at (play 11); the bot breaks his sight with no peek back, and a hide from a hit drops
/// its peek. A man who is only far, and has shown nothing, is stepped in at as before. Always on (no switch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutrangedFact {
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
    /// He stands on a kill spot of his the team holds ([`super::threat::HeldLine`], within [`super::threat::MERGE_M`] of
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
pub fn players_hit_reach_m(class: super::guns::WeaponClass) -> Option<f32> {
    use super::guns::WeaponClass;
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

/// [FT1] The longest kill of a held kill spot, metres: its reach is the longest kill plus [`super::threat::REACH_PLUS_M`]
/// (`ThreatSpots::died`), at least [`super::threat::REACH_FLOOR_M`]; a reach at the floor gives a kill shorter than any
/// weapon's fire range, so it never outranges.
fn longest_kill_m(line: &super::threat::HeldLine) -> f32 {
    line.reach_m - super::threat::REACH_PLUS_M
}

/// [FT1] A bot's health pools at two thinks, the hit (or hits) between them: what each pool lost, by the body data's names
/// ([`super::pools::Pools::by_part`]'s indexes into `survarium::v026g::damage::human`'s parts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoolsHit {
    pub before: super::pools::Pools,
    pub after: super::pools::Pools,
}

impl PoolsHit {
    /// The pool named `pool` (its value before, its loss); `None`: not a pool the bot keeps.
    fn pool(&self, pool: &str) -> Option<(f32, f32)> {
        let parts = &survarium::v026g::damage::human().parts;
        let index = parts.iter().position(|part| part.name == pool)?;
        let value = |pools: &super::pools::Pools| pools.by_part().iter().find(|(i, _)| *i == index).map(|&(_, v)| v);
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
        self.pool(pool).is_some_and(|(before, lost)| lost > 0.0 || before <= super::pools::LIMB_BROKEN)
    }
}

/// [FT1] An enemy's weapon in hands and the ammunition it fires, from the game data: what his shots carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyShot {
    weapon: &'static survarium::v026g::weapons::WeaponParams,
    ammo: &'static survarium::v026g::damage::AmmoParams,
}

impl EnemyShot {
    /// The weapon in kit slot `slot` of kit `kit` of `profile`, with the ammunition of the slot after it (the weapon's first
    /// ammo slot: 8 for 7, 11 for 10) when it fits the weapon. `None`: no weapon there, no ammunition of it, or items the
    /// data does not know.
    pub fn of_profile(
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
    pub fn named(weapon: &str, ammo: &str) -> Option<Self> {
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
    pub fn full_on(&self, d: f32, armor: f32) -> f32 {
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
    pub fn share_of(&self, d: f32, hit: &PoolsHit, armour: &dyn Fn(&str) -> f32) -> f32 {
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
fn outranged_fact(
    (who, him, d): (Place, Vec3, f32),
    (fire_range_m, hit_reach_m): (f32, f32),
    (hit_by, min_share): (Option<HitBy>, f32),
    held: &[super::threat::HeldLine],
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
        .filter(|line| line.shooter == who && line.kills > 0 && line.at.distance_xz(him) <= super::threat::MERGE_M)
        .map(longest_kill_m)
        .filter(|&kill_m| kill_m > fire_range_m)
        .max_by(f32::total_cmp)
        .map(|kill_m| OutrangedFact::KilledFromThere { kill_m })
}

/// How the world reported hits on this bot to [`Reflex`]: either filtered by
/// `[Gap 14]` [`super::hit_kind::HitKind`] (enemy combat hits only, excluding
/// zone/anomaly/fall/bleed damage), or unfiltered (unit tests or worlds with
/// no statistics, where a drop in `me.health` counts as a hit).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitSource {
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
pub struct CombatTempo {
    /// True while this bot is actively executing a `Push::Commit` or `TdmStrike::Commit`.
    pub in_push_commit: bool,
    /// True while a living teammate is fighting the same target (via team `fighting` callouts).
    pub mate_fighting_same: bool,
    /// True while the current target is a `HeldLine` shooter in a post-frag flush window.
    pub target_flushed: bool,
    /// True while the current target has an active fair [`super::know::VulnerableCue`].
    pub target_vulnerable: bool,
    /// Enemy player pinned by this bot while teammates flank/push (O(1) role cue for `suppress_edge`).
    pub pinning_target: Option<Place>,
    /// `MatchSignals::behind_late()` in `[0.0, 1.0]`.
    pub behind_late: f32,
    /// Remaining match time in seconds (from HUD).
    pub time_left_s: f32,
}

/// Fast cover dwell during a committed push/strike or paired duel on the same target: halves the
/// passive `(1000, 2000) ms` hide to `(450, 900) ms` while keeping `repeek_min_deg = 15°`.
const URGENT_HIDE_WAIT_MS: (u32, u32) = (450, 900);
/// Very short cover dwell when pressing a fair enemy vulnerability cue (`Reload`/`Use`/`PinPull`/`Switch`).
const VULN_HIDE_WAIT_MS: (u32, u32) = (200, 450);
/// Paired urgency finish pressure bounds (when global `worth.push_m` is `0.0`).
const PAIRED_FINISH_BEHIND_LATE: f32 = 0.4;
const PAIRED_FINISH_MATE_M: f32 = 20.0;
const PAIRED_FINISH_PUSH_M: f32 = 18.0;
const PAIRED_FINISH_PUSH_MS: u32 = 4_000;
/// Missing health share (`Wounds::hurt`) corresponding to estimated remaining `health <= 0.55`.
const PAIRED_FINISH_HURT: f32 = 0.45;
const PAIRED_FINISH_HELD_KILLS: usize = 2;
const PAIRED_FINISH_HELD_NEAR_M: f32 = 8.0;

fn hide_wait_range(c: &CombatTuning, tempo: CombatTempo) -> (u32, u32) {
    if tempo.target_vulnerable {
        (
            c.hide_wait_ms.0.min(VULN_HIDE_WAIT_MS.0),
            c.hide_wait_ms.1.min(VULN_HIDE_WAIT_MS.1),
        )
    } else if tempo.in_push_commit || tempo.mate_fighting_same || tempo.target_flushed {
        (
            c.hide_wait_ms.0.min(URGENT_HIDE_WAIT_MS.0),
            c.hide_wait_ms.1.min(URGENT_HIDE_WAIT_MS.1),
        )
    } else {
        c.hide_wait_ms
    }
}

/// Deterministic-varied anti-pre-aim crouch-peek duration in `[450, 700]` ms for first contact
/// against an active `HeldLine` shooter (zero extra RNG draws).
fn anti_preaim_duration_ms(me: Place, target: Place, now: u32) -> u32 {
    let hash = (me as u32)
        .wrapping_mul(2_654_435_761)
        ^ (target as u32).wrapping_mul(2_246_822_519)
        ^ (now / 500);
    450 + (hash % 251)
}

/// What the reflex reads at a think besides the bot and its memory.
#[derive(Clone, Copy)]
pub struct Situation<'a> {
    pub view: &'a MatchView,
    /// The map's spots (play 7); none before the map is ready.
    pub tactics: Option<&'a Tactics>,
    /// The team's danger spots (play 21).
    pub team: Option<&'a TeamKnowledge>,
    /// The bot's map side (spots off their spawn area).
    pub side: Option<i32>,
    /// Its trade partner (play 21).
    pub partner: Option<Place>,
    /// Its own weapon 1's kind (play 11).
    pub weapon: Option<WeaponKind>,
    /// Every place's weapon 1 kind, by place, where known (play 11).
    pub weapons: &'a [Option<WeaponKind>],
    /// [FT1] Every place's weapon in hands and its ammunition, by place, where known ([`EnemyShot`]): what share of his
    /// full shot a hit took.
    pub shots: &'a [Option<EnemyShot>],
    /// [FT1] The bot's own health pools from its last world, where known; none: the body pool alone (`PlaceView::health`).
    pub pools: Option<super::pools::Pools>,
    /// [FT1] The bot's own `ranged` armour on a hit box, by the box's name (its kit in use's worn items).
    pub armour: &'a dyn Fn(&str) -> f32,
    /// [G3] The way out of a grenade's blast the bot will take, when the
    /// avoidance is on (`grenade_avoid`); none: no throw is made inside the
    /// floor.
    pub retreat: Option<Retreat>,
    /// What the bot's danger tests of cover go by (`Tuning::cover.rule()`): the hide spot is out of the enemy's
    /// fire, not only out of his sight.
    pub cover: Option<super::tuning::CoverRule>,
    /// `[Gap 14]` Combat-hit telemetry source for `hit` / `hit_at`.
    pub hit_source: HitSource,
    /// Fair match-tempo cues (push commit, paired duel, behind-late urgency).
    pub tempo: CombatTempo,
}

/// No armour on any box ([`Situation::of`]).
fn no_armour(_: &str) -> f32 {
    0.0
}

impl<'a> Situation<'a> {
    /// The view alone: no map, no team, no weapons.
    pub fn of(view: &'a MatchView) -> Self {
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
            retreat: None,
            cover: None,
            hit_source: HitSource::HealthFallback,
            tempo: CombatTempo::default(),
        }
    }
}

/// Why the reflex takes the legs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegsWhy {
    /// Play 5: at a reloading enemy.
    Punish,
    /// Play 7: out of his sight.
    BreakSight,
    /// Play 7: back from another angle.
    RePeek,
    /// Play 11: into the weapon's band.
    Range,
    /// Play 20: in after the grenade.
    AfterGrenade,
    /// Play 20: standing still from the press to the launch, for the throw
    /// leaves from where the thrower is then.
    Throwing,
    /// Play 20: bounded lateral step-out out of cover before throwing a frag.
    ThrowStep,
    /// A smoke throw: standing still from the turn to the launch, as [`Self::Throwing`]; with `smoke.throw_keeps_route`
    /// the route stays for the walk on after it.
    ThrowingSmoke,
    /// [A208 `smoke.wait_for_cloud`] Holding short of a crossing until a cloud hides it (`smoke::CloudWait`): the
    /// route stays for the walk on.
    WaitingForCloud,
    /// [pincer] Holding at a pincer's stage for the teammate coming in on the other bearing (`lane_draw::pincer`).
    PincerHold,
    /// A hurt enemy who broke sight: on his last place while he cannot mend
    /// ([`Reflex::finish`]); the push is this state, the enemy is its own.
    Finish(Place),
    /// Aimed in and firing: standing on its feet with the side step only ([`Gait::StandStrafe`]).
    Stand,
}

/// Why the side step is or is not held in an aimed fight, in ticks (the `gun_shots` topic's `strafe`, register #24); nothing
/// decides by them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrafeStats {
    /// Ticks aimed in on a target.
    pub ticks: u32,
    /// The side step is on a run (a side key held by it).
    pub running: u32,
    /// Between two runs (`strafe_still_chance`) with the step free to go.
    pub stopped: u32,
    /// This target was drawn not to be strafed at (`FireTuning::strafe_chance`: a bolt or marksman rifle).
    pub not_for_target: u32,
    /// The bolt action stands still for its shot.
    pub bolt_holds: u32,
    /// The legs are the reflex's own or run, and `strafe_walking` does not weave there.
    pub legs_no_weave: u32,
    /// The step away from a teammate in the line of fire.
    pub friend_away: u32,
    /// The gait was [`Gait::StandStrafe`].
    pub stand: u32,
}

/// [`CombatTuning::gate_from_client`] A jump key held this long is one press (the drive holds a jump `JUMP_HOLD_MS`).
const JUMP_PRESS_MS: u32 = 500;

/// [`CombatTuning::gate_from_client`]: the client's gates on the sights, as fx-grid read them from the 0.26g exe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClientGate {
    /// After the input that ends the sprint (the aim, the fire, the sprint let go), no sights and no shot until the sprint
    /// lexeme's end event (weapon+0x5EC back to 6, 0x2E25C0), ms: its 0.3 s blend (0x336628, const 0x921804; 0x3B6A90 times
    /// the event at the transition's start + the blend), every weapon, no config key. PROVEN (fx-grid round 2).
    pub sprint_out_ms: u32,
    /// After a jump's press, no sights and no shot through its clips, ms: the take-off clip 800 ms and the landing 400 ms
    /// (the clips PROVEN, the total LIKELY, for a standing jump; a moving one GUESS 1.2-1.35 s; a sprint's jump also keeps
    /// the sprint's gate). fx-grid round 2.
    pub jump_ms: u32,
}

impl Default for ClientGate {
    fn default() -> Self {
        Self { sprint_out_ms: 300, jump_ms: 1_200 }
    }
}

/// The nearest Heard or Told track sensed within `fresh_ms` and within `max_m` of `feet`, with the time it was sensed.
fn nearest_heard_or_told(memory: &Memory, feet: Vec3, now: u32, fresh_ms: u32, max_m: f32) -> Option<(Vec3, u32)> {
    memory
        .tracks()
        .iter()
        .filter(|t| matches!(t.source, Source::Heard | Source::Told { .. }))
        .filter(|t| now.saturating_sub(t.time) <= fresh_ms && t.at.distance_xz(feet) <= max_m)
        .min_by(|a, b| a.at.distance_xz(feet).total_cmp(&b.at.distance_xz(feet)))
        .map(|t| (t.at, t.time))
}

/// [fix-move, owner-16 rows 1-3] [`CombatTuning::sights_up`]'s last corner, from live players (`wsl-out/routes/hr12`: the AIM,
/// FIRE and JUMP key runs of 237 recordings of matches with humans only, at least 6 alive, and their 1 s worlds; script
/// `traces-20261028/fix-move/scripts/live_aim_before_contact_v1.py`, 29,841 first shots after 5 s without one).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SightsUpWindow {
    /// The enemy's place at most this far, m: 9 of 10 live humans' sights that were up at their first shot went up with the
    /// nearest enemy within 49.3 m (p90 of 22,489; p50 21.9 m). The bot's own weapon's shot reach still caps it.
    pub max_m: f32,
    /// A corner of the route ahead counts while it is within this long of the walk cap (`kin`: 3.5 m/s, PROVEN), ms: 9 of 10
    /// live humans' sights that were up at their first shot had gone up at most 1,558 ms before it (p50 435 ms).
    pub lead_ms: u32,
}

impl Default for SightsUpWindow {
    fn default() -> Self {
        Self { max_m: 49.3, lead_ms: 1_558 }
    }
}

/// The walk cap, m/s: `default.player` `walk_fwd` 3.71 (rev 76, `kin`).
const SIGHTS_WALK_MPS: f32 = mapdata::controller::jump::WALK_CAP_MS;

impl SightsUpWindow {
    /// How far along the route a corner counts, m.
    pub fn lead_m(self) -> f32 {
        self.lead_ms as f32 / 1000.0 * SIGHTS_WALK_MPS
    }
}

/// [fix-move] At most this many corners of the route ahead are tested for a sight of the heard place, each think (a ray each).
pub const SIGHTS_CORNERS: usize = 2;

/// [A393, fix-move] Where the sights-up enemy's place is in sight from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SightsFrom {
    /// The bot's eye now: he may show at once.
    Eye,
    /// A corner of the route within [`SightsUpWindow::lead_m`]: the last corner before he may show.
    Corner,
}

/// [A393, fix-move] The sights-up enemy the think picked ([`SightsUp::pick`]): his track's place, when it was sensed, until when
/// it counts (the memory's track lifetime), and where it is in sight from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightsUp {
    pub at: Vec3,
    pub sensed: u32,
    pub until: u32,
    pub from: SightsFrom,
}

impl SightsUp {
    /// The nearest Heard or Told track sensed within `fresh_ms` and within the window's `max_m` and `reach_m` (the bot's own
    /// weapon's shot reach) of the eye's feet, when its place (at the chest's height) is in sight of the eye or of one of the
    /// first [`SIGHTS_CORNERS`] corners of the route ahead within the window's lead (at the eye's height over the corner).
    /// `sees(from, to)` is the sight ray (the caller's budget; a ray refused is no sight).
    #[allow(clippy::too_many_arguments)]
    pub fn pick(
        memory: &Memory,
        eye: Vec3,
        feet: Vec3,
        corners: &[Vec3],
        (window, reach_m, fresh_ms): (SightsUpWindow, f32, u32),
        now: u32,
        mut sees: impl FnMut(Vec3, Vec3) -> bool,
    ) -> Option<SightsUp> {
        let (at, sensed) = nearest_heard_or_told(memory, feet, now, fresh_ms, reach_m.min(window.max_m))?;
        let target = at + Vec3::new(0.0, SIGHTS_CHEST_M, 0.0);
        let until = sensed.saturating_add(fresh_ms);
        if sees(eye, target) {
            sights_up_counts::picked(sights_up_counts::Pick::Eye);
            return Some(SightsUp { at, sensed, until, from: SightsFrom::Eye });
        }
        let up = eye.y - feet.y;
        let lead_m = window.lead_m();
        let mut walked = 0.0;
        let mut last = feet;
        for &corner in corners.iter().take(SIGHTS_CORNERS) {
            walked += last.distance_xz(corner);
            if walked > lead_m {
                break;
            }
            if sees(corner + Vec3::new(0.0, up, 0.0), target) {
                sights_up_counts::picked(sights_up_counts::Pick::Corner);
                return Some(SightsUp { at, sensed, until, from: SightsFrom::Corner });
            }
            last = corner;
        }
        sights_up_counts::picked(sights_up_counts::Pick::NotInSight);
        None
    }
}

/// The height the sights-up look is aimed at over the track's place, m (the reflex's look at a heard enemy, as before).
const SIGHTS_CHEST_M: f32 = 1.3;

/// [fix-move, owner-16 rows 1-3] Why the sights-up aim yields this tick ([`Reflex::set_sights_yield`], set by the driver from the
/// route ahead): the view goes along the walk, no aim key, so the body may sprint where its way needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SightsYield {
    /// A riser or a sprint climb of the route ahead (`Route::riser_ahead`): sprinted into.
    Riser,
    /// A route jump ahead, or the motor lined up for one or in it.
    Jump,
}

/// [fix-move] The sights-up counts: thinks that picked an enemy by where his place is in sight from, or found it in sight of
/// neither; ticks aimed by that pick; ticks it yielded by the reason.
pub mod sights_up_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Pick {
        Eye,
        Corner,
        NotInSight,
    }

    static PICKS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    static AIMED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    static YIELDS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn picked(pick: Pick) {
        PICKS[pick as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn aimed(from: super::SightsFrom) {
        AIMED[from as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn yielded(why: super::SightsYield) {
        YIELDS[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Picks [eye, corner, in sight of neither], aimed ticks [eye, corner], yielded ticks [riser, jump].
    pub fn counts() -> ([u64; 3], [u64; 2], [u64; 2]) {
        let load = |a: &AtomicU64| a.load(Ordering::Relaxed);
        (PICKS.each_ref().map(load), AIMED.each_ref().map(load), YIELDS.each_ref().map(load))
    }
}

/// The legs as the reflex wants them this tick, instead of the play's go,
/// pace and stance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Legs {
    pub at: Vec3,
    pub within_m: f32,
    /// Sprint where the way allows (firing still stops the sprint).
    pub run: bool,
    pub crouch: bool,
    pub why: LegsWhy,
}

/// [A324 measure] The kind of the reflex's last override on this thread (a bot's reflex tick runs just before its drive's): read by
/// the trap habit's count of looks called away (`traps::called`). Decisions are not touched.
#[cfg(test)]
pub mod last_look {
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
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

    pub fn set(over: &super::Override) {
        let kind = match over.look_at {
            Some(_) if over.glance => Kind::Glance,
            Some(_) if over.keys & super::key::AIM != 0 => Kind::Aimed,
            Some(_) => Kind::Look,
            None if over.legs.is_some() || over.fire => Kind::LegsOrFire,
            None => Kind::None,
        };
        LAST.with(|c| c.set(kind));
    }

    pub fn get() -> Kind {
        LAST.with(|c| c.get())
    }
}

/// What the reflex wants of the motor this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Override {
    /// Look at this point (the aim, with its error), instead of the play's
    /// look.
    pub look_at: Option<Vec3>,
    /// The yaw and pitch error added to the aim, radians.
    pub error: (f32, f32),
    /// Added to the tick's pitch turn as it is: the predicted rise of the
    /// view by the kick taken back (`recoil_pull`), radians.
    pub pull: f32,
    /// Hold fire this tick.
    pub fire: bool,
    /// The turn's time constant while aiming, seconds.
    pub turn_time_s: Option<f32>,
    /// Keys the reflex presses or holds this tick, OR'd into the decision:
    /// `SPOT` for one tick, `GRENADE` each tick until the throw starts,
    /// `AIM` while it watches a partner's death spot.
    pub keys: u32,
    /// The legs instead of the play's (`None`: the play's).
    pub legs: Option<Legs>,
    /// Play 11: the distance band to the target it prefers, metres (a hint
    /// for the plays; the reflex steps into it itself with `legs`).
    pub band_m: Option<(f32, f32)>,
    /// The side step (`key::LEFT` or `key::RIGHT`, or 0) the legs take
    /// while the bot stands to aim at a seen target; the caller presses it
    /// only where the ground that side is clear.
    pub strafe: u32,
    /// `strafe` is the step away from a teammate in the line of fire
    /// (`friend.away`), not the reflex's own run: the caller never turns it
    /// to the other side (that would step into him).
    pub strafe_away: bool,
    /// `look_at` is a glance at a heard shot (play 6, or a threat not
    /// made by a hit), not an aim: the caller keeps the play's look when
    /// the play uses something or carries (a glance there broke the use
    /// and slowed the carrier: the bench lost a third of its deliveries
    /// once play 6 ran again).
    pub glance: bool,
    /// The look's turn rate, yaw and pitch, radians a second, while it aims
    /// at a seen target (`turn_feed`): the motor's turn follows it.
    pub track: Option<(f32, f32)>,
    /// [A393, `traps.look_over_heard`] `look_at` is the sights-up aim at an enemy only heard or told of: his track's place and
    /// when it was sensed.
    pub heard_aim: Option<(Vec3, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Push {
    toward: Vec3,
    from: u32,
    until: u32,
    run: bool,
    why: LegsWhy,
}

/// What [`Reflex::break_sight`] came to (the heal's cover walk counts the reasons it did not walk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sought {
    /// A spot was found and the bot hides there.
    Began,
    /// Already hiding.
    Hiding,
    /// A push at an enemy's reload is on.
    Pushing,
    /// Not in a duel (no target and no hit within `duel_ms`).
    NotDuel,
    NoTactics,
    /// A carrier, or `hit_cover` off.
    Declined,
    /// No enemy it fights to hide from.
    NoEnemy,
    /// The ring of the search holds no spot hidden from him.
    NoSpot,
}

/// Why a heal press did or did not owe a cover walk, for the bench's counts (nothing decides by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealWhy {
    Walked,
    /// The think came more than `HEAL_WALK_LATE_MS` after the press.
    Late,
    Carrier,
    Throwing,
    /// The item's delay allows a walk shorter than the search's near edge.
    ShortReach,
    /// A known enemy within the wish's `enemy_m`.
    EnemyNear,
    Hiding,
    Pushing,
    NotDuel,
    NoTactics,
    NoEnemy,
    NoSpot,
}

/// The note of a heal press's walk: when the think made it, why, the nearest known enemy and the cover found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealNote {
    pub at: u32,
    pub why: HealWhy,
    /// The nearest known enemy (any track), m.
    pub enemy_m: Option<f32>,
    /// The distance to the spot walked to, m.
    pub cover_m: Option<f32>,
}

/// [reload in cover] A tactical reload due while a known enemy has a line of fire to the bot
/// ([`CombatTuning::reload_in_cover`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ReloadCover {
    /// None is due in a line, or the think has not come to it yet: the reload waits while a known enemy has the line.
    #[default]
    Free,
    /// On the way to a spot out of their fire, from this enemy's place: the reload begins there, or as soon as neither that
    /// place nor a known enemy's has the line. The place stays known on the way whatever its track's age (the way ends at
    /// the spot or with `hide_give_up_ms`).
    Going { who: Place, at: Vec3 },
    /// No spot, a carrier or a push: where it stands, as before.
    Here,
}

/// [reload in cover] [measure] What the rule did this life ([`CombatTuning::reload_in_cover`]); nothing decides by them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReloadCoverStats {
    /// Tactical reloads due in a known enemy's line of fire that went to cover first, found no spot (and reloaded where
    /// they stood), and kept their way (a carrier, a push).
    pub went: u32,
    pub no_spot: u32,
    pub kept_way: u32,
    /// Hides whose wait a reload under way made longer.
    pub held: u32,
    /// Ways to the cover of a tactical reload run with the view on the way.
    pub ran: u32,
}

/// Play 7's steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Cover {
    #[default]
    Open,
    Hiding {
        at: Vec3,
        enemy: Vec3,
        started: u32,
        arrived: Option<u32>,
        wait_ms: u32,
        /// Back at another angle after the wait (else only the wait).
        repeek: bool,
    },
    Peeking {
        at: Vec3,
        until: u32,
    },
}

/// [play 20] The bots' grenade's fuse (`loadouts::BOT_GRENADE`'s
/// `ttl_ms`, from the throw to the blast), ms; none without its config,
/// and then no throw.
fn grenade_fuse_ms() -> Option<u32> {
    survarium::v026g::weapons::grenade_named(survarium::v026g::loadouts::BOT_GRENADE.name)
        .map(|g| g.ttl_ms)
}

/// [play 20] A teammate of `me` within `grenade_friend_m` of `at`, now or
/// on his way there: along his velocity for `grenade_lead_s`.
fn friend_in_blast(me: &PlaceView, view: &MatchView, at: Vec3, c: &CombatTuning) -> Option<Place> {
    view.team(me.team)
        .filter(|p| p.place != me.place)
        .find(|p| {
            let walk = Vec3::new(p.velocity[0], 0.0, p.velocity[1]) * c.grenade_lead_s;
            nearest_xz(p.feet, p.feet + walk, at) < c.grenade_friend_m
        })
        .map(|p| p.place)
}

/// The ground distance from `at` to the segment `a`-`b`.
fn nearest_xz(a: Vec3, b: Vec3, at: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let length = dx * dx + dz * dz;
    let s = if length > 0.0 {
        (((at.x - a.x) * dx + (at.z - a.z) * dz) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Vec3::new(a.x + s * dx, at.y, a.z + s * dz).distance_xz(at)
}

/// Bounded lateral step-out out of cover before pulling the grenade pin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ThrowStep {
    at: Vec3,
    deadline: u32,
}

/// A grenade being thrown (play 20).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Throw {
    at: Vec3,
    started: u32,
    hold_ms: u32,
    pressed: Option<u32>,
    /// The aim's error, radians (yaw, pitch): drawn once, so the view that
    /// was weighed is the view held.
    error: (f32, f32),
    /// The key let go: the throw counted, the push set. The look is still
    /// held until the grenade has left the hand.
    released: bool,
    /// The pitch the view was last turned to for the place: held after the
    /// let-go when the thrower's own height has moved the place out of
    /// reach (the grenade leaves at the launch whatever the bot does).
    pitch: Option<f32>,
    /// The arc weighed and held: the flat one, or the search's.
    pick: ArcPick,
    /// Where its place came from.
    source: PlaceSource,
    /// [A170] The held spot (`threat::HeldLine::id`) a [`PlaceSource::Spot`] throw is at: the throw is given up when the team's
    /// picture drops it (`grenade_held_recheck`).
    spot: Option<u32>,
    /// Whether `at` passed `tactics.fine_goal` when the throw started (gates `LegsWhy::AfterGrenade` push).
    push_safe: bool,
    /// Stand-to-throw recovery: strip `key::CROUCH` before pressing and while throwing (`1.29 -> 1.73 m`).
    stand: bool,
    /// Optional lateral step-out waypoint walked before pressing `key::GRENADE`.
    step: Option<ThrowStep>,
}

/// [smoke] A smoke being thrown with its quick-use key (`smoke::SmokePlan`): from the decision, the view turned to the
/// plan's, the key held, let go, and the look kept until the grenade has left the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SmokeThrowing {
    plan: super::smoke::SmokePlan,
    /// The quick-use key of the kit's smoke pocket at the decision (`live_grenades::Pockets::smoke_key`).
    key: u32,
    started: u32,
    phase: SmokePhase,
    /// [A208] The hold after the launch, if any.
    wait: Option<super::smoke::CloudWait>,
}

/// [A208 `smoke.wait_for_cloud`] A hold for a cloud under way: since when (the press for its own smoke), its latest end,
/// and its legs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CloudHolding {
    wait: super::smoke::CloudWait,
    since: u32,
    until: u32,
    legs: HoldLegs,
}

/// [pincer] A hold at a pincer's stage: where it stands, what it looks at (the objective), since when, and its cap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PincerHolding {
    at: Vec3,
    look: Vec3,
    since: u32,
    until: u32,
}

/// [pincer] Why a hold at a stage ended (`Reflex::take_pincer_end`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PincerEnd {
    /// The drive let it go: the teammate is staged, or gone.
    Released,
    /// Hit since the hold began.
    Hit,
    /// A target taken: a fight.
    Fight,
    /// An enemy its own senses noticed since the hold began.
    Seen,
    /// The hold's cap (`lane_draw::pincer::HOLD_CAP_MS`).
    Cap,
}

/// [A208] Where a hold's legs are: walking the route on to the hold point, or standing at it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum HoldLegs {
    Walking,
    Standing(Vec3),
}

/// [A208] A hold walking to its point stands once this near it, metres.
const HOLD_AT_M: f32 = 1.5;
/// [A208] Two crossings this near are the same one, metres (`crossing_of`'s 2 m steps and a step's slack).
const HOLD_SAME_CROSSING_M: f32 = 3.0;

/// [A208, the bench's] A thrown smoke's crossing, watched until the bot comes to it or this time passes.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct CrossingWatch {
    for_use: super::smoke::SmokeUse,
    line: super::smoke::SmokeLine,
    until: u32,
}

/// [A208, the bench's] A thrown smoke's crossing is watched this long from the launch, ms.
#[cfg(test)]
const CROSSING_WATCH_MS: u32 = 15_000;
/// [A208, the bench's] The bot is at its crossing within this, metres (the throw classes' 2.5 m).
#[cfg(test)]
const CROSSING_AT_M: f32 = 2.5;

/// Where a smoke throw is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SmokePhase {
    /// The view turning to the plan's.
    Turning,
    /// The key down since this time.
    Held(u32),
    /// Let go at this time: the look kept until the launch.
    Released(u32),
}

/// [G3] What the thrower's way out of his own blast is judged by: the
/// avoidance's numbers (`AvoidTuning`). `Situation::retreat` is set only
/// when `grenade_avoid` is on; the thrower is the first to be told of his
/// grenade (`Knowledge::Told`), so it is the walk he will make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Retreat {
    /// Past the blast's radius, metres (`AvoidTuning::margin_m`).
    pub margin_m: f32,
    /// The slowest told reaction, ms (`AvoidTuning::told_ms.1`).
    pub told_ms: u32,
}

/// [play 20] What a grenade roll looks at: the bot, its situation (the
/// match view, the team's claims), its memory of the enemies, the time.
#[derive(Clone, Copy)]
struct RollView<'a, 'b> {
    me: &'a PlaceView,
    sit: &'a Situation<'b>,
    memory: &'a Memory,
    now: u32,
}

/// [play 20] Why a throw is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refuse {
    /// No pitch lands it at the place.
    Reach,
    /// The arc meets no ground before the blast.
    Nowhere,
    /// The first contact is on a steep wall beyond the thrower's blast and
    /// nearer than `grenade_wall_m`.
    Wall,
    /// The first contact (a floor, a wall, a ceiling) is within the
    /// thrower's blast.
    Thrower,
    /// The first contact is far from the place.
    Off,
    /// A teammate may be in the blast: his place, and how far his feet are from the landing zone, decimetres (none for
    /// a check that measures no zone).
    Mate(Place, Option<u16>),
}

impl Refuse {
    /// The note's reason ("holds a grenade back at (x, y, z): <reason>").
    fn why(self) -> String {
        match self {
            Self::Reach => "out of reach".to_owned(),
            Self::Nowhere => "lands nowhere before the blast".to_owned(),
            Self::Wall => "hits a wall near the thrower".to_owned(),
            Self::Thrower => "lands in the thrower's blast".to_owned(),
            Self::Off => "lands off the place".to_owned(),
            Self::Mate(mate, None) => format!("teammate {mate}"),
            Self::Mate(mate, Some(dm)) => format!("teammate {mate} ({:.1} m from the landing zone)", f32::from(dm) / 10.0),
        }
    }

    /// The reason's place in [`GrenadeStats::refused`].
    fn index(self) -> usize {
        match self {
            Self::Thrower => 0,
            Self::Wall => 1,
            Self::Mate(..) => 2,
            Self::Reach => 3,
            Self::Nowhere => 4,
            Self::Off => 5,
        }
    }
}

/// [measure] Where a throw's place came from: an enemy seen holding an
/// angle (`Reflex::held`) or one sensed staying at a spot (`Reflex::camps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaceSource {
    Held,
    Camp,
    /// [G1] Where the bot's own senses last gave an enemy it saw (now out
    /// of sight).
    Lost,
    /// [G1] Where it heard one, or a teammate called one.
    Heard,
    /// A held threat spot (`grenade_at_held`): where the team sensed the shooter that killed its bots, lately.
    Spot,
    /// Explicit squad frag execute ordered by Push / TdmStrike / Breach (`Reflex::throw_first_at`).
    Order,
}

impl PlaceSource {
    fn index(self) -> usize {
        match self {
            Self::Held => 0,
            Self::Camp => 1,
            Self::Lost => 2,
            Self::Heard => 3,
            Self::Spot | Self::Order => 4,
        }
    }

    /// A place from a track, not an angle held or a camp.
    fn is_track(self) -> bool {
        matches!(self, Self::Lost | Self::Heard)
    }
}

/// [G2] The arc a throw at a place takes: the flat one to it, another pitch
/// at the yaw of the place (a lob, or an arc under what is in the way), or
/// another yaw (an offset of the view from the bearing to the place) with a
/// pitch: what the search found.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ArcPick {
    Flat,
    Pitch { pitch: f32 },
    Yawed { dyaw: f32, pitch: f32 },
    /// [A260] A throw that can no longer be taken back, sent away from its place ([`away_arc`]): weighed for the thrower
    /// and the teammates only, not for where it lands.
    Away { dyaw: f32, pitch: f32 },
}

impl ArcPick {
    /// The yaw offset of the view from the bearing to the place.
    fn dyaw(self) -> f32 {
        match self {
            Self::Flat | Self::Pitch { .. } => 0.0,
            Self::Yawed { dyaw, .. } | Self::Away { dyaw, .. } => dyaw,
        }
    }

    /// The kind's place in [`GrenadeStats::passed`]: 0 the flat arc, 1 another
    /// pitch at the yaw of the place, 2 another yaw (an arc away from the place too).
    fn kind(self) -> usize {
        match self {
            Self::Flat => 0,
            Self::Pitch { .. } => 1,
            Self::Yawed { .. } | Self::Away { .. } => 2,
        }
    }
}

/// [measure] The kinds of place, the reasons a throw is refused
/// ([`Refuse`]) and the kinds of arc that passed, as the lengths of
/// [`GrenadeStats`]'s tables. The sources: held, camp, lost, heard
/// ([`PlaceSource`], the fifth a held threat spot); the arc kinds ([`ArcPick::kind`]): flat, another
/// pitch, another yaw.
pub const GRENADE_SOURCES: usize = 5;
pub const GRENADE_REASONS: usize = 6;
pub const GRENADE_ARCS: usize = 3;

/// [measure] What the grenade logic of one reflex (one life) did, counted
/// as it ran: nothing here decides anything. The bench's tally reads it
/// ([`Reflex::grenade_stats`]) to say where the throws are lost: no place,
/// the chance, a refused arc. Tables by place source ([`PlaceSource`]:
/// held, camp, lost, heard), refusal reason ([`Refuse::index`]: thrower's
/// blast, steep wall, teammate, out of reach, lands nowhere, off the place)
/// and arc kind (flat, another pitch, another yaw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrenadeStats {
    /// Which reflex counted this (one is made for each life, [`Reflex::armed`]): the readings of the same reflex are told from
    /// those of the next life by it. The reflex's age ([`Self::thinks`]) cannot tell them: a throw under way changes the counts
    /// (the release, a give-up, a timeout) while no think reaches the roll, so a reading with the same age and other counts was
    /// taken for a new life's and its whole counts were added again.
    pub born: u32,
    /// Thinks that reached the roll: the reflex's age.
    pub thinks: u32,
    /// Rolls with at least one place in range (what starts the lockout of
    /// `grenade_roll_ms`), and those the chance sent away.
    pub rolls: u32,
    pub chance_no: u32,
    /// The places of those rolls, by source (a place is counted at each
    /// roll it is in).
    pub places: [u32; GRENADE_SOURCES],
    /// Places dropped from a roll for a teammate's claim.
    pub claimed: u32,
    /// The places weighed (up to `grenade_places` a roll, nearest first), by
    /// source; of them those refused by reason, and those that passed by arc.
    pub weighed: [u32; GRENADE_SOURCES],
    pub refused: [[u32; GRENADE_REASONS]; GRENADE_SOURCES],
    pub passed: [[u32; GRENADE_ARCS]; GRENADE_SOURCES],
    /// Throws given up at the press or in the hold, by reason.
    pub given_up: [u32; GRENADE_REASONS],
    /// Throws let go as the 1st, 2nd and 3rd or later of the life.
    pub nth: [u32; 3],
    /// Throws dropped because the view was not on them within
    /// `grenade_give_up_ms`: by whether a target was in view then (0 none,
    /// 1 one) and the arc kind.
    pub timeouts: [[u32; GRENADE_ARCS]; 2],
    /// Traces at the press or in the hold that failed for what is in the way
    /// and were searched again (`grenade_repick`): 0 an arc found, 1 none.
    pub rechecks: [u32; 2],
    /// Throws let go, by the source of their place.
    pub thrown_from: [u32; GRENADE_SOURCES],
    /// [hold] Throws let go, by their key's hold: a tap (at most [`arc::PULL_PIN_MS`], the launch at the press + 900), up to
    /// 1 s, longer (the humans' 86.2 / 3.3 / 10.5 % of 5,959, [`HUMAN_FRAG_HOLD_MS`]): a long hold that the planning
    /// refuses more often shows as fewer here.
    pub thrown_hold: [u32; 3],
    /// Pushes after a throw left out (`grenade_push_tracks` off).
    pub pushes_skipped: u32,
    /// [C20] The volley (`grenade_volley`): windows opened by a throw let
    /// go, rolls made in them, those the chance said no to, second grenades
    /// let go, rolls with evidence of an enemy by the first's place and rolls with none (`grenade_volley_track`).
    pub volley: [u32; 6],
    /// [G3] The lowered floor (`grenade_near_m`): places refused by the
    /// floor alone that were weighed again under it, those given a way out
    /// of the blast (the throw decided), and throws let go from them.
    pub near: [u32; 3],
    /// [close] `grenade_close`: rolls with a close place and no throw made at a far one; places weighed; refused by the arc, the
    /// landing or a teammate's blast; refused for a teammate not seen lately; refused for no way out of the blast; throws
    /// decided; throws let go.
    pub close: [u32; 7],
    /// [close] The funnel of a think with the switch on, for why the throw is rare: thinks with a held spot, camp or enemy track
    /// within the close band by position alone; of those, stopped before the roll by a throw under way, a target in sight, all
    /// the life's grenades thrown, the lockout of the last roll; no frag in the kit; no retreat or map for the check; nothing
    /// left after the track window and the claims; the chance said no; a far place was thrown at instead; reached the close
    /// throw. Then tracks in the band, per track and think, left out for being younger than `grenade_track_gap_ms`, older than
    /// `grenade_track_ms`, or with an error over `grenade_track_error_m`; then the close weighings refused, by [`Refuse::index`].
    pub close_gate: [u32; 20],
    /// [A170] The held spots of a roll (`grenade_at_held`), thinks that reached the roll with: a held spot of the team, one
    /// whose shooter the team sensed on it lately, one of those in the throw range, one the thrower's feet are not in the lanes
    /// of, one with no mate in its blast and no other place at it, one no mate claimed, and, of those, thinks of a bot with a
    /// frag in its kit. Each is counted once a think, for the furthest a spot got.
    pub held_funnel: [u32; 7],
    /// [A170] Thinks that did not reach the roll while the team had a sensed held spot, by what stopped them: a throw under
    /// way, a target in sight, all the life's grenades thrown, the lockout of the last roll.
    pub held_busy: [u32; 4],
    /// [A170] Throws at a held spot given up because the team's picture dropped the spot (`grenade_held_recheck`): before the key
    /// was pressed, in the hold.
    pub held_dropped: [u32; 2],
    /// [A260] With `grenade_commit`, the refusals (a tick each) from the press to the launch (a throw that can no longer be
    /// taken back): in the hold, between the let-go and the launch; and what followed one: the arc found again for the
    /// place, an arc away from it ([`away_arc`]), none (the view kept).
    pub committed: [u32; 5],
    /// [G624] Throws let go whose landing was traced at the let-go, by how far the client's flown rest lies from the
    /// old roll's ([`arc::Landing::rolled`]): under each of [`REST_APART_M`], and farther.
    pub rest_apart: [u32; REST_APART_M.len() + 1],
}

/// [G624] The bounds of [`GrenadeStats::rest_apart`], metres.
pub const REST_APART_M: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// [G624] The names of the refusal reasons by [`Refuse::index`], for the match-end line.
const REFUSE_NAMES: [&str; GRENADE_REASONS] = [
    "lands in the thrower's blast",
    "hits a wall near the thrower",
    "a teammate",
    "out of reach",
    "lands nowhere before the blast",
    "lands off the place",
];

impl GrenadeStats {
    /// [measure] The frags this life let go at a held threat spot (`grenade_at_held`).
    pub fn thrown_at_spots(&self) -> u32 {
        self.thrown_from[PlaceSource::Spot.index()]
    }

    /// The change from `before`, the last reading of the same reflex, and
    /// whether this reading is a new life's: the whole of `self` then (another
    /// reflex counted it, or there was no reading before).
    pub fn since(&self, before: Option<&Self>) -> (Self, bool) {
        let Some(before) = before.filter(|b| b.born == self.born && self.thinks >= b.thinks) else {
            return (*self, true);
        };
        fn sub<const N: usize>(a: [u32; N], b: [u32; N]) -> [u32; N] {
            std::array::from_fn(|i| a[i].saturating_sub(b[i]))
        }
        let change = Self {
            born: self.born,
            thinks: self.thinks.saturating_sub(before.thinks),
            rolls: self.rolls.saturating_sub(before.rolls),
            chance_no: self.chance_no.saturating_sub(before.chance_no),
            claimed: self.claimed.saturating_sub(before.claimed),
            places: sub(self.places, before.places),
            weighed: sub(self.weighed, before.weighed),
            refused: std::array::from_fn(|i| sub(self.refused[i], before.refused[i])),
            passed: std::array::from_fn(|i| sub(self.passed[i], before.passed[i])),
            given_up: sub(self.given_up, before.given_up),
            nth: sub(self.nth, before.nth),
            timeouts: std::array::from_fn(|i| sub(self.timeouts[i], before.timeouts[i])),
            rechecks: sub(self.rechecks, before.rechecks),
            thrown_from: sub(self.thrown_from, before.thrown_from),
            thrown_hold: sub(self.thrown_hold, before.thrown_hold),
            pushes_skipped: self.pushes_skipped.saturating_sub(before.pushes_skipped),
            volley: sub(self.volley, before.volley),
            near: sub(self.near, before.near),
            close: sub(self.close, before.close),
            close_gate: sub(self.close_gate, before.close_gate),
            held_funnel: sub(self.held_funnel, before.held_funnel),
            held_busy: sub(self.held_busy, before.held_busy),
            held_dropped: sub(self.held_dropped, before.held_dropped),
            committed: sub(self.committed, before.committed),
            rest_apart: sub(self.rest_apart, before.rest_apart),
        };
        (change, false)
    }

    /// `other`'s counts added to these.
    pub fn add(&mut self, other: &Self) {
        fn plus<const N: usize>(a: &mut [u32; N], b: &[u32; N]) {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        self.thinks += other.thinks;
        self.rolls += other.rolls;
        self.chance_no += other.chance_no;
        self.claimed += other.claimed;
        plus(&mut self.places, &other.places);
        plus(&mut self.weighed, &other.weighed);
        for (a, b) in self.refused.iter_mut().zip(&other.refused) {
            plus(a, b);
        }
        for (a, b) in self.passed.iter_mut().zip(&other.passed) {
            plus(a, b);
        }
        plus(&mut self.given_up, &other.given_up);
        plus(&mut self.nth, &other.nth);
        for (a, b) in self.timeouts.iter_mut().zip(&other.timeouts) {
            plus(a, b);
        }
        plus(&mut self.rechecks, &other.rechecks);
        plus(&mut self.thrown_from, &other.thrown_from);
        plus(&mut self.thrown_hold, &other.thrown_hold);
        self.pushes_skipped += other.pushes_skipped;
        plus(&mut self.volley, &other.volley);
        plus(&mut self.near, &other.near);
        plus(&mut self.close, &other.close);
        plus(&mut self.close_gate, &other.close_gate);
        plus(&mut self.held_funnel, &other.held_funnel);
        plus(&mut self.held_busy, &other.held_busy);
        plus(&mut self.held_dropped, &other.held_dropped);
        plus(&mut self.committed, &other.committed);
        plus(&mut self.rest_apart, &other.rest_apart);
    }

    /// [G624] The throws, the flown rests against the old roll's and the refusals by reason, as a match-end log
    /// line: `thrown 3; the flown rest from the old roll's, under 0.5/1/2/4/8/16 m and farther: 1/1/0/1/0/0/0; places
    /// held back: lands in the thrower's blast 4, ...; throws given up: ...`.
    pub fn landing_line(&self) -> String {
        let join = |n: &[u32]| n.iter().map(u32::to_string).collect::<Vec<_>>().join("/");
        let bounds = REST_APART_M.iter().map(|m| format!("{m}")).collect::<Vec<_>>().join("/");
        let mut held = [0u32; GRENADE_REASONS];
        for by_source in &self.refused {
            for (sum, n) in held.iter_mut().zip(by_source) {
                *sum += n;
            }
        }
        let by_reason = |n: &[u32; GRENADE_REASONS]| {
            REFUSE_NAMES.iter().zip(n).map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join(", ")
        };
        format!(
            "thrown {}; the flown rest from the old roll's, under {bounds} m and farther: {}; places held back: {}; throws given up: {}",
            self.nth.iter().sum::<u32>(),
            join(&self.rest_apart),
            by_reason(&held),
            by_reason(&self.given_up)
        )
    }
}

/// [play 20] `me` as the thrower of a throw it plans: its feet and stance now, its grenade leaving the hand after the
/// throw's own hold, drawn at its roll (`grenade_hold`, [`arc::launch_after_ms`]).
fn planned_thrower(me: &PlaceView, hold_ms: u32) -> arc::Thrower {
    arc::Thrower { feet: me.feet, crouched: me.throw_crouched(), launch_ms: arc::launch_after_ms(hold_ms) }
}

/// Real frag tap reach from `me` over `target_y`, at least `c.grenade_m.1`.
fn frag_max_reach(me: &PlaceView, target_y: f32, c: &CombatTuning) -> f32 {
    let thrower =
        arc::Thrower { feet: me.feet, crouched: me.throw_crouched(), launch_ms: arc::launch_after_ms(0) };
    thrower
        .max_range(arc::Grenade::bots(), target_y.min(thrower.release_y()))
        .unwrap_or(c.grenade_m.1)
        .max(c.grenade_m.1)
}

/// [play 20] The yaw and pitch of the view that throws at `at`: the yaw whose line from the release point meets the
/// place, and the pitch whose flight from there comes down at it ([`arc::Thrower::pitch_for`], the flat arc), none when
/// no pitch does.
fn throw_view(me: &PlaceView, at: Vec3, _c: &CombatTuning, hold_ms: u32) -> Option<(f32, f32)> {
    planned_thrower(me, hold_ms).pitch_for(arc::Grenade::bots(), at)
}

/// The yaw of a throw over `at` from `me`'s release point ([`arc::Thrower::aim`]).
fn bearing_to(me: &PlaceView, at: Vec3, hold_ms: u32) -> f32 {
    planned_thrower(me, hold_ms).aim(at).0
}

/// [G2] The view of `pick` at `at`: the flat arc's ([`throw_view`]), or the
/// search's pitch with its yaw offset from the bearing to the place.
fn throw_view_of(
    me: &PlaceView,
    at: Vec3,
    c: &CombatTuning,
    hold_ms: u32,
    pick: ArcPick,
) -> Option<(f32, f32)> {
    match pick {
        ArcPick::Flat => throw_view(me, at, c, hold_ms),
        ArcPick::Pitch { pitch } => Some((bearing_to(me, at, hold_ms), pitch)),
        ArcPick::Yawed { dyaw, pitch } | ArcPick::Away { dyaw, pitch } => Some((bearing_to(me, at, hold_ms) + dyaw, pitch)),
    }
}

/// [play 20] The point `d` metres out along the view (`yaw`, `pitch`) from `eye`: the look the driver turns to.
fn throw_point(eye: Vec3, yaw: f32, pitch: f32, d: f32) -> Vec3 {
    let [x, z] = forward(yaw);
    Vec3::new(eye.x + x * d, eye.y + pitch.tan() * d, eye.z + z * d)
}

/// [play 20] `f` with the ground a grenade meets: the bullet mesh; a level
/// plane at `level` for a reflex never told a map.
fn over_ground<R>(
    tree: Option<&mapdata::RayTree>,
    level: f32,
    f: impl FnOnce(&dyn arc::Ground) -> R,
) -> R {
    match tree {
        Some(tree) => f(&arc::Mesh(tree)),
        None => f(&arc::Floor { y: level }),
    }
}

/// [play 20] A teammate of `me` who may be in the blast of `landing`: now
/// and along his velocity for `grenade_lead_s` (none with
/// `grenade_recheck` off), his feet within `grenade_friend_m` of the
/// landing zone of its usual spread. With the nearest his feet come to the
/// zone, metres.
fn mate_in_blast(
    me: &PlaceView,
    view: &MatchView,
    landing: &arc::Landing,
    c: &CombatTuning,
) -> Option<(Place, f32)> {
    /// The teammate's line is looked at every this many seconds.
    const SAMPLE_S: f32 = 0.5;
    let lead = c.grenade_lead_s;
    let steps = (lead / SAMPLE_S).ceil().max(1.0) as u32;
    view.team(me.team)
        .filter(|p| p.place != me.place)
        .find_map(|p| {
            let walk = Vec3::new(p.velocity[0], 0.0, p.velocity[1]) * lead;
            let nearest = (0..=steps)
                .map(|k| landing.blast_distance(p.feet + walk * (k as f32 / steps as f32), arc::Spread::Usual))
                .fold(f32::INFINITY, f32::min);
            (nearest < c.grenade_friend_m).then_some((p.place, nearest))
        })
}

/// [play 20] Whether `me` may throw at `at` with an aim `error` off the
/// view that lands it there: the arc of that view from the hand, traced on
/// `ground` ([`arc::Flight::landing`]), must come down; not within
/// `grenade_land_m` of him (whatever it hits there), not on a steep wall
/// nearer than `grenade_wall_m`, not far from the place; and, with
/// `mates`, with no teammate in the blast. Without
/// `grenade_trace`, only the teammate near the place.
#[allow(clippy::too_many_arguments)]
fn weigh_throw(
    me: &PlaceView,
    view: &MatchView,
    at: Vec3,
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    mates: bool,
    ground: &dyn arc::Ground,
) -> Result<(), Refuse> {
    let view_yp = throw_view(me, at, c, hold_ms).ok_or(Refuse::Reach)?;
    weigh_view(me, view, at, view_yp, error, c, hold_ms, mates, ground, Some(c.grenade_off_m))
}

/// Maximum horizontal coasting speed before pulling the pin on a smoke or frag throw, m/s.
/// Waiting for movement blend to settle prevents releasing while sliding past a doorframe or corner.
const THROW_SETTLE_MPS: f32 = 0.5;

/// [play 20] The checks of [`weigh_throw`] for the view `(yaw, pitch)` of a
/// throw at `at`, the first contact to be within `off_m` of the place (none: anywhere, [`ArcPick::Away`]).
#[allow(clippy::too_many_arguments)]
fn weigh_view(
    me: &PlaceView,
    view: &MatchView,
    at: Vec3,
    (yaw, pitch): (f32, f32),
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    mates: bool,
    ground: &dyn arc::Ground,
    off_m: Option<f32>,
) -> Result<(), Refuse> {
    const WALL_BANK_CONTACT_M: f32 = 7.0;
    const WALL_BANK_REST_M: f32 = 8.5;
    const WALL_BOUNCE_REST_MAX_M: f32 = 6.0;
    const FLOOR_ROLL_TOL_M: f32 = 2.0;
    let by = planned_thrower(me, hold_ms);
    let flight = arc::Flight::thrown(&by, yaw + error.0, pitch + error.1);
    let contact = flight.first_contact(ground, flight.max_s).ok_or(Refuse::Nowhere)?;
    let contact_m = (me.chest() - contact.point).length();
    // Decouple wall-bank initial contact clearance (>= 7.0 m) from floor/ledge contacts, while
    // keeping the final rest clearance outside RGD-5 `half_health_m` (>= 8.5 m).
    let pre_land_min_m = if contact.is_wall() {
        WALL_BANK_CONTACT_M.min(c.grenade_land_m)
    } else {
        c.grenade_land_m
    };
    if contact_m < pre_land_min_m {
        return Err(Refuse::Thrower);
    }
    let landing = flight.landing_at(contact, ground);
    let rest_m = (me.chest() - landing.rest).length();
    let glancing_bank =
        landing.contact.is_wall() && landing.rest.distance_xz(contact.point) >= 1.5 && rest_m >= contact_m;
    if glancing_bank {
        if rest_m < WALL_BANK_REST_M.min(c.grenade_land_m) {
            return Err(Refuse::Thrower);
        }
        if c.grenade_wall_m > c.grenade_land_m && rest_m < c.grenade_wall_m {
            return Err(Refuse::Wall);
        }
    } else {
        let thrower = landing.thrower_distance(me.chest());
        // The thrower's own blast first: a wall or a ceiling within it is that
        // (17 of the 19 places a smoke refused for "a steep wall" were).
        if thrower < c.grenade_land_m {
            return Err(Refuse::Thrower);
        }
        if landing.contact.is_wall() && thrower < c.grenade_wall_m {
            return Err(Refuse::Wall);
        }
    }
    if let Some(off_m) = off_m {
        if landing.contact.point.distance_xz(at) > off_m {
            return Err(Refuse::Off);
        }
        let half = flight.grenade.half_health_m();
        let wall_rest_max = if half > 0.0 {
            WALL_BOUNCE_REST_MAX_M.min(half)
        } else {
            WALL_BOUNCE_REST_MAX_M
        };
        if landing.contact.is_wall() {
            if (landing.rest - at).length() > off_m.min(wall_rest_max) {
                return Err(Refuse::Off);
            }
        } else {
            // Non-wall contact: reject throws whose flown rest deflects backward/sideways off
            // another obstacle or ends on a different elevation far from `at`, while tolerating
            // level forward roll along the throw heading (where 60 Hz floor skims can roll far on
            // open flat planes).
            let slide = landing.rest - landing.contact.point;
            let flat_forward_skim = (landing.rest.y - at.y).abs() <= 2.5
                && (landing.rest.y - landing.contact.point.y).abs() <= 1.5
                && landing.heading.dot(landing.heading) > 0.25
                && {
                    let along = slide.x * landing.heading.x + slide.z * landing.heading.z;
                    let side = (slide.x - landing.heading.x * along)
                        .hypot(slide.z - landing.heading.z * along);
                    along >= 0.0 && side <= 1.5
                };
            let rest_limit = off_m + FLOOR_ROLL_TOL_M;
            if !flat_forward_skim && (landing.rest - at).length() > rest_limit {
                return Err(Refuse::Off);
            }
        }
    }
    let mate = mates.then(|| mate_in_blast(me, view, &landing, c));
    if let Some((mate, zone_m)) = mate.flatten() {
        return Err(Refuse::Mate(mate, Some((zone_m * 10.0).round() as u16)));
    }
    if !flight.clear_throw(by.eye(), &landing.contact, ground) {
        return Err(Refuse::Wall);
    }
    Ok(())
}

/// [G2] Where the flat arc to `at` is refused for the thrower's blast, a
/// steep wall near him or a landing off the place, other arcs: pitches from
/// the bots' limit down to up, nearest the flat arc's first (a lob over what
/// is in the way, an arc under it), at the yaw of the place and then turned
/// by 6, 12, 20 and 30 degrees either way (coarser pitches), at most
/// `grenade_search_traces` traces. The first whose first contact is within
/// `grenade_search_off_m` of the place and which passes every check of
/// [`weigh_view`]. A pitch is clamped at [`arc::PITCH_HIGH`]: a lob that
/// clears cover lands 22-29 m out and no nearer.
fn search_arc(
    me: &PlaceView,
    view: &MatchView,
    at: Vec3,
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    ground: &dyn arc::Ground,
) -> Option<ArcPick> {
    const DYAWS_DEG: [f32; 9] = [0.0, 6.0, -6.0, 12.0, -12.0, 20.0, -20.0, 30.0, -30.0];
    const LOW_DEG: f32 = -10.0;
    const ZERO_YAW_FIRST_WAVE: usize = 4;
    if c.grenade_search_traces == 0 {
        return None;
    }
    let (bearing, flat) = planned_thrower(me, hold_ms)
        .pitch_for(arc::Grenade::bots(), at)
        .unwrap_or((bearing_to(me, at, hold_ms), 0.0));
    let top = arc::PITCH_HIGH.to_degrees();
    let columns: [Vec<f32>; DYAWS_DEG.len()] = std::array::from_fn(|i| {
        let step = if DYAWS_DEG[i] == 0.0 { 3.0 } else { 6.0 };
        let mut pitches: Vec<f32> = (0..)
            .map(|k| LOW_DEG + step * k as f32)
            .take_while(|p| *p <= top)
            .collect();
        pitches.sort_by(|a, b| {
            (a.to_radians() - flat)
                .abs()
                .total_cmp(&(b.to_radians() - flat).abs())
        });
        pitches
    });
    let mut next_idx = [0usize; DYAWS_DEG.len()];
    let mut traces = 0u32;
    let mut try_candidate = |dyaw_deg: f32, pitch_deg: f32| -> Option<Option<ArcPick>> {
        if traces >= c.grenade_search_traces {
            return Some(None);
        }
        traces += 1;
        let dyaw = dyaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let pick = if dyaw_deg == 0.0 {
            ArcPick::Pitch { pitch }
        } else {
            ArcPick::Yawed { dyaw, pitch }
        };
        weigh_view(
            me,
            view,
            at,
            (bearing + dyaw, pitch),
            error,
            c,
            hold_ms,
            true,
            ground,
            Some(c.grenade_search_off_m),
        )
        .is_ok()
        .then_some(Some(pick))
    };
    // Spread traces across both central loft pitches (`dyaw = 0`, up to 4) and 1st pitch per
    // yaw offset (`±6, ±12, ±20, ±30 deg`) so a 12-trace budget probes every yaw direction.
    for &pitch_deg in columns[0].iter().take(ZERO_YAW_FIRST_WAVE) {
        next_idx[0] += 1;
        if let Some(res) = try_candidate(DYAWS_DEG[0], pitch_deg) {
            return res;
        }
    }
    for i in 1..DYAWS_DEG.len() {
        if let Some(&pitch_deg) = columns[i].first() {
            next_idx[i] = 1;
            if let Some(res) = try_candidate(DYAWS_DEG[i], pitch_deg) {
                return res;
            }
        }
    }
    loop {
        let mut progressed = false;
        for i in 0..DYAWS_DEG.len() {
            let idx = next_idx[i];
            if let Some(&pitch_deg) = columns[i].get(idx) {
                next_idx[i] += 1;
                progressed = true;
                if let Some(res) = try_candidate(DYAWS_DEG[i], pitch_deg) {
                    return res;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    None
}

/// Conservative yaw angle a bot of `skill` can complete turning through in `remaining_ms`
/// before grenade launch (accounting for one tick of input latency, motor turn acceleration,
/// skill turn-speed cap, and ease-out settling), radians.
fn reachable_away_yaw_rad(remaining_ms: u32, skill: f32) -> f32 {
    let feel = super::motor::Feel::default();
    let cap = feel.max_turn_speed
        + skill.clamp(0.0, 1.0) * (feel.max_turn_speed_top - feel.max_turn_speed).max(0.0);
    let accel = feel.max_turn_accel.max(1.0);
    let eff_s = (remaining_ms as f32 / 1000.0 - 0.05).max(0.0);
    if eff_s <= 0.0 {
        return 0.0;
    }
    let t_ramp = cap / accel;
    let raw = if eff_s <= t_ramp {
        0.5 * accel * eff_s * eff_s
    } else {
        0.5 * accel * t_ramp * t_ramp + cap * (eff_s - t_ramp)
    };
    (raw * 0.8).min(std::f32::consts::PI)
}

/// [A260] An arc away from the place, for a throw that can no longer be taken back (`grenade_commit`) and whose place no
/// arc reaches now: the first view turned 0, ±20, ±45, ±90, ±135 or 180 degrees from the bearing to the place (plus the
/// bot's current yaw when already turned), restricted to yaws reachable from `me.yaw` within `max_yaw_rad` before launch
/// so a cooked frag is never released mid-turn into a wall, at pitches of 35, 20, 10 then 0 degrees (flat/low pitches keep
/// indoor redirects under 2.5-3.0 m ceilings from bouncing back), whose landing passes [`weigh_view`] with no place (the
/// thrower out of his own blast, no steep wall near him, no teammate in it).
#[allow(clippy::too_many_arguments)]
fn away_arc(
    me: &PlaceView,
    view: &MatchView,
    at: Vec3,
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    max_yaw_rad: f32,
    ground: &dyn arc::Ground,
) -> Option<ArcPick> {
    const DYAWS_DEG: [f32; 10] = [0.0, 20.0, -20.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0];
    const PITCHES_DEG: [f32; 4] = [35.0, 20.0, 10.0, 0.0];
    let bearing = bearing_to(me, at, hold_ms);
    let current_dyaw = super::kin::wrap(me.yaw - bearing - error.0);
    let candidates = std::iter::once(current_dyaw)
        .chain(DYAWS_DEG.iter().map(|d| d.to_radians()))
        .filter(|&dyaw| super::kin::wrap(bearing + dyaw + error.0 - me.yaw).abs() <= max_yaw_rad + 1e-4);
    for dyaw in candidates {
        for &pitch_deg in &PITCHES_DEG {
            let pitch = pitch_deg.to_radians();
            if weigh_view(me, view, at, (bearing + dyaw, pitch), error, c, hold_ms, true, ground, None).is_ok() {
                return Some(ArcPick::Away { dyaw, pitch });
            }
        }
    }
    None
}

/// [play 20] The arc for one place: the flat arc if it passes every check;
/// with `grenade_search` the others ([`search_arc`]) where the flat arc is
/// refused for what is in the way (not for a teammate, nor a place out of
/// reach), else why it was refused.
fn weigh_place(
    me: &PlaceView,
    view: &MatchView,
    at: Vec3,
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    ground: &dyn arc::Ground,
) -> Result<ArcPick, Refuse> {
    match weigh_throw(me, view, at, error, c, hold_ms, true, ground) {
        Ok(()) => Ok(ArcPick::Flat),
        Err(why @ (Refuse::Thrower | Refuse::Wall | Refuse::Off)) => {
            search_arc(me, view, at, error, c, hold_ms, ground).ok_or(why)
        }
        Err(why) => Err(why),
    }
}

/// [play 20] The place to throw at: the first of `places` (nearest first,
/// at most `grenade_places` of them) whose arc [`weigh_place`] finds, every
/// check as for one place. When none does, the nearest place and why it was
/// refused. One ground for all the places: the mesh; for a reflex never told
/// a map, a level plane at the nearest place's height.
#[cfg(test)]
fn pick_place(
    me: &PlaceView,
    view: &MatchView,
    places: &[Vec3],
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    ground: &dyn arc::Ground,
) -> Result<Vec3, (Vec3, Refuse)> {
    pick_place_noting(me, view, places, error, c, hold_ms, ground, |_, _| {}).map(|(at, _)| at)
}

/// [`pick_place`], with the arc, telling `weighed` each place it weighs (its
/// index in `places`) and the verdict, for the bench's counts.
#[allow(clippy::too_many_arguments)]
fn pick_place_noting(
    me: &PlaceView,
    view: &MatchView,
    places: &[Vec3],
    error: (f32, f32),
    c: &CombatTuning,
    hold_ms: u32,
    ground: &dyn arc::Ground,
    mut weighed: impl FnMut(usize, Result<ArcPick, Refuse>),
) -> Result<(Vec3, ArcPick), (Vec3, Refuse)> {
    let mut first = None;
    for (i, &at) in places.iter().take(c.grenade_places.max(1) as usize).enumerate() {
        let verdict = weigh_place(me, view, at, error, c, hold_ms, ground);
        weighed(i, verdict);
        match verdict {
            Ok(pick) => return Ok((at, pick)),
            Err(why) => {
                first.get_or_insert((at, why));
            }
        }
    }
    Err(first.expect("a place was weighed"))
}

/// An enemy sensed staying at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Camp {
    who: Place,
    at: Vec3,
    since: u32,
    last: u32,
}

/// A threat to turn to: a hit's likely shooter, or a near shot heard from
/// outside the view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Threat {
    /// Where it was sensed, and that place's error, metres.
    at: Vec3,
    error_m: f32,
    until: u32,
    /// Made by a hit (play 7 hides from it).
    hit: bool,
    /// Only a direction (the HUD's hit marker): `at` is a point along it
    /// at `hit_look_m`, not where the shooter is.
    bearing: Option<f32>,
}

/// [A227] The bench's counts of the hit marker ([`CombatTuning::hit_bearing`]), by team: what a hit with no shooter sensed
/// led to, so that a by-side bench shows which of its steps the outcome follows. Nothing live.
pub mod hit_marks {
    /// One count of a team.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Mark {
        /// A hit with no shooter sensed (with the switch on or off: the hits the marker is for) ...
        Unsensed,
        /// ... of them taken while carrying.
        UnsensedCarrying,
        /// The marker's direction turned to (a threat set) ...
        Marked,
        /// ... while carrying.
        MarkedCarrying,
        /// Not turned to: a seen target kept (`hit_bearing_with_target` off); no shot of an enemy aimed at it found.
        KeptTarget,
        NoShooter,
        /// Ticks of the look along a marker's direction: the view turned with the legs going, standing, or the look given
        /// way to a carry or a use (`Override::glance`).
        LookWalking,
        LookStanding,
        LookYielded,
        /// The cover sought from a marker's direction: declined by a carrier (or `hit_cover` off), a spot taken, none found.
        CoverDeclined,
        CoverBegan,
        CoverNoSpot,
        /// A glance along a teammate's marker callout (`know::ShotFrom`).
        CalloutGlance,
        /// [A227b] A shot that meets the bot from an enemy it does not sense (`hit_at_shot`): the marker due ...
        ShotDue,
        /// ... of them from outside its view (the out-of-view shots A222 found live) ...
        ShotDueOutOfView,
        /// ... the marker taken when due, not taken (a threat held the look, a seen target kept) ...
        ShotShown,
        ShotNotShown,
        /// ... and a taken one that a health drop confirmed within `SHOT_MARK_CONFIRM_MS`, or not.
        ShotConfirmed,
        ShotUnconfirmed,
        /// [A274] `hit_shooter` marked, a hit with a shooter sensed: the marker had a seen enemy along it, none (looked along
        /// it), none and a seen target kept; and the marker's enemy was not the nearest one sensed firing (the pick changed).
        MarkSeen,
        MarkLook,
        MarkKept,
        MarkNotNearest,
    }

    /// The marks in order, and their names in the tally.
    pub const MARKS: [(Mark, &str); 23] = [
        (Mark::Unsensed, "unsensed_hits"),
        (Mark::UnsensedCarrying, "unsensed_hits_carrying"),
        (Mark::Marked, "marked"),
        (Mark::MarkedCarrying, "marked_carrying"),
        (Mark::KeptTarget, "kept_target"),
        (Mark::NoShooter, "no_shooter"),
        (Mark::LookWalking, "look_ticks_walking"),
        (Mark::LookStanding, "look_ticks_standing"),
        (Mark::LookYielded, "look_ticks_yielded"),
        (Mark::CoverDeclined, "cover_declined"),
        (Mark::CoverBegan, "cover_began"),
        (Mark::CoverNoSpot, "cover_no_spot"),
        (Mark::CalloutGlance, "callout_glances"),
        (Mark::ShotDue, "shot_due"),
        (Mark::ShotDueOutOfView, "shot_due_out_of_view"),
        (Mark::ShotShown, "shot_shown"),
        (Mark::ShotNotShown, "shot_not_shown"),
        (Mark::ShotConfirmed, "shot_confirmed"),
        (Mark::ShotUnconfirmed, "shot_unconfirmed"),
        (Mark::MarkSeen, "mark_seen"),
        (Mark::MarkLook, "mark_look"),
        (Mark::MarkKept, "mark_kept"),
        (Mark::MarkNotNearest, "mark_not_nearest"),
    ];

    #[cfg(test)]
    thread_local! {
        static MARKED: std::cell::Cell<[[u64; MARKS.len()]; 2]> = const { std::cell::Cell::new([[0; MARKS.len()]; 2]) };
    }

    /// Team `team`'s `mark` happened once.
    #[cfg(test)]
    pub fn add(team: u8, mark: Mark) {
        MARKED.with(|cell| {
            let mut all = cell.get();
            all[usize::from(team & 1)][mark as usize] += 1;
            cell.set(all);
        });
    }

    #[cfg(not(test))]
    pub fn add(_: u8, _: Mark) {}

    /// The marks so far, by team and [`MARKS`] order.
    #[cfg(test)]
    pub fn counted() -> [[u64; MARKS.len()]; 2] {
        MARKED.with(|cell| cell.get())
    }
}

/// [friends] A shot fired or held near a teammate is traced at most this
/// often, ms ...
pub const FRIEND_NOTE_MS: u32 = 100;
/// ... when the teammate nearest to blocking it was within this of the
/// margin, metres ([`super::friends::Near::room`]).
pub const FRIEND_NOTE_ROOM_M: f32 = 1.0;

/// [measure] The fire gates: why a tick fired no shot. A tick's
/// [`Gates::bits`] has a bit for each gate that failed, the outer ones
/// (the bot's: getting unstuck, the play, a jump held, a use) first, then
/// the reflex's in the order its fire step tests them. Nothing decides by
/// them; the bench's gate tally and the trace read them.
pub mod gate {
    /// Getting unstuck had the keys: the reflex did not run.
    pub const UNSTICK: u32 = 1 << 0;
    /// The play allows no fire (a carrier, a put-in).
    pub const PLAY: u32 = 1 << 1;
    /// A jump held (`JUMP_HOLD_MS`), by the jump's source.
    pub const JUMP_ROUTE: u32 = 1 << 2;
    pub const JUMP_HOP: u32 = 1 << 3;
    pub const JUMP_UNSTICK: u32 = 1 << 4;
    pub const JUMP_OTHER: u32 = 1 << 5;
    /// A use in reach had the view: the reflex's shot given back.
    pub const USING: u32 = 1 << 6;
    /// A grenade throw had the look and the hands.
    pub const THROW: u32 = 1 << 7;
    /// A threat's look (a hit's shooter, a near shot).
    pub const THREAT: u32 = 1 << 8;
    /// No seen target.
    pub const NO_TARGET: u32 = 1 << 9;
    /// The view farther off than `within_deg`.
    pub const WITHIN: u32 = 1 << 10;
    /// The reaction after noticing (`first_shot_at`).
    pub const REACTION: u32 = 1 << 11;
    /// A reload, or the switch to the pistol, under way.
    pub const RELOAD: u32 = 1 << 12;
    pub const SWITCH: u32 = 1 << 13;
    /// No round in the weapon.
    pub const ROUNDS: u32 = 1 << 14;
    /// Farther than the weapon's range.
    pub const RANGE: u32 = 1 << 15;
    /// The hip cone does not fit and the sights are not up: running (no
    /// aim while it runs), or the aim-in under way.
    pub const RUNNING: u32 = 1 << 16;
    pub const AIMING_IN: u32 = 1 << 17;
    /// A teammate in the line of fire.
    pub const FRIEND: u32 = 1 << 18;
    /// `clear_shot`: no part of him shows; the view's ray hits the world;
    /// the aim's ray does.
    pub const HIDDEN: u32 = 1 << 19;
    pub const VIEW_RAY: u32 = 1 << 20;
    pub const AIM_RAY: u32 = 1 << 21;
    /// Every gate passed, an automatic weapon between its bursts.
    pub const PAUSE: u32 = 1 << 22;
    /// Every gate passed, the trigger did not take it (a weapon of a round a
    /// press between its presses).
    pub const TRIGGER: u32 = 1 << 23;
    /// The tick cut a burst short (a gate failed before `burst_until`).
    pub const CUT: u32 = 1 << 24;
    /// [measure] The restarts, in place of the gate they split:
    /// `NO_TARGET` with its last target lost within [`super::LOST_MS`]
    /// ([`super::Gates::target`] is him); `REACTION` at a target taken again
    /// within that of losing it; `AIMING_IN` at a target whose sights were
    /// up before.
    pub const LOST: u32 = 1 << 25;
    pub const REACTION_AGAIN: u32 = 1 << 26;
    pub const AIMING_AGAIN: u32 = 1 << 27;
    /// The shot waits for the aim to settle ([`super::Settle::WanderAndPolicy`]).
    pub const SETTLING: u32 = 1 << 28;

    /// The gates' names, in their order.
    pub const NAMES: [(u32, &str); 29] = [
        (UNSTICK, "unstick"),
        (PLAY, "play"),
        (JUMP_ROUTE, "jump_route"),
        (JUMP_HOP, "jump_hop"),
        (JUMP_UNSTICK, "jump_unstick"),
        (JUMP_OTHER, "jump_other"),
        (USING, "using"),
        (THROW, "throw"),
        (THREAT, "threat"),
        (NO_TARGET, "no_target"),
        (LOST, "lost"),
        (WITHIN, "within"),
        (REACTION, "reaction"),
        (REACTION_AGAIN, "reaction_again"),
        (RELOAD, "reload"),
        (SWITCH, "switch"),
        (ROUNDS, "rounds"),
        (RANGE, "range"),
        (RUNNING, "running"),
        (AIMING_IN, "aiming_in"),
        (AIMING_AGAIN, "aiming_again"),
        (SETTLING, "settling"),
        (FRIEND, "friend"),
        (HIDDEN, "hidden"),
        (VIEW_RAY, "view_ray"),
        (AIM_RAY, "aim_ray"),
        (PAUSE, "pause"),
        (TRIGGER, "trigger"),
        (CUT, "cut"),
    ];

    /// The names of `bits`, in order.
    pub fn names(bits: u32) -> Vec<&'static str> {
        NAMES
            .iter()
            .filter(|(bit, _)| bits & bit != 0)
            .map(|(_, name)| *name)
            .collect()
    }
}

/// [measure] One tick's fire gates ([`gate`]): the tick, the gates that
/// failed, and the target the reflex aimed at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gates {
    pub at: u32,
    pub bits: u32,
    pub target: Option<Place>,
}

/// [measure] Why a reload started ([`Reflex::reload_note`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloadWhy {
    /// The magazine out with a target seen: out of sight first, or where
    /// it stands.
    EmptyInView,
    /// The magazine out, no target seen.
    Empty,
    /// Before the magazine is out ([`CombatTuning::reload_idle_ms`]).
    Tactical,
}

/// [Gap 3] The ticks of gun ledger a reflex keeps for the worlds to come ([`Reflex::gun_world`]): 20 s of 50 ms ticks,
/// several world intervals (`DEFAULT_PVB_WORLD_MS` 2,000) and their uploads. A memory bound of the server's, no client
/// value: a world older than it is not read (counted, [`GunReads::unkept`]).
pub const KEPT_TICKS: usize = 400;

/// [A277] [measure] Reloads at the clip end of the shot that emptied the weapon ([`CombatTuning::empty_reload`]): begun by
/// the count with the key, and left to the habit's key because a jump was in the keys then. The client refuses a reload
/// while the player tries to jump (`can_reload` 0x2E3DA0 -> 0x2E4140 -> `is_trying_to_jump` 0x2FC230: the jump key, then
/// more of the player) or to sprint (0x2E4170 -> `is_trying_to_sprint` 0x2FC1F0: the sprint and forward keys, none of back,
/// fire and crouch, then 0x2DBF40, not decoded); the sprint is taken off with the key, the jump is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmptyReloads {
    pub begun: u32,
    pub blocked: u32,
}

impl std::ops::AddAssign for EmptyReloads {
    fn add_assign(&mut self, other: Self) {
        self.begun += other.begun;
        self.blocked += other.blocked;
    }
}

/// [measure] The last reload: when it started and is done, why, and the
/// rounds left of the magazine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReloadNote {
    pub at: u32,
    pub until: u32,
    pub why: ReloadWhy,
    pub left: u32,
    pub magazine: u32,
}

/// [measure] A target lost this long ago, ms, counts as lost a moment
/// ([`gate::LOST`], [`gate::REACTION_AGAIN`]).
pub const LOST_MS: u32 = 1000;

/// [measure] A bot's own numbers at a shot (A228, the fire gate): when (ms), its target's distance (m), how far its view was from
/// where it meant to aim (the gate's test, `off_by`: his chest moved by its aim error), the gate's bound that tick, and its aim
/// error's size (the larger of its two angles), degrees. What the shot's view was off his chest is the bench's; these split it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireAim {
    pub at: u32,
    pub distance: f32,
    pub off_deg: f32,
    pub within_deg: f32,
    pub error_deg: f32,
}

/// Fire at a target this lately is still going, ms: a spray at the smoke he went into may go on
/// (`SmokeTuning::spray_ms`). GUESS: longer than the pause between two bursts of the best players (`aim.pause_ms`).
const SPRAY_FIRING_MS: u32 = 400;

/// [measure] A gate trace note per bot and target at most this often, ms.
pub const GATE_NOTE_MS: u32 = 1000;
/// [measure] ... once its view has been this long on a seen target, within
/// `fire_within_deg` + [`GATE_NOTE_SLACK_DEG`], with no shot, ms.
pub const GATE_NOTE_AFTER_MS: u32 = 300;
pub const GATE_NOTE_SLACK_DEG: f32 = 2.0;

/// A target lost to its sight ending (not to his death): in which ping
/// band of the target ([`super::polls::ping_band`]), and whether a burst
/// was cut by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lapse {
    pub band: usize,
    pub cut: bool,
}

/// A heal cover walk counts as on for this long after it begins, ms (the
/// bench's situation bit).
const HEAL_WALKING_MS: u32 = 1_600;

/// A heal press owes its cover walk only if the think comes within this, ms
/// (a late walk would not use the item's delay).
const HEAL_WALK_LATE_MS: u32 = 600;

/// [measure] What fire through cover did in one life of a reflex (the bench's owner counts add the lives up; nothing decides by
/// them): ticks the trigger was pressed at a target not in sight, bursts begun (one per [`CombatTuning::fire_through_gap_ms`] at
/// most), and the chances refused by what: the damage share under the bar, a mate in the line, the gap since the last burst.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThroughStats {
    pub ticks: u32,
    pub bursts: u32,
    pub refused_share: u32,
    pub refused_friend: u32,
    pub refused_gap: u32,
}

impl ThroughStats {
    pub fn total(&self) -> u32 {
        self.ticks + self.bursts + self.refused_share + self.refused_friend + self.refused_gap
    }

    pub fn add(&mut self, other: &Self) {
        self.ticks += other.ticks;
        self.bursts += other.bursts;
        self.refused_share += other.refused_share;
        self.refused_friend += other.refused_friend;
        self.refused_gap += other.refused_gap;
    }
}

/// [measure] What the outranged rule did in one life of a reflex (the bench's owner counts add the lives up; nothing decides by
/// them), in reflex thinks: the target seen was a sniper beyond the weapon's band (`sightings`), and he was facing it
/// (`facing`); of them, thinks with the bot in the open (`exposed`). [FT1] Thinks outranged by a fact ([`OutrangedFact`]):
/// by the fact (`by_fact`: hit me, killed from there) and by his weapon kind (`by_kind`, [`OutrangedStats::KINDS`]); breaks
/// of his sight begun for it (`hides`), refused for want of a spot or a duel (`no_hide`), peeks back dropped from a hit's
/// hide (`peeks_dropped`); thinks it kept its way instead because it acted on the objective (`task_kept`). [FT1] The hits
/// it took from beyond the trigger's range, by his weapon kind (`hits`, `hits_took_milli`, [`OutrangedStats::HITS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutrangedStats {
    pub sightings: u32,
    pub facing: u32,
    pub exposed: u32,
    pub by_fact: [u32; 2],
    pub by_kind: [u32; 6],
    pub hides: u32,
    pub no_hide: u32,
    pub peeks_dropped: u32,
    pub task_kept: u32,
    /// [FT1] Hits from beyond the trigger's range of a shooter whose weapon is known, by his kind ([`Self::KINDS`]), in
    /// [`Self::HITS`]' slots ([`Reflex::weigh_hit`], [`HitBy::kept`]).
    pub hits: [[u32; 5]; 6],
    /// [FT1] What the counted ones of them took, thousandths of a pool, summed: the pain (every box feeds it) and the
    /// body pool.
    pub hits_took_milli: [[u32; 2]; 6],
}

impl OutrangedStats {
    /// The names of [`Self::hits`]' slots: weighed; counted (at least `outranged_hit_share` of his shot); counted by the
    /// body pool alone (the share read on the torso's pool only); counted with two or more of his shots heard since the
    /// last think; a smaller share of his after it not put over it (kept).
    pub const HITS: [&'static str; 5] = ["weighed", "counted", "counted_by_body", "counted_two_shots", "kept"];

    /// The names of [`Self::by_kind`]'s slots: the enemy's weapon kind as the match knows it, none last.
    pub const KINDS: [&'static str; 6] = ["pistol", "smg", "shotgun", "rifle", "sniper", "unknown"];

    /// The slot of [`Self::by_kind`] for `kind`.
    const fn kind_index(kind: Option<WeaponKind>) -> usize {
        match kind {
            Some(WeaponKind::Pistol) => 0,
            Some(WeaponKind::Smg) => 1,
            Some(WeaponKind::Shotgun) => 2,
            Some(WeaponKind::Rifle) => 3,
            Some(WeaponKind::Sniper) => 4,
            None => 5,
        }
    }

    pub fn total(&self) -> u32 {
        self.sightings
            + self.facing
            + self.exposed
            + self.by_fact.iter().sum::<u32>()
            + self.by_kind.iter().sum::<u32>()
            + self.hides
            + self.no_hide
            + self.peeks_dropped
            + self.task_kept
            + self.hits.iter().flatten().sum::<u32>()
            + self.hits_took_milli.iter().flatten().sum::<u32>()
    }

    pub fn add(&mut self, other: &Self) {
        self.sightings += other.sightings;
        self.facing += other.facing;
        self.exposed += other.exposed;
        for (n, o) in self.by_fact.iter_mut().zip(other.by_fact) {
            *n += o;
        }
        for (n, o) in self.by_kind.iter_mut().zip(other.by_kind) {
            *n += o;
        }
        self.hides += other.hides;
        self.no_hide += other.no_hide;
        self.peeks_dropped += other.peeks_dropped;
        self.task_kept += other.task_kept;
        for (n, o) in self.hits.iter_mut().flatten().zip(other.hits.iter().flatten()) {
            *n += o;
        }
        for (n, o) in self.hits_took_milli.iter_mut().flatten().zip(other.hits_took_milli.iter().flatten()) {
            *n += o;
        }
    }
}

/// [fix-team 5 T7 `skill.tactics.frags`] The share of the A170 held-spot frag's chance its skill gives it (`signals::tactic_share`);
/// 1: as today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldFragShare(f32);

impl Default for HeldFragShare {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reflex {
    /// [fix-team 5 T7] The held-spot frag's share (set by the think before each reflex think).
    held_frag_share: HeldFragShare,
    target: Option<Place>,
    /// When it took the target.
    since: u32,
    /// The error drawn for this target, radians (yaw, pitch).
    error: (f32, f32),
    burst_until: u32,
    pause_until: u32,
    /// A heard shot to turn to, and until when.
    sound: Option<(Vec3, u32)>,
    /// A threat looked at even with a target, and when the next may come.
    threat: Option<Threat>,
    next_threat: u32,
    /// Play 6: the next turn to a heard shot not before this.
    next_sound: u32,
    /// A glance with no target (a callout), and until when; the next not
    /// before `next_told`; the team's "shot from there" callouts up to
    /// this time were weighed.
    glance: Option<(Vec3, u32)>,
    next_told: u32,
    told_until: u32,
    /// Hit with no shooter sensed: where it stood and the marker's
    /// direction, for its team's callout ([`Self::take_hit_note`]).
    hit_note: Option<(Vec3, f32)>,
    /// [threat.concede, item 15] Its last hit from a shooter it sensed ([`Self::last_hit`]).
    last_hit: Option<super::concede::Hit>,
    /// No shot at the target before this: noticed + the reaction delay.
    first_shot_at: u32,
    /// The last tick it fired, and at whom: a spray into smoke is only fire already going ([`SPRAY_FIRING_MS`]).
    last_fire: Option<(Place, u32)>,
    /// [measure] Its own numbers at its last shot ([`FireAim`], A228).
    fire_aim: Option<FireAim>,
    /// [measure] [A241] Its ticks with the trigger held and the aim sway taken back (`aim_sway_counter`; an automatic fires at
    /// its own cadence, about every other tick), and the degrees taken back in all.
    sway_taken: (u32, f32),
    /// [measure] [range-fire] Its bursts begun this life ([`BurstStats`]), and the last one's note for the trace.
    burst_stats: BurstStats,
    burst_note: Option<serde_json::Value>,
    /// [measure] [range-fire] The burst begun last, until the next begins: its class and band, its first tick and the tick it
    /// last pressed the trigger (`BurstStats::realised_ms`).
    burst_open: Option<OpenBurst>,
    /// [TR2] [measure] With `tracing`: the burst being fired now ([`FiredBurst`]), and the records of those that ended,
    /// for the trace ([`Self::take_fired_notes`]).
    fired_burst: Option<FiredBurst>,
    fired_notes: Vec<serde_json::Value>,
    /// [accuracy] The target of its last trigger press (by any path), and the rounds its shots fired at each target, by
    /// tick, until [`Self::take_rounds_at`]: counts only, nothing decides by them (`accuracy.rs`).
    fire_target: Option<Place>,
    rounds_at: super::accuracy::RoundsAt,
    /// [A241] Whether the client sways its aimed automatic shots, as its host says ([`Self::set_client_sway`]).
    client_sway: super::recoil::ClientSway,
    /// The aim's last fresh look found its target behind smoke; the aim sprays at the last point seen now (each
    /// a note when it begins); the notes not yet taken.
    smoke_lost: bool,
    spraying: bool,
    smoke_notes: Vec<String>,
    /// [smoke] The quick-use key that throws a smoke from the kit now, where the pockets are known; the smoke throw
    /// under way.
    smoke_key: Option<u32>,
    smoke_throw: Option<SmokeThrowing>,
    /// Cooldown after a pre-press smoke re-verification abort so `think` does not immediately restart
    /// the same blocked smoke and stall the bot in a stop-abort loop.
    smoke_abort_until: u32,
    /// [A208] A hold for a cloud under way.
    cloud_hold: Option<CloudHolding>,
    /// [A208] The crossing of the last hold that ended and when: a mate's cloud holds it there no second time.
    hold_ended: Option<(Vec3, u32)>,
    /// [patch 180] Cloud holds ended because the bot stood in a toxic cloud (`smoke::HoldEnd::Toxic`), for the match-end
    /// smoke line.
    toxic_hold_ends: u32,
    /// [pincer] A hold at a pincer's stage under way (`lane_draw::pincer`).
    pincer_hold: Option<PincerHolding>,
    /// [pincer] How the last hold at a stage ended and how long it held, ms, not yet taken by the drive.
    pincer_ended: Option<(PincerEnd, u32)>,
    /// [`CombatTuning::gate_from_client`] The last tick it sent the sprint, ms.
    sprinted_at: Option<u32>,
    /// [`CombatTuning::gate_from_client`] The tick it last pressed the jump, ms.
    jumped_at: Option<u32>,
    /// [A302 camper calibration, bench only] Since when the stand-in camper holds his scope (`SRP_BENCH_CAMPER_SCOPED`).
    #[cfg(test)]
    bench_scoped_since: Option<u32>,
    /// [A208, the bench's] The last thrown smoke's crossing.
    #[cfg(test)]
    crossing_watch: Option<CrossingWatch>,
    /// [smoke] The lane smokes and the sniper smokes begun this life (`smoke.lanes_a_life`, `smoke.snipers_a_life`; the
    /// reflex is made anew each life).
    lane_smokes: u32,
    sniper_smokes: u32,
    /// [smoke] The enemy that outranges its weapon (play 11's matchup: a sniper by his kind, [FT1] any by the fact),
    /// retained for [`OUTRANGED_MEMORY_MS`] with the posture sensed when seen.
    outranged_by: Option<OutrangedBy>,
    /// [FT1] The shooter sensed at its last hit ([`Self::threats`]).
    hit_by: Option<HitBy>,
    /// [FT2] The shooter sensed at its latest hit, a graze too ([`Self::keep_hit`]).
    latest_hit: Option<LatestHit>,
    /// [FT1] No break of sight for the outranged rule before this think, ms ([`OUTRANGED_AGAIN_MS`]).
    next_outranged: u32,
    /// The life it counts for (`PlaceView::spawned`).
    life: Option<u32>,
    /// Its health at the last think.
    health: Option<f32>,
    /// [FT1] Its pools at the last think ([`Situation::pools`], or the body pool alone).
    pools: Option<(u32, super::pools::Pools)>,
    /// Last enemy hit timestamp (`HitSource::EnemyOnly`) already acted on in `think_with`.
    seen_enemy_hit_at: Option<u32>,
    /// The last think that saw its health drop ([`CombatTuning::hit_drop`]):
    /// for `hit_shot_ms` after it the trigger's range is the ceiling, not
    /// the weapon class's ([`CombatTuning::range_by_weapon`]), so a bot hit
    /// from beyond its range may answer.
    hit_at: Option<u32>,
    duel_until: u32,
    /// Reload and switch sounds up to this time were weighed.
    punished_until: u32,
    push: Option<Push>,
    cover: Cover,
    /// The spot it last fought from (play 7: not again next).
    last_peek: Option<Vec3>,
    band: Option<(f32, f32)>,
    /// A step into the band.
    range_step: Option<Vec3>,
    strafe_stats: StrafeStats,
    spot_pending: Option<Place>,
    last_spot: Option<u32>,
    spotted: Vec<(Place, u32)>,
    throw: Option<Throw>,
    /// The heal habit ([`super::plays::heal::wish`]): what `drive` asked for
    /// this tick, taken by [`Self::tick`], which presses the key.
    heal_wish: Option<HealWish>,
    /// The cover walk owed to the press just made, and when it was made:
    /// begun at the next think (the item's delay is the walking time).
    heal_walk: Option<(HealWish, u32)>,
    /// When the last heal walk began (for the bench's situations).
    heal_walk_at: Option<u32>,
    /// Why the last heal press's walk was or was not made.
    heal_note: Option<HealNote>,
    /// The bench's counts: heal presses made, cover walks begun.
    pub heal_presses: u32,
    pub heal_walks: u32,
    /// [A217] The bench's counts: holds begun, and presses made at the end of a hold.
    pub heal_holds: u32,
    pub heal_held_presses: u32,
    thrown: u8,
    next_grenade_roll: u32,
    /// The fragmentation grenades the kit holds now, where known (`Throws::frags_left`, set each poll); none where not.
    frags_left: Option<u16>,
    /// Rolls for a grenade refused because the kit held no frag (`grenade_kit_cap`), this life.
    refused_no_frag: u32,
    /// [measure] What the grenade logic did this life ([`GrenadeStats`]).
    grenade_stats: GrenadeStats,
    /// A grenade decided on at this place, for the team's claim
    /// ([`Reflex::take_throw_claim`]).
    throw_claim: Option<Vec3>,
    /// [A170] The shooters of the held spots the last roll offered as places (the note of a throw at one names its shooter).
    spot_shooters: Vec<(Vec3, Place, u32)>,
    /// The enemy and the time it last fired at him: the team's hit marker on him
    /// ([`Reflex::fired_at`]).
    last_fired: Option<(Place, u32)>,
    /// What the team's knowledge made of each enemy at the last think ([`Known`]).
    known: Vec<Known>,
    /// [measure] What the worth and the push did this life, and the bot notes owed
    /// ([`Reflex::take_worth_notes`]).
    worth_stats: WorthStats,
    worth_notes: Vec<String>,
    /// The bullet the bot's cover tests go by, as the last think had it (`Situation::cover`): fire through cover asks the
    /// share of a shot's damage that reaches a place.
    cover_rule: Option<super::tuning::CoverRule>,
    /// When the last burst of fire through cover began ([`CombatTuning::fire_through_gap_ms`] between two); none yet this life.
    through_at: Option<u32>,
    /// [measure] What fire through cover did this life.
    through_stats: ThroughStats,
    /// [measure] What the outranged rule saw and did this life.
    outranged_stats: OutrangedStats,
    /// The time of the last bullet that hit it, a limb's too (the world's `m_last_hit_time_ms`): `hit_at` sees only a fall of the
    /// body's health.
    bullet_hit_at: Option<u32>,
    /// When the last grenade was let go.
    last_throw: Option<u32>,
    /// [play 20] Throws made and given up since the last think, for the
    /// bot's notes ([`Reflex::take_throw_notes`]).
    throw_notes: Vec<String>,
    /// [A393] Sights up at a heard or told enemy: the last tick they were (a new start logs a line when a second has
    /// gone since), and the debug lines ([`Reflex::take_debug_notes`]).
    sights_up_last: Option<u32>,
    /// [A391] Until when a Breach's go asked this crosser to throw first: its grenade roll is not paced meanwhile, so the
    /// A170 held-spot throw (`grenade_at_held`) goes at the go, not at the next paced roll ([`Reflex::throw_first`]).
    breach_throw_until: Option<u32>,
    /// Explicit frag execute target and deadline set by [`Reflex::throw_first_at`].
    throw_order: Option<(Vec3, u32)>,
    /// Fair match-tempo & role cues copied from [`Situation::tempo`] at `think_with`.
    tempo: CombatTempo,
    /// `suppress_edge` state per `(enemy_place, last_seen_at)` episode (`<= 2` short bursts).
    suppress_episode: Option<(Place, u32)>,
    suppress_bursts: u8,
    suppress_burst: Option<(u32, u32)>,
    suppress_next_at: u32,
    /// [A393, fix-move] The enemy the think picked for the sights up ([`Reflex::set_sights_up`]); none: none at the last corner.
    sights_up_pick: Option<SightsUp>,
    /// [fix-move] Why the sights-up aim yields this tick ([`Reflex::set_sights_yield`]); none: it does not.
    sights_yield: Option<SightsYield>,
    debug_notes: Vec<String>,
    /// Enemies seen holding an angle: who, where, when.
    held: Vec<(Place, Vec3, u32)>,
    camps: Vec<Camp>,
    /// The partner's death spot to watch, until when.
    trade: Option<(Vec3, u32)>,
    /// What it carries (its role's; `None`: [`Arms::fallback`]), kept
    /// from life to life; and this life's rounds, from the first tick or
    /// think of the life.
    arms: Option<&'static Arms>,
    /// The rounds of weapon 1 at this life's spawn: what the kit has left
    /// (a place's ammo lasts the match, a spawn does not refill it);
    /// `None`: the arms' whole count.
    carried: Option<u32>,
    hands: Option<Hands>,
    /// An automatic weapon: the trigger held this long without a break,
    /// ms (its shots, [`super::guns::Gun::shots_held`]).
    held_ms: u32,
    /// A one-round-a-press weapon: the present press is held until this;
    /// the next press not before `next_press`.
    press_until: u32,
    next_press: u32,
    /// The rounds the trigger counted and when ([`Reflex::hold_fire`]).
    fired: (u32, u32),
    /// The last tick and the time since the one before, ms (the fire's
    /// time).
    last_tick: Option<u32>,
    tick_ms: u32,
    /// [friends] The teammate it held fire for at its last tick.
    held_for: Option<super::friends::Held>,
    /// [friends] The match traces: a shot fired or held near a teammate is
    /// noted ([`Reflex::take_friend_note`]) ...
    pub tracing: bool,
    /// ... at most every [`FRIEND_NOTE_MS`], the last at this.
    friend_noted: u32,
    friend_note: Option<serde_json::Value>,
    /// [measure] This tick's fire gates ([`Reflex::gates`]).
    gates: Gates,
    /// [measure] The last reload ([`Reflex::reload_note`]).
    reload_note: Option<ReloadNote>,
    /// [measure] What the weapon mods did to the reloads of this life.
    mod_counts: ModCounts,
    /// [measure] The bench's gate tally: every gate is tested each tick,
    /// `clear_shot`'s rays too, though an earlier one failed (no decision
    /// changes; only the rays cost).
    pub gate_tally: bool,
    /// [measure] The source of the jump held ([`Reflex::jumped`]), a
    /// [`gate`] bit; what keeps the weapon busy, likewise.
    jump_by: u32,
    busy_why: u32,
    /// [measure] With `tracing`: since when the view is on the target with
    /// no shot; the last gate note, its target and time.
    on_since: Option<(Place, u32)>,
    gate_noted: Option<(Place, u32)>,
    gate_note: Option<serde_json::Value>,
    /// [measure] The target whose sights were last up; the last target
    /// lost and when; whether the present one was taken again within
    /// [`LOST_MS`] of losing it.
    aimed_target: Option<Place>,
    lost: Option<(Place, u32)>,
    reacquired: bool,
    /// An enemy last seen (a seen track) at.
    last_seen: u32,
    /// Empty with a target seen and no cover found: reload where it is.
    reload_here: bool,
    /// [reload in cover] The nearest enemy the bot knows of whose place had a line of fire to it at the last think.
    known_line: Option<(Place, Vec3)>,
    /// [reload in cover] Where a tactical reload due in such a line stands.
    reload_cover: ReloadCover,
    /// [reload in cover] The start of the hide whose run was counted and noted, and of the reload whose hold was.
    ran_hide: Option<u32>,
    held_reload: Option<u32>,
    reload_cover_stats: ReloadCoverStats,
    /// No shot before this (a reload or the switch to the pistol under
    /// way).
    busy_until: u32,
    /// [A277] The end of the last shot's fire clip (and a bolt's chamber after it, a round left), ms: no reload key goes in
    /// before it ([`CombatTuning::empty_reload`]).
    clip_end: u32,
    /// [A277] That end for the shot that emptied the weapon by its count, while its reload is still to come
    /// ([`Reflex::keys_sent`]).
    emptied: Option<u32>,
    /// [A277] [measure] This life's reloads at an emptying shot's clip end ([`EmptyReloads`]).
    empty_reloads: EmptyReloads,
    /// The trigger or the sights were in the keys of the last tick: what the
    /// client's reload loop meets at its round-ends
    /// ([`Self::count_rounds`]).
    held_keys: bool,
    /// [measure] The end of the last round-by-round reload's loop
    /// ([`Reflex::loop_end`]).
    loop_end: Option<LoopEnd>,
    /// [Gap 3, F7] The gun ledger at each tick's keys since the last world laid against it ([`Self::keys_sent`]), oldest
    /// first: what a world of the bot's own weapon is read against ([`Self::gun_world`]).
    journal: std::collections::VecDeque<Kept>,
    /// [Gap 3] [measure] What the worlds did to this life's ledger.
    gun_reads: GunReads,
    /// [Gap 7] Its hands as the last world showed them.
    hands_world: super::hands::Hands,
    /// [Gap 8] Enemies that cannot be hurt and until when (exclusive), as the last world gave them.
    protected: Vec<(Place, u32)>,
    /// [Gap 8] [measure] Ticks a shot was held off a protected target.
    protected_held: u32,
    /// [patch 179] [measure] Its protected enemies that truly fired in their life (the bench's count only).
    #[cfg(test)]
    shooters: Vec<Place>,
    /// [Gap 7] [measure] Ticks its keys were gated by broken hands (aim, fire, a reload, a throw kept back).
    hands_gated: u32,
    /// The aim's slow wander about the target, radians (yaw, pitch).
    wander: (f32, f32),
    /// Drawn per target: it aims down the sights nearer than `ads_near_m`;
    /// it crouches to fire (`FireTuning::crouch_chance`); it side-steps
    /// while it fires (`FireTuning::strafe_chance`).
    ads_near: bool,
    /// Since when its aim is pressed (`CombatTuning::aim_in_first`).
    aim_since: Option<u32>,
    crouch_fire: bool,
    /// Brief off-head-level crouch-peek window on first contact against an active `HeldLine` shooter.
    anti_preaim_until: Option<u32>,
    /// Frag released toward a held spot or position: `(spot_id, target_at, blast_at)`, taken by `think::react`.
    flushed_frag: Option<(Option<u32>, Vec3, u32)>,
    /// Team smoke tuning cached by [`Self::look_through`] so [`Self::fire_through`] checks live smoke clouds.
    smoke_tuning: super::tuning::SmokeTuning,
    /// Whether the bot was carrying an objective on the latest tick (gates [`Self::empty_reload_sent`]).
    carrying: bool,
    strafe_fire: bool,
    /// The side step: the key held (0: still) and until when.
    strafe: u32,
    strafe_until: u32,
    /// The last way it stepped, to step the other way next.
    strafe_last: u32,
    /// [aimpoint] The target's parts that show, the view's line
    /// ([`Self::look`]).
    sight: super::aimpoint::Sight,
    /// The last tick's lapse of the target's sight, if it was one
    /// ([`Self::take_lapse`]).
    lapse: Option<Lapse>,
    /// [recoil] The kick of the weapon in hand, when its trigger fires,
    /// and how much the kick moved the view at this tick's weapon update.
    recoil: Recoil,
    /// The kicks its weapons kick by ([`Kicks`]): the game data's unless a weapon lab's ([`Self::retune`]).
    kicks: Kicks,
    cadence: Cadence,
    kick_step: f32,
    /// The kick the view had at the start of this tick's weapon update (what [`Self::weapon_tick`] returned).
    kick_before: f32,
    /// The mirror counts the shots the weapon can fire ([`CombatTuning::mirror_gated`], set each tick by [`Self::gate_mirror`]), and the
    /// earliest the client's weapon can fire again, ms: the last counted shot's fire clip, and the bolt after it.
    gated: bool,
    ready_at: f32,
    /// [bench] The mirror's kick after the tick's turn and before its shots (pitch units), and the shots it counted in the tick:
    /// what the stand-in's own kick is read against.
    #[cfg(test)]
    seen: (f32, u8),
}

/// Minimum bullet pierce required to shoot through cover in [`Reflex::fire_through`]
/// (buckshot pellets at `<= 0.05` cannot penetrate wood/cars).
const FIRE_THROUGH_MIN_PIERCE: f32 = 0.05;

/// Effective armor-piercing value (`bullet_pierce * ammo.k_arp`) for `weapon`, cached once per process.
fn weapon_pierce_of(weapon: &str) -> Option<f32> {
    use std::sync::OnceLock;
    use survarium::v026g::loadouts::{BotTier, STARTER};
    static TABLE: OnceLock<Vec<(&'static str, f32)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        survarium::v026g::weapons::all()
            .iter()
            .map(|w| {
                let mut tiers = BotTier::ALL.into_iter().flat_map(|tier| {
                    let gear = tier.gear();
                    [gear.flanker, gear.support, gear.rusher, gear.camper]
                        .into_iter()
                        .chain(gear.rusher_options.iter().map(|&(_, kit)| kit))
                });
                let k_arp = tiers
                    .find(|gear| gear.weapon == w.name)
                    .map(|gear| gear.ammo)
                    .or_else(|| (STARTER[0].1 == w.name).then_some(STARTER[1].1))
                    .and_then(survarium::v026g::damage::ammo_named)
                    .map_or(1.0, |ammo| ammo.k_arp);
                (w.name, w.bullet_pierce * k_arp)
            })
            .collect()
    });
    table.iter().find(|&&(name, _)| name == weapon).map(|&(_, p)| p)
}

/// The bearing of `to` from `from`, radians.
fn bearing(from: Vec3, to: Vec3) -> f32 {
    yaw_of([to.x - from.x, to.z - from.z])
}

/// How far the view of `me` is off looking at `point` (plus `error`),
/// radians.
fn off_by(me: &PlaceView, point: Vec3, error: (f32, f32)) -> f32 {
    let eye = me.eye();
    let (dx, dz) = (point.x - eye.x, point.z - eye.z);
    let want_yaw = yaw_of([dx, dz]) + error.0;
    let want_pitch = (point.y - eye.y).atan2(dx.hypot(dz)) + error.1;
    wrap(want_yaw - me.yaw)
        .abs()
        .max((want_pitch - me.pitch).abs())
}

/// Play 7: whether a peek from `spot` is another angle on `enemy` than the
/// last one, from `last`.
fn another_angle(enemy: Vec3, last: Vec3, spot: Vec3, c: &CombatTuning) -> bool {
    wrap(bearing(enemy, spot) - bearing(enemy, last)).abs() >= c.repeek_min_deg.to_radians()
        || spot.distance_xz(last) >= c.repeek_min_m
}

fn step_toward(from: Vec3, to: Vec3, m: f32) -> Vec3 {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let d = dx.hypot(dz).max(1e-3);
    Vec3::new(from.x + dx / d * m, from.y, from.z + dz / d * m)
}

/// Audit issue 8: whether `gun`'s cone from the hip (the weapon's base and
/// the player's stance and movement value times its hip multiplier,
/// `survarium::v026g::weapons`) keeps the shots on a body `distance` away:
/// `hip_cone_share` of its half within `body_half_m` of him. Moving as the
/// game reads it, from the keys (forward xor back, left xor right), or
/// `strafing` (it side-steps to fire).
fn hip_cone_fits(me: &PlaceView, gun: &Gun, strafing: bool, distance: f32, c: &CombatTuning) -> bool {
    use survarium::v026g::weapons::{Stance, character_dispersion};
    let keys = me.keys;
    let fb = keys & (key::FORWARD | key::BACK);
    let lr = keys & (key::LEFT | key::RIGHT);
    let stance = Stance {
        crouched: keys & key::CROUCH != 0,
        moving: strafing
            || fb == key::FORWARD
            || fb == key::BACK
            || lr == key::LEFT
            || lr == key::RIGHT,
        sprinting: keys & key::SPRINT != 0,
        jumping: keys & key::JUMP != 0,
        aimed: false,
    };
    let d = &gun.dispersion;
    let cone = d.cone_deg(character_dispersion().of(stance, d), 0.0, false);
    (cone * 0.5 * c.hip_cone_share).to_radians().tan() * distance <= c.body_half_m
}

/// Whether the seen enemy `other` takes the target from the seen `kept`
/// (audit issue 4: a bot aimed 44-46 m away with the owner in its sight at
/// 22-28 m): within `shoot_range_m` while the kept one is beyond it; else
/// much nearer (`switch_share` of its distance), or nearer than
/// `switch_near_m` and `switch_margin_m` nearer. Never one beyond
/// `shoot_range_m` over a kept one within it.
fn presses_more(
    me: &PlaceView,
    kept: &SeenTrack,
    other: &SeenTrack,
    shoot_range_m: f32,
    c: &CombatTuning,
) -> bool {
    let (far, near) = (
        kept.at().distance_xz(me.feet),
        other.at().distance_xz(me.feet),
    );
    // An enemy inside effective shootable range always beats an unshootable
    // out-of-range target; never switch off a shootable enemy onto an unshootable one.
    let kept_shootable = far <= shoot_range_m;
    let other_shootable = near <= shoot_range_m;
    if other_shootable && !kept_shootable {
        return true;
    }
    if kept_shootable && !other_shootable {
        return false;
    }
    if near < far * c.switch_share {
        return true;
    }
    near < c.switch_near_m && near + c.switch_margin_m <= far
}

/// Scales the grenade roll cooldown by `[0%, -25%]` across `skill` `0.60 -> 0.75`
/// (`high_skill_readiness`), preserving bit-identical baseline pacing for `skill <= 0.60`.
pub(crate) fn grenade_roll_cooldown_ms(base_ms: u32, skill: f32) -> u32 {
    let readiness = super::signals::high_skill_readiness(skill);
    if readiness == 0.0 {
        base_ms
    } else {
        ((base_ms as f32) * (1.0 - 0.25 * readiness)).round() as u32
    }
}

/// A point `m` metres from `from` along the yaw `bearing`.
fn along(from: Vec3, bearing: f32, m: f32) -> Vec3 {
    let [fx, fz] = forward(bearing);
    Vec3::new(from.x + fx * m, from.y, from.z + fz * m)
}

impl Reflex {
    /// [fix-team 5 T7] The held-spot frag's share at the bot's skill (`skill.tactics.frags`; 1 with the tactics off).
    pub fn set_held_frag_share(&mut self, share: f32) {
        self.held_frag_share = HeldFragShare(share.clamp(0.0, 1.0));
    }

    /// A reflex for a bot carrying `arms` (`None`: [`Arms::fallback`]).
    pub fn armed(arms: Option<&'static Arms>) -> Self {
        static BORN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        Self {
            arms,
            grenade_stats: GrenadeStats {
                born: BORN.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                ..GrenadeStats::default()
            },
            ..Self::default()
        }
    }

    /// A reflex for a bot carrying `arms` with `carried` rounds of weapon
    /// 1 left in its kit.
    pub fn armed_carrying(arms: Option<&'static Arms>, carried: u32) -> Self {
        Self {
            carried: Some(carried),
            ..Self::armed(arms)
        }
    }

    pub fn arms(&self) -> Option<&'static Arms> {
        self.arms
    }

    /// The kicks its weapons kick by.
    pub fn kicks(&self) -> Kicks {
        self.kicks
    }

    /// A reflex whose weapons kick by `kicks`: a new life's keeps the last's.
    pub fn kicking_by(mut self, kicks: Kicks) -> Self {
        self.kicks = kicks;
        self
    }

    /// A weapon lab switch at `now` (`docs/notes/weapon-lab.md`, "Bots"): its weapons are `arms`' (the same kit under the
    /// new table) and kick by `kicks`. What is under way goes on at the new pace, as in the games: a trigger held, a
    /// reload (its rest by the ratio of a whole reload from empty), a press's wait, the kick.
    pub fn retune(&mut self, now: u32, arms: Option<&'static Arms>, kicks: Kicks) {
        self.kicks = kicks;
        self.recoil.retune(kicks.0);
        let Some(arms) = arms else {
            return;
        };
        self.arms = Some(arms);
        let Some(hands) = self.hands.as_mut() else {
            return;
        };
        let old = hands.held().gun;
        hands.retune(arms);
        let new = hands.held().gun;
        let paced = |ms: u32, old: f32, new: f32| if old > 0.0 { (ms as f32 * new / old).round() as u32 } else { ms };
        self.held_ms = paced(self.held_ms, old.shot_ms(), new.shot_ms());
        let whole = |gun: &Gun| gun.reload_ms(0, gun.magazine) as f32;
        if let Some(rest) = self.busy_until.checked_sub(now) {
            self.busy_until = now + paced(rest, whole(old), whole(new));
        }
        if let Some(rest) = self.next_press.checked_sub(now) {
            self.next_press = now + paced(rest, old.cycle_ms() as f32, new.cycle_ms() as f32);
        }
    }

    /// [Gap 15] The life is in another kit than the one its arms were of (the world's `current_index`): its weapons are
    /// that kit's, with `carried` rounds of its ammo, as at a spawn in it. What the ledger counted of the other kit's
    /// weapon goes (its rounds, a reload or a switch under way, the shots' clocks, the kept ticks); the rest of the life
    /// (targets, sights, plays, memory) stays.
    pub fn rearm(&mut self, arms: &'static Arms, carried: u32) {
        self.arms = Some(arms);
        self.carried = Some(carried);
        self.hands = None;
        self.journal.clear();
        self.busy_until = 0;
        self.reload_note = None;
        self.loop_end = None;
        self.emptied = None;
        self.clip_end = 0;
        self.ready_at = 0.0;
        self.held_ms = 0;
        self.press_until = 0;
        self.next_press = 0;
        self.fired = (0, 0);
        self.recoil.reset();
    }

    /// Where play 7 (the hide from an outranging enemy) is: "open", "hiding" (walking to the spot or waiting at it) or
    /// "peeking" (back at another angle). For the bench's tallies.
    pub fn cover_state(&self) -> &'static str {
        match self.cover {
            Cover::Open => "open",
            Cover::Hiding { .. } => "hiding",
            Cover::Peeking { .. } => "peeking",
        }
    }

    /// The rounds of weapon 1 its kit has left, in it and to load.
    pub fn left(&self) -> u32 {
        match &self.hands {
            Some(hands) => hands.primary.rounds + hands.primary.spare,
            None => self
                .carried
                .unwrap_or(self.arms.unwrap_or_else(Arms::fallback).primary.1),
        }
    }

    /// A resupply zone's top-up: `rounds` more of weapon 1's ammo in the
    /// stack (the magazine is not touched; the reload habit loads it).
    pub fn top_up(&mut self, rounds: u32) {
        match &mut self.hands {
            Some(hands) => hands.primary.spare += rounds,
            None => self.carried = Some(self.left() + rounds),
        }
    }

    /// Nothing to fire: weapon 1 has no round in it nor to load, and no
    /// pistol with one (the kit's ammo lasts the match: dry until a spawn
    /// with another kit).
    /// [threat.concede, item 15] Its last hit from a shooter it sensed: where he was, where it stood, when (none in a new life:
    /// the reflex is new each life).
    pub fn last_hit(&self) -> Option<super::concede::Hit> {
        self.last_hit
    }

    pub fn dry(&self) -> bool {
        match &self.hands {
            Some(hands) => hands.primary.dry() && hands.pistol.is_none_or(|p| p.dry()),
            None => {
                self.left() == 0
                    && self
                        .arms
                        .unwrap_or_else(Arms::fallback)
                        .pistol
                        .is_none_or(|(_, rounds)| rounds == 0)
            }
        }
    }

    /// [A302 camper calibration, bench only] The share of targets the stand-in camper aims at the head first
    /// (`SRP_BENCH_CAMPER_HEAD`).
    #[cfg(test)]
    pub(crate) fn bench_head_share(&mut self, share: Option<f32>) {
        self.sight.set_head_share(share);
    }

    /// [A302 camper calibration, bench only] The hide a hit began is dropped (`SRP_BENCH_CAMPER_HOLD_FIRE`).
    #[cfg(test)]
    pub(crate) fn bench_open_cover(&mut self) {
        if matches!(self.cover, Cover::Hiding { .. }) {
            self.cover = Cover::Open;
        }
    }

    /// [A302 camper calibration, bench only] Since when the stand-in camper holds his scope, or none
    /// (`SRP_BENCH_CAMPER_SCOPED`): it counts toward his aim-in ([`Self::aim_from`]).
    #[cfg(test)]
    pub(crate) fn bench_scoped(&mut self, since: Option<u32>) {
        self.bench_scoped_since = since;
    }

    /// [`CombatTuning::gate_from_client`] When the client lets the sights come up by `gate`: the sprint's end and
    /// `sprint_out_ms`, a reload's or a switch's end (`busy_until`), and for a gun that chambers a round (a bolt, a pump)
    /// the chambering's end.
    pub fn aim_open(&self, gate: ClientGate) -> u32 {
        let sprint = self.sprinted_at.map_or(0, |at| at + gate.sprint_out_ms);
        let jump = self.jumped_at.map_or(0, |at| at + gate.jump_ms);
        let chambered = if self.held_gun().chamber_ms > 0 { self.ready_at.ceil() as u32 } else { 0 };
        sprint.max(jump).max(self.busy_until).max(chambered)
    }

    /// The aim-in's start for an aim pressed at `since`: not before [`Self::aim_open`].
    fn aim_from(&self, since: u32, c: &CombatTuning) -> u32 {
        let from = since.max(self.aim_open(c.gate_from_client));
        // [A302 camper calibration, bench only] A held scope's start when earlier (`SRP_BENCH_CAMPER_SCOPED`).
        #[cfg(test)]
        if let Some(scoped) = self.bench_scoped_since {
            return from.min(scoped);
        }
        from
    }

    /// The weapon in hand (weapon 1 before the life's first use).
    pub fn held_gun(&self) -> &'static Gun {
        match &self.hands {
            Some(hands) => hands.held().gun,
            None => self.arms.unwrap_or_else(Arms::fallback).primary.0,
        }
    }

    /// This life's weapons, from its arms at the first use.
    pub fn hands(&mut self) -> &mut Hands {
        let arms = self.arms.unwrap_or_else(Arms::fallback);
        let carried = self.carried.unwrap_or(arms.primary.1);
        self.hands.get_or_insert_with(|| {
            Hands::of(&Arms {
                primary: (arms.primary.0, carried),
                ..*arms
            })
        })
    }

    pub fn target(&self) -> Option<Place> {
        self.target
    }

    /// Match time (ms) when this bot last had a visible enemy in its reflex, or `0` if none yet.
    pub fn last_seen(&self) -> u32 {
        self.last_seen
    }

    /// [friends] The teammate it held fire for at its last tick, if any.
    pub fn held_for(&self) -> Option<super::friends::Held> {
        self.held_for
    }

    /// [friends] The trace line of the last tick's shot, fired or held,
    /// with the teammate nearest to the line as the bot had him
    /// ([`super::friends::closest`]), if he was within
    /// [`FRIEND_NOTE_ROOM_M`] of blocking it.
    pub fn take_friend_note(&mut self) -> Option<serde_json::Value> {
        self.friend_note.take()
    }

    /// [measure] The fire gates of the last tick it ran or was kept from
    /// running ([`gate`]).
    pub fn gates(&self) -> Gates {
        self.gates
    }

    /// [measure] What the weapon mods did to this life's reloads.
    pub fn mod_counts(&self) -> ModCounts {
        self.mod_counts
    }

    /// [measure] The last reload started, if any.
    pub fn reload_note(&self) -> Option<ReloadNote> {
        self.reload_note
    }

    /// [measure] Its own numbers at its last shot, if any (A228).
    pub fn fire_aim(&self) -> Option<FireAim> {
        self.fire_aim
    }

    /// [measure] [A241] Its ticks with the trigger held and the aim sway taken back, and the degrees taken back in all.
    pub fn sway_taken(&self) -> (u32, f32) {
        self.sway_taken
    }

    /// [measure] [range-fire] Its bursts begun this life.
    pub fn burst_stats(&self) -> BurstStats {
        let mut stats = self.burst_stats;
        if let Some(open) = self.burst_open {
            stats.realise(open);
        }
        stats
    }

    /// [measure] [range-fire] The trigger was pressed at `now`: the open burst's last fire tick; [TR2] with `tracing`, the
    /// fired burst of `place` at `target` (`distance` m) by the path `how` (`smoke`: sprayed into his cloud) goes on, or a
    /// new one begins.
    fn burst_fired(
        &mut self,
        now: u32,
        place: Place,
        (target, distance, how, smoke): (Place, f32, &'static str, bool),
        class: WeaponClass,
    ) {
        if let Some(open) = &mut self.burst_open {
            open.last = Some(now);
        }
        self.fire_target = Some(target);
        if !self.tracing {
            return;
        }
        match &mut self.fired_burst {
            Some(f) if f.target == target && f.how == how && now <= f.last + FIRED_GAP_MS => {
                f.last = now;
                f.presses += 1;
                f.smoke |= smoke;
            }
            _ => {
                self.close_fired();
                let (first, last, presses, rounds) = (now, now, 1, 0);
                let burst = FiredBurst { place, target, distance, class, how, smoke, first, last, presses, rounds };
                self.fired_burst = Some(burst);
            }
        }
    }

    /// [TR2] The fired burst ends: its record for the trace.
    fn close_fired(&mut self) {
        if let Some(f) = self.fired_burst.take() {
            self.fired_notes.push(f.json());
        }
    }

    /// [TR2] The records of the fired bursts that ended since the last call (with `tracing`).
    pub fn take_fired_notes(&mut self) -> Vec<serde_json::Value> {
        std::mem::take(&mut self.fired_notes)
    }

    /// [accuracy] The rounds its shots fired at each target at `until` and before, not taken yet.
    pub fn take_rounds_at(&mut self, until: u32) -> Vec<(Place, u32)> {
        self.rounds_at.take_until(until)
    }

    /// [measure] [range-fire] The open burst ends: its realised length into the stats.
    fn close_burst(&mut self) {
        if let Some(open) = self.burst_open.take() {
            self.burst_stats.realise(open);
        }
    }

    /// [range-fire] The note of the burst begun last, once: planned length, band, the draw and the pull in effect.
    pub fn take_burst_note(&mut self) -> Option<serde_json::Value> {
        self.burst_note.take()
    }

    /// [A241] What its host says of the client's aim sway, each tick before [`Self::tick`].
    pub fn set_client_sway(&mut self, sway: super::recoil::ClientSway) {
        self.client_sway = sway;
    }

    /// [measure] The end of the last round-by-round reload's loop, if any: the
    /// rounds the client put in, of those it was to.
    pub fn loop_end(&self) -> Option<LoopEnd> {
        self.loop_end
    }

    /// [measure] The gate trace note made since the last call (with
    /// `tracing`), if any.
    pub fn take_gate_note(&mut self) -> Option<serde_json::Value> {
        self.gate_note.take()
    }

    /// The target as seen: noticed ([`Memory::seen`]).
    fn seen_target(
        &self,
        memory: &Memory,
        target: Place,
        now: u32,
        sight_now: u32,
    ) -> Option<SeenTrack> {
        memory.seen(target, now, sight_now)
    }

    /// The target is no more (none seen): [measure] noted as lost at `now`.
    fn lose_target(&mut self, now: u32) {
        self.anti_preaim_until = None;
        if let Some(who) = self.target.take() {
            self.lost = Some((who, now));
        }
    }

    /// [measure] The gates of the tick at `now`: those noted already this
    /// tick are kept, an earlier tick's dropped.
    fn gate_tick(&mut self, now: u32) -> &mut Gates {
        if self.gates.at != now {
            self.gates = Gates {
                at: now,
                ..Gates::default()
            };
        }
        &mut self.gates
    }

    /// [measure] The bot's own gates before its tick: the play allows no
    /// fire; a jump is held (by the source [`Self::jumped`] noted).
    /// The heal habit's word for this tick (`None`: nothing to press).
    pub fn set_heal(&mut self, wish: Option<HealWish>) {
        self.heal_wish = wish;
    }

    /// A heal cover walk begun within the last 1.6 s of the last tick (the
    /// bench's situation bit).
    pub fn heal_walking(&self) -> bool {
        matches!((self.heal_walk_at, self.last_tick), (Some(at), Some(now)) if now < at + HEAL_WALKING_MS)
    }

    pub fn outer_gates(&mut self, now: u32, play_off: bool, jump_held: bool) {
        let jump = self.jump_gate();
        let g = self.gate_tick(now);
        if play_off {
            g.bits |= gate::PLAY;
        }
        if jump_held {
            g.bits |= jump;
        }
    }

    /// [measure] Getting unstuck had the keys at `now`: no tick ran.
    pub fn skipped_tick(&mut self, now: u32) {
        self.gate_tick(now).bits |= gate::UNSTICK;
    }

    /// [measure] A use in reach took the view at `now`: the shot given back.
    pub fn gate_using(&mut self, now: u32) {
        self.gate_tick(now).bits |= gate::USING;
    }

    /// [measure] A jump pressed (`by`: "route", "hop", "unstick") starts a
    /// hold: its source, for the hold's ticks.
    pub fn jumped(&mut self, by: &str) {
        self.jump_by = match by {
            "route" => gate::JUMP_ROUTE,
            "hop" => gate::JUMP_HOP,
            "unstick" => gate::JUMP_UNSTICK,
            _ => gate::JUMP_OTHER,
        };
    }

    /// [measure] The source of the jump held, as a gate.
    fn jump_gate(&self) -> u32 {
        if self.jump_by == 0 {
            gate::JUMP_OTHER
        } else {
            self.jump_by
        }
    }

    /// [measure] The jump held took this tick's trigger at `now`.
    pub fn gate_jump(&mut self, now: u32) {
        let jump = self.jump_gate();
        self.gate_tick(now).bits |= jump;
    }

    /// [play 20] The throws let go since the last call ("throws a grenade
    /// at (x, y, z), blast at <ms>") and those given up for a teammate in
    /// the blast ("holds a grenade back at (x, y, z): teammate <place>").
    pub fn take_throw_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.throw_notes)
    }

    /// [A393, fix-move] The enemy the sights go up at, each think ([`SightsUp::pick`]; `None`: none at the last corner).
    pub fn set_sights_up(&mut self, pick: Option<SightsUp>) {
        self.sights_up_pick = pick;
    }

    /// [fix-move] Why the sights-up aim yields this tick (the driver's, from the route ahead; `None`: it does not).
    pub fn set_sights_yield(&mut self, why: Option<SightsYield>) {
        self.sights_yield = why;
    }

    /// [A391] A Breach's go: throw first, the next grenade roll not paced until `until` (the go's time).
    pub fn throw_first(&mut self, until: u32) {
        self.breach_throw_until = Some(until);
    }

    /// Squad frag execute order at `at` until `until`: bypasses roll lockout and selects `PlaceSource::Order` (`chance = 1.0`).
    pub fn throw_first_at(&mut self, at: Vec3, until: u32) {
        self.breach_throw_until = Some(until);
        self.throw_order = Some((at, until));
    }

    /// Whether this bot has an active frag execute order/throw or recently threw a frag within `recent_ms` of `now`.
    pub fn has_active_frag_execute(&self, now: u32, recent_ms: u32) -> bool {
        self.throw.is_some()
            || self.throw_order.is_some_and(|(_, until)| now < until)
            || self.breach_throw_until.is_some_and(|until| now < until)
            || self.last_throw.is_some_and(|t| now.saturating_sub(t) <= recent_ms)
    }

    /// Recent enemy place this reflex directly fired on within `within_ms` of `now`.
    pub fn last_fire_target(&self, now: u32, within_ms: u32) -> Option<Place> {
        self.last_fire
            .filter(|&(_, at)| now.saturating_sub(at) <= within_ms)
            .map(|(who, _)| who)
    }

    #[cfg(test)]
    pub(super) fn tempo(&self) -> CombatTempo {
        self.tempo
    }

    #[cfg(test)]
    pub(super) fn throw_order(&self) -> Option<(Vec3, u32)> {
        self.throw_order
    }

    #[cfg(test)]
    pub(super) fn next_grenade_roll(&self) -> u32 {
        self.next_grenade_roll
    }

    /// [A393] The debug lines since the last think (the think logs them at debug level with the bot's place).
    pub fn take_debug_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.debug_notes)
    }

    /// [measure] How long ago, ms, the last grenade was let go.
    pub fn thrown_ago(&self, now: u32) -> Option<u32> {
        self.last_throw.map(|at| now.saturating_sub(at))
    }

    /// [measure] Whether the legs are in the push after a grenade at `now`.
    pub fn after_grenade(&self, now: u32) -> bool {
        self.push
            .is_some_and(|p| p.why == LegsWhy::AfterGrenade && p.from <= now && now < p.until)
    }

    /// Whether the last shot of this bot at `victim` left within `window_ms` before a bullet hit on him made at the
    /// world's time `hit_ms` (the bot decides up to the encoder's lead ahead of the world, so a shot that far past it
    /// still counts): the hit marker of its own bullet. When it did, the time of the shot and the share of a body's
    /// pool the nominal damage of the weapon it fires is ([`Gun::bullet_damage`]).
    pub fn shot_landed(&self, victim: Place, hit_ms: u32, window_ms: u32) -> Option<(u32, f32)> {
        let lead = (super::encode::LEAD_TICKS + 1) * survarium::v026g::match_msgs::TICK_MS;
        self.last_fired
            .filter(|&(who, at)| who == victim && at <= hit_ms.saturating_add(lead) && hit_ms.saturating_sub(at) <= window_ms)
            .map(|(_, at)| (at, self.held_gun().bullet_damage.clamp(0.0, 1.0)))
    }

    /// [measure] What fire through cover did this life.
    pub fn through_stats(&self) -> ThroughStats {
        self.through_stats
    }

    /// [measure] What the outranged rule did this life.
    pub fn outranged_stats(&self) -> OutrangedStats {
        self.outranged_stats
    }

    pub fn worth_stats(&self) -> WorthStats {
        self.worth_stats
    }

    /// The notes of the decisions the worth made since the last call (a target taken for what he is
    /// worth, a flank glance): one per decision.
    pub fn take_worth_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.worth_notes)
    }

    /// TEST ONLY: this bot fired at `victim` at `at`.
    #[cfg(test)]
    pub(crate) fn fired_on(&mut self, victim: Place, at: u32) {
        self.last_fired = Some((victim, at));
    }

    /// TEST ONLY: [TR2] the trigger pressed at `now` at `target`, 30 m off, by the seen path with a rifle (`burst_fired`).
    #[cfg(test)]
    pub(crate) fn pressed_at(&mut self, now: u32, place: Place, target: Place) {
        self.burst_fired(now, place, (target, 30.0, "seen", false), WeaponClass::Rifle);
    }

    /// The world's word on the last bullet that hit this bot (none: no hit in its life so far).
    pub fn bullet_hit(&mut self, last_hit_ms: Option<u32>) {
        self.bullet_hit_at = last_hit_ms;
    }

    /// The hurt enemy it pushes on now and until when: the team's cap counts this bot while it does
    /// (`Wounds::push_claim`), and not after (`Wounds::push_release`).
    pub fn pushing(&self) -> Option<(Place, u32)> {
        match self.push {
            Some(Push { why: LegsWhy::Finish(victim), until, .. }) => Some((victim, until)),
            _ => None,
        }
    }

    /// The place a grenade was decided on since the last call: the team's
    /// claim on it (`TeamKnowledge::claim_throw`).
    pub fn take_throw_claim(&mut self) -> Option<Vec3> {
        self.throw_claim.take()
    }

    /// A frag just released toward a held spot or position: `(spot_id, at, released_at)`, once,
    /// so `think::react` can mark the target `HeldLine` flushed (`threat::ThreatSpots::note_flushed`).
    pub fn take_flushed_frag(&mut self) -> Option<(Option<u32>, Vec3, u32)> {
        self.flushed_frag.take()
    }

    /// [measure] What the grenade logic has done this life, counted as it
    /// ran; nothing decides by it.
    pub fn grenade_stats(&self) -> GrenadeStats {
        self.grenade_stats
    }

    /// The kit's frags now, as the last poll told (none: the kit was not read).
    pub fn frags_left(&self) -> Option<u16> {
        self.frags_left
    }

    /// A test's cover rule, as a think's `Situation::cover` gives it.
    #[cfg(test)]
    pub fn set_cover_rule(&mut self, rule: Option<super::tuning::CoverRule>) {
        self.cover_rule = rule;
    }

    /// The kit's frags now, for the grenade logic ([`CombatTuning::grenade_kit_cap`]).
    pub fn set_frags_left(&mut self, frags: Option<u16>) {
        self.frags_left = frags;
    }

    /// Rolls for a grenade refused this life because the kit held no frag.
    pub fn refused_no_frag(&self) -> u32 {
        self.refused_no_frag
    }

    /// Grenades thrown this life.
    pub fn grenades_thrown(&self) -> u8 {
        self.thrown
    }

    /// Hit with no shooter sensed at the last think: where it stood and
    /// the direction its HUD's hit marker showed, once (its team's
    /// "shot from there" callout).
    pub fn take_hit_note(&mut self) -> Option<(Vec3, f32)> {
        self.hit_note.take()
    }

    /// [A227] The hit marker's direction its look is on at `now` (a threat the marker made, under way).
    #[cfg(test)]
    pub fn marker(&self, now: u32) -> Option<f32> {
        self.threat.filter(|t| now < t.until).and_then(|t| t.bearing)
    }

    /// Maximum acquisition / firing ceiling for the currently held weapon:
    /// `bolt_range_m` for bolt-action rifles, `aim.range_m` otherwise.
    fn target_ceiling_m(&self, aim: &AimTuning) -> f32 {
        let gun = self.held_gun();
        if gun.handling == Handling::Bolt {
            aim.combat.fire.bolt_range_m.max(aim.range_m)
        } else {
            aim.range_m
        }
    }

    /// Effective shootable range for the currently held weapon at `now`
    /// (widened to the ceiling for `hit_shot_ms` after a combat hit).
    fn shoot_range_m(&self, now: u32, aim: &AimTuning) -> f32 {
        let ceiling_m = self.target_ceiling_m(aim);
        let c = &aim.combat;
        if self.hit_at.is_some_and(|at| now < at + c.hit_shot_ms) {
            ceiling_m
        } else {
            c.fire_range_m(self.held_gun(), ceiling_m)
        }
    }

    /// At a think, with the view alone: the target and the turn to a sound
    /// (the first form; [`Self::think_with`] does everything).
    pub fn think(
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

    /// At a think: the target, and plays 5, 7, 11, 19, 20 and 21.
    #[allow(clippy::too_many_arguments)]
    pub fn think_with(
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
        self.new_life(me);
        self.tempo = sit.tempo;
        let health_drop = self
            .health
            .is_some_and(|before| me.health <= before - c.hit_drop);
        // [FT1] What this think's hits took from its pools (one shot's pellets land together).
        let pools = sit.pools.unwrap_or(super::pools::Pools::of_body(me.health));
        let (since, before) = self.pools.replace((now, pools)).map_or((None, pools), |(at, before)| (Some(at), before));
        let felt = PoolsHit { before, after: pools };
        self.health = Some(me.health);
        let hit = match sit.hit_source {
            HitSource::EnemyOnly { enemy_hit_ms } => {
                let fresh = enemy_hit_ms.filter(|&at| {
                    at >= me.spawned && self.seen_enemy_hit_at.is_none_or(|prev| at > prev)
                });
                if let Some(at) = fresh {
                    self.seen_enemy_hit_at = Some(at);
                    true
                } else {
                    if health_drop {
                        log::trace!(
                            "reflex: ignoring non-enemy health drop at {now} ms (enemy_hit_ms={enemy_hit_ms:?}, seen={:?})",
                            self.seen_enemy_hit_at
                        );
                    }
                    false
                }
            }
            _ => health_drop,
        };
        if hit {
            self.hit_at = Some(now);
        }
        self.known = Known::of_enemies(sit.view, sit.team, (me.team, me.place), now, c.worth.told_ms);
        self.cover_rule = sit.cover;
        let hit_before = self.hit_by;
        self.threats(me, sit.view, memory, now, hit, c);
        if hit {
            let range_m = c.fire_range_m(self.held_gun(), self.target_ceiling_m(aim));
            let reach_m = c.hit_reach_m(self.held_gun(), range_m);
            let beyond = self.weigh_hit(sit, &felt, (since, (range_m, reach_m), c.outranged_hit_share), now);
            let new = self.keep_hit(hit_before, now, c.outranged_hit_share);
            if let Some(new) = new.filter(|_| beyond && self.hit_by != new) {
                let kind = sit.weapons.get(new.who).copied().flatten();
                self.outranged_stats.hits[OutrangedStats::kind_index(kind)][4] += 1;
            }
        }
        self.choose(me, Some(sit.view), sit.tactics, sit.team, memory, now, aim, skill, rng);
        self.glances(me, sit, memory, now, c);
        if self.target.is_some() || hit {
            self.duel_until = now + c.duel_ms;
        }
        self.trade_watch(sit, now, c);
        self.watch_enemies(sit.view, memory, now, c);
        // Dry (nothing to fire): no push at an enemy's reload.
        if !self.dry() {
            self.punish(me, sit, memory, now, c, rng);
        }
        if !memory.all_seen(now, sit.view.clock).is_empty() {
            self.last_seen = now;
        }
        self.finish(me, sit, memory, now, c);
        if let Some(push) = self.push
            && sit.tactics.is_some_and(|t| !t.fine_goal(push.toward, now, sit.side))
        {
            log::trace!("reflex: cancelling {:?} push — target no longer fine_goal", push.why);
            self.push = None;
        }
        if hit {
            // Shot at: the side step turns the other way at once.
            if self.target.is_some() {
                self.step_aside(now, c, rng);
            }
            self.break_sight(me, sit, memory, now, true, true, c.hide_m, c, rng);
        }
        if let Some((wish, at)) = self.heal_walk.take() {
            self.heal_cover(wish, at, me, sit, memory, now, c, rng);
        }
        // The magazine out with a target seen: out of sight to reload, else
        // reload where it stands. (Out of ammo too, it takes the pistol
        // where it stands: [`Self::reload`].)
        let empty = self.hands().held().needs_reload();
        if empty && self.target.is_some() && !self.reload_here {
            self.break_sight(me, sit, memory, now, false, true, c.hide_m, c, rng);
            self.reload_here = !matches!(self.cover, Cover::Hiding { .. });
        }
        self.reload_in_cover(me, sit, memory, now, c, rng);
        self.cover_steps(me, sit, now, c, rng);
        self.matchup(me, sit, memory, now, aim, rng);
        let look = RollView {
            me,
            sit,
            memory,
            now,
        };
        self.grenade_roll(look, aim, skill, rng);
    }

    /// [aimpoint] Before each [`Self::tick`]: which parts of the target
    /// show from the bot's eyes on `world`'s bullet mesh, and his sight told
    /// to `memory` ([`Self::sight_tick`]). A reflex never told this (no
    /// map) aims at the chest and holds no shot for the world.
    #[cfg(test)]
    pub fn look(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        world: &std::sync::Arc<mapdata::World>,
        memory: &mut Memory,
        sense: &SenseTuning,
        now: u32,
    ) {
        let off = super::tuning::SmokeTuning::default();
        self.look_through(me, view, world, memory, sense, &off, now);
    }

    /// [`Self::look`] through the match's smoke as the team's `smoke` tuning
    /// reads it ([`super::smoke::Clouds::veil`]): parts behind a cloud do not
    /// show, and a target just lost in one may be sprayed ([`super::aimpoint::Aim::Spray`],
    /// continuing fire only).
    #[allow(clippy::too_many_arguments)]
    pub fn look_through(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        world: &std::sync::Arc<mapdata::World>,
        memory: &mut Memory,
        sense: &SenseTuning,
        smoke: &super::tuning::SmokeTuning,
        now: u32,
    ) {
        self.new_life(me);
        self.smoke_tuning = smoke.clone();
        memory.set_sight_target(self.target);
        let looked = self.sight.update(me, self.target, view, world, smoke, now);
        // One note when the aim's look first finds its target behind smoke.
        let smoked = looked.is_some_and(|look| look.fresh && look.look == PartsLook::Smoke);
        if smoked && !self.smoke_lost {
            if let Some(who) = self.target {
                self.smoke_notes.push(format!("lost player {who} to smoke (the aim's look)"));
            }
            #[cfg(test)]
            super::smoke::tally::add(me.team, super::smoke::tally::Event::AimLost);
        }
        if looked.is_some_and(|look| look.fresh) {
            self.smoke_lost = smoked;
        }
        self.sight_tick(me, view, memory, sense, looked);
    }

    /// The smoke notes of the last ticks (a target lost to smoke, a spray begun and ended), for the bot's log.
    pub fn take_smoke_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.smoke_notes)
    }

    /// A smoke note of the senses, kept with the reflex's until its think takes them.
    pub fn note_smoke(&mut self, text: String) {
        self.smoke_notes.push(text);
    }

    /// [smoke] The quick-use key that throws a smoke from the kit now ([`super::view::Tracker::smoke_key`]).
    pub fn set_smoke_key(&mut self, key: Option<u32>) {
        self.smoke_key = key;
    }

    /// [smoke] The sniper that outranges it, retained for [`OUTRANGED_MEMORY_MS`] with sensed posture.
    pub fn outranged_by(&self) -> Option<OutrangedBy> {
        self.outranged_by
    }

    /// [smoke] Whether the kit has a smoke to throw now, and no throw is under way.
    pub fn can_smoke(&self) -> bool {
        // [Gap 7] No throw with both hands broken (0x2E40EC), as of its last tick.
        let hands = self.last_tick.is_none_or(|now| !self.hands_broken(now));
        let cooled = self.last_tick.is_none_or(|now| now >= self.smoke_abort_until);
        hands
            && cooled
            && self.smoke_key.is_some()
            && self.smoke_throw.is_none()
            && self.throw.is_none()
            && self.cloud_hold.is_none()
    }

    /// [A208 `smoke.wait_for_cloud`] Whether it holds for a cloud now.
    pub fn holds_for_cloud(&self) -> bool {
        self.cloud_hold.is_some()
    }

    /// [patch 180] How many cloud holds a toxic cloud ended.
    pub fn toxic_hold_ends(&self) -> u32 {
        self.toxic_hold_ends
    }

    /// [A208 `smoke.wait_for_cloud`] A hold for a mate's cloud from now (`smoke::WaitsFor::Mates`), if nothing has the
    /// legs: no throw, no hold, no target. Whether it was begun.
    pub fn hold_for_cloud(&mut self, wait: super::smoke::CloudWait, me: &PlaceView, now: u32) -> bool {
        if self.cloud_hold.is_some() || self.smoke_throw.is_some() || self.throw.is_some() || self.target.is_some() {
            return false;
        }
        // One hold a crossing: one ended there (a hit, an enemy close, the cap) is not begun again for the same cloud.
        if self
            .hold_ended
            .is_some_and(|(crossing, ended)| crossing.distance_xz(wait.line.crossing) <= HOLD_SAME_CROSSING_M && now < ended + wait.cap_ms)
        {
            return false;
        }
        self.begin_hold(wait, me, now);
        true
    }

    /// [A208] A hold begun, counted from `since`.
    fn begin_hold(&mut self, wait: super::smoke::CloudWait, me: &PlaceView, since: u32) {
        let legs = if me.feet.distance_xz(wait.hold) <= HOLD_AT_M { HoldLegs::Standing(me.feet) } else { HoldLegs::Walking };
        self.cloud_hold = Some(CloudHolding { wait, since, until: since.saturating_add(wait.cap_ms), legs });
        #[cfg(test)]
        super::smoke::tally::wait(me.team, wait.waits_for, super::smoke::tally::Wait::Begun, 1);
    }

    /// [pincer] A hold at a pincer's stage `at` from `now`, looking at `look`, for at most `cap_ms` (a hold under way is replaced).
    pub fn hold_for_pincer(&mut self, at: Vec3, look: Vec3, now: u32, cap_ms: u32) {
        self.pincer_hold = Some(PincerHolding { at, look, since: now, until: now.saturating_add(cap_ms) });
        self.pincer_ended = None;
    }

    /// [pincer] The drive lets the hold go (the teammate staged, or gone): it ends as [`PincerEnd::Released`].
    pub fn release_pincer(&mut self, now: u32) {
        if let Some(h) = self.pincer_hold.take() {
            self.pincer_ended = Some((PincerEnd::Released, now.saturating_sub(h.since)));
        }
    }

    /// [pincer] Whether it was hit at or after `since` (ms).
    pub fn hit_since(&self, since: u32) -> bool {
        self.hit_at.is_some_and(|at| at >= since) || self.bullet_hit_at.is_some_and(|at| at >= since)
    }

    /// [pincer] Whether it holds at a stage now.
    pub fn holds_for_pincer(&self) -> bool {
        self.pincer_hold.is_some()
    }

    /// [pincer] How the last hold at a stage ended and how long it held, ms, once.
    pub fn take_pincer_end(&mut self) -> Option<(PincerEnd, u32)> {
        self.pincer_ended.take()
    }

    /// [smoke] A smoke thrown at `plan` from now, if the kit has one and the hands are free: no throw under way, no
    /// target, no reload or weapon switch. Whether it was begun.
    /// With `wait` (`smoke::CloudWait::of`, `smoke.wait_for_cloud`), after the launch it holds short of the plan's
    /// crossing until the cloud hides the line.
    pub fn start_smoke(&mut self, plan: super::smoke::SmokePlan, now: u32, wait: Option<super::smoke::CloudWait>) -> bool {
        if now < self.smoke_abort_until {
            return false;
        }
        let Some(key) = self.smoke_key.filter(|_| self.can_smoke()) else {
            return false;
        };
        // A smoke waits for no target, except an AntiSniper smoke against the exact sniper that outranges
        // this bot (`outranged_by`): never drop a gun mid-close-range duel.
        let outranged_target = self.outranged_by.is_some_and(|o| Some(o.who) == self.target);
        let fighting = self.target.is_some()
            && !(plan.for_use == super::smoke::SmokeUse::AntiSniper && outranged_target);
        if fighting || now < self.busy_until {
            if fighting {
                log::debug!(
                    "reflex: start_smoke refused ({:?}) while fighting target {:?} (outranged_by={:?})",
                    plan.for_use,
                    self.target,
                    self.outranged_by.map(|o| o.who)
                );
            }
            return false;
        }
        self.smoke_throw = Some(SmokeThrowing {
            plan,
            key,
            started: now,
            phase: SmokePhase::Turning,
            wait,
        });
        match plan.for_use {
            super::smoke::SmokeUse::CrossLane => self.lane_smokes += 1,
            super::smoke::SmokeUse::AntiSniper => self.sniper_smokes += 1,
            _ => {}
        }
        true
    }

    /// [smoke] The lane smokes begun this life.
    pub fn lane_smokes(&self) -> u32 {
        self.lane_smokes
    }

    /// [smoke] The sniper smokes begun this life.
    pub fn sniper_smokes(&self) -> u32 {
        self.sniper_smokes
    }

    /// Re-verifies a planned smoke throw from `me`'s settled feet and actual crouch height just
    /// before pulling the pin: first re-flies the planned `(yaw, pitch)` directly (avoiding
    /// roll-compounding from re-aiming at `plan.at` which is the rolled `rest`), then falls back to
    /// up to 3 bounded `Reach::aim` probes (`plan.at`, then ±1.5 m along `plan.line`) only if the
    /// planned arc now clips or bounces short after coasting. Rejects blocked arcs and near-thrower
    /// wall bounces (`smoke_landing_ok`).
    fn reverify_smoke_aim(
        mesh: &mapdata::RayTree,
        me: &PlaceView,
        plan: &super::smoke::SmokePlan,
        hold_ms: u32,
    ) -> Option<super::smoke::SmokeAim> {
        let reach = super::smoke::Reach {
            mesh,
            grenade: *super::smoke::SmokeGrenade::of_game_data(),
            thrower: arc::Thrower {
                feet: me.feet,
                crouched: me.throw_crouched(),
                launch_ms: arc::launch_after_ms(hold_ms),
            },
        };
        if let Some(aim) = reach.check_aim(plan.aim.yaw, plan.aim.pitch)
            && super::smoke::smoke_landing_ok(me.feet, plan.at, aim.rest)
        {
            return Some(aim);
        }
        if let Some(aim) = reach.aim(plan.at)
            && super::smoke::smoke_landing_ok(me.feet, plan.at, aim.rest)
        {
            return Some(aim);
        }
        // Up to 2 bounded fallback probes shifted ±1.5 m along the planned smoke line.
        let along = Vec3::new(plan.line.eye.x - plan.line.target.x, 0.0, plan.line.eye.z - plan.line.target.z);
        let len = along.x.hypot(along.z);
        if len <= 1e-3 {
            return None;
        }
        let unit = along * (1.0 / len);
        for shift in [1.5_f32, -1.5_f32] {
            let probe = plan.at + unit * shift;
            let Some(floor) = reach.floor(probe) else {
                continue;
            };
            let Some(aim) = reach.aim(floor) else {
                continue;
            };
            if super::smoke::smoke_landing_ok(me.feet, floor, aim.rest)
                && aim.rest.distance_xz(plan.at) <= 4.0
            {
                return Some(aim);
            }
        }
        None
    }

    /// [smoke] A smoke throw's tick ([`SmokeThrowing`]): the bot stands, waits for coasting
    /// horizontal speed to settle, turns to the plan's view, re-verifies the arc from its settled
    /// stance, holds the key `smoke_hold_ms` (the humans' median: no draw) once within
    /// `grenade_within_deg`, lets go, and keeps the look to the launch (`arc::launch_after_ms` of
    /// that hold) and `grenade_look_after_ms` more. Given up after `grenade_give_up_ms` without a
    /// press. `None`: no smoke throw this tick.
    fn smoke_throwing(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        c: &CombatTuning,
        settle_s: f32,
    ) -> Option<Override> {
        let mut t = self.smoke_throw?;
        let mut look = me.eye() + arc::view_forward(t.plan.aim.yaw, t.plan.aim.pitch) * 10.0;
        let hold_ms = c.smoke_hold_ms;
        let mut keys = 0;
        match t.phase {
            // Abort cleanly before pin pull if carrying, hands broken, freshly hit, or a close/non-outranging enemy is spotted.
            SmokePhase::Turning if me.carrying.is_some() => {
                self.smoke_throw = None;
                self.smoke_notes.push(format!("gave up a smoke for {:?}: carrying", t.plan.for_use));
                #[cfg(test)]
                super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning if self.hands_broken(now) => {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: hands broken", t.plan.for_use);
                self.smoke_throw = None;
                self.smoke_notes.push(format!("gave up a smoke for {:?}: hands broken", t.plan.for_use));
                #[cfg(test)]
                super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning if self.hit_since(t.started) => {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: hit during turn", t.plan.for_use);
                self.smoke_throw = None;
                self.smoke_notes.push(format!("gave up a smoke for {:?}: hit", t.plan.for_use));
                #[cfg(test)]
                super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning
                if {
                    let outranged_ok = |who: Place| {
                        t.plan.for_use == super::smoke::SmokeUse::AntiSniper
                            && self.outranged_by.is_some_and(|o| o.who == who)
                    };
                    self.target.is_some_and(|who| !outranged_ok(who))
                        || memory
                            .all_seen(now, view.clock)
                            .iter()
                            .any(|seen| !outranged_ok(seen.who()))
                } =>
            {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: enemy spotted", t.plan.for_use);
                self.smoke_throw = None;
                self.smoke_notes.push(format!("gave up a smoke for {:?}: enemy spotted", t.plan.for_use));
                #[cfg(test)]
                super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning
                if me.speed() <= THROW_SETTLE_MPS
                    && off_by(me, look, (0.0, 0.0)) <= c.grenade_within_deg.to_radians() =>
            {
                if let Some(mesh) = self.sight.ground() {
                    let Some(aim) = Self::reverify_smoke_aim(&mesh, me, &t.plan, hold_ms) else {
                        log::debug!(
                            "reflex: cancelling smoke throw ({:?}) before press: re-verified arc blocked or too close",
                            t.plan.for_use
                        );
                        self.smoke_throw = None;
                        self.smoke_abort_until = now.saturating_add(4_000);
                        self.smoke_notes.push(format!(
                            "gave up a smoke for {:?}: re-verified arc blocked or too close",
                            t.plan.for_use
                        ));
                        #[cfg(test)]
                        super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                        return None;
                    };
                    t.plan.aim = aim;
                    look = me.eye() + arc::view_forward(aim.yaw, aim.pitch) * 10.0;
                    if off_by(me, look, (0.0, 0.0)) <= c.grenade_within_deg.to_radians() {
                        t.phase = SmokePhase::Held(now);
                        keys = t.key;
                    } else if now >= t.started + c.grenade_give_up_ms {
                        self.smoke_throw = None;
                        self.smoke_notes.push(format!("gave up a smoke for {:?}: the view did not come round", t.plan.for_use));
                        #[cfg(test)]
                        super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                        return None;
                    }
                } else {
                    t.phase = SmokePhase::Held(now);
                    keys = t.key;
                }
            }
            SmokePhase::Turning if now >= t.started + c.grenade_give_up_ms => {
                self.smoke_throw = None;
                self.smoke_notes.push(format!("gave up a smoke for {:?}: the view did not come round", t.plan.for_use));
                #[cfg(test)]
                super::smoke::tally::thrown(me.team, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning => {}
            SmokePhase::Held(pressed) if now < pressed + hold_ms => keys = t.key,
            SmokePhase::Held(pressed) => {
                t.phase = SmokePhase::Released(pressed);
                let at = t.plan.at;
                self.smoke_notes.push(format!(
                    "throws a smoke for {:?} at ({:.1}, {:.1}, {:.1}), covering {:.1} m of its line",
                    t.plan.for_use, at.x, at.y, at.z, t.plan.covers_m
                ));
                #[cfg(test)]
                {
                    super::smoke::tally::thrown(me.team, t.plan.for_use, true);
                    super::smoke::tally::threw(me.place, now);
                    if let Some(w) = self.crossing_watch.take() {
                        super::smoke::tally::wait(me.team, super::smoke::WaitsFor::Own(w.for_use), super::smoke::tally::Wait::CrossedNever, 1);
                    }
                    self.crossing_watch =
                        Some(CrossingWatch { for_use: t.plan.for_use, line: t.plan.line, until: now + CROSSING_WATCH_MS });
                }
            }
            SmokePhase::Released(pressed) if now >= pressed + arc::launch_after_ms(hold_ms) + c.grenade_look_after_ms => {
                self.smoke_throw = None;
                // [A208] Its cloud first: the hold, counted from the press.
                if let Some(wait) = t.wait {
                    self.begin_hold(wait, me, pressed);
                }
                return None;
            }
            SmokePhase::Released(_) => {}
        }
        self.smoke_throw = Some(t);
        Some(Override {
            look_at: Some(look),
            turn_time_s: Some(settle_s * 0.5),
            keys,
            legs: Some(Legs {
                at: me.feet,
                within_m: 1.0,
                run: false,
                crouch: me.crouched(),
                why: LegsWhy::ThrowingSmoke,
            }),
            band_m: self.band,
            ..Override::default()
        })
    }

    /// The target's sight at this tick, told to the memory
    /// ([`Memory::looked`]). Range, view (at the yaw `me` has now) and life
    /// are checked at every tick; whether some part shows is the aim's
    /// look, every `LOOK_AGAIN_MS`, whose rays are cast anyway: so a
    /// visible target costs no ray more, and a look not due is untested,
    /// the sight keeping its state. No random draw, no team call-out
    /// (that is a think's).
    fn sight_tick(
        &self,
        me: &PlaceView,
        view: &MatchView,
        memory: &mut Memory,
        sense: &SenseTuning,
        looked: Option<super::aimpoint::TargetLook>,
    ) {
        let Some(target) = self.target else {
            return;
        };
        let Some(since) = memory
            .tracks()
            .iter()
            .find(|t| t.who == target)
            .and_then(|t| t.sight_since)
        else {
            return;
        };
        let outcome = match view.place(target) {
            None => LookOutcome::Failed(Miss::Dead),
            Some(enemy) => match super::sense::gate(me, enemy, since, sense) {
                Err(miss) => LookOutcome::Failed(miss),
                Ok(()) => match looked {
                    Some(look) if look.fresh => match look.look {
                        PartsLook::Shows => {
                            #[cfg(test)]
                            super::smoke::tally::record_seen(me, enemy, view.clock);
                            LookOutcome::Seen
                        }
                        PartsLook::Smoke => LookOutcome::Failed(Miss::Smoke),
                        PartsLook::Hidden => LookOutcome::Failed(Miss::Blocked),
                    },
                    _ => LookOutcome::Untested,
                },
            },
        };
        let at = view.place(target).map_or(Vec3::ZERO, |p| p.feet);
        memory.looked(target, at, outcome, view.clock);
    }

    /// [measure] The lapse of the last tick, if its target's sight ended.
    pub fn take_lapse(&mut self) -> Option<Lapse> {
        self.lapse.take()
    }

    /// [recoil] At each tick, before [`Self::tick`]: the weapon's update to
    /// `now` (the client's comes before the tick's turn and shots). Returns
    /// the kick as the last tick left it, pitch units: the view the bot
    /// aims from is its base pitch and that; this tick's rise is taken
    /// back by [`Override::pull`].
    pub fn weapon_tick(&mut self, me: &PlaceView, now: u32) -> f32 {
        self.new_life(me);
        self.in_hand();
        let before = self.recoil.y();
        self.recoil.update(now);
        self.kick_step = self.recoil.y() - before;
        self.kick_before = before;
        before
    }

    /// [recoil] The kick the view had when the tick's decision was made (pitch units): the one
    /// [`Self::weapon_tick`] returned.
    pub fn kick_before(&self) -> f32 {
        self.kick_before
    }

    /// [recoil] The weapon's kick now, pitch units.
    pub fn kick(&self) -> f32 {
        self.recoil.y()
    }

    /// [recoil] The tick's input as sent (`pitch`: its pitch turn as the
    /// halves say it): returns the part of a downward turn the kick takes
    /// (the base pitch moves by `pitch` and that); then the tick's shots by
    /// its `keys`.
    pub fn sent(&mut self, now: u32, keys: u32, pitch: f32) -> f32 {
        if keys & key::SPRINT != 0 {
            self.sprinted_at = Some(now);
        }
        if keys & key::JUMP != 0 && self.jumped_at.is_none_or(|at| now >= at + JUMP_PRESS_MS) {
            self.jumped_at = Some(now);
        }
        self.in_hand();
        self.recoil.update(now);
        let taken = self.recoil.turn(pitch);
        let auto = self.hands().held().gun.auto;
        let interval_ms = self.recoil.kick().interval_s() * 1000.0;
        let gun = self.hands().held().gun;
        let cycle_ms = gun.shot_ms() + gun.chamber_ms as f32;
        // The client starts a shot from the idle state only (`fire_pred` 0x2E3CB0): not in the last shot's clip, not in a reload or a switch.
        let (gated, ready_at) = (self.gated, &mut self.ready_at);
        let can_fire = !gated || (now >= self.busy_until && *ready_at <= now as f32 + 1e-3);
        let recoil = &mut self.recoil;
        let fire = keys & key::FIRE != 0 && can_fire;
        let hold = hold_of(keys);
        // [TR2] The shots the cadence fires this tick, for the fired burst's record (and the bench's mirror).
        let mut shots = 0u8;
        #[cfg(test)]
        {
            self.seen.0 = recoil.y();
        }
        self.cadence.tick(now, fire, auto, interval_ms, |at| {
            if gated {
                if *ready_at > at + 1e-3 {
                    return;
                }
                *ready_at = at + cycle_ms;
            }
            recoil.mean_shot(at, hold);
            shots = shots.saturating_add(1);
        });
        #[cfg(test)]
        {
            self.seen.1 = shots;
        }
        // [TR2] Its rounds into the fired burst; the burst ends with the trigger up a tick past its last press.
        if let Some(f) = self.fired_burst.as_mut() {
            f.rounds += u32::from(shots);
        }
        // [accuracy] And to its last press's target.
        if let Some(target) = self.fire_target.filter(|_| shots > 0) {
            self.rounds_at.add(now, target, u32::from(shots));
        }
        if keys & key::FIRE == 0 && self.fired_burst.is_some_and(|f| now > f.last + 50) {
            self.close_fired();
        }
        taken
    }

    /// [recoil] Whether the mirror counts the shots the weapon can fire ([`CombatTuning::mirror_gated`]), for the next [`Self::sent`].
    pub fn gate_mirror(&mut self, on: bool) {
        self.gated = on;
    }

    /// [bench] The mirror's kick after the last tick's turn, before its shots, and the shots it counted ([`Self::sent`]).
    #[cfg(test)]
    pub(crate) fn seen(&self) -> (f32, u8) {
        self.seen
    }

    /// The kick of the weapon in hand: another weapon taken (the pistol)
    /// starts with none (0x2E2C21). The model is the held item's, so a weapon
    /// with no kick of its own keeps its stand-in kick between ticks (A224:
    /// rebuilt at every tick, it never pulled against the kick).
    fn in_hand(&mut self) {
        let gun = self.hands().held().gun;
        if self.recoil.held() != gun.item {
            self.recoil = Recoil::in_hand_of(self.kicks.0, gun.item);
            self.cadence = Cadence::default();
            self.ready_at = 0.0;
        }
        // [A307] The kit's recoil modifier on each shot's kick.
        self.recoil.scaled(gun.recoil_scale);
    }

    /// A new life: the per-life counts start again; what it carries stays,
    /// and the rounds its kit has left.
    fn new_life(&mut self, me: &PlaceView) {
        if self.life != Some(me.spawned) {
            // [smoke] A smoke throw under way ends with the life: counted, so every throw begun has its exit.
            #[cfg(test)]
            if let Some(t) = self.smoke_throw {
                super::smoke::tally::died(me.team, t.plan.for_use);
            }
            #[cfg(test)]
            if let Some(h) = self.cloud_hold {
                super::smoke::tally::wait(me.team, h.wait.waits_for, super::smoke::tally::Wait::Died, 1);
            }
            #[cfg(test)]
            if let Some(w) = self.crossing_watch {
                super::smoke::tally::wait(me.team, super::smoke::WaitsFor::Own(w.for_use), super::smoke::tally::Wait::CrossedNever, 1);
            }
            if self.life.is_some() {
                // [TR2] A burst under way ends with the life: its record, and those not yet taken, go on to the trace.
                self.close_fired();
                let fired_notes = std::mem::take(&mut self.fired_notes);
                // [accuracy] So do its rounds by target not yet taken.
                let rounds_at = std::mem::take(&mut self.rounds_at);
                *self = Self::armed_carrying(self.arms, self.left());
                self.fired_notes = fired_notes;
                self.rounds_at = rounds_at;
            }
            self.life = Some(me.spawned);
        }
    }

    /// [A208 `smoke.wait_for_cloud`] A hold for a cloud: walking its route on (no override: the drive walks it) to the
    /// hold point, then standing there looking at the threat's eye, until the clouds hide the line, a target that is
    /// not the threat, a hit since the hold began, an enemy its own senses put within `close_m` lately, or the cap.
    /// `None`: no hold, or walking to it.
    fn cloud_holding(&mut self, me: &PlaceView, view: &MatchView, memory: &Memory, now: u32, settle_s: f32) -> Option<Override> {
        use super::smoke::HoldEnd;
        let mut h = self.cloud_hold?;
        let w = h.wait;
        let hit = |at: Option<u32>| at.is_some_and(|at| at >= h.since);
        let close = || {
            memory.tracks().iter().any(|track| {
                track.own.is_some_and(|(at, time)| now.saturating_sub(time) <= w.close_sensed_ms && at.distance_xz(me.feet) <= w.close_m)
            })
        };
        let end = if view.smoke.toxic_at(me.feet, super::smoke::MatchMs(now)).is_some() {
            Some(HoldEnd::Toxic)
        } else if w.hidden(&view.smoke, now) {
            Some(HoldEnd::Hidden)
        } else if self.target.is_some_and(|target| Some(target) != w.threat) {
            Some(HoldEnd::Fight)
        } else if hit(self.hit_at) || hit(self.bullet_hit_at) {
            Some(HoldEnd::Hit)
        } else if close() {
            Some(HoldEnd::Close)
        } else if now >= h.until {
            Some(HoldEnd::Cap)
        } else {
            None
        };
        if let Some(why) = end {
            self.cloud_hold = None;
            self.hold_ended = Some((w.line.crossing, now));
            self.toxic_hold_ends += u32::from(why == HoldEnd::Toxic);
            self.smoke_notes.push(format!("walks on after holding for the cloud ({:?}): {why:?}", w.waits_for));
            #[cfg(test)]
            {
                use super::smoke::tally::{self, Wait};
                tally::wait(me.team, w.waits_for, Wait::ended(why), 1);
                tally::wait(me.team, w.waits_for, Wait::HeldMs, u64::from(now.saturating_sub(h.since)));
            }
            return None;
        }
        // At the hold point, or nearer the crossing than it is (the route bent round it): it stands there.
        if h.legs == HoldLegs::Walking
            && (me.feet.distance_xz(w.hold) <= HOLD_AT_M || me.feet.distance_xz(w.line.crossing) <= w.hold.distance_xz(w.line.crossing))
        {
            h.legs = HoldLegs::Standing(me.feet);
        }
        self.cloud_hold = Some(h);
        let HoldLegs::Standing(at) = h.legs else {
            return None;
        };
        Some(Override {
            look_at: Some(w.line.eye),
            turn_time_s: Some(settle_s),
            legs: Some(Legs { at, within_m: 1.0, run: false, crouch: me.crouched(), why: LegsWhy::WaitingForCloud }),
            band_m: self.band,
            ..Override::default()
        })
    }

    /// [pincer] A hold at a stage: standing there looking at the objective until the drive lets it go, or at once on a hit since the
    /// hold began, a target (a fight), an enemy its own senses noticed since it began, or the cap. `None`: no hold.
    fn pincer_holding(&mut self, me: &PlaceView, memory: &Memory, now: u32, settle_s: f32) -> Option<Override> {
        let h = self.pincer_hold?;
        let hit = |at: Option<u32>| at.is_some_and(|at| at >= h.since);
        let end = if hit(self.hit_at) || hit(self.bullet_hit_at) {
            Some(PincerEnd::Hit)
        } else if self.target.is_some() {
            Some(PincerEnd::Fight)
        } else if memory.tracks().iter().any(|track| track.own.is_some_and(|(_, time)| time >= h.since)) {
            Some(PincerEnd::Seen)
        } else if now >= h.until {
            Some(PincerEnd::Cap)
        } else {
            None
        };
        if let Some(why) = end {
            self.pincer_hold = None;
            self.pincer_ended = Some((why, now.saturating_sub(h.since)));
            return None;
        }
        Some(Override {
            look_at: Some(h.look),
            turn_time_s: Some(settle_s),
            legs: Some(Legs { at: h.at, within_m: 1.0, run: false, crouch: me.crouched(), why: LegsWhy::PincerHold }),
            band_m: self.band,
            ..Override::default()
        })
    }

    /// [A208, the bench's] The last thrown smoke's crossing: reached (within [`CROSSING_AT_M`]) with its line hidden from
    /// the client's eyes (`smoke::Forming::Client`, the default thinness) or open, or not reached in time.
    #[cfg(test)]
    fn watch_crossing(&mut self, me: &PlaceView, view: &MatchView, now: u32) {
        use super::smoke::tally::Wait;
        let Some(w) = self.crossing_watch else {
            return;
        };
        let what = if me.feet.distance_xz(w.line.crossing) <= CROSSING_AT_M {
            let veil = super::smoke::Veil::Smoke {
                clouds: view.smoke.all(),
                at: super::smoke::MatchMs(now),
                thin_m: super::tuning::SmokeTuning::default().thin_m.get(),
                forming: super::smoke::Forming::Client,
            };
            if veil.hides(w.line.eye, w.line.target) { Wait::CrossedHidden } else { Wait::CrossedOpen }
        } else if now >= w.until {
            Wait::CrossedNever
        } else {
            return;
        };
        self.crossing_watch = None;
        super::smoke::tally::wait(me.team, super::smoke::WaitsFor::Own(w.for_use), what, 1);
    }

    /// After a hit at `now` ([`Self::threats`] set `hit_by` to its shooter, or left the one before if it sensed
    /// none): [FT2] the shooter sensed at it is the latest hit's ([`LatestHit`]), a graze too; [FT1] the hit the
    /// outranged rule goes by is [`HitBy::kept`] from `before`. Returns the new hit as `threats` made it.
    fn keep_hit(&mut self, before: Option<HitBy>, now: u32, min_share: f32) -> Option<HitBy> {
        let new = self.hit_by;
        if let Some(hit) = new.filter(|hit| hit.at == now) {
            self.latest_hit = Some(LatestHit { who: hit.who, at: hit.at });
        }
        self.hit_by = HitBy::kept(before, new, now, min_share);
        new
    }

    /// [FT2] Whether the seen enemy `t` has the bot in his sights: he hit it within `threat_ms` (the marked
    /// shooter's time; his latest hit, [`Self::latest_hit`], a graze too), or the bot lies in his view: his yaw in the
    /// world (as a player sees which way a man looks) within `threat_off_deg` (half the sense's view) of the line from
    /// him to the bot.
    fn in_his_sights(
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
        if let Some(hit) = self.latest_hit.filter(|h| h.who == t.who() && now.saturating_sub(h.at) <= c.threat_ms) {
            return Some(Sights::HitMe { ago_ms: now.saturating_sub(hit.at) });
        }
        let him = him?;
        let off = looks_off(him.yaw, t.at(), me.feet);
        (off <= c.threat_off_deg.to_radians()).then_some(Sights::Faces { off })
    }

    /// The target among the seen enemies: the present one if still seen,
    /// else the nearest in range, a wounded one counting nearer (with the
    /// view), but not over a nearer one who has the bot in his sights
    /// ([`Self::in_his_sights`]); or a sound to turn to.
    #[allow(clippy::too_many_arguments)]
    fn choose(
        &mut self,
        me: &PlaceView,
        view: Option<&MatchView>,
        tactics: Option<&Tactics>,
        team: Option<&TeamKnowledge>,
        memory: &Memory,
        now: u32,
        aim: &AimTuning,
        skill: f32,
        rng: &mut Rng,
    ) {
        let c = &aim.combat;
        let worth = view.map(|view| Worth {
            view,
            known: &self.known,
            tuning: &c.worth,
            hurt_m: c.wounded_bonus_m,
        });
        let sight_now = view.map_or(now, |v| v.clock);
        let mut seen = memory.all_seen(now, sight_now);
        // A target taken back before he is noticed again stays one.
        if let Some(track) = self
            .target
            .and_then(|target| self.seen_target(memory, target, now, sight_now))
            .filter(|t| !seen.iter().any(|s| s.who() == t.who()))
        {
            seen.push(track);
        }
        let ceiling_m = self.target_ceiling_m(aim);
        let shoot_range_m = self.shoot_range_m(now, aim);
        let in_range = |t: &&SeenTrack| t.at().distance_xz(me.feet) <= ceiling_m;
        // [Gap 8] While a seen enemy in range can be hurt, those who cannot are no targets.
        if seen.iter().filter(in_range).any(|t| !self.unhurtable(t.who(), now)) {
            seen.retain(|t| !self.unhurtable(t.who(), now));
        }
        let d = |t: &SeenTrack| t.at().distance_xz(me.feet);
        // The present target, unless another seen enemy presses more
        // ([`Self::presses_more`]).
        let keep = self
            .target
            .and_then(|target| seen.iter().filter(in_range).find(|t| t.who() == target))
            .filter(|kept| {
                !seen.iter().filter(in_range).any(|t| {
                    t.who() != kept.who() && presses_more(me, kept, t, shoot_range_m, c)
                })
            });
        // A threat's shooter seen: him before any other.
        // A marker's direction: a seen enemy near that direction, the
        // nearest first.
        let shooter = self.threat.filter(|t| now < t.until).and_then(|threat| {
            if let Some(toward) = threat.bearing {
                let off = |t: &SeenTrack| wrap(bearing(me.feet, t.at()) - toward).abs();
                return seen
                    .iter()
                    .filter(in_range)
                    .filter(|t| off(t) <= c.hit_match_deg.to_radians())
                    .min_by(|a, b| d(a).total_cmp(&d(b)));
            }
            let off = |t: &SeenTrack| t.at().distance_xz(threat.at);
            seen.iter()
                .filter(in_range)
                .filter(|t| off(t) <= c.threat_match_m + threat.error_m)
                .min_by(|a, b| off(a).total_cmp(&off(b)))
        });
        if shooter.is_some() {
            self.threat = None;
        }
        // Nearer counts, and so does what he is worth (a hurt enemy: [`Worth::of`]), except over a nearer enemy who
        // has the bot in his sights ([FT2], [`Self::in_his_sights`]): no worth counts for an enemy farther than him who
        // does not have the bot in his own sights.
        let worth_of = |t: &SeenTrack| worth.as_ref().map_or(0.0, |w| w.of(t.who()));
        // [FT2] The worth's pick that a nearer enemy with the bot in his sights took instead, that enemy and why, and
        // whether the one taken has the bot in his sights.
        let mut held_off: Option<HeldOff> = None;
        let choice = shooter.or(keep).or_else(|| {
            let pick = |withheld: &dyn Fn(&SeenTrack) -> bool| {
                let score = |t: &SeenTrack| d(t) - if withheld(t) { 0.0 } else { worth_of(t) };
                seen.iter().filter(in_range).min_by(|a, b| {
                    let a_out = d(a) > shoot_range_m;
                    let b_out = d(b) > shoot_range_m;
                    a_out.cmp(&b_out).then_with(|| score(a).total_cmp(&score(b)))
                })
            };
            let sights: Vec<(&SeenTrack, Sights)> = seen
                .iter()
                .filter(in_range)
                .filter_map(|t| self.in_his_sights(me, view, t, now, c).map(|why| (t, why)))
                .collect();
            if sights.is_empty() {
                return pick(&|_| false);
            }
            let sights_of = |t: &SeenTrack| sights.iter().find(|(s, _)| s.who() == t.who()).map(|&(_, why)| why);
            // A nearer enemy with the bot in his sights, for `t` who does not have it in his own.
            let nearer_sights = |t: &SeenTrack| {
                sights_of(t).is_none().then_some(())?;
                sights
                    .iter()
                    .filter(|(s, _)| d(s) < d(t))
                    .min_by(|a, b| d(a.0).total_cmp(&d(b.0)))
            };
            let taken = pick(&|t| nearer_sights(t).is_some());
            if let (Some(taken), Some(by_worth)) = (taken, pick(&|_| false))
                && taken.who() != by_worth.who()
                && let Some(&(nearer, why)) = nearer_sights(by_worth)
            {
                held_off = Some(HeldOff {
                    by_worth: by_worth.who(),
                    nearer: (nearer.who(), why),
                    taken_sights: sights_of(taken),
                });
            }
            taken
        });
        match choice {
            Some(track) if Some(track.who()) != self.target => {
                // Taken for what he is worth, not for being the nearest: counted and noted once.
                let nearest = seen
                    .iter()
                    .filter(in_range)
                    .min_by(|a, b| d(a).total_cmp(&d(b)));
                if let (Some(w), Some(near), None) = (worth.as_ref(), nearest, shooter)
                    && near.who() != track.who()
                    && let Some(why) = w.why(track.who())
                {
                    self.worth_stats.count(why, self.target.is_some());
                    // [FT2] Which way the nearer one looks: he does not have the bot in his sights (then no worth would
                    // count over him).
                    let looks = view
                        .and_then(|v| v.place(near.who()))
                        .map(|him| looks_off(him.yaw, near.at(), me.feet).to_degrees())
                        .map(|off| format!("; he looks {off:.0} deg off me"))
                        .unwrap_or_default();
                    self.worth_notes.push(format!(
                        "targets {} ({}) over the nearer {}: worth {:.0} m, {:.0} m away against {:.0} m{looks}",
                        track.who(),
                        why.name(),
                        near.who(),
                        w.of(track.who()),
                        d(track),
                        d(near),
                    ));
                }
                // [FT2] The worth's pick passed over for a nearer enemy who has the bot in his sights: noted; counted
                // when the one taken has the bot in his sights (it answered the man aiming at it or shooting it).
                if let (Some(w), Some(HeldOff { by_worth, nearer: (nearer, sights), taken_sights })) =
                    (worth.as_ref(), held_off)
                    && let Some(why) = w.why(by_worth)
                {
                    if taken_sights.is_some() {
                        self.worth_stats.held_off += 1;
                    }
                    let at = |who: Place| seen.iter().find(|t| t.who() == who).map_or(0.0, &d);
                    let taken_is = taken_sights.map_or_else(|| "not in my sights".to_owned(), |s| s.to_string());
                    self.worth_notes.push(format!(
                        "targets {} over {} ({}): the nearer {} {sights}, {:.0} m away; {} {taken_is}, {:.0} m away \
                         against {:.0} m",
                        track.who(),
                        by_worth,
                        why.name(),
                        nearer,
                        at(nearer),
                        track.who(),
                        at(track.who()),
                        at(by_worth),
                    ));
                }
                self.smoke_lost = false;
                self.reacquired = self
                    .lost
                    .is_some_and(|(who, at)| who == track.who() && now <= at + LOST_MS);
                self.target = Some(track.who());
                self.since = now;
                // A fresh target: the aim starts well off and settles.
                let class = aim.combat.fire.class_of(self.hands().held().gun);
                let error = aim.angle(aim.error_deg, skill, class).to_radians() * 3.0;
                self.error = (rng.range(-error, error), rng.range(-error, error) * 0.5);
                // The first shot a reaction after noticing.
                let t = track.track();
                let noticed = t.sight_since.unwrap_or(now) + t.notice_ms;
                let reaction = mix(aim.reaction_ms, skill).max(0.0) * rng.range(0.85, 1.15);
                self.first_shot_at = noticed.max(self.since.min(noticed)) + reaction as u32;
                self.sound = None;
                let c = &aim.combat;
                self.ads_near = rng.unit() < c.ads_near_chance;
                let gun = self.hands().held().gun;
                let is_bolt = gun.handling == Handling::Bolt;
                let wants_crouch = rng.unit() < c.fire.crouch_chance(gun, c.sniper_crouch_chance);
                let dist = me.feet.distance_xz(track.at());
                let is_held_shooter = team.is_some_and(|t| {
                    t.threat
                        .held
                        .iter()
                        .any(|l| l.shooter == track.who() && l.kills >= 1)
                });
                let on_tight_ledge = tactics.is_some_and(|t| {
                    t.world.grid.locate(me.feet, 1.5).is_some_and(|n| {
                        t.world.grid.is_lip(n)
                            || t.world.grid.near_lip(n)
                            || t.world.grid.near_fall(n)
                    })
                });
                let wants_anti_preaim = !wants_crouch
                    && is_held_shooter
                    && (12.0..=45.0).contains(&dist)
                    && !is_bolt
                    && self.reload_under_way(now).is_none()
                    && !on_tight_ledge;
                let sees_crouched = if wants_crouch || wants_anti_preaim {
                    let aim_at = view
                        .and_then(|v| v.place(track.who()))
                        .filter(|p| p.alive)
                        .map_or_else(|| track.at() + Vec3::new(0.0, CHEST, 0.0), PlaceView::chest);
                    let crouched_eye = still_eye(me.feet, true);
                    let clear = tactics
                        .map(|t| t.sees(crouched_eye, aim_at))
                        .unwrap_or_else(|| self.sight.line_clear(crouched_eye, aim_at));
                    if !clear && wants_crouch {
                        log::trace!(
                            "reflex: crouch_fire vetoed for target {} (crouched eye blocked)",
                            track.who()
                        );
                    }
                    clear
                } else {
                    false
                };
                self.crouch_fire = wants_crouch && sees_crouched;
                self.anti_preaim_until = if wants_anti_preaim && sees_crouched {
                    let peek_ms = anti_preaim_duration_ms(me.place, track.who(), now);
                    log::debug!(
                        "reflex: bot {} anti-pre-aim crouch-peek ({peek_ms} ms) on held-line shooter {} at {:.1} m",
                        me.place,
                        track.who(),
                        dist
                    );
                    Some(now.saturating_add(peek_ms))
                } else {
                    None
                };
                // (No draw for a sure one: the bots' random sequence stays
                // as it was for an automatic weapon.)
                let strafe = c.fire.strafe_chance(gun);
                self.strafe_fire = strafe >= 1.0 || rng.unit() < strafe;
                // Play 19: a new enemy is spotted once in the crosshair.
                let lately = self
                    .spotted
                    .iter()
                    .any(|(who, at)| *who == track.who() && *at + c.spot_again_ms > now);
                self.spot_pending = (!lately && rng.unit() < c.spot_chance).then_some(track.who());
            }
            Some(_) => {}
            None => {
                self.lose_target(now);
                // Play 6: a shot heard lately, nothing seen: turn to it.
                // A shot (`player_bots_behaviour.md` §3 play 6), not a
                // step or a reload: one of the sounds of him it heard was
                // a shot (with no view, any sound).
                let fired = |who: Place| {
                    view.is_none_or(|view| {
                        view.sounds.iter().any(|sound| {
                            sound.from == who
                                && sound.kind == SoundKind::Shot
                                && sound.time + 1_500 >= now
                        })
                    })
                };
                let heard = memory
                    .tracks()
                    .iter()
                    .filter(|t| t.source == Source::Heard && t.time + 1_500 >= now && fired(t.who))
                    .min_by(|a, b| {
                        a.at.distance_xz(me.feet)
                            .total_cmp(&b.at.distance_xz(me.feet))
                    });
                // A look of `sound_ms`, again after `sound_again_ms`: heard
                // tracks now last (no callout wipes them), and a bot
                // turning at every think to every shot stopped doing
                // anything else.
                if let Some(track) = heard
                    && now >= self.next_sound
                {
                    self.sound = Some((track.at, now + c.sound_ms));
                    self.next_sound = now + c.sound_ms + c.sound_again_ms;
                }
            }
        }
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
    fn weigh_hit(
        &mut self,
        sit: &Situation,
        felt: &PoolsHit,
        (since, (range_m, reach_m), min_share): (Option<u32>, (f32, f32), f32),
        now: u32,
    ) -> bool {
        let Some(hit) = self.hit_by.as_mut().filter(|hit| hit.at == now) else {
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
        let by_body = shot.share_of(d, &PoolsHit { before, after: super::pools::Pools { body: after.body, ..before } }, sit.armour);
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
        let row = &mut self.outranged_stats.hits[OutrangedStats::kind_index(kind)];
        row[0] += 1;
        row[1] += u32::from(counted);
        row[2] += u32::from(counted && by_body >= min_share);
        row[3] += u32::from(counted && shots >= 2);
        if counted {
            let milli = |v: f32| (v * 1_000.0).round() as u32;
            let sum = &mut self.outranged_stats.hits_took_milli[OutrangedStats::kind_index(kind)];
            sum[0] += milli(took[4]);
            sum[1] += milli(took[0]);
        }
        let kind = kind.map_or_else(|| "weapon not known".to_owned(), |kind| format!("{kind:?}"));
        self.worth_notes.push(format!(
            "hit by player {who} ({kind}, {d:.0} m, its range {range_m:.0} m, its reach {reach_m:.0} m): {share:.2} of his shot ({by_body:.2} by the body \
             pool alone), his shots heard since its last think {shots}; lost body {:.2} head {:.2} legs {:.2} hands {:.2} pain {:.2}",
            took[0], took[1], took[2], took[3], took[4]
        ));
        true
    }

    /// The threat to turn to at this think (`CombatTuning::threat_*`): hit,
    /// the nearest enemy it sensed firing lately unless that is the target
    /// it sees; not hit, a shot heard near from outside its view and nearer
    /// than its target. By its own senses only: a shot sound of an enemy
    /// it sees now, or whose place it heard (a heard track as new as the
    /// shot window).
    fn threats(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        hit: bool,
        c: &CombatTuning,
    ) {
        if self.threat.is_some_and(|t| now >= t.until) {
            self.threat = None;
        }
        if !hit && (self.threat.is_some() || now < self.next_threat) {
            return;
        }
        let mut shooters: Vec<Sensed> = Vec::new();
        for sound in &view.sounds {
            if sound.kind != SoundKind::Shot
                || sound.time + c.threat_shot_ms < now
                || shooters.iter().any(|s| s.0 == sound.from)
            {
                continue;
            }
            let known = match memory.seen(sound.from, now, view.clock) {
                Some(seen) => Some((seen.at(), 0.0, true)),
                None => memory
                    .tracks()
                    .iter()
                    .find(|t| {
                        t.who == sound.from
                            && t.source == Source::Heard
                            && t.time + c.threat_shot_ms >= now
                    })
                    .map(|t| (t.at, t.error_m, false)),
            };
            if let Some((at, error_m, seen)) = known {
                shooters.push((sound.from, at, error_m, seen));
            }
        }
        let d = |at: Vec3| at.distance_xz(me.feet);
        // [FT1] Hit: who hit it is the nearest it sensed firing, the target it sees as well (a man sees who shoots at him).
        if hit {
            self.hit_by = shooters
                .iter()
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
                .map(|s| HitBy { who: s.0, at: now, from: s.1, at_m: (s.1 - me.feet).length(), share: None })
                .or(self.hit_by);
        }
        let target_at = self
            .target
            .and_then(|target| memory.seen(target, now, view.clock))
            .map(|t| t.at());
        let pick = if hit {
            shooters
                .iter()
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
                .filter(|s| !(Some(s.0) == self.target && s.3))
        } else {
            shooters
                .iter()
                .filter(|s| {
                    !s.3 && d(s.1) <= c.threat_heard_m
                        && !super::sense::in_view(me.feet, me.yaw, s.1, c.threat_off_deg * 2.0)
                        && target_at.is_none_or(|at| d(s.1) < d(at))
                })
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
        };
        if let Some(&(_, at, error_m, _)) = pick {
            if hit {
                self.last_hit = Some(super::concede::Hit { shooter_at: at, from: me.feet, at: now });
                super::concede::tally(me.team, super::concede::Tally::LoneHit);
            }
            self.threat = Some(Threat {
                at,
                error_m,
                until: now + c.threat_ms,
                hit,
                bearing: None,
            });
            self.next_threat = now + c.threat_ms + c.threat_again_ms;
            return;
        }
        if hit {
            use hit_marks::Mark;
            let carrying = me.carrying.is_some();
            if shooters.is_empty() {
                hit_marks::add(me.team, Mark::Unsensed);
                if carrying {
                    hit_marks::add(me.team, Mark::UnsensedCarrying);
                }
            }
            return;
        }
        // Not hit: a step or a reload heard near from outside the view.
        let heard = memory
            .tracks()
            .iter()
            .filter(|t| {
                t.source == Source::Heard
                    && t.time + c.threat_shot_ms >= now
                    && d(t.at) <= c.glance_heard_m
                    && !super::sense::in_view(me.feet, me.yaw, t.at, c.threat_off_deg * 2.0)
                    && target_at.is_none_or(|at| d(t.at) < d(at) * c.glance_heard_share)
            })
            .min_by(|a, b| d(a.at).total_cmp(&d(b.at)));
        if let Some(track) = heard {
            self.threat = Some(Threat {
                at: track.at,
                error_m: track.error_m,
                until: now + c.glance_ms,
                hit: false,
                bearing: None,
            });
            self.next_threat = now + c.glance_ms + c.threat_again_ms;
        }
    }

    /// No target: a glance at a teammate's "shot from there" callout along its direction, outside the view.
    fn glances(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        _memory: &Memory,
        now: u32,
        c: &CombatTuning,
    ) {
        if self.glance.is_some_and(|(_, until)| now >= until) {
            self.glance = None;
        }
        if self.target.is_some()
            || self.glance.is_some()
            || self.threat.is_some_and(|t| now < t.until)
            || self.sound.is_some_and(|(_, until)| now < until)
            || now < self.next_told
        {
            return;
        }
        let d = |at: Vec3| at.distance_xz(me.feet);
        let outside =
            |at: Vec3| !super::sense::in_view(me.feet, me.yaw, at, c.threat_off_deg * 2.0);
        // A teammate hit from a direction near by: along it, once.
        let weighed = self.told_until;
        let shot_from = sit
            .team
            .into_iter()
            .flat_map(|team| team.shots_from.iter())
            .filter(|s| {
                s.by != me.place
                    && s.time <= now
                    && s.time > weighed
                    && s.time + c.glance_told_fresh_ms >= now
                    && d(s.at) <= c.hit_told_m
            })
            .max_by_key(|s| s.time);
        if let Some(shot) = shot_from {
            self.told_until = shot.time;
            let at = along(shot.at, shot.bearing, c.hit_look_m);
            if outside(at) {
                self.glance = Some((at, now + c.glance_ms));
                self.next_told = now + c.glance_told_every_ms;
                hit_marks::add(me.team, hit_marks::Mark::CalloutGlance);
            }
        }
    }

    /// [smoke] A glance at `at` (a cloud's edge, on its floor) until `until`, if nothing else holds the look: no
    /// target nor one lost within [`LOST_MS`] (the pre-aim at where he went), no glance, trade watch, threat or sound
    /// under way. Whether it was taken.
    pub fn watch_smoke(&mut self, at: Vec3, now: u32, until: u32) -> bool {
        let busy = self.target.is_some()
            || self.lost.is_some_and(|(_, lost)| now <= lost + LOST_MS)
            || self.glance.is_some_and(|(_, end)| now < end)
            || self.trade.is_some_and(|(_, end)| now < end)
            || self.threat.is_some_and(|t| now < t.until)
            || self.sound.is_some_and(|(_, end)| now < end);
        if !busy {
            self.glance = Some((at, until));
        }
        !busy
    }

    /// Play 21: the partner died at a spot lately: watch it.
    fn trade_watch(&mut self, sit: &Situation, now: u32, c: &CombatTuning) {
        if self.trade.is_some_and(|(_, until)| now >= until) {
            self.trade = None;
        }
        let (Some(team), Some(partner)) = (sit.team, sit.partner) else {
            return;
        };
        if let Some(spot) = team
            .danger_within(now, c.trade_ms)
            .filter(|spot| spot.victim == partner)
            .max_by_key(|spot| spot.time)
        {
            self.trade = Some((spot.at, spot.time + c.trade_ms));
        }
    }

    /// What the senses showed of the enemies' habits: who holds an angle
    /// (seen crouched, aiming, still) and who stays at one place.
    fn watch_enemies(&mut self, view: &MatchView, memory: &Memory, now: u32, c: &CombatTuning) {
        for track in memory.all_seen(now, view.clock) {
            let Some(body) = view.place(track.who()) else {
                continue;
            };
            if body.crouched() && body.keys & key::AIM != 0 && body.speed() <= c.held_speed {
                self.held.retain(|(who, _, _)| *who != track.who());
                self.held.push((track.who(), track.at(), now));
            }
        }
        self.held.retain(|(_, _, at)| *at + c.held_memory_ms >= now);
        for track in memory.tracks() {
            if !matches!(track.source, Source::Seen | Source::Heard) || track.time + 500 < now {
                continue;
            }
            match self.camps.iter_mut().find(|camp| camp.who == track.who) {
                Some(camp) if camp.at.distance_xz(track.at) <= c.camp_m + track.error_m => {
                    camp.last = camp.last.max(track.time);
                }
                Some(camp) => {
                    *camp = Camp {
                        who: track.who,
                        at: track.at,
                        since: track.time,
                        last: track.time,
                    };
                }
                None => self.camps.push(Camp {
                    who: track.who,
                    at: track.at,
                    since: track.time,
                    last: track.time,
                }),
            }
        }
        self.camps
            .retain(|camp| camp.last + c.held_memory_ms >= now);
    }

    /// Play 5 + fair audio/visual vulnerability rush (`SoundKind::Reload | Switch | PinPull | Use` and
    /// `TeamKnowledge::vulnerable` cues): at a vulnerable enemy within fair audible/visual range,
    /// sprinting beyond `8 m` and never into a `kills >= 2` `HeldLine`.
    fn punish(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        use super::know::{VULN_HEARD_MAX_M, VULN_SEEN_MAX_M, VulnerableKind};
        const PUNISH_HEALTH_MIN: f32 = 0.45;
        const PUNISH_HELD_NEAR_M: f32 = 8.0;
        const PUNISH_HELD_KILLS: usize = 2;

        let in_duel = now < self.duel_until;
        let can_rush_off_duel = !in_duel
            && !self.dry()
            && me.health >= PUNISH_HEALTH_MIN
            && !sit.view.objective().is_actor(me)
            && self.push.is_none_or(|p| now >= p.until);
        let dangerous_held = |who: Place, at: Vec3| {
            sit.team.is_some_and(|team| {
                team.threat.held.iter().any(|l| {
                    l.kills >= PUNISH_HELD_KILLS
                        && (l.shooter == who
                            || l.covers(at)
                            || l.at.distance_xz(at) <= PUNISH_HELD_NEAR_M)
                })
            })
        };

        let view = sit.view;
        let weighed = self.punished_until;
        for sound in &view.sounds {
            let vuln_kind = match sound.kind {
                SoundKind::Reload => Some(VulnerableKind::Reload),
                SoundKind::Switch => Some(VulnerableKind::Switch),
                SoundKind::PinPull => Some(VulnerableKind::PinPull),
                SoundKind::Use => Some(VulnerableKind::Use),
                _ => None,
            };
            let Some(kind) = vuln_kind else {
                continue;
            };
            if sound.time <= weighed {
                continue;
            }
            self.punished_until = self.punished_until.max(sound.time);
            let window_ms = if in_duel {
                match kind {
                    VulnerableKind::Reload | VulnerableKind::Switch => c.punish_window_ms,
                    VulnerableKind::PinPull | VulnerableKind::Use => {
                        c.punish_window_ms.max(kind.window_ms())
                    }
                }
            } else {
                kind.window_ms()
            };
            if sound.time + window_ms < now {
                continue;
            }
            if !in_duel && !can_rush_off_duel {
                continue;
            }
            let Some(enemy) = view.place(sound.from) else {
                continue;
            };
            if enemy.team == me.team || !enemy.alive {
                continue;
            }
            let Some(track) = memory.tracks().iter().find(|t| t.who == sound.from) else {
                continue;
            };
            if !track.source.own() || now.saturating_sub(track.time) > super::worth::SENSED_WITHIN_MS {
                continue;
            }
            let d = sound.at.distance_xz(me.feet);
            let d3 = (sound.at - me.feet).length();
            let seen_limit = if in_duel { c.punish_m } else { VULN_SEEN_MAX_M };
            let seen = memory.seen(sound.from, now, view.clock).is_some() && d <= seen_limit;
            let heard_cull = match sound.kind {
                SoundKind::Use => c.punish_heard_m.min(VULN_HEARD_MAX_M),
                _ => c.punish_heard_m.min(super::sense::RELOAD_CULL_M),
            };
            let heard = track.source == Source::Heard
                && track.time + 300 >= sound.time
                && d3 <= heard_cull;
            let push_at = track.own.map_or(track.at, |(at, _)| at);
            if !in_duel && push_at.distance_xz(me.feet) > VULN_SEEN_MAX_M {
                continue;
            }
            if (!in_duel || d > super::sense::RELOAD_CULL_M) && dangerous_held(sound.from, push_at) {
                continue;
            }
            let chance_ok = if in_duel {
                rng.unit() < c.punish_chance
            } else {
                true
            };
            if (seen || heard)
                && sit.tactics.is_none_or(|t| t.fine_goal(push_at, now, sit.side))
                && chance_ok
            {
                self.push = Some(Push {
                    toward: push_at,
                    from: now,
                    until: now + c.punish_ms,
                    run: !in_duel,
                    why: LegsWhy::Punish,
                });
                // Out of cover at once: the window is now.
                self.cover = Cover::Open;
                return;
            }
        }
        // Fair teammate callout vulnerability cues (`TeamKnowledge::vulnerable`, ready after `callout_ms`).
        if (in_duel || can_rush_off_duel)
            && self.push.is_none_or(|p| now >= p.until)
            && let Some(team) = sit.team
            && let Some(cue) = team.nearest_vulnerable(me.feet, now, VULN_SEEN_MAX_M)
            && view.place(cue.who).is_some_and(|e| e.team != me.team && e.alive)
            && let Some(track) = memory.tracks().iter().find(|t| {
                t.who == cue.who
                    && t.source.own()
                    && now.saturating_sub(t.time) <= super::worth::SENSED_WITHIN_MS
            })
        {
            let push_at = track.own.map_or(track.at, |(at, _)| at);
            if push_at.distance_xz(me.feet) <= VULN_SEEN_MAX_M
                && !dangerous_held(cue.who, push_at)
                && sit.tactics.is_none_or(|t| t.fine_goal(push_at, now, sit.side))
            {
                self.push = Some(Push {
                    toward: push_at,
                    from: now,
                    until: cue.until.min(now + c.punish_ms),
                    run: !in_duel,
                    why: LegsWhy::Punish,
                });
                self.cover = Cover::Open;
            }
        }
    }

    /// R2: a hurt enemy this bot fired at has broken sight within `push_m`: it goes on his last place
    /// while his pain cannot have mended (`push_ms` from the hit, the pain refills from 8 s), one bot
    /// of the team or two (`push_bots`, the team's claim), the others hold their angles. By what the team
    /// saw land ([`super::worth::Wounds`]), never the enemy's pools. Not a carrier, not a bot that sees
    /// an enemy, not one hiding or already pushing; a seen enemy ends it (the fight is the reflex's).
    ///
    /// When global `worth.push_m <= 0.0`, paired urgency finish pressure still allows a bounded finish
    /// (`18 m`, `4_000 ms`) when `behind_late >= 0.4` or `in_push_commit`, a living teammate is within
    /// `20 m`, the team can respawn, the target is wounded (`health <= 0.55` via fair `Wounds`), and
    /// the target is not inside a proven `HeldLine` (`kills >= 2`).
    fn finish(&mut self, me: &PlaceView, sit: &Situation, memory: &Memory, now: u32, c: &CombatTuning) {
        let w = &c.worth;
        // The push is the legs' state ([`LegsWhy::Finish`]): it ends with its time, or with a target.
        if let Some((victim, until)) = self.pushing()
            && (now >= until || self.target.is_some())
        {
            if now >= until {
                self.worth_stats.push_expired += 1;
            } else if self.target == Some(victim) {
                self.worth_stats.push_seen_again += 1;
            } else {
                self.worth_stats.push_other_target += 1;
            }
            self.push = None;
        }
        if self.push.is_some_and(|p| now < p.until)
            || self.target.is_some()
            || !matches!(self.cover, Cover::Open)
            || sit.view.objective().is_actor(me)
            || self.dry()
        {
            return;
        }
        let can_respawn = sit.view.objective().may_respawn(sit.view, me.team);
        let urgent = sit.tempo.behind_late >= PAIRED_FINISH_BEHIND_LATE || sit.tempo.in_push_commit;
        let mate_near = sit
            .view
            .team(me.team)
            .any(|p| p.place != me.place && p.feet.distance_xz(me.feet) <= PAIRED_FINISH_MATE_M);
        if !(can_respawn && urgent && mate_near) {
            return;
        }
        let (push_m, push_ms, push_hurt) =
            (PAIRED_FINISH_PUSH_M, PAIRED_FINISH_PUSH_MS, PAIRED_FINISH_HURT);
        let (Some(team), Some((victim, fired))) = (sit.team, self.last_fired) else {
            return;
        };
        let Some(enemy) = sit.view.place(victim).filter(|p| p.alive && p.team != me.team) else {
            return;
        };
        let Some(last_hit) = team.wounds.last_hit(victim, enemy.spawned, now, me.place, w.told_ms) else {
            return;
        };
        if now >= last_hit.saturating_add(push_ms)
            || fired.abs_diff(last_hit) > w.credit_ms
            || team.wounds.hurt(victim, enemy.spawned, now, me.place, w.told_ms) < push_hurt
            || !team.wounds.may_push(victim, me.place, now, w.push_bots)
            || !memory.all_seen(now, sit.view.clock).is_empty()
        {
            return;
        }
        // By the team's own senses (seen, heard, told; never a cheat's place) within the fairness bound.
        let Some(track) = memory.tracks().iter().find(|t| {
            t.who == victim
                && t.source.own()
                && now.saturating_sub(t.time) <= super::worth::SENSED_WITHIN_MS
        }) else {
            return;
        };
        super::fairness::read(me.team, super::fairness::Site::Push, track, now);
        let at = track.own.map_or(track.at, |(at, _)| at);
        if at.distance_xz(me.feet) > push_m {
            return;
        }
        if team.threat.held.iter().any(|l| {
            l.kills >= PAIRED_FINISH_HELD_KILLS
                && (l.shooter == victim
                    || l.covers(at)
                    || l.at.distance_xz(at) <= PAIRED_FINISH_HELD_NEAR_M)
        }) {
            return;
        }
        if sit.tactics.is_some_and(|t| !t.fine_goal(at, now, sit.side)) {
            log::trace!("reflex: finish push skipped — target not fine_goal");
            return;
        }
        let until = last_hit + push_ms;
        self.push = Some(Push {
            toward: at,
            from: now,
            until,
            run: false,
            why: LegsWhy::Finish(victim),
        });
        self.worth_stats.pushes += 1;
        self.debug_notes.push(format!(
            "paired urgency finish push on wounded enemy {victim} ({:.1} m, behind_late={:.2}, commit={})",
            at.distance_xz(me.feet),
            sit.tempo.behind_late,
            sit.tempo.in_push_commit,
        ));
        self.worth_notes.push(format!("pushes on hurt enemy {victim}"));
    }

    /// Play 7: hit in a duel: to a spot near by hidden from the enemy
    /// (`hit`: from the hit's threat, if it has one), then back at another
    /// angle if `repeek`. Hit from a marker's direction alone: to a spot
    /// with cover that way, and only the wait.
    #[allow(clippy::too_many_arguments)]
    fn break_sight(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        hit: bool,
        repeek: bool,
        hide_m: (f32, f32),
        c: &CombatTuning,
        rng: &mut Rng,
    ) -> Sought {
        if matches!(self.cover, Cover::Hiding { .. }) {
            return Sought::Hiding;
        }
        if self.push.is_some_and(|p| now < p.until) {
            return Sought::Pushing;
        }
        if now >= self.duel_until {
            return Sought::NotDuel;
        }
        let Some(tactics) = sit.tactics else {
            return Sought::NoTactics;
        };
        let still_wait =
            |rng: &mut Rng| rng.range(c.still_wait_ms.0 as f32, c.still_wait_ms.1 as f32) as u32;
        if let Some(threat) = self.threat.filter(|t| hit && t.hit && now < t.until)
            && let Some(toward) = threat.bearing
        {
            // A carrier keeps its way home.
            if sit.view.objective().is_actor(me) {
                hit_marks::add(me.team, hit_marks::Mark::CoverDeclined);
                return Sought::Declined;
            }
            let spread = c.hit_bearing_error_deg.to_radians();
            let covered = |at: Vec3| {
                let eye = still_eye(at, false);
                [-spread, 0.0, spread].iter().all(|k| {
                    let [fx, fz] = forward(toward + k);
                    let dir = Vec3::new(fx, 0.0, fz);
                    // Cover is what stops the shooter's bullet on that bearing: the bullet from `hit_cover_m` out along it
                    // does not keep the share over the rule's by the time it reaches the eye.
                    match sit.cover {
                        Some(rule) => !tactics.shot_reaches(Some(rule), eye + dir * c.hit_cover_m, eye),
                        None => super::rays::ray_hits(&tactics.world.sight, eye, dir, c.hit_cover_m),
                    }
                })
            };
            let query = SpotQuery {
                side: sit.side,
                samples: 48,
                ..SpotQuery::ring(me.feet, hide_m.0, hide_m.1)
            };
            // Every floor sampled, nearest first (no rays in `spots`
            // without a sight test: the cover rays are these).
            let spot = tactics
                .spots(&query, now, query.samples, rng)
                .into_iter()
                .find(|spot| covered(spot.at));
            let Some(spot) = spot else {
                hit_marks::add(me.team, hit_marks::Mark::CoverNoSpot);
                return Sought::NoSpot;
            };
            hit_marks::add(me.team, hit_marks::Mark::CoverBegan);
            self.cover = Cover::Hiding {
                at: spot.at,
                enemy: threat.at,
                started: now,
                arrived: None,
                wait_ms: still_wait(rng),
                repeek: false,
            };
            return Sought::Began;
        }
        // The enemy it fights: hit, the threat that shot it (not the
        // target it sees); else the target, else the last one seen.
        let threat = self
            .threat
            .filter(|t| hit && t.hit && now < t.until)
            .map(|t| t.at);
        let enemy = threat
            .or_else(|| {
                self.target
                    .and_then(|target| memory.seen(target, now, sit.view.clock))
                    .map(|t| t.at())
            })
            .or_else(|| {
                memory
                    .tracks()
                    .iter()
                    .filter(|t| t.source == Source::Seen)
                    .max_by_key(|t| t.time)
                    .map(|t| t.at)
            });
        let Some(enemy) = enemy else {
            return Sought::NoEnemy;
        };
        let query = SpotQuery {
            out_of_fire_of: Some(enemy),
            cover: sit.cover,
            side: sit.side,
            samples: 48,
            ..SpotQuery::ring(me.feet, hide_m.0, hide_m.1)
        };
        if let Some(spot) = tactics.spots(&query, now, 1, rng).first() {
            self.last_peek = Some(me.feet);
            let wait_ms = if repeek {
                let mut tempo = sit.tempo;
                if me.health < 0.45 || self.dry() {
                    tempo.target_vulnerable = false;
                }
                let (lo, hi) = hide_wait_range(c, tempo);
                rng.range(lo as f32, hi as f32) as u32
            } else {
                still_wait(rng)
            };
            self.cover = Cover::Hiding {
                at: spot.at,
                enemy,
                started: now,
                arrived: None,
                wait_ms,
                repeek,
            };
            return Sought::Began;
        }
        Sought::NoSpot
    }

    /// [reload in cover] At a think: the known enemy whose place has a line of fire to the bot, and a tactical reload due in
    /// such a line sent to cover ([`CombatTuning::reload_in_cover`]).
    fn reload_in_cover(&mut self, me: &PlaceView, sit: &Situation, memory: &Memory, now: u32, c: &CombatTuning, rng: &mut Rng) {
        self.known_line = None;
        let Some(tactics) = sit.tactics else {
            return;
        };
        // The enemies its own or its team's senses placed within the duel's length whose place has a line of fire to it (the
        // hide's own test, from his eye to its own), the nearest first.
        let eye = still_eye(me.feet, me.crouched());
        let mut lines: Vec<(Place, Vec3)> = memory
            .tracks()
            .iter()
            .filter_map(|track| track.own.filter(|&(_, time)| now.saturating_sub(time) <= c.duel_ms).map(|(at, _)| (track.who, at)))
            .filter(|&(_, at)| tactics.shot_reaches(sit.cover, still_eye(at, false), eye))
            .collect();
        lines.sort_by(|a, b| a.1.distance_xz(me.feet).total_cmp(&b.1.distance_xz(me.feet)));
        self.known_line = lines.first().copied();
        // On the way to cover the place it goes from counts while it has the line, whatever its track's age.
        if let ReloadCover::Going { who, at } = self.reload_cover
            && self.known_line.is_none()
            && tactics.shot_reaches(sit.cover, still_eye(at, false), eye)
        {
            self.known_line = Some((who, at));
        }
        // A tactical reload is due (as `Self::reload` asks): rounds in the weapon and to load, its share fired, nobody seen
        // for the idle time, the hands free.
        let last_seen = self.last_seen;
        let busy_until = self.busy_until;
        let held = self.hands().held();
        let fired = held.gun.magazine - held.rounds;
        let some = ((held.gun.magazine as f32 * c.reload_some_share).ceil() as u32).max(1);
        let due = held.rounds > 0 && held.loadable() > 0 && fired >= some && now >= busy_until && now >= last_seen + c.reload_idle_ms;
        if !due {
            self.reload_cover = ReloadCover::Free;
            return;
        }
        if self.reload_cover != ReloadCover::Free {
            return;
        }
        let Some((who, at)) = self.known_line else {
            return;
        };
        let off_m = at.distance_xz(me.feet);
        // A carrier keeps its way home, a push its way: where it stands, as before.
        if sit.view.objective().is_actor(me) || self.push.is_some_and(|p| now < p.until) {
            self.reload_cover = ReloadCover::Here;
            self.reload_cover_stats.kept_way += 1;
            return;
        }
        // A hide under way is the cover.
        if matches!(self.cover, Cover::Hiding { .. }) {
            self.reload_cover = ReloadCover::Going { who, at };
            return;
        }
        let query = SpotQuery {
            out_of_fire_of: Some(at),
            cover: sit.cover,
            side: sit.side,
            samples: 48,
            ..SpotQuery::ring(me.feet, c.hide_m.0, c.hide_m.1)
        };
        // Every floor sampled, the nearest first; the spot is out of the fire of each of them.
        let spot = tactics.spots(&query, now, query.samples, rng).into_iter().find(|spot| {
            let to = still_eye(spot.at, false);
            lines.iter().skip(1).all(|&(_, other)| !tactics.shot_reaches(sit.cover, still_eye(other, false), to))
        });
        match spot {
            Some(spot) => {
                self.last_peek = Some(me.feet);
                self.cover = Cover::Hiding {
                    at: spot.at,
                    enemy: at,
                    started: now,
                    arrived: None,
                    wait_ms: rng.range(c.hide_wait_ms.0 as f32, c.hide_wait_ms.1 as f32) as u32,
                    repeek: true,
                };
                self.reload_cover = ReloadCover::Going { who, at };
                self.reload_cover_stats.went += 1;
                self.worth_notes.push(format!(
                    "goes to cover to reload: enemy {who}, known {off_m:.1} m off, has a line of fire to it ({} known with one); the spot is {:.1} m off",
                    lines.len(),
                    spot.at.distance_xz(me.feet)
                ));
            }
            None => {
                self.reload_cover = ReloadCover::Here;
                self.reload_cover_stats.no_spot += 1;
                self.worth_notes.push(format!(
                    "reloads where it stands: no spot within {:.0} m out of the fire of enemy {who}, known {off_m:.1} m off ({} known with a line)",
                    c.hide_m.1,
                    lines.len()
                ));
            }
        }
    }

    /// [reload in cover] [measure] This life's counts ([`ReloadCoverStats`]).
    pub fn reload_cover_stats(&self) -> ReloadCoverStats {
        self.reload_cover_stats
    }

    /// [reload in cover] The bot runs for the cover of its reload with the view on its way, sights down: counted and noted
    /// once a hide.
    fn ran_for_cover(&mut self) {
        if let Cover::Hiding { started, .. } = self.cover
            && self.ran_hide != Some(started)
        {
            self.ran_hide = Some(started);
            self.reload_cover_stats.ran += 1;
            self.worth_notes.push("runs for cover looking where it goes, sights down".to_owned());
        }
    }

    /// Play 7 on: there, waited, then back at another angle.
    fn cover_steps(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        now: u32,
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        match self.cover {
            Cover::Open => {}
            Cover::Hiding {
                at,
                enemy,
                started,
                arrived,
                wait_ms,
                repeek,
            } => match arrived {
                None if me.feet.distance_xz(at) <= 1.2 => {
                    log::trace!(
                        "reflex: arrived at Cover::Hiding spot ({:.1}, {:.1}) at {now} ms",
                        at.x,
                        at.z
                    );
                    self.cover = Cover::Hiding {
                        at,
                        enemy,
                        started,
                        arrived: Some(now),
                        wait_ms,
                        repeek,
                    };
                }
                None if now >= started + c.hide_give_up_ms => self.cover = Cover::Open,
                None => {}
                // [reload in cover] The wait lasts while the reload runs: the peek's spot is chosen to see the enemy.
                Some(arrived)
                    if now >= arrived + wait_ms
                        && self.reload_note.is_some_and(|note| note.at <= now && now < note.until) =>
                {
                    let reload_at = self.reload_note.map(|note| note.at);
                    if self.held_reload != reload_at {
                        self.held_reload = reload_at;
                        self.reload_cover_stats.held += 1;
                        self.worth_notes.push("its hide lasts for its reload: no peek with the weapon not loaded".to_owned());
                    }
                }
                Some(arrived) if now >= arrived + wait_ms => {
                    self.cover = Cover::Open;
                    // Dry: nothing to peek for; only the wait asked.
                    if self.dry() || !repeek {
                        return;
                    }
                    let Some(tactics) = sit.tactics else {
                        return;
                    };
                    let query = SpotQuery {
                        sight_to: Some(enemy),
                        side: sit.side,
                        samples: 48,
                        ..SpotQuery::ring(at, c.peek_m.0, c.peek_m.1)
                    };
                    let last = self.last_peek;
                    let spot = tactics.spots(&query, now, 8, rng).into_iter().find(|spot| {
                        last.is_none_or(|last| another_angle(enemy, last, spot.at, c))
                    });
                    if let Some(spot) = spot {
                        self.last_peek = Some(spot.at);
                        self.cover = Cover::Peeking {
                            at: spot.at,
                            until: now + c.peek_ms,
                        };
                    }
                }
                Some(_) => {}
            },
            Cover::Peeking { at, until } => {
                if now >= until || me.feet.distance_xz(at) <= 1.0 {
                    self.cover = Cover::Open;
                }
            }
        }
    }

    /// Play 11: the band against the target, and a step into it. Outranged (a seen sniper beyond the band, by his kind; or
    /// [FT1] any enemy beyond its fire range who has shown he reaches it from there, [`OutrangedFact`]): no step in at him,
    /// and by the fact out of his sight ([`Self::outranged_cover`]).
    fn matchup(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        aim: &AimTuning,
        rng: &mut Rng,
    ) {
        let c = &aim.combat;
        self.band = None;
        self.range_step = None;
        // Retain `outranged_by` for `OUTRANGED_MEMORY_MS` so anti-sniper smoke
        // still remembers the sniper after ducking behind cover; expire on timeout,
        // kill-feed death, or when holding a sniper rifle ourselves.
        let own = if self.hands().pistol_out {
            Some(WeaponKind::Pistol)
        } else {
            sit.weapon
        };
        if own == Some(WeaponKind::Sniper) {
            self.outranged_by = None;
        } else if let Some(prev) = self.outranged_by {
            let expired = sit.view.clock.saturating_sub(prev.seen_at) > OUTRANGED_MEMORY_MS;
            let dead = super::smoke::died_since(
                &sit.view.deaths,
                prev.who,
                prev.seen_at,
                OUTRANGED_MEMORY_MS,
            );
            if expired || dead {
                self.outranged_by = None;
            }
        }
        let Some(track) = self
            .target
            .and_then(|target| memory.seen(target, now, sit.view.clock))
        else {
            return;
        };
        let enemy = sit.weapons.get(track.who()).copied().flatten();
        let Some(band) = preferred_band(own, enemy, c) else {
            return;
        };
        self.band = Some(band);
        // Dry: no step at him.
        if self.dry() {
            return;
        }
        let d = track.at().distance_xz(me.feet);
        let short = own.filter(|&own| own != WeaponKind::Sniper);
        // Outranged by a sniper: no step in at him.
        let by_kind = short.is_some_and(|own| enemy == Some(WeaponKind::Sniper) && d > c.band(own).1 + c.band_slack_m);
        // [FT1] Outranged by what he did: beyond the trigger's range with the weapon in hand, he hit it lately or kills from
        // the spot he stands on from beyond that range. A bot with a sniper's weapon is never outranged (as by the kind).
        let fact = short
            .is_some()
            .then(|| {
                let held = sit.team.map_or(&[][..], |team| &team.threat.held[..]);
                let range_m = c.fire_range_m(self.held_gun(), self.target_ceiling_m(aim));
                let reach_m = c.hit_reach_m(self.held_gun(), range_m);
                outranged_fact((track.who(), track.at(), d), (range_m, reach_m), (self.hit_by, c.outranged_hit_share), held, now)
            })
            .flatten();
        if by_kind || fact.is_some() {
            let him = sit.view.place(track.who());
            if by_kind {
                let facing = him.is_some_and(|him| {
                    wrap(him.yaw - bearing(track.at(), me.feet)).abs() <= c.outranged_aimed_deg.to_radians()
                });
                self.outranged_stats.sightings += 1;
                self.outranged_stats.facing += u32::from(facing);
                self.outranged_stats.exposed += u32::from(!matches!(self.cover, Cover::Hiding { .. }));
            }
            if let Some(fact) = fact {
                self.outranged_cover(me, sit, memory, now, (track.who(), enemy, d, fact), c, rng);
            }
            // Capture the posture while currently seen (no live posture read later).
            let crouched = him.is_some_and(PlaceView::crouched);
            self.outranged_by = Some(OutrangedBy {
                who: track.who(),
                at: track.at(),
                crouched,
                seen_at: sit.view.clock,
            });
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
        self.range_step = step.filter(fine);
    }

    /// [FT1] Outranged by `who` (his weapon kind as the match knows it, `d` m off) by `fact`: out of his sight, with no peek
    /// back (a peek would see him from where its trigger is shut). A hide under way (a hit's, play 7) keeps its wait and
    /// drops its peek. None is begun while it hides, within [`OUTRANGED_AGAIN_MS`] of the last one begun (the wait out of
    /// his sight is the hide's; then the play goes on), or while it acts on the objective (it keeps its way, as play 7's
    /// hide from a hit marker does). Counted ([`OutrangedStats`]); a note when a peek is dropped and when a hide is begun or
    /// found no spot.
    #[allow(clippy::too_many_arguments)]
    fn outranged_cover(
        &mut self,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        (who, kind, d, fact): (Place, Option<WeaponKind>, f32, OutrangedFact),
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        self.outranged_stats.by_fact[fact.index()] += 1;
        self.outranged_stats.by_kind[OutrangedStats::kind_index(kind)] += 1;
        let kind = kind.map_or_else(|| "weapon not known".to_owned(), |kind| format!("{kind:?}"));
        let said = |what: &str| format!("outranged by player {who} ({kind}, {d:.0} m, {fact}): {what}");
        match self.cover {
            Cover::Hiding { at, enemy, started, arrived, wait_ms, repeek: true } => {
                self.cover = Cover::Hiding { at, enemy, started, arrived, wait_ms, repeek: false };
                self.outranged_stats.peeks_dropped += 1;
                self.worth_notes.push(said("its hide waits, no peek back"));
                return;
            }
            Cover::Hiding { .. } => return,
            Cover::Open | Cover::Peeking { .. } => {}
        }
        if now < self.next_outranged {
            return;
        }
        if sit.view.objective().is_actor(me) {
            self.outranged_stats.task_kept += 1;
            return;
        }
        self.next_outranged = now + OUTRANGED_AGAIN_MS;
        match self.break_sight(me, sit, memory, now, false, false, c.hide_m, c, rng) {
            Sought::Began => {
                self.outranged_stats.hides += 1;
                self.worth_notes.push(said("out of his sight"));
            }
            why => {
                self.outranged_stats.no_hide += 1;
                self.worth_notes.push(said(&format!("stays, no hide ({why:?})")));
            }
        }
    }

    /// Play 20: now and then, with nothing seen, a grenade at the nearest
    /// place an enemy was seen holding an angle or sensed staying at. The
    /// throw is weighed ([`weigh_throw`]) once the chance has said yes; one
    /// that fails is not made, and the next place is weighed
    /// ([`pick_place`]), up to `grenade_places` of them, nearest first.
    fn grenade_roll(&mut self, look: RollView, aim: &AimTuning, skill: f32, rng: &mut Rng) {
        // [Gap 7] No grenade with both hands broken (0x2E40EC), while carrying a battery (0x2D8BB0), while throwing smoke,
        // or while busy reloading/switching weapons.
        if self.hands_broken(look.now) || look.me.carrying.is_some() || self.smoke_throw.is_some() || look.now < self.busy_until {
            log::trace!(
                "reflex: grenade_roll skipped (hands_broken={}, carrying={}, smoke_throw={}, busy={})",
                self.hands_broken(look.now),
                look.me.carrying.is_some(),
                self.smoke_throw.is_some(),
                look.now < self.busy_until
            );
            return;
        }
        let RollView {
            me,
            sit,
            memory,
            now,
        } = look;
        let (view, team) = (sit.view, sit.team);
        let c = &aim.combat;
        self.grenade_stats.thinks += 1;
        let no_frag = self.frags_left == Some(0);
        // [A170] A throw at a held spot the team has dropped since the roll is given up before the press
        // ([A260] once the key has gone down the throw goes).
        if let Some(throw) = self.throw
            && let Some(id) = throw.spot
            && !throw.released
            && throw.pressed.is_none()
            && !team.is_some_and(|team| team.threat.held.iter().any(|line| line.id == id))
        {
            self.grenade_stats.held_dropped[usize::from(throw.pressed.is_some())] += 1;
            self.throw = None;
            self.throw_notes.push(format!(
                "holds a grenade back at ({:.1}, {:.1}, {:.1}): the held spot was dropped",
                throw.at.x, throw.at.y, throw.at.z
            ));
        }
        let ordered = self.throw_order.filter(|&(_, until)| now < until);
        if ordered.is_none() {
            self.throw_order = None;
        }
        let target_throw_ok = self.target.is_some_and(|target_who| {
            !self.hit_since(now.saturating_sub(1_000))
                && memory
                    .seen(target_who, now, view.clock)
                    .is_some_and(|t| t.at().distance_xz(me.feet) >= 12.0)
                && (ordered.is_some()
                    || team.is_some_and(|team| team.threat.held.iter().any(|l| l.shooter == target_who)))
        });
        let busy = if self.throw.is_some() {
            Some(0)
        } else if self.target.is_some() && !target_throw_ok {
            Some(1)
        } else if self.thrown >= c.grenades {
            Some(2)
        } else if now < self.next_grenade_roll
            && !self.breach_throw_until.is_some_and(|until| now < until)
            && ordered.is_none()
        {
            Some(3)
        } else {
            None
        };
        if let Some(reason) = busy {
            // [measure] A sensed held spot that this think could not roll for.
            if team.is_some_and(|team| {
                team.threat
                    .held
                    .iter()
                    .any(|line| line.seen.is_some_and(|sensed| now.saturating_sub(sensed) <= super::threat::SENSED_MS))
            }) {
                self.grenade_stats.held_busy[reason] += 1;
            }
            return;
        }
        let held = self
            .held
            .iter()
            .map(|(_, at, _)| (*at, PlaceSource::Held));
        let camps = self
            .camps
            .iter()
            .filter(|camp| camp.last >= camp.since + c.camp_ms)
            .map(|camp| (camp.at, PlaceSource::Camp));
        // A teammate near the place or on his way there: no throw to weigh
        // (the blast is weighed, once the chance has said yes).
        let friend_near = |at: Vec3| friend_in_blast(me, view, at, c).is_some();
        // [G1] The places a teammate decided to throw at lately.
        let claims: Vec<Vec3> = team
            .filter(|_| c.grenade_claim_m > 0.0)
            .map(|team| {
                team.throws_of_others(me.place, now, c.grenade_claim_ms)
                    .map(|claim| claim.at)
                    .collect()
            })
            .unwrap_or_default();
        let claimed = |at: Vec3| claims.iter().any(|k| k.distance_xz(at) < c.grenade_claim_m);
        let mut dropped = 0;
        let sensed: Vec<(Vec3, PlaceSource)> = held.chain(camps).collect();
        let mut places: Vec<(Vec3, PlaceSource)> = sensed
            .into_iter()
            .filter(|(at, _)| {
                if !((c.grenade_m.0..=c.grenade_m.1).contains(&at.distance_xz(me.feet))
                    && !friend_near(*at))
                {
                    return false;
                }
                let hit = claimed(*at);
                dropped += u32::from(hit);
                !hit
            })
            .collect();
        // [G1] Where the senses last gave an enemy that is not in sight
        // now, if it is no older than `grenade_track_ms`.
        for track in memory.tracks() {
            let Some((at, sensed)) = track.own else {
                continue;
            };
            let age = now.saturating_sub(sensed);
            if age < c.grenade_track_gap_ms
                || age > c.grenade_track_ms
                || track.error_m > c.grenade_track_error_m
                || !(c.grenade_m.0..=c.grenade_m.1).contains(&at.distance_xz(me.feet))
                || places.iter().any(|(held, _)| held.distance_xz(at) < c.camp_m)
                || friend_near(at)
            {
                continue;
            }
            if claimed(at) {
                dropped += 1;
                continue;
            }
            let source = if track.sight_since.is_some() || track.source == Source::Seen {
                PlaceSource::Lost
            } else {
                PlaceSource::Heard
            };
            places.push((at, source));
        }
        // [A170] The held spots whose shooter the team sensed on them lately: the camper the team cannot see.
        self.spot_shooters.clear();
        // [measure] How far a held spot of the team got in this think (0 none).
        let mut furthest = 0;
        if let Some(team) = team {
            // Held-spot frags accept a 10 s sensing window (longer than the 5 s kill-attribution
            // `SENSED_MS` cliff) so Breach `throw_first` and follow-up frags still fire reliably.
            const HELD_FRAG_SENSED_MS: u32 = 10_000;
            for line in &team.threat.held {
                furthest = furthest.max(1);
                let on_it = line
                    .seen
                    .is_some_and(|sensed| now.saturating_sub(sensed) <= HELD_FRAG_SENSED_MS);
                if !on_it {
                    continue;
                }
                furthest = furthest.max(2);
                let reach = frag_max_reach(me, line.at.y, c);
                if !(c.grenade_m.0..=reach).contains(&line.at.distance_xz(me.feet)) {
                    continue;
                }
                furthest = furthest.max(3);
                if line.covers(me.feet) {
                    continue;
                }
                furthest = furthest.max(4);
                let near_non_track = places
                    .iter()
                    .any(|(at, src)| !src.is_track() && at.distance_xz(line.at) <= c.camp_m);
                if near_non_track || friend_near(line.at) {
                    continue;
                }
                furthest = furthest.max(5);
                if claimed(line.at) {
                    self.grenade_stats.claimed += 1;
                    continue;
                }
                furthest = 6;
                // Upgrade any nearby Lost/Heard track entry to PlaceSource::Spot instead of
                // letting the lower-chance track shadow the held spot.
                let mut upgraded = false;
                places.retain(|(at, src)| {
                    if src.is_track() && at.distance_xz(line.at) <= c.camp_m {
                        upgraded = true;
                        false
                    } else {
                        true
                    }
                });
                if upgraded {
                    log::debug!(
                        "reflex: bot {} upgrades nearby track frag place to held Spot {} at {} ms",
                        me.place,
                        line.id,
                        now
                    );
                }
                places.push((line.at, PlaceSource::Spot));
                self.spot_shooters.push((line.at, line.shooter, line.id));
            }
            for stage in 0..furthest {
                self.grenade_stats.held_funnel[stage] += 1;
            }
        }
        if let Some((order_at, _)) = ordered {
            let reach = frag_max_reach(me, order_at.y, c);
            if (c.grenade_m.0..=reach).contains(&order_at.distance_xz(me.feet))
                && !friend_near(order_at)
                && !claimed(order_at)
                && !places
                    .iter()
                    .any(|(at, src)| *src == PlaceSource::Spot && at.distance_xz(order_at) <= c.camp_m)
            {
                places.retain(|(at, src)| !src.is_track() || at.distance_xz(order_at) > c.camp_m);
                places.push((order_at, PlaceSource::Order));
            }
        }
        self.grenade_stats.claimed += dropped;
        if places.is_empty() {
            return;
        }
        if no_frag {
            // A roll with a place in range that the kit cannot throw: refused (counted once), and the next one waits as a
            // roll would have.
            self.refused_no_frag += 1;
            self.next_grenade_roll = now.saturating_add(grenade_roll_cooldown_ms(c.grenade_roll_ms, skill));
            return;
        }
        self.grenade_stats.held_funnel[6] += u32::from(furthest == 6);
        // Explicit squad orders first, then held spots, then the nearest.
        let order = |a: &(Vec3, PlaceSource), b: &(Vec3, PlaceSource)| {
            (a.1 != PlaceSource::Order)
                .cmp(&(b.1 != PlaceSource::Order))
                .then((a.1 != PlaceSource::Spot).cmp(&(b.1 != PlaceSource::Spot)))
                .then(a.0.distance_xz(me.feet).total_cmp(&b.0.distance_xz(me.feet)))
        };
        places.sort_by(order);
        self.next_grenade_roll = now.saturating_add(grenade_roll_cooldown_ms(c.grenade_roll_ms, skill));
        self.grenade_stats.rolls += 1;
        for (_, source) in &places {
            self.grenade_stats.places[source.index()] += 1;
        }
        let Some(&(_, lead)) = places.first() else {
            return;
        };
        let chance = match lead {
            PlaceSource::Order => 1.0,
            // [fix-team 5 T7] Times the skill's share: no new draw (the roll below is the one there was).
            PlaceSource::Spot => c.grenade_at_held * self.held_frag_share.0,
            source if source.is_track() => c.grenade_track_chance,
            _ => c.grenade_chance,
        };
        if rng.unit() >= chance {
            self.grenade_stats.chance_no += 1;
            return;
        }
        let hold_ms = c.grenade_hold.draw(rng);
        let floor = mix(aim.error_deg, skill).to_radians();
        let error = (floor * (rng.unit() - 0.5), floor * 0.5 * (rng.unit() - 0.5));
        self.start_throw(&look, c, &places, error, hold_ms);
    }

    /// Play 20: the first of `places` (nearest first) whose throw passes
    /// every check, begun as a throw, else the nearest place's note.
    fn start_throw(
        &mut self,
        look: &RollView,
        c: &CombatTuning,
        places: &[(Vec3, PlaceSource)],
        error: (f32, f32),
        hold_ms: u32,
    ) {
        let RollView { me, sit, .. } = *look;
        let view = sit.view;
        let mesh = self.sight.ground();
        let spots: Vec<Vec3> = places.iter().map(|(at, _)| *at).collect();
        let stats = &mut self.grenade_stats;
        let picked = over_ground(mesh.as_deref(), spots[0].y, |ground| {
            pick_place_noting(me, view, &spots, error, c, hold_ms, ground, |i, verdict| {
                let source = places[i].1.index();
                stats.weighed[source] += 1;
                match verdict {
                    Ok(pick) => stats.passed[source][pick.kind()] += 1,
                    Err(why) => {
                        stats.refused[source][why.index()] += 1;
                    }
                }
            })
        });
        match picked {
            Ok((at, pick)) => {
                self.begin_throw(look, at, pick, places, error, hold_ms, false, None);
            }
            Err((at, Refuse::Thrower)) => {
                if let Some((stand, step)) = self.recover_throw(look, c, at, error, hold_ms, mesh.as_deref()) {
                    self.begin_throw(look, at, ArcPick::Flat, places, error, hold_ms, stand, step);
                } else {
                    self.hold_back(at, Refuse::Thrower);
                }
            }
            Err((at, why)) => self.hold_back(at, why),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn begin_throw(
        &mut self,
        look: &RollView,
        at: Vec3,
        pick: ArcPick,
        places: &[(Vec3, PlaceSource)],
        error: (f32, f32),
        hold_ms: u32,
        stand: bool,
        step: Option<ThrowStep>,
    ) {
        self.throw_claim = Some(at);
        let source = places
            .iter()
            .find(|(place, _)| *place == at)
            .map_or(PlaceSource::Held, |(_, source)| *source);
        self.throw = Some(Throw {
            at,
            started: look.now,
            hold_ms,
            pressed: None,
            error,
            released: false,
            pitch: None,
            pick,
            source,
            spot: self
                .spot_shooters
                .iter()
                .find(|(spot, ..)| *spot == at)
                .filter(|_| source == PlaceSource::Spot)
                .map(|(.., id)| *id),
            push_safe: look.sit.tactics.is_none_or(|t| t.fine_goal(at, look.now, look.sit.side)),
            stand,
            step,
        });
    }

    /// Bounded stand-to-throw and lateral `±1.1 m` step-out recovery (`<= 2` extra `weigh_throw` arc checks total)
    /// when a frag was refused with [`Refuse::Thrower`]. Pre-filters offsets with zero BVH rays via `grid.locate && fine_goal`.
    fn recover_throw(
        &self,
        look: &RollView,
        c: &CombatTuning,
        at: Vec3,
        error: (f32, f32),
        hold_ms: u32,
        mesh: Option<&mapdata::RayTree>,
    ) -> Option<(bool, Option<ThrowStep>)> {
        const STEP_OUT_M: f32 = 1.1;
        const STEP_TIMEOUT_MS: u32 = 1_200;
        const MAX_EXTRA_CHECKS: u32 = 2;

        let RollView { me, sit, now, .. } = *look;
        let view = sit.view;
        let mut checks_left = MAX_EXTRA_CHECKS;

        over_ground(mesh, at.y, |ground| {
            let can_stand_here = sit.tactics.is_none_or(|tactics| {
                tactics
                    .world
                    .grid
                    .locate(me.feet, 1.5)
                    .is_none_or(|node| tactics.world.grid.can_stand(node))
            });
            if me.crouched() && !me.capsule_crouched && can_stand_here && checks_left > 0 {
                checks_left -= 1;
                let standing = me.as_standing();
                if weigh_throw(&standing, view, at, error, c, hold_ms, true, ground).is_ok() {
                    return Some((true, None));
                }
            }
            let tactics = sit.tactics?;
            let dx = at.x - me.feet.x;
            let dz = at.z - me.feet.z;
            let len = dx.hypot(dz);
            if len < 1e-3 || checks_left == 0 {
                return None;
            }
            let perp = Vec3::new(-dz / len, 0.0, dx / len);
            for sign in [1.0_f32, -1.0] {
                if checks_left == 0 {
                    break;
                }
                let raw = me.feet + perp * (STEP_OUT_M * sign);
                let Some(node) = tactics.world.grid.locate(raw, 1.0) else {
                    continue;
                };
                let pos = tactics.world.grid.position(node);
                if !tactics.fine_goal(pos, now, sit.side) || tactics.in_spawn_area(pos, None) {
                    continue;
                }
                checks_left -= 1;
                let stepped = PlaceView { feet: pos, ..me.as_standing() };
                if weigh_throw(&stepped, view, at, error, c, hold_ms, true, ground).is_ok() {
                    return Some((
                        true,
                        Some(ThrowStep { at: pos, deadline: now.saturating_add(STEP_TIMEOUT_MS) }),
                    ));
                }
            }
            None
        })
    }

    /// Where this bot's own senses had the enemy `who` staying (for at least `camp_ms`), if they had.
    pub fn camp_of(&self, who: Place, camp_ms: u32) -> Option<Vec3> {
        self.camps
            .iter()
            .find(|camp| camp.who == who && camp.last >= camp.since + camp_ms)
            .map(|camp| camp.at)
    }

    /// Play 20: the view is held for a grenade or smoke: from the key's press to the
    /// launch and `grenade_look_after_ms` more (the grenade leaves along the
    /// view then). The play's use of something waits for it
    /// ([`super::drive::Gates::using`]).
    pub fn view_held(&self) -> bool {
        self.throw.is_some_and(|throw| throw.pressed.is_some())
            || self
                .smoke_throw
                .is_some_and(|t| !matches!(t.phase, SmokePhase::Turning))
    }

    /// Whether a frag or smoke throw is currently active (including pre-press turning).
    pub fn throwing_or_smoking(&self) -> bool {
        self.throw.is_some() || self.smoke_throw.is_some()
    }

    /// Cancels any unpressed (`Turning` / pre-pin-pull) frag or smoke throw when an emergency
    /// override (`grenade_threat`, `carrier_strike`, `unstick`) takes over; never cancels an
    /// already-pressed/pinned throw. Returns whether an unpressed throw was cancelled.
    pub fn cancel_unpressed_throw(&mut self, reason: &str) -> bool {
        let mut cancelled = false;
        if self.throw.is_some_and(|t| t.pressed.is_none()) {
            log::debug!("reflex: cancelling unpressed frag throw on {reason}");
            self.throw = None;
            cancelled = true;
        }
        if let Some(t) = self.smoke_throw.filter(|t| matches!(t.phase, SmokePhase::Turning)) {
            log::debug!("reflex: cancelling unpressed smoke throw ({:?}) on {reason}", t.plan.for_use);
            self.smoke_throw = None;
            self.smoke_notes.push(format!("gave up a smoke for {:?}: {reason}", t.plan.for_use));
            cancelled = true;
        }
        cancelled
    }

    /// [G2] The arc for `throw`'s place searched again from where the
    /// thrower stands now, when the chosen arc failed for what is in the way
    /// (`why`) and `grenade_repick` is on: the new arc, or none (counted).
    fn repick(
        &mut self,
        mesh: Option<&mapdata::RayTree>,
        throw: &Throw,
        me: &PlaceView,
        view: &MatchView,
        c: &CombatTuning,
        why: Refuse,
    ) -> Option<ArcPick> {
        if !matches!(why, Refuse::Thrower | Refuse::Wall | Refuse::Off) {
            return None;
        }
        let pick = over_ground(mesh, throw.at.y, |ground| {
            weigh_place(me, view, throw.at, throw.error, c, throw.hold_ms, ground)
        })
        .ok();
        self.grenade_stats.rechecks[usize::from(pick.is_none())] += 1;
        pick
    }

    /// [A260] A refusal of a throw that can no longer be taken back (`grenade_commit`, its key pressed): the arc found again
    /// for the place ([`Self::repick`]), else, when the view would hurt the thrower or a teammate (his blast, a steep wall
    /// near him, a teammate in it), one away from the place ([`away_arc`]); none: the view is kept (a place gone out of reach
    /// or a landing off it hurts nobody of the team). Counted a tick each in [`GrenadeStats::committed`] (`after`: between
    /// the let-go and the launch).
    #[allow(clippy::too_many_arguments)]
    fn refind(
        &mut self,
        mesh: Option<&mapdata::RayTree>,
        throw: &Throw,
        me: &PlaceView,
        view: &MatchView,
        c: &CombatTuning,
        why: Refuse,
        after: bool,
        max_away_yaw_rad: f32,
    ) -> Option<ArcPick> {
        self.grenade_stats.committed[usize::from(after)] += 1;
        let found = match self.repick(mesh, throw, me, view, c, why) {
            Some(pick) => Some((pick, 2)),
            None if matches!(why, Refuse::Thrower | Refuse::Wall | Refuse::Mate(..)) => {
                over_ground(mesh, throw.at.y, |ground| {
                    away_arc(me, view, throw.at, throw.error, c, throw.hold_ms, max_away_yaw_rad, ground)
                })
                .map(|pick| (pick, 3))
            }
            None => None,
        };
        self.grenade_stats.committed[found.map_or(4, |(_, k)| k)] += 1;
        found.map(|(pick, _)| pick)
    }

    /// [measure] A throw under way given up at the press or in the hold:
    /// counted by reason, then as [`Self::hold_back`].
    fn give_up(&mut self, at: Vec3, why: Refuse) {
        self.grenade_stats.given_up[why.index()] += 1;
        self.hold_back(at, why);
    }

    /// Play 20: a throw not made, or given up: the note ("holds a grenade
    /// back at (x, y, z): <reason>").
    fn hold_back(&mut self, at: Vec3, why: Refuse) {
        self.throw = None;
        self.throw_notes.push(format!(
            "holds a grenade back at ({:.1}, {:.1}, {:.1}): {}",
            at.x,
            at.y,
            at.z,
            why.why()
        ));
    }

    /// Play 20: one tick of a throw under way, which has the look and the
    /// hands: turn to the view that lands the grenade at the place; once
    /// it is on it, weigh the throw again and press; hold the key
    /// `hold_ms` (weighing it every tick, the key let go on a refusal: the
    /// client throws only once its weapon reaches the throw state; with
    /// `grenade_commit` the throw has started and is never given up, the view
    /// is turned to another arc instead, and weighed to the launch); let go
    /// of it, the throw counted; and keep the view, with the legs standing
    /// where the grenade leaves from, until it has left the hand
    /// (`arc::launch_after_ms` of its hold after the press) and `grenade_look_after_ms`
    /// more. `None`: the throw is over, given up or not made, and the tick
    /// goes on without it.
    #[allow(clippy::too_many_arguments)]
    fn throwing(
        &mut self,
        mut throw: Throw,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        c: &CombatTuning,
        settle_s: f32,
        skill: f32,
    ) -> Option<Override> {
        const FRAG_ABORT_CLOSE_M: f32 = 10.0;
        self.held_ms = 0;
        self.gates.bits |= gate::THROW;
        if me.carrying.is_some() || (self.hands_broken(now) && throw.pressed.is_none()) {
            log::debug!(
                "reflex: cancelling frag throw (carrying={}, hands_broken={})",
                me.carrying.is_some(),
                self.hands_broken(now)
            );
            self.throw = None;
            return None;
        }
        // Abort cleanly before pin pull if taking fresh damage or a visible enemy is within close
        // direct-LOS shooting range (<= 10 m) where returning fire beats pulling a pin.
        if throw.pressed.is_none() {
            let fresh_hit = self.hit_since(throw.started);
            let close_enemy = memory
                .all_seen(now, view.clock)
                .iter()
                .any(|t| t.at().distance_xz(me.feet) <= FRAG_ABORT_CLOSE_M);
            if fresh_hit || close_enemy {
                log::debug!(
                    "reflex: cancelling frag throw before press (fresh_hit={fresh_hit}, close_enemy={close_enemy})"
                );
                self.throw = None;
                return None;
            }
        }
        let Some(fuse) = grenade_fuse_ms() else {
            self.throw = None;
            return None;
        };
        // The pitch for the place from where the thrower stands now. Once the
        // key is let go the grenade leaves at the launch whatever he does:
        // the last pitch is held, not the look given back (a thrower who
        // stepped down in the hold, the place out of reach from there,
        // launched at the pitch of the walk after it: 1.1 m short in a
        // smoke).
        // [A260] A pressed throw that can no longer be taken back keeps its last pitch too.
        let thrower_view_storage;
        let thrower_me = if throw.stand && me.crouched() && throw.pressed.is_none() {
            thrower_view_storage = me.as_standing();
            &thrower_view_storage
        } else {
            me
        };
        let committed = throw.pressed.is_some();
        let mut pitch = match (throw_view_of(thrower_me, throw.at, c, throw.hold_ms, throw.pick), throw.pitch) {
            (Some((_, pitch)), _) => pitch,
            (None, Some(last)) if throw.released || committed => last,
            (None, _) => {
                self.give_up(throw.at, Refuse::Reach);
                return None;
            }
        };
        throw.pitch = Some(pitch);
        if throw.pressed.is_none()
            && let Some(step) = throw.step
        {
            if me.feet.distance_xz(step.at) <= 0.45 {
                throw.step = None;
            } else if now >= step.deadline {
                self.throw = None;
                return None;
            } else {
                let eye = me.eye();
                self.throw = Some(throw);
                return Some(Override {
                    look_at: Some(throw_point(eye, bearing_to(thrower_me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at))),
                    error: throw.error,
                    turn_time_s: Some(settle_s * 0.5),
                    keys: 0,
                    legs: Some(Legs {
                        at: step.at,
                        within_m: 0.35,
                        run: false,
                        crouch: false,
                        why: LegsWhy::ThrowStep,
                    }),
                    band_m: self.band,
                    ..Override::default()
                });
            }
        }
        let mesh = self.sight.ground();
        let weigh = |mates: bool, pick: ArcPick| {
            over_ground(mesh.as_deref(), throw.at.y, |ground| match pick {
                ArcPick::Flat => weigh_throw(thrower_me, view, throw.at, throw.error, c, throw.hold_ms, mates, ground),
                ArcPick::Pitch { .. } | ArcPick::Yawed { .. } | ArcPick::Away { .. } => throw_view_of(thrower_me, throw.at, c, throw.hold_ms, pick)
                    .ok_or(Refuse::Reach)
                    .and_then(|v| {
                        let off_m = match pick {
                            ArcPick::Away { .. } => None,
                            _ => Some(c.grenade_search_off_m),
                        };
                        weigh_view(thrower_me, view, throw.at, v, throw.error, c, throw.hold_ms, mates, ground, off_m)
                    }),
            })
        };
        let eye = me.eye();
        let mut keys = 0;
        match throw.pressed {
            None if throw.stand && me.crouched() => {
                if now >= throw.started + c.grenade_give_up_ms {
                    self.grenade_stats.timeouts[usize::from(self.target.is_some())][throw.pick.kind()] += 1;
                    self.throw = None;
                    return None;
                }
            }
            None if off_by(
                me,
                throw_point(eye, bearing_to(me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at)),
                throw.error,
            )
                <= c.grenade_within_deg.to_radians() =>
            {
                // The trace again at the press, from where it stands now.
                if let Err(why) = weigh(true, throw.pick) {
                    // The arc found again for the place, the view to turn to it first.
                    let Some(pick) = self.repick(mesh.as_deref(), &throw, me, view, c, why) else {
                        self.give_up(throw.at, why);
                        return None;
                    };
                    throw.pick = pick;
                } else {
                    throw.pressed = Some(now);
                    keys = key::GRENADE;
                }
            }
            None if now >= throw.started + c.grenade_give_up_ms => {
                self.grenade_stats.timeouts[usize::from(self.target.is_some())][throw.pick.kind()] += 1;
                self.throw = None;
                return None;
            }
            None => {}
            Some(pressed) => {
                let launch = pressed + arc::launch_after_ms(throw.hold_ms);
                let max_away_yaw = reachable_away_yaw_rad(launch.saturating_sub(now), skill);
                if now < pressed + throw.hold_ms {
                    // [A260] The throw has started: it goes, where the view is at the launch.
                    if let Err(why) = weigh(true, throw.pick)
                        && let Some(pick) = self.refind(mesh.as_deref(), &throw, me, view, c, why, false, max_away_yaw)
                    {
                        throw.pick = pick;
                        if let Some((_, turned)) = throw_view_of(me, throw.at, c, throw.hold_ms, pick) {
                            pitch = turned;
                            throw.pitch = Some(turned);
                        }
                    }
                    keys = key::GRENADE;
                } else if !throw.released {
                    // Let go: thrown. The fuse runs from the press. Then
                    // in, after it goes off.
                    throw.released = true;
                    self.throw_order = None;
                    let blast = pressed + fuse;
                    if !matches!(throw.pick, ArcPick::Away { .. }) {
                        self.flushed_frag = Some((throw.spot, throw.at, blast));
                    }
                    self.thrown += 1;
                    self.grenade_stats.nth[(self.thrown as usize - 1).min(2)] += 1;
                    self.grenade_stats.thrown_from[throw.source.index()] += 1;
                    self.grenade_stats.thrown_hold[match throw.hold_ms {
                        ms if ms <= arc::PULL_PIN_MS => 0,
                        ms if ms <= 1_000 => 1,
                        _ => 2,
                    }] += 1;
                    self.last_throw = Some(now);
                    let from = blast + c.grenade_push_after_ms;
                    if !throw.push_safe
                        || throw.source.is_track()
                        || matches!(throw.source, PlaceSource::Spot | PlaceSource::Order)
                    {
                        self.grenade_stats.pushes_skipped += 1;
                    } else {
                        self.push = Some(Push {
                            toward: throw.at,
                            from,
                            until: from + c.grenade_push_ms.1.saturating_sub(c.grenade_push_ms.0),
                            run: false,
                            why: LegsWhy::AfterGrenade,
                        });
                    }
                    self.throw_notes.push(format!(
                        "throws a grenade at ({:.1}, {:.1}, {:.1}), blast at {blast}{}",
                        throw.at.x,
                        throw.at.y,
                        throw.at.z,
                        match self.spot_shooters.iter().find(|(at, ..)| *at == throw.at) {
                            Some((_, shooter, _)) if throw.source == PlaceSource::Spot => format!(" (at a held spot of shooter {shooter})"),
                            _ => String::new(),
                        }
                    ));
                    // [G624] Where it is to rest by the rule in use and by the other one: the view of the let-go.
                    let landing = throw_view_of(me, throw.at, c, throw.hold_ms, throw.pick).and_then(|(yaw, pitch)| {
                        over_ground(mesh.as_deref(), throw.at.y, |ground| {
                            arc::Flight::thrown(&planned_thrower(me, throw.hold_ms), yaw + throw.error.0, pitch + throw.error.1)
                                .landing(ground)
                        })
                    });
                    if let Some(landing) = landing {
                        let apart = (landing.rest - landing.rolled).length();
                        self.grenade_stats.rest_apart[REST_APART_M.iter().take_while(|&&m| apart >= m).count()] += 1;
                        let (r, o) = (landing.rest, landing.rolled);
                        self.throw_notes.push(format!(
                            "its grenade first touches ({:.1}, {:.1}, {:.1}) and rests at ({:.1}, {:.1}, {:.1}) ({:?}), at ({:.1}, {:.1}, {:.1}) by the old roll: {apart:.1} m apart",
                            landing.contact.point.x,
                            landing.contact.point.y,
                            landing.contact.point.z,
                            r.x,
                            r.y,
                            r.z,
                            landing.rule,
                            o.x,
                            o.y,
                            o.z
                        ));
                    }
                } else if committed && now < launch {
                    // [A260] Weighed to the launch: the grenade leaves along the view then, whatever the key does, and
                    // the thrower's own step can have put a face before it since the let-go.
                    if let Err(why) = weigh(true, throw.pick)
                        && let Some(pick) = self.refind(mesh.as_deref(), &throw, me, view, c, why, true, max_away_yaw)
                    {
                        throw.pick = pick;
                        if let Some((_, turned)) = throw_view_of(me, throw.at, c, throw.hold_ms, pick) {
                            pitch = turned;
                            throw.pitch = Some(turned);
                        }
                    }
                }
                if now >= launch + c.grenade_look_after_ms && throw.released
                {
                    self.throw = None;
                    return None;
                }
            }
        }
        self.throw = Some(throw);
        Some(Override {
            look_at: Some(throw_point(eye, bearing_to(me, throw.at, throw.hold_ms) + throw.pick.dyaw(), pitch, eye.distance_xz(throw.at))),
            error: throw.error,
            turn_time_s: Some(settle_s * 0.5),
            keys,
            legs: (throw.pressed.is_some() || throw.stand).then_some(Legs {
                at: me.feet,
                within_m: 1.0,
                run: false,
                crouch: if throw.stand { false } else { me.crouched() },
                why: LegsWhy::Throwing,
            }),
            band_m: self.band,
            ..Override::default()
        })
    }

    /// The reload habit: `key::RELOAD` (or `key::WEAPON_2`) for this tick,
    /// or 0. With the magazine out (its rounds counted), at the first
    /// moment with no target seen or out of sight (or where it stands when
    /// no cover was found); tactically after `reload_idle_ms` with nothing
    /// seen and `reload_some_share` of the magazine fired. Nothing to load
    /// (the kit's ammo is a life's), weapon 1 dry: the pistol, at once and
    /// where it stands (a switch is quicker than any way to cover). No shot
    /// until the weapon's reload or the switch is done. The client would
    /// also reload by itself at a press on an empty weapon (its reload
    /// predicate 0x2E3EF0 takes the trigger with nothing in it); the count
    /// keeps the bot from needing that.
    fn reload(&mut self, seen: bool, now: u32, c: &CombatTuning) -> u32 {
        if now < self.busy_until {
            return 0;
        }
        // [Gap 7] A two-handed weapon does not reload with both hands broken.
        if self.weapon_refused(now) {
            return 0;
        }
        // [A277] An emptied weapon's reload comes at its clip end with the keys sent then ([`Self::keys_sent`]); past it
        // unresolved (no keys reported), the habit as before.
        if let Some(end) = self.emptied {
            if now < end + self.tick_ms {
                return 0;
            }
            self.emptied = None;
        }
        // A key inside the last shot's clip is lost: the client takes it only at the clip's end or from idle.
        if now < self.clip_end {
            return 0;
        }
        let hiding = matches!(self.cover, Cover::Hiding { .. });
        let last_seen = self.last_seen;
        let reload_here = self.reload_here;
        // [reload in cover] In a known enemy's line of fire a tactical reload waits for the think to send it to cover, and
        // on the way there for the spot or for the line to be gone.
        let waits = self.known_line.is_some()
            && match self.reload_cover {
                ReloadCover::Free => true,
                ReloadCover::Going { .. } => matches!(self.cover, Cover::Hiding { arrived: None, .. }),
                ReloadCover::Here => false,
            };
        let hands = self.hands();
        if let Some(ms) = hands.switch_ms() {
            hands.pistol_out = true;
            self.busy_until = now + ms;
            self.busy_why = gate::SWITCH;
            self.held_ms = 0;
            self.press_until = 0;
            self.next_press = 0;
            self.reload_here = false;
            return key::WEAPON_2;
        }
        let load = hands.held_mut();
        let fired = load.gun.magazine - load.rounds;
        let some = ((load.gun.magazine as f32 * c.reload_some_share).ceil() as u32).max(1);
        let tactical = !seen && now >= last_seen + c.reload_idle_ms && fired >= some && !(waits && load.rounds > 0);
        if load.loadable() == 0
            || !(load.rounds == 0 && (!seen || hiding || reload_here) || tactical)
        {
            return 0;
        }
        let (left, magazine) = (load.rounds, load.gun.magazine);
        let ms = load.reload(now);
        let gun = load.gun;
        self.mod_counts.reload(gun);
        self.reload_note = Some(ReloadNote {
            at: now,
            until: now + ms,
            why: match (left, seen) {
                (0, true) => ReloadWhy::EmptyInView,
                (0, false) => ReloadWhy::Empty,
                _ => ReloadWhy::Tactical,
            },
            left,
            magazine,
        });
        self.busy_until = now + ms;
        self.busy_why = gate::RELOAD;
        self.held_ms = 0;
        self.press_until = 0;
        self.reload_here = false;
        self.reload_cover = ReloadCover::Free;
        // A reload resets the kick (0x310E52; when in it: not traced).
        self.recoil.reset();
        key::RELOAD
    }

    /// The trigger this tick when the reflex `wants` to fire, and the rounds
    /// that leave: an automatic weapon fires while held, a shot at every
    /// pass of its fire clip; any other is pressed for `press_ms` (at most
    /// half its shot) and pressed again only after its cycle,
    /// `press_gap_ms` and the wait its kind takes at `distance`
    /// ([`FireTuning::wait_ms`]: a bolt action's sights brought back on
    /// him, a marksman rifle's slower presses at range), one round a press
    /// ([`super::guns`] on why).
    #[allow(clippy::too_many_arguments)]
    fn trigger(
        &mut self,
        wants: bool,
        allowed: bool,
        now: u32,
        c: &CombatTuning,
        distance: f32,
        rng: &mut Rng,
    ) -> bool {
        let held = *self.hands().held();
        let gun = held.gun;
        // A press under way is held to its end while the play allows fire
        // (a tick's tap might meet a weapon not ready to take it); its
        // round is counted already.
        if !gun.auto && allowed && now < self.press_until {
            return true;
        }
        if !wants || held.rounds == 0 {
            self.held_ms = 0;
            return false;
        }
        // An automatic's shots of the hold before this tick.
        let mut held_before = 0;
        let shots = if gun.auto {
            held_before = gun.shots_held(self.held_ms);
            self.held_ms += self.tick_ms;
            gun.shots_held(self.held_ms) - held_before
        } else if now < self.next_press {
            return false;
        } else {
            let hold = c.press_ms.min(gun.shot_ms() as u32 / 2).max(1);
            self.press_until = now + hold;
            self.next_press =
                now + gun.cycle_ms() + c.press_gap_ms + c.fire.wait_ms(gun, distance, rng);
            1
        };
        let load = self.hands().held_mut();
        load.rounds = load.rounds.saturating_sub(shots);
        let emptied = shots > 0 && load.rounds == 0 && load.loadable() > 0;
        self.fired = (now, shots);
        if shots > 0 {
            self.last_fired = self.target.map(|target| (target, now));
        }
        let fired = shots.min(held.rounds);
        if fired > 0 {
            // This tick's last round left as its `fired`-th shot: an automatic's k-th shot of the hold leaves k - 1 clips
            // after the hold began (`Gun::shots_held`), a press's at once. Its clip ends a shot later, and a bolt chambers
            // after it while a round is left.
            let shot_ms = gun.shot_ms();
            let last = if gun.auto {
                let began = (now + self.tick_ms).saturating_sub(self.held_ms) as f32;
                began + (held_before + fired - 1) as f32 * shot_ms
            } else {
                now as f32
            };
            let chamber = if emptied { 0 } else { gun.chamber_ms };
            self.clip_end = (last + shot_ms).ceil() as u32 + chamber;
            if emptied {
                self.emptied = Some(self.clip_end);
            }
        }
        true
    }

    /// The trigger let go at `now` though this tick's [`Reflex::tick`]
    /// fired (a jump: the weapon takes none while it fires,
    /// `weapon_core::can_jump` 0x2E3A70): the rounds it counted this tick
    /// are given back, a burst held starts again, and a weapon of a round a
    /// press may press again.
    pub fn hold_fire(&mut self, now: u32) {
        self.held_ms = 0;
        self.press_until = self.press_until.min(now);
        let (at, shots) = std::mem::take(&mut self.fired);
        if at == now && shots > 0 {
            let gun = self.hands().held().gun;
            let load = self.hands().held_mut();
            load.rounds = (load.rounds + shots).min(gun.magazine);
            if !gun.auto {
                self.next_press = now;
            }
            // Not fired: not emptied, and no clip of this tick.
            self.emptied = None;
            self.clip_end = self.clip_end.min(now);
        }
    }

    /// [A277] The keys `keys` this tick would send at `now`, and those it sends ([`CombatTuning::empty_reload`]): at the
    /// first tick at or after the clip end of the shot that emptied the weapon, the count starts its reload and the reload
    /// key goes in, the sprint taken off (as with any reload key: `drive.rs`). The client's own reload began at that end
    /// already, and then the key is not taken; if a shot the count took was not fired, the client's weapon still holds
    /// rounds and the key starts its reload now. A jump in the keys (`can_reload` 0x2E3DA0 refuses it, [`EmptyReloads`])
    /// leaves the reload to the habit's key later. Starting the count a part of a tick after the client errs on the late
    /// side: no shot goes into the client's reload.
    pub fn keys_sent(&mut self, now: u32, keys: u32) -> u32 {
        let sent = self.empty_reload_sent(now, keys);
        self.held_keys = sent & (key::AIM | key::FIRE) != 0;
        self.keep_ledger(now);
        sent
    }

    /// [`Self::keys_sent`]'s reload at an emptying shot's clip end.
    fn empty_reload_sent(&mut self, now: u32, keys: u32) -> u32 {
        let Some(end) = self.emptied else {
            return keys;
        };
        if end > now {
            return keys;
        }
        self.emptied = None;
        if keys & (key::JUMP | key::GRENADE | key::USE) != 0
            || self.throw.is_some()
            || self.smoke_throw.is_some()
            || self.carrying
        {
            self.empty_reloads.blocked += 1;
            log::trace!(
                "reflex: empty_reload_sent deferred at {now} ms (keys={:#x}, throw={}, smoke={}, carrying={})",
                keys,
                self.throw.is_some(),
                self.smoke_throw.is_some(),
                self.carrying
            );
            return keys;
        }
        // [Gap 7] A two-handed weapon does not reload with both hands broken: the habit's key comes when they mend.
        if self.weapon_refused(now) {
            return keys;
        }
        let seen = self.target.is_some();
        let load = self.hands().held_mut();
        if load.rounds > 0 || load.loadable() == 0 {
            return keys;
        }
        let gun = load.gun;
        let ms = load.reload(now);
        self.mod_counts.reload(gun);
        self.reload_note = Some(ReloadNote {
            at: now,
            until: now + ms,
            why: if seen { ReloadWhy::EmptyInView } else { ReloadWhy::Empty },
            left: 0,
            magazine: gun.magazine,
        });
        self.busy_until = self.busy_until.max(now + ms);
        self.busy_why = gate::RELOAD;
        self.held_ms = 0;
        self.press_until = 0;
        self.reload_here = false;
        self.reload_cover = ReloadCover::Free;
        // A reload resets the kick (0x310E52), as the habit's.
        self.recoil.reset();
        self.empty_reloads.begun += 1;
        (keys | key::RELOAD) & !key::SPRINT
    }

    /// [A277] [measure] This life's reloads at an emptying shot's clip end.
    pub fn empty_reloads(&self) -> EmptyReloads {
        self.empty_reloads
    }

    /// [Gap 3] [measure] What the worlds did to this life's gun ledger.
    pub fn gun_reads(&self) -> GunReads {
        self.gun_reads
    }

    /// [Gap 8] The enemies that cannot be hurt and until when (`Bots::share_protection`).
    pub fn set_protected(&mut self, protected: Vec<(Place, u32)>) {
        self.protected = protected;
    }

    /// [patch 179] [measure] Its protected enemies that truly fired in their life (`Bots::share_protection`, the bench's
    /// count only).
    #[cfg(test)]
    pub fn set_shooters(&mut self, shooters: Vec<Place>) {
        self.shooters = shooters;
    }

    /// [Gap 8] Whether `who` cannot be hurt at `now`.
    fn unhurtable(&self, who: Place, now: u32) -> bool {
        self.protected.iter().any(|&(place, until)| place == who && now < until)
    }

    /// [Gap 8] [measure] Ticks a shot was held off a protected target.
    pub fn protected_held(&self) -> u32 {
        self.protected_held
    }

    /// [Gap 7] Its hands as a trusted world shows them.
    pub fn set_hands(&mut self, hands: super::hands::Hands) {
        self.hands_world = hands;
    }

    /// [Gap 7] Both hands broken at `now`: no aim, no grenade.
    fn hands_broken(&self, now: u32) -> bool {
        self.hands_world.broken(now)
    }

    /// [Gap 7] Both hands broken at `now` and the weapon in hand two-handed: no fire, no reload.
    fn weapon_refused(&self, now: u32) -> bool {
        self.hands_broken(now) && super::hands::double_handed(self.held_gun().item)
    }

    /// [Gap 7] [measure] Ticks its keys were gated by broken hands.
    pub fn hands_gated(&self) -> u32 {
        self.hands_gated
    }

    /// [Gap 3] The reload the ledger counts under way at `now`: its key's tick and its end.
    fn reload_under_way(&self, now: u32) -> Option<KeptReload> {
        let note = self.reload_note?;
        (self.busy_why == gate::RELOAD && now < self.busy_until && note.at <= now)
            .then_some(KeptReload { at: note.at, until: self.busy_until })
    }

    /// [Gap 3] The ledger at this tick's keys, kept for the worlds to come ([`Self::gun_world`]). A world is at most a few
    /// seconds old (one world interval and its upload); [`KEPT_TICKS`] only bounds the memory of a bot that gets none.
    fn keep_ledger(&mut self, now: u32) {
        let held = *self.hands().held();
        let reload = self.reload_under_way(now);
        if self.journal.len() >= KEPT_TICKS {
            self.journal.pop_front();
        }
        self.journal.push_back(Kept {
            now,
            rounds: held.rounds,
            spare: held.spare,
            reload,
        });
    }

    /// [Gap 3, F7] A trusted world's word on the bot's own weapon in hands ([`GunWorld`]), laid against the ledger at the
    /// last tick it holds at or before the world's time (a world carries the keys of the tick of its own time: `kin.rs`
    /// `StepInput`, 6,408 of 6,408 client-test worlds; the stamina record is read the same way, `stamina::Reckoning::saved`).
    /// The world is what the client did with the keys up to then; the ticks since are the ledger's own, so the difference
    /// at that tick is carried to now:
    /// - an idle weapon has no clip under way, so every shot and reload the client took is in its magazine: the rounds
    ///   and the ammo are put right by the world's less the ledger's then; a reload the ledger had under way then is over
    ///   in the client, sooner than the table (its magazine filled) or never begun (the key was not taken, F7: 1,446 of
    ///   10,932 reload presses gave no refill in 8 s): the weapon is free now, and the habit's key goes again when due;
    /// - a weapon in its reload that the ledger had not counted reloads on the client's own (its reload predicate
    ///   0x2E3EF0 takes the trigger on an empty weapon): the ledger counts it from the world's rounds and ammo, begun at
    ///   the world's time at the latest, so it frees the weapon no sooner than the client (a magazine's rounds are those
    ///   before its reload; a tube's those loaded so far, its loop counted on from them; the reload's exact end is in the
    ///   world's mixing tree, F55: not read yet);
    /// - any other state has a clip under way (a shot may have left or not): nothing is read.
    ///
    /// The ledger's present is its last kept tick (a world reaches the bots between ticks).
    pub fn gun_world(&mut self, world: GunWorld) {
        if world.state == GunAt::Busy || self.hands().pistol_out {
            return;
        }
        let Some(kept) = self.journal.iter().rev().find(|kept| kept.now <= world.at).copied() else {
            self.gun_reads.unkept += 1;
            return;
        };
        self.gun_reads.read += 1;
        let now = self.journal.back().map_or(world.at, |last| last.now);
        // The ticks before it are of no later world (worlds reach the bots in order: an older one is dropped).
        while self.journal.front().is_some_and(|front| front.now < kept.now) {
            self.journal.pop_front();
        }
        match world.state {
            GunAt::Idle => self.idle_world(world, kept, now),
            GunAt::Reloading => self.reload_world(world, kept, now),
            GunAt::Busy => {}
        }
    }

    /// [Gap 3] A world made at `at` that shows the weapon reloading shows its reload clip `clip` ([`ReloadClip`]): a
    /// magazine reload (303, or [3B (a)] the empty-clip reload 314: both proven, `settle-tree` 3.3 and the knot count of
    /// [`ReloadClip`]) the ledger counts under way since the world or before ends at the clip's end (the gate, the note,
    /// the kept ticks). Returns the ledger's end before and after when it moved, for the log.
    pub fn reload_clip(&mut self, at: u32, clip: ReloadClip) -> Option<(u32, u32)> {
        let end = match clip {
            ReloadClip::Ends(end) | ReloadClip::Foretold(end) => end,
            ReloadClip::Cancelled => {
                self.gun_reads.clip_cancelled += 1;
                return None;
            }
        };
        if self.hands().pistol_out || !matches!(self.hands().held().gun.reload, Reload::Magazine { .. } | Reload::Pistol { .. }) {
            return None;
        }
        let note = self.reload_note.as_mut().filter(|note| note.at <= at && end > at)?;
        self.gun_reads.clip_read += 1;
        if matches!(clip, ReloadClip::Foretold(_)) {
            self.gun_reads.clip_foretold += 1;
        }
        let (began, was) = (note.at, note.until);
        if was == end {
            return None;
        }
        note.until = end;
        self.gun_reads.clip_moved += 1;
        self.gun_reads.clip_moved_ms += u64::from(was.abs_diff(end));
        if self.busy_why == gate::RELOAD {
            self.busy_until = end;
        }
        for later in &mut self.journal {
            if later.reload.is_some_and(|reload| reload.at == began) {
                later.reload = (later.now < end).then_some(KeptReload { at: began, until: end });
            }
        }
        Some((was, end))
    }

    /// [`Self::gun_world`] of an idle weapon. What it puts right it puts right in the kept ticks from the world's on too, so
    /// a later world is laid against the ledger as it now stands.
    fn idle_world(&mut self, world: GunWorld, kept: Kept, now: u32) {
        let reload_now = self.reload_under_way(now);
        let magazine = i64::from(self.hands().held().gun.magazine);
        // The ledger holds at most a magazine: a chamber gun's round on top of a full one (capacity + 1, 0x2E39D0) is not
        // in it, so a world is read up to a magazine (the round shows once the count falls under it).
        let held = world.rounds.min(self.hands().held().gun.magazine);
        let rounds = i64::from(held) - i64::from(kept.rounds);
        let spare = world.spare.map_or(0, |spare| i64::from(spare) - i64::from(kept.spare));
        let moved = |count: u32, by: i64, most: i64| (i64::from(count) + by).clamp(0, most) as u32;
        if rounds != 0 {
            let load = self.hands().held_mut();
            load.rounds = moved(load.rounds, rounds, magazine);
            self.gun_reads.rounds_off += 1;
            self.gun_reads.rounds_moved += rounds.unsigned_abs() as u32;
        }
        if spare != 0 {
            let load = self.hands().held_mut();
            load.spare = moved(load.spare, spare, i64::MAX);
            self.gun_reads.spare_off += 1;
        }
        for later in self.journal.iter_mut().filter(|later| later.now >= kept.now) {
            later.rounds = moved(later.rounds, rounds, magazine);
            later.spare = moved(later.spare, spare, i64::MAX);
        }
        let Some(reload) = kept.reload else {
            return;
        };
        for later in self.journal.iter_mut().filter(|later| later.now >= kept.now) {
            if later.reload.is_some_and(|counted| counted.at == reload.at) {
                later.reload = None;
            }
        }
        // The client is out of the reload the ledger had under way at that tick: filled (it ended by then), or as before.
        let filled = held >= kept.rounds;
        if filled {
            self.gun_reads.reload_ended += 1;
        } else {
            self.gun_reads.reload_lost += 1;
        }
        let load = self.hands().held_mut();
        if load.loading_since().is_some_and(|since| since <= world.at) {
            load.stop_loading();
        }
        // The same reload still counted under way now (not one begun since): over.
        if reload_now.is_some_and(|now_reload| now_reload.at == reload.at) {
            let until = if filled { world.at } else { reload.at };
            self.busy_until = until;
            if let Some(note) = self.reload_note.as_mut() {
                note.until = until;
            }
        }
    }

    /// [`Self::gun_world`] of a weapon in its reload.
    fn reload_world(&mut self, world: GunWorld, kept: Kept, now: u32) {
        if kept.reload.is_some() || self.reload_under_way(now).is_some() {
            return;
        }
        self.gun_reads.reload_found += 1;
        let load = self.hands().held_mut();
        load.rounds = world.rounds.min(load.gun.magazine);
        if let Some(spare) = world.spare {
            load.spare = spare;
        }
        let (left, magazine) = (load.rounds, load.gun.magazine);
        let ms = load.reload(world.at);
        let gun = load.gun;
        self.mod_counts.reload(gun);
        let until = world.at + ms;
        self.reload_note = Some(ReloadNote {
            at: world.at,
            until,
            why: if left == 0 { ReloadWhy::Empty } else { ReloadWhy::Tactical },
            left,
            magazine,
        });
        // The kept ticks from the world's on: under this reload, at its count.
        let (rounds, spare) = (self.hands().held().rounds, self.hands().held().spare);
        for later in self.journal.iter_mut().filter(|later| later.now >= kept.now) {
            later.rounds = rounds;
            later.spare = spare;
            later.reload = (later.now < until).then_some(KeptReload { at: world.at, until });
        }
        self.busy_until = self.busy_until.max(until);
        self.busy_why = gate::RELOAD;
        self.held_ms = 0;
        self.press_until = 0;
        self.emptied = None;
        // A reload resets the kick (0x310E52), as the habit's.
        self.recoil.reset();
    }

    /// A run of the side step the other way than the last.
    fn step_aside(&mut self, now: u32, c: &CombatTuning, rng: &mut Rng) {
        let next = match self.strafe_last {
            key::LEFT => key::RIGHT,
            key::RIGHT => key::LEFT,
            _ if rng.unit() < 0.5 => key::LEFT,
            _ => key::RIGHT,
        };
        self.strafe = next;
        self.strafe_last = next;
        self.strafe_until =
            now + rng.range(c.strafe_run_ms.0 as f32, c.strafe_run_ms.1 as f32) as u32;
    }

    /// The side step this tick while it stands to aim: runs one way then
    /// the other, now and then a still moment between.
    fn side_step(&mut self, now: u32, c: &CombatTuning, rng: &mut Rng) -> u32 {
        if now >= self.strafe_until {
            if self.strafe != 0 && rng.unit() < c.strafe_still_chance {
                self.strafe = 0;
                self.strafe_until =
                    now + rng.range(c.strafe_still_ms.0 as f32, c.strafe_still_ms.1 as f32) as u32;
            } else {
                self.step_aside(now, c, rng);
            }
        }
        self.strafe
    }

    /// The side step's reasons so far ([`StrafeStats`]).
    pub fn strafe_stats(&self) -> StrafeStats {
        self.strafe_stats
    }

    /// The legs the reflex takes this tick, if any.
    fn legs(&mut self, me_feet: Vec3, now: u32) -> Option<Legs> {
        if self.push.is_some_and(|p| now >= p.until) {
            self.push = None;
        }
        match self.cover {
            Cover::Hiding { at, arrived, .. } => {
                return Some(Legs {
                    at,
                    within_m: if arrived.is_some() { 1.2 } else { 0.8 },
                    run: arrived.is_none(),
                    crouch: false,
                    why: LegsWhy::BreakSight,
                });
            }
            Cover::Peeking { at, .. } => {
                return Some(Legs {
                    at,
                    within_m: 0.8,
                    run: false,
                    crouch: false,
                    why: LegsWhy::RePeek,
                });
            }
            Cover::Open => {}
        }
        if let Some(push) = self.push.filter(|p| now >= p.from) {
            return Some(Legs {
                at: push.toward,
                within_m: 3.0,
                run: push.run && push.toward.distance_xz(me_feet) > 8.0,
                crouch: false,
                why: push.why,
            });
        }
        let at = self.range_step.filter(|_| self.target.is_some())?;
        Some(Legs {
            at,
            within_m: 1.0,
            run: false,
            crouch: false,
            why: LegsWhy::Range,
        })
    }

    /// One tick: where to look, whether to fire, the keys and the legs.
    /// `fire_allowed`: the play's word (a carrier cannot shoot). The sights
    /// are let down while a round-by-round reload loads
    /// ([`Self::keep_loop_going`]).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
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
        let mut over = self.combat_tick(me, view, memory, now, fire_allowed, aim, skill, rng);
        self.keep_loop_going(&mut over, now, &aim.combat);
        self.heal_press(&mut over, me, now);
        self.hands_gate(&mut over, now);
        self.protection_gate(&mut over, now);
        self.held_keys = over.keys & key::AIM != 0 || over.fire;
        #[cfg(test)]
        last_look::set(&over);
        over
    }

    /// [Gap 8] No shot at a target a hit cannot hurt: the trigger let go (its counted rounds given back).
    fn protection_gate(&mut self, over: &mut Override, now: u32) {
        #[cfg(test)]
        if self.target.is_some_and(|target| self.unhurtable(target, now)) {
            super::protection::held::targeted();
        }
        if over.fire && self.target.is_some_and(|target| self.unhurtable(target, now)) {
            over.fire = false;
            self.hold_fire(now);
            self.protected_held += 1;
            #[cfg(test)]
            super::protection::held::count(self.target.is_some_and(|target| self.shooters.contains(&target)));
        }
    }

    /// [Gap 7] The keys the client refuses with both hands broken taken off: the aim always, the trigger with a two-handed
    /// weapon (its rounds given back to the ledger, [`Self::hold_fire`]).
    fn hands_gate(&mut self, over: &mut Override, now: u32) {
        if !self.hands_broken(now) {
            return;
        }
        let mut gated = false;
        if over.keys & key::AIM != 0 {
            over.keys &= !key::AIM;
            self.aim_since = None;
            gated = true;
        }
        if over.fire && self.weapon_refused(now) {
            over.fire = false;
            self.hold_fire(now);
            gated = true;
        }
        self.hands_gated += u32::from(gated);
    }

    /// The heal habit: the item's key goes out this tick, over whatever the
    /// bot does (a use changes no hand, no speed and holds no fire: PROVEN for
    /// the medkit, `medkit::action` 0x33D700, `inventory::action` 0x2FCAA0;
    /// LIKELY for the bandages and the antitoxin, the same kind-1 path). Not
    /// for a carrier, whose hands the battery has (`process_quick_slots`
    /// 0x2D8DA0), nor in a grenade throw. The cover walk it owes begins at
    /// the next think ([`Self::heal_cover`]).
    /// Clears the tracked ADS start time when an outer movement stage (such as `Pace::Escape`) strips `key::AIM`.
    pub fn clear_aim(&mut self) {
        self.aim_since = None;
    }

    fn heal_press(&mut self, over: &mut Override, me: &PlaceView, now: u32) {
        let Some(wish) = self.heal_wish.take() else {
            return;
        };
        if me.carrying.is_some() || self.throw.is_some() || self.smoke_throw.is_some() {
            log::trace!(
                "reflex: heal_press held off (carrying={}, throw={}, smoke_throw={})",
                me.carrying.is_some(),
                self.throw.is_some(),
                self.smoke_throw.is_some()
            );
            return;
        }
        over.keys |= wish.key;
        self.heal_presses += 1;
        self.heal_walk = Some((wish, now));
    }

    /// The walk owed to a heal press: in a duel, hidden from the enemy it
    /// fights, within the item's delay of walking (the reflex's own cover
    /// search, [`Self::break_sight`]); not with a known enemy within the
    /// wish's `enemy_m`, not a carrier, not while it already hides, and
    /// gone if the think came too late to use the delay.
    #[allow(clippy::too_many_arguments)]
    fn heal_cover(
        &mut self,
        wish: HealWish,
        pressed_at: u32,
        me: &PlaceView,
        sit: &Situation,
        memory: &Memory,
        now: u32,
        c: &CombatTuning,
        rng: &mut Rng,
    ) {
        let enemy_m = memory
            .tracks()
            .iter()
            .map(|t| t.at.distance_xz(me.feet))
            .min_by(f32::total_cmp);
        let mut note = HealNote {
            at: now,
            why: HealWhy::Walked,
            enemy_m,
            cover_m: None,
        };
        let refused = if now > pressed_at + HEAL_WALK_LATE_MS {
            Some(HealWhy::Late)
        } else if me.carrying.is_some() {
            Some(HealWhy::Carrier)
        } else if self.throw.is_some() {
            Some(HealWhy::Throwing)
        } else if wish.reach_m < c.hide_m.0 {
            Some(HealWhy::ShortReach)
        } else if enemy_m.is_some_and(|m| m <= wish.enemy_m) {
            Some(HealWhy::EnemyNear)
        } else {
            None
        };
        if let Some(why) = refused {
            note.why = why;
            self.heal_note = Some(note);
            return;
        }
        let sought =
            self.break_sight(me, sit, memory, now, false, false, (c.hide_m.0, wish.reach_m), c, rng);
        note.why = match sought {
            Sought::Began => HealWhy::Walked,
            Sought::Hiding => HealWhy::Hiding,
            Sought::Pushing => HealWhy::Pushing,
            Sought::NotDuel => HealWhy::NotDuel,
            Sought::NoTactics => HealWhy::NoTactics,
            Sought::Declined => HealWhy::Carrier,
            Sought::NoEnemy => HealWhy::NoEnemy,
            Sought::NoSpot => HealWhy::NoSpot,
        };
        if let (Sought::Began, Cover::Hiding { at, .. }) = (sought, self.cover) {
            note.cover_m = Some(at.distance_xz(me.feet));
            self.heal_walks += 1;
            self.heal_walk_at = Some(now);
        }
        self.heal_note = Some(note);
    }

    /// The last heal press's walk note (the bench reads it; nothing decides by it).
    pub fn heal_note(&self) -> Option<HealNote> {
        self.heal_note
    }

    /// The rounds the client has put in by `now` ([`super::guns::Load::advance`]), under
    /// the keys of the last tick. A loop that ended before the magazine was
    /// full frees the weapon at its own time, not the whole load's.
    fn count_rounds(&mut self, now: u32) {
        let held = self.held_keys;
        let Some(end) = self.hands().held_mut().advance(now, held) else {
            return;
        };
        self.loop_end = Some(end);
        let gun = self.hands().held().gun;
        self.mod_counts.loop_end(gun, &end);
        if self.busy_why == gate::RELOAD && end.ready < self.busy_until {
            self.busy_until = end.ready.max(now);
            if let Some(note) = self.reload_note.as_mut() {
                note.until = self.busy_until;
            }
        }
    }

    /// A round-by-round reload's loop goes on to its finish clip at the first
    /// round-end with the sights or the trigger held and a round in the
    /// weapon (the shotgun sub-FSM's predicates 0x339EE0 and 0x339EA0). Four
    /// branches of [`Self::combat_tick`] ask for the sights (a threat's look, a
    /// target just lost, the partner's death spot, a seen target) and none
    /// let them go, so 38 % of the SPAS-12's reloads in the recordings loaded
    /// one round and none reached six. While the loop runs the sights are
    /// down, and their aim-in counts afresh from its end; the finish clip is
    /// long enough for it. With a target seen or a threat on, the sights go
    /// down on purpose from the middle of the span before the round-end that
    /// is to end the loop ([`CombatTuning::reload_rounds_in_view`],
    /// [`super::guns::Load::cut_from`]). A magazine's reload takes no key but a weapon
    /// switch, and is left alone.
    fn keep_loop_going(&mut self, over: &mut Override, _now: u32, _c: &CombatTuning) {
        if self.hands().held().loading() {
            over.keys &= !key::AIM;
            self.aim_since = None;
        }
    }

    /// [`Self::tick`] with the sights as the branches below ask for them.
    #[allow(clippy::too_many_arguments)]
    fn combat_tick(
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
        let c = &aim.combat;
        self.new_life(me);
        self.carrying = me.carrying.is_some();
        self.count_rounds(now);
        // Ticks skipped (getting unstuck has the keys) had the trigger up.
        if self
            .last_tick
            .is_none_or(|last| now.saturating_sub(last) > 100)
        {
            self.held_ms = 0;
        }
        self.tick_ms = self
            .last_tick
            .map_or(50, |last| now.saturating_sub(last).clamp(1, 100));
        self.last_tick = Some(now);
        self.held_for = None;
        self.gate_tick(now);
        // The aim-in counts from the first tick of an unbroken press of the
        // aim (the input reaches the game within `aim_in_margin_ms`).
        let aim_since = self.aim_since.take();
        let legs = self.legs(me.feet, now);
        let settle_s = mix(aim.settle_s, skill).max(0.05);
        // [A243] The gun's class takes its own factors on the aim's angles.
        let class = c.fire.class_of(self.hands().held().gun);
        let floor = aim.angle(aim.error_deg, skill, class).to_radians();
        // Play 20: a throw under way has the look and the hands.
        if let Some(throw) = self.throw
            && let Some(over) = self.throwing(throw, me, view, memory, now, c, settle_s, skill)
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
        if self.target.is_none()
            && memory
                .all_seen(now, view.clock)
                .iter()
                .any(|t| t.at().distance_xz(me.feet) <= ceiling_m)
        {
            self.choose(me, Some(view), None, None, memory, now, aim, skill, rng);
        } else if let Some(kept) = self
            .target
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
            .target
            .and_then(|target| self.seen_target(memory, target, now, view.clock));
        if seen.is_some() {
            self.last_seen = now;
        }
        let reload = self.reload(seen.is_some(), now, c);
        // A threat (a hit's shooter, a near shot from outside the view): a
        // moment's look, even from a target (`Self::threats`).
        if let Some(threat) = self.threat.filter(|t| now < t.until) {
            self.gates.bits |= gate::THREAT;
            self.gates.target = self.target;
            self.on_since = None;
            self.strafe = 0;
            self.strafe_until = 0;
            // No new shot; a one-round press under way is held to its end
            // (its round is counted). The aim held through the look
            // (`aim_carry`).
            let fire = self.trigger(false, fire_allowed, now, c, 0.0, rng);
            let mut keys = reload;
            if aim_since.is_some() {
                self.aim_since = aim_since;
                keys |= key::AIM;
            }
            return Override {
                look_at: Some(threat.at + Vec3::new(0.0, 1.4, 0.0)),
                fire,
                keys,
                legs,
                band_m: self.band,
                glance: !threat.hit || threat.bearing.is_some(),
                ..Override::default()
            };
        }
        let Some(track) = seen else {
            self.lapse = self
                .target
                .and_then(|target| view.place(target))
                .filter(|enemy| enemy.alive && enemy.present)
                .map(|enemy| Lapse {
                    band: super::polls::ping_band(enemy),
                    cut: self.held_ms > 0,
                });
            self.lose_target(now);
            match self.lost.filter(|(_, at)| now <= at + LOST_MS) {
                Some((who, _)) => {
                    self.gates.bits |= gate::LOST;
                    self.gates.target = Some(who);
                }
                None => self.gates.bits |= gate::NO_TARGET,
            }
            self.on_since = None;
            // The aim held while the target is lost a moment.
            let carry = aim_since.is_some()
                && self.lost.is_some_and(|(_, at)| now <= at + c.aim_carry_ms);
            if carry {
                self.aim_since = aim_since;
            }
            let reload = reload | if carry { key::AIM } else { 0 };
            self.strafe = 0;
            self.strafe_until = 0;
            // [reload in cover] On the way to the cover of a tactical reload: no look of its own and no aim key, so the walk
            // faces its way and may sprint (the weapon is not reloading yet).
            if matches!(self.reload_cover, ReloadCover::Going { .. })
                && matches!(self.cover, Cover::Hiding { arrived: None, .. })
                && legs.is_some_and(|legs| legs.why == LegsWhy::BreakSight)
            {
                self.held_ms = 0;
                self.ran_for_cover();
                self.aim_since = None;
                return Override { keys: reload & !key::AIM, legs, ..Override::default() };
            }
            if let Some(over) = self.fire_through((me, view), now, fire_allowed, (aim, skill), (legs, reload, carry), rng) {
                return over;
            }
            if let Some(over) = self.suppress_edge((me, view), now, fire_allowed, (aim, aim_since, legs, reload), rng) {
                return over;
            }
            self.held_ms = 0;
            // [fix-move, owner-16 rows 1-3] A riser, a sprint climb or a route jump close ahead: no look of its own and no aim key,
            // so the walk faces its way and may sprint (an aimed walk never sprints, `Motor::walk_aiming`, and the client refuses
            // the sprint while the sights are up or coming down, `can_sprint` 0x2E3A10). A human lowers the sights to run up a ledge.
            if let Some(why) = self.sights_yield {
                sights_up_counts::yielded(why);
                self.aim_since = None;
                return Override { keys: reload & !key::AIM, legs, ..Override::default() };
            }
            // Play 21: the partner's death spot within `trade_m`, weapon
            // up, unless a shot was heard lately (play 6 first: the killer
            // is there, not at the body); else play 6.
            let shot = self.sound.is_some_and(|(_, until)| now < until);
            if let Some((at, _)) = self
                .trade
                .filter(|(at, until)| now < *until && !shot && at.distance_xz(me.feet) <= c.trade_m)
            {
                self.aim_since = Some(aim_since.unwrap_or(now));
                return Override {
                    look_at: Some(at + Vec3::new(0.0, 1.3, 0.0)),
                    keys: key::AIM | reload,
                    legs,
                    ..Override::default()
                };
            }
            return match self.sound {
                Some((at, until)) if now < until => Override {
                    look_at: Some(at + Vec3::new(0.0, 1.4, 0.0)),
                    keys: reload,
                    legs,
                    glance: true,
                    ..Override::default()
                },
                _ => match self.glance.filter(|(_, until)| now < *until) {
                    // A callout's place: a glance.
                    Some((at, _)) => Override {
                        look_at: Some(at + Vec3::new(0.0, 1.4, 0.0)),
                        keys: reload,
                        legs,
                        glance: true,
                        ..Override::default()
                    },
                    None => match self
                        .sights_up_pick
                        .filter(|pick| me.carrying.is_none() && now <= pick.until)
                    {
                        // [A393, fix-move] The enemy heard or told of, at the last corner: walked aimed at his bearing.
                        Some(SightsUp { at, sensed, from, .. }) => {
                            sights_up_counts::aimed(from);
                            if self.sights_up_last.is_none_or(|last| now > last.saturating_add(1_000)) {
                                self.debug_notes.push(format!(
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
                            self.sights_up_last = Some(now);
                            self.aim_since = Some(aim_since.unwrap_or(now));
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
                            look_at: self.sight.pre_aim(now),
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
        let aimed = self.sight.aim(track.who(), body, point, known);
        let continuing = self
            .last_fire
            .is_some_and(|(who, at)| who == track.who() && now <= at + SPRAY_FIRING_MS);
        let aimed = aimed.sprayed(continuing);
        // A spray begun or ended: one note each.
        let spraying = matches!(aimed, super::aimpoint::Aim::Spray(_));
        if spraying != self.spraying {
            let what = if spraying { "begins" } else { "ends" };
            self.smoke_notes
                .push(format!("spray at player {}'s last seen point {what}", track.who()));
            self.spraying = spraying;
        }
        // Where he will be at the tick decided: only a body seen.
        let led = body.filter(|_| aimed.sees_body());
        let point = led.map_or(aimed.point(), |body| aimed.point() + lead(body, now, c.lead_most_ms));
        // The error settles from its start toward the skill's, never to 0,
        // and wanders slowly about him as a player's tracking does.
        let t = now.saturating_sub(self.since) as f32 / 1000.0;
        let fade = (-t / settle_s).exp();
        let settle = aim_settle::settles(self.hands().held().gun.optic);
        let wander_deg = aim_settle::wander_deg(
            settle,
            aim.angle(aim.wander_deg, skill, class),
            aim.angle(aim.settled_wander_deg, skill, class),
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
            (self.error.0 * fade + self.wander.0 + floor * (rng.unit() - 0.5)) * zoom,
            (self.error.1 * fade + self.wander.1 + floor * 0.5 * (rng.unit() - 0.5)) * zoom,
        );
        // [A241] The aim sway taken back, only where the client sways: left by the share of it its hand takes
        // back of the kick. Uses `aim_from(since, c)` like the zoom factor above so pre-aim/re-acquire offsets match.
        let sway_deg = match aim_since {
            Some(since)
                if self.client_sway == super::recoil::ClientSway::Live && super::recoil::sways(gun) =>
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
        let error = (error.0 + sway_deg.to_radians(), error.1);
        // What a player knows of his own hand: the error to expect, not this tick's draw (`aim_settle`).
        let expected_deg = aim_settle::error_rms_deg(aim.angle(aim.error_deg, skill, class), fade, wander_deg, zoom);
        // [recoil] The kick's rise of the view this tick, taken back by the
        // turn (any weapon); what is not taken back lifts the view and the
        // shot with it. The share taken back grows with the skill.
        let pull = -mix((c.recoil_pull_low, c.recoil_pull), skill) * self.kick_step;
        // The kick is in the game's pitch unit; the aim below reckons in elevations (`pitch.rs`).
        let lift = Pitch::of_elevation(me.pitch).rise(self.kick_step + pull);
        let off = off_by(me, point, error);
        // Play 19: spot him once he is in the crosshair, the cooldown kept.
        let mut keys = reload;
        if self.spot_pending == Some(track.who())
            && off <= c.spot_within_deg.to_radians()
            && self
                .last_spot
                .is_none_or(|last| now >= last + c.spot_cooldown_ms)
        {
            keys |= key::SPOT;
            self.last_spot = Some(now);
            self.spotted.retain(|(who, _)| *who != track.who());
            self.spotted.push((track.who(), now));
            self.spot_pending = None;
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
        let hip_fits = hip_cone_fits(me, gun, self.strafe_fire, distance, c);
        let ads = !running && (bolt || distance >= c.ads_near_m || self.ads_near || !hip_fits);
        self.aim_since = ads.then(|| aim_since.unwrap_or(now));
        let aimed_in = self
            .aim_since
            .is_some_and(|since| now >= self.aim_from(since, c) + gun.aim_ms + c.aim_in_margin_ms);
        // Hit lately: whoever shot it is answered out to the ceiling.
        let range_m = self.shoot_range_m(now, aim);
        // [friends] A teammate in the line of fire: no shot, a step aside.
        // Ignore teammates behind a solid wall via a lazy 1-ray visibility check.
        let lines = Self::fire_lines(me, view, (point, error, lift), now, &aim.friends);
        let friend = super::friends::blocking_with(
            me,
            view,
            &lines.0,
            distance,
            aim.friends.spread(gun, super::friends::Sights::of(aimed_in, me.keys, self.strafe_fire)),
            lines.1,
            &aim.friends,
            |from, to| self.sight.line_clear(from, to),
        );
        self.held_for = friend.map(|f| super::friends::Held {
            who: f.who,
            ready: fire_allowed
                && within
                && self.hands().held().rounds > 0
                && distance <= range_m
                && (aimed_in || hip_fits),
            running,
        });
        // The shot waits for the aim to settle ([`aim_settle`]): a burst under way is held to its end, the first shot of one, and every shot of
        // another weapon, waits.
        let settling = now >= self.burst_until
            && aim_settle::waits(
                settle,
                expected_deg,
                distance,
                c.body_half_m,
                mix((c.settle_k_low, c.settle_k), skill) * aim.class_factor(skill, class),
                now.saturating_sub(self.since),
                c.settle_max_wait_ms,
            );
        // [measure] Each gate that fails ([`gate`]); the play's word and the
        // jump hold are the bot's ([`Self::outer_gates`]).
        let mut failed = 0;
        for (fails, bit) in [
            (!within, gate::WITHIN),
            (
                now < self.first_shot_at,
                if self.reacquired { gate::REACTION_AGAIN } else { gate::REACTION },
            ),
            (now < self.busy_until, self.busy_why),
            (self.hands().held().rounds == 0, gate::ROUNDS),
            (distance > range_m, gate::RANGE),
            (!(aimed_in || hip_fits) && running, gate::RUNNING),
            (
                !(aimed_in || hip_fits) && !running,
                if self.aimed_target == Some(track.who()) {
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
            self.aimed_target = Some(track.who());
        }
        let open = fire_allowed && failed == 0;
        // The shot leaves along the view (kick and all): the wall test is on
        // the view now and the one it turns to, each with the kick's lift
        // not taken back. Tested only when the rest let the shot go, unless
        // the gate tally wants every gate.
        let blocked = if open || self.gate_tally {
            self.shot_blocked(me, &aimed, error, lift)
        } else {
            None
        };
        let burst = matches!(gun.handling, Handling::Burst(_));
        // [D8] A burst's trigger already held is not let go on the bot's own ray while a part of the target shows.
        let stops = ray_stops(blocked, burst && now < self.burst_until && self.held_ms > 0, &aimed);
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
        } else if burst && now < self.burst_until && self.held_ms > 0 {
            failed |= gate::CUT;
        }
        let fire = self.trigger(wants, fire_allowed, now, c, distance, rng);
        if wants && !fire {
            failed |= gate::TRIGGER;
        }
        if fire {
            self.last_fire = Some((track.who(), now));
            self.burst_fired(now, me.place, (track.who(), distance, "seen", spraying), c.fire.class_of(gun));
            self.fire_aim = Some(FireAim {
                at: now,
                distance,
                off_deg: off.to_degrees(),
                within_deg,
                error_deg: drawn.0.abs().max(drawn.1.abs()).to_degrees(),
            });
            if sway_deg > 0.0 {
                self.sway_taken.0 += 1;
                self.sway_taken.1 += sway_deg;
            }
            #[cfg(test)]
            if spraying {
                super::smoke::tally::add(me.team, super::smoke::tally::Event::Spray);
                super::smoke::tally::sprayed(me.place, now);
            }
        }
        self.gates.bits |= failed;
        self.gates.target = Some(track.who());
        if self.tracing {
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
        if self.tracing
            && (fire || self.held_for.is_some_and(|h| h.ready))
            && now >= self.friend_noted + FRIEND_NOTE_MS
        {
            self.note_friend(
                me,
                view,
                &lines,
                (track.who(), distance),
                (gun, super::friends::Sights::of(aimed_in, me.keys, self.strafe_fire)),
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
        let mut anti_preaim = self.anti_preaim_until.is_some_and(|until| now < until)
            && !bolt
            && self.reload_under_way(now).is_none();
        let stood_up = (self.crouch_fire || anti_preaim) && me.crouched() && !aimed.sees_body();
        if stood_up {
            log::trace!(
                "reflex: clearing crouch_fire/anti_preaim for target {} (crouched eye lost body sight)",
                track.who()
            );
            self.crouch_fire = false;
            self.anti_preaim_until = None;
            anti_preaim = false;
        }
        if ads {
            keys |= key::AIM;
        }
        if (self.crouch_fire || anti_preaim) && !running {
            keys |= key::CROUCH;
        }
        let mut strafe = 0;
        // A bolt action stands still for its aimed shot, and any gun with the view on him stands still while the shot waits for the aim to settle.
        let aiming_the_shot = (bolt && (fire || now + c.fire.bolt_still_ms >= self.next_press)) || (settling && within);
        if !self.strafe_fire || aiming_the_shot {
            self.strafe = 0;
        } else if legs.is_none() || !running {
            strafe = self.side_step(now, c, rng);
        }
        if let Some(friend) = friend.filter(|_| !running) {
            strafe = friend.away;
        }
        let strafe_away = friend.is_some_and(|friend| !running && friend.away != 0);
        if aimed_in {
            let can_step = legs.is_none() || !running;
            let st = &mut self.strafe_stats;
            st.ticks += 1;
            if friend.is_some() && !running {
                st.friend_away += 1;
            } else if !self.strafe_fire {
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
            band_m: self.band,
            strafe,
            strafe_away,
            glance: false,
            track: body
                .filter(|_| aimed.sees_body())
                .map(|body| bearing_rate(me, point, body.velocity)),
            heard_aim: None,
        }
    }

    /// Whether the trigger is to be pressed for a shot that may go: an automatic weapon in bursts (a burst begun is held to its
    /// end; a new one after its pause), any other weapon at every cycle of its own. False: in the pause between two bursts.
    fn shot_wanted(&mut self, gun: &Gun, now: u32, distance: f32, (aim, skill): (&AimTuning, f32), rng: &mut Rng) -> bool {
        let c = &aim.combat;
        match gun.handling {
            Handling::Burst(_) if now < self.burst_until => true,
            // [range-fire] A burst as long as the live humans hold this class at this distance, by the skill (a tap when it is
            // one cycle or less); with the switch off, as the best players hold it (a tap, more often far).
            Handling::Burst(class) if now >= self.pause_until => {
                let class = c.fire.auto_class(gun, class);
                let (c_i, band) = (usize::from(class == AutoClass::Rifle), BurstStats::band(distance));
                let pull = mix((c.recoil_pull_low, c.recoil_pull), skill);
                // Only the classes routes' data has (an SMG, a rifle); a machine gun, an automatic pistol or shotgun keeps the rows.
                let has_data = matches!(c.fire.class_of(gun), WeaponClass::Smg | WeaponClass::Rifle);
                let hold = if has_data {
                    let human = &c.fire.burst_human;
                    let u = rng.unit();
                    let drawn = human.held_ms(class, distance, skill, u);
                    let cycle_ms = 60_000.0 / gun.rpm.max(1) as f32;
                    let tap = drawn <= cycle_ms;
                    // A tap holds its drawn length too (one cycle or less: one round, the humans' 50 ms tick), not the rows'
                    // `tap_ms`, which at 650 rpm is up to two.
                    let hold = drawn.round().max(1.0) as u32;
                    self.burst_stats.human[c_i][band] += 1;
                    self.burst_stats.taps[c_i][band] += u32::from(tap);
                    self.burst_stats.planned_ms[c_i][band] += u64::from(hold);
                    self.burst_note = Some(serde_json::json!({
                        "t": now, "burst": "human", "class": if c_i == 1 { "rifle" } else { "smg" },
                        "distance": (distance * 10.0).round() / 10.0, "band": band, "skill": (skill * 1000.0).round() / 1000.0,
                        "u": (u * 1000.0).round() / 1000.0, "drawn_ms": drawn.round(), "cycle_ms": cycle_ms.round(),
                        "tap": tap, "hold_ms": hold, "pull": (pull * 1000.0).round() / 1000.0,
                    }));
                    hold
                } else {
                    let hold = c.fire.burst_ms(class, distance, aim.burst_ms, rng);
                    self.burst_stats.rows[c_i][band] += 1;
                    self.burst_note = Some(serde_json::json!({
                        "t": now, "burst": "rows", "class": if c_i == 1 { "rifle" } else { "smg" },
                        "why": "no_human_data", "gun_class": format!("{:?}", c.fire.class_of(gun)),
                        "distance": (distance * 10.0).round() / 10.0, "band": band, "hold_ms": hold,
                        "pull": (pull * 1000.0).round() / 1000.0,
                    }));
                    hold
                };
                self.burst_stats.pull_milli += (pull * 1000.0).round() as u64;
                self.burst_stats.bursts += 1;
                self.close_burst();
                self.burst_open = Some(OpenBurst { class: c_i, band, first: now, last: None });
                self.burst_until = now + hold;
                let pause = c
                    .fire
                    .pause_ms(class, distance, rng)
                    .unwrap_or_else(|| rng.range(aim.pause_ms.0 as f32, aim.pause_ms.1 as f32) as u32);
                self.pause_until = self.burst_until + pause;
                true
            }
            Handling::Burst(_) => false,
            _ => true,
        }
    }

    /// Fire through cover (P4b), with the target lost: a bot that was firing at an enemy goes on, for
    /// [`CombatTuning::fire_through_ms`] after the last part of him it saw, at the place that part was, while the line there
    /// keeps [`CombatTuning::fire_through_share`] of a bullet's damage by the game's rule (the pierce of the bot's cover
    /// tests), no mate stands in it and the burst before was [`CombatTuning::fire_through_gap_ms`] ago. Fire already going
    /// only: the last shot at him is within the same time, and an automatic weapon's burst under way is held to its end, no
    /// new one (it would start a pause that delays the next real shot). Nothing else is read of the hidden enemy: his place is the one
    /// the bot saw, not where he is.
    fn fire_through(
        &mut self,
        (me, view): (&PlaceView, &MatchView),
        now: u32,
        fire_allowed: bool,
        (aim, skill): (&AimTuning, f32),
        (legs, reload, carry): (Option<Legs>, u32, bool),
        rng: &mut Rng,
    ) -> Option<Override> {
        let c = &aim.combat;
        if now < self.busy_until || (reload & !key::AIM) != 0 {
            log::trace!(
                "reflex: fire_through skipped while busy/reloading (now={now}, busy_until={}, reload_keys={:#x})",
                self.busy_until,
                reload & !key::AIM
            );
            return None;
        }
        if self.smoke_lost {
            log::trace!("reflex: fire_through skipped while target lost to smoke");
            return None;
        }
        let rule = self.cover_rule.filter(|_| fire_allowed && c.fire_through_ms > 0 && !self.dry())?;
        let (who, body, _) = self.sight.last_place(now, c.fire_through_ms)?;
        // Low, at his belly standing (a crouched head): the place a body that ducked behind a crate is, which the part he showed
        // last, over the crate, is not.
        let at = super::aimpoint::Part::Belly.point_at(super::aimpoint::BodyAt { crouched: false, ..body }, me.eye());
        if view.smoke.veil(view.clock, &self.smoke_tuning).hides(me.eye(), at) {
            log::trace!("reflex: fire_through skipped — live smoke veil hides target");
            return None;
        }
        // Fire already going at him.
        self.last_fire.filter(|&(shot_who, shot_at)| shot_who == who && now <= shot_at + c.fire_through_ms)?;
        // He is hidden: one that is seen is the seen branch's.
        let gun = self.hands().held().gun;
        let distance = at.distance_xz(me.feet);
        let ceiling_m = self.target_ceiling_m(aim);
        if distance > c.fire_range_m(gun, ceiling_m) || self.hands().held().rounds == 0 {
            return None;
        }
        // Use the held weapon+ammo's actual pierce (falling back to rule.pierce for synthetic test guns)
        // and refuse armored cover for buckshot (pierce <= 0.05) so shotguns do not waste shells on cover.
        let weapon_pierce = weapon_pierce_of(gun.item);
        let buckshot = match weapon_pierce {
            Some(p) => p <= FIRE_THROUGH_MIN_PIERCE,
            None => c.fire.class_of(gun) == WeaponClass::Shotgun,
        };
        if buckshot {
            log::trace!("reflex: fire_through refused for low-pierce/buckshot gun {}", gun.item);
            self.through_stats.refused_share += 1;
            return None;
        }
        let rule = super::tuning::CoverRule {
            pierce: weapon_pierce
                .and_then(mapdata::Pierce::new)
                .unwrap_or(rule.pierce),
            ..rule
        };
        // The view is on the place and the sights as they were for fire already going.
        let off = off_by(me, at, (0.0, 0.0));
        let aimed_in = self.aim_since.is_some_and(|since| now >= self.aim_from(since, c) + gun.aim_ms + c.aim_in_margin_ms);
        if off > aim.fire_within_deg.to_radians() || !(aimed_in || hip_cone_fits(me, gun, self.strafe_fire, distance, c)) {
            return None;
        }
        let keys = reload | if carry { key::AIM } else { 0 };
        let lines = Self::fire_lines(me, view, (at, (0.0, 0.0), 0.0), now, &aim.friends);
        let friend = super::friends::blocking_with(
            me,
            view,
            &lines.0,
            distance,
            aim.friends.spread(gun, super::friends::Sights::of(aimed_in, me.keys, self.strafe_fire)),
            lines.1,
            &aim.friends,
            |from, to| self.sight.line_clear(from, to),
        );
        let share = self.sight.damage_share(me.eye(), at, rule, c.fire_through_share)?;
        if share < c.fire_through_share {
            self.through_stats.refused_share += 1;
            return None;
        }
        if friend.is_some() {
            self.through_stats.refused_friend += 1;
            return None;
        }
        // One burst a gap (any other weapon: one shot): a burst under way goes to its end, a new one waits.
        let burst_gun = matches!(gun.handling, Handling::Burst(_));
        let gap_over = self.through_at.is_none_or(|began| now >= began + c.fire_through_gap_ms);
        if !(burst_gun && now < self.burst_until) && !gap_over {
            self.through_stats.refused_gap += 1;
            return None;
        }
        // A burst of an automatic weapon begun here leaves the pause after it as it was: the pause belongs to fire at a target
        // seen, and would delay the next real shot (the first bench, -2.9 % shots at a target).
        let (began_burst, pause_before) = (burst_gun && self.burst_until <= now, self.pause_until);
        if !self.shot_wanted(gun, now, distance, (aim, skill), rng) {
            return None;
        }
        if began_burst {
            self.pause_until = pause_before;
        }
        let fire = self.trigger(true, fire_allowed, now, c, distance, rng);
        if !fire {
            return None;
        }
        if gap_over {
            self.through_at = Some(now);
            self.through_stats.bursts += 1;
        }
        self.through_stats.ticks += 1;
        self.last_fire = Some((who, now));
        self.burst_fired(now, me.place, (who, distance, "through", false), c.fire.class_of(gun));
        Some(Override {
            look_at: Some(at),
            fire,
            keys,
            legs,
            band_m: self.band,
            ..Override::default()
        })
    }

    /// True "Fix & Flank" Pinner suppression (`0` extra raycasts): while `pinning_target` matches
    /// the cached `last_seen_edge` within `3_500 ms` and `last_fire` within `4_000 ms`, fires at
    /// most 2 short bursts (`150..=250 ms` on, `900..=1_150 ms` apart) while holding `key::AIM`
    /// onto that exact cached peek edge. Guarded by ammo reserve, `Veil::hides` (0 rays), and
    /// `friends::blocking` (0 rays).
    #[allow(clippy::too_many_arguments)]
    fn suppress_edge(
        &mut self,
        (me, view): (&PlaceView, &MatchView),
        now: u32,
        fire_allowed: bool,
        (aim, aim_since, legs, reload): (&AimTuning, Option<u32>, Option<Legs>, u32),
        rng: &mut Rng,
    ) -> Option<Override> {
        const SEEN_WINDOW_MS: u32 = 3_500;
        const FIRE_WINDOW_MS: u32 = 4_000;
        const MAX_BURSTS: u8 = 2;

        if now < self.busy_until
            || (reload & !key::AIM) != 0
            || !fire_allowed
            || self.dry()
            || self.smoke_lost
        {
            return None;
        }
        let who = self.tempo.pinning_target?;
        let (seen_who, edge, seen_at) = self.sight.last_seen_edge(now, SEEN_WINDOW_MS)?;
        if seen_who != who {
            return None;
        }
        self.last_fire
            .filter(|&(shot_who, shot_at)| shot_who == who && now.saturating_sub(shot_at) <= FIRE_WINDOW_MS)?;

        let c = &aim.combat;
        let held = *self.hands().held();
        let gun = held.gun;
        let class = c.fire.class_of(gun);
        if !matches!(class, WeaponClass::Rifle | WeaponClass::Smg | WeaponClass::MachineGun)
            || matches!(gun.handling, Handling::Bolt | Handling::Barrels)
        {
            return None;
        }
        if held.rounds <= (gun.magazine / 3).max(4) {
            return None;
        }
        let distance = edge.distance_xz(me.feet);
        let ceiling_m = self.target_ceiling_m(aim);
        if distance > c.fire_range_m(gun, ceiling_m) {
            return None;
        }
        if view.smoke.veil(view.clock, &self.smoke_tuning).hides(me.eye(), edge) {
            return None;
        }

        let effective_aim_since = aim_since.unwrap_or(now);
        let aimed_in = now >= self.aim_from(effective_aim_since, c) + gun.aim_ms + c.aim_in_margin_ms;
        let lines = Self::fire_lines(me, view, (edge, (0.0, 0.0), 0.0), now, &aim.friends);
        if super::friends::blocking(
            me,
            view,
            &lines.0,
            distance,
            aim.friends.spread(gun, super::friends::Sights::of(aimed_in, me.keys, self.strafe_fire)),
            lines.1,
            &aim.friends,
        )
        .is_some()
        {
            return None;
        }

        if self.suppress_episode != Some((who, seen_at)) {
            self.suppress_episode = Some((who, seen_at));
            self.suppress_bursts = 0;
            self.suppress_burst = None;
            self.suppress_next_at = now;
        }
        if self.suppress_burst.is_some_and(|(_, end)| now >= end) {
            self.suppress_burst = None;
        }
        if self.suppress_burst.is_none() && (self.suppress_bursts >= MAX_BURSTS || now < self.suppress_next_at) {
            return None;
        }

        self.aim_since = Some(effective_aim_since);
        let on_edge = off_by(me, edge, (0.0, 0.0)) <= aim.fire_within_deg.to_radians();
        let mut fire = false;
        if on_edge {
            if self.suppress_burst.is_none() {
                let dur = 150 + (((me.place as u32).wrapping_mul(73) ^ seen_at ^ u32::from(self.suppress_bursts)) % 101);
                let gap = 900 + (((me.place as u32).wrapping_mul(131) ^ seen_at) % 251);
                self.suppress_burst = Some((now, now.saturating_add(dur)));
                self.suppress_bursts += 1;
                self.suppress_next_at = now.saturating_add(gap);
            }
            if self.suppress_burst.is_some_and(|(_, end)| now < end) {
                let pause_before = self.pause_until;
                fire = self.trigger(true, fire_allowed, now, c, distance, rng);
                self.pause_until = pause_before;
                if fire {
                    self.burst_fired(now, me.place, (who, distance, "suppress", false), class);
                }
            }
        }
        Some(Override {
            look_at: Some(edge),
            fire,
            keys: reload | key::AIM,
            legs,
            band_m: self.band,
            ..Override::default()
        })
    }

    /// [aimpoint] [`super::aimpoint::Sight::blocked`] with the view (and
    /// the view it turns to) `lift` higher: what keeps the shot from going
    /// clear, if anything.
    fn shot_blocked(
        &self,
        me: &PlaceView,
        aimed: &super::aimpoint::Aim,
        error: (f32, f32),
        lift: f32,
    ) -> Option<super::aimpoint::Blocked> {
        if lift == 0.0 {
            return self.sight.blocked(me, aimed, error);
        }
        let (lowest, highest) = Pitch::limits();
        let lifted = PlaceView {
            pitch: (me.pitch + lift).clamp(lowest, highest),
            ..me.clone()
        };
        self.sight
            .blocked(&lifted, aimed, (error.0, error.1 + lift))
    }

    /// [measure] With `tracing`, a gate note per target at most every
    /// [`GATE_NOTE_MS`]: when the view has been on a seen target (within
    /// its `within_deg` + [`GATE_NOTE_SLACK_DEG`]) for
    /// [`GATE_NOTE_AFTER_MS`] with no shot, or when a gate cut a burst
    /// short. It has every gate's value, not only the first that failed.
    #[allow(clippy::too_many_arguments)]
    fn note_gates(
        &mut self,
        me: &PlaceView,
        (target, distance, off, within_deg): (Place, f32, f32, f32),
        (aimed_in, hip_fits, running, ads, range_m): (bool, bool, bool, bool, f32),
        (aimed, error, lift, blocked): (&super::aimpoint::Aim, (f32, f32), f32, Option<super::aimpoint::Blocked>),
        fired: bool,
        now: u32,
        aim: &AimTuning,
    ) {
        let near = off <= (within_deg + GATE_NOTE_SLACK_DEG).to_radians();
        if fired || !near {
            self.on_since = None;
        } else if self.on_since.is_none_or(|(who, _)| who != target) {
            self.on_since = Some((target, now));
        }
        let bits = self.gates.bits;
        let held = self
            .on_since
            .is_some_and(|(_, since)| now >= since + GATE_NOTE_AFTER_MS);
        let due = self
            .gate_noted
            .is_none_or(|(who, at)| who != target || now >= at + GATE_NOTE_MS);
        if !(due && (held || bits & gate::CUT != 0)) {
            return;
        }
        self.gate_noted = Some((target, now));
        let c = &aim.combat;
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let gun = self.hands().held().gun;
        let rounds = self.hands().held().rounds;
        let (ray, ray_m) = match blocked {
            None => (None, None),
            Some(super::aimpoint::Blocked::Hidden) => (Some("hidden"), None),
            Some(super::aimpoint::Blocked::View(m)) => (Some("view"), Some(round(m))),
            Some(super::aimpoint::Blocked::Aim(m)) => (Some("aim"), Some(round(m))),
        };
        self.gate_note = Some(serde_json::json!({
            "t": now, "bot": me.place, "gates": gate::names(bits),
            "why": if bits & gate::CUT != 0 { "cut" } else { "no_shot" },
            "target": target, "distance": round(distance), "range_m": range_m,
            "off_deg": round(off.to_degrees()), "within_deg": round(within_deg),
            "on_ms": self.on_since.map(|(_, since)| now - since),
            "first_shot_in": self.first_shot_at as i64 - now as i64,
            "busy_in": self.busy_until as i64 - now as i64,
            "busy": gate::names(self.busy_why),
            "rounds": rounds,
            "ads": ads, "running": running,
            "aim_ms": self.aim_since.map(|since| now - since),
            "aim_needs_ms": gun.aim_ms + c.aim_in_margin_ms, "aimed_in": aimed_in,
            "hip_fits": hip_fits,
            "pause_in": self.pause_until as i64 - now as i64,
            "burst_in": self.burst_until as i64 - now as i64,
            "friend": self.held_for.map(|h| h.who),
            "shows": aimed.may_fire(), "spray": matches!(aimed, super::aimpoint::Aim::Spray(_)), "looked_ms": self.sight.looked_ms(now),
            "ray": ray, "ray_m": ray_m, "lift": round(lift),
            "error": [round(error.0), round(error.1)],
        }));
    }

    /// [friends] The lines a shot may take (the view now and the view it
    /// turns to, `point` with `error`, each `lift` higher as
    /// [`Self::clear_shot`]'s), and how far ahead of the view's clock
    /// teammates are led for the tick decided, `now`, seconds
    /// ([`super::friends::FriendlyFireTuning::lead`]). `me` and `point` are
    /// what the gun is pointed with: the eye led to the tick
    /// (`CombatTuning::lead_own`) and the aim point led along the target
    /// (`lead_target`), not his body.
    fn fire_lines(
        me: &PlaceView,
        view: &MatchView,
        (point, error, lift): (Vec3, (f32, f32), f32),
        now: u32,
        t: &super::friends::FriendlyFireTuning,
    ) -> ([Vec3; 2], f32) {
        use super::friends::along;
        let to = point - me.eye();
        let (lowest, highest) = Pitch::limits();
        let dirs = [
            along(me.yaw, (me.pitch + lift).clamp(lowest, highest)),
            along(
                yaw_of([to.x, to.z]) + error.0,
                to.y.atan2(to.x.hypot(to.z)) + error.1 + lift,
            ),
        ];
        // At most the encoder's lead past the clock's tick.
        let most = (super::encode::LEAD_TICKS + 1) * survarium::v026g::match_msgs::TICK_MS;
        let ahead_s = (now.saturating_sub(view.clock).min(most) + t.lead_extra_ms) as f32 / 1000.0;
        (dirs, ahead_s)
    }

    /// [friends] The trace line of a shot `fired` or held at `target` (and
    /// its distance), with the teammate nearest to blocking it as the bot
    /// had him, if he was within [`FRIEND_NOTE_ROOM_M`]: where the bot had
    /// itself and him, how near the line and its margin, how old his
    /// world was.
    #[allow(clippy::too_many_arguments)]
    fn note_friend(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        (dirs, ahead_s): &([Vec3; 2], f32),
        (target, distance): (Place, f32),
        (gun, sights): (&Gun, super::friends::Sights),
        fired: bool,
        now: u32,
        t: &super::friends::FriendlyFireTuning,
    ) {
        let Some(near) =
            super::friends::closest(me, view, dirs, distance, t.spread(gun, sights), *ahead_s, t)
                .filter(|near| near.room() <= FRIEND_NOTE_ROOM_M)
        else {
            return;
        };
        let him = view.place(near.who);
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let at = |v: Vec3| [round(v.x), round(v.y), round(v.z)];
        self.friend_noted = now;
        self.friend_note = Some(serde_json::json!({
            "t": now, "bot": me.place, "friend": if fired { "fired" } else { "held" },
            "clock": view.clock, "target": target, "distance": round(distance),
            "pos": at(me.feet), "yaw": round(me.yaw), "pitch": round(me.pitch),
            "keys": me.keys, "lines": [at(dirs[0]), at(dirs[1])],
            "mate": near.who, "mate_pos": at(near.feet), "mate_bot": him.map(|h| h.bot),
            "mate_velocity": him.map(|h| [round(h.velocity[0]), round(h.velocity[1])]),
            "mate_keys": him.map(|h| h.keys), "mate_seen_at": him.map(|h| h.seen_at),
            "along": round(near.s), "gap": near.gap.map(round), "margin": round(near.margin),
            "touch": near.touch, "held_for": self.held_for.map(|h| h.who),
        }));
    }

    /// The aim's wander, one tick on: a mean-reverting walk whose spread is
    /// `spread_deg` (the skill's `wander_deg`, settled with the time on target
    /// when [`Settle`] says; the pitch's half) and which comes back in about
    /// `wander_s`.
    fn wander_step(&mut self, aim: &AimTuning, spread_deg: f32, rng: &mut Rng) {
        let spread = spread_deg.max(0.0).to_radians();
        let a = (self.tick_ms as f32 / 1000.0 / aim.wander_s.max(0.01)).min(1.0);
        // Uniform shocks (a spread of 1/sqrt(12)) scaled to keep the walk's
        // spread at `spread`.
        let shock = spread * (2.0 * a - a * a).sqrt() * 12f32.sqrt();
        self.wander.0 += -self.wander.0 * a + shock * (rng.unit() - 0.5);
        self.wander.1 += -self.wander.1 * a + 0.5 * shock * (rng.unit() - 0.5);
    }
}

/// [D8] What of `blocked` stops this tick's shot. The client fires whatever lies along the view (`fire_pred` 0x2E3CB0: the
/// weapon usable, no jump, FIRE, a round; no ray, `docs/notes/weapon_fire.md`): the ray tests are the bot's own. Before a burst
/// they stand: the first shot waits for its view and its aim to be clear. A burst's trigger already `holding` is held to the
/// burst's end, as the live humans' bursts are drawn (`burst_human`), while the sight test shows a part of the target
/// ([`super::aimpoint::Aim::Shows`]): its view's or its aim's ray to the aim point meeting an edge then does not let it go
/// (it did in 62 % of the cuts, the diagnostic bench's D8, a cut burst firing a median 2 of its 11 planned shots). Nothing of the
/// target in sight ([`super::aimpoint::Blocked::Hidden`], or a spray's point) still stops it.
fn ray_stops(
    blocked: Option<super::aimpoint::Blocked>,
    holding: bool,
    aimed: &super::aimpoint::Aim,
) -> Option<super::aimpoint::Blocked> {
    use super::aimpoint::Blocked;
    match blocked {
        Some(ray @ (Blocked::View(_) | Blocked::Aim(_))) if holding && aimed.sees_body() => {
            burst_rays::held(ray);
            None
        }
        other => other,
    }
}

/// [D8] The ticks a burst under way was held through a closed ray with a part of its target in sight ([`ray_stops`]).
pub mod burst_rays {
    use std::sync::atomic::{AtomicU64, Ordering};

    static HELD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn held(ray: super::super::aimpoint::Blocked) {
        let i = usize::from(matches!(ray, super::super::aimpoint::Blocked::Aim(_)));
        HELD[i].fetch_add(1, Ordering::Relaxed);
    }

    /// Held ticks [view ray, aim ray].
    pub fn counts() -> [u64; 2] {
        HELD.each_ref().map(|a| a.load(Ordering::Relaxed))
    }
}

/// [measure] The gate of what kept a shot from going clear.
fn blocked_gate(blocked: super::aimpoint::Blocked) -> u32 {
    match blocked {
        super::aimpoint::Blocked::Hidden => gate::HIDDEN,
        super::aimpoint::Blocked::View(_) => gate::VIEW_RAY,
        super::aimpoint::Blocked::Aim(_) => gate::AIM_RAY,
    }
}

/// How far `body` goes along its speed from the time the view has it for
/// ([`PlaceView::known_at`]) to the tick `now`, at most `most_ms` (and back
/// at most two ticks, for a bot decided past `now`).
fn lead(body: &PlaceView, now: u32, most_ms: u32) -> Vec3 {
    let back = (super::encode::LEAD_TICKS * survarium::v026g::match_msgs::TICK_MS) as i64;
    let ms = (i64::from(now) - i64::from(body.known_at)).clamp(-back, i64::from(most_ms));
    let s = ms as f32 / 1000.0;
    Vec3::new(body.velocity[0] * s, 0.0, body.velocity[1] * s)
}

/// The turn rate, yaw and pitch, radians a second, of the line from
/// `me`'s eye to `point` as `velocity` (the target's, on the ground) and
/// `me`'s own move them: what a turn follows to stay on a steady target.
fn bearing_rate(me: &PlaceView, point: Vec3, velocity: [f32; 2]) -> (f32, f32) {
    const DT: f32 = 0.05;
    let to = point - me.eye();
    let rel = [velocity[0] - me.velocity[0], velocity[1] - me.velocity[1]];
    let next = to + Vec3::new(rel[0] * DT, 0.0, rel[1] * DT);
    let angles = |v: Vec3| (yaw_of([v.x, v.z]), v.y.atan2(v.x.hypot(v.z)));
    if to.x.hypot(to.z) <= 0.3 {
        return (0.0, 0.0);
    }
    let (yaw0, pitch0) = angles(to);
    let (yaw1, pitch1) = angles(next);
    (wrap(yaw1 - yaw0) / DT, (pitch1 - pitch0) / DT)
}

#[cfg(test)]
mod tests;
