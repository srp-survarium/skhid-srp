//! The bots' weapons as the client has them: rounds a load, time between
//! shots, how the trigger works, how long a reload takes; and the rounds a
//! bot carries in a life. The reflex counts the rounds it fires from these
//! and reloads when the magazine is out ([`super::reflex`]), instead of
//! guessing "about a clip of fire" by time.
//!
//! Where the numbers come from: **every weapon of the game data**, read from
//! its own config when first used (`survarium::v026g::weapons`; tags as in
//! the notes: PROVEN read in the data or the code, LIKELY read in 0.100b's
//! source and not traced in 0.26g's exe), so any weapon a kit may carry (a
//! tier's, a patch's) is fired by its own numbers:
//! - `parameters`: `magazine_capacity`, `rounds_per_minute`,
//!   `fire_queue_types`, `reload_time`, `reload_start_time`,
//!   `reload_end_time`, `chamber_a_round_time`, `show_time`, `hide_time`;
//!   and its `states`: which reload state it has (303 a magazine, 306 round
//!   by round, 311 two barrels, 314 another clip from empty) and whether it
//!   has a `chamber_a_round` state (304). PROVEN.
//! - How those make times: a shot is `60 / rounds_per_minute` s (every
//!   `shoot` clip has its one `shoot` mark at frame 0, so a shot leaves as
//!   the fire state starts; PROVEN for the five weapons whose clips were
//!   read); a magazine reload is `reload_time` (the AK-74U's clip, 95 f, is
//!   that exactly); round by round, `reload_start_time`, `reload_time /
//!   magazine_capacity` a round and `reload_end_time` (the Mosin's clips,
//!   50, 20 a round and 41 f, give 1.67 + 0.5 + 1.37 s against the
//!   config's 1.5 + 0.5 + 1.5: within 0.2 s); an empty reload of state 314
//!   and both barrels of state 311 take the weapon's own share of its
//!   clips (`WeaponParams::reload_share`, from the clip lengths in the game
//!   data), the TT-33's and the TOZ-34's ([`EMPTY_RELOAD_SHARE`],
//!   [`BARRELS_RELOAD_SHARE`]) when the data was made without them.
//! - The bolt: `chamber_a_round_time`, PROVEN: the chamber clip lasts
//!   `chamber_a_round_time / (1 + S21)` (0x30E2B0, 0x30E58D). The card's rate of fire is
//!   `60 / (60 / rpm + chamber_a_round_time)` floored for all eleven
//!   weapons that have one (the Mosin 27, the SV-98 21, the Remington 700
//!   32); 0.100b played the chamber clip at its own length (the Mosin's
//!   65 f, 2.17 s, 0.37 s longer). The players never press a bolt again
//!   sooner than 0.4 s after the config's cycle (`player_bots_weapons.md`
//!   §4), and the bots wait at least `CombatTuning::fire`'s
//!   `bolt_reaim_ms` after it, more than either, so a press never falls in
//!   the bolt whichever time is right.
//!
//! The reload loop of a weapon that loads round by round, read in 0.26g's exe
//! (PROVEN; `Loading`): the shotgun's sub-FSM (`weapon_core_shotgun_reload_state`,
//! built at 0x339900) plays a start clip, then a one-round clip in a loop whose
//! every end puts a round into the weapon (0x30EF80, `reload_one_round` 0x2E1A00:
//! one from the ammo into the magazine). At each of those ends it goes on to its
//! finish clip when the magazine is full or the ammo out (0x339DE0), or when a
//! round is in the weapon and the trigger (0x339EA0) or the sights (0x339EE0,
//! the AIM bit of the input) are held. So a bot that holds its sights through the
//! loop has one round, not eight, at the first end: the ledger counts the rounds
//! the client has put in at each end ([`Load::advance`]), not the load it meant
//! ([`Load::reload`]).
//!
//! The trigger, read in 0.26g's exe (PROVEN): the fire state
//! (`weapon_core_fire_state_base`, vtable 0xA14DAC, fields named by its
//! serializer 0x30EAB0) keeps `m_bullets_in_queue`, set at its start
//! (0x30E910) to the fire mode's `fire_queue_types` entry (-1 = the whole
//! magazine), at most the rounds in the weapon. Its tick (0x30EA00) refills
//! the queue only on a press after a release (`m_can_reset_fire_queue`,
//! set while the trigger is up with the queue spent, for a weapon without
//! a chamber state). The state is over (0x30EA50, its `+0x12D`) when the
//! queue is spent, or for an automatic queue when the trigger is up; then
//! it goes to idle (predicate 0x2E3B00 in the transitions built at
//! 0x2DF780), or to chambering for a weapon with a chamber state and a
//! round left (0x2E3C80), whatever the trigger. The fire mode (`+0x5E6`) is
//! 0 from the constructor (0x2DF4A0), the first entry, and changes only
//! with the next-mode key with the trigger up (0x2E0CA0), which bots never
//! press. So with the first entries: the Uzi and the AK-74U are automatic
//! (-1), the TOZ-34 fires one barrel (1), the Mosin and the TT-33 one round
//! (1). Not traced: whether idle goes back to fire while the trigger is
//! still held (its predicate 0x2E3CB0 wants only the trigger and a round)
//! when the weapon ticks there. The reflex therefore lets the trigger go
//! before a single shot's fire state is over and presses again only after
//! the weapon's [`Gun::cycle_ms`], so each press is its queue's shots
//! ([`Gun::a_press`]) whatever that answer is.

use std::collections::BTreeMap;

use survarium::v026g::arms_race::{Gun as RungGun, Ladder, LadderGun};
use survarium::v026g::bot_skills::{bot_kit_modifiers, item_added, wire_mods};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{
    BOT_AMMO_SLOTS, BotEquipment, BotMask, BotRole, BotTier, KitSwitches, Loadout, RusherKit, RusherKits, bot_kits,
    upgrades_on,
};
use survarium::v026g::match_msgs::static_info::{KIT_USABLE, MAX_KITS, MatchItem, MatchKit, MatchProfile};
use survarium::v026g::modifications::Modifications;
#[cfg(test)]
use survarium::v026g::modifications::{MODIFIER_ADD, MODIFIER_MULTIPLY};
#[cfg(test)]
use survarium::v026g::skills::SkillsTree;
use survarium::v026g::skills::{MODIFIERS, modifier_index};
use survarium::v026g::weapons::{Dispersion, Optic, ReloadBank};
use weapon_pickup::Recipe;

/// How a weapon reloads, ms (see the module's notes for where each comes
/// from).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reload {
    /// A magazine (state 303): the same time whatever is left.
    Magazine { ms: u32 },
    /// A pistol (state 314): `ms` with a round left, `empty_ms` from empty.
    Pistol { ms: u32, empty_ms: u32 },
    /// Two barrels (state 311): `one_ms` with a shell left, `two_ms` from
    /// empty.
    Barrels { one_ms: u32, two_ms: u32 },
    /// Round by round (state 306): `start_ms`, then `round_ms` a round,
    /// then `finish_ms`.
    Rounds {
        start_ms: u32,
        round_ms: u32,
        finish_ms: u32,
    },
}

/// Dictionary IDs for weapons with custom lockstep mechanisms (patch 420/421).
pub(super) const DICT_METRO_FLAMETHROWER: u16 = 4513;
pub(super) const DICT_METRO_GATLING: u16 = 4514;

/// One weapon's facts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    /// The item's name (`items_dict`).
    pub(super) item: &'static str,
    /// Rounds a full load (`magazine_capacity`).
    pub(super) magazine: u32,
    /// `rounds_per_minute`: one pass of the fire clip, one shot, is
    /// `60 000 / rpm` ms.
    pub(super) rpm: u32,
    /// Its first fire mode is automatic (`fire_queue_types[0] == -1`): a
    /// shot at every pass while the trigger is held; else [`Self::a_press`] shots a press.
    pub(super) auto: bool,
    /// The shots of a press of a gun that is not automatic, whatever the trigger does after it (`fire_queue_types[0]`): 1, but
    /// for a gun of fixed bursts (3: the Beretta 93R).
    pub(super) a_press: u32,
    /// After a shot with a round left, the bolt is worked this long (a
    /// `chamber_a_round` state), ms; 0: none.
    pub(super) chamber_ms: u32,
    pub(super) reload: Reload,
    /// Taken out and put away, ms (`show_time`, `hide_time`; PROVEN: the
    /// clips are stretched to them over `max(0, 1 + S22)`, 0x30D9C0 ->
    /// 0x30DF10, index 22 at 0x30DF7B, 54 of 54 clips with S22 over 0 fit);
    /// a kit's gun has them divided by `1 + S22` ([`Factors::swap_speed`]).
    pub(super) show_ms: u32,
    pub(super) hide_ms: u32,
    /// How the bots fire it ([`Handling`]).
    pub(super) handling: Handling,
    /// The dictionary category (8 rifles, 13 sniper rifles, 14 shotguns,
    /// 15 submachine guns, 16 machine guns, 17 pistols).
    pub(super) category: u8,
    /// `aim_time`: the sights up, ms. Until then a shot spreads as from
    /// the hip (`dispersion`).
    pub(super) aim_ms: u32,
    /// Its sights and their zoom at full aim ([`Optic`]).
    pub(super) optic: Optic,
    /// How wide its shots spread (`survarium::v026g::weapons::Dispersion`).
    pub(super) dispersion: Dispersion,
    /// `stopping_power`: what each bullet (pellet) that hits adds to the victim's stagger (the weapon's number;
    /// the ammunition's `k_power` times it, 1 for every stock ammunition; PROVEN, `survarium::v026g::weapons`).
    pub(super) stopping_power: f32,
    /// `bullet_damage`: the share of a body's pool a bullet takes at its muzzle, before armour and the part hit (the
    /// weapon's nominal damage; what a hit seen to land counts for, `bots/worth.rs`).
    pub(super) bullet_damage: f32,
    /// What the game data says it is ([`WeaponClass::of`]): its `wpn_*` type,
    /// the dictionary category only for a type nobody knows. The class the
    /// bots go by with `FireTuning::weapon_class_by_data` on.
    pub(super) class: WeaponClass,
    /// What its dictionary category says it is ([`WeaponClass::by_category`]):
    /// the class the bots went by before the data's, and still go by with
    /// the switch off.
    pub(super) by_category: WeaponClass,
    /// [A307] What the kit's `recoil_modifier` (`max(0, 1 + Factors::recoil)`) and the weapon's own recoil roll multiply each
    /// shot's kick by; 1 for the weapon alone ([`Gun::of`]).
    pub(super) recoil_scale: f32,
    /// Hard engagement-range cap for short-range stream weapons (`Some(10.5)` m for Flamethrower `4513`).
    pub(super) max_engage_m: Option<f32>,
    /// Cold spin-up delay before the first shot leaves on a trigger hold, ms (`550` for Gatling `4514`; `0` otherwise).
    pub(super) spin_up_ms: u16,
    /// Whether this weapon fires a continuous stream (`4513` Flamethrower: hold continuously with zero inter-burst pause).
    pub(super) continuous_fire: bool,
}

impl Gun {
    /// [PR C] The measure's class, by its category (the sniper category split
    /// by its bolt): [`Gun::by_category`]'s name.
    #[cfg(test)]
    pub(super) fn class(&self) -> &'static str {
        self.by_category.name()
    }

    /// The class the bots go by: the game data's with `by_data`, else the
    /// category's.
    pub(super) fn class_for(&self, by_data: bool) -> WeaponClass {
        if by_data { self.class } else { self.by_category }
    }
}

/// What kind of weapon a gun is, for the bots' choices that go by kind: the
/// range it is fired to, how long its bursts are held, how often its owner
/// crouches or side-steps, the distance band against another weapon.
///
/// One rule decides it ([`WeaponClass::of`]): **a weapon is of its dictionary
/// (shop) category's class, except that a submachine-gun type (`wpn_smg`) in
/// the rifle category is an SMG.** Where a weapon's `parameters.type` and its
/// category disagree, the category wins (an MP7, a PPSh or an automatic pistol
/// of the SMG category stay SMGs); the one disagreement the type decides is an
/// SMG type in the rifle category: of the 83 weapons of the live data (rev30
/// and rev34) that is the one case in which the type names a narrower family
/// than a rifle category, and the weapons it covers are of no other
/// disagreement (the ignored test
/// `on_the_live_data_the_weapons_where_type_and_category_disagree` lists every
/// disagreeing weapon with its result). A type nobody knows takes its
/// category's class like any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum WeaponClass {
    Pistol,
    Smg,
    Rifle,
    MachineGun,
    Shotgun,
    /// One round a press, of the sniper category: the SVD.
    Marksman,
    /// A bolt or a pump (a `chamber_a_round` state).
    Bolt,
}

impl WeaponClass {
    /// The class of the weapon `w`: its category's, except an SMG type in the
    /// rifle category.
    pub(crate) fn of(w: &survarium::v026g::weapons::WeaponParams) -> Self {
        if w.kind == SMG_TYPE && w.category == RIFLE_CATEGORY {
            Self::Smg
        } else {
            Self::by_category(w.category, bolt_action(w))
        }
    }

    /// The class the dictionary category gives a weapon whose bolt action is
    /// `bolt`: what the bots went by before the game data's.
    fn by_category(category: u8, bolt: bool) -> Self {
        match category {
            SMG_CATEGORY => Self::Smg,
            MG_CATEGORY => Self::MachineGun,
            PISTOL_CATEGORY => Self::Pistol,
            SHOTGUN_CATEGORY => Self::Shotgun,
            SNIPER_CATEGORY if bolt => Self::Bolt,
            SNIPER_CATEGORY => Self::Marksman,
            _ => Self::Rifle,
        }
    }

    /// Its name in the measure's tables.
    #[cfg(test)]
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Pistol => "pistol",
            Self::Smg => "smg",
            Self::Rifle => "rifle",
            Self::MachineGun => "mg",
            Self::Shotgun => "shotgun",
            Self::Marksman => "marksman",
            Self::Bolt => "bolt",
        }
    }

    /// The bursts' table an automatic weapon of this class takes.
    pub(super) fn auto_class(self) -> AutoClass {
        match self {
            Self::Smg => AutoClass::Smg,
            _ => AutoClass::Rifle,
        }
    }
}

/// [measure] What the game data's weapon class ([`WeaponClass::of`]) changes
/// for the bots that hold a weapon: how many hold one, how many are of
/// another class than their category's, and of those how many change each
/// choice that goes by class (the bursts' table, the range floor), and how
/// many a distance band (the kind, `reflex::WeaponKind`). 0 on every weapon
/// of the 0.26g data but the ones that name another family than their
/// category: the AK-74U and its like.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ClassCounts {
    pub(super) bots: u32,
    /// Of another class than their category's.
    pub(super) differ: u32,
    /// ... with another bursts' table.
    pub(super) burst: u32,
    /// ... under another range floor (`CombatTuning::range_floor_m`).
    pub(super) floor: u32,
    /// Bots whose kind in the distance band differs from the one the switch off
    /// gives them.
    pub(super) band: u32,
}

#[cfg(test)]
impl ClassCounts {
    /// A bot holding `gun`, whose band changes or not.
    #[cfg(test)]
    pub(super) fn add(&mut self, gun: &Gun, band_changes: bool) {
        self.bots += 1;
        self.band += u32::from(band_changes);
        if gun.class == gun.by_category {
            return;
        }
        self.differ += 1;
        self.burst += u32::from(gun.class.auto_class() != gun.by_category.auto_class());
        self.floor += u32::from(gun.class.name() != gun.by_category.name());
    }
}

/// The submachine guns' `parameters.type`.
const SMG_TYPE: &str = "wpn_smg";

/// The weapon is worked by a bolt or a pump: one round a press, then a
/// `chamber_a_round` state ([`Handling::Bolt`]).
fn bolt_action(w: &survarium::v026g::weapons::WeaponParams) -> bool {
    !w.automatic() && w.has_chamber && ms(w.chamber_a_round_time) > 0
}

/// The rows of the bursts' table an automatic weapon takes
/// (`player_bots_weapons.md` §3): the players hold a submachine gun longer
/// than a rifle or a machine gun at every distance, and tap either past 35 m.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AutoClass {
    /// Category 15.
    Smg,
    /// Any other automatic weapon: rifles, machine guns, the automatic
    /// ones of the sniper category.
    Rifle,
}

/// How a weapon is fired, from its config: its first fire mode and states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handling {
    /// Automatic (`fire_queue_types[0] == -1`): bursts held, their length
    /// by the distance.
    Burst(AutoClass),
    /// One round a press, nothing to work between: pressed again at its
    /// cycle, a little later at range (marksman rifles, pistols, the
    /// semi-automatic shotguns).
    Semi,
    /// A bolt or a pump (a `chamber_a_round` state): one press, then the
    /// bolt, the sights brought back on him, the next press. Never held.
    Bolt,
    /// Two barrels: a press each, then the reload.
    Barrels,
}

impl Gun {
    /// One shot's fire clip, ms.
    pub(super) fn shot_ms(&self) -> f32 {
        60_000.0 / self.rpm as f32
    }

    /// From one press to the next press that fires again, ms: the fire
    /// clips of its shots, and the bolt after them.
    pub(super) fn cycle_ms(&self) -> u32 {
        (self.shot_ms() * self.a_press as f32).ceil() as u32 + self.chamber_ms
    }

    /// The shots of an automatic weapon's trigger held `held_ms`: one as
    /// the hold starts (after any cold [`Self::spin_up_ms`] delay), one at
    /// every pass of the fire clip begun before it ends (a pass begun runs
    /// out after the release, its shot at its start already gone).
    pub(super) fn shots_held(&self, held_ms: u32) -> u32 {
        let firing_ms = held_ms.saturating_sub(u32::from(self.spin_up_ms));
        if firing_ms == 0 {
            return 0;
        }
        (firing_ms as f32 / self.shot_ms()).ceil() as u32
    }

    /// A reload with `left` rounds in the weapon that loads `loading`, ms.
    pub fn reload_ms(&self, left: u32, loading: u32) -> u32 {
        match self.reload {
            Reload::Magazine { ms } => ms,
            Reload::Pistol { ms, empty_ms } => {
                if left == 0 {
                    empty_ms
                } else {
                    ms
                }
            }
            // The clip goes by what is in it, not what is loaded (0.100b
            // `double_barreled_weapon_core_reload_state`: `mag != 1`).
            Reload::Barrels { one_ms, two_ms } => {
                if left == 0 {
                    two_ms
                } else {
                    one_ms
                }
            }
            Reload::Rounds {
                start_ms,
                round_ms,
                finish_ms,
            } => start_ms + round_ms * loading + finish_ms,
        }
    }
}

/// The empty reload's time over the other's, for a weapon whose reload
/// has its own clip from empty (state 314): the TT-33's two clips, 125 f
/// over 65 f (PROVEN for the TT-33; the same for the PM, the APS and the
/// Fort-17 by their clips). Only the fallback: a weapon's own share is
/// `WeaponParams::reload_share`, read from the clips' lengths in the game
/// data; this is what a bot goes by when the data was made without them.
pub(super) const EMPTY_RELOAD_SHARE: f32 = 125.0 / 65.0;

/// Both barrels' reload over one barrel's (state 311): the TOZ-34's clips,
/// 110 f over 80 f (PROVEN for the TOZ-34 and the Izh-27; the TOZ-66's
/// two are 97 f each, share 1). The fallback, as [`EMPTY_RELOAD_SHARE`].
pub(super) const BARRELS_RELOAD_SHARE: f32 = 110.0 / 80.0;

/// Seconds to ms.
fn ms(seconds: f32) -> u32 {
    (seconds * 1000.0).round().max(0.0) as u32
}

impl Gun {
    /// A weapon of the game data (`survarium::v026g::weapons`).
    pub(super) fn of(w: &survarium::v026g::weapons::WeaponParams) -> Self {
        use survarium::v026g::weapons::{
            STATE_RELOAD_BARRELS, STATE_RELOAD_EMPTY, STATE_RELOAD_ROUNDS,
        };
        let reload_ms = ms(w.reload_time);
        let reload = match w.reload_state {
            STATE_RELOAD_ROUNDS => Reload::Rounds {
                start_ms: ms(w.reload_start_time),
                round_ms: reload_ms / w.magazine_capacity.max(1),
                finish_ms: ms(w.reload_end_time),
            },
            STATE_RELOAD_BARRELS => Reload::Barrels {
                one_ms: reload_ms,
                two_ms: ms(w.reload_time * w.reload_share.unwrap_or(BARRELS_RELOAD_SHARE)),
            },
            STATE_RELOAD_EMPTY => Reload::Pistol {
                ms: reload_ms,
                empty_ms: ms(w.reload_time * w.reload_share.unwrap_or(EMPTY_RELOAD_SHARE)),
            },
            _ => Reload::Magazine { ms: reload_ms },
        };
        let auto = w.automatic();
        let chamber_ms = if w.has_chamber {
            ms(w.chamber_a_round_time)
        } else {
            0
        };
        let handling = if auto {
            Handling::Burst(WeaponClass::by_category(w.category, false).auto_class())
        } else if chamber_ms > 0 {
            Handling::Bolt
        } else if matches!(reload, Reload::Barrels { .. }) {
            Handling::Barrels
        } else {
            Handling::Semi
        };
        Self {
            item: w.name,
            magazine: w.magazine_capacity,
            rpm: w.rounds_per_minute,
            auto,
            a_press: u32::try_from(w.first_fire_mode).unwrap_or(1).max(1),
            chamber_ms,
            reload,
            show_ms: ms(w.show_time),
            hide_ms: ms(w.hide_time),
            handling,
            category: w.category,
            aim_ms: ms(w.aim_time),
            optic: w.optic,
            dispersion: w.dispersion,
            stopping_power: w.stopping_power,
            bullet_damage: w.bullet_damage,
            class: WeaponClass::of(w),
            by_category: WeaponClass::by_category(w.category, chamber_ms > 0 && !auto),
            recoil_scale: 1.0,
            max_engage_m: (w.dict_id == DICT_METRO_FLAMETHROWER).then_some(10.5),
            spin_up_ms: if w.dict_id == DICT_METRO_GATLING { 550 } else { 0 },
            continuous_fire: w.dict_id == DICT_METRO_FLAMETHROWER,
        }
    }
}

/// What the character gives a weapon's times besides its own mods: the sums of
/// the player modifiers the client reads for it (the kit's skills and the worn
/// items' default and upgrade modifications; getter 0x2D5AE0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// `reload_speed_modifier` (13: skill 108, gloves 1142..1144): a reload
    /// takes `reload_time / max(0, 1 + this)` [PROVEN: the reload clip plays at
    /// speed x `max(0, 1 + S13)`, 0x30E25A; 2,104 recorded reloads, none
    /// early].
    pub reload_speed: f32,
    /// `aim_time_modifier` (49: skill 101, gloves 1082..1084): the sights
    /// take `aim_time * max(0, 1 + this)` [PROVEN, 0x2E1B9A / 0x2E1C3B].
    pub aim_time: f32,
    /// [A307] `recoil_modifier` (the skills' `recoil`, the worn items' default and upgrade modifications: `ren_gloves_1`
    /// -8 % since revision 38): every shot's kick ranges times `max(0, 1 + this)` (`recoil.rs`, 0x331C50, PROVEN).
    pub recoil: f32,
    /// `chamber_a_round_modifier` (21: skill 103, gloves 1472..1474): the bolt
    /// or pump takes `chamber_a_round_time / max(0, 1 + this)` [PROVEN: the
    /// chamber clip plays at speed x `max(0, 1 + S21)`, 0x30E55B].
    pub chamber_speed: f32,
    /// [srp] `srp_chamber_time_k` of the round in the kit's ammo slot (the weapon's
    /// ammunition): the bolt or pump takes this times its time (exe patch 342: the chamber
    /// clip's speed over it, 0x30E592); 1 for a round without the key.
    pub chamber_round: f32,
    /// `change_weapon_speed_modifier` (22: skill 104): a weapon is taken out in `show_time / max(0, 1 + this)` and put
    /// away in `hide_time / max(0, 1 + this)` [PROVEN: the clips are stretched over `max(0, 1 + S22)`, 0x30D9C0 ->
    /// 0x30DF10].
    pub swap_speed: f32,
}

impl Default for Factors {
    /// Nothing of the character's and a round without a chambering factor.
    fn default() -> Self {
        Self { reload_speed: 0.0, aim_time: 0.0, recoil: 0.0, chamber_speed: 0.0, chamber_round: 1.0, swap_speed: 0.0 }
    }
}

impl Factors {
    /// The factors of the kit `kit` of a bot whose skills give `modifiers`:
    /// those plus what the kit's items add.
    fn of_kit(kit: &Loadout, modifiers: &[f32; MODIFIERS]) -> Self {
        let index = |name| modifier_index(name).expect("a modifier of the 68");
        let worn = |parameter: &str| -> f32 {
            kit.items
                .iter()
                .map(|item| item_added(item.dict_id, &wire_mods(item.mods), parameter))
                .sum()
        };
        Self {
            reload_speed: modifiers[index("reload_speed")] + worn("reload_speed_modifier"),
            aim_time: modifiers[index("aim_time")] + worn("aim_time_modifier"),
            recoil: modifiers[index("recoil")] + worn("recoil_modifier"),
            chamber_speed: modifiers[index("chamber_a_round")] + worn("chamber_a_round_modifier"),
            chamber_round: kit
                .items
                .iter()
                .find(|item| item.slot == BOT_AMMO_SLOTS[0])
                .and_then(|item| survarium::v026g::damage::ammo().iter().find(|ammo| ammo.dict_id == item.dict_id))
                .map_or(1.0, |ammo| ammo.chamber_time_k),
            swap_speed: modifiers[index("change_weapon_speed")] + worn("change_weapon_speed_modifier"),
        }
    }

    /// The factors of the issued kit `kit` for a weapon that fires `round`: what `modifiers` give (the kit's own: its skills
    /// and its set's bonus) plus what the kit's items add.
    fn issued(items: &[MatchItem], kit: &MatchKit, modifiers: &[f32; MODIFIERS], round: &MatchItem) -> Self {
        let sum = |name| {
            let index = modifier_index(name).expect("a modifier of the 68");
            survarium::v026g::bot_skills::kit_modifier(items, &kit.slots, modifiers, index)
        };
        Self {
            reload_speed: sum("reload_speed"),
            aim_time: sum("aim_time"),
            recoil: sum("recoil"),
            chamber_speed: sum("chamber_a_round"),
            chamber_round: survarium::v026g::damage::ammo()
                .iter()
                .find(|ammo| ammo.dict_id == round.dict_id)
                .map_or(1.0, |ammo| ammo.chamber_time_k),
            swap_speed: sum("change_weapon_speed"),
        }
    }

    /// [A307] What is left of the factors `self` of a kit's worn items alone with the bots' upgrades off ([`upgrades_on`]). The
    /// kick's (and the chamber's) factor of the worn items is no upgrade: their own default modifications (`ren_gloves_1`
    /// -8 %), which the client applies whatever the bots' upgrades are (0x331C50 through 0x2D5AE0), so the mirror takes it
    /// with them off too; the skills' share and every other factor stay the upgrades'.
    fn without_upgrades(self) -> Self {
        let Self { recoil, chamber_speed, chamber_round, .. } = self;
        Self { recoil, chamber_speed, chamber_round, ..Self::default() }
    }
}

impl Gun {
    /// The weapon `w` of a kit whose weapon carries `mods` and whose character
    /// gives `factors`: the weapon's own modifications make its times
    /// (`WeaponParams::with_mods`), then the reload speed shortens the reload
    /// (the loop's round, for a weapon loaded round by round: its start and
    /// finish clips are other keys) and the aim time the sights'. With neither
    /// it is [`Gun::of`].
    pub fn of_kit(
        w: &survarium::v026g::weapons::WeaponParams,
        mods: &[(u32, bool)],
        factors: Factors,
    ) -> Self {
        let mut w = w.with_mods(mods);
        // The rolls the item cook writes into the weapon's own config beside those (`weapon-rolls.md`): its aim time, and one share
        // of all its kick bounds.
        let rolls = Modifications::shared();
        w.aim_time = rolls.modified(mods, "parameters/aim_time", w.aim_time);
        let kick_roll = rolls.modified(mods, "recoil/max_top_recoil", 1.0);
        w.reload_time /= (1.0 + factors.reload_speed).max(MIN_RELOAD_SPEED);
        w.aim_time *= (1.0 + factors.aim_time).max(0.0);
        w.chamber_a_round_time *= factors.chamber_round;
        w.chamber_a_round_time /= (1.0 + factors.chamber_speed).max(MIN_RELOAD_SPEED);
        w.show_time /= (1.0 + factors.swap_speed).max(MIN_RELOAD_SPEED);
        w.hide_time /= (1.0 + factors.swap_speed).max(MIN_RELOAD_SPEED);
        Self {
            recoil_scale: (1.0 + factors.recoil).max(0.0) * kick_roll,
            ..Self::of(&w)
        }
    }
}

impl Gun {
    /// Its numbers are not its weapon's base config's: a mod or a factor of
    /// the character ([`gun_with`]) made them. The kick's factor alone
    /// (`recoil_scale`, A307: the worn gloves) is not counted: it changes no
    /// reload, which is what [`ModCounts`] tells apart.
    fn is_modded(&self) -> bool {
        gun(self.item).is_some_and(|base| *base != Gun { recoil_scale: base.recoil_scale, ..*self })
    }
}

/// [measure] What the weapon mods did to a bot's reloads: how many reloads
/// and round-by-round loops there were, how many of them with a [`Gun::is_modded`]
/// weapon, and how many loops the sights or the trigger cut short
/// ([`LoopEnd::cut`]). Only the game's own count of the rounds could tell the
/// ledger wrong; the server has none, so these show whether the modded guns
/// are cut more often than the plain ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ModCounts {
    pub(super) reloads: u32,
    pub(super) reloads_modded: u32,
    pub(super) loops: u32,
    pub(super) loops_modded: u32,
    pub(super) loops_cut: u32,
    loops_cut_modded: u32,
}

impl ModCounts {
    pub(super) fn add(&mut self, other: &Self) {
        self.reloads += other.reloads;
        self.reloads_modded += other.reloads_modded;
        self.loops += other.loops;
        self.loops_modded += other.loops_modded;
        self.loops_cut += other.loops_cut;
        self.loops_cut_modded += other.loops_cut_modded;
    }

    /// A reload of `gun` began.
    pub(super) fn reload(&mut self, gun: &Gun) {
        self.reloads += 1;
        self.reloads_modded += u32::from(gun.is_modded());
    }

    /// A round-by-round loop of `gun` ended as `end`.
    pub(super) fn loop_end(&mut self, gun: &Gun, end: &LoopEnd) {
        let modded = u32::from(gun.is_modded());
        let cut = u32::from(end.cut());
        self.loops += 1;
        self.loops_modded += modded;
        self.loops_cut += cut;
        self.loops_cut_modded += cut * modded;
    }
}

/// [A375] The fastest reload and aim a human can have, as shares of the weapon's base, from the game data (F67: they were
/// made by hand, 0.85 / 1.27 and 0.80, `fact-weapon-mods.md` §3.2, from the skills' and one pair of gloves' upgrade):
/// - the reload: `(1 + w) / (1 + s + g)`, `w` the most a weapon modification shortens `parameters/reload_time` (its
///   multiplying change: 2044's -15 %), `s` every rank of every skill of the tree that sets `reload_speed` (108), `g` the
///   most the worn pieces add to `reload_speed_modifier` ([`worn_bound`]);
/// - the aim: `(1 + w) (1 + s + g)`, `w` the most a weapon modification shortens `parameters/aim_time` (its multiplying
///   change), `s` and `g` the skills' `aim_time` (101) and the worn pieces' `aim_time_modifier` (`Factors`: the sights take
///   `aim_time * max(0, 1 + s + g)`). The weapon's change is in the bound whether or not the client reads it: the bound is
///   then never above what a human may have.
///
/// The skills are summed whatever their exclusions and the points a level allows: a bound, not a build.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct HumanBounds {
    reload_ratio: f32,
    aim_ratio: f32,
}

/// The most the pieces a human wears add to `parameter` (`reload_speed_modifier`, `aim_time_modifier`), toward `better`
/// (`f32::max` for a speed, `f32::min` for a time): for each profile slot the best item that fits it, an item being its
/// own default modifications (the item's config, [`default_modifier`](survarium::v026g::loadouts::default_modifier)) plus,
/// for each kind of modification it takes, the best of that kind; summed over the slots.
#[cfg(test)]
fn worn_bound(mods: &Modifications, parameter: &str, better: fn(f32, f32) -> f32) -> f32 {
    use survarium::v026g::modifications::item_mods;
    let path = format!("parameters/{parameter}");
    let change = |row: &survarium::v026g::modifications::Modification| -> f32 {
        row.modifiers.iter().filter(|m| m.kind == MODIFIER_ADD && m.path == path).map(|m| m.value).sum()
    };
    let dictionary = Dictionary::shared();
    let piece = |dict_id: u16| -> f32 {
        let kinds = item_mods(dict_id).map_or(0, |allowed| allowed.modifications);
        let upgrades: f32 = (0..64u8)
            .filter(|&kind| kinds & (1 << kind) != 0)
            .map(|kind| mods.modifications.iter().filter(|row| row.kind == kind).map(change).fold(0.0, better))
            .sum();
        survarium::v026g::loadouts::default_modifier(dict_id, parameter) + upgrades
    };
    (0..survarium::dictionary::PROFILE_SLOTS as u8)
        .map(|slot| {
            dictionary.items.iter().filter(|item| dictionary.fits(item.dict_id, slot)).map(|item| piece(item.dict_id)).fold(0.0, better)
        })
        .sum()
}

/// The most one modification shortens a weapon's `path` by its multiplying change (0 when none does).
#[cfg(test)]
fn weapon_shortening(mods: &Modifications, path: &str) -> f32 {
    mods.modifications
        .iter()
        .map(|row| row.modifiers.iter().filter(|m| m.kind == MODIFIER_MULTIPLY && m.path == path).map(|m| m.value).sum::<f32>())
        .fold(0.0_f32, f32::min)
}

#[cfg(test)]
impl HumanBounds {
    /// The bounds the skills tree `tree` and the modifications `mods` give, with the dictionary's items.
    #[cfg(test)]
    fn of(tree: &SkillsTree, mods: &Modifications) -> Self {
        let skills = |name: &str| -> f32 {
            let index = modifier_index(name).expect("a modifier of the 68");
            tree.skills
                .iter()
                .flat_map(|skill| skill.levels.iter().flatten())
                .filter(|&&(modifier, _)| modifier == index)
                .map(|&(_, value)| value)
                .sum()
        };
        Self {
            reload_ratio: (1.0 + weapon_shortening(mods, "parameters/reload_time"))
                / (1.0 + skills("reload_speed") + worn_bound(mods, "reload_speed_modifier", f32::max)),
            aim_ratio: (1.0 + weapon_shortening(mods, "parameters/aim_time"))
                * (1.0 + skills("aim_time") + worn_bound(mods, "aim_time_modifier", f32::min)),
        }
    }

    /// The players' data's ([`SkillsTree::shared`], [`Modifications::shared`]), once a process.
    #[cfg(test)]
    fn shared() -> Self {
        static SHARED: std::sync::OnceLock<HumanBounds> = std::sync::OnceLock::new();
        *SHARED.get_or_init(|| Self::of(SkillsTree::shared(), Modifications::shared()))
    }
}

/// [measure] The bots that now hold a modded weapon, by what is modded, and
/// those whose weapon is modded past what a player can have
/// ([`HumanBounds`]): the harm, which the
/// owner's table keeps at 0.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeldMods {
    /// Bots holding a [`Gun::is_modded`] weapon.
    bots: u32,
    /// ... of them with a shorter reload, a shorter aim time, another rate of
    /// fire, another bolt time.
    reload: u32,
    aim: u32,
    rate: u32,
    chamber: u32,
    /// ... with a reload or an aim time shorter than a player can have.
    out_of_range: u32,
}

#[cfg(test)]
impl HeldMods {
    /// A bot holding `held`.
    #[cfg(test)]
    pub(super) fn add(&mut self, held: &Gun) {
        let Some(base) = gun(held.item).filter(|_| held.is_modded()) else {
            return;
        };
        let ratio = |now: u32, then: u32| if then == 0 { 1.0 } else { now as f32 / then as f32 };
        let reload = ratio(held.reload_ms(0, held.magazine), base.reload_ms(0, base.magazine));
        let aim = ratio(held.aim_ms, base.aim_ms);
        self.bots += 1;
        self.reload += u32::from(held.reload != base.reload);
        self.aim += u32::from(held.aim_ms != base.aim_ms);
        self.rate += u32::from(held.rpm != base.rpm);
        self.chamber += u32::from(held.chamber_ms != base.chamber_ms);
        let human = HumanBounds::shared();
        self.out_of_range += u32::from(reload < human.reload_ratio - 0.005 || aim < human.aim_ratio - 0.005);
    }
}

/// What a bot banks of its [`ModCounts`] when its reflex is made anew at a life
/// (`BotFeatures`); the live reflex has the rest.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ModBank(pub(super) ModCounts);

impl super::features::Feature for ModBank {
    fn new_life(&mut self, _life: &super::features::Life) {
        // The bank of all its lives.
        let Self(_) = self;
    }
}

/// The least a reload's speed factor is, so that a pile of modifiers never
/// divides by 0.
const MIN_RELOAD_SPEED: f32 = 0.1;

/// The weapon categories of the dictionary (`categories_dict`), named once.
/// The rifles'.
pub(super) const RIFLE_CATEGORY: u8 = 8;
/// The sniper rifles' (bolt and marksman).
pub(super) const SNIPER_CATEGORY: u8 = 13;
/// The shotguns'.
pub(super) const SHOTGUN_CATEGORY: u8 = 14;
/// The submachine guns'.
pub(super) const SMG_CATEGORY: u8 = 15;
/// The machine guns'.
pub(super) const MG_CATEGORY: u8 = 16;
/// The pistols' (revolvers, automatic pistols).
pub(super) const PISTOL_CATEGORY: u8 = 17;

/// The guns of the weapon table `weapons`, as the bots fire them. The
/// process's own is [`guns`]; a table made of other game data (a patched
/// copy, in a test) is read the same way.
pub(super) fn guns_of(weapons: &[survarium::v026g::weapons::WeaponParams]) -> Vec<Gun> {
    weapons.iter().map(Gun::of).collect()
}

/// Every weapon of the game data, as the bots fire it.
pub(super) fn guns() -> &'static [Gun] {
    static ALL: std::sync::OnceLock<Vec<Gun>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| guns_of(survarium::v026g::weapons::all()))
}

/// The facts of the weapon item `item` among `guns`.
pub(super) fn gun_in<'a>(guns: &'a [Gun], item: &str) -> Option<&'a Gun> {
    guns.iter().find(|gun| gun.item == item)
}

/// The facts of the weapon item `item`.
pub(super) fn gun(item: &str) -> Option<&'static Gun> {
    gun_in(guns(), item)
}

/// The weapon table the bots' guns are made from: the guns of the rows
/// and the rows themselves. The process's is [`Table::process`]; a test makes
/// one of a patched copy of the game data ([`Table::of`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Table {
    pub(super) guns: &'static [Gun],
    weapons: &'static [survarium::v026g::weapons::WeaponParams],
}

impl Table {
    /// The process's own: every weapon of the game data.
    fn process() -> Self {
        Self {
            guns: guns(),
            weapons: survarium::v026g::weapons::all(),
        }
    }

    /// The table of the weapon rows `weapons` (kept for good: a `Gun` is a
    /// `&'static`).
    #[cfg(test)]
    pub(super) fn of(weapons: Vec<survarium::v026g::weapons::WeaponParams>) -> Self {
        let weapons: &'static [_] = Box::leak(weapons.into_boxed_slice());
        Self {
            guns: Box::leak(guns_of(weapons).into_boxed_slice()),
            weapons,
        }
    }
}

/// The facts of the weapon `item` as a kit with the weapon's `mods` and a
/// character with `factors` has it ([`Gun::of_kit`]): the table's own `Gun`
/// when there is nothing to change, else one made once for the combination and
/// kept for good, so that a `Gun` stays a `&'static`.
#[cfg(test)]
pub(super) fn gun_with(item: &str, mods: &[u32], factors: Factors) -> Option<&'static Gun> {
    gun_with_in(Table::process(), item, mods, factors)
}

/// [`gun_with`] over the table `table`. The combination is kept with the
/// table it was made from, so a patched table never takes a gun made from
/// another's numbers.
pub(super) fn gun_with_in(
    table: Table,
    item: &str,
    mods: &[u32],
    factors: Factors,
) -> Option<&'static Gun> {
    let base = gun_in(table.guns, item)?;
    if mods.is_empty() && factors == Factors::default() {
        return Some(base);
    }
    // Kept for good, and more with every match: a race dresses each gun of its ladder with rolls of its own.
    type Key = (usize, &'static str, Vec<u32>, [u32; 6]);
    static MADE: std::sync::Mutex<BTreeMap<Key, &'static Gun>> = std::sync::Mutex::new(BTreeMap::new());
    let key: Key = (
        table.guns.as_ptr() as usize,
        base.item,
        mods.to_vec(),
        [
            factors.reload_speed.to_bits(),
            factors.aim_time.to_bits(),
            factors.recoil.to_bits(),
            factors.chamber_speed.to_bits(),
            factors.chamber_round.to_bits(),
            factors.swap_speed.to_bits(),
        ],
    );
    let mut made = MADE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(gun) = made.get(&key) {
        return Some(gun);
    }
    let weapon = table.weapons.iter().find(|w| w.name == item)?;
    let gun: &'static Gun = Box::leak(Box::new(Gun::of_kit(weapon, &wire_mods(mods), factors)));
    made.insert(key, gun);
    Some(gun)
}

/// How far the client's clock may be behind the bot's, ms: a key reaches the
/// client at the tick it carries and the client reads its input a frame before
/// (`player_bots.md` §0), so a loop end the bot's count puts here can come that
/// much later in the client.
pub(super) const CLIENT_LAG_MS: u32 = 100;

/// A round-by-round reload under way in the client ([`Load::reload`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Loading {
    /// The tick of the reload key.
    at: u32,
    /// The rounds the loop is to put in: the room in the magazine, or the
    /// ammo there is.
    target: u32,
    /// The rounds it has put in.
    loaded: u32,
}

/// A round-by-round reload whose loop has ended ([`Load::advance`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LoopEnd {
    /// The tick of the reload key.
    pub(super) at: u32,
    /// The rounds the client put in, of the `target` it was to.
    pub(super) loaded: u32,
    pub(super) target: u32,
    /// The loop's last end, and when the weapon can fire after its finish
    /// clip (allowing for [`CLIENT_LAG_MS`]).
    pub(super) ended: u32,
    pub(super) ready: u32,
}

impl LoopEnd {
    /// The trigger or the sights ended the loop before the magazine was full
    /// or the ammo out.
    pub(super) fn cut(&self) -> bool {
        self.loaded < self.target
    }
}

/// A weapon in a life: its rounds in it and the rest of its ammo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Load {
    pub(super) gun: &'static Gun,
    pub(super) rounds: u32,
    pub(super) spare: u32,
    /// Its loop, while a round-by-round reload runs.
    loading: Option<Loading>,
}

impl Load {
    /// At a spawn with `carried` rounds of its ammo: the weapon loaded from
    /// them (PROVEN: `+5F4h` is set by `setup_from_profile` 0x2FCBEC and read
    /// once in `weapon_core::initialize` 0x2E2B71 -> 0x2E27C0: the magazine
    /// holds min(carried, capacity)).
    pub(super) fn of(gun: &'static Gun, carried: u32) -> Self {
        let rounds = carried.min(gun.magazine);
        Self {
            gun,
            rounds,
            spare: carried - rounds,
            loading: None,
        }
    }

    /// Out with ammo left to load.
    pub(super) fn needs_reload(&self) -> bool {
        self.rounds == 0 && self.spare > 0
    }

    /// Nothing in it and nothing to load.
    pub(super) fn dry(&self) -> bool {
        self.rounds == 0 && self.spare == 0
    }

    /// Rounds a reload loads now (the client moves
    /// `min(ammo, capacity - in it)`, 0.100b `load_magazine`).
    pub(super) fn loadable(&self) -> u32 {
        (self.gun.magazine - self.rounds).min(self.spare)
    }

    /// A reload begun at `now`: its time, ms. A magazine's, a pistol's or
    /// two barrels' rounds are counted in at once (the client moves them at
    /// the clip's end, and the shots wait for the time anyway); a
    /// round-by-round reload's as the client puts them in ([`Self::advance`]),
    /// so the time is that of the whole load, which the loop may end before.
    pub(super) fn reload(&mut self, now: u32) -> u32 {
        let loading = self.loadable();
        let ms = self.gun.reload_ms(self.rounds, loading);
        if matches!(self.gun.reload, Reload::Rounds { .. }) {
            self.loading = (loading > 0).then_some(Loading {
                at: now,
                target: loading,
                loaded: 0,
            });
        } else {
            self.rounds += loading;
            self.spare -= loading;
        }
        ms
    }

    /// A round-by-round reload's loop is running, so the client takes the
    /// sights or the trigger held at a round's end as the wish to stop.
    pub(super) fn loading(&self) -> bool {
        self.loading.is_some()
    }

    /// When the sights or the trigger held end the loop at its `n`-th round
    /// (or at the next one, when `n` have been put in already): the middle of
    /// the span before that round-end, so a key pressed then is held at it
    /// whatever the tick or the client's lag. `None`: no loop, or that round
    /// is the last, where the loop ends anyway.
    #[cfg(test)]
    fn cut_from(&self, n: u32) -> Option<u32> {
        let Reload::Rounds {
            start_ms, round_ms, ..
        } = self.gun.reload
        else {
            return None;
        };
        let loading = self.loading?;
        let round = n.max(loading.loaded + 1);
        (round < loading.target)
            .then(|| loading.at + start_ms + round_ms * (round - 1) + round_ms / 2)
    }

    /// The loop's round-ends up to `now`: each puts a round into the weapon
    /// (the ledger's `rounds` up, `spare` down), and ends the loop when the
    /// magazine is full or the ammo out, or when `held` (the trigger or the
    /// sights were down in the keys sent since the last call). Returns the end
    /// of the loop when it came.
    pub(super) fn advance(&mut self, now: u32, held: bool) -> Option<LoopEnd> {
        let Reload::Rounds {
            start_ms,
            round_ms,
            finish_ms,
        } = self.gun.reload
        else {
            return None;
        };
        let mut loading = self.loading?;
        loop {
            let end = loading.at + start_ms + round_ms * (loading.loaded + 1);
            if end > now {
                self.loading = Some(loading);
                return None;
            }
            loading.loaded += 1;
            self.rounds = (self.rounds + 1).min(self.gun.magazine);
            self.spare = self.spare.saturating_sub(1);
            if loading.loaded >= loading.target || held {
                self.loading = None;
                return Some(LoopEnd {
                    at: loading.at,
                    loaded: loading.loaded,
                    target: loading.target,
                    ended: end,
                    ready: end + finish_ms + CLIENT_LAG_MS,
                });
            }
        }
    }
}

/// What a bot carries: weapon 1 with a life's ammo, and the pistol with
/// its; and the rounds of weapon 1's ammo the kit has for the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arms {
    /// Weapon 1 and the rounds a life starts with (its ammo slots').
    pub(super) primary: (&'static Gun, u32),
    pub(super) pistol: Option<(&'static Gun, u32)>,
    /// The rounds of weapon 1's ammo the kit has for the match, the life's
    /// among them: the profile's storage, which the client refills the
    /// slots from at each spawn (`loadouts::BOT_AMMO_LIVES`).
    pub(super) reserve: u32,
}

/// A kit's [`Arms`]: its weapon 1, the rounds of its ammo slots
/// (`BOT_AMMO_SLOTS`) and their storage. With the bots' upgrades on
/// ([`upgrades_on`]) the weapon is the one the client fires: its own mods,
/// the reload speed and aim time of the bot's skills (`modifiers`) and worn
/// items; off, the weapon's base config with the kick's factor of the worn
/// items (their default modifications, which are no upgrade, A307).
fn arms_of(kit: &Loadout, modifiers: &[f32; MODIFIERS]) -> Option<Arms> {
    arms_of_in(kit, modifiers, upgrades_on())
}

/// [`arms_of`] with the upgrades `on` or off, over the process's weapons.
fn arms_of_in(kit: &Loadout, modifiers: &[f32; MODIFIERS], on: bool) -> Option<Arms> {
    arms_in(Table::process(), Dictionary::shared(), kit, modifiers, on)
}

/// [`arms_of_in`] over the weapon table `table` and the dictionary
/// `dictionary` that names its items: the process's kits use the process's
/// ([`Table::process`], the shared dictionary); a test hands it the table of a
/// patched copy of the game data, and the mods and factors then apply to
/// that copy's numbers ([`gun_with_in`]).
pub(super) fn arms_in(
    table: Table,
    dictionary: &Dictionary,
    kit: &Loadout,
    modifiers: &[f32; MODIFIERS],
    on: bool,
) -> Option<Arms> {
    let slot = kit.slot(7)?;
    let weapon = dictionary.item(slot.dict_id)?;
    let primary = if on {
        gun_with_in(table, &weapon.name, slot.mods, Factors::of_kit(kit, modifiers))?
    } else {
        gun_with_in(table, &weapon.name, &[], Factors::of_kit(kit, &[0.0; MODIFIERS]).without_upgrades())?
    };
    let ammo = kit
        .items
        .iter()
        .filter(|item| BOT_AMMO_SLOTS.contains(&item.slot));
    let rounds = ammo.clone().map(|item| item.count).sum();
    let reserve = ammo.map(|item| item.stored.max(item.count)).sum();
    Some(Arms {
        primary: (primary, rounds),
        pistol: None,
        reserve,
    })
}

/// What a bot has of weapon 1's ammo, and what a resupply zone's top-up could
/// bring it to (`inventory::resupply` 0x2FDC10: each ammo slot to its count,
/// the magazine and the chamber counted in, `min(count - held, storage)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Ammo {
    /// The rounds in the magazine and the stack.
    pub(super) have: u32,
    /// The kit's count for a life ([`Arms::primary`]'s rounds).
    pub(super) whole: u32,
    /// The rounds its kit has for the match beyond `have`: what the
    /// profile's storage could give.
    pub(super) storage: u32,
}

impl Ammo {
    /// What a top-up would add now.
    pub(super) fn missing(&self) -> u32 {
        self.whole.saturating_sub(self.have).min(self.storage)
    }

    /// The share of the kit's count it holds, `[0, 1]` (1 with no kit).
    pub(super) fn share(&self) -> f32 {
        if self.whole == 0 {
            1.0
        } else {
            (self.have as f32 / self.whole as f32).min(1.0)
        }
    }
}

type ArmsTable = Vec<((BotTier, RusherKit, BotRole, usize), Option<Arms>)>;

/// [faster hands] How long a bot's hands take where a play holds them: putting its weapon away (a battery's use waits for
/// it) and its technical skills (Dexterous Hands 401: the ammo crate's take, `technical_skills::Skills::crate_elapsed`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HandTimes {
    /// Its weapon in hand put away, ms: `hide_time / max(0, 1 + S22)` of its kit's gun ([`Factors::swap_speed`]).
    pub(super) holster_ms: u32,
    /// Its kit's technical skills (modifier 47, `technical_skills::MODIFIER`).
    pub(super) technical: technical_skills::Skills,
}

impl Default for HandTimes {
    /// A bot whose kit is not known: the longest holster of the game data's weapons with no skill (a skill only shortens
    /// it), and no technical skill.
    fn default() -> Self {
        Self {
            holster_ms: guns().iter().map(|g| g.hide_ms).max().unwrap_or(0),
            technical: technical_skills::Skills::default(),
        }
    }
}

/// Why a bot cannot be armed by the profile the match issued its place (`Bot::arm_issued`). A kit is told by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArmError {
    /// The match has no profile of the place.
    NoProfile,
    /// The match loads none of its kits.
    NoKit,
    NoWeapon { kit: usize },
    /// Its weapon 1 has no ammunition.
    NoAmmo { kit: usize },
    /// A weapon the game data does not have.
    UnknownWeapon { kit: usize, dict_id: u16 },
}

/// The log says a kit as its number in the notes: 1 on.
impl std::fmt::Display for ArmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoProfile => f.write_str("no profile"),
            Self::NoKit => f.write_str("no kit of its profile is loaded"),
            Self::NoWeapon { kit } => write!(f, "kit {} has no weapon 1", kit + 1),
            Self::NoAmmo { kit } => write!(f, "kit {} has no ammunition for weapon 1", kit + 1),
            Self::UnknownWeapon { kit, dict_id } => write!(f, "kit {} has weapon {dict_id}, which the game data does not", kit + 1),
        }
    }
}

impl std::error::Error for ArmError {}

/// The kits of `profile` the match loads, by number, the lowest first: the games make a body for no other, so no life is ever
/// in one. A place's first life is in the lowest of them (the slot's init 0x321820, `docs/notes/match.md` "Which kit a spawn
/// uses"), a later one in the kit it chose.
pub(super) fn loaded_kits(profile: &MatchProfile) -> impl Iterator<Item = usize> + '_ {
    profile.kits.iter().take(MAX_KITS).enumerate().filter(|(_, kit)| kit.state == KIT_USABLE).map(|(number, _)| number)
}

/// The kit of a place's first life ([`loaded_kits`]). `None`: the match loads none of its kits.
pub(crate) fn first_kit(profile: &MatchProfile) -> Option<usize> {
    loaded_kits(profile).next()
}

/// A weapon's slot in a kit and the two of its ammunition.
struct WeaponSlots {
    weapon: usize,
    ammo: [usize; 2],
}

const WEAPON_1: WeaponSlots = WeaponSlots { weapon: 7, ammo: [8, 9] };
const WEAPON_2: WeaponSlots = WeaponSlots { weapon: 10, ammo: [11, 12] };

impl WeaponSlots {
    /// Those of the weapon in kit slot `slot`.
    fn of(slot: u8) -> Option<&'static Self> {
        [&WEAPON_1, &WEAPON_2].into_iter().find(|slots| slots.weapon == usize::from(slot))
    }
}

/// The gun of the match's `ladder` a pickup record names as `gun`, with its items in every profile: what the games cook it from.
/// `None`: a match with no ladder.
pub(crate) fn picked_rung(gun: weapon_pickup::LadderGun, ladder: Option<&Ladder>) -> Option<LadderGun> {
    Some(ladder?.gun(RungGun::new(gun.get())?))
}

/// `profile` with the gun of Arms Race's rung `rung` in its kit `kit`: the kit the rung's holder plays, by the client's own rules
/// (`docs/notes/arms-race.md`, "A gun in the hands"). The gun and its ammunition are the profile's items the ladder names, in
/// weapon 1's slot and its first ammunition slot (`gun_cook::start_ladder`). A life's rounds are the whole clips of that
/// ammunition the bags of the kit's own rounds carry (`weapon_pickup::crate_refill`): what a spawn on the rung has, and the
/// resupply's count. `None`: the profile has no kit `kit`.
pub(crate) fn on_rung(profile: &MatchProfile, kit: usize, rung: &LadderGun) -> Option<MatchProfile> {
    let mut profile = profile.clone();
    let MatchProfile { items, kits, .. } = &mut profile;
    let kit = kits.get_mut(kit)?;
    let bags_of = |item: u16| {
        let ammo = survarium::v026g::item_params::item_params(items.get(usize::from(item))?.dict_id)?;
        weapon_pickup::AmmoBags::parse(ammo.clip_size, ammo.required_bags)
    };
    let [ammo_slot, _] = WEAPON_1.ammo;
    let bags = kit.slots[ammo_slot].and_then(|(own, rounds)| Some(bags_of(own)?.bags(rounds))).unwrap_or(0);
    let ammo = u16::from(rung.ammo_item);
    let rounds = bags_of(ammo).map_or(0, |ammo| ammo.rounds(bags));
    kit.slots[WEAPON_1.weapon] = Some((u16::from(rung.gun_item), 1));
    kit.slots[ammo_slot] = Some((ammo, u16::try_from(rounds).unwrap_or(u16::MAX)));
    Some(profile)
}

/// A weapon of an issued kit, with the rounds of its ammunition slots and of their storage.
struct IssuedGun {
    gun: &'static Gun,
    rounds: u32,
    stored: u32,
}

impl IssuedGun {
    /// The weapon in `slots` of kit `number` of `profile`, as [`arms_in`] makes a role's: with the bots' upgrades on the one the
    /// client fires, off its base config.
    fn of(profile: &MatchProfile, number: usize, slots: &WeaponSlots) -> Result<Self, ArmError> {
        let (items, kit) = (&profile.items, &profile.kits[number]);
        let held = |slot: usize| {
            let (index, count) = kit.slots[slot]?;
            Some((items.get(usize::from(index))?, u32::from(count)))
        };
        let (weapon, _) = held(slots.weapon).ok_or(ArmError::NoWeapon { kit: number })?;
        let [first, second] = slots.ammo.map(held);
        let (round, _) = first.ok_or(ArmError::NoAmmo { kit: number })?;
        let (mods, factors) = if upgrades_on() {
            let mods = weapon.modifications.iter().map(|&(id, _)| id).collect();
            (mods, Factors::issued(items, kit, &kit.modifiers, round))
        } else {
            (Vec::new(), Factors::issued(items, kit, &[0.0; MODIFIERS], round).without_upgrades())
        };
        let gun = Dictionary::shared()
            .item(weapon.dict_id)
            .and_then(|item| gun_with_in(Table::process(), &item.name, &mods, factors))
            .ok_or(ArmError::UnknownWeapon { kit: number, dict_id: weapon.dict_id })?;
        let stacks = || first.into_iter().chain(second);
        Ok(Self {
            gun,
            rounds: stacks().map(|(_, count)| count).sum(),
            stored: stacks().map(|(stack, _)| stack.condition_or_stack).sum(),
        })
    }
}

impl Arms {
    /// Kit `number` of a profile as the match issued it: complete, with its set bonus, its ammo bags' rounds and the stacks'
    /// actual storage. A weapon in weapon 2's slot with ammunition is the pistol.
    pub(super) fn issued(profile: &MatchProfile, number: usize) -> Result<&'static Self, ArmError> {
        let primary = IssuedGun::of(profile, number, &WEAPON_1)?;
        let pistol = match IssuedGun::of(profile, number, &WEAPON_2) {
            Ok(second) => Some((second.gun, second.rounds)),
            Err(ArmError::NoWeapon { .. } | ArmError::NoAmmo { .. }) => None,
            Err(error) => return Err(error),
        };
        let arms = Self { primary: (primary.gun, primary.rounds), pistol, reserve: primary.stored };
        // As in gun_with_in, one entry for each combination, kept for good: the whole of the arms is the key, a gun by where it is
        // kept (each is kept once).
        type Key = ((usize, u32), Option<(usize, u32)>, u32);
        static ISSUED: std::sync::Mutex<BTreeMap<Key, &'static Arms>> = std::sync::Mutex::new(BTreeMap::new());
        let kept_at = |(gun, rounds): (&'static Gun, u32)| (std::ptr::from_ref(gun) as usize, rounds);
        let key: Key = (kept_at(arms.primary), arms.pistol.map(kept_at), arms.reserve);
        let mut issued = ISSUED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(*issued.entry(key).or_insert_with(|| Box::leak(Box::new(arms))))
    }

    /// The profile's stacks that kit `number`'s weapon 1 fires from, by the slot: two kits of the same stacks spend the same
    /// rounds.
    pub(super) fn ammo_stacks(profile: &MatchProfile, number: usize) -> [Option<u16>; 2] {
        WEAPON_1.ammo.map(|slot| profile.kits[number].slots[slot].map(|(index, _)| index))
    }

    /// The `k`-th kit (0 on) of a bot of `role` with `equipment`
    /// (`loadouts::bot_kits`). No pistol: the bots carry none. `None` for
    /// a kit that is not there or a weapon not in the game data ([`guns`]).
    pub(super) fn of_kit(equipment: BotEquipment, role: BotRole, k: usize) -> Option<&'static Arms> {
        // One table for each setting of the kit and upgrade switches (the kit's pieces and skills decide the arms).
        static ALL: [std::sync::OnceLock<ArmsTable>; KitSwitches::SLOTS] = [const { std::sync::OnceLock::new() }; KitSwitches::SLOTS];
        let rusher = equipment.rusher.worn_in(equipment.tier);
        ALL[KitSwitches::current().slot()].get_or_init(|| {
            let mut table = Vec::new();
            for tier in BotTier::ALL {
                // The rusher kits the game data can make: the others are
                // the old table (`RusherKit::worn_in`).
                for rusher in tier.rusher_kits().iter().copied() {
                    if rusher.worn_in(tier) != rusher {
                        continue;
                    }
                    for role in BotRole::ALL {
                        let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                        let kits = bot_kits(equipment, role);
                        for (k, kit) in kits.iter().enumerate() {
                            table.push(((tier, rusher, role, k), arms_of(kit, &bot_kit_modifiers(&kits, k))));
                        }
                    }
                }
            }
            table
        })
        .iter()
        .find(|(key, _)| *key == (equipment.tier, rusher, role, k))
        .and_then(|(_, arms)| arms.as_ref())
    }

    /// Every kit of a bot of `role` with `equipment`, in its order.
    pub(super) fn kits_of(equipment: BotEquipment, role: BotRole) -> Vec<&'static Arms> {
        (0..role.kit_roles().len())
            .filter_map(|k| Self::of_kit(equipment, role, k))
            .collect()
    }

    /// A role's (`BotRole::name`, the personality of that name) first kit
    /// in the lowest tier.
    pub(super) fn of_role(role: &str) -> Option<&'static Arms> {
        let role = BotRole::ALL.into_iter().find(|each| each.name() == role)?;
        Self::of_kit(
            BotEquipment::of(BotTier::Low, RusherKits::default()),
            role,
            0,
        )
    }

    /// For the tests of how a kind of weapon is fired, reloaded and switched
    /// from: the first bots' weapons by role (the Uzi's magazine, the
    /// AK-74U's, the TOZ-34's two barrels, the Mosin's clip of 5 loaded
    /// round by round, the SPAS-12's of 8), with a life's rounds as their
    /// kits had them (the most their bags take) and
    /// `loadouts::BOT_AMMO_LIVES` lives of storage.
    #[cfg(test)]
    pub(super) fn of_test_role(role: &str) -> Option<&'static Arms> {
        let (item, rounds) = match role {
            "flanker" => ("uzi", 200),
            "support" => ("ak_74u", 90),
            "rusher" => ("toz_34", 60),
            "camper" => ("mosin_nagant", 30),
            "shotgunner" => ("spas_12", 40),
            _ => return None,
        };
        Some(Box::leak(Box::new(Arms {
            primary: (gun(item)?, rounds),
            pistol: None,
            reserve: rounds * survarium::v026g::loadouts::BOT_AMMO_LIVES,
        })))
    }

    /// For a bot whose personality is no role (a tuning's own): the
    /// support's, the middle of the four.
    pub(super) fn fallback() -> &'static Arms {
        Self::of_role(BotRole::Support.name()).expect("the support's weapon is in the game data")
    }
}

/// A life's weapons and which is in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hands {
    pub(super) primary: Load,
    pub(super) pistol: Option<Load>,
    /// The pistol is in hand.
    pub(super) pistol_out: bool,
}

impl Hands {
    /// At a spawn: weapon 1 in hand (PROVEN: at a spawn kit slot 7 is in
    /// hand, else slot 10, 0x2DADC6).
    pub(super) fn of(arms: &Arms) -> Self {
        Self {
            primary: Load::of(arms.primary.0, arms.primary.1),
            pistol: arms.pistol.map(|(gun, carried)| Load::of(gun, carried)),
            pistol_out: false,
        }
    }

    pub(super) fn held(&self) -> &Load {
        match (self.pistol_out, &self.pistol) {
            (true, Some(pistol)) => pistol,
            _ => &self.primary,
        }
    }

    pub(super) fn held_mut(&mut self) -> &mut Load {
        match (self.pistol_out, &mut self.pistol) {
            (true, Some(pistol)) => pistol,
            _ => &mut self.primary,
        }
    }

    /// Weapon 1 is dry and the pistol has rounds: time to take it, ms
    /// (weapon 1 put away, the pistol taken out); `None` otherwise.
    pub(super) fn switch_ms(&self) -> Option<u32> {
        let pistol = self.pistol.filter(|p| !p.dry())?;
        (!self.pistol_out && self.primary.dry())
            .then_some(self.primary.gun.hide_ms + pistol.gun.show_ms)
    }
}

impl Load {
    /// [Gap 3] Since when a round-by-round reload's loop runs (its key's tick), if one does.
    pub(super) fn loading_since(&self) -> Option<u32> {
        self.loading.map(|loading| loading.at)
    }

    /// [Gap 3] The loop the ledger runs is not the client's: a world showed the weapon out of its reload.
    pub(super) fn stop_loading(&mut self) {
        self.loading = None;
    }
}

/// [Gap 3, F7] Where the weapon in hands is in its state machine (`m_logic`, weapon +0x320), by the index the world saves:
/// an index into the gun's own states in the order its cook makes them, show, hide, idle, reload, fire, then
/// `chamber_a_round` when it has one, throw grenade, melee (`item_params::GunStates`, the cook 0x30B9A0 into 0x2DF780;
/// srp-validate `InHand::state_index`). Every gun has the first five (`GunStates::from_config` refuses a config without
/// them), so idle is index 2 and reload index 3 for every gun; the class of the reload state (a magazine's 303, a
/// double-barrel's 311, a pistol's 314, a tube's 306) does not move its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GunAt {
    /// Idle (`state+124h` id 3): no clip of the weapon under way, so every shot and reload the client took by the world's
    /// time is done and in its magazine.
    Idle,
    /// Reload (id 4): the client's reload runs at the world's time. A magazine is refilled at the reload clip's end
    /// (`load_magazine` 0x2E17D0, called from the reload state's animation end 0x310E40; `saved_mixing_tree.md` "A
    /// weapon's clip position": 2,352 of 2,384 refills by the next world exactly when the end was due, never before), so
    /// the saved rounds are those before the reload (a gun that chambers on reload moves its chambered round into the
    /// magazine at the state's start, `weapon_core_reload_state::initialize` 0x30FDB0: the same total). A tube's loop
    /// fills DURING the state, one round a round clip (`reload_one_round` 0x2E1A00, 0x2E1A82): its saved rounds are
    /// those loaded so far.
    Reloading,
    /// Show, hide, fire, chamber, throw, melee: a clip of the weapon under way (a shot whose round may or may not have
    /// left by the world's time).
    Busy,
}

impl GunAt {
    /// The cook's order: show 0, hide 1, idle 2, reload 3, fire 4, the rest after.
    const IDLE: u8 = 2;
    const RELOAD: u8 = 3;

    pub(crate) fn of_index(index: u8) -> Self {
        match index {
            Self::IDLE => Self::Idle,
            Self::RELOAD => Self::Reloading,
            _ => Self::Busy,
        }
    }
}

/// [Gap 3, F7] A trusted world's word on a bot's own weapon in hands, at the world's time: its state, the rounds it holds
/// and the rounds of its ammo in the kit's stacks. Read from the world's typed views (`world_validation::PlaceWorld`, the
/// world format's one definition).
///
/// - The rounds it holds: `m_ammo_in_magazine` (+0x5E5) and, for a gun with a chamber state, its chambered round
///   (`m_is_round_chambered` +0x5F1), which is ON TOP of the magazine (a chamber gun holds its capacity + 1, 0x2E39D0).
///   That total drops at the shot for every gun: a chamber gun's shot empties the chamber (`instant_fire` 0x2E253C)
///   and its chamber clip's end takes one from the magazine into it (0x310E70), any other's shot takes one from the
///   magazine (0x2E2545).
/// - The ammo: a reload loads from the stack the weapon is bound to and takes the rounds off it in the same call
///   (`load_magazine` 0x2E17D0: weapon +538h, the item's `m_amount`); a bot's weapon draws from the lowest non-empty kit
///   slot holding its ammo (exactness on 60 live recordings: 9,107 exact bot reloads from slot 8, then 9, then 11). So
///   the ammo is every stack of the kit in use holding the item the weapon's first ammo slot holds ([`WeaponSlots`]). A gun
///   of Arms Race's ladder draws from the stacks in its weapon's ammo slots (`weapon_pickup::Recipe::Ladder`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GunWorld {
    /// The world's time.
    pub(super) at: u32,
    /// The kit in use (`current_index`).
    pub(super) kit: u8,
    /// The kit slot whose weapon is in hands (`m_active_slot`, inventory +0x170).
    pub(super) slot: u8,
    pub(crate) state: GunAt,
    /// The rounds it holds: the magazine and the chambered round.
    pub(super) rounds: u32,
    /// `None`: the slot holds no stack of the kit's in this world (how the client keeps a stack it has emptied is not
    /// read here, so an absent stack says nothing).
    pub(super) spare: Option<u32>,
    /// The pressure of its mechanism (client patch 420: a Tikhar's tank), 0 to 255; `None` for a gun without one.
    pub(super) pressure: Option<u8>,
}

impl GunWorld {
    /// The weapon in hands of a living place, with `guns` the world's weapon states by slot (`PlaceWorld::guns`): one whose
    /// kit items the world names as its own (the header's owner: this place, the kit in use, the slot), or the ladder's gun
    /// that `pick`, the pickup record's of the hands slot, names. `None`: a dead body, an inventory not read, another gun
    /// picked up, or a gun never put in a hand since its cook (no state machine saved).
    /// `profile` names the kit's items; `stacks` are the world's stacks by slot (`PlaceWorld::stacks`).
    pub(crate) fn of(
        at: u32,
        supplies: &survarium::v026g::match_msgs::players::Supplies,
        guns: &[(u8, srp_validate::world::WeaponState)],
        (pick, stacks): (Option<Recipe>, &[(u8, u16)]),
        profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    ) -> Option<Self> {
        if !supplies.alive || !supplies.inventory_read {
            return None;
        }
        let slot = supplies.hands_slot?;
        let (_, gun) = guns.iter().find(|(at, _)| *at == slot)?;
        let in_hand = gun.in_hand()?;
        let rounds = u32::from(gun.ammo_in_magazine()) + u32::from(gun.round_chambered() == Some(true));
        let stacks: Vec<u32> = match pick {
            // The copy and its ammunition name the place they were cooked for, not always their holder.
            Some(Recipe::Ladder(_)) => ladder_stacks(slot, stacks),
            None | Some(Recipe::Kit(_) | Recipe::Desk(_)) => {
                // The kit's own weapon in that slot: the one `Supplies` found under this place's header (a picked gun is not).
                supplies.items.iter().find(|item| item.slot == Some(slot))?.magazine?;
                let [ammo_slot, _] = WeaponSlots::of(slot)?.ammo;
                let ammo = profile
                    .kits
                    .get(usize::from(supplies.kit))
                    .and_then(|kit| kit.slots.get(ammo_slot).copied().flatten())
                    .and_then(|(index, _)| profile.items.get(usize::from(index)))
                    .map(|item| item.dict_id);
                supplies
                    .items
                    .iter()
                    .filter(|item| item.stack && Some(item.dict_id) == ammo && item.slot.is_some())
                    .filter_map(|item| item.in_hand.map(u32::from))
                    .collect()
            }
        };
        Some(Self {
            at,
            kit: supplies.kit,
            slot,
            state: GunAt::of_index(in_hand.state_index()),
            rounds,
            spare: (!stacks.is_empty()).then(|| stacks.iter().sum()),
            pressure: gun.mechanism().map(|mechanism| mechanism.pressure),
        })
    }

    /// All its rounds: those it holds and its ammo's, where the world shows them.
    pub(crate) fn carried(&self) -> Option<u32> {
        Some(self.rounds + self.spare?)
    }

    /// The weapon in hands is weapon 2, a bot's pistol.
    pub(super) fn pistol_out(&self) -> bool {
        usize::from(self.slot) == WEAPON_2.weapon
    }
}

/// The rounds of the stacks a ladder gun in weapon slot `slot` fires from, of the world's `stacks` by slot.
fn ladder_stacks(slot: u8, stacks: &[(u8, u16)]) -> Vec<u32> {
    let Some(slots) = WeaponSlots::of(slot) else { return Vec::new() };
    stacks.iter().filter(|(at, _)| slots.ammo.contains(&usize::from(*at))).map(|&(_, rounds)| u32::from(rounds)).collect()
}

/// [Gap 3] What the ledger held at a tick's keys ([`super::reflex::Reflex::keys_sent`]): the weapon in hand's rounds, its
/// ammo, and the reload it counted under way (its end, the tick of its key) if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) now: u32,
    pub(super) rounds: u32,
    pub(super) spare: u32,
    pub(super) reload: Option<KeptReload>,
    /// The pistol was the weapon in hand.
    pub(super) pistol_out: bool,
}

/// [Gap 3] A reload the ledger counted under way at a tick: when its key went and when it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeptReload {
    pub(super) at: u32,
    pub(super) until: u32,
}

/// [Gap 3] [measure] What the worlds did to a life's gun ledger ([`super::reflex::Reflex::gun_world`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GunReads {
    /// Worlds laid against the ledger (an idle weapon or a reload), and those with no tick kept at or before them.
    pub(super) read: u32,
    pub(super) unkept: u32,
    /// Idle worlds whose magazine the ledger had otherwise at that tick, and the rounds put right in all.
    pub(super) rounds_off: u32,
    pub(super) rounds_moved: u32,
    /// Idle worlds whose ammo the ledger had otherwise.
    pub(super) spare_off: u32,
    /// A reload the ledger counted under way that the world shows over with its magazine filled (it ended sooner), and
    /// one it shows over with the magazine as before (the client never took the key).
    pub(super) reload_ended: u32,
    pub(super) reload_lost: u32,
    /// A reload the world shows that the ledger had not counted (the client's own, e.g. the trigger on an empty weapon).
    pub(super) reload_found: u32,
    /// [Gap 3] Reload clip ends read from the worlds' mixing trees ([`ReloadClip`]), those that moved the ledger's end and
    /// by how many ms in all, and reload clips a world showed being cancelled. [3B (a)] Of those read, the ends foretold
    /// from a knot ([`ReloadClip::Foretold`]).
    pub(super) clip_read: u32,
    pub(super) clip_foretold: u32,
    pub(super) clip_moved: u32,
    pub(super) clip_moved_ms: u64,
    pub(super) clip_cancelled: u32,
}

impl GunReads {
    /// The counts as a log line: `worlds read 120 (unkept 2), rounds off 5 (moved 9), ...`.
    pub(super) fn line(&self) -> String {
        format!(
            "worlds read {} (unkept {}), rounds off {} (moved {}), ammo off {}, reloads ended {}, lost {}, found {}; reload clips read {} (foretold {}), moved {} ({} ms in all), cancelled {}",
            self.read,
            self.unkept,
            self.rounds_off,
            self.rounds_moved,
            self.spare_off,
            self.reload_ended,
            self.reload_lost,
            self.reload_found,
            self.clip_read,
            self.clip_foretold,
            self.clip_moved,
            self.clip_moved_ms,
            self.clip_cancelled
        )
    }
}

impl std::ops::AddAssign for GunReads {
    fn add_assign(&mut self, other: Self) {
        self.read += other.read;
        self.unkept += other.unkept;
        self.rounds_off += other.rounds_off;
        self.rounds_moved += other.rounds_moved;
        self.spare_off += other.spare_off;
        self.reload_ended += other.reload_ended;
        self.reload_lost += other.reload_lost;
        self.reload_found += other.reload_found;
        self.clip_read += other.clip_read;
        self.clip_foretold += other.clip_foretold;
        self.clip_moved += other.clip_moved;
        self.clip_moved_ms += other.clip_moved_ms;
        self.clip_cancelled += other.clip_cancelled;
    }
}

/// [Gap 3] The time group of the weapon's reload lexeme (`get_user_hands_lexeme_impl` 0x31EBD0 gets it from the reload
/// state, `push 4` at 0x30E27E; the pistol's 0x30FF2B and the double barrel's 0x30F643 too).
const RELOAD_TIME_GROUP: u8 = 4;

/// [Gap 3] What a world's mixing tree says of the reload clip under way in a bot's hands (`super::clip_tree::AnimEvents`):
/// the hands' reload node (time group 4, not its item's own-object twin) holds its next animation event, and a clip's
/// end (type 4 or 0Ch) is when the magazine fills (`on_animation_end_impl` 0x310E40). Read against the next world:
/// refilled iff that end is at or before it in 2,352 of 2,384 magazine reloads (`settle-tree` 3.3).
///
/// [3B (a)] When the node's next event is a channel knot (20h) inside the clip, the end is the knot's time-scale operand
/// carried to the clip's length ([`reload_clip_s`], [`super::clip_tree::TimeScale::reaches`]). Counted on the same 60
/// recordings (magazine and empty-clip reloads, 303 and 314; `settle-tree/an_reload_knot*.py`), by the rule as read here
/// (the clip by the world's magazine, read only when the knot lies inside it): refilled iff that end is at or before the
/// next world in 20,805 of 21,098; 102 refilled sooner (the bot waits longer than the client), 191 not refilled though
/// due (as 3.3's: no rounds left, a cancelled reload); 6,240 knots lie at or past the weapon's clip (another clip in
/// hand: not read, the ledger stands). With each clip's own length (from its end rows): 15,585 of 15,794, none sooner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReloadClip {
    /// The clip ends at this game ms (its end event).
    Ends(u32),
    /// The clip ends at this game ms, foretold from a knot before its end.
    Foretold(u32),
    /// The node's weight event is 102h: the lexeme ends at weight 0, the reload is being cancelled.
    Cancelled,
}

impl ReloadClip {
    /// The reload clip of `events`, the tree of a world made at `world_ms`; `clip_s` the length of the hands clip under
    /// way ([`reload_clip_s`]), for a knot. `None`: no reload node with a clip's end (or a knot inside a known clip), or
    /// two such nodes that disagree.
    pub(crate) fn of(events: &super::clip_tree::AnimEvents, world_ms: u32, clip_s: Option<f32>) -> Option<Self> {
        let mut found = None;
        for node in events.nodes.iter().filter(|node| node.time_group == Some(RELOAD_TIME_GROUP) && !node.own_object) {
            if node.weight.is_some_and(|(flags, _)| flags == 0x102) {
                return Some(Self::Cancelled);
            }
            let clip = match node.event {
                Some(event) if event.kind == 4 || event.kind == 0x0C => Self::Ends(events.game_ms(event.at, world_ms)),
                Some(event) if event.kind == RELOAD_KNOT => {
                    let Some(end) = clip_s
                        .filter(|clip_s| event.clip_s < *clip_s)
                        .zip(node.time_scale)
                        .and_then(|(clip_s, scale)| scale.reaches(clip_s))
                    else {
                        continue;
                    };
                    Self::Foretold(events.game_ms(end, world_ms))
                }
                _ => continue,
            };
            if found.is_some_and(|was: Self| was.end() != clip.end()) {
                return None;
            }
            found = Some(clip);
        }
        found
    }

    /// The game ms the clip ends at; `None` for a cancelled reload.
    fn end(self) -> Option<u32> {
        match self {
            Self::Ends(end) | Self::Foretold(end) => Some(end),
            Self::Cancelled => None,
        }
    }
}

/// [3B (a)] A reload node's next event of this type is a channel knot (`clip_tree::NextEvent::kind`), not the clip's end.
const RELOAD_KNOT: u8 = 0x20;

/// [3B (a)] A clip's frames as seconds: `(last key - first key) x 0.033333335` in single precision ([0xA2DC64], the clip
/// length 0x30E5C0; settle-weapon L1).
const CLIP_FRAME_S: f32 = 0.033333335;

/// The saved reload names both the hands bank and the clip within it.
/// A paired magazine uses the posture bit for exchange or replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReloadPick {
    bank: ReloadBank,
    empty: bool,
}

/// [patch 205] The clip set a two-clip reload state's world names (`AnimationWait::index_of_animation_to_wait`, the state's
/// +134h). No pick before its first selection (0FFh) or for an unknown byte.
/// The byte is `(pick * 8 + state + 144h - [+130h]) >> 2` (get_weapon_lexeme
/// 0x30FEE4, 0x30F5FA), where every reload constructor sets [+130h] to the state's own +144h (0x30E2FA, 0x30F6AC,
/// 0x30FF8C): four pairs of handles, the pair `pick + 2 x posture`, so the byte is `2 x (pick + 2 x posture)`
/// (`client-patches/rust/patches/src/vostok/reload.rs` `saved_clip`). A world carries it (written 0x30DC90, read
/// 0x30DC7C); patch 205 keeps the first pick for the whole reload (`reload.pick_*`, `docs/notes/reload-commit.md` "The
/// clips stay the reload's").
fn reload_pick(index: Option<u8>) -> Option<ReloadPick> {
    let index = index?;
    let bank = match index {
        0 | 2 => ReloadBank::First,
        4 | 6 => ReloadBank::Second,
        _ => return None,
    };
    Some(ReloadPick { bank, empty: index == 2 || index == 6 })
}

/// [3B (a)] The length in seconds of the reload hands clip the weapon `w` plays: a magazine reload's (303) one clip; an
/// empty-clip reload's (314) clip [1] from empty, else [0] (the lexeme 0x30FE90 picks slot `magazine == 0`,
/// 0x30FEA5..0x30FEC9; settle-weapon L3). [patch 205] The pick is the reload's first, as its world names it (`picked`,
/// [`reload_pick`]): the magazine fills at the seat (`reload_commit`), mid-clip, and the game keeps the empty clip. Only
/// a world with no pick yet (the reload's first selection to come) reads it from the world's `magazine`, as the game will
/// pick it. `None` for the others (the double barrel's and the round-by-round group-4 nodes are a sub-clip's, settle-tree
/// 3.3) and without the clips' lengths.
fn reload_clip_s(
    w: &survarium::v026g::weapons::WeaponParams,
    modifications: &[(u32, bool)],
    magazine: u32,
    picked: Option<ReloadPick>,
) -> Option<f32> {
    use survarium::v026g::weapons::{STATE_RELOAD_EMPTY, STATE_RELOAD_MAGAZINE};
    let [rounds_left, empty] = w.reload_hands_for(modifications, picked.map(|pick| pick.bank))?;
    let frames = match w.reload_state {
        STATE_RELOAD_MAGAZINE => rounds_left,
        STATE_RELOAD_EMPTY => {
            let from_magazine = magazine == 0;
            let second = picked.map_or(from_magazine, |pick| pick.empty);
            reload_picks::count(picked.map(|pick| pick.empty != from_magazine));
            if second { empty } else { rounds_left }
        }
        _ => return None,
    };
    Some(frames * CLIP_FRAME_S)
}

/// [patch 205] [measure] The worlds' empty-clip reload reads ([`reload_clip_s`]): by the world's pick, those of them whose
/// pick differs from the magazine's (after the seat: the old read's tactical clip), and those with no pick yet.
pub(super) mod reload_picks {
    use super::super::counters::here;

    /// One read: `Some(differed)` by the world's pick, `None` with no pick.
    pub(crate) fn count(by_pick: Option<bool>) {
        here(|c| {
            let [picked, differed, unpicked] = &c.reload_picks;
            match by_pick {
                None => unpicked.add(1),
                Some(differs) => {
                    differed.add(u64::from(differs));
                    picked.add(1);
                }
            }
        });
    }
}

/// The item of the weapon in hands of a world, of its place's `items`, as [`GunWorld::of`] takes it: the gun of the match's
/// `ladder` that `pick` names, else the kit's own one, the item `supplies` found in the hands slot under this place's header.
fn hands_item<'a>(
    supplies: &survarium::v026g::match_msgs::players::Supplies,
    pick: Option<Recipe>,
    ladder: Option<&Ladder>,
    items: &'a [MatchItem],
) -> Option<&'a MatchItem> {
    let slot = supplies.hands_slot?;
    match pick {
        Some(Recipe::Ladder(gun)) => items.get(usize::from(picked_rung(gun, ladder)?.gun_item)),
        // Supplies retains the profile's item order. Two copies of the same
        // weapon can have different magazines, so use the instance in this slot.
        None | Some(Recipe::Kit(_) | Recipe::Desk(_)) => {
            let (_, item) = supplies.items.iter().zip(items)
                .find(|(left, _)| left.slot == Some(slot) && left.magazine.is_some())?;
            Some(item)
        }
    }
}

/// [3B (a)] [`reload_clip_s`] of the weapon in hands of a world ([`hands_item`]) with its magazine in `guns`
/// (`PlaceWorld::guns`); `pick` is the pickup record's of the hands slot, `ladder` the match's.
pub(crate) fn world_reload_clip_s(
    supplies: &survarium::v026g::match_msgs::players::Supplies,
    guns: &[(u8, srp_validate::world::WeaponState)],
    pick: Option<Recipe>,
    ladder: Option<&Ladder>,
    items: &[MatchItem],
) -> Option<f32> {
    let slot = supplies.hands_slot?;
    let item = hands_item(supplies, pick, ladder, items)?;
    let (_, gun) = guns.iter().find(|(at, _)| *at == slot)?;
    let picked = match gun.in_hand().map(|in_hand| in_hand.state()) {
        Some(srp_validate::world::StateData::AnimationEnd(wait)) => reload_pick(wait.index_of_animation_to_wait()),
        _ => None,
    };
    let weapon = survarium::v026g::weapons::weapon(item.dict_id)?;
    reload_clip_s(weapon, &item.modifications, u32::from(gun.ammo_in_magazine()), picked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::item_params::item_params;

    /// [3B (a)] A world of a Vepr-12 empty reload in the sample (made at 48,600 ms): the reload node's next event a knot at
    /// 6.866667 s of its clip, its operand 1.7857145 clip seconds a second from 4.644644 s 300 ms before the world. The
    /// clip of 209 frames (6.9666677 s) ends 1,000 ms after the world; the next world (49,650) shows the magazine filled.
    fn knot_tree(kind: u8, weight: Option<(u16, u32)>) -> super::super::clip_tree::AnimEvents {
        use super::super::clip_tree::{AnimEvents, AnimNode, NextEvent, TimeScale};
        let reload = AnimNode {
            time_group: Some(RELOAD_TIME_GROUP),
            own_object: false,
            event: Some(NextEvent { kind, at: 1_000_000_944, clip_s: 6.866667 }),
            weight,
            time_scale: Some(TimeScale { scale: 1.7857145, clip_s: 4.644644, start: 999_999_700 }),
        };
        // Its item's twin (own object) with a clip's end that says otherwise: not read.
        let item = AnimNode {
            own_object: true,
            event: Some(NextEvent { kind: 0x0C, at: 1_000_000_100, clip_s: 0.0 }),
            ..reload
        };
        AnimEvents { clock: 1_000_000_000, nodes: vec![reload, item] }
    }

    #[test]
    fn a_reload_knot_foretells_the_clips_end_from_its_time_scale() {
        let vepr = 209.0 * CLIP_FRAME_S;
        assert_eq!(ReloadClip::of(&knot_tree(RELOAD_KNOT, None), 48_600, Some(vepr)), Some(ReloadClip::Foretold(49_600)));
        // The clip's length unknown, or the knot not inside it (another clip in hand): not read.
        assert_eq!(ReloadClip::of(&knot_tree(RELOAD_KNOT, None), 48_600, None), None);
        assert_eq!(ReloadClip::of(&knot_tree(RELOAD_KNOT, None), 48_600, Some(150.0 * CLIP_FRAME_S)), None);
        // A clip's end is read as it is, the length or not.
        assert_eq!(ReloadClip::of(&knot_tree(0x0C, None), 48_600, None), Some(ReloadClip::Ends(49_544)));
        assert_eq!(ReloadClip::of(&knot_tree(0x0C, None), 48_600, Some(vepr)), Some(ReloadClip::Ends(49_544)));
        // A reload being cancelled.
        assert_eq!(
            ReloadClip::of(&knot_tree(RELOAD_KNOT, Some((0x102, 1_000_000_200))), 48_600, Some(vepr)),
            Some(ReloadClip::Cancelled)
        );
        assert_eq!(ReloadClip::Foretold(49_600).end(), Some(49_600));
        assert_eq!(ReloadClip::Cancelled.end(), None);
    }

    /// [3B (a)] The hands clip a reload plays: a magazine reload's one, an empty-clip reload's [1] from empty and [0] with
    /// rounds left, none for the others or without the lengths.
    #[test]
    fn a_worlds_reload_pick_names_its_clip_set() {
        // The byte is 2 x (pick + 2 x posture): 0 and 4 the first set (not aimed, aimed), 2 and 6 the second.
        assert_eq!(reload_pick(None), None, "0FFh: no pick yet");
        assert_eq!([0, 2, 4, 6].map(|i| reload_pick(Some(i))), [
            Some(ReloadPick { bank: ReloadBank::First, empty: false }),
            Some(ReloadPick { bank: ReloadBank::First, empty: true }),
            Some(ReloadPick { bank: ReloadBank::Second, empty: false }),
            Some(ReloadPick { bank: ReloadBank::Second, empty: true }),
        ]);
        assert_eq!([1, 3, 8, 0xFE].map(|i| reload_pick(Some(i))), [None; 4], "no pick of the table");
    }

    /// A ladder gun's item is the one the ladder says, and its ammunition the stacks in its weapon's slots, whoever's header they
    /// have; the kit's own gun is the one found under the place's header, and no other picked gun is read.
    #[test]
    fn a_ladder_guns_item_and_stacks_are_read_from_its_slot() {
        use survarium::v026g::match_msgs::players::{ItemLeft, Supplies};
        let left = |slot: Option<u8>, magazine: Option<u8>| ItemLeft {
            dict_id: 1, stack: false, stored: 0, in_hand: None, condition: None, magazine, slot,
        };
        let supplies = |own: Option<u8>| Supplies {
            alive: true,
            kit: 0,
            inventory_read: true,
            items: vec![left(own.map(|_| 7), own), left(None, None), left(None, None)],
            hands_slot: Some(7),
            carried_weight: None,
            carrying: None,
        };
        let items: Vec<MatchItem> = (0..15).map(|n| MatchItem { instance_id: n + 1, ..MatchItem::default() }).collect();
        // Its guns from the last item to the first, so that a gun's number is not its item's.
        let ladder = Ladder::new(std::array::from_fn(|n| LadderGun { gun: 1, ammo: 2, gun_item: 14 - n as u8, ammo_item: 15 })).unwrap();
        let item_in = |ladder, own: Option<u8>, pick| hands_item(&supplies(own), pick, ladder, &items).map(|item| item.instance_id);
        let item = |own, pick| item_in(Some(&ladder), own, pick);
        let gun_2 = Some(Recipe::Ladder(weapon_pickup::LadderGun::new(2).unwrap()));
        assert_eq!((item(Some(5), None), item(None, None)), (Some(1), None));
        assert_eq!((item(Some(5), gun_2), item(None, gun_2)), (Some(13), Some(13)));
        assert_eq!(item_in(None, None, gun_2), None, "a match with no ladder");
        let of_place_2 = Recipe::Kit(weapon_pickup::KitGun {
            place: weapon_pickup::Place::new(2).unwrap(),
            kit: weapon_pickup::Kit::new(0).unwrap(),
            slot: weapon_pickup::WeaponSlot::First,
        });
        assert_eq!(item(None, Some(of_place_2)), None);

        let stacks = [(8, 60), (9, 30), (11, 7), (13, 2)];
        assert_eq!((ladder_stacks(7, &stacks), ladder_stacks(10, &stacks)), (vec![60, 30], vec![7]));
        assert!(ladder_stacks(14, &stacks).is_empty(), "no weapon's slot");
    }

    #[test]
    fn the_reload_clip_is_the_one_the_magazine_picks() {
        use survarium::v026g::weapons::{STATE_RELOAD_BARRELS, STATE_RELOAD_EMPTY, STATE_RELOAD_MAGAZINE};
        let ak = *survarium::v026g::weapons::weapon_named("ak_74u").unwrap();
        let with = |state, frames| survarium::v026g::weapons::WeaponParams {
            reload_state: state,
            reload_hands_frames: frames,
            ..ak
        };
        let pair = Some([150.0, 209.0]);
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_EMPTY, pair), &[], 0, None), Some(209.0 * CLIP_FRAME_S));
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_EMPTY, pair), &[], 3, None), Some(150.0 * CLIP_FRAME_S));
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_MAGAZINE, pair), &[], 0, None), Some(150.0 * CLIP_FRAME_S));
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_BARRELS, pair), &[], 0, None), None);
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_EMPTY, None), &[], 0, None), None);
        // [patch 205] After the seat the magazine is full and the world still names the empty clip: its length.
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_EMPTY, pair), &[], 30, reload_pick(Some(6))), Some(209.0 * CLIP_FRAME_S));
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_EMPTY, pair), &[], 0, reload_pick(Some(4))), Some(150.0 * CLIP_FRAME_S));
        assert_eq!(reload_clip_s(&with(STATE_RELOAD_MAGAZINE, pair), &[], 30, reload_pick(Some(2))), Some(150.0 * CLIP_FRAME_S));
    }

    #[test]
    fn the_magazines_are_the_games_and_every_bot_weapon_is_known() {
        let dictionary = Dictionary::shared();
        for gun in guns() {
            let item = dictionary.item_named(gun.item).unwrap();
            let params = item_params(item.dict_id).unwrap();
            assert_eq!(gun.magazine, params.magazine_capacity, "{}", gun.item);
        }
        every_kit_of_every_tier_is_known();
        for role in BotRole::ALL {
            let arms = Arms::of_role(role.name()).unwrap();
            assert_eq!(arms.primary.0.item, BotTier::Low.gear().of(role).weapon);
        }
        assert!(Arms::of_role("steady").is_none());
        assert_eq!(Arms::fallback().primary.0.item, "ak_74u");
    }

    /// The players' data (`SRP_GAME_DATA`), read once for the ignored tests of one run (a second `init` after a table was read
    /// is refused).
    fn live_data() {
        static READ: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        READ.get_or_init(|| survarium::v026g::game_data::init().map(|_| ()).expect("SRP_GAME_DATA reads and passes srp's checks"));
    }

    /// [A375] The humans' fastest reload and aim come from the data. The parts the hand-made numbers had are there (the
    /// weapon's 2044 -15 %, skill 108's 0.12 and skill 101's -10 %), and the worn pieces give at least gloves 1144's +15 %
    /// and 1084's -10 %; where an item's own config adds to a parameter too (item 25), the bound takes it.
    #[test]
    fn the_humans_bounds_come_from_the_data() {
        the_humans_bounds_hold();
    }

    fn the_humans_bounds_hold() -> HumanBounds {
        let mods = Modifications::shared();
        let bounds = HumanBounds::shared();
        let worn_reload = worn_bound(mods, "reload_speed_modifier", f32::max);
        let worn_aim = worn_bound(mods, "aim_time_modifier", f32::min);
        assert!(worn_reload >= 0.15 - 1e-6 && worn_aim <= -0.10 + 1e-6, "{worn_reload} {worn_aim}");
        assert!((bounds.reload_ratio - 0.85 / (1.12 + worn_reload)).abs() < 1e-6, "{bounds:?} {worn_reload}");
        let weapon_aim = weapon_shortening(mods, "parameters/aim_time");
        assert!((bounds.aim_ratio - (1.0 + weapon_aim) * (0.90 + worn_aim)).abs() < 1e-6, "{bounds:?} {worn_aim}");
        // Never above what the hand-made numbers allowed: they missed the items' own configs.
        assert!(bounds.reload_ratio <= 0.85 / 1.27 + 1e-6 && bounds.aim_ratio <= 0.80 + 1e-6, "{bounds:?}");
        eprintln!("A375 bounds {bounds:?}: worn reload {worn_reload}, worn aim {worn_aim}, weapon aim {weapon_aim}");
        bounds
    }

    /// [A375] The same on the players' data (`SRP_GAME_DATA`); run with the other live tests of this module.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_the_humans_bounds_hold() {
        live_data();
        the_humans_bounds_hold();
        // The players' data has the weapons' aim-time modifications (type 8; the tests' data has none): in the bound.
        let weapon_aim = weapon_shortening(Modifications::shared(), "parameters/aim_time");
        assert!(weapon_aim < 0.0, "{weapon_aim}");
    }

    /// A weapon's own rolls of its recoil and its aim time (the tests' data has their old keys, which no weapon has) reach what
    /// the bots go by, beside the character's.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_a_weapons_own_rolls_change_its_kick_and_its_sights() {
        live_data();
        let ak = survarium::v026g::weapons::weapon_named("ak_74m").unwrap();
        let factors = Factors { recoil: -0.05, aim_time: -0.1, ..Factors::default() };
        let (plain, rolled) = (Gun::of_kit(ak, &[], factors), Gun::of_kit(ak, &[(2084, false), (2074, false)], factors));
        // The strongest of each: the kick -10 %, the aim time -8 %.
        let share = |new: f32, old: f32| new / old;
        assert!((share(rolled.recoil_scale, plain.recoil_scale) - 0.90).abs() < 1e-3, "{}", rolled.recoil_scale);
        assert!((share(rolled.aim_ms as f32, plain.aim_ms as f32) - 0.92).abs() < 5e-3, "{} {}", rolled.aim_ms, plain.aim_ms);
        assert_eq!(Gun { recoil_scale: plain.recoil_scale, aim_ms: plain.aim_ms, ..rolled }, plain, "nothing else");
    }

    /// Every kit of every tier and each rusher kit the game data can make:
    /// its weapon is known, a life's rounds are the kit's slot, its storage
    /// the lives' worth.
    fn every_kit_of_every_tier_is_known() {
        for tier in BotTier::ALL {
            let made = tier
                .rusher_kits()
                .iter()
                .copied()
                .filter(|&kit| kit.worn_in(tier) == kit);
            for rusher in made {
                let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                for role in BotRole::ALL {
                    let kits = Arms::kits_of(equipment, role);
                    assert_eq!(kits.len(), 3, "{tier} {} {role}", rusher.name());
                    for (arms, kit_role) in kits.iter().zip(role.kit_roles()) {
                        assert_eq!(
                            arms.primary.0.item,
                            tier.gear().of_kit(kit_role, rusher).weapon
                        );
                        assert!(arms.pistol.is_none(), "the bots carry no weapon 2");
                        assert!(
                            arms.primary.1 >= arms.primary.0.magazine,
                            "{tier} {} {role}",
                            rusher.name()
                        );
                        assert_eq!(
                            arms.reserve,
                            arms.primary.1 * survarium::v026g::loadouts::BOT_AMMO_LIVES
                        );
                    }
                }
            }
        }
    }

    /// On the live game data (`SRP_GAME_DATA`, the server's file: the repo's
    /// test data lacks the 0.29a3 weapons): every rusher kit of both tiers
    /// has its arms, the SMGs with a life of 200 or 250 rounds: the armour's
    /// bags (3 at 9-10, 4 at 13-15 with `edge_torso_5`) and skill 109's bag
    /// (`loadouts::bot_ammo_bags`, since b07184eb1) times the ammo's 50-round
    /// clip. Run alone (the tables are read once a process):
    /// `SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --lib
    /// -- --ignored --exact v026g::bots::guns::tests::on_the_live_data_every_rusher_kit_has_its_arms`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data"]
    fn on_the_live_data_every_rusher_kit_has_its_arms() {
        live_data();
        every_kit_of_every_tier_is_known();
        for (tier, kit, item, rounds, magazine) in [
            (BotTier::Mid, RusherKit::Smg, "sr2m", 200, 20),
            (BotTier::Mid, RusherKit::Alt, "ump45", 200, 25),
            (BotTier::High, RusherKit::Smg, "fn_p90", 250, 50),
            (BotTier::High, RusherKit::Alt, "kriss_vector", 250, 30),
        ] {
            assert_eq!(kit.worn_in(tier), kit, "{tier} {}", kit.name());
            let rusher = BotEquipment { tier, rusher: kit, mask: BotMask::Table };
            let arms = Arms::of_kit(rusher, BotRole::Rusher, 0).expect("the arms");
            assert_eq!(arms.primary.0.item, item);
            assert_eq!(arms.primary.0.magazine, magazine, "{item}");
            assert_eq!(arms.primary.1, rounds, "{item}");
            // The flanker's third kit is the same gun.
            let third = Arms::of_kit(rusher, BotRole::Flanker, 2).expect("the arms");
            assert_eq!(third.primary.0.item, item);
        }
    }

    #[test]
    fn times_from_the_configs() {
        let [uzi, ak, toz, mosin, tt] =
            ["uzi", "ak_74u", "toz_34", "mosin_nagant", "tt_33"].map(|item| gun(item).unwrap());
        assert_eq!((uzi.shot_ms(), uzi.cycle_ms()), (100.0, 100));
        assert_eq!(ak.cycle_ms(), 93);
        assert_eq!((toz.cycle_ms(), tt.cycle_ms()), (250, 200));
        // The bolt: 375 ms of the shot and the config's 1.8 s of
        // chambering.
        assert_eq!(mosin.cycle_ms(), 375 + 1_800);
        assert_eq!(ak.reload_ms(5, 25), 3_167);
        assert_eq!((tt.reload_ms(3, 5), tt.reload_ms(0, 8)), (1_600, 3_077));
        assert_eq!((toz.reload_ms(1, 1), toz.reload_ms(0, 2)), (2_500, 3_438));
        assert_eq!(toz.reload_ms(0, 1), 3_438);
        assert_eq!(mosin.reload_ms(0, 5), 1_500 + 2_500 + 1_500);
        assert_eq!(mosin.reload_ms(3, 2), 1_500 + 1_000 + 1_500);
        // How each is fired.
        assert_eq!(uzi.handling, Handling::Burst(AutoClass::Smg));
        assert_eq!(ak.handling, Handling::Burst(AutoClass::Rifle));
        assert_eq!(toz.handling, Handling::Barrels);
        assert_eq!(mosin.handling, Handling::Bolt);
        assert_eq!(tt.handling, Handling::Semi);
        let [svd, rpd, sv98, mp153] =
            ["svd", "rpd", "sv_98", "mp_153"].map(|item| gun(item).unwrap());
        assert_eq!(svd.handling, Handling::Semi);
        assert_eq!(rpd.handling, Handling::Burst(AutoClass::Rifle));
        assert_eq!(sv98.handling, Handling::Bolt);
        assert_eq!(sv98.cycle_ms(), 273 + 2_500);
        assert_eq!(mp153.handling, Handling::Semi);
        // Every weapon of the data has its handling, and a bolt is never
        // automatic.
        for gun in guns() {
            assert_eq!(
                gun.auto,
                matches!(gun.handling, Handling::Burst(_)),
                "{}",
                gun.item
            );
            assert!(gun.magazine > 0 && gun.rpm > 0, "{}", gun.item);
        }
        // An automatic hold: a shot at its start, one per pass begun.
        assert_eq!(ak.shots_held(50), 1);
        assert_eq!(ak.shots_held(100), 2);
        assert_eq!(ak.shots_held(600), 7);
        assert_eq!(uzi.shots_held(300), 3);
        // A tier weapon from the data: the PP-2000's 750 a minute, 80 ms a
        // shot.
        assert_eq!(gun("pp2000").unwrap().cycle_ms(), 80);
        // A gun of fixed bursts: its presses are three clips apart. An automatic one has no such count.
        let burst = Gun::of(&survarium::v026g::weapons::WeaponParams { first_fire_mode: 3, ..*survarium::v026g::weapons::weapon_named("tt_33").unwrap() });
        assert_eq!((burst.auto, burst.a_press, burst.cycle_ms()), (false, 3, 600));
        assert_eq!((tt.a_press, ak.a_press), (1, 1));
    }

    /// A role's arms with the TT-33 and a clip of its ammo as weapon 2:
    /// the switch is kept for kits that have one.
    fn with_pistol(role: &str) -> &'static Arms {
        let arms = Arms::of_test_role(role).unwrap();
        Box::leak(Box::new(Arms {
            primary: (arms.primary.0, 30),
            pistol: gun("tt_33").map(|gun| (gun, 50)),
            reserve: 30,
        }))
    }

    #[test]
    fn a_life_loads_from_its_ammo_and_reloads_what_is_left() {
        // The support: a life's 90 rounds (three bags of 30), 30 in the
        // magazine, 60 to load.
        let support = Hands::of(Arms::of_test_role("support").unwrap());
        assert_eq!((support.primary.rounds, support.primary.spare), (30, 60));
        // Dry with no weapon 2: no switch, ever.
        let mut bare = Hands::of(Arms::of_test_role("camper").unwrap());
        let mosin = bare.held_mut();
        (mosin.rounds, mosin.spare) = (0, 0);
        assert!(bare.held().dry());
        assert_eq!(bare.switch_ms(), None);
        // The camper with a pistol: 30 rounds, 5 in, 25 to load; down to
        // its last 5.
        let mut camper = Hands::of(with_pistol("camper"));
        let mosin = camper.held_mut();
        assert_eq!((mosin.rounds, mosin.spare), (5, 25));
        mosin.spare = 5;
        mosin.rounds = 2;
        // Round by round: the rounds are the client's at each end of its loop.
        assert_eq!(mosin.reload(0), 1_500 + 3 * 500 + 1_500);
        assert_eq!((mosin.rounds, mosin.spare), (2, 5));
        assert!(mosin.advance(1_500 + 3 * 500, false).is_some());
        assert_eq!((mosin.rounds, mosin.spare), (5, 2));
        mosin.rounds = 0;
        assert!(mosin.needs_reload());
        assert_eq!(mosin.reload(10_000), 1_500 + 2 * 500 + 1_500);
        assert!(mosin.advance(10_000 + 1_500 + 2 * 500, false).is_some());
        assert_eq!((mosin.rounds, mosin.spare), (2, 0));
        mosin.rounds = 0;
        assert!(mosin.dry());
        // Dry: the pistol, put away and taken out.
        assert_eq!(camper.switch_ms(), Some(800 + 500));
        camper.pistol_out = true;
        assert_eq!(camper.held().gun.item, "tt_33");
        assert_eq!((camper.held().rounds, camper.held().spare), (8, 42));
        assert_eq!(camper.switch_ms(), None);
    }

    #[test]
    fn a_mod_reaches_the_guns_numbers() {
        let none = Factors::default();
        let ak = gun("ak_74u").unwrap();
        assert_eq!(ak.reload, Reload::Magazine { ms: 3167 });
        // 2044: -15 %, 3167 ms to 2692.
        let fast = gun_with("ak_74u", &[2044], none).unwrap();
        assert_eq!(fast.reload, Reload::Magazine { ms: 2692 });
        assert_eq!(Gun { reload: ak.reload, ..*fast }, *ak);
        assert!(fast.is_modded() && !ak.is_modded());
        // The same combination is the same `Gun`; nothing to change is the table's.
        assert!(std::ptr::eq(fast, gun_with("ak_74u", &[2044], none).unwrap()));
        assert!(std::ptr::eq(gun_with("ak_74u", &[], none).unwrap(), ak));
        // Gloves with +15 % reload speed (1144) on top: 2692 / 1.15.
        let gloves = Factors { reload_speed: 0.15, ..none };
        assert_eq!(gun_with("ak_74u", &[2044], gloves).unwrap().reload, Reload::Magazine { ms: 2341 });
        // The aim time follows its factor (skill 101: -10 %).
        let aim = Factors { aim_time: -0.10, ..none };
        let aimed = gun_with("ak_74u", &[], aim).unwrap();
        assert_eq!(aimed.aim_ms, (ak.aim_ms as f32 * 0.9).round() as u32);
        assert_eq!(Gun { aim_ms: ak.aim_ms, ..*aimed }, *ak);
        // [A307] The recoil factor (`ren_gloves_1`: -8 %) scales the kick and nothing else.
        let kicked = gun_with("ak_74u", &[], Factors { recoil: -0.08, ..none }).unwrap();
        assert!((kicked.recoil_scale - 0.92).abs() < 1e-6 && ak.recoil_scale == 1.0);
        assert_eq!(Gun { recoil_scale: 1.0, ..*kicked }, *ak);
        assert!(!kicked.is_modded(), "the kick's factor alone is no reload mod");
        // Gloves with +10 % chambering speed (1474): the bolt takes chamber_a_round_time / 1.1, nothing else changes.
        let mosin = gun("mosin_nagant").unwrap();
        let quick = gun_with("mosin_nagant", &[], Factors { chamber_speed: 0.1, ..none }).unwrap();
        assert_eq!(quick.chamber_ms, (mosin.chamber_ms as f32 / 1.1).round() as u32);
        assert_eq!(Gun { chamber_ms: mosin.chamber_ms, ..*quick }, *mosin);
        // A round of chambering factor 0.75 (the 12.7x54 PT) with those gloves: the bolt takes 0.75 x its time / 1.1.
        let round = gun_with("mosin_nagant", &[], Factors { chamber_speed: 0.1, chamber_round: 0.75, ..none }).unwrap();
        assert_eq!(round.chamber_ms, (mosin.chamber_ms as f32 * 0.75 / 1.1).round() as u32);
        // Skill 104 at its two ranks (+15 % weapon swap speed): taken out and put away in their times / 1.15, nothing else.
        let swift = gun_with("ak_74u", &[], Factors { swap_speed: 0.15, ..none }).unwrap();
        let near = |fast: u32, base: u32| (fast as f32 - base as f32 / 1.15).abs() <= 1.0 && fast < base;
        assert!(near(swift.show_ms, ak.show_ms) && near(swift.hide_ms, ak.hide_ms), "{ak:?} {swift:?}");
        assert_eq!(Gun { show_ms: ak.show_ms, hide_ms: ak.hide_ms, ..*swift }, *ak);
        // Inert types leave every field.
        for inert in [2074, 2084] {
            assert_eq!(*gun_with("ak_74u", &[inert], none).unwrap(), *ak, "{inert}");
        }
        // The rate of fire and the bolt's chamber follow their types.
        let rate = gun_with("ak_74u", &[2034], none).unwrap();
        assert!(rate.rpm > ak.rpm && rate.shot_ms() < ak.shot_ms());
        let mosin = gun("mosin_nagant").unwrap();
        assert!(gun_with("mosin_nagant", &[2054], none).unwrap().chamber_ms < mosin.chamber_ms);
    }

    /// A mod on a weapon loaded round by round shortens the loop's round
    /// only, and the ledger counts the first round in at the start plus the
    /// shorter round.
    #[test]
    fn a_reload_mod_on_a_shotgun_moves_the_ledger() {
        let plain = gun("spas_12").unwrap();
        let fast = gun_with("spas_12", &[2042], Factors::default()).unwrap();
        let (Reload::Rounds { start_ms, round_ms, finish_ms }, Reload::Rounds { start_ms: s, round_ms: r, finish_ms: f }) =
            (plain.reload, fast.reload)
        else {
            panic!("round by round");
        };
        assert_eq!((start_ms, finish_ms, round_ms), (1_000, 1_000, 375));
        assert_eq!((s, f), (1_000, 1_000));
        assert_eq!(r, 2_700 / 8);
        let mut load = Load {
            rounds: 0,
            spare: 30,
            ..Load::of(fast, 0)
        };
        assert_eq!(load.reload(0), 1_000 + 8 * r + 1_000);
        assert_eq!(load.advance(1_000 + r - 1, false), None);
        assert_eq!((load.rounds, load.spare), (0, 30));
        assert_eq!(load.advance(1_000 + r, false), None);
        assert_eq!((load.rounds, load.spare), (1, 29));
    }

    /// The kits' weapons with the upgrades on carry their mods, the gloves'
    /// reload speed and the bots' aim skill; off, they are the table's but
    /// for the kick's factor of the worn items (A307).
    #[test]
    fn the_upgrades_switch_decides_whether_a_kit_has_modded_guns() {
        // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
        let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
        use survarium::v026g::bot_skills::bot_modifiers;
        use survarium::v026g::loadouts::bot_kits_in;
        for tier in [BotTier::Mid, BotTier::High] {
            for role in BotRole::ALL {
                let equipment = BotEquipment::of(tier, RusherKits::default());
                let kits = bot_kits_in(equipment, role, false, true);
                let refs: Vec<&Loadout> = kits.iter().collect();
                let modifiers = bot_modifiers(&refs);
                for kit in &kits {
                    let weapon = Dictionary::shared().item(kit.slot(7).unwrap().dict_id).unwrap();
                    let base = gun(&weapon.name).unwrap();
                    let at = format!("{tier} {role} {}", weapon.name);
                    let off = arms_of_in(kit, &modifiers, false).unwrap().primary.0;
                    // Off: the table's gun but the kick's factor of the worn items (A307), which is no upgrade.
                    let worn = (1.0 + Factors::of_kit(kit, &[0.0; MODIFIERS]).recoil).max(0.0);
                    assert_eq!(Gun { recoil_scale: 1.0, ..*off }, *base, "{at}");
                    assert!((off.recoil_scale - worn).abs() < 1e-6, "{at}: {} against {worn}", off.recoil_scale);
                    let on = arms_of_in(kit, &modifiers, true).unwrap().primary.0;
                    // Skill 101, five levels: the sights up 10 % sooner.
                    assert_eq!(on.aim_ms, (base.aim_ms as f32 * 0.9).round() as u32, "{at}");
                    let light = matches!(role, BotRole::Rusher | BotRole::Flanker);
                    // The gloves of the light roles at 9-10 (`edge_gloves_2`) carry
                    // +8 % reload speed by default (1141); at 13-15 the upgrade's 10 %.
                    let (weapon_mod, gloves) = match (tier, light) {
                        (BotTier::Mid, true) => (0.10, 0.08),
                        (BotTier::High, true) => (0.12, 0.10),
                        _ => (0.0, 0.0),
                    };
                    let w = survarium::v026g::weapons::weapon_named(&weapon.name).unwrap();
                    let time = |w: &survarium::v026g::weapons::WeaponParams| {
                        Gun::of(w).reload_ms(0, w.magazine_capacity)
                    };
                    let want = survarium::v026g::weapons::WeaponParams {
                        reload_time: w.reload_time * (1.0 - weapon_mod) / (1.0 + gloves),
                        ..*w
                    };
                    assert_eq!(on.reload_ms(0, w.magazine_capacity), time(&want), "{at}");
                    // The weight upgrade of the heavy roles changes no gun number
                    // but the sights (and the kick by the kit's gloves, A307).
                    if !light {
                        assert_eq!(Gun { aim_ms: base.aim_ms, recoil_scale: base.recoil_scale, ..*on }, *base, "{at}");
                    }
                }
            }
        }
    }

    /// [A307] The tier 9-10 support's AKM kicks less than its config by its `ren_gloves_1` (the item's default modification:
    /// -8 % since revision 38, -2 % in this build's revision 34 test data), the same with the bots' upgrades on or off: the
    /// client applies it either way.
    #[test]
    fn the_gloves_factor_reaches_the_gun_with_the_upgrades_on_or_off() {
        use survarium::v026g::bot_skills::bot_modifiers;
        use survarium::v026g::loadouts::bot_kits_in;
        let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
        let mut scales = Vec::new();
        for upgrades in [true, false] {
            let kits = bot_kits_in(equipment, BotRole::Support, true, upgrades);
            let refs: Vec<&Loadout> = kits.iter().collect();
            let modifiers = bot_modifiers(&refs);
            let gun = arms_of_in(&kits[0], &modifiers, upgrades).unwrap().primary.0;
            assert_eq!(gun.item, "akmn", "upgrades {upgrades}");
            let worn = (1.0 + Factors::of_kit(&kits[0], &[0.0; MODIFIERS]).recoil).max(0.0);
            assert!(worn < 1.0 && (gun.recoil_scale - worn).abs() < 1e-6, "upgrades {upgrades}: {} against {worn}", gun.recoil_scale);
            scales.push(gun.recoil_scale);
        }
        assert_eq!(scales[0], scales[1]);
    }

    #[test]
    fn the_counters_tell_modded_reloads_and_cut_loops_apart() {
        let plain = gun("spas_12").unwrap();
        let fast = gun_with("spas_12", &[2042], Factors::default()).unwrap();
        let mut counts = ModCounts::default();
        counts.reload(plain);
        counts.reload(fast);
        let end = |loaded| LoopEnd {
            at: 0,
            loaded,
            target: 8,
            ended: 0,
            ready: 0,
        };
        counts.loop_end(plain, &end(8));
        counts.loop_end(fast, &end(3));
        let mut sum = ModCounts::default();
        sum.add(&counts);
        sum.add(&counts);
        assert_eq!(
            sum,
            ModCounts {
                reloads: 4,
                reloads_modded: 2,
                loops: 4,
                loops_modded: 2,
                loops_cut: 2,
                loops_cut_modded: 2,
            }
        );
    }

    #[test]
    fn the_held_mods_count_what_is_modded_and_what_is_past_a_players_reach() {
        let none = Factors::default();
        let mut held = HeldMods::default();
        held.add(gun("ak_74u").unwrap());
        // [A307] The kick's factor of worn gloves alone is no mod (`Gun::is_modded`).
        held.add(gun_with("ak_74u", &[], Factors { recoil: -0.08, ..none }).unwrap());
        assert_eq!(held, HeldMods::default());
        let mut counts = ModCounts::default();
        counts.reload(gun_with("ak_74u", &[], Factors { recoil: -0.08, ..none }).unwrap());
        assert_eq!((counts.reloads, counts.reloads_modded), (1, 0));
        // The owner's 13-15 rusher: weapon -12 %, gloves +10 %, skill 101 -10 %.
        let owners = Factors { reload_speed: 0.10, aim_time: -0.10, ..none };
        let mut held = HeldMods::default();
        held.add(gun_with("ak_74u", &[2043], owners).unwrap());
        held.add(gun_with("ak_74u", &[2061], none).unwrap());
        assert_eq!(
            held,
            HeldMods { bots: 1, reload: 1, aim: 1, rate: 0, chamber: 0, out_of_range: 0 }
        );
        // A rate of fire and a bolt are counted by what they change.
        held.add(gun_with("ak_74u", &[2034], none).unwrap());
        held.add(gun_with("mosin_nagant", &[2054], none).unwrap());
        assert_eq!((held.bots, held.rate, held.chamber), (3, 1, 1));
        // A reload past a player's most (-15 % and +27 % speed): 0.5 of the base.
        let absurd = Factors { reload_speed: 1.0, ..none };
        let mut held = HeldMods::default();
        held.add(gun_with("ak_74u", &[], absurd).unwrap());
        assert_eq!((held.reload, held.out_of_range), (1, 1));
        // The most a player has is not past it.
        let most = Factors { reload_speed: 0.27, aim_time: -0.20, ..none };
        let mut held = HeldMods::default();
        held.add(gun_with("ak_74u", &[2044], most).unwrap());
        assert_eq!(held.out_of_range, 0);
    }

    /// The SPAS-12 with `rounds` in it and `spare` to load.
    fn spas(rounds: u32, spare: u32) -> Load {
        Load {
            rounds,
            spare,
            ..Load::of(gun("spas_12").unwrap(), 0)
        }
    }

    #[test]
    fn a_round_by_round_reload_is_counted_at_each_end_of_the_clients_loop() {
        // The SPAS-12: a 1.0 s start, 0.375 s a round, a 1.0 s finish.
        let mut load = spas(0, 30);
        assert_eq!(load.reload(2_000), 1_000 + 8 * 375 + 1_000);
        // Nothing is in the weapon before the first end of the loop ...
        assert!(load.loading());
        assert_eq!(load.advance(2_000 + 1_000 + 374, false), None);
        assert_eq!((load.rounds, load.spare), (0, 30));
        // ... and then a round at each end; the eighth ends the loop.
        for k in 1..8 {
            assert_eq!(load.advance(2_000 + 1_000 + 375 * k, false), None);
            assert_eq!((load.rounds, load.spare), (k, 30 - k));
        }
        let end = load.advance(2_000 + 1_000 + 375 * 8 + 10, false).unwrap();
        assert_eq!((load.rounds, load.spare, load.loading()), (8, 22, false));
        assert_eq!(
            end,
            LoopEnd {
                at: 2_000,
                loaded: 8,
                target: 8,
                ended: 6_000,
                // The finish clip, and the client's lag.
                ready: 6_000 + 1_000 + CLIENT_LAG_MS,
            }
        );
        assert!(!end.cut());
        // A loop over counts nothing more.
        assert_eq!(load.advance(60_000, true), None);
        assert_eq!((load.rounds, load.spare), (8, 22));
    }

    #[test]
    fn one_shell_followed_by_the_sights_released_is_one_round_and_then_the_load_is_full() {
        let mut load = spas(0, 30);
        let ms = load.reload(0);
        // The sights held at the first end of the loop with a round in the
        // weapon: the client goes on to its finish clip with one round, and
        // the ledger has the one, not the eight the load meant.
        assert_eq!(
            load.advance(1_000 + 375, true).map(|end| end.cut()),
            Some(true)
        );
        assert_eq!((load.rounds, load.spare, load.loading()), (1, 29, false));
        assert!(ms > 1_000 + 375 + 1_000);
        // The sights let go for the next reload: the loop runs to the full
        // magazine, seven rounds more.
        let ms = load.reload(10_000);
        assert_eq!(ms, 1_000 + 7 * 375 + 1_000);
        let mut rounds = Vec::new();
        for k in 1..=7 {
            let end = load.advance(10_000 + 1_000 + 375 * k, false);
            rounds.push(load.rounds);
            assert_eq!(end.is_some(), k == 7);
        }
        assert_eq!(rounds, [2, 3, 4, 5, 6, 7, 8]);
        assert_eq!((load.rounds, load.spare), (8, 22));
    }

    #[test]
    fn the_ledger_has_the_rounds_for_any_load_of_one_to_eight() {
        for room in 1..=8u32 {
            let mut load = spas(8 - room, 100);
            let ms = load.reload(500);
            assert_eq!(ms, 1_000 + 375 * room + 1_000, "{room}");
            // Held at the end of the k-th round: k rounds, the rest left.
            for cut in 1..=room {
                let mut load = load;
                for k in 1..cut {
                    assert_eq!(load.advance(500 + 1_000 + 375 * k, false), None);
                }
                let end = load.advance(500 + 1_000 + 375 * cut, true).unwrap();
                assert_eq!(end.loaded, cut, "{room} {cut}");
                assert_eq!(end.cut(), cut < room);
                assert_eq!((load.rounds, load.spare), (8 - room + cut, 100 - cut));
                assert_eq!(end.ready, end.ended + 1_000 + CLIENT_LAG_MS);
            }
            // Never held: the room is filled, and no more.
            let end = load.advance(500 + 1_000 + 375 * room, false).unwrap();
            assert_eq!((end.loaded, end.target), (room, room));
            assert_eq!((load.rounds, load.spare), (8, 100 - room));
        }
        // Less ammo than room: the ammo is the load, and it ends the loop.
        let mut load = spas(2, 3);
        assert_eq!(load.reload(0), 1_000 + 3 * 375 + 1_000);
        let end = load.advance(1_000 + 3 * 375, false).unwrap();
        assert_eq!((end.loaded, end.target, end.cut()), (3, 3, false));
        assert_eq!((load.rounds, load.spare), (5, 0));
        // Nothing to load: no loop, nothing counted.
        let mut load = spas(8, 20);
        load.reload(0);
        assert!(!load.loading());
        assert_eq!(load.advance(10_000, true), None);
        assert_eq!((load.rounds, load.spare), (8, 20));
    }

    #[test]
    fn the_sights_cut_a_loop_from_the_middle_before_the_round_they_are_to_end_it_at() {
        let mut load = spas(0, 30);
        assert_eq!(load.cut_from(3), None);
        load.reload(2_000);
        // The third round ends at 1.0 + 3 x 0.375 s: from the middle of
        // the 0.375 s before it.
        assert_eq!(load.cut_from(3), Some(2_000 + 1_000 + 2 * 375 + 187));
        // Held from there, the loop ends at that round with three rounds.
        let from = load.cut_from(3).unwrap();
        assert_eq!(load.advance(from, false), None);
        assert_eq!(
            load.advance(2_000 + 1_000 + 3 * 375, true)
                .map(|e| e.loaded),
            Some(3)
        );
        // The last round ends the loop anyway: nothing to cut. Nor with a
        // load of three or less asked to stop at three.
        let mut load = spas(0, 30);
        load.reload(0);
        assert_eq!(load.cut_from(8), None);
        assert_eq!(load.cut_from(9), None);
        let mut load = spas(6, 30);
        load.reload(0);
        assert_eq!(load.cut_from(3), None);
        // Three put in already: the next round-end, not one past.
        let mut load = spas(0, 30);
        load.reload(0);
        for k in 1..=3 {
            load.advance(1_000 + 375 * k, false);
        }
        assert_eq!(load.cut_from(3), Some(1_000 + 3 * 375 + 187));
        // A magazine has no loop.
        let mut ak = Load::of(gun("ak_74u").unwrap(), 90);
        ak.rounds = 0;
        ak.reload(0);
        assert_eq!(ak.cut_from(1), None);
    }

    #[test]
    fn a_magazine_or_a_pistols_clip_is_counted_in_at_once_as_before() {
        let mut ak = Load::of(gun("ak_74u").unwrap(), 90);
        ak.rounds = 5;
        ak.spare = 60;
        assert_eq!(ak.reload(0), 3_167);
        assert_eq!((ak.rounds, ak.spare, ak.loading()), (30, 35, false));
        assert_eq!(ak.advance(10_000, true), None);
        assert_eq!((ak.rounds, ak.spare), (30, 35));
        let mut tt = Load::of(gun("tt_33").unwrap(), 50);
        tt.rounds = 0;
        tt.spare = 42;
        assert_eq!(tt.reload(0), 3_077);
        assert_eq!((tt.rounds, tt.spare, tt.loading()), (8, 34, false));
        let mut toz = Load::of(gun("toz_34").unwrap(), 20);
        toz.rounds = 0;
        toz.spare = 20;
        assert_eq!(toz.reload(0), 3_438);
        assert_eq!((toz.rounds, toz.spare, toz.loading()), (2, 18, false));
    }

    #[test]
    fn the_guns_that_load_round_by_round_are_the_datas() {
        // By the reload state of the config, not by the kind of gun: the
        // semi-automatic shotguns and the pump and lever ones are in it, the
        // two-barrel guns are not.
        for item in ["spas_12", "mp_153", "benelli_m4", "rem_870", "mosin_nagant"] {
            assert!(
                matches!(gun(item).unwrap().reload, Reload::Rounds { .. }),
                "{item}"
            );
        }
        assert!(matches!(
            gun("toz_34").unwrap().reload,
            Reload::Barrels { .. }
        ));
        let spas = gun("spas_12").unwrap();
        assert_eq!(
            spas.reload,
            Reload::Rounds {
                start_ms: 1_000,
                round_ms: 375,
                finish_ms: 1_000
            }
        );
    }

    /// [A307] The kits that wear `ren_gloves_1` get its recoil modifier from the game data (negative: less kick), and their guns'
    /// kick scale is `1 +` the kit's sum.
    #[test]
    fn a_kit_with_the_ren_gloves_kicks_less() {
        let gloves = Dictionary::shared().item_named("ren_gloves_1").expect("ren_gloves_1").dict_id;
        let own = item_added(gloves, &[], "recoil_modifier");
        assert!(own < 0.0, "ren_gloves_1's recoil modifier {own}");
        let mut seen = 0;
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let equipment = BotEquipment { tier, rusher: tier.rusher_kits()[0], mask: BotMask::Table };
                for kit in bot_kits(equipment, role) {
                    if !kit.items.iter().any(|item| item.dict_id == gloves) {
                        continue;
                    }
                    seen += 1;
                    let none = [0.0; MODIFIERS];
                    let factors = Factors::of_kit(kit, &none);
                    assert!(factors.recoil <= own + 1e-6, "{tier:?} {role:?}: {}", factors.recoil);
                }
            }
        }
        assert!(seen > 0, "no kit wears ren_gloves_1");
    }
}
