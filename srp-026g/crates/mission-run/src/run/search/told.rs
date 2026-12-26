//! The moves of the search in words, for the one who wrote the mission.

use std::fmt;

use mission::story::{Happening, Regard};
use mission::words::HumanEvent;
use mission::{Played, Spot, Who};

use super::{Move, Pick};

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Comes(what) => write!(f, "{}", Told(what)),
            Move::Calls(group) => write!(f, "'{group}' calls for help"),
            Move::Dies(name) => write!(f, "'{name}' dies"),
            Move::RunsOut(clock) => write!(f, "the clock '{clock}' runs out"),
            Move::Passes => f.write_str("time passes"),
            Move::StandsStill(apart) => write!(f, "nothing moves for {} s", apart.as_secs_f64()),
            Move::Picks { talk, pick } => match pick {
                Pick::Asks(question) => write!(f, "in the talk '{talk}' they ask '{question}'"),
                Pick::Starts(job) => write!(f, "in the talk '{talk}' they start '{job}'"),
                Pick::Leaves => write!(f, "they leave the talk '{talk}'"),
                Pick::Cut => write!(f, "the talk '{talk}' is cut"),
            },
        }
    }
}

struct Told<'a>(&'a Happening);

impl fmt::Display for Told<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Happening::Enter { area, who: Who::Humans } => write!(f, "a player comes into '{area}'"),
            Happening::Enter { area, who } => write!(f, "{who:?} comes into '{area}'"),
            Happening::Shot(area) => write!(f, "a player fires in '{area}'"),
            Happening::Grenade(area) => write!(f, "a grenade goes off in '{area}'"),
            Happening::Look { at, how: Regard::Eyes { .. } } => write!(f, "a player looks at {}", Named(at)),
            Happening::Look { at, how: Regard::Sights { .. } } => write!(f, "a player aims at {}", Named(at)),
            Happening::Look { at, how: Regard::Harm } => write!(f, "a player hurts {}", Named(at)),
            Happening::Look { at, how: Regard::Line { from } } => {
                write!(f, "a player in '{from}' has a free line to {}", Named(at))
            }
            Happening::Opened { door, .. } => write!(f, "the door '{door}' is opened"),
            Happening::Use { spot, .. } => write!(f, "a player uses {}", Named(spot)),
            Happening::Seen(group) => write!(f, "'{group}' sees a player"),
            Happening::Done(Played::Talk(name) | Played::Scene(name) | Played::Cutscene(name)) => {
                write!(f, "'{name}' ends")
            }
            Happening::Damaged(target) => write!(f, "'{target}' is damaged"),
            Happening::Mended(target) => write!(f, "'{target}' is mended"),
            Happening::Destroyed(target) => write!(f, "'{target}' is destroyed"),
            Happening::Missing(group) => write!(f, "'{group}' misses a mate"),
            Happening::BodyFound(group) => write!(f, "'{group}' finds a body"),
            Happening::Killed(who) => write!(f, "{who:?} dies"),
            Happening::Tripped(trap) => write!(f, "the trap '{trap}' goes off"),
            Happening::Sprung(ambush) => write!(f, "the ambush '{ambush}' is sprung"),
            Happening::Spent(pressure) => write!(f, "the last man of '{pressure}' has come"),
            Happening::Shouted { group, by } => write!(f, "'{by}' hears '{group}' shout"),
            Happening::Taken { thing, .. } => write!(f, "'{thing}' is taken up"),
            Happening::Dropped(thing) => write!(f, "'{thing}' is dropped"),
            Happening::Delivered { thing, .. } => write!(f, "'{thing}' is delivered"),
            Happening::Found(thing) => write!(f, "'{thing}' is found"),
            Happening::Thrown(levers) => write!(f, "'{levers}' are thrown"),
            Happening::Loses(group) => write!(f, "'{group}' loses a man"),
            Happening::Does { who, what } => write!(f, "{who:?} does '{what:?}'"),
            Happening::Pulled { levers, .. } => write!(f, "'{levers}' are pulled"),
            Happening::Arrived { who, at } => write!(f, "'{who}' arrives at '{at}'"),
            Happening::Human(HumanEvent::Down) => f.write_str("a player goes down"),
            Happening::Human(HumanEvent::Helped) => f.write_str("a player is helped up"),
            Happening::Human(HumanEvent::Died) => f.write_str("a player dies"),
        }
    }
}

struct Named<'a>(&'a Spot);

impl fmt::Display for Named<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Spot::Point(name) | Spot::Character(name) | Spot::Crate(name) | Spot::Thing(name) | Spot::Door(name)) = self.0;
        write!(f, "'{name}'")
    }
}
