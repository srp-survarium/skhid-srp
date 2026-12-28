// SPDX-License-Identifier: GPL-3.0-or-later
//! The battery stations of a map, and what of the map is only there with them.

use std::collections::HashSet;

use crate::config::{Fields, Text};
use crate::fault::{Fault, Parsed};
use crate::project::{ModeStill, ModeStillId, Object, ObjectId, Stands, named};
use crate::space::{Map, Placement};

/// `victory_item_spawn_points`: a charging station. A match draws those that are in play by weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Station<'bytes> {
    pub place: Placement<Map>,
    pub layer: Text<'bytes>,
    pub weight: i32,
    /// Names of its [`ItemSpawner`](crate::project::ItemSpawner)s. The project can lack them.
    pub spawners: Vec<Text<'bytes>>,
    /// `None` where the project has nothing of what it names: some keep the stations of another mode's project.
    pub shows: Option<Shows>,
}

/// What stands at a station in play and nowhere else: a match that is ready puts it there (0x2669A0) and one that has
/// ended takes it away (0x2670D0).
///
/// Nothing is of two stations, or of one twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shows {
    pub stills: Vec<ModeStillId>,
    /// Lights, particles, sounds, wires and things that move, each [`Stands::WithItsStation`].
    pub objects: Vec<ObjectId>,
}

/// What of the project waits for a station.
pub(crate) struct Waiting<'project, 'bytes> {
    stills: &'project [ModeStill<'bytes>],
    objects: &'project [Object<'bytes>],
    taken_stills: HashSet<ModeStillId>,
    taken_objects: HashSet<ObjectId>,
}

impl<'project, 'bytes> Waiting<'project, 'bytes> {
    pub(crate) fn new(
        stills: &'project [ModeStill<'bytes>],
        objects: &'project [Object<'bytes>],
    ) -> Self {
        Self {
            stills,
            objects,
            taken_stills: HashSet::new(),
            taken_objects: HashSet::new(),
        }
    }

    /// The still that stands where the solid `name` does (0x266B5C).
    fn still(&mut self, name: &str) -> Result<Option<ModeStillId>, Fault> {
        let found = (0..).map(ModeStillId).zip(self.stills);
        let found = found.filter(|(_, still)| still.name.strip_prefix("render_") == Some(name));
        one(name, found.map(|(id, _)| id), &mut self.taken_stills)
    }

    fn object(&mut self, name: &str) -> Result<Option<ObjectId>, Fault> {
        let found = (0..).map(ObjectId).zip(self.objects);
        let found = found
            .filter(|(_, object)| object.stands == Stands::WithItsStation && object.name == name);
        one(name, found.map(|(id, _)| id), &mut self.taken_objects)
    }

    fn shows(&mut self, stills: &[Text<'_>], objects: &[Text<'_>]) -> Result<Option<Shows>, Fault> {
        let (mut shows, mut lacks) = (Shows::default(), None);
        for name in stills {
            match self.still(name)? {
                Some(still) => shows.stills.push(still),
                None => lacks = Some(name),
            }
        }
        for name in objects {
            match self.object(name)? {
                Some(object) => shows.objects.push(object),
                None => lacks = Some(name),
            }
        }
        match lacks {
            None => Ok(Some(shows)),
            Some(_) if shows == Shows::default() => Ok(None),
            Some(name) => Err(Fault::Unresolved(name.to_string())),
        }
    }
}

fn one<I: Copy + Eq + std::hash::Hash>(
    name: &str,
    mut found: impl Iterator<Item = I>,
    taken: &mut HashSet<I>,
) -> Result<Option<I>, Fault> {
    match (found.next(), found.next()) {
        (_, Some(_)) => Err(Fault::Several(name.to_owned())),
        (Some(id), None) if !taken.insert(id) => Err(Fault::Taken(name.to_owned())),
        (id, None) => Ok(id),
    }
}

impl<'bytes> Station<'bytes> {
    pub(crate) fn parse(
        fields: &mut Fields<'bytes>,
        waiting: &mut Waiting<'_, 'bytes>,
    ) -> Parsed<Self> {
        let (spawners, mut solids, mut objects) = fields.table("attached_objects", |fields| {
            // The game asks a station for neither.
            fields.unused(&["composits", "spawn_boxes"]);
            let mut solids = named(fields, "collision_geometries")?;
            solids.extend(named(fields, "boxes")?);
            Ok((
                named(fields, "spawners")?,
                solids,
                named(fields, "wire_sets")?,
            ))
        })?;
        fields.table("attached_c_objects", |fields| {
            solids.extend(named(fields, "collision_geometries")?);
            for key in ["lights", "particles", "skeletons", "sounds"] {
                objects.extend(named(fields, key)?);
            }
            Ok(())
        })?;
        Ok(Self {
            place: Placement::parse(fields)?,
            layer: fields.text("layer")?,
            weight: fields.whole("spawners_weight")?,
            spawners,
            shows: waiting.shows(&solids, &objects)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Shows;
    use crate::build::{ConfigValue, I, bytes, list, path, t, table, with};
    use crate::project::tests::{placed, project};
    use crate::project::{ModeStillId, ObjectId, Stands};
    use crate::{Fault, Project};

    fn names(of: &[&str]) -> ConfigValue {
        let entries: Vec<_> = of.iter().map(|name| table(&[("name", t(name))])).collect();
        list(&entries)
    }

    fn station(boxes: &[&str], lights: &[&str]) -> ConfigValue {
        let none = || names(&[]);
        let shapes = table(&[
            ("boxes", names(boxes)),
            ("collision_geometries", none()),
            ("spawners", none()),
            ("wire_sets", none()),
        ]);
        let others = table(&[
            ("collision_geometries", none()),
            ("lights", names(lights)),
            ("particles", none()),
            ("skeletons", none()),
            ("sounds", none()),
        ]);
        placed(&[
            ("attached_objects", shapes),
            ("attached_c_objects", others),
            ("layer", t("mode_3")),
            ("spawners_weight", I(5)),
        ])
    }

    /// What each of `stations` shows in a map with a mode's still `box`, and a light `lamp` that waits after one of the
    /// same name that does not.
    fn shown(stations: &[ConfigValue]) -> Result<Vec<Option<Shows>>, (String, Fault)> {
        let light = placed(&[("game_object_type", t("light")), ("full_name", t("lamp"))]);
        let waits = with(&light, &["is_temporary"], Some(ConfigValue::Boolean(true)));
        let still = placed(&[("lib_name", t("crate")), ("render_name", t("render_box"))]);
        let map = project(&[], &[light, waits]);
        let map = with(&map, &["temporary_render_visuals"], Some(list(&[still])));
        let rules = table(&[("victory_item_spawn_points", list(stations))]);
        let file = bytes(&with(&map, &["server_objects"], Some(rules)));
        match Project::parse(&path(), &file) {
            Ok(map) => {
                let stands: Vec<_> = map.objects.iter().map(|object| object.stands).collect();
                assert_eq!(stands, [Stands::Always, Stands::WithItsStation]);
                Ok(map.rules.stations.into_iter().map(|it| it.shows).collect())
            }
            Err(error) => Err((error.at, error.fault)),
        }
    }

    #[test]
    fn a_station_shows_all_that_it_names_or_the_map_has_none_of_it() {
        let whole = station(&["box"], &["lamp"]);
        let shows = Shows {
            stills: vec![ModeStillId(0)],
            objects: vec![ObjectId(1)],
        };
        let elsewhere = station(&["rack"], &["torch"]);
        assert_eq!(
            shown(&[elsewhere, whole.clone()]),
            Ok(vec![None, Some(shows)])
        );
        let at = |number| format!("server_objects.victory_item_spawn_points[{number}]");
        let part = station(&["box"], &["torch"]);
        assert_eq!(
            shown(&[part]),
            Err((at(0), Fault::Unresolved("torch".into())))
        );
        assert_eq!(
            shown(&[whole.clone(), whole]),
            Err((at(1), Fault::Taken("box".into())))
        );
    }
}
