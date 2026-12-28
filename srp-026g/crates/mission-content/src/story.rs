//! The objectives and the stages of a mission, and the steps that rules and talks take.

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;

use mission::story::{
    Ask, AtShare, BlastHarm, CarryTo, Chapter, Deed, DoorWord, Event, Fires, Gesturing, Goal, Goggled, Happening, Led, Objective, Offered, Order, Pairing, Partners, PlayersPart, Pressure,
    Ready, Regard, Rule, RunsWhile, Stage, Step, Tally, Timing, Track, Trail, Treats,
};
use mission::shared::Bearing;
use mission::talk::Answer;
use mission::words::{OnOff, WornThing};
use mission::{Company, Metres, Name, Seconds, Speaker, Spot, Text, Whereabouts, Who};

use crate::condition::Written;
use crate::definitions::Definitions;
use crate::files::{Layer, Part};
use crate::forms::{EventKind, OrderKind, StepKind, WaveTiming};
use crate::read::{Given, Lines, Read};
use crate::reader::Reader;
use crate::{Fault, Unfit, talk};

pub(crate) fn objectives(definitions: &mut Definitions) -> BTreeMap<Name, Objective> {
    definitions.told("objectives", "objective", |reader, line| {
        let block = line.block();
        let (mut text, mut text_at) = (None, Vec::new());
        for written in block.all("text") {
            match written.at_most_one("at") {
                Some(point) => text_at.push((point, written.one("t"))),
                None => text = Some(written.one("t")),
            }
        }
        // The two stand together: a task with one alone is refused before.
        let of = line.at_most_one::<i64>("count").zip(line.at_most_one::<String>("counts"));
        let count = of.map(|(of, reading)| Tally {
            of,
            per_player: line.at_most_one("per-player"),
            counts: reader.counted(&reading),
        });
        Objective {
            order: line.one("order"),
            goal: block.once("goal").one("t"),
            short: block.at_most_once("short").map(|short| short.one("t")),
            text,
            text_at,
            is_optional: line.flag("optional"),
            is_ticked_at_win: line.has("at-win"),
            count,
        }
    })
}

pub(crate) fn chapters(definitions: &mut Definitions) -> BTreeMap<Name, Chapter> {
    definitions.told("chapter-file", "chapter", |reader, line| {
        let (goal, corpses, rules) = lasting(reader, line.block());
        Chapter {
            goal,
            corpses,
            rules,
        }
    })
}

/// Each stage with the chapter of its folder, if that is one of `chapters`.
pub(crate) fn stages(
    definitions: &mut Definitions,
    chapters: &BTreeMap<Name, Chapter>,
) -> BTreeMap<Name, Stage> {
    let stages = definitions.each_file("stage-file", |reader, file| {
        let line = file.checked.lines().once("stage");
        let folder = match &file.layer {
            Layer::Mission(Part::Stage { chapter, .. }) => chapter.as_deref(),
            Layer::Shared | Layer::Map(_) | Layer::Mission(_) => None,
        };
        let chapter = chapters.keys().find(|name| Some(name.as_str()) == folder);
        let (goal, corpses, rules) = lasting(reader, line.block());
        let stage = Stage {
            chapter: chapter.cloned(),
            goal,
            corpses,
            rules,
        };
        (line.one("id"), stage)
    });
    stages.into_iter().collect()
}

pub(crate) fn tracks(definitions: &mut Definitions) -> BTreeMap<Name, Track> {
    definitions.told("track-file", "track", |reader, line| {
        let block = line.block();
        // A track's own goal would be a second present task beside the stage's: no panel shows one.
        reader.not_yet_lines(block, &["goal", "corpses", "leash"]);
        Track {
            rules: rules(reader, block),
        }
    })
}

/// The clocks that run only while something holds, by their names. The rules have seen that every line of one name
/// says the same.
pub(crate) fn clocks(definitions: &mut Definitions) -> BTreeMap<Name, RunsWhile> {
    let clocks = definitions.every_file(|reader, lines| {
        let lines = lines.deep().into_iter();
        let timers = lines.filter(|line| line.step() == Some(StepKind::Timer));
        let clocks = timers.filter_map(|line| {
            let written: Written = line.at_most_one("while")?;
            let condition = reader.condition(&written);
            let why = line.at_most_one("why");
            Some((line.one("id"), RunsWhile { condition, why }))
        });
        clocks.collect::<Vec<_>>()
    });
    clocks.into_iter().flatten().collect()
}

/// What a stage holds, and a chapter for its stages: the goal, how long the dead lie and the rules.
fn lasting(reader: &mut Reader, block: Lines) -> (Option<Goal>, Option<Seconds>, Vec<Rule>) {
    reader.not_yet_lines(block, &["leash"]);
    let goal = block.at_most_once("goal").map(|line| goal(reader, line));
    let corpses = block.at_most_once("corpses").map(|line| line.one("fade"));
    (goal, corpses, rules(reader, block))
}

fn rules(reader: &mut Reader, block: Lines) -> Vec<Rule> {
    let rules = block.all("on").filter_map(|line| rule(reader, line));
    rules.collect()
}

fn goal(reader: &mut Reader, line: Given) -> Goal {
    Goal {
        objective: line.one("id"),
        marker: reader.at_most_one(line, "marker"),
        timer: line.at_most_one("timer"),
    }
}

/// None for a rule on an event that is not compiled yet.
fn rule(reader: &mut Reader, line: Given) -> Option<Rule> {
    reader.not_yet_values(line, &["calm"]);
    let on = event(reader, line.event());
    let only_if: Option<Written> = line.at_most_one("if");
    let steps = steps(reader, line.block());
    // A group's losses are counted for the remarks alone.
    if matches!(on, Some(Event::Happening(Happening::Loses(_)))) {
        reader.fault(Fault::new(line.node.line, Unfit::NotYet("on loses= in a rule".to_owned())));
    }
    let on = meeting(reader, line.event(), on?, &steps);
    Some(Rule {
        line: line.node.line,
        on,
        prompt: of_use(line.event(), "prompt"),
        needs: of_use(line.event(), "needs"),
        motion: of_use(line.event(), "motion"),
        only_if: only_if.map(|written| reader.condition(&written)),
        fires: fires(line),
        steps,
    })
}

/// A rule that begins a talk as a player comes into an area waits until the player also has a free line to the one who
/// speaks, unless it says `in-sight=#false`: a talk does not open through a wall.
fn meeting(reader: &mut Reader, event: Given, on: Event, steps: &[Step]) -> Event {
    if EventKind::of(event.word()) != Some(EventKind::Enter) {
        return on;
    }
    let asked: Option<bool> = event.at_most_one("in-sight");
    let speaker = match &on {
        Event::Happening(Happening::Enter { area, who: Who::Humans }) => {
            talk_of(steps).and_then(|talk| reader.speakers.get(&talk)).map(|speaker| (area.clone(), speaker.clone()))
        }
        _ => None,
    };
    match speaker {
        Some((from, speaker)) if asked != Some(false) => {
            let at = Spot::Character(speaker);
            Event::Happening(Happening::Look { at, how: Regard::Line { from } })
        }
        Some(_) => on,
        None => {
            if asked.is_some() {
                reader.fault(Fault::new(event.node.line, Unfit::SightWithoutTalk));
            }
            on
        }
    }
}

/// The first talk that these steps begin.
fn talk_of(steps: &[Step]) -> Option<Name> {
    let mut first = None;
    Step::walk(steps, &mut |step| {
        if let Step::Deed(Deed::Talk(talk)) = step {
            first.get_or_insert_with(|| talk.clone());
        }
    });
    first
}

/// What only a use says.
fn of_use<T: Read>(event: Given, slot: &str) -> Option<T> {
    match EventKind::of(event.word()) {
        Some(EventKind::Use) => event.at_most_one(slot),
        _ => None,
    }
}

pub(crate) fn fires(line: Given) -> Fires {
    let from_now = line.flag("from-now");
    match line.at_most_one("again") {
        Some(apart) => Fires::Again(apart),
        None if from_now => Fires::OnceFromNow,
        None => Fires::Once,
    }
}

pub(crate) fn event(reader: &mut Reader, line: Given) -> Option<Event> {
    // One that is only proposed has no kind; the same for steps and orders below.
    let Some(kind) = EventKind::of(line.word()) else {
        reader.not_yet(line);
        return None;
    };
    Some(match kind {
        EventKind::Entered => Event::Entered,
        EventKind::Enter => {
            reader.not_yet_values(line, &["by"]);
            let who = reader.at_most_one(line, "who").unwrap_or(Who::Humans);
            Event::Happening(Happening::Enter { area: line.one("enter"), who })
        }
        EventKind::Use => {
            let spot = spot_on_the_map(reader, line, "use")?;
            Event::Happening(Happening::Use {
                spot,
                hold: line.at_most_one("hold"),
            })
        }
        EventKind::Shot => Event::Happening(Happening::Shot(line.one("shot"))),
        EventKind::Grenade => Event::Happening(Happening::Grenade(line.one("grenade"))),
        EventKind::Hurt => Event::Happening(Happening::Look { at: Spot::Character(line.one("hurt")), how: Regard::Harm }),
        EventKind::Aimed => Event::Happening(Happening::Look {
            at: Spot::Character(line.one("aimed")),
            how: Regard::Sights {
                within: line.at_most_one("within").unwrap_or(AIMS_FROM),
                hold: line.at_most_one("hold").unwrap_or(LOOKS_FOR),
            },
        }),
        EventKind::Look => Event::Happening(Happening::Look {
            at: spot_on_the_map(reader, line, "look")?,
            how: Regard::Eyes {
                within: line.at_most_one("within").unwrap_or(LOOKS_FROM),
                hold: line.at_most_one("hold").unwrap_or(LOOKS_FOR),
            },
        }),
        EventKind::Seen => Event::Happening(Happening::Seen(line.one("seen"))),
        EventKind::Loses => Event::Happening(Happening::Loses(line.one("loses"))),
        EventKind::Does => {
            let who: Who = reader.one(line, "does");
            // The match tells what a man does: a character, or whoever of a group.
            if !matches!(who, Who::Character(_) | Who::Company(Company::Group(_))) {
                let form = Unfit::NotYet("on does=<humans or a side>".to_owned());
                reader.fault(Fault::new(line.node.line, form));
                return None;
            }
            Event::Happening(Happening::Does { who, what: line.one("what") })
        }
        EventKind::Missing => Event::Happening(Happening::Missing(line.one("missing"))),
        EventKind::BodyFound => Event::Happening(Happening::BodyFound(line.one("body-found"))),
        EventKind::Tripped => Event::Happening(Happening::Tripped(line.one("tripped"))),
        EventKind::Timer => Event::Timer(line.one("timer")),
        EventKind::When => Event::When(reader.condition(&line.one("when"))),
        EventKind::Done => Event::Happening(Happening::Done(reader.one(line, "done"))),
        EventKind::Arrived => Event::Happening(Happening::Arrived {
            who: line.one("arrived"),
            at: line.one("at"),
        }),
        EventKind::NoProgress => Event::NoProgress(line.one("no-progress")),
        EventKind::Human => Event::Happening(Happening::Human(line.one("human"))),
        EventKind::Damaged => Event::Happening(Happening::Damaged(line.one("damaged"))),
        EventKind::Mended => Event::Happening(Happening::Mended(line.one("mended"))),
        EventKind::Destroyed => Event::Happening(Happening::Destroyed(line.one("destroyed"))),
        EventKind::Killed => {
            let who = reader.one(line, "killed");
            // The match tells of the deaths of characters and of group members.
            if !matches!(who, Who::Character(_) | Who::Company(Company::Group(_))) {
                let form = Unfit::NotYet("on killed=<humans or a side>".to_owned());
                reader.fault(Fault::new(line.node.line, form));
                return None;
            }
            Event::Happening(Happening::Killed(who))
        }
        EventKind::Taken => Event::Happening(Happening::Taken {
            thing: line.one("taken"),
            by: reader.at_most_one(line, "who"),
        }),
        EventKind::Dropped => Event::Happening(Happening::Dropped(line.one("dropped"))),
        EventKind::Delivered => Event::Happening(Happening::Delivered {
            thing: line.one("delivered"),
            by: reader.at_most_one(line, "who"),
        }),
        EventKind::Found => Event::Happening(Happening::Found(line.one("found"))),
        EventKind::Sprung => Event::Happening(Happening::Sprung(line.one("sprung"))),
        EventKind::Shout => Event::Happening(Happening::Shouted { group: line.one("shout"), by: line.one("by") }),
        EventKind::Spent => Event::Happening(Happening::Spent(line.one("spent"))),
        EventKind::Thrown => Event::Happening(Happening::Thrown(line.one("thrown"))),
        EventKind::Opened => Event::Happening(Happening::Opened {
            door: line.one("opened"),
            by: reader.at_most_one(line, "who"),
        }),
        EventKind::Leave
        | EventKind::Stay
        | EventKind::Disarmed
        | EventKind::Left => {
            reader.not_yet(line);
            return None;
        }
    })
}

/// From how near a player sees what a rule waits for him to look at, and for how long, where its line says neither.
const LOOKS_FROM: Metres = Metres(40.0);
const LOOKS_FOR: Seconds = Seconds(1.0);
/// From how near a player who aims at a character is taken to do so, where the line says nothing.
const AIMS_FROM: Metres = Metres(30.0);

/// What this word of an event names for a player to use or look at. No match knows yet where a crate of the game stands.
fn spot_on_the_map(reader: &mut Reader, line: Given, word: &str) -> Option<Spot> {
    let spot = reader.one(line, word);
    if let Spot::Crate(_) = spot {
        let form = Unfit::NotYet(format!("on {word}=<crate>"));
        reader.fault(Fault::new(line.node.line, form));
        return None;
    }
    Some(spot)
}

/// The steps in a block, without those that are not compiled yet.
pub(crate) fn steps(reader: &mut Reader, lines: Lines) -> Vec<Step> {
    steps_among(reader, lines.every())
}

/// The same for these lines of a block, which may hold other things beside its steps.
pub(crate) fn steps_among<'a>(
    reader: &mut Reader,
    lines: impl Iterator<Item = Given<'a>>,
) -> Vec<Step> {
    let mut lines = lines.peekable();
    let mut steps = Vec::new();
    while let Some(line) = lines.next() {
        if StepKind::of(line.word()) == Some(StepKind::If) {
            // An "else" stands right behind its "if"; a rule of the checker refuses any other.
            let other = lines.next_if(|next| StepKind::of(next.word()) == Some(StepKind::Else));
            steps.push(branches(reader, line, other));
        } else {
            steps.extend(step(reader, line));
        }
    }
    steps
}

/// An "if" with the "else" behind it, if it has one.
fn branches(reader: &mut Reader, line: Given, other: Option<Given>) -> Step {
    let only_if: Written = line.one("c");
    Step::If {
        only_if: reader.condition(&only_if),
        then: steps(reader, line.block()),
        otherwise: other.map_or_else(Vec::new, |other| steps(reader, other.block())),
    }
}

fn step(reader: &mut Reader, line: Given) -> Option<Step> {
    let Some(kind) = StepKind::of(line.word()) else {
        reader.not_yet(line);
        return None;
    };
    Some(match kind {
        StepKind::Goto => Step::Goto(line.one("to")),
        StepKind::Win => Step::Win,
        StepKind::Fail => Step::Fail(line.one("why")),
        StepKind::Set => Step::Set {
            fact: line.one("f"),
            value: line.one("value"),
        },
        StepKind::Add => Step::Add {
            fact: line.one("f"),
            by: line.one("n"),
        },
        StepKind::Timer => {
            // What it runs while, and what is read while it stands, are the clock's own: [`clocks`].
            reader.not_yet_values(line, &["paused"]);
            Step::Timer {
                clock: line.one("id"),
                runs: line.one("s"),
            }
        }
        StepKind::Cancel => Step::Cancel(line.one("id")),
        StepKind::EndFight => Step::Deed(Deed::EndFight),
        StepKind::Objective => Step::Objective {
            objective: line.one("id"),
            verb: line.one("verb"),
            why: line.at_most_one("why"),
        },
        StepKind::Hint => Step::Deed(Deed::Hint(line.one("t"))),
        StepKind::Say => {
            let Said { speaker, line, gesture, shares, low } = say(reader, line);
            Step::Deed(Deed::Say { speaker, line, gesture, shares, low })
        }
        StepKind::Gesture => Step::Deed(Deed::Gesture {
            who: line.one("c"),
            gesture: Gesturing {
                gesture: line.one("g"),
                at: reader.at_most_one(line, "at"),
            },
        }),
        StepKind::Face => Step::Deed(Deed::Face { who: line.one("c"), at: reader.one(line, "at") }),
        StepKind::Act => Step::Deed(Deed::Act { who: line.one("c"), act: line.one("a") }),
        StepKind::Pose => Step::Deed(Deed::Pose {
            who: line.one("c"),
            bearing: Bearing {
                pose: line.one("p"),
                gun: line.at_most_one("gun"),
                holding: line.at_most_one("holding"),
            },
        }),
        StepKind::Pastime => Step::Deed(Deed::Pastime {
            gathering: line.one("g"),
            pastime: line.one("p"),
            kept: line.flag("keep"),
        }),
        StepKind::PastimeFree => Step::Deed(Deed::PastimeFree(line.one("g"))),
        StepKind::Talk => Step::Deed(Deed::Talk(line.one("t"))),
        StepKind::Bring => Step::Deed(Deed::Bring {
            who: reader.one(line, "w"),
            at: reader.at_most_one(line, "at"),
        }),
        StepKind::Teleport => Step::Deed(Deed::Teleport {
            who: reader.one(line, "w"),
            at: line.one("at"),
            black: line.at_most_one("black").unwrap_or(true),
        }),
        StepKind::Order => Step::Deed(Deed::Order {
            who: reader.one(line, "w"),
            order: order(reader, line)?,
        }),
        StepKind::Track => Step::Track {
            track: line.one("id"),
            to: line.one("state"),
        },
        StepKind::Marker => Step::Mark {
            at: pinned(reader, line, "marker at=nearest-human")?,
            label: line.one("label"),
            in_world: line.at_most_one("in-world").unwrap_or(false),
        },
        StepKind::Unmark => Step::Unmark(pinned(reader, line, "unmark at=nearest-human")?),
        StepKind::Reveal => Step::Reveal {
            thing: line.one("t"),
            how: line.one("how"),
            within: line.at_most_one("within"),
        },
        StepKind::CutRadio => Step::CutRadio(line.one("s")),
        StepKind::Blast => Step::Deed(Deed::Blast { at: line.one("at"), harm: blast_harm(line) }),
        StepKind::Sound => Step::Deed(Deed::Sound {
            // The game names its sounds as a mission names its things, and the check has found this one in its data.
            name: Name::new(&line.one::<String>("name")).expect("a sound of the game is named by a word"),
            at: line.one("at"),
        }),
        StepKind::SoundOff => Step::Deed(Deed::SoundOff {
            name: Name::new(&line.one::<String>("name")).expect("a sound of the game is named by a word"),
            at: line.one("at"),
        }),
        StepKind::Switch => Step::Switch {
            effect: line.one("t"),
            to: line.one("state"),
        },
        StepKind::Music => Step::Deed(Deed::Music {
            // The game names its tracks as a mission names its things, as with its sounds.
            track: Name::new(&line.one::<String>("t")).expect("a track of the game is named by a word"),
            fade: line.at_most_one("fade"),
        }),
        StepKind::Light => Step::Deed(Deed::Light {
            to: line.one("n"),
            fade: line.at_most_one("fade"),
        }),
        StepKind::MusicOff => Step::Deed(Deed::MusicOff {
            fade: line.at_most_one("fade"),
        }),
        StepKind::NightVision => Step::Deed(night_vision(reader, line)?),
        StepKind::Wear => Step::Deed(wear(reader, line)?),
        StepKind::Encounter => Step::Encounter(line.one("id")),
        StepKind::Checkpoint => Step::Checkpoint {
            name: line.one("id"),
            group: line.one("at"),
        },
        StepKind::Release => Step::Deed(Deed::Release(reader.one(line, "w"))),
        StepKind::Relation => {
            let sides: [Name; 2] = [line.one("a"), line.one("b")];
            if sides[0] == sides[1] {
                reader.fault(Fault::new(line.node.line, Unfit::RelationToItself));
            }
            Step::Relation { sides, to: line.one("kind") }
        }
        StepKind::Treat => Step::Treat {
            who: line.one("c"),
            treats: Treats {
                unnoticed: line.at_most_one("unnoticed"),
                chosen_last: line.at_most_one("chosen-last"),
            },
        },
        StepKind::Open => Step::Deed(door(reader, line, DoorWord::Open)),
        StepKind::Shut => Step::Deed(door(reader, line, DoorWord::Shut)),
        StepKind::Lock => Step::Deed(door(reader, line, DoorWord::Lock)),
        StepKind::Unlock => Step::Deed(door(reader, line, DoorWord::Unlock)),
        StepKind::Dismiss => Step::Deed(Deed::Dismiss(line.one("g"))),
        StepKind::Spring => Step::Deed(Deed::Spring(line.one("a"))),
        StepKind::Alarm => Step::Deed(Deed::Alarm(line.one("s"))),
        StepKind::Wave => Step::Deed(wave(reader, line)?),
        StepKind::Pressure => Step::Deed(pressure(reader, line)?),
        // Read with the "if" before them, in [`steps`].
        StepKind::If | StepKind::Else => return None,
        StepKind::Do => Step::Sequence(steps(reader, line.block())),
        StepKind::Wait => Step::Wait(line.one("s")),
        StepKind::Play => Step::Play(line.one("s")),
        StepKind::Show => Step::Show(line.one("c")),
        StepKind::Go => Step::Go {
            who: line.one("c"),
            to: line.one("to"),
            pace: line.at_most_one("pace"),
            timeout: line.one("timeout"),
            on_timeout: line.block().at_most_once("on-timeout").map_or_else(Vec::new, |other| steps(reader, other.block())),
        },
        StepKind::Ask => Step::Ask(Box::new(ask(reader, line))),
        StepKind::Ready => Step::Ready(Box::new(ready(reader, line))),
        StepKind::Pair => return pair(reader, line),
        StepKind::Kill
        | StepKind::Until
        | StepKind::Together
        | StepKind::OnTimeout => {
            reader.not_yet(line);
            return None;
        }
    })
}

fn pair(reader: &mut Reader, line: Given) -> Option<Step> {
    let partners = partners(reader, line);
    // All of the line is read before the two are judged: a fault in them leaves none of it unread.
    let (motion, thing, within) = (line.at_most_one("motion"), line.at_most_one("thing"), line.one("timeout"));
    Some(Step::Deed(Deed::Pair(Pairing { partners: partners?, motion, thing, within })))
}

/// The squad's goggles given or taken, or one man's own put on him or pushed up on his brow. They can be put on only
/// as they are given, and a named man's only so: he has nothing to carry them by and no key.
fn night_vision(reader: &mut Reader, line: Given) -> Option<Deed> {
    let put_on = line.at_most_one::<bool>("put-on");
    let man: Option<Name> = reader.at_most_one(line, "who");
    let unfit = match (line.one::<OnOff>("state"), man) {
        (OnOff::On, Some(man)) if put_on == Some(true) => return Some(Deed::Goggles { man, up: false }),
        (OnOff::Off, Some(man)) if put_on.is_none() => return Some(Deed::Goggles { man, up: true }),
        (_, Some(_)) => Unfit::GogglesNotPutOn,
        (OnOff::On, None) => return Some(Deed::NightVision(Goggled::Given { put_on: put_on.unwrap_or(false) })),
        (OnOff::Off, None) if put_on.is_none() => return Some(Deed::NightVision(Goggled::Taken)),
        (OnOff::Off, None) => Unfit::PutOnOfNothing,
    };
    reader.fault(Fault::new(line.node.line, unfit));
    None
}

/// A thing put on a man's back or taken off it.
fn wear(reader: &mut Reader, line: Given) -> Option<Deed> {
    let man: Name = reader.one(line, "who");
    let thing = line.at_most_one::<WornThing>("thing");
    let unfit = match (line.one::<OnOff>("state"), thing) {
        (OnOff::On, Some(thing)) => return Some(Deed::Wear { man, thing: Some(thing) }),
        (OnOff::Off, None) => return Some(Deed::Wear { man, thing: None }),
        (OnOff::On, None) => Unfit::WornUnnamed,
        (OnOff::Off, Some(_)) => Unfit::ThingTakenOff,
    };
    reader.fault(Fault::new(line.node.line, unfit));
    None
}

/// Two characters of the cast, or one of them and "humans": whichever player presses the use key.
fn partners(reader: &mut Reader, line: Given) -> Option<Partners> {
    let named: [Who; 2] = [reader.one(line, "a"), reader.one(line, "b")];
    let unfit = match named {
        [Who::Character(one), Who::Character(other)] if one != other => return Some(Partners::Men([one, other])),
        [Who::Character(man), Who::Humans] => return Some(Partners::Player { man, player: PlayersPart::Takes }),
        [Who::Humans, Who::Character(man)] => return Some(Partners::Player { man, player: PlayersPart::Gives }),
        [Who::Character(_), Who::Character(_)] => Unfit::PairWithOneself,
        [Who::Humans, Who::Humans] => Unfit::PairOfPlayers,
        _ => Unfit::PairOfCompany,
    };
    reader.fault(Fault::new(line.node.line, unfit));
    None
}

/// A door, and for "open" and "shut" the man who does it with his motion, if the step names one.
fn door(reader: &mut Reader, line: Given, word: DoorWord) -> Deed {
    let who = match word {
        DoorWord::Open | DoorWord::Shut | DoorWord::ShutAtOnce => reader.at_most_one(line, "who"),
        DoorWord::Lock | DoorWord::Unlock => None,
    };
    Deed::Door { door: line.one("d"), word, who }
}

/// Seconds that a wave waits for an entry of its own before it takes any that nobody sees.
const ENTRY_WAIT: f64 = 20.0;

/// Seconds that a wave waits for bodies before it comes with those it has.
const WAIT_AT_MOST: f64 = 30.0;

fn wave(reader: &mut Reader, line: Given) -> Option<Deed> {
    let timing = match line.at_most_one::<WaveTiming>("timing") {
        Some(WaveTiming::Now) => Timing::Now,
        Some(WaveTiming::Paced) | None => Timing::Paced,
    };
    reader.not_yet_values(line, &["times", "every"]);
    let order = match line.block().at_most_once("order") {
        Some(own) => Some(order(reader, own)?),
        None => None,
    };
    Some(Deed::Wave {
        // `Mission::number_waves` gives it its number.
        wave: 0,
        group: reader.one(line, "g"),
        from: line.one("from"),
        after: line.at_most_one("after"),
        entry_wait: line
            .at_most_one("entry-wait")
            .unwrap_or(Seconds(ENTRY_WAIT)),
        wait_at_most: line
            .at_most_one("wait-at-most")
            .unwrap_or(Seconds(WAIT_AT_MOST)),
        timing,
        order,
        count: line.one("count"),
        per_player: line.at_most_one("per-player"),
    })
}

/// A pressure is a wave whose men come one by one, so it is compiled as one, of as many men as come at most.
fn pressure(reader: &mut Reader, line: Given) -> Option<Deed> {
    let order = match line.block().at_most_once("order") {
        Some(own) => Some(order(reader, own)?),
        None => None,
    };
    let holds: Written = line.one("while");
    let pressure = Pressure {
        name: line.one("id"),
        keep: line.one("keep"),
        per_player: line.at_most_one("per-player"),
        holds: reader.condition(&holds),
        every: line.at_most_one("every"),
    };
    Some(Deed::Wave {
        // `Mission::number_waves` gives it its number.
        wave: 0,
        group: reader.one(line, "g"),
        from: line.one("from"),
        after: None,
        entry_wait: Seconds(ENTRY_WAIT),
        wait_at_most: Seconds(WAIT_AT_MOST),
        timing: Timing::Pressure(pressure),
        order,
        count: line.one("at-most"),
        per_player: None,
    })
}

fn ready(reader: &mut Reader, line: Given) -> Ready {
    let rows = line.block().all("row");
    Ready {
        title: line.one("t"),
        countdown: line.one("countdown"),
        rows: rows.filter_map(|line| talk::row(reader, line)).collect(),
    }
}

fn ask(reader: &mut Reader, line: Given) -> Ask {
    let answers = line.block().all("answer").map(|answer| Offered {
        name: answer.one("id"),
        answer: Answer {
            label: answer.one("label"),
            steps: steps(reader, answer.block()),
        },
    });
    let answers = answers.collect();
    Ask {
        question: line.one("id"),
        speaker: reader.one(line, "a"),
        text: line.one("t"),
        is_voted: line.one("vote"),
        near: line.at_most_one("near"),
        no_result: line.one("no-result"),
        answers,
    }
}

/// What a "say" line holds.
pub(crate) struct Said {
    pub speaker: Speaker,
    pub line: Text,
    /// The gesture that he makes as he says it.
    pub gesture: Option<Gesturing>,
    /// What is done while the line is read.
    pub shares: Vec<AtShare>,
    /// In a low voice.
    pub low: bool,
}

pub(crate) fn say(reader: &mut Reader, line: Given) -> Said {
    reader.not_yet_values(line, &["to"]);
    let gesture: Option<Name> = line.at_most_one("gesture");
    let at = reader.at_most_one(line, "at");
    if gesture.is_none() && at.is_some() {
        reader.fault(Fault::new(line.node.line, Unfit::PointsWithoutGesture));
    }
    let shares = line.block().all("at-share").map(|share| AtShare {
        percent: share.one("p"),
        steps: steps(reader, share.block()),
    });
    let shares = shares.collect();
    let speaker = match (reader.one(line, "a"), line.at_most_one::<Name>("as")) {
        (Speaker::Radio, Some(name)) => Speaker::Station(name),
        (speaker, named) => {
            if named.is_some() {
                reader.fault(Fault::new(line.node.line, Unfit::NameOffTheRadio));
            }
            speaker
        }
    };
    let low = line.flag("low");
    if low && !matches!(speaker, Speaker::Character(_)) {
        reader.fault(Fault::new(line.node.line, Unfit::LowOnRadio));
    }
    Said {
        low,
        speaker,
        line: line.one("t"),
        gesture: gesture.map(|gesture| Gesturing { gesture, at }),
        shares,
    }
}

/// What the blast of a line does: the rules have held it to both numbers or to "harmless".
fn blast_harm(line: Given) -> BlastHarm {
    let damage: Option<i64> = line.at_most_one("damage");
    // The lists hold it to what a damage can be.
    let damage = damage.and_then(|damage| u16::try_from(damage).ok());
    match (line.at_most_one("range"), damage) {
        (Some(range), Some(damage)) => BlastHarm::Hurts { range, damage },
        _ => BlastHarm::Harmless,
    }
}

/// Where a step sets a pin or takes it away. A pin does not follow whoever is nearest.
fn pinned(reader: &mut Reader, line: Given, refused: &str) -> Option<Spot> {
    match reader.one(line, "at") {
        Whereabouts::At(spot) => Some(spot),
        Whereabouts::NearestHuman => {
            let form = Unfit::NotYet(refused.to_owned());
            reader.fault(Fault::new(line.node.line, form));
            None
        }
    }
}

/// The one order in the block of a line.
fn order(reader: &mut Reader, line: Given) -> Option<Order> {
    order_among(reader, line, line.block().every().collect())
}

/// What the `line` orders by these lines of its block, which have to be one.
pub(crate) fn order_among(reader: &mut Reader, line: Given, orders: Vec<Given>) -> Option<Order> {
    let [order] = orders.as_slice() else {
        let orders = Unfit::Orders(orders.len());
        reader.fault(Fault::new(line.node.line, orders));
        return None;
    };
    let Some(kind) = OrderKind::of(order.word()) else {
        reader.not_yet(*order);
        return None;
    };
    Some(match kind {
        OrderKind::Stay => Order::Stay { at: order.one("at"), pose: order.at_most_one("pose") },
        OrderKind::Follow => {
            reader.not_yet_values(*order, &["place", "enemies"]);
            Order::Follow {
                who: reader.one(*order, "w"),
                listens: order.at_most_one("listens").unwrap_or(true),
            }
        }
        OrderKind::Walk => walk(reader, *order),
        OrderKind::Hold => Order::Hold(order.one("area")),
        OrderKind::Attack => attack(reader, *order)?,
        OrderKind::Man => Order::Man(order.one("site")),
        OrderKind::Ambush => Order::Ambush(order.one("a")),
        OrderKind::CallHelp => Order::CallHelp {
            at: order.one("at"),
            seconds: order.one("seconds"),
        },
        OrderKind::Carry => carry(reader, *order),
        OrderKind::Wreck => Order::Wreck { target: order.one("target"), seconds: order.at_most_one("seconds") },
        OrderKind::Hunt => Order::Hunt(order.one("carrier-of")),
        OrderKind::LookForMissing => {
            reader.not_yet(*order);
            return None;
        }
    })
}

/// The steps of a player can be lost, and nobody can walk everywhere a player did: so he needs a way besides, and only then.
fn carry(reader: &mut Reader, order: Given) -> Order {
    let trail = match (order.at_most_one("trail"), order.at_most_one("fallback")) {
        (Some(area), Some(fallback)) => Some(Trail { area, fallback }),
        (None, None) => None,
        (Some(_), None) | (None, Some(_)) => {
            reader.fault(Fault::new(order.node.line, Unfit::HalfTrail));
            None
        }
    };
    let to = match (order.at_most_one("to"), order.at_most_one("put-down")) {
        (Some(point), None) => Some(CarryTo::Deliver(point)),
        (None, Some(point)) => Some(CarryTo::PutDown(point)),
        (None, None) => None,
        (Some(_), Some(_)) => {
            reader.fault(Fault::new(order.node.line, Unfit::TwoEnds));
            None
        }
    };
    Order::Carry {
        thing: order.one("thing"),
        to,
        trail,
    }
}

/// None: it names neither an area nor somebody.
fn attack(reader: &mut Reader, order: Given) -> Option<Order> {
    let area = order.at_most_one("area");
    match reader.at_most_one(order, "target") {
        Some(target) => Some(Order::AttackThem { target, area }),
        None => {
            if area.is_none() {
                reader.fault(Fault::new(order.node.line, Unfit::AttackOfNothing));
            }
            area.map(Order::Attack)
        }
    }
}

/// The words about those whom he takes with him say nothing when he takes nobody.
fn walk(reader: &mut Reader, order: Given) -> Order {
    let led = match reader.at_most_one(order, "with") {
        Some(who) => Some(Led {
            who,
            wait_beyond: order.at_most_one("wait-beyond"),
            how: order.at_most_one("how"),
            enemies: order.at_most_one("enemies"),
            listens: order.at_most_one("listens").unwrap_or(true),
        }),
        None => {
            let of_company = ["wait-beyond", "how", "enemies", "listens"].into_iter();
            for word in of_company.filter(|word| order.has(word)) {
                reader.fault(Fault::new(order.node.line, Unfit::NobodyLed(word)));
            }
            None
        }
    };
    Order::Walk {
        route: order.one("route"),
        led,
    }
}
