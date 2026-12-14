//! Numeric equipment changes. Set membership and existing bonus values come
//! from the host's game data in lab match options. Slot counts stay fixed.
use crate::{Stat, Table, WeaponId};
use srp_modifier_kinds::{SET_MODIFIER, SetLine, SetLines, SrpModifier};

pub const SET_TAG: u8 = 14;
pub const MAX_SETS: usize = 32;
pub const PARTS: [&str; 12] = [
    "brain",
    "face",
    "front",
    "back",
    "left_forearm",
    "right_forearm",
    "left_arm",
    "right_arm",
    "left_hip",
    "right_hip",
    "left_foot",
    "right_foot",
];

/// The game and the balance build read the same values through two config readers.
pub enum Hit { Ranged, Toxic }

pub trait Config {
    fn armour(&self) -> bool;
    fn number(&self, section: &str, key: &str) -> Option<f32>;
    fn chamber(&self) -> bool;
    fn protection(&self, part: &str, kind: Hit) -> Option<f32>;
}

/// A value of the game data, as the exe reads it.
pub fn base(weapon: &impl Config, stat: Stat) -> Option<f32> {
    if weapon.armour() {
        return match stat {
            Stat::Weight => weapon.number("parameters", "weight"),
            Stat::Armor | Stat::Back | Stat::Arms => PARTS.iter().filter(|part| Stat::physical(part) == stat)
                .find_map(|part| weapon.protection(part, Hit::Ranged)),
            Stat::Anomaly => PARTS.iter().find_map(|part| weapon.protection(part, Hit::Toxic)),
            _ => None,
        };
    }
    if stat.profile_value() { return None }
    if stat.pattern() { return Some(1.0) }
    if !stat.for_gun() || stat.motion() { return None }
    let (section, key) = stat.key();
    let own = weapon.number(section, key);
    match stat {
        // query_weapon_states 0x30B393, 0x30B3CB: the whole reload's time when it has none.
        Stat::ReloadStart | Stat::ReloadEnd => own.or_else(|| weapon.number("parameters", "reload_time")),
        // Read only for a gun whose states have chambering (0x30B42B); none has no such value.
        Stat::Chamber => weapon.chamber().then_some(own).flatten(),
        // load_config_parameters 0x30AC6D: 0.2.
        Stat::AimTime => own.or(Some(0.2)),
        // weapon_dispersion_parameters::load 0x330FE3, 0x331034: 1.
        Stat::HipSpread | Stat::AimSpread => own.or(Some(1.0)),
        // dictionary_item_params::load 0x2C8420: a modifier it has not is 0.
        Stat::Movement => own.or(Some(0.0)),
        // Patch 274's keys: the rule's own when a config has none (a kick's time, the shot
        // interval of the game data's fire rate).
        _ => own.or_else(|| stat.unsaid(weapon.number("parameters", "rounds_per_minute")?)),
    }
}

impl Stat {
    pub fn for_gun(self) -> bool {
        self <= Self::CrouchRecoil || self.motion() || self.pattern() || self >= Self::SideLimit
    }

    pub fn pattern(self) -> bool {
        (Self::RecoilVersion..=Self::V2AimZoomSpread).contains(&self)
    }

    pub fn motion(self) -> bool {
        matches!(self, Self::CameraUp | Self::CameraSide | Self::CameraProfile
            | Self::GunBack | Self::GunUp | Self::GunSide)
    }

    pub fn for_armour(self) -> bool {
        matches!(
            self,
            Self::Weight | Self::Armor | Self::Arms | Self::Back | Self::Anomaly
        )
    }

    // Same grouping as content-edit's armor.tsv.
    pub fn physical(part: &str) -> Self {
        match part {
            "back" => Self::Back,
            "left_forearm" | "right_forearm" => Self::Arms,
            _ => Self::Armor,
        }
    }

    pub fn modifier(self) -> Option<Modifier> {
        Some(match self {
            Self::SetMovement => Modifier::Player(4),
            Self::SetDispersion => Modifier::Player(0),
            Self::SetCarry => Modifier::Player(5),
            Self::SetAim => Modifier::Player(20),
            Self::SetSynergy => Modifier::Player(42),
            Self::SetBreath => Modifier::Player(61),
            Self::SetBlast => Modifier::Blast,
            Self::SetQuiet => Modifier::Quiet,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modifier {
    Player(usize),
    Blast,
    Quiet,
}

impl Modifier {
    pub fn packed(self) -> Option<SrpModifier> {
        match self {
            Self::Player(_) => None,
            Self::Blast => Some(SrpModifier::BlastDamage),
            Self::Quiet => Some(SrpModifier::QuietSteps),
        }
    }
}

impl WeaponId {
    // All dictionary ids in 0.26g are below this reserved range.
    pub fn set(index: u8) -> Option<Self> {
        (usize::from(index) < MAX_SETS).then_some(Self(0x8000 | u16::from(index)))
    }
    pub fn set_index(self) -> Option<usize> {
        let n = usize::from(self.0.checked_sub(0x8000)?);
        (n < MAX_SETS).then_some(n)
    }
}

/// A bounded copy of a lab option. Each member id contributes its slot
/// and any additional slots its model covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    id: WeaponId,
    name: [u8; 48],
    len: usize,
    required: u8,
    members: [Option<(u16, u8)>; 48],
    lines: [Option<(Stat, f32)>; 2],
}

impl Set {
    /// index, name length, name, slot mask, line count, (stat, f32)*,
    /// (dictionary id, covered slots)*. The outer option carries its length.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let (&index, bytes) = bytes.split_first()?;
        let (&len, bytes) = bytes.split_first()?;
        let len = usize::from(len);
        let (key, bytes) = bytes.split_at_checked(len)?;
        if !key.starts_with(b"set.")
            || !key
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
        {
            return None;
        }
        let mut name = [0; 48];
        name.get_mut(..len)?.copy_from_slice(key);
        let (&required, bytes) = bytes.split_first()?;
        let (&count, bytes) = bytes.split_first()?;
        if required == 0 || required > 127 || !(1..=2).contains(&count) {
            return None;
        }
        let mut row = Self {
            id: WeaponId::set(index)?,
            name,
            len,
            required,
            members: [None; 48],
            lines: [None; 2],
        };
        let (lines, members) = bytes.split_at_checked(usize::from(count).checked_mul(5)?)?;
        for line in lines.chunks_exact(5) {
            let (&stat, number) = line.split_first()?;
            let stat = Stat::from_byte(stat)?;
            stat.modifier()?;
            let number = f32::from_le_bytes(number.try_into().ok()?);
            if row.base(stat).is_some() || !stat.domain().holds(number) {
                return None;
            }
            *row.lines.iter_mut().find(|line| line.is_none())? = Some((stat, number));
        }
        let mut covered = 0;
        for member in members.chunks(3) {
            let &[lo, hi, slots] = member else {
                return None;
            };
            let id = u16::from_le_bytes([lo, hi]);
            if id == 0
                || slots == 0
                || slots > 127
                || row.members.iter().flatten().any(|m| m.0 == id)
            {
                return None;
            }
            *row.members.iter_mut().find(|m| m.is_none())? = Some((id, slots));
            covered |= slots;
        }
        (covered & required == required).then_some(row)
    }

    pub fn id(&self) -> WeaponId {
        self.id
    }
    pub fn name(&self) -> &[u8] {
        self.name.get(..self.len).unwrap_or_default()
    }
    pub fn lines(&self) -> impl Iterator<Item = (Stat, f32)> + '_ {
        self.lines.iter().flatten().copied()
    }
    pub fn base(&self, stat: Stat) -> Option<f32> {
        self.lines().find(|line| line.0 == stat).map(|line| line.1)
    }
    /// Rebuild from the original kit, preserving skills and unrelated packed lines.
    pub fn apply(&self, table: &Table, block: &mut [f32; 68]) {
        for (stat, base) in self.lines() {
            let Some(new) = table.get(self.id, stat) else {
                continue;
            };
            let Some(modifier) = stat.modifier() else {
                continue;
            };
            if let Modifier::Player(index) = modifier {
                if let Some(value) = block.get_mut(index) {
                    *value = (*value - base) + new;
                }
            } else if let Some(kind) = modifier.packed()
                && let Some(packed) = block.get_mut(SET_MODIFIER)
                && let Ok(lines) = SetLines::parse(*packed)
                && let Some(new) = SetLine::new(kind, new)
            {
                let replace = |line: SetLine| if line.kind() == kind { new } else { line };
                *packed = match lines {
                    SetLines::Empty => SetLines::Empty,
                    SetLines::One(a) => SetLines::One(replace(a)),
                    SetLines::Two(a, b) => SetLines::Two(replace(a), replace(b)),
                }
                .modifier();
            }
        }
    }

    pub fn worn(&self, ids: &[u16]) -> bool {
        let covered = self
            .members
            .iter()
            .flatten()
            .filter(|m| ids.contains(&m.0))
            .fold(0, |slots, m| slots | m.1);
        covered & self.required == self.required
    }
}

#[derive(Clone, Copy)]
pub struct Sets([Option<Set>; MAX_SETS]);

impl Sets {
    pub const EMPTY: Self = Self([None; MAX_SETS]);
    pub fn insert(&mut self, set: Set) -> Option<()> {
        let slot = self.0.get_mut(set.id().set_index()?)?;
        if slot.is_some() {
            return None;
        }
        *slot = Some(set);
        Some(())
    }
    pub fn get(&self, id: WeaponId) -> Option<&Set> {
        self.0.get(id.set_index()?)?.as_ref()
    }
    pub fn iter(&self) -> impl Iterator<Item = &Set> {
        self.0.iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_preserve_unrelated_skill_and_packed_modifier_values() {
        use crate::Entry;
        let mut bytes = vec![
            0,
            5,
            b's',
            b'e',
            b't',
            b'.',
            b'x',
            1,
            2,
            Stat::SetMovement.byte(),
        ];
        bytes.extend(0.02_f32.to_le_bytes());
        bytes.push(Stat::SetQuiet.byte());
        bytes.extend(0.1_f32.to_le_bytes());
        bytes.extend([11, 0, 1]);
        let set = Set::parse(&bytes).unwrap();
        let mut original = [0.0; 68];
        original[4] = 0.07;
        let line = |kind, v| SetLine::new(kind, v).unwrap();
        let blast = line(SrpModifier::BlastDamage, -0.15);
        original[37] = SetLines::Two(blast, line(SrpModifier::QuietSteps, 0.1)).modifier();
        let mut edited = Table::EMPTY;
        edited
            .insert(Entry::new(set.id(), Stat::SetQuiet, 0.25).unwrap())
            .unwrap();
        edited
            .insert(Entry::new(set.id(), Stat::SetMovement, 0.04).unwrap())
            .unwrap();
        assert!(Entry::new(set.id(), Stat::SetQuiet, 0.101).is_none());
        let mut live = original;
        set.apply(&edited, &mut live);
        assert!((live[4] - 0.09).abs() < 1e-6);
        assert_eq!(
            live[37],
            SetLines::Two(blast, line(SrpModifier::QuietSteps, 0.25)).modifier()
        );
        let mut restored = original;
        set.apply(&Table::EMPTY, &mut restored);
        assert_eq!(restored, original);
    }

    #[test]
    fn membership_includes_copies_and_covered_slots() {
        let mut bytes = vec![
            3,
            5,
            b's',
            b'e',
            b't',
            b'.',
            b'x',
            7,
            1,
            Stat::SetMovement.byte(),
        ];
        bytes.extend(0.02_f32.to_le_bytes());
        bytes.extend([11, 0, 1, 12, 0, 2, 13, 0, 4, 14, 0, 3]);
        let set = Set::parse(&bytes).unwrap();
        assert_eq!(set.name(), b"set.x");
        assert!(set.worn(&[13, 12, 11]));
        assert!(set.worn(&[13, 14]));
        assert!(!set.worn(&[11, 12]));
        assert!(Set::parse(&bytes[..bytes.len() - 1]).is_none());
        let mut sets = Sets::EMPTY;
        sets.insert(set).unwrap();
        assert!(sets.insert(set).is_none());
        assert_eq!(
            sets.get(set.id()).unwrap().base(Stat::SetMovement),
            Some(0.02)
        );
    }
}
