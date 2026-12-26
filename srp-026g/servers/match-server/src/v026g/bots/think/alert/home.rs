//! A group that stays home: the rule is the crate's (`camp_tactics::home`); here its men are told of the ground.

use std::sync::Arc;

use camp_tactics::home::{Home, Out};
use mapdata::Vec3;

use super::super::super::alert::Ground;
use super::giving_ground::spot;

/// The home of a group.
#[derive(Debug)]
pub(crate) struct Stays {
    home: Home,
    /// The ground that is home.
    core: Arc<Ground>,
    /// The ground out to which a sortie goes.
    sortie: Arc<Ground>,
}

impl Stays {
    /// `height`: of the camp's middle.
    pub(crate) fn new(home: Home, height: f32) -> Self {
        let middle = Vec3::new(home.middle.x, height, home.middle.z);
        let ground = |out| Arc::new(Ground::round(middle, home.out_to_m(out)));
        Self { home, core: ground(Out::Stays), sortie: ground(Out::Sortie) }
    }
}

/// A group's home as one of its men has it.
#[derive(Clone, Debug)]
pub(super) struct AtHome {
    pub(super) stays: Arc<Stays>,
    /// The group has a fight of its own.
    pub(super) is_fighting: bool,
}

impl AtHome {
    pub(super) fn core(&self) -> &Arc<Ground> {
        &self.stays.core
    }

    pub(super) fn ground(&self, out: Out) -> &Ground {
        match out {
            Out::Stays => &self.stays.core,
            Out::Sortie => &self.stays.sortie,
        }
    }

    pub(super) fn has(&self, at: Vec3, out: Out) -> bool {
        self.stays.home.has(spot(at), out)
    }

    /// `at`, or as far that way as a sortie goes.
    pub(super) fn toward(&self, at: Vec3) -> Vec3 {
        let drawn = self.stays.home.toward(spot(at), Out::Sortie);
        Vec3::new(drawn.x, at.y, drawn.z)
    }
}
