//! Patch 609: a player of a mission who is hit dead falls instead of dying, and a mate helps him up
//! (docs/notes/client_patch.md). Who falls, for how long, what a help takes and who dies in the end is the
//! crate's (`mission_rule::State::step_squad`); its state is patch 600's part of the world. Here is what the
//! rule cannot see or do itself: who looks at whom with the use key held, and what becomes of a body.
//!
//! The game puts a deadly hit off: it marks the player and kills him in his next tick. The mark is part of
//! the world, and no other hit reaches a marked player. So one who is down keeps his mark and his tick is
//! passed over; to die he only has to get his tick again. The game's rules and the statistics are told of the
//! kill at the hit; here they are when he dies, and never if he is helped up. The kill feed names the hit, and
//! so the fall. In any other match this patch does nothing.
#![forbid(unsafe_code)]

use mission_rule::{Act, Alive, MEDKITS, Member, PLACES, Place, Stance, in_reach, looks_past};

use crate::mission_rule::with_rule;
use crate::vostok::artefact_hunt::RespawnTick;
use crate::vostok::drug::{AppliedHit, HitType};
use crate::vostok::freeze::{self, World};
use crate::vostok::mission_squad::{Input, View, hit_dead};
use crate::vostok::weapon_stats::{Killed, blow_at};
use crate::vostok::world::Player;
use crate::vostok::{
    Context, Flow, MissionSquadOnHitDeadExit, MissionSquadOnInputExit, MissionSquadOnKilledExit, MissionSquadOnPlayerTickExit,
    NoExit, Thread,
};
use crate::weapon_stats;

/// How long nobody can hurt a player who has got up.
const SPARED_MS: u32 = 1000;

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
            Some(Act::Fall | Act::Rise) | None => {}
            Some(Act::Stand) => {
                if let Some(place) = own(place) {
                    world.thaw(place);
                    world.spare(place, SPARED_MS);
                }
            }
            Some(Act::Die) => {
                let blow = actions.blow(place).unwrap_or_default();
                tick.killed(place.get(), blow.by.map(Place::get));
                if let Some(killed) = own(place).and_then(|place| Killed::late(&places, place, &blow)) {
                    weapon_stats::count(ctx.thread(), killed);
                }
            }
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
fn looked_at(
    player: &Player<'_>,
    fallen: impl Iterator<Item = (Place, [f32; 3])>,
    clear: impl Fn(srp_validate::Place, srp_validate::Place) -> bool,
) -> Option<Place> {
    let View { eye, look } = player.view();
    let by = srp_validate::Place::new(player.place())?;
    let seen = fallen.filter_map(|(place, feet)| {
        let past = looks_past(eye, look, feet)?;
        clear(by, own(place)?).then_some((past, place))
    });
    seen.min_by(|(one, _), (other, _)| one.total_cmp(other)).map(|(_, place)| place)
}

/// Whose medkit a help would take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medkit {
    Nobodys = 0,
    TheFallens = 1,
    HisOwn = 2,
}

/// Whom `player` would help if he held the use key now, by what the rule asks of a helper. With nobody's medkit no help
/// begins.
pub fn could_help(player: &Player<'_>) -> Option<(Place, Medkit)> {
    let rule = with_rule(player.thread(), |rule, _| *rule)?;
    let his = Place::new(player.place())?;
    let free = player.alive() && !player.hit_dead() && rule.stance(his) == Stance::Stands;
    let lies = |place: &Place| matches!(rule.stance(*place), Stance::Down { .. });
    let mut fallen = (0..PLACES).filter_map(Place::new).filter(lies).peekable();
    if !free || fallen.peek().is_none() {
        return None;
    }
    let of = |place: Place| player.mate(own(place)?);
    let fallen = fallen.filter_map(|place| Some((place, of(place)?.feet())));
    let place = looked_at(player, fallen, |_, to| player.is_clear_to(to))?;
    let lies = of(place)?;
    if !in_reach(player.feet(), lies.feet()) {
        return None;
    }
    let has = |player: &Player<'_>| player.inventory().is_some_and(|pockets| pockets.has_medicine(&MEDKITS));
    let medkit = if has(&lies) {
        Medkit::TheFallens
    } else if has(player) {
        Medkit::HisOwn
    } else {
        Medkit::Nobodys
    };
    Some((place, medkit))
}

/// Whether the rule puts off the death of the one at `place`, who is hit dead now.
fn puts_off(thread: &Thread, place: Place) -> bool {
    with_rule(thread, |rule, tables| rule.holds(tables, place, true)) == Some(true)
}

/// A hit was deadly, and the game's rules are about to hear that he is killed: of a death that is put off they hear as he
/// dies.
pub fn on_hit_dead(ctx: &mut Context<'_>) -> Flow<MissionSquadOnHitDeadExit> {
    match hit_dead(ctx).and_then(|player| Place::new(player.place())) {
        Some(place) if puts_off(ctx.thread(), place) => Flow::Exit(MissionSquadOnHitDeadExit::PutOff),
        _ => Flow::Continue,
    }
}

/// The match's statistics are told of the same hit: the rule keeps for them who dealt it, and how.
pub fn on_killed(ctx: &mut Context<'_>) -> Flow<MissionSquadOnKilledExit> {
    let Some((victim, blow)) = blow_at(ctx) else { return Flow::Continue };
    let place = Place::new(victim.get()).filter(|&place| puts_off(ctx.thread(), place));
    let Some(place) = place else { return Flow::Continue };
    with_rule(ctx.thread(), |rule, _| rule.hit_dead(place, blow));
    Flow::Exit(MissionSquadOnKilledExit::PutOff)
}

/// Which fall of his life the next one of the player at `place` is; the first in any other match.
pub fn fall_of(thread: &Thread, place: u8) -> u8 {
    Place::new(place).and_then(|place| with_rule(thread, |rule, _| rule.got_up(place))).unwrap_or(0)
}

/// The place as the packets' check has it.
fn own(place: Place) -> Option<srp_validate::Place> {
    srp_validate::Place::new(place.get())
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
