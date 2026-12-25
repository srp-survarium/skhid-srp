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
        } = self;
        each(NameKind::Group, group);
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
