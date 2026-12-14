//! The weapon lab (`docs/notes/weapon-lab.md`): a match's weapon values as a
//! numbered table of overrides over the game data, its text file, its
//! messages and its bytes in a world. Pure Rust, no allocation: the match
//! server and the game's arena (the client patch) use this same code.
//!
//! - [`Stat`]: the values the lab changes, each with its [`Domain`];
//! - [`Table`]: a version's overrides, sorted, each (weapon, value) once;
//! - [`text`]: the file (`weapon-lab.txt`), read and written;
//! - [`wire`]: the save (game to server), the tables and answers (server to
//!   game), the options entry and the switch input;
//! - [`world`]: the version in force, as a world carries it.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
// No panic is reachable in the game's build (as srp-validate).
#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::arithmetic_side_effects
    )
)]

pub use recoil::pattern;
pub mod gear;
pub mod tuning;
pub mod text;
pub mod wire;
pub mod world;

/// A lab section, either a dictionary item or a numbered set (gear::Set).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WeaponId(u16);

impl WeaponId {
    pub const fn new(dict_id: u16) -> Option<Self> {
        if dict_id == 0 { None } else { Some(Self(dict_id)) }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A table's number in its match: 0 is the game data, each change the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(u32);

impl Version {
    pub const GAME_DATA: Version = Version(0);

    pub const fn new(number: u32) -> Self {
        Self(number)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    /// The version a switch from this one goes to.
    pub const fn next(self) -> Option<Version> {
        match self.0.checked_add(1) {
            Some(next) => Some(Version(next)),
            None => None,
        }
    }
}

/// The tables a game and the match server keep: the one in force and the
/// three before it. A world sent for a late join or a resync is a few
/// seconds old, and a change takes every game's answer: no world names an
/// older one.
pub const KEPT: usize = 4;

/// What numbers a value takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Domain {
    /// A whole number in `min..=max`.
    Whole { min: u16, max: u16 },
    /// A number from `low` to `max` inclusive.
    Real { low: Low, max: f32 },
}

/// A real domain's lower end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Low {
    /// This number and above.
    From(f32),
    /// Above this number (a time or a rate the game divides by).
    Above(f32),
}

impl Domain {
    pub fn holds(self, value: f32) -> bool {
        match self {
            Domain::Whole { min, max } => {
                (f32::from(min)..=f32::from(max)).contains(&value) && f32::from(value as u16) == value
            }
            Domain::Real { low, max } => {
                let above = match low {
                    Low::From(min) => value >= min,
                    Low::Above(min) => value > min,
                };
                above && value <= max
            }
        }
    }
}

macro_rules! stats {
    ($($stat:ident $name:literal $section:literal $key:literal $domain:expr;)*) => {
        /// A weapon value of the lab: its `weapon-stats.tsv` column (the
        /// file's name for it) and its config key (`content_edit.py`'s
        /// `STATS['weapon-stats']`). Its byte on the wire is its place here.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u8)]
        pub enum Stat { $($stat),* }

        impl Stat {
            pub const ALL: &'static [Stat] = &[$(Stat::$stat),*];

            /// Its `weapon-stats.tsv` column.
            pub const fn name(self) -> &'static str {
                match self { $(Stat::$stat => $name),* }
            }

            /// Its key in the weapon's config: the section and the name.
            pub const fn key(self) -> (&'static str, &'static str) {
                match self { $(Stat::$stat => ($section, $key)),* }
            }

            pub const fn domain(self) -> Domain {
                match self { $(Stat::$stat => $domain),* }
            }
        }
    };
}

const fn from(min: f32, max: f32) -> Domain {
    Domain::Real { low: Low::From(min), max }
}

const fn above(min: f32, max: f32) -> Domain {
    Domain::Real { low: Low::Above(min), max }
}

// The bounds are wide of every gun of the game data (weapon-stats.tsv); a
// time, the fire rate, a period and a scale are above 0 (the game divides by
// them or a clip runs at their pace), but chambering: guns with none have 0.
stats! {
    Damage "damage" "parameters" "bullet_damage" from(0.0, 100.0);
    Pierce "pierce" "parameters" "bullet_pierce" from(0.0, 100.0);
    Stopping "stopping" "parameters" "stopping_power" from(0.0, 100.0);
    StaminaDamage "stamina_damage" "parameters" "stamina_damage" from(0.0, 1000.0);
    NearM "near_m" "parameters" "max_damage_distance" from(0.0, 10000.0);
    FarM "far_m" "parameters" "min_damage_distance" from(0.0, 10000.0);
    FarDamage "far_damage" "parameters" "min_damage_amount" from(0.0, 100.0);
    Melee "melee" "melee/data" "k_damage" from(0.0, 100.0);
    Rpm "rpm" "parameters" "rounds_per_minute" above(0.0, 6000.0);
    Magazine "magazine" "parameters" "magazine_capacity" Domain::Whole { min: 1, max: 255 };
    Reload "reload" "parameters" "reload_time" above(0.0, 60.0);
    ReloadStart "reload_start" "parameters" "reload_start_time" above(0.0, 60.0);
    ReloadEnd "reload_end" "parameters" "reload_end_time" above(0.0, 60.0);
    Chamber "chamber" "parameters" "chamber_a_round_time" from(0.0, 60.0);
    AimTime "aim_time" "parameters" "aim_time" above(0.0, 60.0);
    ShowTime "show_time" "parameters" "show_time" above(0.0, 60.0);
    HideTime "hide_time" "parameters" "hide_time" above(0.0, 60.0);
    Zoom "zoom" "parameters" "aim_zoom_factor" above(0.0, 100.0);
    Weight "weight" "parameters" "weight" from(0.0, 1000.0);
    Movement "movement" "parameters" "movement_speed_modifier" from(-1.0, 1.0);
    Spread "spread" "dispersion" "base_dispersion" from(0.0, 1000.0);
    ShotSpread "shot_spread" "dispersion" "one_shoot_dispersion_amount" from(0.0, 1000.0);
    MaxSpread "max_spread" "dispersion" "max_dispersion" from(0.0, 1000.0);
    SpreadGrowth "spread_growth" "dispersion" "growth_speed" from(0.0, 1000.0);
    AimSpeed "aim_speed" "dispersion" "speed_of_aiming" from(0.0, 1000.0);
    HipSpread "hip_spread" "dispersion" "from_the_hip_multiplier" from(0.0, 100.0);
    AimSpread "aim_spread" "dispersion" "aim_multiplier" from(0.0, 100.0);
    ReloadSpread "reload_spread" "dispersion" "reload_dispersion_amount" from(0.0, 1000.0);
    Recoil "recoil" "recoil" "recoil_power" from(0.0, 100.0);
    TopMin "top_min" "recoil" "min_top_recoil" from(0.0, 100.0);
    TopMax "top_max" "recoil" "max_top_recoil" from(0.0, 100.0);
    LeftMin "left_min" "recoil" "min_left_recoil" from(0.0, 100.0);
    LeftMax "left_max" "recoil" "max_left_recoil" from(0.0, 100.0);
    RightMin "right_min" "recoil" "min_right_recoil" from(0.0, 100.0);
    RightMax "right_max" "recoil" "max_right_recoil" from(0.0, 100.0);
    PidP "pid_p" "recoil" "compensation_proportional_gain" from(0.0, 1000.0);
    PidI "pid_i" "recoil" "compensation_integral_gain" from(0.0, 1000.0);
    PidD "pid_d" "recoil" "compensation_derivational_gain" from(0.0, 1000.0);
    ShakeMin "shake_min" "recoil" "min_shake_recoil" from(0.0, 100.0);
    ShakeMax "shake_max" "recoil" "max_shake_recoil" from(0.0, 100.0);
    ShakeTime "shake_time" "recoil" "shake_time_scale" above(0.0, 100.0);
    SwayH "sway_h" "breath_vibration" "base_horizontal_amplitude" from(0.0, 10.0);
    SwayV "sway_v" "breath_vibration" "base_vertical_amplitude" from(0.0, 10.0);
    SwayPeriod "sway_period" "breath_vibration" "base_period" above(0.0, 1000.0);
    // Patch 274's keys (docs/notes/recoil.md): a config need not have them ([`Stat::unsaid`]).
    RecoilDelay "recoil_delay" "recoil" "compensation_delay" from(0.0, 60.0);
    KickTime "kick_time" "recoil" "kick_time" from(0.0, 60.0);
    RecoilLimit "recoil_limit" "recoil" "recoil_limit" from(0.0, 1000.0);
    FirstShot "first_shot" "recoil" "first_shot_recoil_scale" from(0.0, 100.0);
    FirstShotAfter "first_shot_after" "recoil" "first_shot_reset_time" from(0.0, 60.0);
    AimedRecoil "aimed_recoil" "recoil" "aimed_recoil_scale" from(0.0, 100.0);
    CrouchRecoil "crouch_recoil" "recoil" "crouch_recoil_scale" from(0.0, 100.0);
    Armor "armor" "hit_params" "armor" from(0.0, 1.0);
    Back "back" "hit_params" "back" from(0.0, 1.0);
    Arms "arms" "hit_params" "arms" from(0.0, 1.0);
    Anomaly "ano" "hit_params" "ano" from(0.0, 1.0);
    SetMovement "movement_speed" "set" "movement_speed" from(-0.5, 0.5);
    SetDispersion "dispersion" "set" "dispersion" from(-0.9, 1.0);
    SetCarry "max_carried_weight" "set" "max_carried_weight" from(0.0, 100.0);
    SetAim "movement_speed_when_aiming" "set" "movement_speed_when_aiming" from(-0.5, 0.5);
    SetSynergy "artefact_synergy" "set" "artefact_synergy" from(-0.9, 1.0);
    SetBreath "breath_vibration" "set" "breath_vibration" from(-0.9, 1.0);
    SetBlast "blast_damage" "set" "srp_blast_damage_modifier" from(-0.64, 0.635);
    SetQuiet "quiet_steps" "set" "srp_quiet_steps_modifier" from(-0.64, 0.635);
    // Sampled shot animations. Keep the existing wire numbers above stable.
    CameraUp "camera_wobble_up" "motion" "camera_up" from(-10.0, 10.0);
    CameraSide "camera_wobble_side" "motion" "camera_side" from(-10.0, 10.0);
    CameraProfile "camera_wobble_profile" "motion" "camera_profile" Domain::Whole { min: 0, max: 1 };
    GunBack "gun_kick_back" "motion" "gun_back" from(-100.0, 100.0);
    GunUp "gun_kick_up" "motion" "gun_up" from(-10.0, 10.0);
    GunSide "gun_kick_side" "motion" "gun_side" from(-10.0, 10.0);
    RecoilVersion "recoil_version" "pattern" "version" Domain::Whole { min: 1, max: 2 };
    V2Vertical "v2_vertical" "pattern" "vertical" from(0.0, 5.0);
    V2Horizontal "v2_horizontal" "pattern" "horizontal" from(0.0, 5.0);
    V2Randomness "v2_randomness" "pattern" "randomness" from(0.0, 5.0);
    V2Camera "v2_camera" "pattern" "v2_camera" from(0.0, 5.0);
    V2Arms "v2_arms" "pattern" "v2_arms" from(0.0, 5.0);
    V2Gun "v2_gun" "pattern" "v2_gun" from(0.0, 5.0);
    V2HipP "v2_hip_pid_p" "pattern" "v2_hip_pid_p" from(0.0, 1000.0);
    V2HipI "v2_hip_pid_i" "pattern" "v2_hip_pid_i" from(0.0, 1000.0);
    V2HipD "v2_hip_pid_d" "pattern" "v2_hip_pid_d" from(0.0, 10.0);
    V2HipCooldown "v2_hip_cooldown" "pattern" "v2_hip_cooldown" from(0.0, 10.0);
    V2HipRecovery "v2_hip_recovery_per_shot" "pattern" "v2_hip_recovery_per_shot" from(0.0, 5.0);
    V2HipAccuracy "v2_hip_accuracy" "pattern" "v2_hip_accuracy" above(0.0, 1000.0);
    V2HipStrength "v2_hip_strength" "pattern" "v2_hip_strength" from(0.0, 100.0);
    V2HipAngle "v2_hip_angle" "pattern" "v2_hip_angle" from(-360.0, 360.0);
    V2HipSpread "v2_hip_spread" "pattern" "v2_hip_spread" from(0.0, 100.0);
    V2HipZoomKick "v2_hip_zoom_kick" "pattern" "v2_hip_zoom_kick" from(-1.0, 10.0);
    V2HipZoomSpread "v2_hip_zoom_spread" "pattern" "v2_hip_zoom_spread" from(-1.0, 10.0);
    V2AimP "v2_aim_pid_p" "pattern" "v2_aim_pid_p" from(0.0, 1000.0);
    V2AimI "v2_aim_pid_i" "pattern" "v2_aim_pid_i" from(0.0, 1000.0);
    V2AimD "v2_aim_pid_d" "pattern" "v2_aim_pid_d" from(0.0, 10.0);
    V2AimCooldown "v2_aim_cooldown" "pattern" "v2_aim_cooldown" from(0.0, 10.0);
    V2AimRecovery "v2_aim_recovery_per_shot" "pattern" "v2_aim_recovery_per_shot" from(0.0, 5.0);
    V2AimAccuracy "v2_aim_accuracy" "pattern" "v2_aim_accuracy" above(0.0, 1000.0);
    V2AimStrength "v2_aim_strength" "pattern" "v2_aim_strength" from(0.0, 100.0);
    V2AimAngle "v2_aim_angle" "pattern" "v2_aim_angle" from(-360.0, 360.0);
    V2AimSpread "v2_aim_spread" "pattern" "v2_aim_spread" from(0.0, 100.0);
    V2AimZoomKick "v2_aim_zoom_kick" "pattern" "v2_aim_zoom_kick" from(-1.0, 10.0);
    V2AimZoomSpread "v2_aim_zoom_spread" "pattern" "v2_aim_zoom_spread" from(-1.0, 10.0);
    // Append V1 fields to preserve the numbers of existing lab settings.
    SideLimit "side_limit" "recoil" "side_recoil_limit" from(0.0, 1000.0);
    ShakeLimit "shake_limit" "recoil" "shake_recoil_limit" from(0.0, 1000.0);
    TopGrowth "top_growth" "recoil" "top_recoil_growth" from(-100.0, 100.0);
    TopGrowthLimit "top_growth_limit" "recoil" "top_recoil_growth_limit" from(-1000.0, 1000.0);
    LeftGrowth "left_growth" "recoil" "left_recoil_growth" from(-100.0, 100.0);
    LeftGrowthLimit "left_growth_limit" "recoil" "left_recoil_growth_limit" from(-1000.0, 1000.0);
    RightGrowth "right_growth" "recoil" "right_recoil_growth" from(-100.0, 100.0);
    RightGrowthLimit "right_growth_limit" "recoil" "right_recoil_growth_limit" from(-1000.0, 1000.0);
}

impl Stat {
    /// Its byte on the wire.
    pub const fn byte(self) -> u8 {
        self as u8
    }

    pub fn from_byte(byte: u8) -> Option<Stat> {
        Self::ALL.get(usize::from(byte)).copied()
    }

    /// The value of a weapon whose config does not say this one: the recoil
    /// rule's own (`recoil::Tuning::STOCK`), in the config's units, a kick's
    /// time the shot interval of `rounds_per_minute` (the game data's; while a
    /// table leaves it there, the kick's time follows the fire rate in force).
    /// `None` for a required value or an optional growth limit with no numeric default.
    pub fn unsaid(self, rounds_per_minute: f32) -> Option<f32> {
        let stock = recoil::Tuning::STOCK;
        let seconds = |ms: u32| ms as f32 / 1000.0;
        match self {
            Stat::RecoilDelay => Some(seconds(stock.delay_ms)),
            Stat::KickTime => Some(60.0 / rounds_per_minute),
            Stat::RecoilLimit => Some(recoil::TOP_PER_UNIT),
            Stat::SideLimit => Some(recoil::SIDE_PER_UNIT),
            Stat::ShakeLimit => Some(1.0),
            Stat::TopGrowth | Stat::LeftGrowth | Stat::RightGrowth => Some(0.0),
            Stat::FirstShot => Some(stock.first_shot_scale),
            Stat::FirstShotAfter => Some(seconds(stock.first_shot_after_ms)),
            Stat::AimedRecoil => Some(stock.aimed_scale),
            Stat::CrouchRecoil => Some(stock.crouch_scale),
            _ => None,
        }
    }

    /// The value its column name names (the file's).
    pub fn named(name: &[u8]) -> Option<Stat> {
        Self::ALL.iter().copied().find(|stat| stat.name().as_bytes() == name)
    }
}

/// One override: a weapon's value, a number of its domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    weapon: WeaponId,
    stat: Stat,
    index: u8,
    // A blank growth limit explicitly removes a configured stop. Zero is a real stop.
    bits: Option<u32>,
}

impl Entry {
    /// `None`: the number is not of the value's domain.
    pub fn new(weapon: WeaponId, stat: Stat, value: f32) -> Option<Self> {
        Self::indexed(weapon, stat, u8::from(stat.index_limit() > 0), value)
    }

    /// Indexed rows start at 1. Scalar values have no index on the wire.
    pub fn indexed(weapon: WeaponId, stat: Stat, index: u8, value: f32) -> Option<Self> {
        if (index == 0) != (stat.index_limit() == 0) || index > stat.index_limit() { return None }
        if let Some(kind) = stat.modifier().and_then(gear::Modifier::packed) {
            srp_modifier_kinds::SetLine::new(kind, value)?;
        }
        stat.domain().holds(value).then_some(Self { weapon, stat, index, bits: Some(value.to_bits()) })
    }

    pub const fn weapon(self) -> WeaponId {
        self.weapon
    }

    pub const fn stat(self) -> Stat {
        self.stat
    }

    pub fn unbounded(weapon: WeaponId, stat: Stat) -> Option<Self> {
        stat.growth_for_limit()?;
        Some(Self { weapon, stat, index: 0, bits: None })
    }

    /// `None` removes the stop on a growing or shrinking axis.
    pub fn value(self) -> Option<f32> {
        self.bits.map(f32::from_bits)
    }

    pub const fn index(self) -> u8 { self.index }

    const fn key(self) -> (WeaponId, Stat, u8) {
        (self.weapon, self.stat, self.index)
    }

    const PLACEHOLDER: Entry = Entry { weapon: WeaponId(1), stat: Stat::Damage, index: 0, bits: Some(0) };
}

/// The most overrides a table holds: a few values of a few dozen guns at a
/// time, with room. It goes to the server in [`wire::MAX_PARTS`] carriers.
pub const MAX_ENTRIES: usize = 768;

/// Why an entry does not go into a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertError {
    /// The table holds [`MAX_ENTRIES`].
    Full,
    /// It has a value for that weapon's value already.
    Twice,
}

/// A version's overrides of the game data: sorted by weapon then value,
/// each (weapon, value) at most once, [`MAX_ENTRIES`] at most. A weapon's
/// value it does not name is the game data's. The empty table is the game
/// data itself.
#[derive(Clone, Copy)]
pub struct Table {
    entries: [Entry; MAX_ENTRIES],
    len: usize,
}

impl Table {
    /// Resolve the per-item choice once per switch. Absence means the original rule.
    pub fn pattern(&self, id: WeaponId, bank: &'static [u8]) -> Option<pattern::Rule> {
        if self.recoil_mode(id) != tuning::RecoilMode::V2 { return None }
        let scale = |stat| self.get(id, stat).unwrap_or(1.0);
        Some(pattern::Rule {
            profile: self.tuned_profile(id, pattern::Profile::find(bank, id.get())?),
            scales: pattern::Scales {
                vertical: scale(Stat::V2Vertical),
                horizontal: scale(Stat::V2Horizontal),
                randomness: scale(Stat::V2Randomness),
            },
        })
    }

    pub const EMPTY: Table = Table { entries: [Entry::PLACEHOLDER; MAX_ENTRIES], len: 0 };

    pub fn entries(&self) -> &[Entry] {
        self.entries.get(..self.len).unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The override of `weapon`'s `stat`, if the table has one.
    pub fn get(&self, weapon: WeaponId, stat: Stat) -> Option<f32> {
        self.get_at(weapon, stat, 0)
    }

    pub fn get_at(&self, weapon: WeaponId, stat: Stat, index: u8) -> Option<f32> {
        self.entry_at(weapon, stat, index)?.value()
    }

    /// Preserve the distinction between an absent edit and clearing a growth limit.
    pub fn entry_at(&self, weapon: WeaponId, stat: Stat, index: u8) -> Option<Entry> {
        let entries = self.entries();
        let at = entries.binary_search_by_key(&(weapon, stat, index), |entry| entry.key()).ok()?;
        entries.get(at).copied()
    }

    /// The overrides of one weapon.
    pub fn of(&self, weapon: WeaponId) -> &[Entry] {
        let entries = self.entries();
        let start = entries.partition_point(|entry| entry.weapon < weapon);
        let end = entries.partition_point(|entry| entry.weapon <= weapon);
        entries.get(start..end).unwrap_or_default()
    }

    pub fn insert(&mut self, entry: Entry) -> Result<(), InsertError> {
        let at = match self.entries().binary_search_by_key(&entry.key(), |entry| entry.key()) {
            Ok(_) => return Err(InsertError::Twice),
            Err(at) => at,
        };
        let len = self.len;
        let grown = self.entries.get_mut(at..=len).ok_or(InsertError::Full)?;
        grown.rotate_right(1);
        if let Some(slot) = grown.first_mut() {
            *slot = entry;
        }
        self.len = len.saturating_add(1);
        Ok(())
    }
}

impl PartialEq for Table {
    fn eq(&self, other: &Self) -> bool {
        self.entries() == other.entries()
    }
}

impl Eq for Table {}

impl core::fmt::Debug for Table {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.entries()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapon(id: u16) -> WeaponId {
        WeaponId::new(id).unwrap()
    }

    #[test]
    fn the_stats_are_the_spec_list_and_their_bytes_read_back() {
        assert_eq!(Stat::ALL.iter().filter(|s| s.for_gun()).count(), 94);
        for (n, stat) in Stat::ALL.iter().enumerate() {
            assert_eq!(usize::from(stat.byte()), n);
            assert_eq!(Stat::from_byte(stat.byte()), Some(*stat));
            assert_eq!(Stat::named(stat.name().as_bytes()), Some(*stat));
        }
        assert_eq!(Stat::from_byte(Stat::ALL.len() as u8), None);
        assert_eq!(Stat::named(b"reload_empty"), None);
        assert_eq!(Stat::named(b"level"), None);
    }

    #[test]
    fn every_gun_of_the_game_data_is_in_its_domains() {
        let tsv = include_str!("../../../scripts/content-edit/weapon-stats.tsv");
        let mut lines = tsv.lines();
        let header: Vec<&str> = lines.next().unwrap().split('\t').collect();
        let mut seen = 0;
        for line in lines {
            for (column, cell) in header.iter().zip(line.split('\t')) {
                let Some(stat) = Stat::named(column.as_bytes()) else { continue };
                if cell.is_empty() {
                    continue;
                }
                let value: f32 = cell.parse().unwrap();
                assert!(stat.domain().holds(value), "{column} {cell}");
                seen += 1;
            }
        }
        assert!(seen > 3000);
        // Every config column is in the table. Motion peaks come from clips.
        for stat in Stat::ALL {
            assert!(!stat.for_gun() || stat.motion() || stat.pattern() || header.contains(&stat.name()), "{}", stat.name());
        }
    }

    #[test]
    fn domains_hold_their_ends_only() {
        let magazine = Stat::Magazine.domain();
        assert!(magazine.holds(1.0) && magazine.holds(255.0) && magazine.holds(30.0));
        assert!(!magazine.holds(0.0) && !magazine.holds(256.0) && !magazine.holds(30.5));
        assert!(!Stat::Reload.domain().holds(0.0) && Stat::Reload.domain().holds(0.01));
        assert!(Stat::Chamber.domain().holds(0.0));
        assert!(Stat::Movement.domain().holds(-0.05));
        for stat in Stat::ALL {
            assert!(!stat.domain().holds(f32::NAN) && !stat.domain().holds(f32::INFINITY));
        }
    }

    #[test]
    fn a_table_stays_sorted_and_each_value_once() {
        let mut table = Table::EMPTY;
        let entries = [
            Entry::new(weapon(7), Stat::Rpm, 650.0).unwrap(),
            Entry::new(weapon(3), Stat::Damage, 0.5).unwrap(),
            Entry::new(weapon(7), Stat::Damage, 0.4).unwrap(),
        ];
        for entry in entries {
            table.insert(entry).unwrap();
        }
        assert_eq!(table.insert(entries[0]), Err(InsertError::Twice));
        let keys: Vec<_> = table.entries().iter().map(|e| (e.weapon().get(), e.stat())).collect();
        assert_eq!(keys, [(3, Stat::Damage), (7, Stat::Damage), (7, Stat::Rpm)]);
        assert_eq!(table.get(weapon(7), Stat::Rpm), Some(650.0));
        assert_eq!(table.get(weapon(7), Stat::Pierce), None);
        assert_eq!(table.of(weapon(7)).len(), 2);
        assert!(table.of(weapon(5)).is_empty());
        assert!(Entry::new(weapon(1), Stat::Magazine, 0.0).is_none());

        let mut full = Table::EMPTY;
        for n in 0..MAX_ENTRIES {
            let stat = Stat::ALL[n % Stat::ALL.len()];
            let id = 1 + (n / Stat::ALL.len()) as u16;
            full.insert(Entry::new(weapon(id), stat, if stat.modifier().is_some() { 0.0 } else { 1.0 }).unwrap()).unwrap();
        }
        assert_eq!(full.insert(Entry::new(weapon(999), Stat::Rpm, 1.0).unwrap()), Err(InsertError::Full));
        assert_eq!(full.len(), MAX_ENTRIES);
    }
}
