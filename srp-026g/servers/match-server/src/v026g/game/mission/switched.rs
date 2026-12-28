//! The lamps, fires and smokes of a mission's match: what the games are told as the story switches them.

use mission::{Drawn, Name};
use mission_rule::{Command, SceneryRow};

use crate::v026g::missions::first_effect_row;

#[derive(Debug)]
struct Switched {
    effect: Name,
    row: SceneryRow,
    starts_on: bool,
    /// The games have been told to turn it from how it starts.
    turned: bool,
}

#[derive(Debug, Default)]
pub(super) struct SwitchedEffects {
    /// In the order of the rows.
    effects: Vec<Switched>,
    /// The run that the games were told in.
    restarts: u8,
}

impl SwitchedEffects {
    /// As the mission begins: no row is turned. A mission whose rows do not fit has no tables and no match.
    pub(super) fn of(mission: &Drawn) -> SwitchedEffects {
        let rows = (0..u8::MAX).filter_map(SceneryRow::new).skip(first_effect_row(mission));
        let effects = mission.effects.iter().zip(rows);
        let effects = effects.map(|((name, effect), row)| {
            Switched { effect: name.clone(), row, starts_on: effect.on, turned: false }
        });
        SwitchedEffects { effects: effects.collect(), restarts: 0 }
    }

    /// The count of restarts in a world that the match trusts: a restart has turned every row back in the games.
    pub(super) fn seen(&mut self, restarts: u8) {
        if restarts > self.restarts {
            self.restarts = restarts;
            self.effects.iter_mut().for_each(|effect| effect.turned = false);
        }
    }

    /// What the games are to be commanded, now that the story says which effects are on.
    pub(super) fn turns<'a>(&mut self, states: impl Iterator<Item = (&'a Name, bool)>) -> Vec<Command> {
        let mut commands = Vec::new();
        for (name, is_on) in states {
            let Some(effect) = self.effects.iter_mut().find(|effect| effect.effect == *name) else {
                continue;
            };
            let turned = is_on != effect.starts_on;
            if effect.turned != turned {
                effect.turned = turned;
                commands.push(Command::Turn { row: effect.row, turned });
            }
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use mission::words::EffectKind;

    use super::*;
    use crate::v026g::missions::mission_with_effects;

    #[test]
    fn a_switch_turns_an_effect_from_how_it_began_and_a_restart_is_told_anew() {
        let mission = mission_with_effects(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let mut switched = SwitchedEffects::of(&mission);
        let (fire, mist) = (Name::new("fire").expect("a name"), Name::new("mist").expect("a name"));
        let states = |fire_on, mist_on| [(&fire, fire_on), (&mist, mist_on)].into_iter();
        let row = |row: u8| SceneryRow::new(row).expect("a row");
        assert_eq!(switched.turns(states(true, false)), []);
        let both = [Command::Turn { row: row(0), turned: true }, Command::Turn { row: row(1), turned: true }];
        assert_eq!(switched.turns(states(false, true)), both);
        assert_eq!(switched.turns(states(false, true)), []);
        switched.seen(1);
        assert_eq!(switched.turns(states(false, true)), both, "the restart had turned them back");
        assert_eq!(switched.turns(states(true, true)), [Command::Turn { row: row(0), turned: false }]);
    }
}
