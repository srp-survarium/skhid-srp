//! Shared 0.26g wire semantics for the native-client replacement and servers.
//!
//! No sockets, engine bindings, platform clock or allocator. Server-facing
//! compatibility modules re-export these types rather than maintaining another
//! set of message tables. Independent client-model tests remain in udp-transport.

#![no_std]
#![forbid(unsafe_code)]

pub mod ack;
pub mod input;
pub mod seq;
pub mod table;
pub mod time;
pub mod wire;

#[cfg(test)]
extern crate std;
