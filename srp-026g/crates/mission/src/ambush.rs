//! Ambushes: men who lie in wait at posts, until something springs them.

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind};
use crate::{Metres, Mission, Name, Seconds};

/// Its group gets the order to lie in wait. Each man goes to a post, crouches, faces the way the author names and does
/// nothing until the ambush is sprung: by what `spring` says, by a step of the story, and always when one of them is
/// noticed or hurt, or a foe comes too near.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ambush {
    pub group: Name,
    /// One at least, as the author orders them: the men take them in this order.
    pub posts: Vec<Post>,
    /// The area they wait to see their foes in.
    pub kill: Name,
    pub spring: Spring,
    /// None: once it is sprung they attack to the end.
    pub withdraw: Option<Withdrawal>,
    /// The remarks that warn of it, so that it is fair; one at least. Such a remark is always said.
    pub tells: Vec<Name>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Post {
    pub at: Name,
    pub face: Name,
    /// Its man closes the way back once it is sprung.
    pub rear: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spring {
    /// It is sprung when whoever carries this thing is in the killing area.
    pub carrier_of: Option<Name>,
    /// It is sprung when a foe stands this close to one of the men.
    pub near: Metres,
}

/// After so long, or after so many of them are dead, whichever comes first, those who are left fall back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Withdrawal {
    pub to: Name,
    /// Since it was sprung.
    pub after: Option<Seconds>,
    pub dead: Option<i64>,
}

impl Mission {
    /// Whether this remark warns of an ambush.
    pub fn is_tell(&self, remark: &Name) -> bool {
        self.ambushes.values().any(|ambush| ambush.tells.contains(remark))
    }
}

impl Asks for Ambush {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Ambush {
            group,
            posts,
            kill,
            spring,
            withdraw,
            tells,
        } = self;
        each(NameKind::Group, group);
        for Post { at, face, rear: _ } in posts {
            each(NameKind::Point, at);
            each(NameKind::Point, face);
        }
        each(NameKind::Area, kill);
        let Spring { carrier_of, near: _ } = spring;
        if let Some(thing) = carrier_of {
            each(NameKind::Thing, thing);
        }
        if let Some(Withdrawal { to, .. }) = withdraw {
            each(NameKind::Point, to);
        }
        for remark in tells {
            each(NameKind::Remark, remark);
        }
    }
}
