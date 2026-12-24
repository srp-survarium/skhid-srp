//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`cast`]: where each of a mission's people is when it begins;
//! - [`posts`]: who holds which post of a site.

mod cast;
mod folder;
mod posts;
mod tables;

use mission::Mission;
use mission_rule::Life;

pub use folder::{Missions, OnMap, Refused};

/// The life with which each of the mission's people begins, in the order of its match's bodies. None: he has no body yet.
pub fn first_lives(mission: &Mission) -> Vec<Option<Life>> {
    let points = cast::first_points(mission).into_iter();
    points
        .map(|point| Some(tables::life_at(&mission.map, point?)))
        .collect()
}
