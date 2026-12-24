//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`bodies`]: when and where its people come into the match;
//! - [`cast`]: where each of a mission's people is when it begins;
//! - [`posts`]: who holds which post of a site.

mod bodies;
mod cast;
mod folder;
mod posts;
mod tables;

pub use folder::{Missions, Refused};

/// A compiled mission as the tool writes it, of people and places that no real one has.
#[cfg(test)]
fn kept_mission() -> mission::Mission {
    let text = include_str!("../../../../../crates/mission-content/src/compile/first.json");
    mission::Mission::load(text).expect("the kept mission loads")
}
