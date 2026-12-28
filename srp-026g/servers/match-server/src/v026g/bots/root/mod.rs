//! The root's methods by subject: `impl Bots` and `impl Bot`, whose types stand in `bots/mod.rs` with the poll. Nothing here is
//! a type: a file says what one part of the match tells the bots, or asks of them.

mod alarms;
mod away;
mod bot;
mod calm;
mod checkpoint;
mod doors;
mod guides;
#[cfg(test)]
mod live_vision_tests;
mod map_load;
mod men_ahead;
mod noticed;
mod order_back;
pub(super) mod rescue;
mod readings;
mod reports;
mod setup;
mod threats;
mod turns;
mod warnings;
mod world_objects;

pub(crate) use checkpoint::GroupsKept;
