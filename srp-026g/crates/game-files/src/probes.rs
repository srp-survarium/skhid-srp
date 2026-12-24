// SPDX-License-Identifier: GPL-3.0-or-later
//! `environment_probe`: a cube of what is seen around a place, and where its light counts (0x28F3B0, 0x28FFD0).

use crate::TextureName;
use crate::config::{Fields, Value};
use crate::fault::{Fault, Parsed, Wrong};
use crate::project::one_of;
use crate::space::Metres;
use crate::weather::LitAs;

#[derive(Clone, Debug, PartialEq)]
pub struct Probe<'bytes> {
    /// What is seen from its place: sharp in the largest mip, for a rougher surface in each smaller one.
    pub cube: TextureName<'bytes>,
    /// The side that the game takes the cube to have, whatever the file's is: 32, 64, 128, 256 or 512. How many mips a
    /// surface's roughness is spread over follows from it (0x1C30F0).
    pub side: u32,
    pub counts: Counts,
    /// How strong its light from all sides is. `None`: it only mirrors.
    pub diffuse: Option<f32>,
    pub mirrored: f32,
}

/// How a probe shares a place with the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Counts {
    /// It hides its share of all that are wider. `width` is only for that order, but for a ball.
    Over { width: Metres, reach: Reach },
    /// 0.69d's own: those of one tier are mixed by their shares, and the mix hides all that comes before.
    Mixed { tier: Tier, reach: TierReach },
}

/// In each the edge is `side` wide, and lies inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// As wide as the probe.
    Ball { side: Metres },
    /// The object's box, from its place as far to each side as its scale says.
    Box { side: Metres, edge: Edge },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    ByPlace,
    /// `smart_attenuation`: the surface's normal has a part in it.
    ByNormal,
    /// What the maps of 0.32 mean by `smart_attenuation`: [`Self::ByPlace`], and what is mirrored is looked up where its
    /// ray leaves the box.
    OfRoom,
}

/// The later one is drawn over the earlier one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Local,
    Detail,
}

/// In the object's box. What is mirrored is looked up where its ray leaves that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierReach {
    pub shape: TierShape,
    pub side: Metres,
    /// Of the share, which falls evenly over the edge.
    pub power: f32,
    /// It falls from the box's lower face to its upper one too.
    pub gradient: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TierShape {
    Box,
    /// Around the box's y.
    Cylinder,
    Ball,
}

/// Keys that the game does not ask for, and the averages of the six faces, which are 0 in every file and which no
/// program reads.
const UNUSED: &[&str] = &[
    "ambient_multiplier",
    "clip_by_normal",
    "cubemap_resolution",
    "face_average_color_0",
    "face_average_color_1",
    "face_average_color_2",
    "face_average_color_3",
    "face_average_color_4",
    "face_average_color_5",
    "preview_mip",
    "textures",
    "with_shadows",
];

impl<'bytes> Probe<'bytes> {
    /// The light that comes to its place from all sides at once, by the way a surface faces.
    pub fn diffuse_cube(&self) -> TextureName<'static> {
        TextureName::new(format!("{}_diffuse", self.cube.as_str()))
            .expect("a longer name than one that a path can have")
    }

    /// `lit`: by whose programs the map's probes are drawn.
    pub(crate) fn parse(fields: &mut Fields<'bytes>, lit: LitAs) -> Parsed<Self> {
        fields.unused(UNUSED);
        fields.always("enabled", |flag| matches!(flag, Value::Flag(true)))?;
        let shines = fields.flag_if_there("affect_diffuse")?.unwrap_or(true);
        let diffuse = fields.number("diffuse_multiplier")?;
        // 0x29048C
        const SIDES: [u32; 5] = [32, 64, 128, 256, 512];
        const SIDE: &str = "cubemap_resolution_index";
        let side = fields.whole_if_there(SIDE)?.unwrap_or(2);
        Ok(Self {
            cube: TextureName::new(fields.text("texture")?)
                .map_err(|error| Wrong::from(Fault::Name(error)).under("texture"))?,
            side: one_of("side of a cube", side, &SIDES).map_err(|wrong| wrong.under(SIDE))?,
            counts: Counts::parse(fields, lit)?,
            diffuse: shines.then_some(diffuse),
            mirrored: fields.number("specular_multiplier")?,
        })
    }
}

impl Counts {
    fn parse(fields: &mut Fields<'_>, lit: LitAs) -> Parsed<Self> {
        let radius = fields.number("radius")?;
        let side = Metres(fields.number_if_there("probe_side_width")?.unwrap_or(0.5));
        let by_normal = fields.flag_if_there("smart_attenuation")?.unwrap_or(false);
        // The game takes every number but 0 for a box (0x180BBC).
        let is_box = one_of("shape", fields.whole("geometry")?, &[false, true])
            .map_err(|wrong| wrong.under("geometry"))?;
        if lit == LitAs::V069d && radius < 0.0 {
            let (tier, reach) = tiered(radius, side)
                .filter(|_| is_box && !by_normal)
                .ok_or_else(|| {
                    let (what, name) = ("way to count in a tier", radius.to_string());
                    Wrong::from(Fault::UnknownName { what, name }).under("radius")
                })?;
            return Ok(Self::Mixed { tier, reach });
        }
        let edge = match (by_normal, lit) {
            (false, _) => Edge::ByPlace,
            (true, LitAs::V032) => Edge::OfRoom,
            (true, LitAs::V026g | LitAs::V069d) => Edge::ByNormal,
        };
        let reach = match is_box {
            true => Reach::Box { side, edge },
            false if radius > 0.0 => Reach::Ball { side },
            false => return Err(Wrong::from(Fault::NeverSeen).under("radius")),
        };
        let width = Metres(radius);
        Ok(Self::Over { width, reach })
    }
}

/// Our packs write how a probe of 0.69d counts as its radius: -(1024 detail + 1 + rank + (code + 0.5) / 1024), where the
/// rank is under 1,023 and the code is shape + 4 gradient + 8 (20 power). `None` for another number.
fn tiered(radius: f32, side: Metres) -> Option<(Tier, TierReach)> {
    const RANK: u32 = 1024;
    // Both are powers of two, so nothing is rounded but down to the whole.
    let units = (-radius * 1024.0) as u32;
    let tier = match units / 1024 / RANK {
        0 if units >= 1024 => Tier::Local,
        1 => Tier::Detail,
        _ => return None,
    };
    let code = units % 1024;
    let shape = match code % 4 {
        0 => TierShape::Box,
        1 => TierShape::Cylinder,
        2 => TierShape::Ball,
        _ => return None,
    };
    let twentieths = code / 8;
    let reach = TierReach {
        shape,
        side,
        power: twentieths as f32 * 0.05,
        gradient: code / 4 % 2 == 1,
    };
    (twentieths > 0).then_some((tier, reach))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Counts, Edge, Reach, Tier, TierReach, TierShape};
    use crate::Project;
    use crate::build::{B, ConfigValue, F, I, bytes, path, t};
    use crate::project::Kind;
    use crate::project::tests::{placed, project};
    use crate::space::Metres;
    use crate::weather::LitAs;
    use crate::weather::tests::environment;

    /// The cube's file, how the probe counts and how strong it is, on a map lit so.
    type Read = (String, Counts, Option<f32>, f32);

    /// The keys of a probe's object besides `own`.
    pub(crate) fn named<'key>(own: &[(&'key str, ConfigValue)]) -> Vec<(&'key str, ConfigValue)> {
        let named = [
            ("game_object_type", t("environment_probe")),
            ("full_name", t("a room")),
            ("enabled", B(true)),
            ("texture", t("probes/room")),
            ("diffuse_multiplier", F(0.5)),
            ("specular_multiplier", I(2)),
        ];
        [&named[..], own].concat()
    }

    fn read(own: &[(&str, ConfigValue)], lit: LitAs) -> Result<Read, String> {
        let probe = placed(&named(own));
        let file = bytes(&project(&[], &[probe, environment(lit)]));
        let project = Project::parse(&path(), &file).map_err(|error| error.to_string())?;
        let Kind::EnvironmentProbe(probe) = &project.objects[0].kind else {
            panic!("{:?}", project.objects[0]);
        };
        let cube = probe.cube.path().as_str().to_owned();
        Ok((cube, probe.counts, probe.diffuse, probe.mirrored))
    }

    #[test]
    fn a_probe_counts_by_the_programs_that_draw_its_map() {
        let own = |radius, geometry, by_normal| {
            [
                ("radius", F(radius)),
                ("geometry", I(geometry)),
                ("smart_attenuation", B(by_normal)),
            ]
        };
        let over = |radius, reach| {
            let width = Metres(radius);
            Counts::Over { width, reach }
        };
        let side = Metres(0.5);
        let boxed = |edge| Reach::Box { side, edge };
        // 0.69d's: a cylinder that falls upwards by its square; the same one of the finer tier.
        let code = 1.0 + 4.0 + 8.0 * 40.0;
        let coded = |rank: f32| -(rank + (code + 0.5) / 1024.0);
        let mixed = |tier| {
            let (shape, power, gradient) = (TierShape::Cylinder, 2.0, true);
            let reach = TierReach {
                shape,
                side,
                power,
                gradient,
            };
            Counts::Mixed { tier, reach }
        };
        let cases = [
            (
                own(5.0, 0, true),
                LitAs::V026g,
                over(5.0, Reach::Ball { side }),
            ),
            (
                own(5.0, 1, false),
                LitAs::V032,
                over(5.0, boxed(Edge::ByPlace)),
            ),
            (
                own(5.0, 1, true),
                LitAs::V026g,
                over(5.0, boxed(Edge::ByNormal)),
            ),
            (
                own(5.0, 1, true),
                LitAs::V032,
                over(5.0, boxed(Edge::OfRoom)),
            ),
            // A map of ours has one that is less wide than nothing.
            (
                own(-0.4, 1, false),
                LitAs::V026g,
                over(-0.4, boxed(Edge::ByPlace)),
            ),
            (own(coded(1.0), 1, false), LitAs::V069d, mixed(Tier::Local)),
            (
                own(coded(1030.0), 1, false),
                LitAs::V069d,
                mixed(Tier::Detail),
            ),
        ];
        for (own, lit, counts) in cases {
            let expected = (
                "textures/probes/room.dds".to_owned(),
                counts,
                Some(0.5),
                2.0,
            );
            assert_eq!(read(&own, lit), Ok(expected), "{own:?}");
        }
        let only_mirrors = [&own(5.0, 0, false)[..], &[("affect_diffuse", B(false))]].concat();
        let (_, _, diffuse, _) = read(&only_mirrors, LitAs::V026g).expect("a probe");
        assert_eq!(diffuse, None);
        for own in [
            own(5.0, 2, false),
            own(0.0, 0, false),
            own(-0.4, 1, false),
            own(coded(1.0), 1, true),
        ] {
            assert!(read(&own, LitAs::V069d).is_err(), "{own:?}");
        }
    }
}
