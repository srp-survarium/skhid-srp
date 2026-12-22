//! What the runner sees of the match at one poll: the server's own view, parsed once from the bots' [`MatchView`] and the
//! bots themselves ([`super::hook`]).

use mapdata::Vec3;
use survarium::v026g::loadouts::BotRole;

use super::step::{Camp, Group, Size};
use super::time::At;
use crate::v026g::bots::pools::Pools;
use crate::v026g::bots::reflex::{Gates, LegsWhy};
use crate::v026g::bots::side::{Side, Team};
use crate::v026g::bots::view::{BatteryState, Place};

/// A body in the match, as the world last showed it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Body {
    pub(super) place: Place,
    pub(super) side: Side,
    pub(super) alive: bool,
    pub(super) feet: Vec3,
    /// The body pool, [0, 1].
    pub(super) health: f32,
    pub(super) kills: u32,
    pub(super) deaths: u32,
    pub(super) crouched: bool,
    /// The keys it last pressed (as the world and its inputs show them), its view and its speed over the ground, m/s.
    pub(super) keys: u32,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) speed: f32,
}

/// The human of the match.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Owner {
    pub(super) body: Body,
    /// His health pools as the last world showed them (body, head, legs, hands, pain, infection); none until one has.
    pub(super) pools: Option<Pools>,
}

/// What a bot's reflex is doing: its target, the gates that held its fire at its last tick, and why it took its legs, if it did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mind {
    pub(super) target: Option<Place>,
    pub(super) gates: Gates,
    pub(super) legs: Option<LegsWhy>,
}

/// A server bot in the match.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BotView {
    pub(super) body: Body,
    pub(super) mind: Mind,
    /// The role the server gave the bot (its gear's); none for a bot of no role.
    pub(super) role: Option<BotRole>,
}

/// A line of the server's log about a bot (a [`crate::v026g::bots::Note`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heard {
    pub(super) place: Place,
    pub(super) time: At,
    pub(super) text: String,
}

/// The map's line of sight, for a step to ask whether a point sees another (the bots' own test, a clear line on the bullet mesh).
#[derive(Clone)]
pub(crate) struct Sight(pub(super) std::sync::Arc<mapdata::RayTree>);

impl std::fmt::Debug for Sight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sight")
    }
}

impl PartialEq for Sight {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the match has counted of grenades and traps so far (the counters of the match-end log lines, taken every poll): a step reads a
/// try's change as the difference of the first and the last frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Counters {
    /// What the live grenade list made of the throw keys (`live_grenades::ThrowCounts`).
    pub(super) throws: crate::v026g::bots::live_grenades::ThrowCounts,
    /// What the avoidance of each team's bots counted, by team and by whose grenade it was (`Whose::index`: human, bot, assumed, unread).
    pub(super) avoid: [[crate::v026g::bots::grenade_threat::AvoidStats; 4]; 2],
    /// How the teams' own traps went off.
    pub(super) traps: crate::v026g::bots::trap_know::OwnTrapCounts,
}

/// One poll.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(super) clock: At,
    /// Play has begun (not the start countdown).
    pub(super) playing: bool,
    /// The human in the match; none until he has entered. The runner is for one human: the first.
    pub(super) owner: Option<Owner>,
    /// The server's bots that are in the match, by place.
    pub(super) bots: Vec<BotView>,
    /// Where each battery is.
    pub(super) batteries: Vec<BatteryState>,
    /// What the bots said in this poll.
    pub(super) heard: Vec<Heard>,
    /// The map's line of sight, once the map is built.
    pub(super) sight: Option<Sight>,
    /// The exits of each team's base (`Tactics::exits`: points 30-60 m out on the ways from its spawns toward the other side's), by
    /// team; empty until the map is built.
    pub(super) exits: [Vec<Vec3>; 2],
    /// The grenade and trap counters of the match so far.
    pub(super) counters: Counters,
}

impl Frame {
    /// The bots of `side`, by place.
    pub(super) fn side(&self, side: Camp) -> impl Iterator<Item = &BotView> {
        let owner_side = self.owner.as_ref().map(|o| o.body.side);
        self.bots.iter().filter(move |b| match (side, owner_side) {
            (_, None) => false,
            (Camp::Mates, Some(owner)) => b.body.side == owner,
            (Camp::Enemies, Some(owner)) => b.body.side != owner,
        })
    }

    /// Whether nothing lies between `from` and `to` on the bullet mesh; none until the map is built.
    pub(super) fn clear_line(&self, from: Vec3, to: Vec3) -> Option<bool> {
        self.sight.as_ref().map(|sight| sight.0.visible(from, to))
    }

    /// The share of a bullet's damage of pierce `pierce` that reaches `to` from `from` through the bullet mesh's surfaces (the client's
    /// penetration rule); none until the map is built or for a pierce that is none.
    pub(super) fn damage_share(&self, from: Vec3, to: Vec3, pierce: f32) -> Option<f32> {
        let pierce = mapdata::pierce::Pierce::new(pierce)?;
        Some(self.sight.as_ref()?.0.damage_share(from, to, pierce).value())
    }

    pub(super) fn bot(&self, place: Place) -> Option<&BotView> {
        self.bots.iter().find(|b| b.body.place == place)
    }
}

/// The group a match belongs to: its map, mode and the places of its larger team.
pub(crate) fn group_of(level: u8, mode: u8, sides: &[Side]) -> Group {
    let [first, second] = [Team::First, Team::Second].map(|team| sides.iter().filter(|&&side| side == Side::Team(team)).count());
    let per_team = first.max(second).min(usize::from(u8::MAX)) as u8;
    Group {
        level,
        mode,
        size: Size::PerTeam(per_team),
    }
}
