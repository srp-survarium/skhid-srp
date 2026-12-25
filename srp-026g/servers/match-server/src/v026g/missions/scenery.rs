//! The things of a mission that lie in its world to be found: which rows of the match's table show each, and what the
//! games are commanded as they are asked for and taken. A thing has a row for its body if it has a model, and one for
//! the specks over it if the players are told where it is.

use mission::words::ShownHow;
use mission::{Drawn, Name};
use mission_rule::{Command, SCENERY, Scenery, SceneryKind, SceneryRow};

use super::tables::{Unfit, row_at};

/// The kind that shows a prop with this model word.
fn kind_of(model: &str) -> Option<SceneryKind> {
    match model {
        "papers" => Some(SceneryKind::Papers),
        "pass" => Some(SceneryKind::Pass),
        "key" => Some(SceneryKind::Key),
        _ => None,
    }
}

/// The specks over a thing that is shown so; none where nothing shows it.
fn specks_of(shown: Option<ShownHow>) -> Option<SceneryKind> {
    match shown {
        Some(ShownHow::Exact) => Some(SceneryKind::SpecksAfar),
        Some(ShownHow::Area) => Some(SceneryKind::SpecksNear),
        Some(ShownHow::Hidden) | None => None,
    }
}

/// A find as the story has it at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Sought<'a> {
    pub name: &'a Name,
    pub is_found: bool,
    /// The task it names is open, or it names none.
    pub is_asked_for: bool,
}

/// The rows of the mission's things, in the order of the finds' names, a thing's body before its specks.
pub fn rows_of(mission: &Drawn) -> Result<Vec<(Name, Scenery)>, Unfit> {
    let mut rows = Vec::new();
    for (name, find) in &mission.finds {
        let Some(named) = find.named() else {
            continue;
        };
        let body = named.model.as_ref().map(|model| {
            let kind = mission.shared.props.get(model).and_then(|prop| kind_of(&prop.model));
            kind.ok_or_else(|| Unfit::Find(name.clone()))
        });
        for kind in body.into_iter().chain(specks_of(named.shown).map(Ok)) {
            let point = row_at(&mission.map, find.place()).ok_or_else(|| Unfit::Find(name.clone()))?;
            rows.push((name.clone(), Scenery { point, kind: kind?, starts_second: false }));
        }
    }
    if rows.len() > usize::from(SCENERY) {
        return Err(Unfit::Finds(rows.len()));
    }
    Ok(rows)
}

/// Which of the rows the games were last told are gone.
#[derive(Debug, Default)]
pub struct LyingThings {
    /// In the order of the rows.
    rows: Vec<Told>,
}

#[derive(Debug)]
struct Told {
    thing: Name,
    /// The row is the specks over the thing, which are there only while it is asked for.
    is_specks: bool,
    is_gone: bool,
}

impl LyingThings {
    /// As the mission begins: every row is there. A mission whose rows do not fit has no tables and no match.
    pub fn of(mission: &Drawn) -> LyingThings {
        let rows = rows_of(mission).unwrap_or_default();
        let told = |(thing, row): (Name, Scenery)| {
            Told { thing, is_specks: row.kind.seen_within().is_some(), is_gone: false }
        };
        LyingThings { rows: rows.into_iter().map(told).collect() }
    }

    /// What the games are to be commanded, now that the story says how the finds stand. One that a restart from a
    /// checkpoint has taken back lies again.
    pub fn turns<'a>(&mut self, finds: impl Iterator<Item = Sought<'a>>) -> Vec<Command> {
        let mut commands = Vec::new();
        for find in finds {
            for (index, row) in self.rows.iter_mut().enumerate() {
                let is_gone = find.is_found || (row.is_specks && !find.is_asked_for);
                if row.thing != *find.name || row.is_gone == is_gone {
                    continue;
                }
                if let Some(at) = u8::try_from(index).ok().and_then(SceneryRow::new) {
                    row.is_gone = is_gone;
                    commands.push(Command::Turn { row: at, turned: is_gone });
                }
            }
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use mission::{Seconds, Text};
    use mission::shared::Prop;
    use mission::words::PropKind;
    use mission::things::{Find, Found, Named};

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The kept mission with these finds, each of a prop with this model word, all at its first point.
    fn with(finds: &[(&str, Option<&str>)]) -> Drawn {
        shown_as(None, finds)
    }

    /// [`with`], and each find with a name shown so.
    fn shown_as(shown: Option<ShownHow>, finds: &[(&str, Option<&str>)]) -> Drawn {
        let mut mission = mission::kept_mission();
        let point = mission.map.points.keys().next().expect("a point").clone();
        mission.finds.clear();
        for &(thing, model) in finds {
            let what = match model {
                Some(word) => {
                    let prop = Prop { kind: PropKind::Find, model: word.to_owned(), lies: None };
                    mission.shared.props.insert(name(word), prop);
                    let title = Text::read(thing).expect("a text");
                    Found::Key(Named { title, model: Some(name(word)), task: None, shown })
                }
                None => Found::Stash,
            };
            mission.finds.insert(name(thing), Find { at: vec![point.clone()], seconds: Seconds(1.0), what });
        }
        let level = mission.head.difficulties.first().expect("a level").clone();
        mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
    }

    #[test]
    fn a_find_with_a_model_has_a_row_of_its_kind_in_the_order_of_names_and_a_stash_none() {
        let mission = with(&[("safe", Some("key")), ("archive", Some("papers")), ("cache", None), ("badge", Some("pass"))]);
        let rows = rows_of(&mission).expect("rows");
        let kinds: Vec<_> = rows.iter().map(|(thing, row)| (thing.as_str(), row.kind)).collect();
        assert_eq!(kinds, [("archive", SceneryKind::Papers), ("badge", SceneryKind::Pass), ("safe", SceneryKind::Key)]);
        assert_eq!(rows_of(&with(&[("jar", Some("jam"))])), Err(Unfit::Find(name("jar"))), "no game can show it");
    }

    #[test]
    fn the_games_are_told_once_when_a_thing_is_taken_and_again_when_it_lies_again() {
        let mut lying = LyingThings::of(&with(&[("archive", Some("papers")), ("safe", Some("key"))]));
        let (archive, safe) = (name("archive"), name("safe"));
        let row = SceneryRow::new(1).expect("a row");
        let found = |is_found| {
            [(&archive, false), (&safe, is_found)]
                .map(|(name, is_found)| Sought { name, is_found, is_asked_for: true })
                .into_iter()
        };
        assert_eq!(lying.turns(found(false)), []);
        assert_eq!(lying.turns(found(true)), [Command::Turn { row, turned: true }]);
        assert_eq!(lying.turns(found(true)), []);
        assert_eq!(lying.turns(found(false)), [Command::Turn { row, turned: false }]);
    }

    #[test]
    fn a_thing_that_is_shown_has_specks_while_it_is_asked_for_and_lies() {
        let safe_shown = |shown| shown_as(Some(shown), &[("safe", Some("key"))]);
        for (shown, specks) in [(ShownHow::Exact, SceneryKind::SpecksAfar), (ShownHow::Area, SceneryKind::SpecksNear)] {
            let kinds: Vec<_> = rows_of(&safe_shown(shown)).expect("rows").iter().map(|(_, row)| row.kind).collect();
            assert_eq!(kinds, [SceneryKind::Key, specks]);
        }
        let safe = name("safe");
        let stands = |is_found, is_asked_for| [Sought { name: &safe, is_found, is_asked_for }].into_iter();
        let row = |index| SceneryRow::new(index).expect("a row");
        let mut lying = LyingThings::of(&safe_shown(ShownHow::Area));
        assert_eq!(lying.turns(stands(false, false)), [Command::Turn { row: row(1), turned: true }], "the body stays");
        assert_eq!(lying.turns(stands(false, true)), [Command::Turn { row: row(1), turned: false }]);
        let both = [0, 1].map(|index| Command::Turn { row: row(index), turned: true });
        assert_eq!(lying.turns(stands(true, true)), both);
    }
}
