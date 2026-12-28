//! Who a man of a mission is to the bots.

use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::alert::Kind;
use super::side::{Scope, Treated};
use crate::v026g::registry::BotIdentity;

/// A man of a mission as the bots have to know him from the moment when he has a body.
pub(crate) struct Seated<'a> {
    /// His group's.
    pub(crate) scope: Scope,
    pub(crate) kind: Kind,
    pub(crate) treated: Treated,
    /// No gun is seen on him.
    pub(crate) hides_gun: bool,
    /// As the match armed the place.
    pub(crate) profile: &'a MatchProfile,
    pub(crate) identity: Option<BotIdentity>,
    /// The number of the kit in which he comes. He changes it for no other.
    pub(crate) kit: usize,
    /// Of what is left to chance in him.
    pub(crate) seed: u32,
}
