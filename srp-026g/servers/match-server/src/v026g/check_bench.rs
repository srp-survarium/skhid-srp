//! The server's whole upload check ([`super::world_validation::check`],
//! late-joiner retries included) of a match as its 0xE4 gave it, for
//! `examples/world_check_bench.rs`: a recording's uploads timed and judged
//! offline as the match thread does.
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::match_msgs::static_info::{MatchOptions, OptionsBeyond, StaticInfo, StaticInfoError};

use super::beyond::Beyond;
use super::registry::Formed;
use super::world_validation::Roster;

/// A match as the server holds it when an upload comes: its roster then,
/// and how many places its first roster had.
pub struct Match {
    formed: Formed,
    /// What its options say it is beyond its mode: what its worlds are checked with.
    told: OptionsBeyond,
}

impl Match {
    /// `options`: the newest 0xE4 the match had sent; `initial_players`: the
    /// places of its first.
    pub fn new(options: &MatchOptions, initial_players: usize) -> Result<Self, StaticInfoError> {
        let info = StaticInfo::new(options, Dictionary::shared())?;
        let formed = Formed {
            match_id: options.match_id,
            played: survarium::v026g::twist::Played::plain(options.map),
            match_level: options.match_level,
            places: Vec::new(),
            profiles: options.players.clone(),
            score_weights: options.score_weights,
            info,
            translated: Default::default(),
            formed_at: std::time::Instant::now(),
            replay_id: session::v026g::replays::ReplayId::new(
                options.match_id,
                std::time::SystemTime::now(),
            ),
            growing_roster: false,
            initial_players,
            // Its kind as far as the options say it: a private room's (the
            // entry its rebuilt 0xE4s keep) or any other.
            kind: match options.privacy {
                survarium::v026g::match_msgs::static_info::Privacy::PrivateRoom => {
                    session::v026g::match_kind::MatchKind::PrivateRoom
                }
                survarium::v026g::match_msgs::static_info::Privacy::Public => {
                    session::v026g::match_kind::MatchKind::Normal
                }
            },
            // It takes nobody: a recording's uploads alone.
            bot_fill: None,
            room_minimum: None,
            // Keeper's draw gives a late joiner's kits (registry::Formed::keeper); the bench only
            // checks uploads, whose profiles carry the match's draw already.
            keeper: survarium::v026g::keeper::draw(0),
            equipment: super::registry::Equipment::AsPlayed,
            // It plays no match: the options say what its worlds carry ([`Self::check`]).
            beyond: Beyond::Plain,
        };
        Ok(Self { formed, told: options.kind.clone() })
    }

    /// The upload `body` of item time `time`, the world of `places` places
    /// (20 in a match that lets players in late): `Err` with the line the
    /// server logs of a refusal.
    pub fn check(&self, body: &[u8], time: u32, places: usize) -> Result<(), String> {
        let roster = Roster { kind: self.told.world(), ..Roster::of(&self.formed) };
        super::world_validation::check(body, time, places, roster).map_err(|r| r.to_string())
    }
}
