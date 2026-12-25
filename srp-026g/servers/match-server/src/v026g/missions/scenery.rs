//! The things of a mission that its world shows in one of two states, the things that lie to be found and the lamps,
//! fires and smokes that a step switches: which row of the match's table shows each, what the games are commanded as
//! the story turns them, and where smoke pours.

use mapdata::Vec3;
use mission::things::Effect;
use mission::words::EffectKind;
use mission::{Drawn, Name};
use mission_rule::{Command, SCENERY, Scenery, SceneryKind, SceneryRow};

use super::tables::{Unfit, row_at};
use super::unseen::on_map;

/// What a row of the table shows, by its name among its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneryThing {
    Find(Name),
    Effect(Name),
}

/// The kind that shows a prop with this model word.
fn kind_of(model: &str) -> Option<SceneryKind> {
    match model {
        "papers" => Some(SceneryKind::Papers),
        "pass" => Some(SceneryKind::Pass),
        "key" => Some(SceneryKind::Key),
        _ => None,
    }
}

fn kind_of_effect(effect: EffectKind) -> SceneryKind {
    match effect {
        EffectKind::Lamp => SceneryKind::Lamp,
        EffectKind::Fire => SceneryKind::Fire,
        EffectKind::Smoke => SceneryKind::Smoke,
    }
}

/// The rows of the mission's table: the finds that have a model, then the effects, each in the order of their names.
/// A find's second state is taken, an effect's is off.
pub fn rows_of(mission: &Drawn) -> Result<Vec<(SceneryThing, Scenery)>, Unfit> {
    let mut rows = Vec::new();
    for (name, find) in &mission.finds {
        let Some(model) = find.named().and_then(|named| named.model.as_ref()) else {
            continue;
        };
        let kind = mission.shared.props.get(model).and_then(|prop| kind_of(&prop.model));
        let (point, kind) = row_at(mission, find.place()).zip(kind).ok_or_else(|| Unfit::Find(name.clone()))?;
        let row = Scenery { point, kind, starts_second: false };
        rows.push((SceneryThing::Find(name.clone()), row));
    }
    for (name, &Effect { kind, ref at, on }) in &mission.effects {
        let point = row_at(mission, at).ok_or_else(|| Unfit::Effect(name.clone()))?;
        let row = Scenery { point, kind: kind_of_effect(kind), starts_second: !on };
        rows.push((SceneryThing::Effect(name.clone()), row));
    }
    if rows.len() > usize::from(SCENERY) {
        return Err(Unfit::Scenery(rows.len()));
    }
    Ok(rows)
}

/// Where the mission's smokes pour: those of these effects that are on.
pub fn smokes_at<'a>(mission: &Drawn, effects: impl Iterator<Item = (&'a Name, bool)>) -> Vec<Vec3> {
    let pouring = effects.filter(|&(_, on)| on).filter_map(|(name, _)| mission.effects.get(name));
    let smokes = pouring.filter(|effect| effect.kind == EffectKind::Smoke);
    smokes.map(|smoke| on_map(mission.map.points[&smoke.at].position)).collect()
}

/// A row as the games were last told of it.
#[derive(Debug)]
struct Told {
    shown: SceneryThing,
    starts_second: bool,
    turned: bool,
}

/// Which of the rows the games were last told are turned.
#[derive(Debug, Default)]
pub struct ShownThings {
    /// In the order of the rows.
    rows: Vec<Told>,
    /// How many restarts the story had used then.
    restarts: u32,
}

impl ShownThings {
    /// As the mission begins: no row is turned. A mission whose rows do not fit has no tables and no match.
    pub fn of(mission: &Drawn) -> ShownThings {
        let rows = rows_of(mission).unwrap_or_default().into_iter();
        let rows = rows.map(|(shown, row)| Told { shown, starts_second: row.starts_second, turned: false });
        ShownThings { rows: rows.collect(), restarts: 0 }
    }

    /// What the games are to be commanded, now that the story says which things are in their second state. A restart
    /// has turned every row back in the games, so after one they are told anew.
    pub fn turns(&mut self, restarts: u32, states: impl Iterator<Item = (SceneryThing, bool)>) -> Vec<Command> {
        if restarts != self.restarts {
            self.restarts = restarts;
            self.rows.iter_mut().for_each(|row| row.turned = false);
        }
        let mut commands = Vec::new();
        for (shown, is_second) in states {
            let index = self.rows.iter().position(|row| row.shown == shown);
            let Some((index, row)) = index.zip(index.and_then(|index| SceneryRow::new(u8::try_from(index).ok()?)))
            else {
                continue;
            };
            let told = &mut self.rows[index];
            let turned = is_second != told.starts_second;
            if told.turned != turned {
                told.turned = turned;
                commands.push(Command::Turn { row, turned });
            }
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use mission::shared::Prop;
    use mission::things::{Find, Found, Named};
    use mission::words::PropKind;
    use mission::{Seconds, Text};

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// The kept mission with these finds, each of a prop with this model word, all at its first point.
    fn with(finds: &[(&str, Option<&str>)]) -> Drawn {
        with_both(finds, &[])
    }

    /// The kept mission with these effects, each at its first point, and no finds.
    fn lit(effects: &[(&str, EffectKind, bool)]) -> Drawn {
        with_both(&[], effects)
    }

    fn with_both(finds: &[(&str, Option<&str>)], effects: &[(&str, EffectKind, bool)]) -> Drawn {
        let mut mission = mission::kept_mission();
        let point = mission.map.points.keys().next().expect("a point").clone();
        mission.finds.clear();
        for &(thing, model) in finds {
            let what = match model {
                Some(word) => {
                    let prop = Prop { kind: PropKind::Find, model: word.to_owned(), lies: None };
                    mission.shared.props.insert(name(word), prop);
                    let title = Text::read(thing).expect("a text");
                    Found::Key(Named { title, model: Some(name(word)), task: None })
                }
                None => Found::Stash,
            };
            mission.finds.insert(name(thing), Find { at: vec![point.clone()], seconds: Seconds(1.0), what });
        }
        mission.effects = effects
            .iter()
            .map(|&(effect, kind, on)| (name(effect), Effect { kind, at: point.clone(), on }))
            .collect();
        let level = mission.head.difficulties.first().expect("a level").clone();
        mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
    }

    fn find(word: &str) -> SceneryThing {
        SceneryThing::Find(name(word))
    }

    #[test]
    fn an_effect_has_a_row_after_the_finds_that_begins_as_its_line_says() {
        let mission = lit(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let rows = rows_of(&mission).expect("rows");
        let rows: Vec<_> = rows.iter().map(|(_, row)| (row.kind, row.starts_second)).collect();
        assert_eq!(rows, [(SceneryKind::Fire, false), (SceneryKind::Smoke, true)]);
    }

    #[test]
    fn a_switch_turns_an_effect_from_how_it_began_and_a_restart_is_told_anew() {
        let mission = lit(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let mut shown = ShownThings::of(&mission);
        let states = |fire: bool, mist: bool| {
            [(SceneryThing::Effect(name("fire")), !fire), (SceneryThing::Effect(name("mist")), !mist)].into_iter()
        };
        let row = |row: u8| SceneryRow::new(row).expect("a row");
        assert_eq!(shown.turns(0, states(true, false)), []);
        let both = [Command::Turn { row: row(0), turned: true }, Command::Turn { row: row(1), turned: true }];
        assert_eq!(shown.turns(0, states(false, true)), both);
        assert_eq!(shown.turns(0, states(false, true)), []);
        assert_eq!(shown.turns(1, states(false, true)), both, "the restart had turned them back");
        assert_eq!(shown.turns(1, states(true, true)), [Command::Turn { row: row(0), turned: false }]);
    }

    #[test]
    fn smoke_pours_where_a_smoke_is_on_and_no_fire_or_lamp_does() {
        let mission = lit(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let (fire, mist) = (name("fire"), name("mist"));
        let at = on_map(mission.map.points.values().next().expect("a point").position);
        assert_eq!(smokes_at(&mission, [(&fire, true), (&mist, false)].into_iter()), []);
        assert_eq!(smokes_at(&mission, [(&fire, true), (&mist, true)].into_iter()), [at]);
    }

    #[test]
    fn a_find_with_a_model_has_a_row_of_its_kind_in_the_order_of_names_and_a_stash_none() {
        let mission =
            with(&[("safe", Some("key")), ("archive", Some("papers")), ("cache", None), ("badge", Some("pass"))]);
        let rows = rows_of(&mission).expect("rows");
        let kinds: Vec<_> = rows.iter().map(|(thing, row)| (thing.clone(), row.kind)).collect();
        assert_eq!(
            kinds,
            [
                (find("archive"), SceneryKind::Papers),
                (find("badge"), SceneryKind::Pass),
                (find("safe"), SceneryKind::Key),
            ]
        );
        assert_eq!(rows_of(&with(&[("jar", Some("jam"))])), Err(Unfit::Find(name("jar"))), "no game can show it");
    }

    #[test]
    fn the_games_are_told_once_when_a_thing_is_taken_and_again_when_it_lies_again() {
        let mut lying = ShownThings::of(&with(&[("archive", Some("papers")), ("safe", Some("key"))]));
        let (archive, safe) = (name("archive"), name("safe"));
        let row = SceneryRow::new(1).expect("a row");
        let found =
            |is_found| [(SceneryThing::Find(archive.clone()), false), (SceneryThing::Find(safe.clone()), is_found)].into_iter();
        assert_eq!(lying.turns(0, found(false)), []);
        assert_eq!(lying.turns(0, found(true)), [Command::Turn { row, turned: true }]);
        assert_eq!(lying.turns(0, found(true)), []);
        assert_eq!(lying.turns(0, found(false)), [Command::Turn { row, turned: false }]);
    }
}
