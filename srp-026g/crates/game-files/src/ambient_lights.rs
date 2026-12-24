// SPDX-License-Identifier: GPL-3.0-or-later
//! `ambient_light`: light, or shade, that its author put into a part of a map, from no place and without a shadow
//! (0x2907A0, 0x290930).

use crate::config::Fields;
use crate::fault::{Fault, Parsed, Wrong};
use crate::project::one_of;
use crate::space::{Authored, Metres};
use crate::weather::LitAs;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientLight {
    pub colour: Authored,
    /// Not below 0. Up to 1 the light there turns to the colour times it; over 1 the colour is added, times what it is
    /// over (0x1816AE).
    pub intensity: f32,
    /// Those that turn the light turn what is mirrored too.
    pub mirrored: bool,
    /// The wider of two is drawn first. A ball is as wide.
    pub radius: Metres,
    pub reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// It falls off by the power, and to nothing at 0.98 of the radius.
    Ball { power: f32, facing: Facing },
    /// The object's box, from its place as far to each side as its scale says. Its edge lies inside and is `side` wide.
    Box { side: Metres, edge: Edge },
    /// 0.69d's own box, at its place in the light's own frame.
    BoxOf069d {
        side: Metres,
        /// Of the share, which falls evenly over the edge.
        power: f32,
        /// It ends at a cylinder around its y.
        round: bool,
        /// It falls from its lower face to its upper one too.
        gradient: bool,
        towards: Towards,
    },
}

/// How a surface's normal has a part in a ball's light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Facing {
    Any,
    /// `dot_normal`: by the cosine to its middle.
    Cosine,
    /// `smart_attenuation`, which goes before the other (0x181823).
    Half,
    Towards(Towards),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    ByPlace,
    /// Either of the two flags.
    ByNormal,
}

/// 0.69d's way in place of the cosine: from 0 straight away from the middle to 1 straight at it, cut off below, and to
/// a power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Towards {
    pub power: f32,
    /// What is under it over one more than it is 0. From -1.28 to 1.27.
    pub cutoff: f32,
}

impl AmbientLight {
    /// `lit`: by whose programs the map's lights are drawn.
    pub(crate) fn parse(fields: &mut Fields<'_>, lit: LitAs) -> Parsed<Self> {
        let [red, green, blue, alpha] = fields.whole("color")?.to_le_bytes();
        let radius = Metres(fields.number("radius")?);
        Ok(Self {
            colour: Authored([red, green, blue, alpha].map(|byte| f32::from(byte) / 255.0)),
            intensity: fields.number("intensity")?.max(0.0),
            mirrored: fields.flag_if_there("affect_specular")?.unwrap_or(false),
            radius,
            reach: Reach::parse(fields, radius, lit)?,
        })
    }
}

impl Reach {
    fn parse(fields: &mut Fields<'_>, Metres(radius): Metres, lit: LitAs) -> Parsed<Self> {
        let power = fields.number("attenuation_power")?;
        let side = Metres(fields.number_if_there("side_width")?.unwrap_or(0.1));
        let [half, cosine] = [
            fields.flag("smart_attenuation")?,
            fields.flag("dot_normal")?,
        ];
        let is_box = one_of("shape", fields.whole("geometry")?, &[false, true])
            .map_err(|wrong| wrong.under("geometry"))?;
        let encoded = Encoded::of(power).filter(|_| lit == LitAs::V069d);
        if encoded.is_some() && (half || !cosine) {
            // The program that would draw it takes the number for a power of a million.
            return Err(Wrong::from(Fault::NeverSeen).under("attenuation_power"));
        }
        Ok(match (is_box, encoded) {
            (true, None) => Self::Box {
                side,
                edge: match half || cosine {
                    true => Edge::ByNormal,
                    false => Edge::ByPlace,
                },
            },
            (true, Some(encoded)) => encoded.in_box(side),
            (false, _) => {
                let (power, facing) = match (encoded, half, cosine) {
                    (Some(encoded), ..) => encoded.in_ball(),
                    (None, true, _) => (power, Facing::Half),
                    (None, false, true) => (power, Facing::Cosine),
                    (None, false, false) => (power, Facing::Any),
                };
                // Of nothing to the power of nothing the program makes no number.
                for (key, number) in [("radius", radius), ("attenuation_power", power)] {
                    if number <= 0.0 {
                        return Err(Wrong::from(Fault::NeverSeen).under(key));
                    }
                }
                Self::Ball { power, facing }
            }
        })
    }
}

/// How our packs write a light of 0.69d: in the bits of its power, over those of 2^20.
#[derive(Clone, Copy)]
struct Encoded(u32);

impl Encoded {
    const NOTHING: f32 = 1_048_576.0;

    fn of(power: f32) -> Option<Self> {
        let over = power.to_bits().checked_sub(Self::NOTHING.to_bits())?;
        (over < 1 << 29).then_some(Self(over))
    }

    fn bits(self, from: u32, count: u32) -> u32 {
        self.0 >> from & ((1 << count) - 1)
    }

    fn towards(self) -> Towards {
        Towards {
            power: self.bits(13, 8) as f32 * 0.1,
            cutoff: (self.bits(21, 8) as f32 - 128.0) * 0.01,
        }
    }

    fn in_ball(self) -> (f32, Facing) {
        let power = self.bits(0, 13) as f32 / 128.0;
        (power, Facing::Towards(self.towards()))
    }

    fn in_box(self, side: Metres) -> Reach {
        Reach::BoxOf069d {
            side,
            power: self.bits(0, 11) as f32 / 128.0,
            round: self.bits(11, 1) == 1,
            gradient: self.bits(12, 1) == 1,
            towards: self.towards(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AmbientLight, Edge, Facing, Reach, Towards};
    use crate::Project;
    use crate::build::{B, F, I, bytes, path, t};
    use crate::project::Kind;
    use crate::project::tests::{placed, project};
    use crate::space::{Authored, Metres};
    use crate::weather::LitAs;
    use crate::weather::tests::environment;

    fn read(
        (geometry, power): (i32, f32),
        [half, cosine]: [bool; 2],
        lit: LitAs,
    ) -> Result<AmbientLight, String> {
        let own = [
            ("game_object_type", t("ambient_light")),
            ("full_name", t("a window")),
            ("enabled", B(true)),
            ("color", I(0xff80_00ff_u32 as i32)),
            ("intensity", I(-1)),
            ("radius", I(3)),
            ("geometry", I(geometry)),
            ("attenuation_power", F(power)),
            ("smart_attenuation", B(half)),
            ("dot_normal", B(cosine)),
        ];
        let file = bytes(&project(&[], &[placed(&own), environment(lit)]));
        let project = Project::parse(&path(), &file).map_err(|error| error.to_string())?;
        let Kind::AmbientLight { on: true, light } = project.objects[0].kind else {
            panic!("{:?}", project.objects[0]);
        };
        Ok(light)
    }

    #[test]
    fn an_ambient_light_is_of_its_shape_and_faces_as_its_flags_and_its_power_say() {
        let side = Metres(0.1);
        let ball = |power, facing| Reach::Ball { power, facing };
        let boxed = |edge| Reach::Box { side, edge };
        let towards = |power, cutoff| Towards { power, cutoff };
        // 1.5 in parts of 128, facing by the power 2 with a cutoff of 0.12.
        let coded = f32::from_bits(1_048_576_f32.to_bits() + (192 | 20 << 13 | 140 << 21));
        // The same, round and falling upwards.
        let round = f32::from_bits(coded.to_bits() | 3 << 11);
        let [none, half, cosine] = [[false, false], [true, true], [false, true]];
        let turned = towards(2.0, 0.12);
        let of_069d = Reach::BoxOf069d {
            side,
            power: 1.5,
            round: true,
            gradient: true,
            towards: turned,
        };
        let cases = [
            ((0, 2.0), none, LitAs::V026g, ball(2.0, Facing::Any)),
            ((0, 2.0), half, LitAs::V026g, ball(2.0, Facing::Half)),
            ((0, 2.0), cosine, LitAs::V069d, ball(2.0, Facing::Cosine)),
            ((1, 0.0), none, LitAs::V026g, boxed(Edge::ByPlace)),
            ((1, 0.0), cosine, LitAs::V026g, boxed(Edge::ByNormal)),
            (
                (0, coded),
                cosine,
                LitAs::V069d,
                ball(1.5, Facing::Towards(turned)),
            ),
            ((1, round), cosine, LitAs::V069d, of_069d),
        ];
        for (shape, flags, lit, reach) in cases {
            let light = read(shape, flags, lit).expect("a light");
            assert_eq!(light.reach, reach, "{shape:?} {flags:?}");
            assert_eq!(light.colour, Authored([1.0, 0.0, 128.0 / 255.0, 1.0]));
            let rest = (light.intensity, light.mirrored, light.radius);
            assert_eq!(rest, (0.0, false, Metres(3.0)));
        }
        for (shape, flags) in [((2, 1.0), none), ((0, 0.0), none), ((0, coded), half)] {
            assert!(read(shape, flags, LitAs::V069d).is_err(), "{shape:?}");
        }
    }
}
