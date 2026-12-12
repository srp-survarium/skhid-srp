//! Shot motion in the lab. Match the simulator's signed peaks, sampled
//! shapes and fallback (scripts/wiki/motions.js). The game supplies the
//! phase, layer weights, blends and shot events, including during rollback.
#![forbid(unsafe_code)]

use crate::vostok::weapon_lab::motion::{Offset, Target};
use weapon_lab::{Stat, Table, WeaponId};

#[derive(Clone, Copy)]
struct Axis {
    peak: f32,
    samples: &'static [f32],
}

struct Profile {
    id: u16,
    hands: &'static [&'static str],
    body: &'static [&'static str],
    hip: [Axis; 2],
    aimed: [Axis; 2],
    gun: [Axis; 3],
}

#[cfg(feature = "lab-template")]
include!(env!("SRP_LAB_MOTIONS"));
#[cfg(not(feature = "lab-template"))]
static PROFILES: &[Profile] = &[];
#[cfg(not(feature = "lab-template"))]
const HK: [Axis; 2] = [Axis {
    peak: 0.0,
    samples: &[],
}; 2];

fn profile(weapon: WeaponId) -> Option<&'static Profile> {
    PROFILES.iter().find(|row| row.id == weapon.get())
}

pub(super) fn base(weapon: WeaponId, stat: Stat) -> Option<f32> {
    let row = profile(weapon)?;
    Some(match stat {
        Stat::CameraUp => row.aimed[0].peak,
        Stat::CameraSide => row.aimed[1].peak,
        Stat::CameraProfile => 0.0,
        Stat::GunBack => row.gun[0].peak,
        Stat::GunUp => row.gun[1].peak,
        Stat::GunSide => row.gun[2].peak,
        _ => return None,
    })
}

impl Axis {
    fn shape(self, phase: f32) -> f32 {
        if !(0.0..1.0).contains(&phase) {
            return 0.0;
        }
        let place = phase * 32.0;
        let i = place as usize;
        let at = |n: usize| {
            if self.peak != 0.0 {
                return self.samples.get(n).copied().unwrap_or(0.0) / self.peak;
            }
            // The simulator interpolates even this synthetic shape on the 33-point grid.
            if n < 6 {
                n as f32 / 6.0
            } else {
                let fall = (32.0 - n as f32) / 26.0;
                fall * fall
            }
        };
        let a = at(i);
        a + (at(i + 1) - a) * (place - i as f32)
    }

    fn angle(self, degrees: Option<f32>, phase: f32) -> Option<f32> {
        degrees.map(|peak| -(peak * self.shape(phase)).to_radians())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Camera {
    Own { up: Option<f32>, side: Option<f32> },
    Hk416 { up: f32, side: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Motion {
    weapon: WeaponId,
    camera: Camera,
    back: Option<f32>,
    up: Option<f32>,
    side: Option<f32>,
}

impl Motion {
    pub fn from_table(weapon: WeaponId, table: &Table) -> Option<Self> {
        let get = |stat| table.get(weapon, stat);
        let (up, side) = (get(Stat::CameraUp), get(Stat::CameraSide));
        let camera = match get(Stat::CameraProfile) {
            Some(1.0) => {
                let own = profile(weapon)?.aimed;
                Camera::Hk416 {
                    up: up.unwrap_or(own[0].peak),
                    side: side.unwrap_or(own[1].peak),
                }
            }
            _ => Camera::Own { up, side },
        };
        let motion = Self {
            weapon,
            camera,
            back: get(Stat::GunBack),
            up: get(Stat::GunUp),
            side: get(Stat::GunSide),
        };
        if !motion.camera_changed() && !motion.body_changed() {
            return None;
        }
        Some(motion)
    }

    pub fn camera_changed(self) -> bool {
        !matches!(
            self.camera,
            Camera::Own {
                up: None,
                side: None
            }
        )
    }

    pub fn body_changed(self) -> bool {
        self.back.is_some() || self.up.is_some() || self.side.is_some()
    }

    pub fn sample(self, target: Target, clip: &[u8], phase: f32) -> Option<Offset> {
        let row = profile(self.weapon)?;
        match target {
            Target::Camera(_) => self.hands(row, clip, phase),
            Target::Body(_) => self.body(row, clip, phase),
        }
    }

    fn hands(self, row: &Profile, clip: &[u8], phase: f32) -> Option<Offset> {
        let slot = clip_slot(row.hands, clip)?;
        let (axes, up, side) = match self.camera {
            Camera::Own { up, side } => (if slot >= 4 { row.aimed } else { row.hip }, up, side),
            Camera::Hk416 { up, side } => (HK, Some(up), Some(side)),
        };
        Some(Offset {
            z: None,
            x_angle: axes[0].angle(up, phase),
            y_angle: axes[1].angle(side, phase),
        })
    }

    fn body(self, row: &Profile, clip: &[u8], phase: f32) -> Option<Offset> {
        clip_slot(row.body, clip)?;
        Some(Offset {
            z: self.back.map(|mm| mm * 0.001 * row.gun[0].shape(phase)),
            x_angle: row.gun[1].angle(self.up, phase),
            y_angle: row.gun[2].angle(self.side, phase),
        })
    }
}

/// A resource's virtual name may include its root and file extension.
/// Compare the full configured path so idle, reload and look never match.
fn clip_slot(names: &[&str], clip: &[u8]) -> Option<usize> {
    let clip = clip.strip_prefix(b"resources/").unwrap_or(clip);
    let clip = clip.strip_suffix(b".b-spline").unwrap_or(clip);
    names
        .iter()
        .position(|name| !name.is_empty() && name.as_bytes().eq_ignore_ascii_case(clip))
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_lab::Entry;

    #[test]
    fn fallback_moves_only_the_edited_axes_of_the_shot_and_resets() {
        let still = Axis {
            peak: 0.0,
            samples: &[],
        };
        let row = Profile {
            id: 1,
            hands: &["hands/shoot"],
            body: &["body/shoot", "body/last"],
            hip: [still; 2],
            aimed: [still; 2],
            gun: [still; 3],
        };
        let id = WeaponId::new(row.id).unwrap();
        let mut table = Table::EMPTY;
        for (stat, value) in [
            (Stat::CameraUp, -0.892),
            (Stat::GunBack, 12.0),
            (Stat::GunSide, 1.0),
        ] {
            table.insert(Entry::new(id, stat, value).unwrap()).unwrap();
        }
        let m = Motion::from_table(id, &table).unwrap();
        assert!(m.hands(&row, b"hands/idle", 0.2).is_none());
        assert!(m.body(&row, b"body/reload", 0.2).is_none());
        let peak = 6.0 / 32.0;
        let eye = m
            .hands(&row, b"resources/hands/shoot.b-spline", peak)
            .unwrap();
        assert_eq!(eye.x_angle, Some(0.892_f32.to_radians()));
        assert_eq!((eye.y_angle, eye.z), (None, None));
        let body = m.body(&row, b"body/last", peak).unwrap();
        assert_eq!(body.z, Some(0.012));
        assert_eq!(body.x_angle, None);
        assert_eq!(body.y_angle, Some(-1.0_f32.to_radians()));
        for phase in [0.0, 1.0] {
            assert_eq!(m.body(&row, b"body/shoot", phase).unwrap().z, Some(0.0));
        }
        assert!(Motion::from_table(id, &Table::EMPTY).is_none());
    }

    #[cfg(feature = "lab-template")]
    #[test]
    fn copy_the_full_hk_wave_to_an_ak_and_clear_native_camera_motion() {
        let ak = PROFILES
            .iter()
            .find(|row| row.hands.iter().any(|clip| clip.contains("/ak_12/")))
            .unwrap();
        let id = WeaponId::new(ak.id).unwrap();
        let mut table = Table::EMPTY;
        for (stat, value) in [
            (Stat::CameraUp, -0.892),
            (Stat::CameraSide, 0.91),
            (Stat::CameraProfile, 1.0),
        ] {
            table.insert(Entry::new(id, stat, value).unwrap()).unwrap();
        }
        let m = Motion::from_table(id, &table).unwrap();
        for n in 0..32 {
            let at = m
                .hands(ak, ak.hands[0].as_bytes(), n as f32 / 32.0)
                .unwrap();
            assert!((at.x_angle.unwrap().to_degrees() + HK[0].samples[n]).abs() < 0.00001);
            assert!((at.y_angle.unwrap().to_degrees() + HK[1].samples[n]).abs() < 0.00001);
        }
        let hk = PROFILES
            .iter()
            .find(|row| row.hands.iter().any(|clip| clip.contains("/hk416_a5/")))
            .unwrap();
        let id = WeaponId::new(hk.id).unwrap();
        for stat in [Stat::CameraUp, Stat::CameraSide] {
            table.insert(Entry::new(id, stat, 0.0).unwrap()).unwrap();
        }
        let m = Motion::from_table(id, &table).unwrap();
        let eye = m.hands(hk, hk.hands[0].as_bytes(), 0.1875).unwrap();
        assert_eq!((eye.x_angle, eye.y_angle), (Some(0.0), Some(0.0)));
    }
}
