//! A scene in the world: men of the match walk, talk and act in it while the players go on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind};
use crate::story::Step;
use crate::talk::{Away, Fight};
use crate::words::{Audience, OnDead};
use crate::Name;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Whom its lines reach.
    pub heard: Audience,
    /// The parts that whoever holds a post plays: the post of each part's name. The part's name stands in the steps as a
    /// character's does.
    pub roles: BTreeMap<Name, Name>,
    /// The characters who play in it.
    pub actors: Vec<Name>,
    pub on_fight: Option<Fight>,
    pub on_away: Option<Away>,
    pub on_dead: Option<Dead>,
    /// What a scene that is cut leaves in order.
    pub cleanup: Vec<Step>,
    pub steps: Vec<Step>,
}

/// What the death of one who plays in a scene does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dead {
    pub does: Option<OnDead>,
    pub goto: Option<Name>,
}

impl Asks for Scene {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Scene {
            heard: _,
            roles,
            actors,
            on_fight,
            on_away,
            on_dead,
            cleanup,
            steps,
        } = self;
        for post in roles.values_mut() {
            each(NameKind::Post, post);
        }
        for actor in actors {
            each(NameKind::Character, actor);
        }
        on_fight.asks(each);
        on_away.asks(each);
        if let Some(goto) = on_dead.as_mut().and_then(|dead| dead.goto.as_mut()) {
            each(NameKind::Stage, goto);
        }
        cleanup.asks(each);
        steps.asks(each);
    }
}
