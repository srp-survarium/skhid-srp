//! What a sponge is and its one transition (AGENTS.md, types and states).
//!
//! - [`State::Held`]: an artefact as artefact_base has it (its game state
//!   +280h 0..6: in an anomaly, held, dead or on the ground); no fuse, no thrower.
//! - [`State::InHand`]: armed at the pin's pull, in its holder's hand (+280h 7).
//! - [`State::InAir`]: armed and thrown (or dropped from the hand): its body
//!   in a physics world (+280h 7), its contacts reported while it explodes
//!   on contact.
//! - [`State::Cloud`]: exploded, its damage zone on (+280h 8).
//! - [`State::Spent`]: its cloud over while a throw state still holds it
//!   (+280h 8): it leaves its slot when the state lets it go.
//!
//! The first contact is waiting from the
//! pull, seen by a contact before the tick that rules on it, then bursts. From
//! the pull on, a throw state holds it (its +17Ch): while one does it stays
//! in its slot (a world saved then names it by its slot, and its load reads
//! the slot back). The patch lets it go at the first tick its holder's
//! weapon's current state is not that throw state holding it. Sponge II releases
//! the throw state's reference at impact and starts an independent gas cloud.
//!
//! The layout is C's (`#[repr(C, u32)]`): the patch keeps the state in the
//! sponge object at +41Ch, 24 bytes, where check_sponge_026g.py reads it.

use core::num::NonZeroU32;

use crate::{GameTime, Place};

/// Who threw it: a place of the match, or nobody (armed with no holder).
#[repr(C, u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thrower {
    Nobody,
    Place(Place),
    /// The skill is decided at the pull, even if the thrower dies or changes kits in flight.
    SpongeII(Place),
}

impl Thrower {
    pub const fn place(self) -> Option<Place> {
        match self {
            Thrower::Nobody => None,
            Thrower::Place(place) | Thrower::SpongeII(place) => Some(place),
        }
    }
}

/// The first contact since the pull (0.69d0's
/// grenade_core_state_transition_by_contact, its handler 0x2003ECC00).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    /// None yet; the next one counts.
    Waiting,
    /// One came since the last tick, which triggers the burst.
    Seen,
}

/// Whether a throw state holds it (its +17Ch names it).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Free,
    ThrowState,
}

/// The physics world its body is in (an id: the patch's handle to it).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Physics(pub NonZeroU32);

/// Armed: in the hand or the air.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Armed {
    pub thrower: Thrower,
    pub contact: Contact,
    pub hold: Hold,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Air {
    pub armed: Armed,
    pub physics: Physics,
}

/// Exploded, its zone on from `exploded_at` for the config's duration.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cloud {
    pub exploded_at: GameTime,
    /// Whom the zone's hits name.
    pub thrower: Thrower,
    pub hold: Hold,
}

#[repr(C, u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Held,
    InHand(Armed),
    InAir(Air),
    Cloud(Cloud),
    Spent,
}

const _: () = assert!(core::mem::size_of::<State>() == 24 && core::mem::align_of::<State>() == 4);

impl State {
    /// Armed (in the hand or the air): its thrower and first contact.
    pub const fn armed(&self) -> Option<&Armed> {
        match self {
            State::InHand(armed) | State::InAir(Air { armed, .. }) => Some(armed),
            State::Held | State::Cloud(_) | State::Spent => None,
        }
    }

    pub const fn thrower(&self) -> Thrower {
        match self {
            State::InHand(Armed { thrower, .. })
            | State::InAir(Air { armed: Armed { thrower, .. }, .. })
            | State::Cloud(Cloud { thrower, .. }) => *thrower,
            State::Held | State::Spent => Thrower::Nobody,
        }
    }

    pub const fn hold(&self) -> Hold {
        match self {
            State::InHand(Armed { hold, .. })
            | State::InAir(Air { armed: Armed { hold, .. }, .. })
            | State::Cloud(Cloud { hold, .. }) => *hold,
            State::Spent => Hold::ThrowState,
            State::Held => Hold::Free,
        }
    }

    /// Ready to be thrown (0.28's grenade_set_base[6] 0x515150): held or in
    /// the hand; not in the air, not exploded.
    pub const fn can_throw(&self) -> bool {
        matches!(self, State::Held | State::InHand(_))
    }
}

/// What the rules need: the configured cloud duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// active/duration_s x 1000: the cloud's length.
    pub duration_ms: u32,
}

impl Rules {
    /// Round once to the nearest millisecond. A nearly exhausted copy still bursts.
    pub fn at_charge(self, charge: f32) -> Self {
        Self { duration_ms: ((self.duration_ms as f32 * charge + 0.5) as u32).max(1) }
    }
}

/// What happens to a sponge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The pin's pull by its holder (the throw state pulling it holds it).
    Pull { thrower: Thrower },
    /// Thrown, or dropped from the hand: its body went into `physics`.
    Launch { physics: Physics },
    /// A contact of its body, or a player in its way (the sensor).
    Contact,
    Tick { time: GameTime },
    /// No throw state holds it now.
    LetGo,
    /// A round's start, in a mode played in rounds: the step that respawns
    /// everyone, before its spawns. Its cloud ends then, as at its time's end.
    RoundStart,
}

/// When an exploded sponge leaves its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consumed {
    /// Now: no throw state holds it.
    Now,
    /// When its throw state lets it go.
    AtLetGo,
}

/// What a transition asks of the game (its caller does it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Its game state 7 (armed).
    Arm,
    /// The splash and the zone where it is, out of the physics world, game state 8.
    Explode(Consumed),
    /// Start a cloud owned by this thrower and immediately return the item to the ground.
    Recover { owner: Place, physics: Physics },
    /// Its zone off; an artefact again (its game state 8 back to 0) or spent.
    CloudOff,
    /// Out of its slot.
    Consume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub state: State,
    pub effect: Effect,
}

impl Step {
    const fn same(state: State) -> Step {
        Step { state, effect: Effect::None }
    }

    /// Its cloud over: spent until a throw state still holding it lets it
    /// go, else an artefact again.
    const fn cloud_off(cloud: Cloud) -> Step {
        let state = match cloud.hold {
            Hold::Free => State::Held,
            Hold::ThrowState => State::Spent,
        };
        Step { state, effect: Effect::CloudOff }
    }
}

/// The one transition: (state, event) to the new state and its effect.
pub fn transition(rules: &Rules, state: State, event: Event) -> Step {
    match (state, event) {
        (State::Held, Event::Pull { thrower }) => {
            let contact = Contact::Waiting;
            let armed = Armed { thrower, contact, hold: Hold::ThrowState };
            Step { state: State::InHand(armed), effect: Effect::Arm }
        }
        (State::Held, Event::Launch { .. } | Event::Contact | Event::Tick { .. } | Event::LetGo | Event::RoundStart) => {
            Step::same(state)
        }

        (State::InHand(armed), Event::Launch { physics }) => Step::same(State::InAir(Air { armed, physics })),
        (State::InHand(_), Event::LetGo) => Step::same(State::Held),
        (State::InHand(_), Event::Tick { .. } | Event::RoundStart) => Step::same(state),
        // armed once; in the hand its body is in no physics world
        (State::InHand(_), Event::Pull { .. } | Event::Contact) => Step::same(state),

        (State::InAir(mut air), Event::Contact) => {
            if air.armed.contact == Contact::Waiting {
                air.armed.contact = Contact::Seen;
            }
            Step::same(State::InAir(air))
        }
        (State::InAir(air), Event::Tick { time }) => {
            // The body and player sweep can report the same contact. Burst once on this tick.
            if air.armed.contact == Contact::Waiting {
                return Step::same(state);
            }
            if let Thrower::SpongeII(owner) = air.armed.thrower {
                return Step { state: State::Held, effect: Effect::Recover { owner, physics: air.physics } };
            }
            let consumed = match air.armed.hold {
                Hold::Free => Consumed::Now,
                Hold::ThrowState => Consumed::AtLetGo,
            };
            let cloud = Cloud { exploded_at: time, thrower: air.armed.thrower, hold: air.armed.hold };
            Step { state: State::Cloud(cloud), effect: Effect::Explode(consumed) }
        }
        (State::InAir(air), Event::LetGo) => {
            Step::same(State::InAir(Air { armed: Armed { hold: Hold::Free, ..air.armed }, ..air }))
        }
        (State::InAir(_), Event::Pull { .. } | Event::Launch { .. } | Event::RoundStart) => Step::same(state),

        // the cloud ends at the first tick duration_ms or more after the
        // explosion (a step a precise input cut ends off the 50 ms grid, and
        // so can the burst), or at a round's start
        (State::Cloud(cloud), Event::Tick { time }) => {
            if time.since(cloud.exploded_at) >= rules.duration_ms {
                Step::cloud_off(cloud)
            } else {
                Step::same(state)
            }
        }
        (State::Cloud(cloud), Event::RoundStart) => Step::cloud_off(cloud),
        (State::Cloud(cloud), Event::LetGo) => match cloud.hold {
            Hold::Free => Step::same(state),
            Hold::ThrowState => Step { state: State::Cloud(Cloud { hold: Hold::Free, ..cloud }), effect: Effect::Consume },
        },
        (State::Cloud(_), Event::Pull { .. } | Event::Launch { .. } | Event::Contact) => Step::same(state),

        (State::Spent, Event::LetGo) => Step { state: State::Held, effect: Effect::Consume },
        (
            State::Spent,
            Event::Pull { .. } | Event::Launch { .. } | Event::Contact | Event::Tick { .. } | Event::RoundStart,
        ) => Step::same(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules { duration_ms: 15000 };

    fn physics() -> Physics {
        Physics(NonZeroU32::new(0x1000).unwrap())
    }

    fn pulled() -> State {
        let thrower = Thrower::Place(Place::new(3).unwrap());
        let step = transition(&RULES, State::Held, Event::Pull { thrower });
        assert_eq!(step.effect, Effect::Arm);
        step.state
    }

    #[test]
    fn layout_is_c() {
        assert_eq!(core::mem::size_of::<Thrower>(), 8);
        assert_eq!(core::mem::size_of::<Armed>(), 16);
        assert_eq!(core::mem::size_of::<Air>(), 20);
        assert_eq!(core::mem::size_of::<Cloud>(), 16);
    }

    #[test]
    fn sponge_ii_frees_the_copy_on_first_impact_even_during_the_animation() {
        let owner = Place::new(19).unwrap();
        let pull = Event::Pull { thrower: Thrower::SpongeII(owner) };
        let hand = transition(&RULES, State::Held, pull).state;
        assert_eq!(transition(&RULES, hand, Event::LetGo), Step::same(State::Held));
        let air = transition(&RULES, hand, Event::Launch { physics: physics() }).state;
        for thrown in [air, transition(&RULES, air, Event::LetGo).state] {
            let time = GameTime(99);
            let hit = transition(&RULES, thrown, Event::Contact).state;
            let burst = transition(&RULES, hit, Event::Tick { time });
            assert_eq!(burst, Step { state: State::Held, effect: Effect::Recover { owner, physics: physics() } });
            assert_eq!(transition(&RULES, burst.state, Event::Tick { time }), Step::same(State::Held));
            assert_eq!(transition(&RULES, burst.state, pull).state, hand);
        }
    }

    #[test]
    fn contact_explodes_once_at_any_age() {
        let air = transition(&RULES, pulled(), Event::Launch { physics: physics() }).state;
        for elapsed in [0, 50, 1000, 1500, 2950, 3000, 60000] {
            let time = GameTime(100000 + elapsed);
            let seen = transition(&RULES, air, Event::Contact).state;
            let twice = transition(&RULES, seen, Event::Contact).state;
            let step = transition(&RULES, twice, Event::Tick { time });
            assert_eq!(step.effect, Effect::Explode(Consumed::AtLetGo));
            assert!(matches!(step.state, State::Cloud(c) if c.exploded_at == time));
            assert_eq!(transition(&RULES, step.state, Event::Contact).effect, Effect::None);
            assert_eq!(transition(&RULES, step.state, Event::Tick { time }).effect, Effect::None);
        }
    }

    #[test]
    fn only_airborne_contact_can_trigger_a_burst() {
        let hand = pulled();
        let air = transition(&RULES, hand, Event::Launch { physics: physics() }).state;
        for time in [3000, 103000, 120000, u32::MAX] {
            for state in [hand, air] {
                assert_eq!(transition(&RULES, state, Event::Tick { time: GameTime(time) }), Step::same(state));
            }
        }
        assert_eq!(transition(&RULES, hand, Event::Contact), Step::same(hand));
        assert_eq!(transition(&RULES, hand, Event::LetGo), Step::same(State::Held));
    }

    #[test]
    fn cloud_ends_and_let_go_consumes() {
        let air = transition(&RULES, pulled(), Event::Launch { physics: physics() }).state;
        let seen = transition(&RULES, air, Event::Contact).state;
        let free = transition(&RULES, seen, Event::LetGo).state;
        let cloud = transition(&RULES, free, Event::Tick { time: GameTime(103000) });
        assert_eq!(cloud.effect, Effect::Explode(Consumed::Now));
        let off = transition(&RULES, cloud.state, Event::Tick { time: GameTime(118000) });
        assert_eq!(off, Step { state: State::Held, effect: Effect::CloudOff });

        let held = transition(&RULES, seen, Event::Tick { time: GameTime(103000) });
        assert_eq!(held.effect, Effect::Explode(Consumed::AtLetGo));
        let spent = transition(&RULES, held.state, Event::Tick { time: GameTime(118000) });
        assert_eq!(spent, Step { state: State::Spent, effect: Effect::CloudOff });
        assert_eq!(transition(&RULES, spent.state, Event::LetGo), Step { state: State::Held, effect: Effect::Consume });
        let consumed = transition(&RULES, held.state, Event::LetGo);
        assert_eq!(consumed.effect, Effect::Consume);
        assert_eq!(consumed.state.hold(), Hold::Free);
    }

    #[test]
    fn a_cloud_that_burst_off_the_grid_ends_at_the_first_tick_past_its_time() {
        // a precise input cuts a 50 ms step in two: the burst can fall at its time
        let air = transition(&RULES, pulled(), Event::Launch { physics: physics() }).state;
        let seen = transition(&RULES, air, Event::Contact).state;
        let mut state = transition(&RULES, seen, Event::Tick { time: GameTime(103_037) }).state;
        for time in (103_050..118_050).step_by(50) {
            let step = transition(&RULES, state, Event::Tick { time: GameTime(time) });
            assert_eq!(step.effect, Effect::None, "{time}");
            state = step.state;
        }
        let off = transition(&RULES, state, Event::Tick { time: GameTime(118_050) });
        assert_eq!(off, Step { state: State::Spent, effect: Effect::CloudOff });
    }

    #[test]
    fn a_round_start_ends_the_cloud_and_the_next_one_lasts_its_time() {
        let air = transition(&RULES, pulled(), Event::Launch { physics: physics() }).state;
        let seen = transition(&RULES, air, Event::Contact).state;
        let free = transition(&RULES, seen, Event::LetGo).state;
        let cloud = transition(&RULES, free, Event::Tick { time: GameTime(103_000) }).state;
        let held = transition(&RULES, seen, Event::Tick { time: GameTime(103_000) }).state;
        // 5 s into its 15 s: as at its time's end
        assert_eq!(transition(&RULES, cloud, Event::RoundStart), Step { state: State::Held, effect: Effect::CloudOff });
        assert_eq!(transition(&RULES, held, Event::RoundStart), Step { state: State::Spent, effect: Effect::CloudOff });
        for state in [State::Held, pulled(), air, State::Spent] {
            assert_eq!(transition(&RULES, state, Event::RoundStart), Step::same(state));
        }

        // thrown in the new round: its own 15 s
        let pulled = transition(&RULES, State::Held, Event::Pull { thrower: Thrower::Nobody }).state;
        let air = transition(&RULES, pulled, Event::Launch { physics: physics() }).state;
        let seen = transition(&RULES, transition(&RULES, air, Event::Contact).state, Event::LetGo).state;
        let burst = transition(&RULES, seen, Event::Tick { time: GameTime(110_000) });
        assert_eq!(burst.effect, Effect::Explode(Consumed::Now));
        let mut state = burst.state;
        for time in (110_050..125_000).step_by(50) {
            let step = transition(&RULES, state, Event::Tick { time: GameTime(time) });
            assert_eq!(step.effect, Effect::None, "{time}");
            state = step.state;
        }
        let off = transition(&RULES, state, Event::Tick { time: GameTime(125_000) });
        assert_eq!(off, Step { state: State::Held, effect: Effect::CloudOff });
    }
}
