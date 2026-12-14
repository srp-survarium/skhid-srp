//! Compiled 0.69d fire clips. Keep the 0.26 bind pose, event clock and
//! mixer weights. Each channel is a delta from the donor's frame zero.
#![forbid(unsafe_code)]

use super::{Profile, Stat, Table, Target, WeaponId, clip_slot};
use crate::vostok::weapon_lab::motion::Optics;
use recoil::Aim;

struct Track {
    bone: &'static [u8],
    // Normalized start/end and the four local cubic coefficients.
    axes: [&'static [[f32; 6]]; 6],
}

struct Clips {
    hands: &'static [&'static [Track]],
    body: &'static [&'static [Track]],
}

#[cfg(feature = "lab-template")]
include!(env!("SRP_LAB_JOINTS"));
#[cfg(not(feature = "lab-template"))]
static DONORS: &[(&str, Clips)] = &[];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Scales {
    camera: f32,
    arms: f32,
    gun: f32,
}

impl Scales {
    pub(super) fn new(weapon: WeaponId, table: &Table) -> Option<Self> {
        (table.get(weapon, Stat::RecoilVersion) == Some(2.0)).then(|| {
            let scale = |stat| table.get(weapon, stat).unwrap_or(1.0);
            Self {
                camera: scale(Stat::V2Camera),
                arms: scale(Stat::V2Arms),
                gun: scale(Stat::V2Gun),
            }
        })
    }

    pub(super) fn sample(
        self,
        host: &Profile,
        target: Target,
        clip: &[u8],
        phase: f32,
        bone: &[u8],
    ) -> Option<[f32; 6]> {
        let (names, scale) = match target {
            Target::Camera(_) if bone.eq_ignore_ascii_case(b"Item") => (host.hands, self.camera),
            Target::Camera(_) => (host.hands, self.arms),
            Target::Body(_) => (host.body, self.gun),
        };
        let mut slot = clip_slot(names, clip)?;
        let (_, donor) = DONORS.iter().find(|(name, _)| *name == host.name)?;
        let tracks = match target {
            Target::Camera(aim) => {
                // Some host clips are shared between the two groups.
                // Keep the firing variant (e.g. empty) inside each group.
                if aim == Aim::Aimed && slot < 4 && names.get(slot) == names.get(slot + 4) {
                    slot += 4;
                }
                donor.hands
            }
            Target::Body(optics) => {
                // In four-clip sets slots 2 and 3 are the sight-equipped
                // variants of the regular and last shot (shoot*_calim).
                if donor.body.len() == 4 && slot < 2 && optics == Optics::Equipped {
                    slot += 2;
                }
                donor.body
            }
        };
        let tracks = tracks.get(slot).or_else(|| tracks.first())?;
        let track = tracks.iter().find(|t| t.bone.eq_ignore_ascii_case(bone))?;
        let phase = phase.clamp(0.0, 1.0);
        Some(track.axes.map(|spans| {
            let Some(&[start, end, a, b, c, d]) = spans.iter().find(|s| s[1] >= phase) else {
                return 0.0;
            };
            let t = (phase - start) / (end - start);
            scale * (a + t * (b + t * (c + t * d)))
        }))
    }
}

#[cfg(all(test, feature = "lab-template"))]
#[test]
fn generated_rows_roundtrip_and_reject_missing_steps() {
    use super::{super::RECOIL_BANK, PROFILES};
    use weapon_lab::{pattern, text};

    struct Data;
    impl text::GameData for Data {
        fn weapon(&self, name: &[u8]) -> Option<WeaponId> {
            let item = PROFILES.iter().find(|row| row.name.as_bytes() == name)?;
            WeaponId::new(item.id)
        }
        fn profile(&self, id: WeaponId) -> Option<pattern::Profile> {
            pattern::Profile::find(RECOIL_BANK, id.get())
        }
        fn base(&self, _: WeaponId, stat: Stat) -> Option<f32> {
            stat.pattern().then_some(1.0)
        }
    }

    let rows = include_str!(env!("SRP_LAB_TEMPLATE"))
        .lines()
        .filter(|s| {
            s.starts_with("[wpn_") || s.starts_with("v2_") || s.starts_with("recoil_version")
        })
        .collect::<std::vec::Vec<_>>()
        .join("\n");
    assert_eq!(rows.matches("recoil_version").count(), DONORS.len());
    assert_eq!(
        rows.matches("v2_aim[").count() + rows.matches("v2_hip[").count(),
        4558
    );
    assert_eq!(text::parse(rows.as_bytes(), &Data), Ok(Table::EMPTY));

    let id = WeaponId::new(363).unwrap();
    let edited = text::parse(
        b"[wpn_ak_12]\nrecoil_version = 2\nv2_aim[1] = 2, 0, 3\nv2_aim_zoom[1] = 0.5, 0.25",
        &Data,
    )
    .unwrap();
    let rule = edited.pattern(id, RECOIL_BANK).unwrap();
    let mut row = pattern::Selection {
        aim: Aim::Aimed,
        index: 1,
        zoom: 1,
        step: rule.profile.step(Aim::Aimed, 1).unwrap(),
        zoom_recoil: 0.0,
        zoom_spread: 0.0,
    };
    edited.edit_step(id, &mut row, f32::sin_cos);
    assert_eq!(
        (row.step.strength, row.step.degrees, row.step.spread),
        (2.0, 0.0, 3.0)
    );
    assert_eq!((row.zoom_recoil, row.zoom_spread), (0.5, 0.25));
    for bad in [
        "v2_aim[99] = 1, 2, 3",
        "v2_aim[0] = 1, 2, 3",
        "v2_hip[1] = 1, 2",
        "v2_aim_zoom[9] = 0, 0",
    ] {
        assert!(text::parse(std::format!("[wpn_ak_12]\n{bad}").as_bytes(), &Data).is_err());
    }
}
