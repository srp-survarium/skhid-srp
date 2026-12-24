//! A man whom his mission calls a grenade thrower (`grenade-first`): at a foe whom he has just lost behind cover, within a throw, he
//! throws before he fires, while he has grenades (`DESIGN.md` 5.6). The reflex weighs the throw and holds it back as any other.

use super::super::Bot;
use super::super::alert::Gun;
use super::super::tuning::CombatTuning;
use super::super::view::{MatchView, PlaceView};

/// He throws at a foe whom he saw this long ago at the most, ms.
const LOST_MS: u32 = 5_000;
/// The order stands this long, ms.
const ORDER_MS: u32 = 1_500;

/// Orders the throw at the nearest such foe, if there is one.
pub(super) fn order(bot: &mut Bot, me: &PlaceView, view: &MatchView, now: u32, combat: &CombatTuning) {
    let thrower = bot.features.alert.kind().grenade_first && bot.features.alert.gun() == Gun::Free;
    if !thrower || bot.reflex.target().is_some() || bot.reflex.has_active_frag_execute(now, combat.grenade_roll_ms) {
        return;
    }
    let (nearest, farthest) = combat.grenade_m;
    let lost = view
        .enemies_of(bot.side)
        .filter_map(|enemy| bot.memory.tracks().iter().find(|track| track.who == enemy.place))
        .filter(|track| track.last_seen.is_some_and(|seen| now.saturating_sub(seen) <= LOST_MS))
        .filter(|track| bot.memory.seen(track.who, now, view.clock).is_none())
        .map(|track| track.at)
        .filter(|at| (nearest..=farthest).contains(&at.distance_xz(me.feet)))
        .min_by(|one, other| one.distance_xz(me.feet).total_cmp(&other.distance_xz(me.feet)));
    if let Some(at) = lost {
        bot.reflex.throw_first_at(at, now.saturating_add(ORDER_MS));
    }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::*;
    use crate::v026g::bots::alert::Kind;
    use crate::v026g::bots::know::{Percept, Source};
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::tuning::Tuning;

    #[test]
    fn a_thrower_throws_at_a_foe_whom_he_has_just_lost_behind_cover() {
        let tuning = Tuning::default();
        let at = Vec3::new(20.0, 0.0, 0.0);
        let ordered = |grenade_first| {
            let mut bot = Bot::new(0, 0, Side::FIRST, None, &tuning);
            bot.features.alert.is_of(Kind::ANY_MAN.fighting_as(true, grenade_first));
            let seen = Percept { who: 1, at, time: 1_000, source: Source::Seen, error_m: 0.0, busy: false };
            bot.memory.update(&[seen], 1_000, |_| 0, 3_000, 20_000);
            let me = PlaceView::for_test(0, Side::FIRST, Vec3::ZERO);
            let view = MatchView::for_test(3_000, vec![me.clone(), PlaceView::for_test(1, Side::SECOND, at)]);
            order(&mut bot, &me, &view, 3_000, &tuning.aim.combat);
            bot.reflex.throw_order().map(|(at, _)| at)
        };
        assert_eq!(ordered(true), Some(at));
        assert_eq!(ordered(false), None);
    }
}
