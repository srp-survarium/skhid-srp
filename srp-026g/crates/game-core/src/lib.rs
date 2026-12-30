//! The rules of a match in Rust, part 2 of `docs/PLAN-RUST-ENGINE.md`: what the game computes of its players, their guns
//! and the world. Every game of a match computes the same, to the bit. Nothing here knows the game's memory: the client's
//! arena reads it, asks here, and writes the answer back, until that memory is ours too.
//!
//! - [`armour`]: what a worn piece adds to a body, and how it wears;
//! - [`body`]: a body's parts, their health and what is wrong with them;
//! - [`hit`]: what of a hit reaches a part of a body, and what it does there;
//! - [`blast`]: whom it hurts, and how much;
//! - [`bullet`]: its path through the air, and what is left of it on the way;
//! - [`bullets`]: those in the air, and which of them are over;
//! - [`artefact`]: how artefacts grow, work and cool down;
//! - [`anomaly`]: where they grow, what stirs it and how its zones take turns, [`zone`]: whom one hurts and how much, by
//!   how far out of its middle they are ([`reach`]) and the lines its config draws ([`curve`]);
//! - [`ammo_crate`]: whom a crate of ammunition serves, and for how long;
//! - [`medicine`]: medkits, bandages, painkillers and antitoxins in use;
//! - [`oxygen`]: oxygen tanks: their air and their condition;
//! - [`protection`]: what a thing in use keeps off a part of the body;
//! - [`modifiers`]: what skills, worn items, artefacts and drugs change of a player;
//! - [`stamina`]: the bar that sprinting and jumping empty;
//! - [`spread`]: how far from its sight a gun shoots, [`scatter`]: where in that each shot goes;
//! - [`breath`]: how a gun at the eye sways, and holding one's breath;
//! - [`gun`]: what a gun does, one thing after another, and what is in it, [`action`]: how each of these goes on;
//! - [`posture`]: how a player stands, moves and jumps, [`pace`]: how fast, [`landing`]: what a fall does;
//! - [`walk`]: how a body goes along with its clips, [`hands`]: which gun the keys ask for;
//! - [`statistics`]: what each place of a match did, and its score;
//! - [`kills`]: whose kill a death is, and how it came about;
//! - [`respawn`]: when and where a player comes back;
//! - [`tickets`]: Team Deathmatch;
//! - [`grenade`]: a grenade from its pin to its blast, [`trap`]: a booby trap from its laying to its end;
//! - [`batteries`]: the batteries two teams carry to their containers, [`battery`]: one of them in somebody's hands;
//! - [`deliveries`]: who brought a battery to its container;
//! - [`time_limit`]: when a match begins and ends;
//! - [`step`]: how the world goes on, from step to step;
//! - [`order`]: the shuffle and the sort a match goes by.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![feature(core_float_math)]

pub mod action;
pub mod ammo_crate;
pub mod anomaly;
pub mod armour;
pub mod artefact;
pub mod batteries;
pub mod battery;
pub mod blast;
pub mod body;
pub mod breath;
pub mod bullet;
pub mod bullets;
pub mod curve;
pub mod deliveries;
pub mod grenade;
pub mod gun;
pub mod hands;
pub mod hit;
pub mod kills;
pub mod landing;
pub mod medicine;
pub mod modifiers;
pub mod order;
pub mod oxygen;
pub mod pace;
pub mod posture;
pub mod protection;
pub mod reach;
pub mod respawn;
pub mod scatter;
pub mod spread;
pub mod stamina;
pub mod statistics;
pub mod step;
pub mod supplies;
pub mod tickets;
pub mod time_limit;
pub mod trap;
pub mod walk;
pub mod zone;

/// Between nothing and the most. What is no number is the most.
fn held(value: f32, most: f32) -> f32 {
    if 0.0 >= value {
        0.0
    } else if most >= value {
        value
    } else {
        most
    }
}
