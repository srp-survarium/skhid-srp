//! Calls to the clan's windows, and to the one of its team.
use super::super::dialogs::message::NameCheck;
use super::super::ids::{AccountId, Level, Silver};
use super::super::wire::{Fields, flag, one, rows, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// What the player is to a clan.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Standing {
    None,
    /// Founds one.
    Founder,
    /// Asked to help found one.
    Invited,
    Member,
    Commander,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Assent {
    Accepted,
    Refused,
    Waiting,
}

/// A rank's place in the list, from 0 (0x2A0DDA).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct RankId(pub u32);

/// A rank's name. A default one's is the end of a text's key.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum RankName {
    Default(String),
    Own(String),
}

impl RankName {
    fn new(default: bool, name: String) -> Self {
        if default {
            Self::Default(name)
        } else {
            Self::Own(name)
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Member {
    pub account: AccountId,
    pub name: String,
    pub rank: RankName,
    pub level: Level,
    /// Where they are, in the game's words.
    pub status: String,
    pub online: bool,
}

/// One call carries both lists. Which it is follows the player's standing,
/// and shows in the rows; an empty one says nothing of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum People {
    Nobody,
    /// Those asked to help found the clan.
    Asked(Vec<(String, Assent)>),
    Members(Vec<Member>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Rights {
    pub invite: bool,
    pub kick: bool,
    pub change_ranks: bool,
    pub daily_message: bool,
    pub lead_team: bool,
}

impl Rights {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            invite: row.flag("invite_permission")?,
            kick: row.flag("kick_permission")?,
            change_ranks: row.flag("change_rank_permission")?,
            daily_message: row.flag("daily_message_permission")?,
            lead_team: row.flag("battle_commander_permission")?,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Rank {
    pub id: RankId,
    pub name: RankName,
    pub rights: Rights,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Progress {
    pub from: u32,
    pub to: u32,
    pub now: u32,
    pub most_members: u32,
    pub level: Level,
}

/// A player's part in the clan's team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Role {
    Commander,
    Soldier,
    Reserve,
    /// Asked to be let in.
    Applicant,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Teammate {
    pub name: String,
    pub role: Role,
    pub ready: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Standing(Standing),
    Name {
        name: String,
        tag: String,
    },
    People(People),
    Progress(Progress),
    Rights(Rights),
    Ranks {
        ranks: Vec<Rank>,
        /// One more may be made.
        room: bool,
    },
    /// The clan's message of the day.
    Daily(String),
    MayReserve(bool),
    MayRegister(bool),
    Paid(bool),
    /// Who agreed, of how many it takes.
    Ready {
        ready: u32,
        needed: u32,
    },
    Collected(Silver),
    Cost(Silver),
    NameChecked(NameCheck),
    TagChecked(NameCheck),
    Team(Vec<Teammate>),
    /// An invitation to the team was accepted.
    TeamJoined,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_clan_window_state" => Ok(Self::Standing(match uint(one(args)?)? {
                0 => Standing::None,
                1 => Standing::Founder,
                2 => Standing::Invited,
                3 => Standing::Member,
                4 => Standing::Commander,
                _ => return Err(Fault::Argument),
            })),
            "set_clan_name" => match args {
                [name, tag] => Ok(Self::Name {
                    name: text(name)?,
                    tag: text(tag)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_clan_players_list" => People::read(one(args)?).map(Self::People),
            "set_clan_progress" => match args {
                [from, to, now, most_members, level] => Ok(Self::Progress(Progress {
                    from: uint(from)?,
                    to: uint(to)?,
                    now: uint(now)?,
                    most_members: uint(most_members)?,
                    level: Level(uint(level)?),
                })),
                _ => Err(Fault::Argument),
            },
            "set_clan_manage_permissions" => {
                Rights::read(&Fields::of(one(args)?)?).map(Self::Rights)
            }
            "set_clan_ranks" => match args {
                [ranks, room] => Ok(Self::Ranks {
                    ranks: rows(ranks, |row| {
                        Ok(Rank {
                            id: RankId(row.uint("id")?),
                            name: RankName::new(row.flag("default")?, row.text("name")?),
                            rights: Rights::read(row)?,
                        })
                    })?,
                    room: flag(room)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_clan_daily_message" => Ok(Self::Daily(text(one(args)?)?)),
            "set_clan_reservation_enabled" => Ok(Self::MayReserve(flag(one(args)?)?)),
            "set_clan_creation_enabled" => Ok(Self::MayRegister(flag(one(args)?)?)),
            "set_clan_registration_paid" => Ok(Self::Paid(flag(one(args)?)?)),
            "set_clan_ready_players" => match args {
                [ready, needed] => Ok(Self::Ready {
                    ready: uint(ready)?,
                    needed: uint(needed)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_clan_creation_money_collected" => Ok(Self::Collected(Silver(uint(one(args)?)?))),
            "set_clan_creation_cost" => Ok(Self::Cost(Silver(uint(one(args)?)?))),
            "handle_clan_name_validation" => NameCheck::read(args).map(Self::NameChecked),
            "handle_clan_abbreviation_validation" => NameCheck::read(args).map(Self::TagChecked),
            "fill_clan_team" => rows(one(args)?, |row| {
                Ok(Teammate {
                    name: row.text("name")?,
                    role: match row.uint("status")? {
                        0 => Role::Commander,
                        1 => Role::Soldier,
                        2 => Role::Reserve,
                        3 => Role::Applicant,
                        _ => return Err(Fault::Argument),
                    },
                    ready: row.flag("ready")?,
                })
            })
            .map(Self::Team),
            // Never with `false`, 0x2A1925.
            "show_clan_match_window" if args == [Value::Bool(true)] => Ok(Self::TeamJoined),
            "show_clan_match_window" => Err(Fault::Argument),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

impl People {
    fn read(value: &Value) -> Reply<Self> {
        let Value::List(items) = value else {
            return Err(Fault::Argument);
        };
        let Some(first) = items.first() else {
            return Ok(Self::Nobody);
        };
        if Fields::of(first)?.optional("id", uint)?.is_some() {
            rows(value, |row| {
                Ok(Member {
                    account: AccountId(row.uint("id")?),
                    name: row.text("name")?,
                    rank: RankName::new(row.flag("default_rank")?, row.text("rank")?),
                    level: Level(row.uint("level")?),
                    status: row.text("status")?,
                    online: row.flag("online")?,
                })
            })
            .map(Self::Members)
        } else {
            rows(value, |row| {
                let reply = match row.uint("status")? {
                    0 => Assent::Accepted,
                    1 => Assent::Refused,
                    2 => Assent::Waiting,
                    _ => return Err(Fault::Argument),
                };
                Ok((row.text("name")?, reply))
            })
            .map(Self::Asked)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object, with};
    use super::*;

    fn member() -> Value {
        object([
            ("name", "Stalker".into()),
            ("id", 77u32.into()),
            ("rank", "commander".into()),
            ("default_rank", true.into()),
            ("level", 20u32.into()),
            ("status", "In the lobby".into()),
            ("online", true.into()),
        ])
    }

    fn people(rows: Vec<Value>) -> Reply<People> {
        match Message::parse("set_clan_players_list", &[Value::List(rows)])? {
            Message::People(people) => Ok(people),
            other => panic!("{other:?}"),
        }
    }

    /// 0x2A03A5 and 0x2A083B send different rows by one name.
    #[test]
    fn the_founders_and_the_members_come_by_one_call() {
        let asked = |status: u32| object([("name", "Bandit".into()), ("status", status.into())]);
        assert_eq!(
            people(vec![asked(2)]),
            Ok(People::Asked(vec![("Bandit".into(), Assent::Waiting)]))
        );
        assert_eq!(people(vec![asked(3)]), Err(Fault::Argument));
        assert_eq!(people(vec![]), Ok(People::Nobody));
        let Ok(People::Members(members)) = people(vec![member()]) else {
            panic!()
        };
        assert_eq!(members[0].rank, RankName::Default("commander".into()));
        assert_eq!(people(vec![member(), asked(0)]), Err(Fault::Argument));
        for name in ["name", "rank", "default_rank", "level", "status", "online"] {
            assert!(people(vec![with(&member(), name, None)]).is_err(), "{name}");
        }
    }

    #[test]
    fn a_rank_has_rights_and_a_name_of_its_own_or_not() {
        let rank = object([
            ("id", 3u32.into()),
            ("name", "Scouts".into()),
            ("default", false.into()),
            ("invite_permission", true.into()),
            ("kick_permission", false.into()),
            ("change_rank_permission", false.into()),
            ("daily_message_permission", false.into()),
            ("battle_commander_permission", true.into()),
        ]);
        let parse = |rank: &Value| {
            Message::parse(
                "set_clan_ranks",
                &[Value::List(vec![rank.clone()]), true.into()],
            )
        };
        needs_every_member(&rank, parse);
        let Ok(Message::Ranks { ranks, room }) = parse(&rank) else {
            panic!()
        };
        assert_eq!(ranks[0].name, RankName::Own("Scouts".into()));
        assert!(room && ranks[0].rights.invite && !ranks[0].rights.kick);
    }

    #[test]
    fn scalars_are_taken_with_their_types_only() {
        assert_eq!(
            Message::parse("set_clan_window_state", &[4u32.into()]),
            Ok(Message::Standing(Standing::Commander))
        );
        assert_eq!(
            Message::parse("show_clan_match_window", &[true.into()]),
            Ok(Message::TeamJoined)
        );
        for (name, args) in [
            ("set_clan_window_state", vec![5u32.into()]),
            ("show_clan_match_window", vec![]),
            ("show_clan_match_window", vec![false.into()]),
            ("set_clan_progress", vec![1u32.into(); 4]),
            ("set_clan_ready_players", vec![1u32.into()]),
            ("set_clan_registration_paid", vec![1u32.into()]),
            ("set_clan_name", vec!["Vega".into()]),
        ] {
            assert_eq!(Message::parse(name, &args), Err(Fault::Argument), "{name}");
        }
    }
}
