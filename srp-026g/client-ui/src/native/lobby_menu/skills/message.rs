//! Calls about the skills.
use super::super::ids::{BranchId, SkillId};
use super::super::wire::{list, narrow, one, rows, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

/// A skill's place in its tree.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Skill {
    pub id: SkillId,
    pub branch: BranchId,
    /// Points the tree must hold before it may be taken.
    pub branch_points: u32,
    pub ranks: u8,
    pub name: String,
    /// What it does at each rank, from none taken.
    pub effects: Vec<String>,
    pub icon: u32,
    pub column: u32,
    pub row: u32,
    /// Skills that cannot be had with it.
    pub excludes: Vec<SkillId>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Branch {
    pub id: BranchId,
    pub points: u32,
    pub total: u32,
    pub name: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    Tree(Vec<Skill>),
    /// The ranks of the build worn.
    Ranks(Vec<(SkillId, u8)>),
    Branches(Vec<Branch>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "fill_skills_properties" => rows(one(args)?, |row| {
                Ok(Skill {
                    id: SkillId(row.uint("id")?),
                    branch: BranchId(row.uint("branch")?),
                    branch_points: row.uint("branch_points")?,
                    ranks: row.read("max_value", narrow)?,
                    name: row.text("name")?,
                    effects: row.read("description_2", |value| list(value, text))?,
                    icon: row.uint("icon")?,
                    column: row.uint("column")?,
                    row: row.uint("row")?,
                    excludes: row.read("antiskills", |value| {
                        list(value, |id| uint(id).map(SkillId))
                    })?,
                })
            })
            .map(Self::Tree),
            "fill_skills" => rows(one(args)?, |row| {
                Ok((SkillId(row.uint("id")?), row.read("value", narrow)?))
            })
            .map(Self::Ranks),
            // The game makes each row an Array and gives it members, which
            // `Payload::records` has made an object of.
            "fill_skills_progress" => rows(one(args)?, |row| {
                Ok(Branch {
                    id: BranchId(row.uint("id")?),
                    points: row.uint("points")?,
                    total: row.uint("total_points")?,
                    name: row.text("name")?,
                })
            })
            .map(Self::Branches),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::{needs_every_member, object};
    use super::*;

    /// A skill of `lobby_skill_picker`, as 0x223A70 writes it.
    #[test]
    fn a_skill_is_a_place_in_a_tree() {
        let skill = object([
            ("id", 201u32.into()),
            ("branch", 1u32.into()),
            ("max_value", 1u32.into()),
            ("name", "Skill 201".into()),
            ("description_2", Value::List(vec!["0".into(), "1".into()])),
            ("icon", 1u32.into()),
            ("column", 1u32.into()),
            ("row", 1u32.into()),
            ("antiskills", Value::List(vec![202u32.into()])),
            ("branch_points", 0u32.into()),
        ]);
        let parse = |skill: &Value| {
            Message::parse(
                "fill_skills_properties",
                &[Value::List(vec![skill.clone()])],
            )
        };
        needs_every_member(&skill, parse);
        let Ok(Message::Tree(tree)) = parse(&skill) else {
            panic!()
        };
        assert_eq!(tree[0].excludes, [SkillId(202)]);
        assert_eq!(tree[0].effects.len(), 2);
    }

    /// The row of `skill_rows`.
    #[test]
    fn a_branch_has_points_of_a_total() {
        let row = object([
            ("id", 0u32.into()),
            ("points", 3u32.into()),
            ("total_points", 12u32.into()),
            ("name", "Стрільба".into()),
        ]);
        let parse =
            |row: &Value| Message::parse("fill_skills_progress", &[Value::List(vec![row.clone()])]);
        needs_every_member(&row, parse);
        let Ok(Message::Branches(branches)) = parse(&row) else {
            panic!()
        };
        assert_eq!((branches[0].points, branches[0].total), (3, 12));
        let ranks = object([("id", 101u32.into()), ("value", 5u32.into())]);
        assert_eq!(
            Message::parse("fill_skills", &[Value::List(vec![ranks])]),
            Ok(Message::Ranks(vec![(SkillId(101), 5)]))
        );
    }
}
