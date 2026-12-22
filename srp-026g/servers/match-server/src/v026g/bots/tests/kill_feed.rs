//! The kill feed over whole matches of the stand-in (`view/kill_feed.rs`): the difficulty dial's duels against the kills the
//! stand-in counted itself. And the worlds' table for the unit tests.

use super::*;

/// The table of a match of `places` places after `deaths`, each `(victim, killer)`, counted as the game counts them.
pub(crate) fn table_of(places: usize, deaths: &[(Place, Option<Place>)]) -> Vec<srp_validate::world::PlaceDeaths> {
    let place = |place: Place| srp_validate::Place::new(place as u8).expect("a place of the match");
    let mut table = srp_validate::world::death_block::Table::NONE;
    for &(victim, by) in deaths {
        table.count(place(victim), srp_validate::world::Death { killer: by.map(place), ..Default::default() });
    }
    table.places()[..places].to_vec()
}

/// A match of five a side on the soak's field, place 0 a human to the dial, a world every 2 s (about the live period): the duels
/// his enemies' dial booked, and the kills between him and them up to the last world they took.
fn duels_and_kills(kills_from_table: bool, seed: u64) -> (usize, usize) {
    const PLACES: usize = 10;
    let world = soak_world();
    let teams: Vec<u8> = (0..PLACES).map(|place| u8::from(place >= PLACES / 2)).collect();
    let mut tuning = Tuning::default();
    tuning.skill.kills_from_table = kills_from_table;
    let mode = survarium::v026g::maps::RuleMode::TeamDeathmatch;
    let id = 0x50AC + seed as u32;
    let mut bots = Bots::new(id, mode, 0, &Side::of_bytes(&teams), &[true; PLACES], &[None; PLACES], Arc::new(tuning), Trace::none(0));
    bots.map_ready(world.clone());
    (bots.bench_human, bots.bench_human_dial) = (Some(0), true);
    let mut game = Game::new(world, &teams, seed, Some(1_000), None);
    game.use_ray_m = bots.match_wide_tuning().sense.use_ray_m;
    for place in 0..PLACES {
        bots.entered(place, true, 0);
    }
    let (mut clock, mut next_world, mut told) = (0, 1_000, 0);
    while clock < 120_000 {
        clock += 25;
        while game.tick + TICK_MS <= clock {
            game.step();
        }
        if clock >= next_world {
            next_world += 2_000;
            if let Some((tick, fixes, health, facts)) = game.world_at(clock / TICK_MS * TICK_MS - 300) {
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
                    bots.fixed(place, fix, Some(health));
                }
                bots.facts(facts);
                told = tick;
            }
        }
        let (made, _) = bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, playing: true });
        for made in made {
            let r = made.input.rotation;
            let turn = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
            let bot = bots.bots[made.place].as_ref();
            let target = bot.and_then(|bot| bot.reflex.target());
            let gun = bot.map_or(Arms::fallback().primary.0, |bot| bot.reflex.held_gun());
            game.inputs[made.place].push_back((made.time, made.input.actions, turn, target, gun));
        }
    }
    let his = |&&(tick, killer, target): &&(u32, Place, Place)| {
        tick <= told && (killer == 0) != (target == 0) && teams[killer] != teams[target]
    };
    let enemies = bots.sides.slot_of(Side::SECOND);
    (bots.sides.crew_of(enemies).dial.duels_kept(), game.kills_all.iter().filter(his).count())
}

/// Read from the table, every kill between a human and his enemies' bots is a duel, those of a world with other kills too. From
/// whose kills rose, a part of them is lost: the reason the table is read.
#[test]
fn every_kill_between_a_human_and_the_bots_is_a_duel_by_the_table() {
    let matches: Vec<[(usize, usize); 2]> = (1..=2).map(|seed| [false, true].map(|on| duels_and_kills(on, seed))).collect();
    eprintln!("(duels, kills) by match, off and on: {matches:?}");
    for [_, (duels, kills)] in &matches {
        assert_eq!(duels, kills);
        assert!(*kills >= 5, "a match with too few kills says nothing: {matches:?}");
    }
    let lost: usize = matches.iter().map(|[(duels, kills), _]| kills.saturating_sub(*duels)).sum();
    assert!(lost > 0, "the old reading lost none: {matches:?}");
}
