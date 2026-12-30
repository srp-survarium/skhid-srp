//! Who is in a room.
use super::super::ids::{AccountId, Grade};
use super::super::ranking::Row;
use super::fields::{Fields, read};
use super::terms::{Fit, SquadMark};
use ui_model::rooms::Key;
use ui_model::{Fault, Reply};

/// The most a room has: two sides of 10.
pub(super) const MOST: usize = 20;

/// A member's place in its room's list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Place(pub(super) u8);

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Member {
    pub grade: Grade,
    /// The room's first member. Only a private room's owner has a say.
    pub owner: bool,
    pub me: bool,
    pub in_match: bool,
    pub fit: Fit,
    /// Its game is gone for now: its place is kept about 90 s.
    pub away: bool,
    pub squad: Option<SquadMark>,
    pub name: String,
}

impl Member {
    /// The fields both lists of members begin with.
    pub(super) fn parse(place: usize, fields: &mut Fields<'_>) -> Reply<Self> {
        fields.known(place)?;
        Ok(Self {
            grade: fields.grade()?,
            owner: fields.flag()?,
            me: fields.flag()?,
            in_match: fields.flag()?,
            fit: fields.fit()?,
            away: fields.flag()?,
            squad: None,
            name: String::new(),
        })
    }
}

/// A member as anyone looking at the list is told of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Listed {
    pub member: Member,
    pub account: AccountId,
}

/// The members of a listed room or of the player's own, their names whole.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Members {
    pub key: Key,
    members: Vec<Listed>,
}

impl Members {
    /// `S1;G;<key>;<members>`, then two rows a member: its facts, and its
    /// name alone.
    pub(super) fn parse(head: &str, rows: &[Row]) -> Reply<Self> {
        let (key, count) = read(head, "S1;G;", |f| Ok((f.key()?, f.number::<usize>()?)))?;
        let (pairs, []) = rows.as_chunks::<2>() else {
            return Err(Fault::Argument);
        };
        if pairs.len() != count || count > MOST {
            return Err(Fault::Argument);
        }
        let member = |(place, [facts, name]): (usize, &[Row; 2])| {
            read(&facts.line, "P;", |fields| {
                let mut member = Member::parse(place, fields)?;
                // Its side was here. It is told to nobody since 2026-11-13.
                fields.known(0)?;
                let account = fields.account()?;
                member.squad = SquadMark::of(fields.number()?)?;
                member.name = name.line.clone();
                Ok(Listed { member, account })
            })
        };
        Ok(Self {
            key,
            members: pairs.iter().enumerate().map(member).collect::<Reply<_>>()?,
        })
    }

    pub fn all(&self) -> impl Iterator<Item = (Place, &Listed)> {
        (0..).map(Place).zip(&self.members)
    }

    pub(super) fn at(&self, place: Place) -> Option<&Listed> {
        self.members.get(usize::from(place.0))
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::{Answer, tests::parse};
    use super::*;

    const PLACE: u32 = 2_060_300_000;

    /// `a_member_list_gives_each_account_and_whole_name_and_no_side` of the
    /// server.
    const ROWS: [&str; 5] = [
        "S1;G;42;2",
        "P;0;7;1;0;1;2;1;0;5;2",
        "a;b",
        "P;1;7;0;0;0;0;0;0;6;0",
        "Bob",
    ];

    #[test]
    fn a_member_has_an_account_and_its_whole_name() {
        let Ok(Answer::Members(told)) = parse(PLACE, &ROWS) else {
            panic!()
        };
        assert_eq!(told.key.get(), 42);
        let first = Listed {
            member: Member {
                grade: Grade::new(7),
                owner: true,
                me: false,
                in_match: true,
                fit: Fit::Gear,
                away: true,
                squad: SquadMark::of(2).unwrap(),
                name: "a;b".to_owned(),
            },
            account: AccountId(5),
        };
        assert_eq!(told.at(Place(0)), Some(&first));
        let bob = told.at(Place(1)).unwrap();
        assert_eq!((&*bob.member.name, bob.member.squad), ("Bob", None));
        assert_eq!(told.at(Place(2)), None);
        // A room that is gone.
        let Ok(Answer::Members(gone)) = parse(PLACE, &["S1;G;42;0"]) else {
            panic!()
        };
        assert_eq!(gone.all().count(), 0);
    }

    #[test]
    fn a_list_that_is_not_whole_is_refused() {
        for rows in [
            &ROWS[..4],
            &ROWS[..3],
            &["S1;G;42;1", "P;1;7;1;0;1;2;1;0;5;2", "Bob"],
            &["S1;G;42;1", "P;0;7;1;0;1;2;1;0;5", "Bob"],
            &["S1;G;42;1", "P;0;7;1;0;1;3;1;0;5;2", "Bob"],
            &["S1;G;42;1", "P;0;7;1;0;1;2;1;0;5;11", "Bob"],
            &["S1;G;0;0"],
        ] {
            assert_eq!(parse(PLACE, rows).err(), Some(Fault::Argument), "{rows:?}");
        }
    }
}
