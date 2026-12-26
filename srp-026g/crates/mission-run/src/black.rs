//! A black that holds the players, and what has to come out of it: a restart's, and the one into which a short scene
//! takes its player actors. A scene's picture takes its place; one that never arrives gives the players back.

use mission_rule::View;

use crate::run::Camera;

/// How long after a black began, at the longest, the games may still show nothing of the scene that was to come out of
/// it, before the players are given back. The picture stands within a few seconds, and a command that got lost is sent
/// again after one: this is for the one that never arrives.
pub const BLACK_AT_MOST_MS: u32 = 5_000;

/// What is left to do about such a black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeftBlack {
    #[default]
    Nothing,
    /// A restart's, before the story has looked: what it shows then takes the black's place.
    Looks,
    /// A short scene has the camera, and the games may not have its picture yet.
    Waits { until: u32 },
}

impl LeftBlack {
    /// What is left of a wait at `time`, and whether the players are to be given back. `picture`: the camera that the
    /// story has the games show, none with no scene. `seen`: what the newest world shows.
    #[must_use]
    pub fn waits(until: u32, time: u32, picture: Option<Camera>, seen: Option<View>) -> (LeftBlack, bool) {
        let waits = LeftBlack::Waits { until };
        match picture {
            // no scene any more: whoever ended it has told the games
            None => (LeftBlack::Nothing, false),
            // the scene's own beginning and its black, which its first shot ends
            Some(Camera::Own | Camera::Black { .. }) => (waits, false),
            Some(Camera::Shot { .. }) if seen.is_some_and(|view| !view.black && view.shot.is_some()) => (LeftBlack::Nothing, false),
            Some(Camera::Shot { .. }) if time >= until && seen.is_some_and(|view| view.black) => (LeftBlack::Nothing, true),
            Some(Camera::Shot { .. }) => (waits, false),
        }
    }
}

#[cfg(test)]
mod tests;
