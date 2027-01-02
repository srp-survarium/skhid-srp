//! Pure client runtime logic, independent of game addresses and platform APIs.
//!
//! The native adapter is responsible for the owning game thread and verified
//! engine lifetimes. This crate neither makes inferred engine calls safe nor
//! provides a second way to access engine memory.

#![no_std]
// One module has it, and says why: link::ring.
#![deny(unsafe_code)]

pub mod connection;
pub mod link;
pub mod login;
pub mod owner;
pub mod peer;
pub mod peer_bank;
pub mod rendezvous;

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod projection;
