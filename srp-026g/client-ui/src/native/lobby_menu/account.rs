//! The account as every part reads it: who the player is, the silver, the
//! experience, the gear's grade and what they are to a clan.

pub(crate) mod message;

use super::clan::message::{Message as Clan, Standing};
use super::ids::{Grade, Silver};
use super::message::Message;
use message::{Character, Message as Own};

/// `None` of each until the game says it, at the sign-in.
#[derive(Default)]
pub(crate) struct Account {
    name: Option<String>,
    silver: Option<Silver>,
    character: Option<Character>,
    gear: Option<Grade>,
    clan: Option<Standing>,
    /// The clan's, or an empty one without a clan. It and the standing come
    /// by two calls, in any order.
    tag: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Change {
    /// The name before, by which the kept reports call the player.
    Name(Option<String>),
    Silver,
    Character,
    Gear,
    /// The standing or the tag.
    Clan,
}

fn set<T: PartialEq>(held: &mut T, told: T, change: Change) -> Option<Change> {
    let new = *held != told;
    *held = told;
    new.then_some(change)
}

impl Account {
    /// `None` when it says nothing new. A sign-in is told by its message.
    pub fn told(&mut self, message: &Message) -> Option<Change> {
        match message {
            Message::Account(Own::Name(name)) => {
                let before = self.name.clone();
                set(&mut self.name, Some(name.clone()), Change::Name(before))
            }
            Message::Account(Own::Silver(silver)) => {
                set(&mut self.silver, Some(*silver), Change::Silver)
            }
            Message::Account(Own::Character(character)) => {
                set(&mut self.character, Some(*character), Change::Character)
            }
            Message::Account(Own::Gear(grade)) => set(&mut self.gear, Some(*grade), Change::Gear),
            Message::Clan(Clan::Standing(standing)) => {
                set(&mut self.clan, Some(*standing), Change::Clan)
            }
            Message::Clan(Clan::Name { tag, .. }) => set(&mut self.tag, tag.clone(), Change::Clan),
            _ => None,
        }
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The name as the top bar shows it, a clan's member with the tag.
    pub fn full_name(&self) -> Option<String> {
        let name = self.name()?;
        Some(if self.in_clan() && !self.tag.is_empty() {
            format!("[{}] {name}", self.tag)
        } else {
            name.to_owned()
        })
    }

    /// The server's silver, without what is bought and not answered yet.
    pub fn silver(&self) -> Option<Silver> {
        self.silver
    }

    pub fn character(&self) -> Option<Character> {
        self.character
    }

    /// The grade of the gear worn.
    pub fn gear(&self) -> Option<Grade> {
        self.gear
    }

    pub fn clan(&self) -> Option<Standing> {
        self.clan
    }

    /// Of a clan that is founded.
    pub fn in_clan(&self) -> bool {
        matches!(self.clan, Some(Standing::Member | Standing::Commander))
    }
}

#[cfg(test)]
mod tests {
    use super::super::wire::tests::object;
    use super::*;
    use crate::Value;

    /// A sign-in in the game's order: 0x223840 the name and the silver,
    /// 0x224420 the character, 0x228E60 the gear, 0x2A1063 the clan.
    #[test]
    fn a_sign_in_fills_the_account_and_a_repeat_changes_nothing() {
        let mut account = Account::default();
        let mut told = |name: &str, args: &[Value]| {
            let change = account.told(&Message::parse(name, args).unwrap());
            (change, account.full_name())
        };
        let name = |text: &str| Some(text.to_owned());
        let wolf: [Value; 1] = ["Wolf".into()];
        assert_eq!(
            told("set_account_name", &wolf),
            (Some(Change::Name(None)), name("Wolf"))
        );
        assert_eq!(told("set_account_name", &wolf).0, None);
        let money = object([
            ("generic_money", 47_500u32.into()),
            ("premium_money", 0u32.into()),
        ]);
        assert_eq!(told("set_account_money", &[money]).0, Some(Change::Silver));
        let info = object([
            ("points_available", 2u32.into()),
            ("points_unlocked", 14u32.into()),
            ("experience_current", 1500u32.into()),
            ("experience_next_level", 2000u32.into()),
        ]);
        assert_eq!(told("fill_char_info", &[info]).0, Some(Change::Character));
        let gear = told("set_equipment_level", &[10u32.into()]);
        assert_eq!(gear.0, Some(Change::Gear));

        // The tag shows once the player is in the clan.
        let clan: [Value; 2] = ["Vanguard".into(), "VG".into()];
        let clan = told("set_clan_name", &clan);
        assert_eq!(clan, (Some(Change::Clan), name("Wolf")));
        let member = told("set_clan_window_state", &[3u32.into()]);
        assert_eq!(member, (Some(Change::Clan), name("[VG] Wolf")));
        let renamed = told("set_account_name", &["Fox".into()]);
        assert_eq!(
            renamed,
            (Some(Change::Name(name("Wolf"))), name("[VG] Fox"))
        );
        let left = told("set_clan_window_state", &[0u32.into()]);
        assert_eq!(left, (Some(Change::Clan), name("Fox")));

        assert_eq!(told("set_players_online", &[7u32.into()]).0, None);
        assert_eq!(account.silver(), Some(Silver(47_500)));
        assert_eq!(account.character().unwrap().goal(), 2000);
        assert_eq!(account.gear(), Some(Grade::new(10)));
        assert_eq!(
            (account.clan(), account.in_clan()),
            (Some(Standing::None), false)
        );
    }
}
