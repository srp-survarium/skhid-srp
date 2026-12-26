//! A man whose mission gives him an artefact (`artefact=` on his look) presses its quick key in a fight, when the rule says so
//! ([`mission::wielder`]). The game does the rest as for any player who carries it.

use mission::wielder::Moment;
use mission::words::Bark;

use super::super::Bot;
use super::super::pools::own_health;
use super::super::view::PlaceView;

/// `key`: the quick key that fires his artefact, where his kit is known.
pub(super) fn fire(bot: &mut Bot, me: &PlaceView, key: Option<u32>, now: u32) {
    let (Some(when), Some(key)) = (bot.features.alert.kind().artefact, key) else {
        return;
    };
    let moment = Moment {
        now_ms: now,
        fighting: bot.features.alert.fights(),
        health: own_health(bot.features.stock.pools, me.health),
        last_hit_ms: bot.hits.fight_hit_ms,
    };
    if bot.features.alert.wielder.fires(when, &moment) {
        bot.keying.press |= key;
        // For the mission: a man's own remark may wait for it.
        bot.features.alert.says(bot.place, Bark::FiresArtefact, None);
    }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;
    use mission::wielder::REACTS_MS;
    use mission::words::ArtefactWhen;

    use super::*;
    use crate::v026g::bots::alert::Kind;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::tuning::Tuning;
    use crate::v026g::drive::key;

    #[test]
    fn a_man_with_an_artefact_presses_its_key_under_fire_and_tells_the_mission_and_one_without_never_does() {
        let tuning = Tuning::default();
        let pressed = |artefact| {
            let mut bot = Bot::new(0, 0, Side::FIRST, None, &tuning);
            bot.features.alert.is_of(Kind::ANY_MAN.wielding(artefact));
            let me = PlaceView::for_test(0, Side::FIRST, Vec3::ZERO);
            bot.hits.fight_hit_ms = Some(1_000);
            fire(&mut bot, &me, Some(key::QUICK[2]), 1_000);
            assert_eq!(bot.keying.press, 0, "not before he has reacted");
            fire(&mut bot, &me, Some(key::QUICK[2]), 1_000 + REACTS_MS);
            let done: Vec<Bark> = bot.features.alert.take_done().iter().map(|did| did.what).collect();
            (bot.keying.press, done)
        };
        assert_eq!(pressed(Some(ArtefactWhen::Hit)), (key::QUICK[2], vec![Bark::FiresArtefact]));
        assert_eq!(pressed(None), (0, Vec::new()));
    }
}
