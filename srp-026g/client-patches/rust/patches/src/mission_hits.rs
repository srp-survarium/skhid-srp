//! Patch 620: bullets and grenades hurt a mission's things (docs/notes/client_patch.md). Which rows of the match's
//! scenery they are, and the box of each, the tables say (patch 600); what it has taken is the mission's rule's state
//! (`mission_rule::State::add_hit`), so every game counts the same hits, right after a rollback and for a game that comes
//! back. The game's own ray of each step of a bullet's way and its own blast find them.
//!
//! Where each meets a thing's box and in how many points, the rule's crate says (`mission_rule::StandingBox`): this reads
//! the game's ray and blast and adds what it answers. A blast counts only if the game's own trace says it reaches
//! there. A blow counts nothing.
#![forbid(unsafe_code)]

use mission_rule::{BulletWay, Place, StandingBox, scenery_rows};

use crate::mission_rule::with_rule;
use crate::vostok::bullet::BulletRay;
use crate::vostok::explosion::Explosion;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::{Context, Flow, NoExit};

/// A step of a bullet's way has just been traced.
pub fn on_ray(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(ray) = BulletRay::at(ctx) else { return Flow::Continue };
    if ray.melee().is_some() {
        return Flow::Continue;
    }
    let way = BulletWay { origin: ray.origin(), direction: ray.direction(), length: ray.length(), struck: ray.struck() };
    let by = ray.shooter_place().and_then(Place::new);
    // Bullets are moved on several threads: the rule's lock keeps their points apart, and whole numbers add the same in
    // every order.
    with_rule(ctx.thread(), |rule, tables| {
        for row in scenery_rows() {
            if let Some(thing) = StandingBox::of(tables, row) {
                rule.add_hit(tables, row, by, thing.bullet_points(&way, ray.damage()));
            }
        }
    });
    Flow::Continue
}

/// A blast is about to splash.
pub fn on_explode(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(blast) = Explosion::at(ctx) else { return Flow::Continue };
    let centre = blast.centre().coordinates();
    let by = blast.thrower_place().and_then(Place::new);
    let thread = ctx.thread();
    let radius = blast.radius().metres();
    for row in scenery_rows() {
        let reached = with_rule(thread, |_, tables| {
            StandingBox::of(tables, row)?.blast_points(centre, blast.damage(), radius)
        });
        let Some((near, points)) = reached.flatten() else { continue };
        // the game's world is asked with the rule free
        if WorldPoint::parse(near).is_some_and(|near| blast.reaches(near)) {
            with_rule(thread, |rule, tables| rule.add_hit(tables, row, by, points));
        }
    }
    Flow::Continue
}
