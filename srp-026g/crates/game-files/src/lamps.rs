// SPDX-License-Identifier: GPL-3.0-or-later
//! `srp_lamps` of a map's project: what a shot or a blast breaks.
//!
//! Ours and not the game's: the client patch that breaks them defines the table (`client-patches/rust/patches/src/
//! lamps.rs`, `prepare`). Like the patch, this names a placed model by its number and an object by its kind and its
//! exact place.

use std::collections::HashSet;

use crate::config::{Fields, Text, Value, within};
use crate::fault::{Fault, Parsed, Wrong};
use crate::project::{Kind, Object, ObjectId, Stands, StillId};
use crate::space::{Corners, Direction, Map, Metres, Own, Point, Seconds};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lamps<'bytes> {
    /// By [`LampId`].
    pub lamps: Vec<Lamp<'bytes>>,
    pub bells: Vec<Bell<'bytes>>,
}

/// A place in [`Lamps::lamps`]. A match's worlds say by the same number which are broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LampId(pub u16);

/// A thing that breaks once: a lamp, a bottle, a pane, a skeleton's cap.
///
/// What belongs to no lamp is always there. Nothing belongs to two lamps, or to one twice.
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp<'bytes> {
    pub name: Text<'bytes>,
    pub struck: Struck,
    pub breaks: Breaks,
    pub whole: Whole,
    pub broken: Broken,
}

/// Rings when struck and never breaks.
#[derive(Clone, Debug, PartialEq)]
pub struct Bell<'bytes> {
    pub name: Text<'bytes>,
    pub struck: Struck,
    /// It rings at most once in this time.
    pub every: Seconds,
}

/// What a shot has to reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub body: Corners<Map>,
    /// The line along its glass: where the shards and the sound come from.
    pub glass: [Point<Map>; 2],
}

/// How it breaks. The materials are numbers of the game's table of collision materials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breaks {
    pub material: i32,
    /// The pair of this one with [`Self::material`] is what is heard and thrown.
    pub effect: i32,
    pub leaves: Leaves,
}

/// What of its collision still has something under it once it is broken, that a bullet's mark there can be seen on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    Nothing,
    /// The figure the piece came off.
    Body,
}

/// What is there only while the lamp is whole. The objects are of the kinds the fields say.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub stills: Vec<StillId>,
    pub lights: Vec<ObjectId>,
    pub ambient_lights: Vec<ObjectId>,
    pub particles: Vec<ObjectId>,
    /// The probes of its room, whose pictures have its light in them.
    pub probes: Vec<ObjectId>,
}

/// What is there only once it is broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub stills: Vec<StillId>,
    /// They fly off: from its own place, each is where its flight has taken it.
    pub pieces: Vec<Piece>,
    /// In the place of [`Whole::probes`]: the same boxes with the picture of a room without a lamp.
    pub probes: Vec<ObjectId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub still: StillId,
    pub flies: Flies,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flies {
    /// As a corpse's cap that is shot off.
    Headwear,
    /// Away from the middle of the glass.
    Shard,
    /// Out of a pane: a flat body, long along one side.
    PaneShard {
        out: Direction<Own>,
        along: Direction<Own>,
    },
    /// Whole, as a capsule about one of its own axes.
    Ware {
        half: Metres,
        radius: Metres,
        axis: Axis,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The rest of the project, by which the table's numbers and places are resolved, and what of it is given away.
pub(crate) struct Placed<'project, 'bytes> {
    stills: usize,
    objects: &'project [Object<'bytes>],
    taken_stills: HashSet<StillId>,
    taken_objects: HashSet<ObjectId>,
}

impl<'project, 'bytes> Placed<'project, 'bytes> {
    pub(crate) fn new(stills: usize, objects: &'project [Object<'bytes>]) -> Self {
        Self {
            stills,
            objects,
            taken_stills: HashSet::new(),
            taken_objects: HashSet::new(),
        }
    }

    /// The still whose number is `index` of the table.
    fn still(&mut self, fields: &mut Fields<'_>) -> Parsed<StillId> {
        let index = fields.whole("index")?;
        let name = || format!("render_visuals[{index}]");
        let still = (u32::try_from(index).ok())
            .filter(|&index| (index as usize) < self.stills)
            .map(StillId)
            .ok_or_else(|| Wrong::from(Fault::Unresolved(name())).under("index"))?;
        if self.taken_stills.insert(still) {
            Ok(still)
        } else {
            Err(Wrong::from(Fault::Taken(name())).under("index"))
        }
    }

    /// The one object of a kind that always stands where the table says, to the bit.
    fn object(
        &mut self,
        fields: &mut Fields<'_>,
        kind: &'static str,
        is: fn(&Kind<'_>) -> bool,
    ) -> Parsed<ObjectId> {
        fields.unused(&["name"]);
        let place = point(fields, ["x", "y", "z"])?;
        let name = || format!("{kind} at {:?}", place.xyz);
        let mut found = (0..)
            .map(ObjectId)
            .zip(self.objects)
            .filter(|(_, object)| is(&object.kind) && object.stands == Stands::Always)
            .filter(|(_, object)| object.place.position == place)
            .map(|(id, _)| id);
        let object = found.next().ok_or_else(|| Fault::Unresolved(name()))?;
        if found.next().is_some() {
            return Err(Fault::Several(name()).into());
        }
        if self.taken_objects.insert(object) {
            Ok(object)
        } else {
            Err(Fault::Taken(name()).into())
        }
    }
}

impl<'bytes> Lamps<'bytes> {
    pub(crate) fn parse(
        fields: &mut Fields<'bytes>,
        placed: &mut Placed<'_, 'bytes>,
    ) -> Parsed<Self> {
        fields.always("version", |version| matches!(version, Value::Whole(3)))?;
        let breaks = Breaks {
            material: fields.whole("break_material")?,
            effect: fields.whole("effect_material")?,
            leaves: leaves(fields)?.unwrap_or(Leaves::Nothing),
        };
        let (mut lamps, mut bells) = (Vec::new(), Vec::new());
        fields.map("lamps", |name, row| {
            within(row, |fields| {
                let struck = Struck {
                    body: Corners {
                        min: point(fields, ["min_x", "min_y", "min_z"])?,
                        max: point(fields, ["max_x", "max_y", "max_z"])?,
                    },
                    glass: [
                        point(fields, ["glass_from_x", "glass_from_y", "glass_from_z"])?,
                        point(fields, ["glass_to_x", "glass_to_y", "glass_to_z"])?,
                    ],
                };
                if rings(fields)? {
                    // It has a lamp's lists, and nothing in them.
                    fields.table_if_there("visuals", |_| Ok(()))?;
                    fields.table_if_there("lights", |_| Ok(()))?;
                    let every = Seconds(fields.number("ring_every")?);
                    bells.push(Bell {
                        name,
                        struck,
                        every,
                    });
                } else {
                    let (whole, broken) = halves(fields, placed)?;
                    lamps.push(Lamp {
                        name,
                        struck,
                        breaks: breaks.but(fields)?,
                        whole,
                        broken,
                    });
                }
                Ok(())
            })
        })?;
        Ok(Self { lamps, bells })
    }
}

impl Breaks {
    /// The table's, with what a row says otherwise.
    fn but(self, fields: &mut Fields<'_>) -> Parsed<Self> {
        Ok(Self {
            material: (fields.whole_if_there("break_material")?).unwrap_or(self.material),
            effect: (fields.whole_if_there("effect_material")?).unwrap_or(self.effect),
            leaves: leaves(fields)?.unwrap_or(self.leaves),
        })
    }
}

fn leaves(fields: &mut Fields<'_>) -> Parsed<Option<Leaves>> {
    let Some(name) = fields.text_if_there("leftover")? else {
        return Ok(None);
    };
    match name.as_ref() {
        "glass" => Ok(Some(Leaves::Nothing)),
        "body" => Ok(Some(Leaves::Body)),
        _ => Err(unknown("leftover", "leftover", name)),
    }
}

fn rings(fields: &mut Fields<'_>) -> Parsed<bool> {
    let Some(name) = fields.text_if_there("reaction")? else {
        return Ok(false);
    };
    match name.as_ref() {
        "break" => Ok(false),
        "ring" => Ok(true),
        _ => Err(unknown("reaction", "reaction", name)),
    }
}

fn halves(fields: &mut Fields<'_>, placed: &mut Placed<'_, '_>) -> Parsed<(Whole, Broken)> {
    let mut stills = [Vec::new(), Vec::new()];
    fields.map("visuals", |_, visual| {
        within(visual, |fields| {
            let still = placed.still(fields)?;
            let state = fields.whole("state")?;
            (usize::try_from(state).ok())
                .and_then(|state| stills.get_mut(state))
                .ok_or_else(|| {
                    let (what, number) = ("state of a lamp", state.into());
                    Wrong::from(Fault::UnknownNumber { what, number }).under("state")
                })?
                .push(still);
            Ok(())
        })
    })?;
    let [whole, broken] = stills;
    let mut objects = |key: &str, kind: &'static str, is: fn(&Kind<'_>) -> bool| {
        let one = |_, place| within(place, |fields| placed.object(fields, kind, is));
        // A lamp without a light says so.
        if key == "lights" {
            fields.map(key, one)
        } else {
            fields.map_if_there(key, one)
        }
    };
    let is_probe = |kind: &Kind<'_>| matches!(kind, Kind::EnvironmentProbe(_));
    let whole = Whole {
        stills: whole,
        lights: objects("lights", "light", |kind| matches!(kind, Kind::Light))?,
        ambient_lights: objects("ambient_lights", "ambient_light", |kind| {
            matches!(kind, Kind::AmbientLight { on: true, .. })
        })?,
        particles: objects("particles", "particle", |kind| {
            matches!(kind, Kind::Particle)
        })?,
        probes: objects("probes", "environment_probe", is_probe)?,
    };
    let probes = objects("stand_ins", "environment_probe", is_probe)?;
    let pieces = fields.map_if_there("loose", |_, piece| {
        within(piece, |fields| {
            Ok(Piece {
                still: placed.still(fields)?,
                flies: Flies::parse(fields)?,
            })
        })
    })?;
    let broken = Broken {
        stills: broken,
        pieces,
        probes,
    };
    Ok((whole, broken))
}

impl Flies {
    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        let Some(kind) = fields.text_if_there("kind")? else {
            return Ok(Self::Headwear);
        };
        Ok(match kind.as_ref() {
            "headwear" => Self::Headwear,
            "shard" => Self::Shard,
            "pane_shard" => Self::PaneShard {
                out: Direction::new(three(fields, ["out_x", "out_y", "out_z"])?),
                along: Direction::new(three(fields, ["along_x", "along_y", "along_z"])?),
            },
            "ware" => Self::Ware {
                half: Metres(fields.number("half")?),
                radius: Metres(fields.number("radius")?),
                axis: {
                    let axis = fields.text("axis")?;
                    match axis.as_ref() {
                        "x" => Axis::X,
                        "y" => Axis::Y,
                        "z" => Axis::Z,
                        _ => return Err(unknown("axis", "axis", axis)),
                    }
                },
            },
            _ => return Err(unknown("kind", "kind of piece", kind)),
        })
    }
}

fn unknown(key: &str, what: &'static str, name: Text<'_>) -> Wrong {
    let name = name.into_owned();
    Wrong::from(Fault::UnknownName { what, name }).under(key)
}

fn point(fields: &mut Fields<'_>, keys: [&str; 3]) -> Parsed<Point<Map>> {
    three(fields, keys).map(Point::new)
}

fn three(fields: &mut Fields<'_>, [x, y, z]: [&str; 3]) -> Parsed<[f32; 3]> {
    Ok([fields.number(x)?, fields.number(y)?, fields.number(z)?])
}

#[cfg(test)]
mod tests {
    use super::{Breaks, Flies, LampId, Lamps, Leaves};
    use crate::build::{ConfigValue, F, I, bytes, path, t, table, with};
    use crate::project::tests::{placed, project};
    use crate::project::{ObjectId, StillId};
    use crate::{Fault, Project};

    fn numbers(of: &[&str]) -> Vec<(String, ConfigValue)> {
        (of.iter().map(|key| ((*key).to_owned(), F(0.0)))).collect()
    }

    fn row(more: &[(&str, ConfigValue)]) -> ConfigValue {
        let struck = numbers(&[
            "min_x",
            "min_y",
            "min_z",
            "max_x",
            "max_y",
            "max_z",
            "glass_from_x",
            "glass_from_y",
            "glass_from_z",
            "glass_to_x",
            "glass_to_y",
            "glass_to_z",
        ]);
        let more = more
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()));
        ConfigValue::Named(struck.into_iter().chain(more).collect())
    }

    fn at(x: f32) -> ConfigValue {
        table(&[
            ("x", F(x)),
            ("y", F(2.0)),
            ("z", F(3.0)),
            ("name", t("a lamp")),
        ])
    }

    fn visual(index: i32, more: &[(&str, ConfigValue)]) -> ConfigValue {
        table(&[&[("index", I(index))], more].concat())
    }

    /// Three stills, a light and a probe at -1, 2, 3, and of the table a bell and a lamp with all three stills.
    fn map() -> ConfigValue {
        let still = placed(&[("lib_name", t("lamp"))]);
        let object = |kind| placed(&[("game_object_type", t(kind)), ("full_name", t("o"))]);
        let rows = table(&[
            (
                "bell",
                row(&[("reaction", t("ring")), ("ring_every", F(4.0))]),
            ),
            (
                "lamp",
                row(&[
                    (
                        "visuals",
                        table(&[
                            ("broken", visual(2, &[("state", I(1))])),
                            ("whole", visual(0, &[("state", I(0))])),
                        ]),
                    ),
                    ("loose", table(&[("cap", visual(1, &[]))])),
                    ("lights", table(&[("light", at(-1.0))])),
                    ("leftover", t("body")),
                ]),
            ),
        ]);
        let lamps = table(&[
            ("version", I(3)),
            ("break_material", I(29)),
            ("effect_material", I(7)),
            ("lamps", rows),
        ]);
        let map = project(
            &[still.clone(), still.clone(), still],
            &[
                placed(&crate::probes::tests::named(&[
                    ("geometry", I(0)),
                    ("radius", F(1.0)),
                ])),
                object("light"),
            ],
        );
        with(&map, &["srp_lamps"], Some(lamps))
    }

    fn read<T>(map: &ConfigValue, of: impl FnOnce(&Lamps<'_>) -> T) -> Result<T, (String, Fault)> {
        match Project::parse(&path(), &bytes(map)) {
            Ok(project) => Ok(of(&project.lamps)),
            Err(error) => Err((error.at, error.fault)),
        }
    }

    #[test]
    fn a_lamp_is_what_it_names_and_a_bell_takes_no_number() {
        let lamps = read(&map(), |lamps| {
            assert_eq!((lamps.lamps.len(), lamps.bells.len()), (1, 1));
            let lamp = &lamps.lamps[usize::from(LampId(0).0)];
            assert_eq!(lamp.whole.stills, [StillId(0)]);
            assert_eq!(lamp.broken.stills, [StillId(2)]);
            assert_eq!(lamp.broken.pieces[0].still, StillId(1));
            assert_eq!(lamp.broken.pieces[0].flies, Flies::Headwear);
            // The second object: the probe before it stands at the same place.
            assert_eq!(lamp.whole.lights, [ObjectId(1)]);
            lamp.breaks
        });
        let (material, effect, leaves) = (29, 7, Leaves::Body);
        assert_eq!(
            lamps,
            Ok(Breaks {
                material,
                effect,
                leaves
            })
        );
    }

    #[test]
    fn what_is_not_there_or_not_one_or_taken_is_an_error() {
        let lamp = ["srp_lamps", "lamps", "lamp"];
        let but = |to: &[&str], new| {
            let map = with(&map(), &[&lamp[..], to].concat(), Some(new));
            read(&map, |_| ()).expect_err("a wrong table")
        };
        let light = "light at [-1.0, 2.0, 3.0]".to_owned();
        assert_eq!(
            but(&["loose", "cap", "index"], I(2)).1,
            Fault::Taken("render_visuals[2]".into())
        );
        let (at, fault) = but(&["loose", "cap", "index"], I(3));
        assert_eq!(at, "srp_lamps.lamps.lamp.loose.cap.index");
        assert_eq!(fault, Fault::Unresolved("render_visuals[3]".into()));
        let twice = table(&[("a", self::at(-1.0)), ("b", self::at(-1.0))]);
        assert_eq!(but(&["lights"], twice).1, Fault::Taken(light));
        let nowhere = "light at [-1.5, 2.0, 3.0]".to_owned();
        assert_eq!(
            but(&["lights", "light", "x"], F(-1.5)).1,
            Fault::Unresolved(nowhere)
        );
    }
}
