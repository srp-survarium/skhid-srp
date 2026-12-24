//! Patch 609: a player of a mission who is hit dead falls instead of dying, and a mate helps him up
//! (docs/notes/client_patch.md). Who falls, for how long, what a help takes and who dies in the end is the
//! crate's (`mission_rule::State::step_squad`); its state is patch 600's part of the world. Here is what the
//! rule cannot see or do itself: who looks at whom with the use key held, and what becomes of a body.
//!
//! The game puts a deadly hit off: it marks the player and kills him in his next tick. The mark is part of
//! the world, and no other hit reaches a marked player. So one who is down keeps his mark and his tick is
//! passed over; to die he only has to get his tick again. In any other match this patch does nothing.
#![forbid(unsafe_code)]

use mission_rule::{Act, Alive, MEDKITS, Member, PLACES, Place, Stance};

use crate::mission_rule::with_rule;
use crate::vostok::artefact_hunt::RespawnTick;
use crate::vostok::drug::{AppliedHit, HitType};
use crate::vostok::freeze::{self, World};
use crate::vostok::mission_squad::{Input, View};
use crate::vostok::world::Player;
use crate::vostok::{Context, Flow, MissionSquadOnInputExit, MissionSquadOnPlayerTickExit, NoExit};

/// How long nobody can hurt a player who has got up.
const SPARED_MS: u32 = 1000;
/// A mate looks at a fallen player if he looks past his middle, this high above his feet at most, at no more
/// than this distance.
const MIDDLE_M: f32 = 1.0;
const PAST_M: f32 = 0.5;

/// The respawn rule's tick, after the match server's commands of the tick: the squad's step.
pub fn on_respawn_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let Some(rule) = with_rule(ctx.thread(), |rule, _| *rule) else { return Flow::Continue };
    let Some((tick, mut world)) = RespawnTick::at(ctx).zip(World::at_tick(ctx)) else { return Flow::Continue };
    let Some(places) = tick.world() else { return Flow::Continue };
    let players: [_; PLACES as usize] = core::array::from_fn(|at| places.player(at as u8));
    let fallen = (0..PLACES).filter_map(Place::new).zip(&players).filter_map(|(place, player)| {
        let lies = matches!(rule.stance(place), Stance::Down { .. });
        Some((place, player.as_ref().filter(|_| lies)?.feet()))
    });
    let clear = |from, to| world.clear(from, to);
    let members = core::array::from_fn(|at| players[at].as_ref().map_or(Member::Absent, |player| {
        member(player, || looked_at(player, fallen.clone(), clear))
    }));
    let actions = with_rule(ctx.thread(), |rule, tables| rule.step_squad(tables, tick.time(), &members));
    let Some(actions) = actions else { return Flow::Continue };
    for (place, player) in (0..PLACES).filter_map(Place::new).zip(&players) {
        match actions.act(place) {
            // The kill has set the time of his next life already.
            Some(Act::Fall) => tick.void(place.get()),
            Some(Act::Rise) | None => {}
            Some(Act::Stand) => {
                if let Some(place) = srp_validate::Place::new(place.get()) {
                    world.thaw(place);
                    world.spare(place, SPARED_MS);
                }
            }
            Some(Act::Die) => tick.killed(place.get()),
        }
        if actions.spends(place)
            && let Some(pockets) = player.as_ref().and_then(Player::inventory)
        {
            pockets.take_medicine(&MEDKITS);
        }
    }
    Flow::Continue
}

/// What the rule is told of a player. `looked_at`: the fallen mate he looks at.
fn member(player: &Player<'_>, looked_at: impl FnOnce() -> Option<Place>) -> Member {
    if !player.inserted() {
        return Member::Absent;
    }
    if !player.alive() {
        return Member::Dead;
    }
    Member::Alive(Alive {
        hit_dead: player.hit_dead(),
        feet: player.feet(),
        uses: player.holds_use().then(looked_at).flatten(),
        medkit: player.inventory().is_some_and(|pockets| pockets.has_medicine(&MEDKITS)),
    })
}

/// Which of the fallen `player` looks at most exactly, `clear` of the map between them. Each of `fallen` with where
/// his feet are.
pub fn looked_at(
    player: &Player<'_>,
    fallen: impl Iterator<Item = (Place, [f32; 3])>,
    clear: impl Fn(srp_validate::Place, srp_validate::Place) -> bool,
) -> Option<Place> {
    let view = player.view();
    let by = srp_validate::Place::new(player.place())?;
    let seen = fallen.filter_map(|(place, feet)| {
        let past = past(view, feet);
        (past <= PAST_M * PAST_M && clear(by, srp_validate::Place::new(place.get())?)).then_some((past, place))
    });
    seen.min_by(|(one, _), (other, _)| one.total_cmp(other)).map(|(_, place)| place)
}

/// How far the view goes past the middle of a body whose feet are at `feet`, squared; without end for one
/// behind it. The middle is the line from the feet to [`MIDDLE_M`] above them.
fn past(view: View, feet: [f32; 3]) -> f32 {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let from_feet = [view.eye[0] - feet[0], view.eye[1] - feet[1], view.eye[2] - feet[2]];
    let (rise, ahead) = (view.look[1], dot(from_feet, view.look));
    // The two lines' nearest points: `height` up the body, `far` along the view.
    let slant = 1.0 - rise * rise;
    let height = if slant > 1e-4 { (from_feet[1] - rise * ahead) / slant } else { 0.0 };
    let height = height.clamp(0.0, MIDDLE_M);
    let far = height * rise - ahead;
    if far <= 0.0 {
        return f32::INFINITY;
    }
    let apart: [f32; 3] = core::array::from_fn(|at| {
        from_feet[at] + far * view.look[at] - if at == 1 { height } else { 0.0 }
    });
    dot(apart, apart)
}

/// A hit took health: a blow breaks the help that its victim gives. What only eats at him does not, or nobody
/// could be helped in a poisoned place.
pub fn on_hit_applied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let hit = AppliedHit::at_applied(ctx).filter(|hit| match hit.kind() {
        HitType::Ranged | HitType::Blunt | HitType::Slash | HitType::Explosive => true,
        HitType::Toxic | HitType::Radiation | HitType::Fire | HitType::Shock => false,
    });
    if let Some(place) = hit.and_then(|hit| Place::new(hit.victim_place())) {
        with_rule(ctx.thread(), |rule, _| rule.hit(place));
    }
    Flow::Continue
}

/// A player's input before it is taken: whether he gives up, and that of one who is held is taken no further.
pub fn on_input(ctx: &mut Context<'_>) -> Flow<MissionSquadOnInputExit> {
    let Some(input) = Input::at(ctx) else { return Flow::Continue };
    let Some(place) = Place::new(input.player.place()) else { return Flow::Continue };
    let held = with_rule(ctx.thread(), |rule, tables| {
        if input.gives_up {
            rule.gives_up(place);
        }
        rule.holds(tables, place, input.player.hit_dead())
    });
    if held == Some(true) { Flow::Exit(MissionSquadOnInputExit::Held) } else { Flow::Continue }
}

/// A player's tick, before the death that a hit has put off: one whom the rule holds has none.
pub fn on_player_tick(ctx: &mut Context<'_>) -> Flow<MissionSquadOnPlayerTickExit> {
    let Some((mut player, time)) = freeze::Player::at_tick(ctx) else { return Flow::Continue };
    let Some(place) = Place::new(player.place().get()) else { return Flow::Continue };
    let held = with_rule(ctx.thread(), |rule, tables| rule.holds(tables, place, player.lethal()));
    if held != Some(true) {
        return Flow::Continue;
    }
    player.hold(time);
    Flow::Exit(MissionSquadOnPlayerTickExit::Frozen)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From 1.6 m above the ground, 1.5 m away from the one who lies at the origin.
    fn looking(look: [f32; 3]) -> f32 {
        let length = look.iter().map(|n| n * n).sum::<f32>().sqrt();
        past(View { eye: [0.0, 1.6, -1.5], look: look.map(|n| n / length) }, [0.0; 3])
    }

    #[test]
    fn a_mate_looks_at_a_fallen_player_from_his_boots_to_his_middle() {
        for look in [[0.0, -1.6, 1.5], [0.0, -0.6, 1.5], [0.2, -1.0, 1.5]] {
            assert!(looking(look) < 0.05, "{look:?}");
        }
        assert!((looking([0.0, 0.0, 1.0]) - 0.36).abs() < 1e-3, "level, 0.6 m over his middle");
    }

    #[test]
    fn a_mate_who_looks_past_him_or_away_does_not() {
        for look in [[0.8, -0.6, 1.5], [0.0, 1.0, 1.0], [0.0, -0.6, -1.5], [1.0, 0.0, 0.0]] {
            assert!(looking(look) > PAST_M * PAST_M, "{look:?}");
        }
    }

    #[test]
    fn a_mate_who_stands_over_him_looks_down_at_him() {
        assert!(past(View { eye: [0.1, 1.6, 0.0], look: [0.0, -1.0, 0.0] }, [0.0; 3]) < 0.02);
    }
}
