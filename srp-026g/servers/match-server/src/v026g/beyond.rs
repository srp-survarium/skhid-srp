//! What a match is beyond its mode, made once, when the match is made ([`super::registry`]). Every question of it is
//! a match on this one value.

use std::sync::Arc;

use ::mission::Drawn;
use mission_rule::Tables;
use srp_validate::world::WorldBeyond;
use survarium::v026g::maps::MapMode;
use survarium::v026g::match_msgs::static_info::OptionsBeyond;
use survarium::v026g::shooting_range::Stations;

use super::missions::{BotNumbers, MenInPlaces};

/// What a match is beyond its mode, with what the server needs to be that.
#[derive(Clone)]
pub(crate) enum Beyond {
    /// A match of its mode and nothing else.
    Plain,
    /// A shooting range: the stations its targets play (the map's, checked when the match is made).
    Range(&'static Stations),
    /// A mission: what was drawn for this match, which of its people has which place as it begins, the tables its games are
    /// given, and what the bots go by of its people. Who has which place now is the match's own (`game::mission::People`).
    Mission { drawn: Arc<Drawn>, men_at_start: MenInPlaces, tables: Arc<Tables>, numbers: BotNumbers },
}

impl Beyond {
    /// The mission the match plays, when it plays one.
    pub(crate) fn mission(&self) -> Option<&Arc<Drawn>> {
        match self {
            Self::Mission { drawn, .. } => Some(drawn),
            Self::Plain | Self::Range(_) => None,
        }
    }

    /// What the options of the match on `map` say it is: a mission with its tables. Of any other match the map says
    /// it: a range's map has the weapon desk.
    pub(crate) fn options(&self, map: &MapMode) -> OptionsBeyond {
        match self {
            Self::Mission { tables, .. } => OptionsBeyond::Mission(Arc::clone(tables)),
            Self::Plain | Self::Range(_) => map.beyond_mode(),
        }
    }

    /// What its worlds are read and checked with: what [`Self::options`] says, by the same word of the map.
    pub(crate) fn world(&self, map: &MapMode) -> WorldBeyond<'_> {
        match self {
            Self::Mission { tables, .. } => WorldBeyond::Mission(tables),
            Self::Plain | Self::Range(_) => match map.beyond_mode() {
                OptionsBeyond::Range => WorldBeyond::Range,
                // The map alone never says a mission.
                OptionsBeyond::Plain | OptionsBeyond::Mission(_) => WorldBeyond::Plain,
            },
        }
    }
}
