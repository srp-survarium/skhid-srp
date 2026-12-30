//! What the game tells the notifications.
//!
//! `add_important_message` and `show_system_message` each carry several
//! things apart by a type. `message.rs` of the lobby splits them; this
//! file reads the ones that are notifications.
use super::super::ids::{Faction, Level, MatchId, Silver};
use super::super::missions::message::Mission;
use super::super::wire::{Fields, Line, one};
use super::notice::{Ended, NewLevel, NewRank, PastMission, Referral};
use crate::Value;
use std::num::NonZeroU64;
use ui_model::{Fault, Reply};

/// Why a replay will not come.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NoReplay {
    NotRecorded,
    Gone,
    NotYours,
    OldGame,
    Incompatible,
    Busy,
    Failed,
    Off,
}

/// How far the replay asked for is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Replay {
    /// It is being made: its place in the line, 1 the one made now.
    Preparing(Option<NonZeroU64>),
    /// Bytes to download.
    Ready(u64),
    Not(NoReplay),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    /// A text styled by the game, `<white>...</white>`: the clan was
    /// disbanded, 0x272F37, and nothing else.
    Plain(String),
    Rank(NewRank),
    Referral(Referral),
    Level(NewLevel),
    Mission(PastMission),
    /// Of the match whose replay was asked last.
    Replay {
        id: MatchId,
        replay: Replay,
    },
    /// The server has no ask of the player's.
    NoReplayAsked,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "add_notification" => Fields::of(one(args)?)?.text("label").map(Self::Plain),
            _ => Err(Fault::UnknownMethod),
        }
    }

    /// `R1;<status>;<match in hex>;<number>`, the server's `replay_answer`.
    pub fn replay(line: &str) -> Reply<Self> {
        let mut line = Line::after(line, "R1")?;
        let status = line.word()?;
        let id = u32::from_str_radix(line.word()?, 16).map_err(|_| Fault::Argument)?;
        let number: u64 = line.number()?;
        line.end()?;
        let replay = match status {
            "none" => return Ok(Self::NoReplayAsked),
            "preparing" => Replay::Preparing(NonZeroU64::new(number)),
            "ready" => Replay::Ready(number),
            "not_recorded" => Replay::Not(NoReplay::NotRecorded),
            "gone" => Replay::Not(NoReplay::Gone),
            "not_yours" => Replay::Not(NoReplay::NotYours),
            "old_game" => Replay::Not(NoReplay::OldGame),
            "incompatible" => Replay::Not(NoReplay::Incompatible),
            "busy" => Replay::Not(NoReplay::Busy),
            "failed" => Replay::Not(NoReplay::Failed),
            "off" => Replay::Not(NoReplay::Off),
            _ => return Err(Fault::Argument),
        };
        let id = MatchId(id);
        Ok(Self::Replay { id, replay })
    }

    /// Type 2 of `add_important_message`, 0x226777.
    pub fn rank(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self::Rank(NewRank {
            faction: row.read("faction_id", Faction::read)?,
            rank: row.uint("level")?,
            text: row.text("message_body")?,
        }))
    }

    /// Type 6, 0x226B0E.
    pub fn referral(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self::Referral(Referral {
            nickname: row.text("nickname")?,
            level: Level(row.uint("level")?),
            reward: Silver(row.uint("reward")?),
        }))
    }

    /// Type 8, 0x226D1E.
    pub fn level(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self::Level(NewLevel {
            level: Level(row.uint("skill_level")?),
            silver: Some(row.uint("reward_amount")?)
                .filter(|&silver| silver > 0)
                .map(Silver),
        }))
    }

    /// `quest_message` of `show_system_message`, 0x28E8E1.
    pub fn mission(row: &Fields<'_>) -> Reply<Self> {
        let mission = Mission::read(row)?;
        Ok(Self::Mission(PastMission {
            title: mission.title,
            ended: match row.uint("status")? {
                2 => Ended::Completed,
                3 => Ended::Failed,
                _ => return Err(Fault::Argument),
            },
            icon: mission.icon,
            faction: mission.faction,
            rewards: mission.rewards,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::missions::message::tests::mission_row;
    use super::super::super::wire::tests::{object, with};
    use super::*;

    #[test]
    fn a_line_is_the_label_of_its_object() {
        let line = object([("label", "<white>Saved</white>".into())]);
        assert_eq!(
            Message::parse("add_notification", &[line]),
            Ok(Message::Plain("<white>Saved</white>".into()))
        );
        assert_eq!(
            Message::parse("add_notification", &["Saved".into()]),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn a_level_without_silver_says_so() {
        let read = |silver: u32| {
            let row = object([
                ("type", 8u32.into()),
                ("skill_level", 14u32.into()),
                ("reward_type", 2u32.into()),
                ("reward_id", 0u32.into()),
                ("reward_amount", silver.into()),
            ]);
            Message::level(&Fields::of(&row)?)
        };
        let level = |silver| {
            Ok(Message::Level(NewLevel {
                level: Level(14),
                silver,
            }))
        };
        assert_eq!(read(3000), level(Some(Silver(3000))));
        assert_eq!(read(0), level(None));
    }

    #[test]
    fn a_mission_ends_done_or_failed() {
        let read = |status: u32| {
            let row = with(&mission_row(), "status", Some(status.into()));
            Message::mission(&Fields::of(&row)?)
        };
        let Ok(Message::Mission(mission)) = read(3) else {
            panic!()
        };
        assert_eq!(
            (mission.title.as_str(), mission.ended),
            ("Two wins", Ended::Failed)
        );
        assert_eq!(read(0), Err(Fault::Argument));
    }

    /// Lines of the server's `replay_answer`.
    #[test]
    fn a_replay_is_made_ready_or_will_not_come() {
        let read = |line| Message::replay(line);
        let replay = |id, replay| {
            Ok(Message::Replay {
                id: MatchId(id),
                replay,
            })
        };
        assert_eq!(
            read("R1;ready;0000002a;1048576"),
            replay(42, Replay::Ready(1_048_576))
        );
        assert_eq!(
            read("R1;preparing;0000002a;0"),
            replay(42, Replay::Preparing(None))
        );
        assert_eq!(read("R1;none;00000000;0"), Ok(Message::NoReplayAsked));
        for bad in [
            "R1;prepare",
            "R1;ready;xyz;1",
            "R1;ready;2a",
            "R1;soon;2a;0",
        ] {
            assert_eq!(read(bad), Err(Fault::Argument), "{bad}");
        }
    }
}
