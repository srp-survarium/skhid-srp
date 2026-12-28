//! `shared/lights.kdl`: the lights a mission's sky can have. The values of a light are the knobs of the match's rule.

use std::collections::BTreeMap;

use mission::Name;
use mission::shared::Light;
use mission_rule::{KNOBS, LIGHTS, LightRow, Sky, black_fault};

use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::{Fault, Unfit};

/// The lights. One with a base has the base's values, save those it writes itself; every knob has to be set.
pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Light> {
    let blocks = definitions.all("lights", "light", Given::block);
    let bases = definitions.all("lights", "light", |line| line.at_most_one("base"));
    // The lights past the rows a match has, by the order of their names.
    let extra: Vec<Name> = blocks.keys().skip(usize::from(LIGHTS)).cloned().collect();
    definitions.sound("lights", "light", |line| {
        let own = line.one::<Name>("id");
        let at = line.node.line;
        if extra.contains(&own) {
            return Err(Fault::new(at, Unfit::Lights(LIGHTS)));
        }
        let mut own_first = vec![own.clone()];
        while let Some(base) = &bases[&own_first[own_first.len() - 1]] {
            if *base == own {
                return Err(Fault::new(at, Unfit::LightOfItself(own)));
            }
            if own_first.contains(base) {
                break;
            }
            own_first.push(base.clone());
        }
        let own_first: Vec<Lines> = own_first.iter().map(|name| blocks[name]).collect();
        let unset = |value| Fault::new(at, Unfit::LightUnset { light: own.clone(), value });
        let light = light(&own_first).map_err(unset)?;
        // A value out of its knob's range has its own fault; a light told whole is held to the picture's floors.
        match row(&light).and_then(|row| black_fault(&Sky::of(row))) {
            Some(black) => Err(Fault::new(at, Unfit::LightBlack { light: own, black })),
            None => Ok(light),
        }
    })
}

/// A light out of its own lines and those of its bases, the nearest first; or the knob that none of them sets.
fn light(blocks: &[Lines]) -> Result<Light, &'static str> {
    let values = KNOBS.iter().map(|knob| {
        // A knob is named by its line and its value: "moon-height", "look-god-rays".
        let (word, key) = knob.name.split_once('-').ok_or(knob.name)?;
        let mut lines = blocks.iter().filter_map(|block| block.at_most_once(word));
        let value: f64 = lines.find_map(|line| line.at_most_one(key)).ok_or(knob.name)?;
        Ok((knob.name.to_owned(), (value * Light::PER_ONE as f64).round() as i64))
    });
    values.collect::<Result<_, _>>().map(Light)
}

/// The knobs' row of a light; none for one with a value that is not a knob's.
pub(crate) fn row(light: &Light) -> Option<LightRow> {
    light.values().try_fold(LightRow::default(), |row, (name, value)| row.with(LightRow::knob(name)?, value as f32))
}
