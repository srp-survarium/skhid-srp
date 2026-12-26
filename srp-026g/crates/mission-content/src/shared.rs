//! The files that every mission shares: people, levels, pastimes, motions, short lines and lights.

mod barks;
mod lights;
mod motions;
mod profiles;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use lights::read as lights;
pub(crate) use lights::row as light_row;
pub(crate) use profiles::read as profiles;

use std::collections::BTreeMap;

use mission::shared::{
    Bearing, Chat, Difficulty, Faction, Gear, Look, Pastime, Prop, ShownName, SmallAct, SmallNoise,
};
use mission::shared::{Tough, WornArtefact};
use mission::words::{ArtefactWhen, BarePart};
use mission::{Name, Shared};

use crate::definitions::Definitions;
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> Shared {
    let factions = definitions.all("factions", "faction", faction);
    let barks = barks::read(definitions, &factions);
    Shared {
        factions,
        shown_names: definitions.all("looks", "name", shown_name),
        looks: definitions.told("looks", "look", look),
        profiles: profiles(definitions),
        difficulties: difficulties(definitions),
        pastimes: definitions.all("pastimes", "pastime", pastime),
        props: definitions.all("props", "prop", prop),
        motions: motions::read(definitions),
        barks,
        lights: lights::read(definitions),
    }
}

pub(crate) fn difficulties(definitions: &mut Definitions) -> BTreeMap<Name, Difficulty> {
    definitions.all("difficulties", "difficulty", difficulty)
}

fn faction(line: Given) -> Faction {
    Faction {
        emblem: line.at_most_one("emblem"),
        dress: line.at_most_one("dress"),
        voice: line.at_most_one("voice"),
    }
}

fn shown_name(line: Given) -> ShownName {
    ShownName {
        shown: line.one("shown"),
        faction: line.one("faction"),
    }
}

fn look(reader: &mut Reader, line: Given) -> Look {
    let (level, tiers_up) = (line.at_most_one("gear"), line.at_most_one("tier-up"));
    if level.is_some() && tiers_up.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::TwoGears));
    }
    let of_players = Gear::OfPlayers {
        tiers_up: tiers_up.unwrap_or(0),
    };
    let without: Option<Vec<BarePart>> = line.at_most_one("without");
    let kind = line.at_most_one("artefact");
    let when = line.at_most_one("artefact-when");
    if kind.is_none() && when.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::WhenWithoutArtefact));
    }
    let tough: Option<f64> = line.at_most_one("tough");
    Look {
        faction: line.one("faction"),
        role: line.one("role"),
        gear: level.map_or(of_players, Gear::OfLevel),
        gun: line.at_most_one("gun"),
        armour: line.at_most_one("armour"),
        mask: line.at_most_one("mask"),
        wears: line.at_most_one("wears").unwrap_or_default(),
        without: without.into_iter().flatten().collect(),
        grenades: line.at_most_one("grenades"),
        smoke: line.at_most_one("smoke"),
        // In range by the list; hundredths are all that the game can tell apart.
        tough: tough.map(|times| Tough((times * 100.0).round() as u16)),
        artefact: kind.map(|kind| WornArtefact { kind, when: when.unwrap_or(ArtefactWhen::Hurt) }),
    }
}

fn difficulty(line: Given) -> Difficulty {
    let enemies = line.block().once("enemies");
    Difficulty {
        skill: enemies.one("skill"),
        notice: enemies.one("notice"),
        startle: enemies.one("startle"),
        search: enemies.one("search"),
        count: enemies.one("count"),
        respawn: line.block().once("humans").one("respawn"),
    }
}

fn pastime(line: Given) -> Pastime {
    let block = line.block();
    let act = |line: Given| SmallAct {
        act: line.one("what"),
        every: line.one("every"),
    };
    let noise = |line: Given| SmallNoise {
        noise: line.one("what"),
        every: line.one("every"),
    };
    Pastime {
        men: line.one("men"),
        lasts: line.one("lasts"),
        each: block.at_most_once("each").map(|line| Bearing {
            pose: line.one("pose"),
            gun: line.at_most_one("gun"),
            holding: line.at_most_one("holding"),
        }),
        talk: block.at_most_once("talk").map(|line| Chat {
            every: line.one("every"),
            gesture: line.at_most_one("gesture"),
        }),
        acts: block.all("act").map(act).collect(),
        noises: block.all("noise").map(noise).collect(),
        line: block.at_most_once("line").map(|line| line.one("kind")),
    }
}

fn prop(line: Given) -> Prop {
    Prop {
        kind: line.one("kind"),
        model: line.one("model"),
        lies: line.at_most_one("lies"),
    }
}
