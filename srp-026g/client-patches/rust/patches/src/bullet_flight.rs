//! Patch 495: a bullet is Rust (docs/PLAN-RUST-ENGINE.md, part 2): its shot, its path through the air and what it meets on it,
//! and its record in a world. Our other patches of a bullet's way are asked here, in the order they were hooked in.

#![forbid(unsafe_code)]

use engine_math::Vec3;
use game_core::bullet::{Bullet, Look, Mark, Match, Met, Side, Surface, Wave};

use crate::vostok::bullet_flight::{Flying, Struck};
use crate::vostok::{Context, bullet_flight, projectiles};
use crate::{hit_marker_walls, lamps, ragdoll, subtick_hits, wall_pierce};

pub fn on_make(ctx: &mut Context<'_>) {
    bullet_flight::make(ctx);
}

pub fn on_save(ctx: &mut Context<'_>) {
    bullet_flight::save(ctx);
}

pub fn on_load(ctx: &mut Context<'_>) {
    bullet_flight::load(ctx);
}

pub fn on_tick(ctx: &mut Context<'_>) {
    let (flying, now) = bullet_flight::ticked(ctx);
    let mut bullet = flying.state();
    let (round, gravity) = (flying.round(), flying.gravity());
    bullet.fly(&mut Around(&flying), &round, gravity, now);
    flying.keep(&bullet);
}

/// The match around a bullet.
struct Around<'a, 't>(&'a Flying<'t>);

impl Match for Around<'_, '_> {
    type Thing = Struck;

    fn meets(&mut self, bullet: &Bullet, look: &Look) -> Option<Met<Struck>> {
        self.0.keep(bullet);
        let mut ray = self.0.asks(look);
        subtick_hits::test(&mut ray);
        let hit = ray.hit();
        let ray = self.0.ray(look, hit);
        ragdoll::shoot(&ray);
        lamps::shoot(&ray);
        self.0.met(hit?)
    }

    fn takes_hits(&self, thing: Struck) -> bool {
        thing.takes_hits()
    }

    fn holds(&mut self, place: Vec3) -> bool {
        self.0.holds(place)
    }

    fn strikes(&mut self, bullet: &Bullet, thing: Struck) -> Surface {
        self.0.keep(bullet);
        let surface = self.0.strikes(&thing);
        let armour = wall_pierce::weighed(self.0.thread(), self.0.weapon(), self.0.ammo(), surface.armour);
        Surface { armour, ..surface }
    }

    fn hits(&mut self, bullet: &mut Bullet, met: &Met<Struck>, side: Side) -> bool {
        self.0.keep(bullet);
        let player = self.0.hits(&met.thing, bullet.damage, bullet.pierce, side);
        *bullet = self.0.state();
        player
    }

    fn pierced(&mut self, bullet: &Bullet, thing: Struck) {
        self.0.keep(bullet);
        if let Some(pierce) = self.0.pierce(&thing) {
            hit_marker_walls::on_pierced(self.0.thread(), pierce);
        }
    }

    fn pushes(&mut self, bullet: &Bullet, met: &Met<Struck>, lost: Vec3) {
        self.0.keep(bullet);
        self.0.pushes(&met.thing, lost);
    }

    fn marks(&mut self, bullet: &Bullet, met: &Met<Struck>, direction: Vec3, mark: Mark) {
        self.0.keep(bullet);
        let Some(marks) = self.0.marks(&met.thing, direction, mark) else { return };
        let decal = marks.decal();
        if !lamps::on_glass(&decal) && !projectiles::leaves_bolt(&decal, mark) {
            marks.leave_decal();
        }
        marks.play_sound();
        marks.throw_sparks();
    }

    fn trails(&mut self, bullet: &Bullet, direction: Vec3, length: f32) {
        self.0.keep(bullet);
        self.0.trails(direction, length);
    }

    fn damage(&mut self) -> f32 {
        self.0.damage()
    }

    fn least_damage(&mut self) -> f32 {
        self.0.least_damage()
    }

    fn draw(&mut self) -> f32 {
        self.0.draw()
    }

    fn wave(&self, angle: f32) -> Wave {
        bullet_flight::wave(angle)
    }
}
