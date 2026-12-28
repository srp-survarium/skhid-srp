//! The short scenes of a mission with the camera.

use std::collections::BTreeMap;

use mission::cutscene::{Asked, Cutscene, Eye, Filming, LampSpot, MOST_ACTORS, Needs, PartShot, Shot, ShotLamp, ShotMix, TopicShot};
use mission::talk::Staged;
use mission::scene::Dead;
use mission::story::{Deed, DoorWord, Step};
use mission::words::Cut;
use mission::{Name, Seconds, Spot, Whereabouts};

use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::reader::Reader;
use crate::scene::{actors, dead, may_miss, roles};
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
        let cutscene = Cutscene {
            most: line.one("most"),
            always: line.flag("always"),
            mark: mark.map(|line| reader.one(line, "at")),
            far_return: block.at_most_once("far-return").map(|line| line.one("metres")),
            needs: block.at_most_once("needs").map(needs),
            protect: protect.map_or_else(Vec::new, |line| line.many("c")),
            roles: roles(reader, block),
            may_miss: may_miss(block),
            cast_wait: line.at_most_one("cast-wait").unwrap_or(CAST_WAIT),
            actors: actors(block),
            on_dead,
            players: block.at_most_once("players").map_or(0, |line| actors_number(line.one("most"))),
            shots,
            asked: Vec::new(),
            after: block.at_most_once("after").map_or_else(Vec::new, |line| scene_steps(reader, line.block())),
            captions_only: steps_of(reader, block.at_most_once("captions-only")),
        };
        for part in cutscene.unasked_parts() {
            reader.fault(Fault::new(line.node.line, Unfit::PartUnasked(part)));
        }
        cutscene
    })
}

/// Gives every scene the staged talks that its shots open, each with its time and the shots of its topics.
pub(crate) fn opens_talks(cutscenes: &mut BTreeMap<Name, Cutscene>, staged: &BTreeMap<Name, (Staged, Vec<TopicShot>)>) {
    for cutscene in cutscenes.values_mut() {
        let mut opened = BTreeMap::new();
        for shot in &cutscene.shots {
            Step::walk(&shot.steps, &mut |step| {
                if let Step::Deed(Deed::Talk(name)) = step
                    && let Some((staged, shots)) = staged.get(name)
                {
                    let shots = shots.clone();
                    opened.insert(name.clone(), Asked { talk: name.clone(), lasts: staged.lasts, shots });
                }
            });
        }
        cutscene.asked = opened.into_values().collect();
    }
}

/// So long a scene waits for someone to hold the post of each of its parts, unless its file says.
const CAST_WAIT: Seconds = Seconds(15.0);

fn needs(line: Given) -> Needs {
    Needs {
        calm_within: line.one("calm-within"),
        together: line.one("together"),
        wait: line.one("wait"),
    }
}

/// None: the shot does not name one way for its camera.
pub(crate) fn shot(reader: &mut Reader, line: Given) -> Option<Shot> {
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
        part: part_shot(reader, line),
        film: filming(reader, line),
        steps: shot_steps(reader, line.block()),
    })
}

/// The two words by which a shot is one of two forms; a shot says one of them at the most.
fn part_shot(reader: &mut Reader, line: Given) -> Option<PartShot> {
    let there = line.at_most_one::<Name>("there").map(PartShot::There);
    let missing = line.at_most_one::<Name>("missing").map(PartShot::Missing);
    if there.is_some() && missing.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::ShotForms));
    }
    there.or(missing)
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

fn filming(reader: &mut Reader, line: Given) -> Filming {
    let mut spot = |key: &str| match reader.at_most_one(line, key)? {
        Whereabouts::At(spot) => Some(spot),
        Whereabouts::NearestHuman => {
            let form = Unfit::NotYet(format!("{key}=nearest-human"));
            reader.fault(Fault::new(line.node.line, form));
            None
        }
    };
    let (focus, focus_to) = (spot("focus"), spot("focus-to"));
    let block = line.block();
    Filming {
        ease: line.at_most_one("ease"),
        breath: line.at_most_one("breath"),
        soft: line.at_most_one("soft"),
        focus,
        focus_to,
        focus_at: line.at_most_one("focus-at"),
        focus_over: line.at_most_one("focus-over"),
        lens: line.at_most_one("lens"),
        zoom_at: line.at_most_one("zoom-at"),
        zoom_for: line.at_most_one("zoom-for"),
        lamp: block.at_most_once("lamp").and_then(|line| lamp(reader, line)),
        mix: block.at_most_once("mix").map(|line| ShotMix {
            music: line.at_most_one("music"),
            world: line.at_most_one("world"),
        }),
    }
}

/// None: the line does not name one place for its lamp.
fn lamp(reader: &mut Reader, line: Given) -> Option<ShotLamp> {
    let at: Option<Name> = reader.at_most_one(line, "at");
    let by: Option<Name> = reader.at_most_one(line, "by");
    let [ahead, right, up] = ["ahead", "right", "up"].map(|key| line.at_most_one::<f64>(key).map(mission::Metres));
    let at = match (at, by) {
        (Some(point), None) if ahead.is_none() && right.is_none() && up.is_none() => LampSpot::Point(point),
        (None, Some(who)) => LampSpot::By { who, ahead, right, up },
        _ => {
            reader.fault(Fault::new(line.node.line, Unfit::ShotLamp));
            return None;
        }
    };
    Some(ShotLamp {
        at,
        colour: line.one("colour"),
        strength: line.at_most_one("strength"),
        radius: line.at_most_one("radius"),
        on: line.at_most_one("on"),
        off: line.at_most_one("off"),
        fade: line.at_most_one("fade"),
        to: line.at_most_one("to"),
    })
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
    all.extend(steps_among(reader, block.without(&["at", "lamp", "mix"])));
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
