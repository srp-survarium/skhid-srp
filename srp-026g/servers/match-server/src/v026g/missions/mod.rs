//! Missions against bots, as the match server plays them.
//!
//! - [`folder`]: the compiled missions that this server has, each on its map;
//! - [`tables`]: what a mission's games are told of its points and its people's kits;
//! - [`bodies`]: when and where its people come into the match;
//! - [`bots`]: what the server's bots, who play them, are told of them;
//! - [`men_in_places`]: which of them has which place of the match;
//! - [`entries`]: where one can come in while players are about;
//! - [`unseen`]: what a player can see and where he can be soon;
//! - [`cast`]: where each of a mission's people is when it begins, and where he comes in if the story brings him;
//! - [`posts`]: who holds which post of a site;
//! - [`relief`]: the change of guard at a post;
//! - [`guard`]: where the men of a site belong once their group stays on guard;
//! - [`respawn`]: how soon a dead player comes back;
//! - [`story_clock`]: the match's time as the story counts it;
//! - [`roll_call`]: when the man at a radio asks the groups elsewhere, and which of them does not answer;
//! - [`spots`]: where each stands when several have one point;
//! - [`crowd`]: who lives and who is where, as a condition asks of it;
//! - [`observer`]: the match around a mission at one moment, as the server reckons it;
//! - [`in_play`]: a mission as a match plays it, of the next three;
//! - [`run`]: the story, from what happens in the match to what is to be done for it;
//! - [`tell`]: what the players' panels show of the story;
//! - [`scenes`]: the talk that is open;
//! - [`watch`]: what the players do, as the story hears of it;
//! - [`unmet`]: what a mission can ask for that this server has nobody for yet.

mod bodies;
pub(super) mod story_clock;
mod calm;
mod relief;
pub(super) mod bots;
mod cast;
mod crowd;
mod entries;
mod folder;
mod guard;
pub mod in_play;
#[cfg(test)]
pub(crate) mod meadow;
mod men_in_places;
pub mod observer;
mod posts;
mod respawn;
mod roll_call;
pub mod run;
mod scenes;
pub(super) mod spots;
mod tables;
pub mod tell;
mod unmet;
pub(super) mod unseen;
pub mod watch;
pub mod word;

pub use calm::{Calm, Happens as CalmHappens, Look as CalmLook};
pub use bodies::{Bodies, Entry, News, Presence, Stands, Wave};
pub use cast::{comes_to, goes_to, pairs, posts_at_start, starts_at};
pub use crowd::{Crowd, Somebody};
pub use entries::{APART, Field};
pub use folder::{Missions, Refused};
pub use guard::{Footing, Guards, OnGuard};
pub use men_in_places::MenInPlaces;
pub use posts::{PostTable, Posts, Stand};
pub use relief::{Look as ReliefLook, Reliefs};
pub(crate) use respawn::comes_back_after;
pub use roll_call::{Asked, Radio, RollCalls, Said};
pub(crate) use tables::sound_of_bell;
pub use tables::{Unfit, laid_at_the_start, life_at, tables_of};
