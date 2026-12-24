//! The files that every mission shares: people, levels, pastimes, motions and short lines.

mod barks;
mod motions;
mod profiles;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use profiles::read as profiles;

use mission::Shared;
use mission::shared::{
    Bearing, Chat, Difficulty, Faction, Look, Pastime, Prop, ShownName, SmallAct, Tier,
};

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
        difficulties: definitions.all("difficulties", "difficulty", difficulty),
        pastimes: definitions.all("pastimes", "pastime", pastime),
        props: definitions.all("props", "prop", prop),
        motions: motions::read(definitions),
        barks,
    }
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
    let (always, above) = (line.at_most_one("tier"), line.at_most_one("tier-up"));
    if always.is_some() && above.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::TwoTiers));
    }
    Look {
        faction: line.one("faction"),
        role: line.one("role"),
        tier: always.map_or(Tier::Above(above.unwrap_or(0)), Tier::Always),
        armour: line.at_most_one("armour"),
        mask: line.at_most_one("mask"),
        wears: line.at_most_one("wears").unwrap_or_default(),
        grenades: line.at_most_one("grenades"),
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
