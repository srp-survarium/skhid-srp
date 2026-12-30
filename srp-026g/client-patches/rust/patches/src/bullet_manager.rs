//! Patch 496: a match's bullets are Rust (docs/PLAN-RUST-ENGINE.md, part 2h): who is made, flies on and is over, and their
//! record in a world. Our other patches of a shot and of that record are asked here, in the order they were hooked in.

#![forbid(unsafe_code)]

use engine_math::GameTime;
use game_core::bullets::{self, Air, Goes};

use crate::vostok::bullet_manager::{self, Bullets, InAir, SavedBullets, Writer};
use crate::vostok::{Context, flamethrower, projectiles};
use crate::{bullet_flight, lamps, perf_collect, weapon_pickup};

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
    bullets.list_new(bullet);
}

pub fn on_save(ctx: &mut Context<'_>) {
    let (bullets, writer) = bullet_manager::saved(ctx);
    save(&bullets, writer);
}

/// Their record in a world.
pub fn save(bullets: &Bullets<'_>, writer: Writer) {
    bullets.save(writer);
    if let Some(history) = bullets.history_writer(writer) {
        lamps::save(history);
    }
    flamethrower::save(bullets.thread(), writer);
}

pub fn on_load(ctx: &mut Context<'_>) {
    let (bullets, record) = bullet_manager::loaded(ctx);
    load(bullets, record);
}

/// Those in the air are the ones a world has.
pub fn load(mut bullets: Bullets<'_>, record: SavedBullets<'_>) {
    bullets::forget(&mut bullets);
    for _ in 0..record.bullets() {
        if weapon_pickup::loads_bullet(&bullets, &record) {
            let bullet = bullets.load(&record);
            bullets.list_new(bullet);
        }
    }
    if let Some(history) = bullets.history_reader(&record) {
        lamps::load(history);
    }
    flamethrower::load(&record);
}

pub fn on_forget(ctx: &mut Context<'_>) {
    bullets::forget(&mut bullet_manager::forgotten(ctx));
}

impl Air for Bullets<'_> {
    type Bullet = InAir;

    fn count(&self) -> usize {
        self.count()
    }

    fn bullet(&self, place: usize) -> InAir {
        self.bullet(place)
    }

    fn set_bullet(&mut self, place: usize, bullet: InAir) {
        self.set_bullet(place, bullet);
    }

    fn keep_first(&mut self, count: usize) {
        self.keep_first(count);
    }

    fn fly(&mut self, bullet: InAir, now: GameTime) {
        bullet_flight::fly(&self.flying(bullet), now);
    }

    fn show(&mut self) {
        self.show();
    }

    fn is_over(&self, bullet: InAir) -> bool {
        self.is_over(bullet)
    }

    fn end(&mut self, bullet: InAir, goes: Goes) {
        self.end(bullet, goes);
    }
}
