//! The lamps, fires, smokes and lying goggles of a mission: the rows of the match's table that show them, and where its smoke pours.

use mapdata::Vec3;
use mission::words::EffectKind;
use mission::{Drawn, Name};
use mission_rule::{Scenery, SceneryKind};

use super::tables::{Unfit, row_at};
use super::unseen::on_map;

fn kind_of(effect: EffectKind) -> SceneryKind {
    match effect {
        EffectKind::Lamp => SceneryKind::Lamp,
        EffectKind::Fire => SceneryKind::Fire,
        EffectKind::Smoke => SceneryKind::Smoke,
        EffectKind::Goggles => SceneryKind::Goggles,
        EffectKind::GogglesBag => SceneryKind::GogglesBag,
        EffectKind::GogglesFirst => SceneryKind::GogglesFirst,
        EffectKind::GogglesBagOpen => SceneryKind::GogglesBagOpen,
    }
}

/// The effects' rows of the match's table, in the order of their names; an effect's second state is off. They come after
/// the finds' and the targets' rows.
pub(super) fn effect_rows(mission: &Drawn) -> Result<Vec<Scenery>, Unfit> {
    let rows = mission.effects.iter().map(|(name, effect)| {
        let point = row_at(mission, &effect.at).ok_or_else(|| Unfit::Effect(name.clone()))?;
        Ok(Scenery { point, kind: kind_of(effect.kind), starts_second: !effect.on })
    });
    rows.collect()
}

/// Where the mission's smokes pour: those of these effects that are on.
pub(crate) fn smokes_at<'a>(mission: &Drawn, effects: impl Iterator<Item = (&'a Name, bool)>) -> Vec<Vec3> {
    let on = effects.filter(|&(_, on)| on).filter_map(|(name, _)| mission.effects.get(name));
    let smokes = on.filter(|effect| effect.kind == EffectKind::Smoke);
    smokes.map(|smoke| on_map(mission.map.points[&smoke.at].position)).collect()
}

/// For tests: the kept mission with these effects, each at its first point, and no finds or targets.
#[cfg(test)]
pub(crate) fn mission_with(effects: &[(&str, EffectKind, bool)]) -> Drawn {
    use mission::things::Effect;

    let mut mission = mission::kept_mission();
    let point = mission.map.points.keys().next().expect("a point").clone();
    // Effects alone are shown.
    mission.finds.clear();
    mission.carried.clear();
    mission.targets.clear();
    let effect = |&(name, kind, on): &(&str, EffectKind, bool)| {
        (Name::new(name).expect("a name"), Effect { kind, at: point.clone(), on })
    };
    mission.effects = effects.iter().map(effect).collect();
    let level = mission.head.difficulties.first().expect("a level").clone();
    mission.for_match(&level, 1).expect("the level").draw(&mut |_, _| 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    #[test]
    fn an_effect_has_a_row_of_its_kind_that_begins_as_its_line_says() {
        let mission = mission_with(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let rows = effect_rows(&mission).expect("rows");
        let rows: Vec<_> = rows.iter().map(|row| (row.kind, row.starts_second)).collect();
        assert_eq!(rows, [(SceneryKind::Fire, false), (SceneryKind::Smoke, true)]);
    }

    #[test]
    fn smoke_pours_where_a_smoke_is_on_and_no_fire_or_lamp_does() {
        let mission = mission_with(&[("fire", EffectKind::Fire, true), ("mist", EffectKind::Smoke, false)]);
        let (fire, mist) = (name("fire"), name("mist"));
        let at = on_map(mission.map.points.values().next().expect("a point").position);
        assert_eq!(smokes_at(&mission, [(&fire, true), (&mist, false)].into_iter()), []);
        assert_eq!(smokes_at(&mission, [(&fire, true), (&mist, true)].into_iter()), [at]);
    }
}
