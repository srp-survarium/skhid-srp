//! The night vision of one player: whether he was given it, whether it is on, how far it has warmed up, and what
//! the picture is like. All times are milliseconds of one clock of the caller's that may wrap around.
//!
//! What the story gives ([`Issue`]) is the server's and the same for everybody; whether the goggles are down is each
//! player's own. His PC draws it at once and tells the server ([`Telling`]), which says it to every game, so that one
//! who watches him sees as he does ([`Watched`]).
#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod room;

/// So long the tube takes to come up once it has power.
pub const WARM_MS: u32 = 450;
/// So long the picture takes to die once the power is off.
pub const DIE_MS: u32 = 120;
/// So much brighter than settled the tube is at its first light, before its own gain control catches up.
const FLASH: f32 = 0.6;

/// The motion of the arms that brings the goggles to the eyes: how long it is, and when in it the tube gets power.
/// The arms have none yet, so both are nothing; the motion's own numbers go here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    pub power_at_ms: u32,
    pub length_ms: u32,
}

pub const PUT_ON: Motion = Motion { power_at_ms: 0, length_ms: 0 };

/// What the server says of the squad's night vision while it has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// The goggles are put on for the player as they reach him.
    pub put_on: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goggles {
    /// Not given: the key does nothing and nothing is drawn.
    #[default]
    None,
    /// Had, and up: the picture of the eyes alone. `waiting`: the story has not put them on the player, and he has
    /// not had them down himself, so the story still may.
    Up { waiting: bool },
    /// Brought down over him, and not yet looked through: the tube gets power with the first frame his own eyes see,
    /// so that he sees it come up however long a scene's camera has held the picture.
    Donned,
    /// Down since this time.
    Down { since: u32 },
    /// Pushed up at this time: the tube's picture is still dying.
    Dying { since: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// What the server's state says now; told as often as it is read.
    Told(Option<Issue>),
    /// The player pressed the goggles' key.
    Pressed,
    /// A frame is seen through the player's own eyes.
    Seen,
}

/// What is to be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    On,
    Off,
}

impl Goggles {
    #[must_use]
    pub fn step(self, event: Event, now: u32) -> (Goggles, Option<Click>) {
        match (self, event) {
            (_, Event::Told(None)) => (Goggles::None, None),
            (Goggles::None | Goggles::Up { waiting: true }, Event::Told(Some(Issue { put_on: true }))) => (Goggles::Donned, None),
            (Goggles::None, Event::Told(Some(_))) => (Goggles::Up { waiting: true }, None),
            (Goggles::Dying { since }, Event::Told(Some(_))) if now.wrapping_sub(since) >= DIE_MS => (Goggles::Up { waiting: false }, None),
            (had, Event::Told(Some(_))) => (had, None),
            (Goggles::Donned, Event::Seen) => (Goggles::Down { since: now }, Some(Click::On)),
            (had, Event::Seen) => (had, None),
            (Goggles::None, Event::Pressed) => (Goggles::None, None),
            (Goggles::Up { .. } | Goggles::Dying { .. }, Event::Pressed) => (Goggles::Down { since: now }, Some(Click::On)),
            // pushed up before they ever had power: nothing was on, so nothing is heard or seen to die
            (Goggles::Donned, Event::Pressed) => (Goggles::Up { waiting: false }, None),
            (Goggles::Down { .. }, Event::Pressed) => (Goggles::Dying { since: now }, Some(Click::Off)),
        }
    }

    /// Whether they are over the eyes, with power or not yet.
    pub fn is_down(self) -> bool {
        matches!(self, Goggles::Down { .. } | Goggles::Donned)
    }

    /// Whether they were given, up or down.
    pub fn had(self) -> bool {
        self != Goggles::None
    }

    /// The tube's light at `now`: none while it gives none.
    pub fn tube(self, now: u32) -> Option<Tube> {
        match self {
            Goggles::None | Goggles::Up { .. } | Goggles::Donned => None,
            Goggles::Down { since } => {
                let powered = now.wrapping_sub(since).checked_sub(PUT_ON.power_at_ms)?;
                if powered >= WARM_MS {
                    return Some(Tube { power: 1.0, flash: 0.0 });
                }
                let warm = powered as f32 / WARM_MS as f32;
                let cold = 1.0 - warm;
                Some(Tube { power: 1.0 - cold * cold * cold, flash: FLASH * cold * warm * 4.0 })
            }
            Goggles::Dying { since } => {
                let left = DIE_MS.checked_sub(now.wrapping_sub(since))?;
                (left > 0).then(|| Tube { power: left as f32 / DIE_MS as f32, flash: 0.0 })
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tube {
    /// Of its settled brightness, 0..1.
    pub power: f32,
    /// How much brighter than that it is for the moment, 0..1.
    pub flash: f32,
}

/// How the player of this game sees the frame being drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sees {
    /// A scene's camera holds the picture.
    pub scene: bool,
    /// He is alive, or watches a recording. One who lies fallen is alive; one who is dead is not.
    pub alive: bool,
}

impl Sees {
    /// Whether this is a frame through his own eyes ([`Event::Seen`]): goggles brought down over him get power with
    /// the first such frame.
    pub fn own_eyes(self) -> bool {
        self.alive && !self.scene
    }
}

/// What the frame is drawn with: nothing when the goggles give no light, and nothing through a scene's camera. Goggles
/// that are on stay on whatever befalls their wearer: hit, lying, or dead and looked at from outside, until the
/// mission gives them anew to the reborn one.
pub fn picture(goggles: Goggles, sees: Sees, now: u32) -> Option<Tube> {
    (!sees.scene).then(|| goggles.tube(now)).flatten()
}

/// The man one looks through as a watcher: his place in the match and whether the world has his goggles down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Man {
    pub place: u8,
    pub down: bool,
}

/// The goggles as whoever watches sees them (a recording): those of the man his camera is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    place: Option<u8>,
    goggles: Goggles,
}

impl Watched {
    /// What the world says now of the squad's night vision and of the man looked through. A man just turned to is
    /// seen as he is, his tube long warm; one who switches in front of the watcher is seen and heard switching.
    #[must_use]
    pub fn step(self, told: Option<Issue>, man: Option<Man>, now: u32) -> (Watched, Option<Click>) {
        let Some((Issue { .. }, Man { place, down })) = told.zip(man) else { return (Watched::default(), None) };
        let (goggles, click) = if self.place != Some(place) {
            let since = now.wrapping_sub(PUT_ON.power_at_ms + WARM_MS);
            (if down { Goggles::Down { since } } else { Goggles::Up { waiting: false } }, None)
        } else if down != self.goggles.is_down() {
            self.goggles.step(Event::Pressed, now)
        } else {
            self.goggles.step(Event::Told(told), now)
        };
        (Watched { place: Some(place), goggles }, click)
    }

    pub fn goggles(self) -> Goggles {
        self.goggles
    }
}

/// A player's switches follow one another to the server no closer than this.
pub const TELL_GAP_MS: u32 = 200;
/// So long the game waits for the world to show what it told before it tells it again: a restart drops what the server
/// knew, and it takes nothing before it has given the night vision anew.
pub const TELL_AGAIN_MS: u32 = 1000;

/// What a player's game has told the server of his goggles, and when.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Telling {
    last: Option<(bool, u32)>,
}

impl Telling {
    /// What is to be told at `now`, if anything: he has them `down`, and the world has them `known`.
    pub fn due(self, down: bool, known: bool, now: u32) -> Option<bool> {
        let due = match self.last {
            None => down != known,
            Some((said, at)) if said != down => now.wrapping_sub(at) >= TELL_GAP_MS,
            Some((_, at)) => down != known && now.wrapping_sub(at) >= TELL_AGAIN_MS,
        };
        due.then_some(down)
    }

    /// Once it has gone.
    #[must_use]
    pub fn told(down: bool, now: u32) -> Telling {
        Telling { last: Some((down, now)) }
    }
}

#[cfg(test)]
mod tests;
