//! `cast.kdl`: the sides, the groups and the people of a mission.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::cast::{
    Character, Group, Missing, Mix, Patrol, People, Person, RollCall, Routine, Standing, Start, HelpWay, Helps, Returns,
};
use mission::{Cast, DeadEnd, Metres, Name, Seconds, Span};

use crate::definitions::Definitions;
use crate::forms::HelpWayWord;
use crate::names::IfDead;
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> Cast {
    let told = definitions.files("cast", |reader, lines| {
        (relations(reader, lines), roll_calls(reader, lines))
    });
    let (relations, roll_calls): (Vec<_>, Vec<_>) = told.into_iter().unzip();
    let sides = definitions.all("cast", "side", |line| line.flag("with-players"));
    let players = sides.iter().find(|(_, with_players)| **with_players);
    let (players, _) =
        players.unwrap_or_else(|| panic!("a checked cast has a side of the players"));
    Cast {
        players: players.clone(),
        sides: sides.into_keys().collect(),
        relations: relations.concat(),
        groups: definitions.told("cast", "group", group),
        roll_calls: roll_calls.concat(),
        joined: BTreeMap::new(),
    }
}

fn roll_calls(reader: &mut Reader, lines: Lines) -> Vec<RollCall> {
    let roll_call = |line: Given| {
        let (caller, asks): (Name, Vec<Name>) = (line.one("caller"), line.one("asks"));
        if asks.contains(&caller) {
            reader.fault(Fault::new(line.node.line, Unfit::AsksItself));
        }
        RollCall {
            caller,
            at: line.one("at"),
            asks,
            every: line.one("every"),
        }
    };
    lines.all("roll-call").map(roll_call).collect()
}

fn relations(reader: &mut Reader, lines: Lines) -> Vec<Standing> {
    // Two sides, in the order of their names, and the line that tells of them.
    let mut told: BTreeMap<[Name; 2], u32> = BTreeMap::new();
    let mut relations = Vec::new();
    for line in lines.all("relation") {
        reader.not_yet_values(line, &["goodwill"]);
        let sides: [Name; 2] = [line.one("a"), line.one("b")];
        let mut pair = sides.clone();
        pair.sort();
        let number = line.node.line;
        if pair[0] == pair[1] {
            reader.fault(Fault::new(number, Unfit::RelationToItself));
        } else if let Some(first) = told.get(&pair) {
            reader.fault(Fault::new(number, Unfit::RelationTwice { first: *first }));
        } else {
            told.insert(pair, number);
        }
        relations.push(Standing {
            sides,
            relation: line.one("kind"),
        });
    }
    relations
}

fn group(reader: &mut Reader, line: Given) -> Group {
    let block = line.block();
    // A template is a group with a mix, so the word says nothing more; the rules hold the two together.
    line.flag("template");
    let people = block.in_order(&["character", "characters"]);
    let people = people.map(|line| people_of(reader, line)).collect();
    let written_life = block.at_most_once("life");
    let life = written_life.and_then(|line| life(reader, line));
    // A life that does not read has been told: what else the group could do with it is not judged.
    let told = written_life.is_some() && life.is_none();
    let written_missing = block.at_most_once("missing").filter(|_| !told);
    let missing = written_missing.and_then(|line| missing(reader, line, life.as_ref()));
    let night_vision = line.flag("night-vision");
    let helps = block.all("helps").map(helps).collect();
    let returns = block.all("returns").map(returns).collect();
    let stays_home = line.flag("stays-home").then(|| line.at_most_one("own-fight").unwrap_or(OWN_FIGHT));
    Group { side: line.one("side"), people, mix: block.all("mix").map(mix).collect(), life, missing, helps, returns, night_vision, stays_home }
}

/// As many return as there are players, at most three: what an author who writes no number has.
const RETURN_WITH_ONE: i64 = 1;
const RETURN_PER_PLAYER: f64 = 1.0;
const RETURN_AT_MOST: i64 = 3;
/// A man does not set out the moment his mate falls.
const SETS_OUT_AFTER: Span = Span { low: 20.0, high: 60.0 };

fn returns(line: Given) -> Returns {
    let from: Option<Vec<Name>> = line.at_most_one("from");
    Returns {
        of: line.one("of"),
        count: line.at_most_one("count").unwrap_or(RETURN_WITH_ONE),
        per_player: Some(line.at_most_one("per-player").unwrap_or(RETURN_PER_PLAYER)),
        most: line.at_most_one("most").unwrap_or(RETURN_AT_MOST),
        person: Person { shown_name: line.one("name"), look: line.one("look"), profile: line.one("profile") },
        from: from.unwrap_or_default(),
        after: line.at_most_one("after").unwrap_or(SETS_OUT_AFTER),
        // `Mission::number_waves` gives it its number.
        wave: 0,
    }
}

/// So far beyond its home a camp that stays there goes out in its own fight, when its author says nothing else.
const OWN_FIGHT: Metres = Metres(25.0);
/// It takes a group a few seconds to make up its mind, when its author says nothing else.
const MAKES_UP_ITS_MIND: Seconds = Seconds(4.0);
/// A gun with no silencer carries this far, and a shot or two may be a man who shoots at a dog.
const HEARS: Metres = Metres(200.0);
const SHOTS: u32 = 6;

fn helps(line: Given) -> Helps {
    let how = match line.at_most_one::<HelpWayWord>("how") {
        Some(HelpWayWord::Watch) => HelpWay::Watch,
        Some(HelpWayWord::Flank) | None => HelpWay::Flank,
    };
    let after = line.at_most_one("after").unwrap_or(MAKES_UP_ITS_MIND);
    let hears = line.at_most_one("hears").unwrap_or(HEARS);
    Helps { group: line.one("group"), how, after, hears, shots: line.at_most_one::<i64>("shots").and_then(|shots| u32::try_from(shots).ok()).unwrap_or(SHOTS) }
}

fn missing(reader: &mut Reader, line: Given, life: Option<&Routine>) -> Option<Missing> {
    // Only a change of guard has somebody wait yet: who walks a route stops to meet nobody.
    if !matches!(life, Some(Routine::Site(_))) {
        let form = Unfit::NotYet("missing in a group that holds no site".to_owned());
        reader.fault(Fault::new(line.node.line, form));
        return None;
    }
    Some(Missing { after: line.one("after"), send: line.at_most_one("send").unwrap_or(1) })
}

fn mix(line: Given) -> Mix {
    Mix {
        person: Person {
            shown_name: line.one("name"),
            look: line.one("look"),
            profile: line.one("profile"),
        },
        share: line.one("share"),
    }
}

fn people_of(reader: &mut Reader, line: Given) -> People {
    let person = Person {
        shown_name: line.one("name"),
        look: line.one("look"),
        profile: line.one("profile"),
    };
    if line.word() == "characters" {
        return People::Unnamed {
            count: line.one("n"),
            per_player: line.at_most_one("per-player"),
            person,
        };
    }
    // The checker's alone: framing.rs judges heads by it, and nothing of it is compiled.
    let _: Option<f64> = line.at_most_one("head-top");
    let block = line.block();
    let starts = block.at_most_once("starts");
    let needed = block.at_most_once("needed");
    needed.inspect(|line| reader.not_yet_values(*line, &["through"]));
    People::Character(Character {
        name: line.one("id"),
        person,
        prefers: line.at_most_one("prefers"),
        starts: starts.map(|line| Start {
            at: line.one("at"),
            has_body: line.at_most_one("body").unwrap_or(true),
            pose: line.at_most_one("pose"),
            gun: line.at_most_one("gun"),
        }),
        needed: needed.map(|line| dead_end(reader, line)),
        face: line.at_most_one("face").map(|face: i64| u8::try_from(face).expect("a face of the range that is checked")),
    })
}

fn dead_end(reader: &Reader, line: Given) -> DeadEnd {
    let why = || {
        let why = line.at_most_one("why");
        why.unwrap_or_else(|| panic!("a checked death that can lose the mission says why"))
    };
    match reader.one(line, "if-dead") {
        IfDead::Restart => DeadEnd::Restart(why()),
        IfDead::Fail => DeadEnd::Fail(why()),
        IfDead::Stage(stage) => DeadEnd::Stage(stage),
    }
}

fn life(reader: &mut Reader, line: Given) -> Option<Routine> {
    let block = line.block();
    match (block.at_most_once("site"), block.at_most_once("patrol")) {
        (Some(site), None) => Some(Routine::Site(site.one("id"))),
        (None, Some(patrol)) => Some(Routine::Patrol(Patrol {
            routes: patrol.one("route"),
            formation: patrol.at_most_one("formation"),
            gap: patrol.at_most_one("gap"),
        })),
        (Some(_), Some(_)) | (None, None) => {
            reader.fault(Fault::new(line.node.line, Unfit::Life));
            None
        }
    }
}
