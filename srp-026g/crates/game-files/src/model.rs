// SPDX-License-Identifier: GPL-3.0-or-later
//! A model's folder, `models/<name>.model` or `.skinned_model`: its `settings`, and `render/export_properties`.
//!
//! A model is surfaces, each with a mesh of its own (`crate::mesh`) and a material by the model's variant.

use crate::config::{Fields, Text, Value, parse, within};
use crate::fault::{Fault, ParseError, Parsed, Wrong};
use crate::mesh::corners;
use crate::names::{MaterialName, SkinnedName, StillName, Variant};
use crate::space::{Angles, Corners, Metres, Own, Point};
use crate::{Path, PathError};

/// `settings`. Every surface that a level names has a material in the plain variant.
#[derive(Clone, Debug, PartialEq)]
pub struct Model<'bytes> {
    levels: [Vec<Text<'bytes>>; 3],
    pub rule: LevelRule,
    /// By variant, then in the file's order.
    materials: Vec<(Variant, Vec<(Text<'bytes>, MaterialName<'bytes>)>)>,
}

/// When a level takes over from the one before it (0x16EEC0): 1 past the first number, 2 past the second. Past the third
/// it is 3, whose surfaces the game counts in a byte that nothing writes (0x16F3E6..0x16F46A): by chance the model is
/// drawn as its last level that has some, or not at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LevelRule {
    /// From the eye to the middle of the model's box.
    Distance([Metres; 3]),
    /// Half the longer side of the box's outline on the screen, whose own half is 1. It falls.
    ShareOfScreen([ScreenShare; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ScreenShare(pub f32);

/// The game's own numbers, for `default_params` (0x16EF08, the table 0xA7A808).
const DISTANCES: [f32; 3] = [20.0, 40.0, 240.0];
const SHARES: [f32; 3] = [0.4, 0.2, 0.001];

impl LevelRule {
    /// A model without `lod_switching` goes by distance with the game's numbers (0x124E82..0x124E9A).
    const WITHOUT_ONE: Self = Self::Distance([
        Metres(DISTANCES[0]),
        Metres(DISTANCES[1]),
        Metres(DISTANCES[2]),
    ]);

    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        let kind = fields.whole("type")?;
        let games = match kind {
            0 => DISTANCES,
            1 => SHARES,
            number => {
                let what = "rule of the levels";
                let number = number.into();
                return Err(Wrong::from(Fault::UnknownNumber { what, number }).under("type"));
            }
        };
        let numbers = [
            fields.number_if_there("param0"),
            fields.number_if_there("param1"),
            fields.number_if_there("param2"),
        ];
        let numbers = if fields.flag("default_params")? {
            games
        } else {
            let [first, second, third] = numbers;
            let need = |number: Option<f32>, key: &str| {
                number.ok_or_else(|| Wrong::from(Fault::Missing).under(key))
            };
            [
                need(first?, "param0")?,
                need(second?, "param1")?,
                // The game has a default for this one alone (0x124F99..0x124FB3).
                third?.unwrap_or(games[2]),
            ]
        };
        Ok(if kind == 0 {
            Self::Distance(numbers.map(Metres))
        } else {
            Self::ShareOfScreen(numbers.map(ScreenShare))
        })
    }
}

impl<'bytes> Model<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            // The exporter's and the editor's, `is_terrain` and `excluded_surfaces` among them; the executable does not
            // have their names.
            fields.unused(&["calculate_ao", "excluded_surfaces", "is_terrain"]);
            // Of the bodies of the model, not of its picture.
            fields.unused(&[
                "collision_enabled",
                "collision_use_raytrace_for_walker",
                "game_material_settings",
                "hit_params",
                "rigid_body",
                "walker_collision_enabled",
            ]);
            let mut materials = Vec::new();
            for number in 0..=u8::MAX {
                let numbered;
                let key = if number == 0 {
                    "material_settings"
                } else {
                    numbered = format!("material_settings_{number}");
                    &numbered
                };
                if number == 0 || fields.has(key) {
                    materials.push((Variant(number), fields.map(key, material)?));
                }
            }
            let model = Self {
                levels: fields.table("lod_hierrarchy", levels)?,
                rule: fields
                    .table_if_there("lod_switching", LevelRule::parse)?
                    .unwrap_or(LevelRule::WITHOUT_ONE),
                materials,
            };
            match (model.levels.iter().flatten())
                .find(|surface| model.material(surface, Variant::PLAIN).is_none())
            {
                Some(bare) => {
                    let unresolved = Fault::Unresolved(bare.to_string());
                    Err(Wrong::from(unresolved).under("lod_hierrarchy"))
                }
                None => Ok(model),
            }
        })
    }

    /// The names of the surfaces of level 0, 1 and 2, the most detailed first. The game draws a level without surfaces
    /// as the one before it (0x16F3E6..0x16F40D).
    pub fn levels(&self) -> &[Vec<Text<'bytes>>; 3] {
        &self.levels
    }

    /// The material of `surface` in `variant`. `None`: the variant is not there or does not name the surface. The game
    /// then leaves every surface of the model without a material and draws them all in one grey (0x123A74..0x123ACC,
    /// 0x158870).
    pub fn material(&self, surface: &str, variant: Variant) -> Option<&MaterialName<'bytes>> {
        let (_, surfaces) = self.materials.iter().find(|(this, _)| *this == variant)?;
        (surfaces.iter()).find_map(|(name, material)| (name == surface).then_some(material))
    }

    /// Each variant and the materials of its surfaces, the plain one first. Weapons and bodies draw surfaces that no
    /// level names.
    pub fn variants(
        &self,
    ) -> impl Iterator<Item = (Variant, &[(Text<'bytes>, MaterialName<'bytes>)])> {
        (self.materials.iter()).map(|(variant, surfaces)| (*variant, surfaces.as_slice()))
    }
}

fn material<'bytes>(
    surface: Text<'bytes>,
    value: Value<'bytes>,
) -> Parsed<(Text<'bytes>, MaterialName<'bytes>)> {
    within(value, |fields| {
        fields.unused(&["used_in_portals"]);
        let name = fields.text("material_name")?;
        // The game's own name for none (0x124751..0x124766). No file has it, and the game draws such a surface in one
        // grey (0x14EA60).
        let name = if name.is_empty() {
            "nomaterial".into()
        } else {
            name
        };
        let name = MaterialName::new(name)
            .map_err(|error| Wrong::from(Fault::Name(error)).under("material_name"))?;
        Ok((surface, name))
    })
}

fn levels<'bytes>(fields: &mut Fields<'bytes>) -> Parsed<[Vec<Text<'bytes>>; 3]> {
    // Surfaces that the author left out; empty in every file.
    fields.unused(&["unassigned"]);
    let mut level = |key: &str| -> Parsed<_> {
        let surfaces = fields.table_if_there(key, |fields| fields.names_if_there("surfaces"))?;
        Ok(surfaces.unwrap_or_default())
    };
    Ok([level("LOD0")?, level("LOD1")?, level("LOD2")?])
}

/// `render/export_properties`.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelProperties<'bytes> {
    pub extent: Extent,
    pub locators: Vec<Locator<'bytes>>,
}

/// The box a model is culled and its level chosen by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    Measured(Corners<Own>),
    /// From -0.1 to 0.1 m on each axis of the model's own space, so about its origin and not its middle, whatever the
    /// file says: a model made from `pm_rigging.mb`, a pistol (0x1582E4..0x158380).
    TenthOfAMetre,
}

/// A place on a model that something is put to, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Locator<'bytes> {
    pub name: Text<'bytes>,
    /// A place in the bind pose; `None` for one that stands in the model's own frame.
    pub bone: Option<u32>,
    pub position: Point<Own>,
    pub rotation: Angles,
}

impl<'bytes> ModelProperties<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            // Still or skinned, which the folder's name says too.
            fields.unused(&["bounding_sphere", "type", "version"]);
            let measured = corners(fields)?;
            Ok(Self {
                extent: if fields.text("src_filename")?.ends_with("pm_rigging.mb") {
                    Extent::TenthOfAMetre
                } else {
                    Extent::Measured(measured)
                },
                locators: fields.tables_if_there("locators", |fields| {
                    // The bone by its name; the game goes by the number (0x1584A5).
                    fields.unused(&["bone_name"]);
                    let bone = match fields.whole("bone_idx")? {
                        -1 => None,
                        index => Some(u32::try_from(index).map_err(|_| {
                            let what = "bone";
                            let number = index.into();
                            Wrong::from(Fault::UnknownNumber { what, number }).under("bone_idx")
                        })?),
                    };
                    Ok(Locator {
                        name: fields.text("name")?,
                        bone,
                        position: Point::new(fields.three("position")?),
                        rotation: Angles(fields.three("rotation")?),
                    })
                })?,
            })
        })
    }
}

/// The other files of a model, beside its `settings`.
macro_rules! files_of {
    ($name:ident) => {
        impl $name<'_> {
            /// `file` is a fixed name that a [`Path`] can have.
            pub(crate) fn beside(&self, file: &str) -> Path {
                self.inside(file)
                    .expect("a fixed name in a folder whose name was checked")
            }

            fn inside(&self, file: &str) -> Result<Path, PathError> {
                let settings = self.path();
                let folder = settings.as_str().trim_end_matches("settings");
                Path::new(format!("{folder}{file}"))
            }

            pub fn properties(&self) -> Path {
                self.beside("render/export_properties")
            }

            pub fn mesh_properties(&self, surface: &str) -> Result<Path, PathError> {
                self.inside(&format!("render/{surface}/export_properties"))
            }

            pub fn mesh(&self, surface: &str) -> Result<Path, PathError> {
                self.inside(&format!("render/{surface}/converted_model"))
            }
        }
    };
}

files_of!(StillName);
files_of!(SkinnedName);

#[cfg(test)]
mod tests {
    use super::{LevelRule, Metres, Model, ScreenShare};
    use crate::build::{B, ConfigValue, F, I, bytes, list, path, t, table, with};
    use crate::{Fault, Variant};

    /// Surfaces `wall` in level 0 and `far` in level 1; a second set of materials that has only `wall`.
    fn settings() -> ConfigValue {
        let made_of = |name: &str| table(&[("material_name", t(name))]);
        table(&[
            (
                "lod_hierrarchy",
                table(&[
                    ("LOD0", table(&[("surfaces", list(&[t("wall")]))])),
                    ("LOD1", table(&[("surfaces", table(&[("far", I(0))]))])),
                    ("LOD2", table(&[])),
                ]),
            ),
            (
                "material_settings",
                table(&[("wall", made_of("brick")), ("far", made_of("flat"))]),
            ),
            ("material_settings_2", table(&[("wall", made_of(""))])),
        ])
    }

    #[test]
    fn a_surface_has_the_material_of_the_variant_asked_for() {
        let file = bytes(&settings());
        let model = Model::parse(&path(), &file).expect("a model");
        // Named by a list, by a table's keys, and not at all.
        assert_eq!(model.levels, [vec!["wall"], vec!["far"], vec![]]);
        let of = |surface, variant| {
            model
                .material(surface, Variant(variant))
                .map(|name| name.as_str().to_owned())
        };
        assert_eq!(
            (of("wall", 0), of("wall", 2)),
            (Some("brick".into()), Some("nomaterial".into()))
        );
        assert_eq!((of("far", 2), of("wall", 1)), (None, None));

        let bare = with(&settings(), &["material_settings", "far"], None);
        let error = Model::parse(&path(), &bytes(&bare)).expect_err("`far` has no material");
        assert_eq!(error.fault, Fault::Unresolved("far".into()));
    }

    #[test]
    fn the_games_numbers_stand_only_where_the_game_has_some() {
        let rule = |switching: Option<ConfigValue>| {
            let settings = with(
                &settings(),
                &["lod_switching"],
                switching.or(Some(table(&[]))),
            );
            Model::parse(&path(), &bytes(&settings))
                .map(|model| model.rule)
                .map_err(|error| error.at)
        };
        let games = LevelRule::Distance([Metres(20.0), Metres(40.0), Metres(240.0)]);
        assert_eq!(
            Model::parse(&path(), &bytes(&settings())).map(|model| model.rule),
            Ok(games)
        );
        let own = table(&[
            ("type", I(1)),
            ("default_params", B(false)),
            ("param0", F(0.5)),
            ("param1", F(0.25)),
        ]);
        let shares = [0.5, 0.25, 0.001].map(ScreenShare);
        assert_eq!(
            rule(Some(own.clone())),
            Ok(LevelRule::ShareOfScreen(shares))
        );
        let short = with(&own, &["param1"], None);
        assert_eq!(rule(Some(short)), Err("lod_switching.param1".to_owned()));
    }
}
