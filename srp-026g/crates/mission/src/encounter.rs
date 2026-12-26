//! What a group does, calm and in a fight, as a list of tasks.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind};
use crate::story::{Order, Step};
use crate::{Name, Seconds};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Encounter {
    pub group: Name,
    /// As they are filled: the first one takes its men before the next.
    pub tasks: Vec<Task>,
    pub broken: Option<Broken>,
    /// When and where the group gives ground; None: it never does.
    pub retreat: Option<Retreat>,
    /// When the group, having lost too many, leaves for good for where 'retreat' goes, and whom it takes back with it.
    pub order_back: Option<OrderBack>,
}

/// The order back of a small camp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrderBack {
    /// So many of its men it knows to be dead.
    pub after_dead: u32,
    /// The groups that go back with it: all of them where the radio tells them, else those who hear its men shout.
    pub calls: Vec<Name>,
    /// How long the man at the radio speaks.
    pub report: Seconds,
    /// What happens once the order is given.
    pub done: Vec<Step>,
    /// Only if it was given this way; None: either way.
    pub done_by: Option<OrderWay>,
}

/// How a camp's order back was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderWay {
    /// Its man reported, and all whom it calls are told.
    Radio,
    /// Nobody was told over the radio: only those who hear its men know, if anybody does.
    Shout,
}

/// A group that gets only killed where it stands goes to safer ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Retreat {
    pub to: Refuge,
    pub nerve: Nerve,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Refuge {
    Area(Name),
    /// Another camp, or the group's own.
    Site(Name),
}

/// How easily a group gives ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nerve {
    Quick,
    #[default]
    Steady,
    Stubborn,
}

/// An order for some of the group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub name: Name,
    /// So many at the most; None: all who are free.
    pub count: Option<i64>,
    /// It is open while this holds; None: always.
    pub only_while: Option<Condition>,
    pub order: Order,
    /// What happens once a man has finished the order, and only a call for help is ever finished. It happens once: the task
    /// is closed for the rest of the run then.
    pub done: Vec<Step>,
}

/// Each time this begins to hold, the group does not attack for so long. A death holds for good, and the group gets over it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Broken {
    pub when: Condition,
    pub lasts: Seconds,
}

impl Asks for Encounter {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Encounter {
            group,
            tasks,
            broken,
            retreat,
            order_back,
        } = self;
        each(NameKind::Group, group);
        if let Some(OrderBack { calls, after_dead: _, report: _, done, done_by: _ }) = order_back {
            calls.iter_mut().for_each(|called| each(NameKind::Group, called));
            done.asks(each);
        }
        if let Some(Retreat { to, nerve: _ }) = retreat {
            match to {
                Refuge::Area(area) => each(NameKind::Area, area),
                Refuge::Site(site) => each(NameKind::Site, site),
            }
        }
        tasks.asks(each);
        broken.asks(each);
    }
}

impl Asks for Task {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Task {
            name: _,
            count: _,
            only_while,
            order,
            done,
        } = self;
        only_while.asks(each);
        order.asks(each);
        done.asks(each);
    }
}

impl Asks for Broken {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Broken { when, lasts: _ } = self;
        when.asks(each);
    }
}
