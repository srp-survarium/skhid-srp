//! The root's methods by subject: `impl Bots` and `impl Bot`, whose types stand in `bots/mod.rs` with the poll. A file says
//! what one part of the match tells the bots, or asks of them; `maker.rs` alone holds a type, what makes one bot.

mod bot;
#[cfg(test)]
mod live_vision_tests;
pub(super) mod maker;
mod map_load;
mod readings;
mod reports;
mod setup;
mod world_objects;
