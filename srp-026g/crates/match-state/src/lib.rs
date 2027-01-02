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
//! | [`players::head`] | a player (20): kit, look, last input, life, stamina, hands, weight, artefact slots, pickup record; a stored amount (69 a player: a profile's items); a carried battery (20) with its motion and portable object | 7,160 + 6,640 |
//! | [`players::items`] | an inventory slot (23 a player); a gun (2 a player); the gun in the hands (1 a player: ammunition switch, recoil, spread, aim and breath, its state machine, the portable object); a medicine in use and an oxygen tank (260 each) | 34,380 + 500 |
//! | [`players::rest`] | a body (20): position, motion, contact, stance, pace; the damage model's guard; spotting; a use, the carry, the second sights, the turn's head (cold); a body part (20 a player); affects (3,200: 8 a part), the hits the parts sum (2,048), recent hits (512), turn samples (4,500: 225 a place) | 26,564 + 81,104 |
//! | [`anim`] | a tree (20); a lexeme (63 a tree); an operand (4,096; 1,759 a tree) | 120,976 + 36,600 |
//! | [`bullets`] | a bullet (192: the game's pool of them); a fire pool (24), a burning player (20), a charred spot (32); the lamps and the burned props | 13,752 + 6,616 |
//! | [`statistics`] | a place's record (20): events by kit, damage received by place and kit, last hits, streaks, who killed it; a battery's record (16); a place's weapon (16 a place); a note of a place that is out (20) | 6,932 + 27,726 |
//! | [`objects`] | a held grenade or trap (1,800) and what a thrown, flying or laid one has (512 each); lone damage zones (32), resupply zones (8), anomalies (64) with their groups (128) and zones (256), containers (128), artefacts (255), a Sponge's flight, burst (255 each) and clouds (256) | 158,081 + 37,743 |
//! | [`rules`] | the time limit, a place's respawn (20), a respawn point (765), the mode (one enum), a battery (16) and a lying one's body, a container (2), a research unit (3), the rules of Freeze Tag, Artifact Hunt and Catch the Artifact, a range's desk, kills and deaths (20) | 4,014 + 2,862 |
//! | [`effects`] | the effect player's clock, an effect (1: what the format takes) | 28 + 48 |
//!
//! A world's room is 573,820 bytes (every column at its bound, with the tables' lengths and the
//! columns' marks); the ring of 21 kept worlds takes 12.1 MB. The game's own kept world is a
//! history item of 0C0BCCh bytes (789,452; `client-patches/README.md`, "A second of kept
//! worlds"), 16.6 MB for 21. On the wire a world is at most 61,440 bytes
//! (`world_frame::MAX_BODY`); the 5,144 recorded worlds the format's check takes are 16,585
//! bytes on average, and a keep of one copies 55,249 bytes on average (78,452 at most): every
//! place's fixed rows whether the place is in the match or not, and the live rows of every
//! table. The fullest of them has 16 places: 30,640 bytes on the wire, 69,379 kept.
//!
//! Where a bound is the game's own (a part's 8 affects, a place's 225 turn samples, the 1,800
//! grenades and traps the kits of twenty places can hold), the table has room for it and
//! cannot be full. Where the game has none, or its own would be hundreds of kilobytes for what
//! a match has a handful of (the hits the parts sum, what is thrown and laid, the trees'
//! operands), the table is a pool of a stated size, and each module's doc says the game's
//! bound beside it. A [`Setup`]'s room is 459,696 bytes, once a match.
//!
//! # The layout
//!
//! - **A thing is a typed index** ([`id`], and each part's own ids): a newtype for each kind,
//!   below its table's bound by construction, never a pointer and never a bare integer across a
//!   function boundary. `Option<Id>` is as wide as the id. A thing that has one id has it in
//!   every part: an artefact is `objects::ArtefactIx` in its container, in the kit that wears
//!   it and in what it leaves on the ground.
//! - **What is known of things lies in columns** ([`mod@column`]): struct of arrays where a pass
//!   reads some fields (a bullet's `flight` apart from its `power` and `origin`), side by side
//!   where they are read together, hot apart from cold. A table's live rows are the first
//!   `len`, in the order the wire lists them.
//! - **What few things of a kind have** (a thrown grenade's fuse, a carried battery, a medicine
//!   in use) is a table of its own whose rows name their owner, in the owners' rising order
//!   ([`sorted!`]): being in the table is the state, and it is found by a binary search.
//!   **What an owner has several of** (a body part's affects, a place's recent hits) lies in a
//!   table all owners share, an owner's rows together in the order they came ([`grouped!`]).
//! - **Rows are plain data**: `Copy`, no pointer, no `Drop`, no `usize` and no `u64` (the same
//!   size and alignment on the 32-bit game and a 64-bit server). A `row!` is `repr(C)` with no
//!   padding, its size and alignment stated and asserted at compile time. A closed set is an
//!   enum, a bool a `bool`, a time that may not have been an `Option<Moment>`; a state machine
//!   is one enum whose variants carry their data (`state_row!`: such a row has bytes that mean
//!   nothing in its smaller variants, so it is compared and copied as a value, never as bytes).
//!   What a rule has a name for has that name here: a team is `game_core::tickets::Side`, an
//!   affect `game_core::body::Affect`, a jump `game_core::posture::Leap`.
//! - **The row is not the wire's record.** The wire's masks and counts, its sparse lists, its
//!   bit-packed trees and its "0xFF is none" bytes are made and read at the boundary.
//!
//! # What the rules do to it
//!
//! A rule's pass takes the columns it reads as [`column::Rows`] and the ones it writes as
//! [`column::RowsMut`] (`table.column.live()`, `.live_mut()`), never a table and never a
//! [`World`]: every column is a field of its own, so passes over different columns borrow
//! apart and can run on different cores. A value changes in place through those.
//!
//! Which rows a table has changes through the table, by the operations its module's doc
//! lists under "What changes which rows there are", each named with the rule that needs it and
//! each keeping what holds of the table: the sorted stay sorted, an owner's rows stay
//! together, and no row names a thing its table has not (an operation that would is
//! [`error::Refused::Missing`]). A table that is full says so by its name
//! ([`error::Refused::Full`], [`column::Full`]) and holds what it held. Things that are made
//! with the match (the map's zones, anomalies, containers and artefacts, a battery's number,
//! the roster's records) never go, so an id of one is good for the match; a row of a table
//! found by its owner has no id anybody keeps.
//!
//! Who is in the match is [`places`]: a place that leaves has nothing left in the players'
//! parts, so two worlds with the same places are the same world.
//!
//! # The setup
//!
//! What the rules read that no world holds (whose kit a grenade is of, what a gun is, an
//! anomaly's states, an artefact as an item, the map's respawn points) is a [`Setup`] beside
//! the [`World`]: the same ids and the same kind of columns, written by the host alone, each row
//! once (when the match is ready, and a gun's where one of its name is first met), and only read
//! by the rules ([`setup`]). It is never kept and never restored.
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
//! context: what of the match shapes the bytes is held in the rows. [`decode_part`] reads one
//! part alone ([`wire::part`] has each part's reader by itself), for a game that holds only
//! some parts here. The writers stand beside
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
//!
//! The number is to become one taken over the rows themselves, a part at a time ([`told`]: the function and the stream
//! a part's values are fed through; the plan's "The hash of a world is to be taken over its rows"), so that a world
//! is written as bytes only for an upload. Until every part of a game's world is rows, a game reports the CRC.
//!
//! [`hash()`] does both: it writes the world and takes the CRC-32 of the bytes ([`mod`]: the
//! common one, polynomial 04C11DB7h reflected, begun and ended with all ones), eight bytes a
//! step from tables, with nothing of the processor in it. `tests/corpus.rs` holds it to the
//! hashes the recorded games reported for the worlds they uploaded.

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
pub mod hash;
pub mod id;
pub mod objects;
pub mod places;
pub mod players;
pub mod ring;
pub mod rules;
pub mod setup;
pub mod statistics;
pub mod told;
pub mod units;
pub mod wire;
pub mod world;

pub use hash::{crc32, hash};
pub use ring::Ring;
pub use setup::Setup;
pub use wire::{decode, decode_part, encode};
pub use world::World;
