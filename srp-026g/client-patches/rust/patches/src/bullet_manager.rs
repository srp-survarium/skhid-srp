//! Patch 496: a match's bullets are Rust (docs/PLAN-RUST-ENGINE.md, part 2h, and "The match's state in Rust: how"): who is
//! made, flies on and is over. They are rows of the match's state: a state of the world keeps a copy of them and a load
//! copies it back. Our other patches of a shot, and of what is kept with the bullets, are asked here, in the order they were
//! hooked in.

#![forbid(unsafe_code)]

use engine_math::{GameTime, Vec3};
use game_core::bullet::Stretch;
use game_core::bullets::{self, Air, Goes};
use match_state::bullets::{Flight, Here};

use crate::vostok::bullet_manager::{self, Bullets, Keeping, SavedBullets};
use crate::vostok::{Context, Flow, NoExit, flamethrower, projectiles};
use crate::{bullet_flight, lamps, perf_collect, weapon_pickup};

/// A match's bullets are made: their manager's words are the state's, which began where the match was made
/// (`world_state::on_match_made`).
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    bullet_manager::made(ctx);
    Flow::Continue
}

pub fn on_tick(ctx: &mut Context<'_>) {
    if let Some((mut bullets, now)) = bullet_manager::ticked(ctx) {
        bullets::fly(&mut bullets, now);
    }
}

pub fn on_emit(ctx: &mut Context<'_>) {
    let (mut bullets, shot) = bullet_manager::emitted(ctx);
    if bullets.is_full() {
        bullets::give_way(&mut bullets);
    }
    let bullet = bullets.shoot(&shot);
    perf_collect::emitted(bullets.thread(), bullet);
    projectiles::emitted(bullets.thread(), bullet);
    bullets.trace(&shot, bullet);
}

/// They are kept with a state of the world: a copy of their rows, and behind it what our patches keep with the bullets.
pub fn save(bullets: &Bullets<'_>, keeping: &Keeping) {
    bullets.keep(keeping);
    if let Some(history) = bullets.history_writer(keeping.writer()) {
        lamps::save(history);
    }
    flamethrower::save(bullets.thread(), keeping.writer());
}

/// Those in the air are the ones a state of the world has.
pub fn load(mut bullets: Bullets<'_>, record: SavedBullets<'_>) {
    bullets.become_those_of(&record, place);
    if let Some(history) = bullets.history_reader(&record) {
        lamps::load(history);
    }
    flamethrower::load(&record);
}

/// Puts every bullet where its stretch has it: where it is and how fast are no bytes of a world, and a load makes them of
/// what is. One pass over the bullets' two hot columns, which reads nothing else.
pub fn place(flights: &[Flight], heres: &mut [Here], gravity: Vec3) {
    for (flight, here) in flights.iter().zip(heres) {
        let stretch = Stretch { start: flight.start, velocity: flight.velocity, drag: flight.drag };
        *here = Here {
            position: stretch.position(gravity, flight.life_time),
            velocity: stretch.velocity(gravity, flight.life_time),
        };
    }
}

/// The game writes the bullets of a kept state as a world's bytes.
pub fn on_written(ctx: &mut Context<'_>) -> Flow<NoExit> {
    bullet_manager::written(ctx);
    Flow::Continue
}

/// The match's end: every bullet lets go of what it has of the game. The match's state ends where the game's world has
/// unloaded the match (`world_state::on_match_unloaded`).
pub fn on_forget(ctx: &mut Context<'_>) {
    let mut bullets = bullet_manager::forgotten(ctx);
    bullets::forget(&mut bullets);
}

/// A gun of the game is destroyed: no bullet's shell is handed it any more.
pub fn on_gun_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    bullet_manager::gun_destroyed(ctx);
    Flow::Continue
}

impl Air for Bullets<'_> {
    fn count(&self) -> usize {
        self.count()
    }

    fn fly(&mut self, place: usize, now: GameTime) {
        match self.flying(place) {
            Some(flying) => {
                bullet_flight::fly(&flying, now);
                self.landed(place, &flying);
            }
            None => {
                let (shooter, slot) = self.lose(place);
                weapon_pickup::lost_gun(shooter, slot);
            }
        }
    }

    fn show(&mut self) {
        self.show();
    }

    fn is_over(&self, place: usize) -> bool {
        self.is_over(place)
    }

    fn end(&mut self, place: usize, goes: Goes) {
        self.end(place, goes);
    }

    fn move_to(&mut self, to: usize, from: usize) {
        self.move_to(to, from);
    }

    fn keep_first(&mut self, count: usize) {
        self.keep_first(count);
    }
}
