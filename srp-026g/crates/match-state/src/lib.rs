//! The state of a match, owned by Rust and laid out for the simulation.
//!
//! A match's state is exactly what a world holds: the players with their bodies, their items and
//! guns and their animation trees, the bullets, the grenades, traps, zones and anomalies of the
//! map, the rules, the statistics, the clock and the random numbers. Here that state is data of
//! our own: each kind of thing is an index into dense columns, a kept world is a copy of the
//! live rows, and a world's bytes are read into the columns and written from them at one
//! boundary. The rules of a match (`game-core`) are to compute on these columns; the crate
//! knows nothing of the executable (no address, no engine type, no Windows), so the game's
//! arena and the server can both hold a match in it.
//!
//! # The inventory
//!
//! Every kind of thing a world has, the most there can be of it and what its rows take. Each
//! part's module says each column: its row's size and alignment (asserted where the row is
//! declared), whether a pass of the simulation reads it every tick (hot) or now and then
//! (cold), and where each bound comes from. `tests/edges.rs` prints the table of all columns.
//!
//! | part | kinds, and the most of each | rows at the bounds, hot + cold |
//! |---|---|---|
//! | [`players::head`] | a player (20): kit, look, last input, life, stamina, hands, weight, artefact slots, pickup record; a stored amount (69 a player: a profile's items); a carried battery (20) with its motion and portable object | 7,140 + 6,640 |
//! | [`players::items`] | an inventory slot (23 a player); a gun (2 a player); the gun in the hands (1 a player: ammunition switch, recoil, spread, aim and breath, its state machine, the portable object); a medicine in use and an oxygen tank (260 each) | 33,020 + 500 |
//! | [`players::rest`] | a body (20): position, motion, contact, stance, pace; the damage model's guard; spotting; a use, the carry, the second sights, the turn's head (cold); a body part (20 a player); affects (640), the hits the parts sum (2,048), recent hits (512), turn samples (1,024) | 13,104 + 45,104 |
//! | [`anim`] | a tree (20); a lexeme (63 a tree); an operand (4,096) | 120,976 + 36,560 |
//! | [`bullets`] | a bullet (192: the game's pool of them); a fire pool (24), a burning player (20), a charred spot (32); the lamps and the burned props | 12,984 + 6,616 |
//! | [`statistics`] | a place's record (20): events by kit, damage received by place and kit, last hits, streaks, who killed it; a battery's record (16); a place's weapon (16 a place); a note of a place that is out (20) | 6,272 + 28,386 |
//! | [`objects`] | a held grenade or trap (512) and what a thrown, flying or laid one has; lone damage zones (32), resupply zones (8), anomalies (64) with their groups (128) and zones (256), containers (128), artefacts (255), a Sponge's flight, burst and clouds | 144,108 + 23,430 |
//! | [`rules`] | the time limit, a place's respawn (20), a respawn point (255), the mode (one enum), a battery (16) and a lying one's body, a container (2), a research unit (3), the rules of Freeze Tag, Artifact Hunt and Catch the Artifact, a range's desk, kills and deaths (20) | 2,978 + 2,878 |
//! | [`effects`] | the effect player's clock, an effect (1: what the format takes) | 28 + 48 |
//!
//! A world's room is 494,936 bytes (every column at its bound, with the tables' lengths and the
//! columns' marks); the ring of 21 kept worlds takes 10.4 MB. The game's own kept world is a
//! history item of 0C0BCCh bytes (789,452; `client-patches/README.md`, "A second of kept
//! worlds"), 16.6 MB for 21. On the wire a world is at most 61,440 bytes
//! (`world_frame::MAX_BODY`); the 5,144 recorded worlds the format's check takes are 16,585
//! bytes on average, and a keep of one copies 55,210 bytes on average (78,634 at most): every
//! place's fixed rows whether the place is in the match or not, and the live rows of every
//! table. The fullest of them has 16 places: 30,640 bytes on the wire, 67,027 kept. (Counted
//! before a bullet's place and drag were rows: 28 bytes more a bullet in the air.)
//!
//! # The layout
//!
//! - **A thing is a typed index** ([`id`], and each part's own ids): a newtype for each kind,
//!   below its table's bound by construction, never a pointer and never a bare integer across a
//!   function boundary. `Option<Id>` is as wide as the id.
//! - **What is known of things lies in columns** ([`mod@column`]): struct of arrays where a pass
//!   reads some fields (a bullet's `flight` apart from its `power` and `origin`), side by side
//!   where they are read together, hot apart from cold. A table's live rows are the first
//!   `len`, in the order the wire lists them. What few things of a kind have (a thrown
//!   grenade's fuse, a carried battery, a medicine in use) is a table of its own whose rows name
//!   their owner, so being in the table is the state.
//! - **Rows are plain data**: `Copy`, no pointer, no `Drop`, no `usize` and no `u64` (the same
//!   size and alignment on the 32-bit game and a 64-bit server). A `row!` is `repr(C)` with no
//!   padding, its size and alignment stated and asserted at compile time. A closed set is an
//!   enum, a bool a `bool`, a time that may not have been an `Option<Moment>`; a state machine
//!   is one enum whose variants carry their data (`state_row!`: such a row has bytes that mean
//!   nothing in its smaller variants, so it is compared and copied as a value, never as bytes).
//! - **The row is not the wire's record.** The wire's masks and counts, its sparse lists, its
//!   bit-packed trees and its "0xFF is none" bytes are made and read at the boundary.
//!
//! # Memory
//!
//! Nothing allocates. A [`World`] and the [`Ring`]'s rooms are placed once into memory the
//! caller gives ([`World::place`], [`Ring::place`]: `World::BYTES`, `Ring::BYTES`), every row
//! written where it lies: no world is built on a stack or held in the program to copy from. Every table
//! has a bound, stated with where it comes from (the format, the game's own buffers, or, where
//! neither gives one, a multiple of the most the game data's maps and the recorded worlds
//! have); at the bound a push says [`column::Full`] with the table's name, and a world that
//! does not fit is not read short ([`error::DecodeFault::Full`]).
//!
//! # A kept world
//!
//! [`Ring::keep`] copies the world's live rows, column by column (`copy_from_slice`: one
//! `memcpy` a column), into the room of the world's tick; [`Ring::restore`] copies them back.
//! No walk over objects, no field written by name. The ring has the game's own depth
//! ([`bounds::KEPT`]: 21 ticks, a second). Every column marks itself when it is written
//! through `&mut`; a keep copies every column today, and [`Ring::keep`] says what copying
//! only the marked ones needs.
//!
//! A world has nine parts ([`world::Part`]), and each is kept and restored alone
//! ([`Ring::keep_part`], [`Ring::restore_part`]): a game whose parts become Rust's one by one
//! keeps those that are in a room of the ring for each of its own kept states, and the others
//! in those states still.
//!
//! # The wire
//!
//! The world format has one definition: `srp_validate::world`'s views over `world_frame`.
//! [`decode`] reads a checked world through those views, with the context the world was
//! checked with (the bytes do not say which items a state has, nor which objects the world
//! lists: the match does). [`encode`] writes a [`World`] as the bytes a game writes, with no
//! context: what of the match shapes the bytes is held in the rows. The writers stand beside
//! the readers they mirror (`world_frame::write` for the frame, `srp_validate::writer` and a
//! writer in each view's module, `world_frame::animation::write` for a tree), so no offset or
//! width of the format is said in this crate. `tests/corpus.rs` reads every recorded world,
//! writes it back and holds the bytes to be the same.
//!
//! # The hash
//!
//! A game hashes the world of its event horizon (the tick 500 ms behind the newest it has
//! played, which no input can change any more): `game_state_history_item::hash` (0x325150)
//! writes that item's body, the bytes [`encode`] makes, and takes their CRC-32. It sends tick
//! and CRC to the match server every 50 ms (0xDF); the server compares the games' CRCs of the
//! same tick, resyncs a game that is not with the others, and takes an uploaded world only
//! when its CRC is the one most games reported. No game reads another's hash. So a world is
//! encoded once a tick, 20 times a second, when it reaches the horizon (and that encoding is
//! the upload's too): never for a frame's load, a tick played again or a keep.

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
extern crate std;

pub mod anim;
pub mod bounds;
pub mod bullets;
pub mod column;
pub mod effects;
pub mod error;
pub mod id;
pub mod objects;
pub mod players;
pub mod ring;
pub mod rules;
pub mod statistics;
pub mod units;
pub mod wire;
pub mod world;

pub use ring::Ring;
pub use wire::{decode, encode};
pub use world::World;
