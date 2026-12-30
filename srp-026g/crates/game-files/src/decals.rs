// SPDX-License-Identifier: GPL-3.0-or-later
//! `decal`: a box of the map that paints a material onto what is seen in it (0x28EA40).

use crate::MaterialName;
use crate::config::Fields;
use crate::fault::{Fault, Parsed, Wrong};
use crate::space::Metres;

/// The box goes from the object's place along its z, with x to the right of the picture and y up. The object's scale
/// has no part in it: the game sets it to 1 (0x727B0).
#[derive(Clone, Debug, PartialEq)]
pub struct Decal<'bytes> {
    pub material: MaterialName<'bytes>,
    pub width: Metres,
    pub height: Metres,
    pub depth: Metres,
    /// Of two decals over one another the one with the higher number is seen (0x179650).
    pub priority: f32,
    /// A surface is painted where the cosine between it and the box's z is more than this.
    pub clip: CosineTimes90,
    /// And as strongly as its cosine is above this one.
    pub fade: CosineTimes90,
    pub onto: Onto,
}

/// The editor calls it an angle, from -90 to 90. The game divides it by 90 (0x28EE89) and compares it with a cosine in
/// `decal_base.ps`, so -90 lets everything through and 47.7 is 58 degrees.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct CosineTimes90(pub f32);

/// What the author wants it on. The game copies these four and never looks at them: its decals are on everything but
/// grass (stencil 81h, 0x1E334C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Onto {
    pub stills: bool,
    pub terrain: bool,
    pub skinned: bool,
    pub particles: bool,
}

impl<'bytes> Decal<'bytes> {
    /// With the game's defaults (0x28EA40 and on).
    pub(crate) fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        let mut metres = |key| Ok::<_, Wrong>(Metres(fields.number_if_there(key)?.unwrap_or(1.0)));
        let [width, height, depth] = [
            metres("decal_width")?,
            metres("decal_height")?,
            metres("decal_far_distance")?,
        ];
        let mut cosine =
            |key| Ok::<_, Wrong>(CosineTimes90(fields.number_if_there(key)?.unwrap_or(-90.0)));
        let [fade, clip] = [cosine("alpha_angle")?, cosine("clip_angle")?];
        let mut onto = |key| Ok::<_, Wrong>(fields.flag_if_there(key)?.unwrap_or(true));
        Ok(Self {
            width,
            height,
            depth,
            fade,
            clip,
            onto: Onto {
                stills: onto("projection_on_static_geometry")?,
                terrain: onto("projection_on_terrain_geometry")?,
                skinned: onto("projection_on_skeleton_geometry")?,
                particles: onto("projection_on_particle_geometry")?,
            },
            priority: fields.number_if_there("draw_priority")?.unwrap_or(0.0),
            material: MaterialName::new(fields.text("decal_material")?)
                .map_err(|error| Wrong::from(Fault::Name(error)).under("decal_material"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{CosineTimes90, Onto};
    use crate::Project;
    use crate::build::{ConfigValue, I, bytes, path, t};
    use crate::project::Kind;
    use crate::project::tests::{placed, project};
    use crate::space::Metres;

    #[test]
    fn a_decal_has_the_numbers_of_its_file_and_the_games_where_there_are_none() {
        let named = [
            ("game_object_type", t("decal")),
            ("full_name", t("a sign")),
            ("decal_material", t("decals/sign")),
        ];
        let own = [
            ("decal_width", I(2)),
            ("decal_far_distance", ConfigValue::Float(0.1)),
            ("draw_priority", I(-3)),
            ("clip_angle", ConfigValue::Float(47.7)),
            (
                "projection_on_skeleton_geometry",
                ConfigValue::Boolean(false),
            ),
        ];
        let file = bytes(&project(&[], &[placed(&[&named[..], &own].concat())]));
        let project = Project::parse(&path(), &file).expect("a project");
        let Kind::Decal(decal) = &project.objects[0].kind else {
            panic!("{:?}", project.objects[0]);
        };
        assert_eq!(decal.material.as_str(), "decals/sign");
        let sizes = [decal.width, decal.height, decal.depth];
        assert_eq!(sizes, [2.0, 1.0, 0.1].map(Metres));
        assert_eq!(decal.priority, -3.0);
        assert_eq!([decal.fade, decal.clip], [-90.0, 47.7].map(CosineTimes90));
        let onto = Onto {
            stills: true,
            terrain: true,
            skinned: false,
            particles: true,
        };
        assert_eq!(decal.onto, onto);
    }
}
