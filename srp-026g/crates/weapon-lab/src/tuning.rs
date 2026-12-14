//! Per-mode settings and one-based rows shared by the reader, generator, bots and game.
use crate::{
    Stat, Table, WeaponId,
    pattern::{Aim, Profile, Selection},
};

pub const CONTROLS: [[Stat; 6]; 2] = [
    [
        Stat::V2HipP,
        Stat::V2HipI,
        Stat::V2HipD,
        Stat::V2HipCooldown,
        Stat::V2HipRecovery,
        Stat::V2HipAccuracy,
    ],
    [
        Stat::V2AimP,
        Stat::V2AimI,
        Stat::V2AimD,
        Stat::V2AimCooldown,
        Stat::V2AimRecovery,
        Stat::V2AimAccuracy,
    ],
];

pub const SHOTS: [[Stat; 3]; 2] = [
    [Stat::V2HipStrength, Stat::V2HipAngle, Stat::V2HipSpread],
    [Stat::V2AimStrength, Stat::V2AimAngle, Stat::V2AimSpread],
];
pub const ZOOM: [[Stat; 2]; 2] = [
    [Stat::V2HipZoomKick, Stat::V2HipZoomSpread],
    [Stat::V2AimZoomKick, Stat::V2AimZoomSpread],
];

pub fn modes() -> impl Iterator<Item = (Aim, [Stat; 6], [Stat; 3], [Stat; 2])> {
    [Aim::Hip, Aim::Aimed]
        .into_iter()
        .zip(CONTROLS)
        .zip(SHOTS)
        .zip(ZOOM)
        .map(|(((aim, controls), shots), zoom)| (aim, controls, shots, zoom))
}

impl Stat {
    pub fn profile_value(self) -> bool {
        (Self::V2HipP..=Self::V2AimZoomSpread).contains(&self)
    }

    pub fn growth_for_limit(self) -> Option<Stat> {
        match self {
            Self::TopGrowthLimit => Some(Self::TopGrowth),
            Self::LeftGrowthLimit => Some(Self::LeftGrowth),
            Self::RightGrowthLimit => Some(Self::RightGrowth),
            _ => None,
        }
    }

    pub fn index_limit(self) -> u8 {
        match self {
            Self::V2HipStrength
            | Self::V2HipAngle
            | Self::V2HipSpread
            | Self::V2AimStrength
            | Self::V2AimAngle
            | Self::V2AimSpread => 100,
            Self::V2HipZoomKick
            | Self::V2HipZoomSpread
            | Self::V2AimZoomKick
            | Self::V2AimZoomSpread => 8,
            _ => 0,
        }
    }

    pub fn profile_base(self, mut profile: Profile, index: u8) -> Option<f32> {
        for (aim, controls, shots, zoom) in modes() {
            if let Some(n) = controls.iter().position(|&s| s == self) {
                return profile.controls(aim).get(n).copied();
            }
            if let Some(n) = shots.iter().position(|&s| s == self) {
                let row = profile.step(aim, index)?;
                return [row.strength, row.degrees, row.spread].get(n).copied();
            }
            if let Some(n) = zoom.iter().position(|&s| s == self) {
                return profile.zoom(aim, index)?.get(n).copied();
            }
        }
        None
    }
}

/// Changing an inactive row should keep the player's other profile on
/// file, but the client must identify which version would use that row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoilMode {
    V1,
    V2,
}

impl RecoilMode {
    pub fn inactive(self, stat: Stat) -> Option<Self> {
        use Stat::*;
        match self {
            Self::V1 if stat.pattern() && stat != RecoilVersion => Some(Self::V2),
            Self::V2 if matches!(
                stat,
                Recoil | TopMin | TopMax | LeftMin | LeftMax | RightMin | RightMax
                    | PidP | PidI | PidD | RecoilDelay | KickTime | RecoilLimit | SideLimit | ShakeLimit
                    | TopGrowth | TopGrowthLimit | LeftGrowth | LeftGrowthLimit | RightGrowth | RightGrowthLimit
                    | FirstShot | FirstShotAfter | AimedRecoil | CrouchRecoil | ShakeMin | ShakeMax
            ) => Some(Self::V1),
            _ => None,
        }
    }
}

impl Table {
    pub fn recoil_mode(&self, id: WeaponId) -> RecoilMode {
        if self.get(id, Stat::RecoilVersion) == Some(2.0) {
            RecoilMode::V2
        } else {
            RecoilMode::V1
        }
    }

    pub(super) fn tuned_profile(&self, id: WeaponId, mut profile: Profile) -> Profile {
        for (aim, controls, _, _) in modes() {
            for (p, stat) in profile.controls(aim).iter_mut().zip(controls) {
                if let Some(value) = self.get(id, stat) {
                    *p = value;
                }
            }
        }
        profile
    }

    pub fn edit_step(
        &self,
        id: WeaponId,
        row: &mut Selection,
        sin_cos: impl FnOnce(f32) -> (f32, f32),
    ) {
        let Some((_, _, [strength, angle, spread], [kick, zoom_spread])) =
            modes().find(|(aim, ..)| *aim == row.aim)
        else {
            return;
        };
        let step = &mut row.step;
        step.edit(
            self.get_at(id, strength, row.index)
                .unwrap_or(step.strength),
            self.get_at(id, angle, row.index).unwrap_or(step.degrees),
            sin_cos,
        );
        step.spread = self.get_at(id, spread, row.index).unwrap_or(step.spread);
        row.zoom_recoil = self.get_at(id, kick, row.zoom).unwrap_or(row.zoom_recoil);
        row.zoom_spread = self
            .get_at(id, zoom_spread, row.zoom)
            .unwrap_or(row.zoom_spread);
    }
}
