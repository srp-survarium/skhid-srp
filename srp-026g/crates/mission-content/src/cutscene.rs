//! The short scenes of a mission with the camera.

use std::collections::BTreeMap;

use mission::cutscene::{Cutscene, Eye, MOST_ACTORS, Needs, Shot};
use mission::scene::Dead;
use mission::story::{Deed, DoorWord, Step};
use mission::words::Cut;
use mission::{Name, Spot, Whereabouts};

use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::scene::{actors, dead, roles};
use crate::story::{steps, steps_among};
use crate::talk::steps_of;
use crate::{Fault, Unfit};

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Cutscene> {
    definitions.told("scene-file", "cutscene", |reader, line| {
        let block = line.block();
        let shots = block.all("shot").filter_map(|line| shot(reader, line)).collect();
        let on_dead: Option<Dead> = block.at_most_once("on-dead").map(dead);
        let mark = block.at_most_once("mark");
        let protect = block.at_most_once("protect");
        Cutscene {
            most: line.one("most"),
            always: line.flag("always"),
            mark: mark.map(|line| reader.one(line, "at")),
            needs: block.at_most_once("needs").map(needs),
            protect: protect.map_or_else(Vec::new, |line| line.many("c")),
            roles: roles(reader, block),
            actors: actors(block),
            on_dead,
            players: block.at_most_once("players").map_or(0, |line| actors_number(line.one("most"))),
            shots,
            after: block.at_most_once("after").map_or_else(Vec::new, |line| scene_steps(reader, line.block())),
            captions_only: steps_of(reader, block.at_most_once("captions-only")),
        }
    })
}

fn needs(line: Given) -> Needs {
    Needs {
        calm_within: line.one("calm-within"),
        together: line.one("together"),
        wait: line.one("wait"),
    }
}

/// None: the shot does not name one way for its camera.
fn shot(reader: &mut Reader, line: Given) -> Option<Shot> {
    let cut = line.at_most_one::<Cut>("through");
    let eye = if cut == Some(Cut::OwnEyes) { own_eyes(reader, line) } else { eye(reader, line) };
    let look = looked_at(reader, line);
    let is_told_what_to_look_at = match &eye {
        Some(Eye::Along(_)) => look.is_some(),
        // A close shot looks at its man, and no other place can be asked of it.
        Some(Eye::Close(_) | Eye::OwnEyes) => look.is_none(),
        Some(Eye::With { .. }) | None => true,
    };
    if eye.is_some() && !is_told_what_to_look_at {
        reader.fault(Fault::new(line.node.line, Unfit::ShotLook));
    }
    Some(Shot {
        eye: eye?,
        look,
        zoom: line.at_most_one("zoom"),
        lasts: line.one("for"),
        through_black: cut == Some(Cut::Black),
        with_players: with_players(line),
        steps: shot_steps(reader, line.block()),
    })
}

/// A number of actors as the schema lets it through.
fn actors_number(number: i64) -> u8 {
    u8::try_from(number).unwrap_or(MOST_ACTORS)
}

/// The numbers of actors with which the line says the shot is shown; none: it says neither end.
fn with_players(line: Given) -> Option<[u8; 2]> {
    let from = line.at_most_one::<i64>("players-from").map(actors_number);
    let to = line.at_most_one::<i64>("players-to").map(actors_number);
    (from.is_some() || to.is_some()).then(|| [from.unwrap_or(1), to.unwrap_or(MOST_ACTORS)])
}

/// A shot through the players' own eyes has no camera, and the line names none.
fn own_eyes(reader: &mut Reader, line: Given) -> Option<Eye> {
    if ["from", "to", "along", "with", "close", "zoom"].into_iter().any(|word| line.has(word)) {
        reader.fault(Fault::new(line.node.line, Unfit::ShotWay));
        return None;
    }
    Some(Eye::OwnEyes)
}

/// What the shot looks at. A camera has no human of its own, so it cannot be told to look at the nearest one.
fn looked_at(reader: &mut Reader, line: Given) -> Option<Spot> {
    match reader.at_most_one(line, "look-at")? {
        Whereabouts::At(spot) => Some(spot),
        Whereabouts::NearestHuman => {
            let form = Unfit::NotYet("look-at=nearest-human".to_owned());
            reader.fault(Fault::new(line.node.line, form));
            None
        }
    }
}

/// The one way that the line names: `from` (with or without `to`), `along`, `with` or `close`.
fn eye(reader: &mut Reader, line: Given) -> Option<Eye> {
    let from: Option<Name> = reader.at_most_one(line, "from");
    let to: Option<Name> = reader.at_most_one(line, "to");
    let along: Vec<Name> = reader.several(line, "along");
    let with: Option<Name> = reader.at_most_one(line, "with");
    let close: Option<Name> = reader.at_most_one(line, "close");
    let glides_from_nowhere = from.is_none() && to.is_some();
    let points = from.map(|from| std::iter::once(from).chain(to).collect::<Vec<_>>());
    let along = Some(along).filter(|along| !along.is_empty());
    let beside = with.map(|who| Eye::With {
        who,
        side: line.at_most_one("side").unwrap_or(mission::words::CamSide::Behind),
        back: line.at_most_one("back"),
        up: line.at_most_one("up"),
    });
    let ways = [
        points.map(Eye::Along),
        along.map(Eye::Along),
        beside,
        close.map(Eye::Close),
    ];
    let mut ways = ways.into_iter().flatten();
    match (ways.next(), ways.next()) {
        (Some(way), None) if !glides_from_nowhere => Some(way),
        _ => {
            reader.fault(Fault::new(line.node.line, Unfit::ShotWay));
            None
        }
    }
}

/// What stands `at` a second runs beside the shot's own run of steps, from the shot's beginning on.
fn shot_steps(reader: &mut Reader, block: Lines) -> Vec<Step> {
    let beside = block.all("at").map(|at| Step::Beside {
        after: at.one("s"),
        steps: steps(reader, at.block()),
    });
    let mut all: Vec<Step> = beside.collect();
    all.extend(steps_among(reader, block.without(&["at"])));
    Step::walk_mut(&mut all, &mut without_waiting);
    all
}

/// The steps of a block of a short scene that are not a shot's own: they keep its one clock too.
fn scene_steps(reader: &mut Reader, block: Lines) -> Vec<Step> {
    let mut all = steps(reader, block);
    Step::walk_mut(&mut all, &mut without_waiting);
    all
}

/// A short scene has one clock: a door that one of its steps shuts, by itself or by a man's hand, does not wait for its
/// doorway to be free.
fn without_waiting(step: &mut Step) {
    if let Step::Deed(Deed::Door { word, .. }) = step
        && *word == DoorWord::Shut
    {
        *word = DoorWord::ShutAtOnce;
    }
}
