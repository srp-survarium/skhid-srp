//! A world given to the bots, as `game/driven.rs` hands them over, and the CPU time of its handling.

use super::super::bot_state::NextKit;
use super::super::reflex::{EnemyShot, WeaponKind};
use super::super::shot_reach;
use super::*;
use std::time::Duration;

/// The world due at this clock, to the bots and the tallies.
pub(super) fn give_world(m: &mut MatchBench) {
    let clock = m.clock;
    if clock >= m.worlds.next_world {
        let period_ms = ask_for_the_next(m);
        let world_tick = clock / TICK_MS * TICK_MS - 300;
        let mut parts = hurts(m, world_tick);
        standin_heal::tell(&mut m.game, &mut m.bots, world_tick);
        standin_traps::tell(&mut m.game, &mut m.bots, world_tick);
        if let Some((_, fixes, health, facts)) = m.game.world_at(world_tick) {
            bodies(m, &mut parts, fixes, health, period_ms);
            rungs(m, world_tick);
            kits_in_use(m);
            said(m, &mut parts, facts);
            stolen_batteries_known(m);
        }
        handled(m, parts);
    }
}

/// The server asks for the next world when it asks for this one, on the bots as they are then.
fn ask_for_the_next(m: &mut MatchBench) -> u32 {
    let MatchBench {
        ref mut bots, ref mut game, clock, protection_on, ref mut events,
        worlds: Worlds { world_ms, refresh, ref mut next_world, ref mut worlds_waiting, .. },
        ..
    } = *m;
    let period = crate::v026g::game::world_period(bots, refresh, std::time::Duration::from_millis(u64::from(world_ms)));
    let period_ms = u32::try_from(period.as_millis()).unwrap_or(u32::MAX);
    *worlds_waiting += u32::from(bots.need_world());
    *next_world = clock + period_ms;
    // [shot origin] The bots' shots from now on are scattered at this world's age.
    game.note_world(clock);
    events.world(clock, game, bots);
    if protection_on {
        bots.share_protection();
    }
    period_ms
}

/// The bots' hurts, hits and stamina of the world; the CPU time they took, as the first of the world's parts.
fn hurts(m: &mut MatchBench, world_tick: u32) -> [Duration; 3] {
    let MatchBench { ref mut bots, ref game, clock, .. } = *m;
    let hurts = game.hurts_at(world_tick).unwrap_or_default();
    let all_hits = game.hits_at(world_tick).unwrap_or_default();
    let staminas = game.staminas_at(world_tick).unwrap_or_default();
    let handling = thread_cpu();
    bots.received_damage(game.received_at(world_tick));
    // [accuracy] The world's counts, as the stand-in resolved its shots so far.
    bots.accuracy_world(&game.accuracy_counts, clock);
    for (place, hurt) in hurts.into_iter().enumerate() {
        bots.hurt(place, hurt);
        bots.hit_kind(place, world_tick);
    }
    // The bots go by every hit the stand-in has kept, as ever; the death record has those a live world shows.
    let alive = |place: Place| {
        let world = game.history.iter().find(|(tick, ..)| *tick == world_tick);
        world.is_some_and(|(_, fixes, ..)| fixes[place].alive)
    };
    for (place, hits) in all_hits.into_iter().enumerate() {
        bots.tracker.set_hits(place, &hits);
        bots.hits_taken(place, standin_stagger::in_a_live_world(&hits, world_tick, alive(place)));
    }
    for (place, saved) in staminas.into_iter().enumerate() {
        if let Some(saved) = saved {
            bots.stamina(place, saved);
        }
    }
    [thread_cpu() - handling, std::time::Duration::ZERO, std::time::Duration::ZERO]
}

/// The bodies of the world (`Bots::fixed`).
fn bodies(m: &mut MatchBench, parts: &mut [Duration; 3], fixes: Vec<Fix>, health: Vec<f32>, period_ms: u32) {
    let MatchBench {
        ref mut bots, ref game, clock, ref mut decisions, ref mut events, ref mut carry, ref mut routes, ref mut push,
        ref mut view_error, ref mut owner, ..
    } = *m;
    let (routes, push) = (routes.as_mut().unwrap(), push.as_mut().unwrap());
    for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
        let fix = match view_error.as_mut() {
            Some(error) => {
                let fix_of = if bots.is_bot(place) { FixOf::Bot } else { FixOf::Other };
                error.perturb(place, fix_of, fix, clock, period_ms)
            }
            None => fix,
        };
        let handling = thread_cpu();
        let notes = bots.fixed(place, fix, Some(health));
        parts[1] += thread_cpu() - handling;
        for note in notes {
            routes.note(&note);
            owner.note(&note, game);
            decisions.note(&note);
            events.note(&note);
            carry.note(&note);
        }
    }
    routes.world(game, bots);
    push.world(game, bots);
}

/// Arms Race: the gun of his rung that the world shows each player with ([`standin_race::tell`]).
fn rungs(m: &mut MatchBench, world_tick: u32) {
    let MatchBench { ref mut bots, ref mut game, ref mut decisions, ref mut events, .. } = *m;
    for note in standin_race::tell(game, bots, world_tick) {
        decisions.note(&note);
        events.note(&note);
    }
}

/// A twist whose kits are drawn for every life: the gun of the kit in use that the world shows each player with, as the server reads it
/// (`game/driven.rs`). The team cells' bots stay what they were at the start to each other, whatever kit they change to.
fn kits_in_use(m: &mut MatchBench) {
    let MatchBench { ref mut bots, ref roster, worlds: Worlds { ref mut kits_shown, .. }, .. } = *m;
    for (place, shown) in kits_shown.iter_mut().enumerate() {
        let Some(gear) = bots.bots[place].as_ref().map(|bot| &bot.gear) else { continue };
        if gear.next_kit == NextKit::WhenSpent || gear.kit == *shown {
            continue;
        }
        *shown = gear.kit;
        let gun = gear.worn().expect("a bot is in a kit it has").arms.primary.0;
        bots.set_weapon(place, Some(WeaponKind::of_gun(gun)));
        bots.set_shot_reach_of(place, shot_reach::of_profile(&roster.profiles[place], *shown, 7));
        bots.set_enemy_shot_of(place, EnemyShot::of_profile(&roster.profiles[place], *shown, 7));
    }
}

/// What the world says beyond the bodies (`Bots::facts`).
fn said(m: &mut MatchBench, parts: &mut [Duration; 3], facts: WorldFacts) {
    let MatchBench {
        ref mut bots, ref mut game, ref mut decisions, ref mut events, ref mut carry, takes: Takes { ref mut theft_looks, .. }, ..
    } = *m;
    let handling = thread_cpu();
    let notes = bots.facts(facts);
    parts[2] += thread_cpu() - handling;
    for note in notes {
        decisions.note(&note);
        // How each death came about, and why nobody was offered the artefact: the readers of a run have no log of the server's.
        if [crate::v026g::bots::death_log::PREFIX, crate::v026g::bots::holds::PREFIX].iter().any(|&line| note.text.starts_with(line)) {
            events.note(&note);
        }
        carry.note(&note);
        if note.text.contains("its thief no longer carrying it") {
            *theft_looks += 1;
            game.stolen_log.push(format!("{} {}", note.time, note.text));
        }
    }
    carry.world(game, bots);
}

/// When a stolen battery that fell is known to its
/// owners again (seen, or carried by one of them).
fn stolen_batteries_known(m: &mut MatchBench) {
    let MatchBench { ref bots, ref mut game, clock, takes: Takes { ref mut stolen_known, ref mut lying_unknown, .. }, .. } = *m;
    for (battery, mark) in game.stolen_marks.iter().enumerate() {
        if let Some((owner, Some((_, alive)))) = *mark
            && matches!(game.batteries.get(battery), Some(Lying::Free(..)))
            && bots.sides.of(Scope::whole(owner))
                .knowledge
                .battery(battery)
                .is_none()
        {
            lying_unknown[usize::from(!alive)] += 1;
        }
        if let Some((owner, Some((fell, _)))) = *mark
            && !stolen_known.contains(&(battery, fell))
            && (bots.sides.of(Scope::whole(owner))
                .knowledge
                .battery(battery)
                .is_some()
                || game.batteries.get(battery).is_some_and(|b| {
                    matches!(b, Lying::Carried(p)
                        if game.bodies[*p].side == owner)
                }))
        {
            stolen_known.push((battery, fell));
            game.stolen_log.push(format!(
                "{clock} battery {battery} known to its owners, {} ms after it fell",
                clock.saturating_sub(fell)
            ));
        }
    }
}

/// The world's handling to the match's.
fn handled(m: &mut MatchBench, parts: [Duration; 3]) {
    let MatchBench {
        clock,
        worlds: Worlds { ref mut world_bots, ref mut worlds_fed, ref mut world_bots_max, ref mut world_max_at, .. },
        ..
    } = *m;
    let handled: std::time::Duration = parts.iter().sum();
    *world_bots += handled;
    if handled > *world_bots_max {
        *world_bots_max = handled;
        *world_max_at = (clock, parts);
    }
    *worlds_fed += 1;
}
