//! What a story remembers.

use std::collections::BTreeMap;

use mission::Name;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub stage: Name,
    pub facts: BTreeMap<Name, i64>,
    pub tasks: BTreeMap<Name, Task>,
}

/// How far the players are with an objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// The players do not know of it.
    Hidden,
    Open,
    Done,
    Failed,
}
