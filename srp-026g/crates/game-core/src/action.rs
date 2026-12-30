//! How each thing a gun does goes on till it is done (0.26g `weapon_core_*_state`, 0x30D7F0 to 0x310E90 and 0x339900 to
//! 0x33AB50): the shots of one pull of the trigger, loading round by round, and a throw. What a gun goes on to next is
//! [`crate::gun`]'s.

use crate::gun::{Make, Rounds, Stack};

/// The trigger of a gun, and what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub held: bool,
    /// How many shots a pull is of, the way it fires now; [`Trigger::AS_LONG_AS_HELD`].
    pub most: u8,
    pub rounds: Rounds,
    /// A round goes from its magazine into its chamber before a shot.
    pub has_chamber: bool,
}

impl Trigger {
    pub const AS_LONG_AS_HELD: u8 = u8::MAX;
}

/// The shots of one pull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burst {
    pub left: u8,
    /// The trigger was let go since the last: to pull it is another pull.
    pub let_go: bool,
}

impl Burst {
    pub fn of(trigger: &Trigger) -> Burst {
        Burst { left: trigger.most.min(trigger.rounds.all()), let_go: false }
    }

    /// Goes on for a tick.
    pub fn tick(&mut self, trigger: &Trigger) {
        if trigger.held && self.let_go {
            *self = Burst::of(trigger);
        } else if !trigger.held {
            self.look_at(trigger);
        }
    }

    /// One of them has gone.
    pub fn shot(&mut self, trigger: &Trigger) {
        self.left = self.left.wrapping_sub(1);
        if !trigger.held {
            self.look_at(trigger);
        }
    }

    /// The trigger is not held. A gun that chambers its rounds one by one has one shot a pull anyway.
    fn look_at(&mut self, trigger: &Trigger) {
        if self.left == 0 && !trigger.has_chamber {
            self.let_go = true;
        }
    }

    /// Whether the clip of a shot, over now, was the last.
    pub fn is_over(&self, trigger: &Trigger) -> bool {
        self.left == 0 || (trigger.most == Trigger::AS_LONG_AS_HELD && !trigger.held)
    }
}

/// Which clips a gun has for its shots: some have others for the last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotClips {
    Alike,
    /// The second of two barrels has its own,
    SecondBarrel,
    /// or the round that empties a pistol.
    LastRound,
}

impl ShotClips {
    /// Whether it begins to shoot with those of the last one, with so many in its magazine,
    pub fn begins_last(self, loaded: u8) -> bool {
        match self {
            ShotClips::Alike => false,
            ShotClips::SecondBarrel => loaded != 2,
            ShotClips::LastRound => loaded == 1,
        }
    }

    /// and whether it goes on with them after a shot.
    pub fn goes_on_last(self, loaded: u8) -> bool {
        self != ShotClips::Alike && loaded == 1
    }
}

/// Loading a gun round by round: it is opened, takes one after another, and is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loading {
    Open,
    Push,
    Close,
}

/// What may end it early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hurry {
    pub fires: bool,
    pub aims: bool,
}

impl Loading {
    pub const ALL: [Loading; 3] = [Loading::Open, Loading::Push, Loading::Close];

    /// What comes after it, once its clip is over. A clip that pushes one goes round till something does.
    pub fn next(self, make: &Make, rounds: Rounds, from: Option<Stack>, hurry: Hurry) -> Option<Loading> {
        let has_one = rounds.all() != 0;
        let is_over = rounds.loaded == make.capacity || from.is_none_or(|stack| stack.left() == 0);
        match self {
            Loading::Open if has_one && hurry.fires => Some(Loading::Close),
            Loading::Open => Some(Loading::Push),
            Loading::Push if is_over || (has_one && (hurry.fires || hurry.aims)) => Some(Loading::Close),
            Loading::Push | Loading::Close => None,
        }
    }
}

/// A throw: the pin is pulled, the grenade held, and let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Throwing {
    Pull,
    Hold,
    Release,
}

impl Throwing {
    pub const ALL: [Throwing; 3] = [Throwing::Pull, Throwing::Hold, Throwing::Release];

    /// Whether what follows it, or the throw itself, may come: `done` with its clip over, `held` while its user's key holds
    /// the grenade it is of.
    pub fn is_ready(self, done: bool, held: bool) -> bool {
        match self {
            Throwing::Pull | Throwing::Release => done,
            Throwing::Hold => !held,
        }
    }

    /// What comes after it, once it is ready.
    pub fn next(self, held: bool) -> Option<Throwing> {
        match self {
            Throwing::Pull if held => Some(Throwing::Hold),
            Throwing::Pull => Some(Throwing::Release),
            Throwing::Hold if !held => Some(Throwing::Release),
            Throwing::Hold | Throwing::Release => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: Trigger =
        Trigger { held: true, most: 3, rounds: Rounds { loaded: 5, chambered: false }, has_chamber: false };

    #[test]
    fn a_pull_is_so_many_shots_and_the_next_needs_the_trigger_let_go() {
        let mut burst = Burst::of(&HELD);
        for left in [2, 1, 0] {
            assert!(!burst.is_over(&HELD));
            burst.shot(&HELD);
            burst.tick(&HELD);
            assert_eq!(burst.left, left);
        }
        assert!(burst.is_over(&HELD));
        burst.tick(&Trigger { held: false, ..HELD });
        burst.tick(&HELD);
        assert_eq!(burst, Burst { left: 3, let_go: false });
    }

    #[test]
    fn a_pull_has_no_more_shots_than_rounds() {
        let last = Trigger { rounds: Rounds { loaded: 1, chambered: true }, ..HELD };
        assert_eq!(Burst::of(&last).left, 2);
        let on = Trigger { most: Trigger::AS_LONG_AS_HELD, ..HELD };
        assert!(!Burst::of(&on).is_over(&on) && Burst::of(&on).is_over(&Trigger { held: false, ..on }));
    }

    #[test]
    fn a_grenade_leaves_the_hand_when_the_key_does() {
        assert_eq!([true, false].map(|held| Throwing::Pull.next(held)), [Some(Throwing::Hold), Some(Throwing::Release)]);
        assert!(!Throwing::Hold.is_ready(true, true) && Throwing::Hold.is_ready(false, false));
        assert_eq!(Throwing::Hold.next(false), Some(Throwing::Release));
    }
}
