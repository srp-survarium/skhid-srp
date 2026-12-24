//! What every artefact does alike (0.26g `artefact_base`, 0x312FD0 to 0x313900): it grows in an anomaly's container, gives
//! its passive to the player who has it and its active for a time after a press, and cools down.

pub mod container;
pub mod lifebone;
pub mod onyx;

use engine_math::floor;

use crate::modifiers::{Modifier, Modifiers};

/// Where an artefact is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// In no container, and nobody has it.
    Away,
    /// It grows in a container,
    Growing,
    /// and is grown: a player can take it.
    Grown,
    /// A player has it.
    Passive,
    /// So one does, and it works after a press.
    Active,
    /// The player who has it is dead.
    Orphaned,
    /// One of its kind's own.
    Own(u32),
}

impl State {
    pub fn parse(word: u32) -> Self {
        match word {
            0 => State::Away,
            1 => State::Growing,
            2 => State::Grown,
            3 => State::Passive,
            4 => State::Active,
            5 => State::Orphaned,
            own => State::Own(own),
        }
    }

    pub fn word(self) -> u32 {
        match self {
            State::Away => 0,
            State::Growing => 1,
            State::Grown => 2,
            State::Passive => 3,
            State::Active => 4,
            State::Orphaned => 5,
            State::Own(own) => own,
        }
    }

    /// Whether a container has it.
    pub fn is_contained(self) -> bool {
        matches!(self, State::Growing | State::Grown)
    }

    /// What a tick makes of it, after its times passed.
    pub fn turn(self, times: Times, holder: Holder) -> Turn {
        match (self, holder) {
            (State::Growing, _) if times.to_grow == 0 => Turn::Ripens,
            (State::Growing | State::Orphaned, _) | (_, Holder::Nobody) => Turn::Nothing,
            (State::Active, Holder::Alive) => Turn::Works,
            (_, Holder::Alive) => Turn::Nothing,
            (_, Holder::Dead) => Turn::Orphaned,
        }
    }
}

/// Who has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Nobody,
    Alive,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Nothing,
    /// It is grown.
    Ripens,
    /// Its active works on.
    Works,
    /// The player who has it is dead: its active ends, and its passive if any of it is left.
    Orphaned,
}

/// What is left of its times, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    pub to_grow: u32,
    pub to_cool: u32,
}

impl Times {
    /// A tick passes: it cools at any time but while its active works.
    pub fn pass(&mut self, state: State, passed: u32) {
        if state != State::Active {
            self.to_cool = self.to_cool.saturating_sub(passed);
        }
        if state == State::Growing {
            self.to_grow = self.to_grow.saturating_sub(passed);
        }
    }
}

/// How long it cools after a use, ms, of the cooldown its config says.
pub fn cooldown(kit: &impl Modifiers, config: u32) -> u32 {
    floor(kit.applied(Modifier::ArtefactCooldown, config as f32)) as u32
}

/// How long its active works after a press, ms, of the time its config says.
pub fn works_for(kit: &impl Modifiers, config: u32) -> u32 {
    floor(kit.applied(Modifier::ArtefactDuration, config as f32)) as u32
}

/// The seconds its active has left, as its cell of the screen says them: one that has begun counts.
pub fn seconds_left(left: u32) -> u16 {
    let seconds = left as f32 * 0.001;
    let whole = seconds as u32;
    (if whole as f32 == seconds { whole } else { whole + 1 }) as u16
}

/// How much longer each of `fired` Onyx works that one press fires, ms.
pub fn longer_together(fired: u32) -> u32 {
    1000 * (fired - 1)
}

/// How cool one that cools is, in hundredths: what its cell of the screen fills up to.
pub fn cooled(left: u32, cooldown: u32) -> u8 {
    100u8.wrapping_sub((left as f32 * 100.0 / cooldown as f32) as i32 as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_its_word() {
        for word in 0..9 {
            assert_eq!(State::parse(word).word(), word);
        }
    }

    #[test]
    fn it_grows_and_is_grown_whoever_has_it() {
        let mut times = Times { to_grow: 80, to_cool: 0 };
        times.pass(State::Growing, 50);
        assert_eq!(State::Growing.turn(times, Holder::Nobody), Turn::Nothing);
        times.pass(State::Growing, 50);
        assert_eq!(State::Growing.turn(times, Holder::Nobody), Turn::Ripens);
    }

    #[test]
    fn it_does_not_cool_while_it_works() {
        let mut times = Times { to_grow: 0, to_cool: 80 };
        times.pass(State::Active, 50);
        assert_eq!(times.to_cool, 80);
        times.pass(State::Passive, 50);
        assert_eq!(times.to_cool, 30);
    }

    #[test]
    fn a_death_ends_it_once() {
        let times = Times { to_grow: 0, to_cool: 0 };
        assert_eq!(State::Active.turn(times, Holder::Dead), Turn::Orphaned);
        assert_eq!(State::Passive.turn(times, Holder::Dead), Turn::Orphaned);
        assert_eq!(State::Orphaned.turn(times, Holder::Dead), Turn::Nothing);
    }

    #[test]
    fn a_begun_second_counts() {
        assert_eq!((seconds_left(0), seconds_left(1), seconds_left(2000), seconds_left(2001)), (0, 1, 2, 3));
        // 0.001 is a little more in an f32: three whole seconds count as begun ones
        assert_eq!(seconds_left(3000), 4);
    }

    #[test]
    fn its_cell_fills_as_it_cools() {
        assert_eq!((cooled(60_000, 60_000), cooled(30_000, 60_000), cooled(1, 60_000)), (0, 50, 100));
    }
}
