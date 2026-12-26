//! The things of a mission that its world shows in one of two states, as rows of the match's table: first those of the
//! finds that lie to be found (a row for a find that has a model; a stash's body is turned as it is searched, and stays,
//! opened), with what the games are commanded as they are taken; after them the targets
//! that have a model, whole until they are destroyed; [`super::effects`] has the rows after these.

use mapdata::Vec3;
use mission::things::Target;
use mission::{Drawn, Name};
use mission_rule::{Command, PointRow, SCENERY, Scenery, SceneryKind, SceneryRow};

use super::bots::{at, side_of};
use super::tables::{Unfit, row_at};
use crate::v026g::bots::view::SparedThing;

/// The kind that shows a find's prop with this model word: none that fire hurts, which only a target stands as.
fn kind_of(model: &str) -> Option<SceneryKind> {
    SceneryKind::of_model(model).filter(|kind| kind.hit_box().is_none())
}

/// A find as the story has it at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Sought<'a> {
    pub name: &'a Name,
    pub is_found: bool,
}

/// The rows of the mission's finds that have a model, in the order of their names.
pub fn rows_of(mission: &Drawn) -> Result<Vec<(Name, Scenery)>, Unfit> {
    let mut rows = Vec::new();
    for (name, find) in &mission.finds {
        let Some(model) = find.model() else {
            continue;
        };
        let kind = mission.shared.props.get(model).and_then(|prop| kind_of(&prop.model));
        let kind = kind.ok_or_else(|| Unfit::Find(name.clone()))?;
        let point = row_at(mission, find.place()).ok_or_else(|| Unfit::Find(name.clone()))?;
        rows.push((name.clone(), Scenery { point, kind, starts_second: false }));
    }
    if rows.len() > usize::from(SCENERY) {
        return Err(Unfit::Finds(rows.len()));
    }
    Ok(rows)
}

/// The first row that is an effect's: after the finds' and the targets'.
pub(crate) fn first_effect_row(mission: &Drawn) -> usize {
    // A mission whose rows do not fit has no tables and no match.
    rows_of(mission).map_or(0, |rows| rows.len()) + modelled(mission).count()
}

/// A target that the world shows.
pub(crate) struct ShownTarget {
    pub name: Name,
    pub row: SceneryRow,
    /// The middle of its foot.
    pub foot: Vec3,
    /// What the bots of its own side spare: none of a target that is nobody's or that fire does not hurt.
    pub spared: Option<SparedThing>,
}

/// The targets that have a model, in the order of their rows.
fn modelled(mission: &Drawn) -> impl Iterator<Item = (&Name, &Target, &Name)> {
    let targets = mission.targets.iter();
    targets.filter_map(|(name, target)| Some((name, target, target.model.as_ref()?)))
}

fn target_kind(mission: &Drawn, model: &Name) -> Option<SceneryKind> {
    mission.shared.props.get(model).and_then(|prop| SceneryKind::of_model(&prop.model))
}

fn spared(mission: &Drawn, target: &Target, model: &Name, foot: Vec3) -> Option<SparedThing> {
    let of = side_of(&mission.cast, target.of.as_ref()?);
    let hit_box = target_kind(mission, model)?.hit_box().filter(|_| target.fire_life.is_some())?;
    Some(SparedThing { of, foot, radius_m: hit_box.half_width.max(hit_box.half_depth), height_m: hit_box.height })
}

/// The targets that the world shows, with their rows: the finds' rows come before them.
pub(crate) fn shown_targets(mission: &Drawn) -> Vec<ShownTarget> {
    // A mission whose rows do not fit has no tables and no match.
    let lying = rows_of(mission).map_or(0, |rows| rows.len());
    let rows = (0..u8::MAX).filter_map(SceneryRow::new).skip(lying);
    let shown = modelled(mission).zip(rows);
    let of_target = |((name, target, model), row): ((&Name, &Target, &Name), SceneryRow)| {
        let foot = at(&mission.map, &target.at);
        ShownTarget { name: name.clone(), row, foot, spared: spared(mission, target, model, foot) }
    };
    shown.map(of_target).collect()
}

/// The point of a target that is fired at: half way up its box. Its foot, if it is shown by nothing that has one.
pub(crate) fn middle_of(mission: &Drawn, target: &Name) -> Vec3 {
    let target = &mission.targets[target];
    let hit_box = target.model.as_ref().and_then(|model| target_kind(mission, model)?.hit_box());
    at(&mission.map, &target.at) + Vec3::new(0.0, hit_box.map_or(0.0, |hit_box| hit_box.height / 2.0), 0.0)
}

/// The targets' rows of the match's table, in the order of [`shown_targets`].
pub(super) fn target_rows(mission: &Drawn) -> Result<Vec<Scenery>, Unfit> {
    let rows = modelled(mission).map(|(_, target, model)| {
        let kind = target_kind(mission, model).ok_or_else(|| Unfit::Model(model.clone()))?;
        let point: Option<PointRow> = row_at(mission, &target.at);
        let point = point.ok_or_else(|| Unfit::Model(model.clone()))?;
        Ok(Scenery { point, kind, starts_second: false })
    });
    rows.collect()
}

/// Which of the rows the games were last told are gone.
#[derive(Debug, Default)]
pub struct LyingThings {
    /// In the order of the rows.
    rows: Vec<Told>,
    /// The run that the games were told in.
    restarts: u8,
}

#[derive(Debug)]
struct Told {
    thing: Name,
    is_gone: bool,
}

impl LyingThings {
    /// As the mission begins: every row is there. A mission whose rows do not fit has no tables and no match.
    pub fn of(mission: &Drawn) -> LyingThings {
        let rows = rows_of(mission).unwrap_or_default();
        let told = |(thing, _): (Name, Scenery)| Told { thing, is_gone: false };
        LyingThings { rows: rows.into_iter().map(told).collect(), restarts: 0 }
    }

    /// The count of restarts in a world that the match trusts: a restart has turned every row back in the games, also
    /// that of a thing which stays found.
    pub fn seen(&mut self, restarts: u8) {
        if restarts > self.restarts {
            self.restarts = restarts;
            self.rows.iter_mut().for_each(|row| row.is_gone = false);
        }
    }

    /// What the games are to be commanded, now that the story says how the things stand. One that a restart from a
    /// checkpoint has taken back lies again.
    pub fn turns<'a>(&mut self, things: impl Iterator<Item = Sought<'a>>) -> Vec<Command> {
        let mut commands = Vec::new();
        for thing in things {
            for (index, row) in self.rows.iter_mut().enumerate() {
                let is_gone = thing.is_found;
                if row.thing != *thing.name || row.is_gone == is_gone {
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
    use mission::{Mission, Seconds, Text};
    use mission::shared::Prop;
    use mission::words::PropKind;
    use mission::things::{Find, Found, Named};

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The kept mission with these finds, each of a prop with this model word, all at its first point.
    fn with(finds: &[(&str, Option<&str>)]) -> Drawn {
        drawn(|mission, point| {
            for &(thing, model) in finds {
                let what = match model {
                    Some(word) => {
                        let prop = Prop { kind: PropKind::Find, model: word.to_owned(), lies: None };
                        mission.shared.props.insert(name(word), prop);
                        let title = Text::read(thing).expect("a text");
                        Found::Key(Named { title, model: Some(name(word)), task: None, shown: None, within: None })
                    }
                    None => Found::Stash { model: None },
                };
                mission.finds.insert(name(thing), Find { at: vec![point.clone()], seconds: Seconds(1.0), what });
            }
        })
    }

    /// The kept mission without its finds and carried things, as `fill` changes it, given its first point, and then drawn.
    fn drawn(fill: impl FnOnce(&mut Mission, &Name)) -> Drawn {
        let mut mission = mission::kept_mission();
        let point = mission.map.points.keys().next().expect("a point").clone();
        mission.finds.clear();
        mission.carried.clear();
        fill(&mut mission, &point);
        let level = mission.head.difficulties.first().expect("a level").clone();
        mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
    }

    #[test]
    fn a_find_with_a_model_has_a_row_of_its_kind_in_the_order_of_names_and_a_stash_without_one_none() {
        let mission = with(&[("safe", Some("key")), ("archive", Some("papers")), ("cache", None), ("badge", Some("pass"))]);
        let rows = rows_of(&mission).expect("rows");
        let kinds: Vec<_> = rows.iter().map(|(thing, row)| (thing.as_str(), row.kind)).collect();
        assert_eq!(kinds, [("archive", SceneryKind::Papers), ("badge", SceneryKind::Pass), ("safe", SceneryKind::Key)]);
        assert_eq!(rows_of(&with(&[("jar", Some("jam"))])), Err(Unfit::Find(name("jar"))), "no game can show it");
    }

    /// The mission with one stash that is shown by a crate, and one that is something of the map's.
    fn with_stashes() -> Drawn {
        drawn(|mission, point| {
            let prop = Prop { kind: PropKind::Find, model: "stash_crate".to_owned(), lies: None };
            mission.shared.props.insert(name("crate"), prop);
            for (thing, model) in [("boxed", Some(name("crate"))), ("in_the_stove", None)] {
                let what = Found::Stash { model };
                mission.finds.insert(name(thing), Find { at: vec![point.clone()], seconds: Seconds(3.0), what });
            }
        })
    }

    #[test]
    fn a_stash_with_a_model_is_a_crate_without_specks_that_opens_when_it_is_searched_and_stays_open() {
        let mission = with_stashes();
        let kinds: Vec<_> = rows_of(&mission).expect("rows").iter().map(|(_, row)| row.kind).collect();
        assert_eq!(kinds, [SceneryKind::StashCrate]);
        let boxed = name("boxed");
        let stands = |is_done| [Sought { name: &boxed, is_done, is_asked_for: true }].into_iter();
        let turn = |turned| [Command::Turn { row: SceneryRow::new(0).expect("a row"), turned }];
        let mut lying = LyingThings::of(&mission);
        assert_eq!(lying.turns(stands(false)), []);
        assert_eq!(lying.turns(stands(true)), turn(true), "searched: open");
        assert_eq!(lying.turns(stands(true)), []);
        // A restart turns the row back in every game: a stash that stays searched is opened anew.
        lying.seen(1);
        assert_eq!(lying.turns(stands(true)), turn(true));
        assert_eq!(lying.turns(stands(false)), turn(false), "a checkpoint took the search back");
    }

    #[test]
    fn the_games_are_told_once_when_a_thing_is_taken_and_again_when_it_lies_again() {
        let mut lying = LyingThings::of(&with(&[("archive", Some("papers")), ("safe", Some("key"))]));
        let (archive, safe) = (name("archive"), name("safe"));
        let row = SceneryRow::new(1).expect("a row");
        let found = |is_found| {
            [(&archive, false), (&safe, is_found)]
                .map(|(name, is_found)| Sought { name, is_found })
                .into_iter()
        };
        assert_eq!(lying.turns(found(false)), []);
        assert_eq!(lying.turns(found(true)), [Command::Turn { row, turned: true }]);
        assert_eq!(lying.turns(found(true)), []);
        assert_eq!(lying.turns(found(false)), [Command::Turn { row, turned: false }]);
    }

    #[test]
    fn a_thing_found_before_a_restart_is_told_gone_anew_for_the_restart_turned_its_row_back() {
        let mut lying = LyingThings::of(&with(&[("safe", Some("key"))]));
        let safe = name("safe");
        let found = || [Sought { name: &safe, is_found: true }].into_iter();
        let gone = [Command::Turn { row: SceneryRow::new(0).expect("a row"), turned: true }];
        assert_eq!(lying.turns(found()), gone);
        lying.seen(1);
        assert_eq!(lying.turns(found()), gone);
        lying.seen(1);
        assert_eq!(lying.turns(found()), [], "one restart, told once");
    }
}
