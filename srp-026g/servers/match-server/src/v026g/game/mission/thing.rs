//! The thing of a mission that is carried, as its match commands it and reads it from the worlds.
//!
//! The server says where it is to be (`mission_rule::ThingTo`); the game holds it and lets it fall. So the match remembers
//! its last command, and takes from the newest trusted world whether that has come about.

use mapdata::Vec3;
use mission::Drawn;
use mission::Name;
use mission::story::CarryTo;
use mission::motions::{PUT_HIGH_ACT, PUT_LOW_ACT, TAKE_HIGH_ACT, TAKE_LOW_ACT};
use mission::map::Position;
use mission_rule::{Command, Moved, Place, PointRow, State, ThingTo};

use crate::v026g::bots::{Carry, CarryTask, CarryWay, HandMove};
use mission_run::carried::ThingAt;
use crate::v026g::missions::{MenInPlaces, hand_move, row_at};
use mission_run::watch::{Handled, Handling};

/// Where it lies no further from where it lay, it lies there still, metres.
const SAME_PLACE_M: f64 = 0.5;

fn vec3(at: Position) -> Vec3 {
    Vec3::new(at.x as f32, at.y as f32, at.z as f32)
}

/// Where an order has a man take the thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Destination {
    pub(super) row: PointRow,
    pub(super) at: Position,
    /// It is set there to be taken up again, and not put down for good.
    pub(super) keeps: bool,
}

impl Destination {
    pub(super) fn of(mission: &Drawn, to: &CarryTo) -> Option<Destination> {
        let point = to.point();
        Some(Destination {
            row: row_at(mission, point)?,
            at: mission.map.points[point].position,
            keeps: matches!(to, CarryTo::PutDown(_)),
        })
    }
}

/// What a checkpoint keeps of the thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct KeptThing {
    is: ThingAt,
    /// Where it is laid at a restart: the row the rule knows, and the place of it on the map.
    lies: (PointRow, Position),
    /// Who had it in his hands.
    holder: Option<Holder>,
}

/// Whoever had the thing: a player by his place, or one of the mission's people, who may come back in another place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holder {
    Player(usize),
    Man(usize),
}

pub(super) struct CarriedThing {
    name: Name,
    /// Where it lies as the match begins.
    starts: (PointRow, Position),
    /// The last command about it. None: it has not been laid out.
    moved: Option<Moved>,
    /// Where it is, by that command and the newest trusted world.
    is: ThingAt,
    /// How long it takes to take it up, and to put it down, seconds.
    takes_s: f32,
    /// How a man moves as he takes it, at a low place and at a high one, and as he puts it down.
    takes: [Option<HandMove>; 2],
    puts: [Option<HandMove>; 2],
    /// Where a player who carries it puts it down for good.
    delivery: Option<(PointRow, Position)>,
    /// Whoever carries it may strike with it.
    strikes: bool,
    /// It has left the hands that the last command gave it into.
    has_fallen: bool,
    /// Somebody has had it in his hands.
    has_been_held: bool,
    /// Who was to have it and where it was when whoever carries was last told of it.
    told_of: (Option<usize>, ThingAt),
}

impl CarriedThing {
    /// The mission's, if it has one: the checker lets a mission have no more, drawn to one point of its map.
    pub(super) fn of(mission: &Drawn) -> Option<CarriedThing> {
        let (name, carried) = mission.carried.iter().next()?;
        let at = carried.at.first()?;
        let row = row_at(mission, at)?;
        let moves = |acts: [&str; 2]| acts.map(|act| hand_move(&mission.shared.motions, act));
        Some(CarriedThing {
            takes: moves([TAKE_LOW_ACT, TAKE_HIGH_ACT]),
            puts: moves([PUT_LOW_ACT, PUT_HIGH_ACT]),
            name: name.clone(),
            starts: (row, mission.map.points[at].position),
            moved: None,
            is: ThingAt::Nowhere,
            takes_s: carried.seconds.duration().as_secs_f32(),
            delivery: carried.deliver.as_ref().and_then(|at| Some((row_at(mission, at)?, mission.map.points[at].position))),
            strikes: carried.strike,
            has_fallen: false,
            has_been_held: false,
            told_of: (None, ThingAt::Nowhere),
        })
    }

    /// As it is now. A thing that lies elsewhere than at a point of the mission, or is in somebody's hands, is laid where it
    /// begins: the rule lays it at the rows of the mission's points alone.
    pub(super) fn keep(&self, men: &MenInPlaces) -> KeptThing {
        // Put or set down, it lies at the point of the command that laid it there.
        let laid = match (self.is, self.moved) {
            (ThingAt::Delivered { at, .. } | ThingAt::SetDown(at), Some(Moved { to: ThingTo::Point(row), .. })) => Some((row, at)),
            _ => None,
        };
        let lies = laid.unwrap_or(self.starts);
        let holder = self.holder().map(|place| men.man_at(place).map_or(Holder::Player(place), Holder::Man));
        let is = match self.is {
            ThingAt::Delivered { .. } => self.is,
            ThingAt::SetDown(_) if laid.is_some() => self.is,
            ThingAt::SetDown(_) | ThingAt::Nowhere | ThingAt::Ground(_) | ThingAt::Hands(_) => ThingAt::Ground(lies.1),
        };
        KeptThing { is, lies, holder }
    }

    /// Lays it as the checkpoint kept it, and gives the command that does so in the games, which have nothing of it any more.
    pub(super) fn put_back(&mut self, kept: KeptThing) -> Command {
        (self.is, self.has_fallen) = (kept.is, false);
        self.has_been_held = kept.holder.is_some();
        self.told_of = (None, ThingAt::Nowhere);
        self.command(ThingTo::Point(kept.lies.0))
    }

    /// The command that gives it back to whoever had it at the checkpoint; none if nobody did, or he is not there.
    pub(super) fn give_back(&mut self, kept: KeptThing, men: &MenInPlaces) -> Option<Command> {
        match kept.holder? {
            Holder::Player(place) => self.take_up(place),
            Holder::Man(man) => self.take_up(men.place_of(man)?),
        }
    }

    /// The command that lays it where the mission has it begin; none once it has been given.
    pub(super) fn lay_out(&mut self) -> Option<Command> {
        let (row, at) = self.starts;
        let command = self
            .moved
            .is_none()
            .then(|| self.command(ThingTo::Point(row)))?;
        self.is = ThingAt::Ground(at);
        Some(command)
    }

    /// Takes what a trusted world shows of it: the rule's word on who has it, and where it lies if nobody does.
    pub(super) fn seen(&mut self, rule: &State, lies: Option<Position>) {
        let is_over = matches!(self.is, ThingAt::Delivered { .. });
        if is_over
            || matches!(
                self.moved,
                None | Some(Moved {
                    to: ThingTo::Nowhere,
                    ..
                })
            )
        {
            return;
        }
        // A world that has not had the command to set it down yet still shows it in his hands.
        if let (ThingAt::SetDown(_), Some(Moved { to: ThingTo::Point(row), .. })) = (self.is, self.moved)
            && rule.thing_lies() != Some(row)
        {
            return;
        }
        self.has_fallen = rule.thing_fell();
        let holder = rule
            .carrier()
            .filter(|_| rule.thing_taken())
            .map(|place| usize::from(place.get()));
        self.has_been_held |= holder.is_some();
        // It rocks a little where it lies: that is no other place to go to.
        let has_moved = |to: Position| {
            self.is
                .lies()
                .is_none_or(|from| from.distance(to) > SAME_PLACE_M)
        };
        if let Some(is) = holder
            .map(ThingAt::Hands)
            .or(lies.filter(|&at| has_moved(at)).map(ThingAt::Ground))
        {
            self.is = is;
        }
    }

    /// For the tests whose games run no rule: whoever the last command gives it to has it, as their world would show.
    #[cfg(test)]
    pub(super) fn games_take_it(&mut self) {
        if let (ThingAt::Ground(_) | ThingAt::SetDown(_), Some(Moved { to: ThingTo::Hands { place, .. }, .. })) = (self.is, self.moved) {
            self.is = ThingAt::Hands(usize::from(place.get()));
        }
    }

    /// Who has it in both hands, or is just being given it.
    pub(super) fn holder(&self) -> Option<usize> {
        match (self.is, self.moved) {
            (ThingAt::Delivered { .. }, _) => None,
            (
                _,
                Some(Moved {
                    to: ThingTo::Hands { place, .. },
                    ..
                }),
            ) if !self.has_fallen => Some(usize::from(place.get())),
            _ => None,
        }
    }

    /// Where it is, `held` giving where a man stands who has it. None: it is not laid yet.
    pub(super) fn is_at(&self, held: impl FnOnce(usize) -> Option<Vec3>) -> Option<Vec3> {
        match self.is {
            ThingAt::Nowhere => None,
            ThingAt::Ground(at) | ThingAt::SetDown(at) | ThingAt::Delivered { at, .. } => Some(vec3(at)),
            ThingAt::Hands(place) => held(place),
        }
    }

    /// Where a player who carries it puts it down for good. None: the mission names no place for that.
    pub(super) fn delivery(&self) -> Option<Vec3> {
        self.delivery.map(|(_, at)| vec3(at))
    }

    /// Where it lies to be taken up, if it does.
    pub(super) fn lies(&self) -> Option<Vec3> {
        self.is.to_take().map(vec3)
    }

    /// What the man at `place` is to do with it, whose order has him take it `to` a point, and at first by the `way` there.
    /// The way is asked for only while it lies where nobody has had it yet. None: there is nothing to go to yet.
    pub(super) fn carry(&self, place: usize, to: Option<Destination>, way: impl FnOnce() -> CarryWay) -> Option<Carry> {
        let task = match self.is {
            ThingAt::Nowhere => return None,
            // He has set it where his order had him: that is done.
            ThingAt::SetDown(at) if to.is_some_and(|to| to.keeps && to.at == at) => CarryTask::Stays,
            ThingAt::Ground(at) | ThingAt::SetDown(at) => CarryTask::Take {
                way: if self.has_been_held { CarryWay::Route(Vec::new()) } else { way() },
                at: vec3(at),
            },
            ThingAt::Hands(by) if by == place && !self.has_fallen => {
                to.map_or(CarryTask::Stays, |to| CarryTask::Bring { to: vec3(to.at) })
            }
            ThingAt::Hands(_) | ThingAt::Delivered { .. } => CarryTask::Stays,
        };
        let [low, high] = if matches!(task, CarryTask::Bring { .. }) { self.puts } else { self.takes };
        Some(Carry {
            task,
            takes_s: self.takes_s,
            low,
            high,
        })
    }

    /// The man at `place` has been at it for as long as it takes, where he is to be: he is given it, or he has put it down
    /// where his order had him.
    pub(super) fn done_by(&mut self, place: usize, to: Option<Destination>) -> Option<Command> {
        match self.is {
            ThingAt::Ground(_) | ThingAt::SetDown(_) => self.take_up(place),
            ThingAt::Hands(_) => {
                let to = to?;
                if to.keeps { self.set_down(place, to) } else { self.put_down(place, (to.row, to.at)) }
            }
            ThingAt::Nowhere | ThingAt::Delivered { .. } => None,
        }
    }

    /// What a player has done with it by the use key.
    pub(super) fn handled(&mut self, handled: &Handled) -> Option<Command> {
        match handled.handling {
            Handling::TakeUp => self.take_up(handled.by),
            Handling::PutDown => self.put_down(handled.by, self.delivery?),
        }
    }

    /// The man at `place` is given it, if it lies and nobody else is being given it.
    fn take_up(&mut self, place: usize) -> Option<Command> {
        if self.is.to_take().is_none() || self.holder().is_some() {
            return None;
        }
        let hands = ThingTo::Hands {
            place: Place::of_index(place)?,
            strikes: self.strikes,
        };
        self.has_fallen = false;
        Some(self.command(hands))
    }

    /// The man at `place` puts it down at this point for good, if it is in his hands.
    fn put_down(&mut self, place: usize, (row, at): (PointRow, Position)) -> Option<Command> {
        if self.is != ThingAt::Hands(place) || self.has_fallen {
            return None;
        }
        self.is = ThingAt::Delivered { at, by: place };
        Some(self.command(ThingTo::Point(row)))
    }

    /// The man at `place` sets it at this point, if it is in his hands.
    fn set_down(&mut self, place: usize, to: Destination) -> Option<Command> {
        if self.is != ThingAt::Hands(place) || self.has_fallen {
            return None;
        }
        self.is = ThingAt::SetDown(to.at);
        Some(self.command(ThingTo::Point(to.row)))
    }

    /// Whether whoever carries has to be told of it anew, since this was last asked.
    pub(super) fn has_news(&mut self) -> bool {
        let now = (self.holder(), self.is);
        std::mem::replace(&mut self.told_of, now) != now
    }

    /// Its name and where it is, as the story is told.
    pub(super) fn told(&self) -> (Name, ThingAt) {
        (self.name.clone(), self.is)
    }

    /// A command that the games take for a new one: a late copy of the one before must change nothing, so they take turns.
    fn command(&mut self, to: ThingTo) -> Command {
        let turn = self.moved.is_some_and(|moved| !moved.turn);
        let moved = Moved { to, turn };
        self.moved = Some(moved);
        Command::Thing(moved)
    }
}

#[cfg(test)]
mod tests;
