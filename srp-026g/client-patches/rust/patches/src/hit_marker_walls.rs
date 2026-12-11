//! Patch 167: no white hit marker for a hit through a wall (the owner,
//! 2026-11-21; docs/notes/hit-marker-walls.md).
//!
//! - A bullet that went through a wall, a surface of armour above 0 (not
//!   glass, foliage, cloth, paper), is noted (by its key) when it does.
//! - Each bullet hit the game writes into its shooter's collector leaves the
//!   shooter's mark: a clear hit not drawn yet, or walled when the bullet
//!   was noted.
//! - A changed collector drawn while it shows a walled hit gives no marker,
//!   as "Kill marker only" treats a hit; the draw still takes its copy. The
//!   kill's marker is another call.
//! - A hit this game made before (the same bullet into the same collector,
//!   victim and time) is a world load's re-simulation making it again: it
//!   leaves the mark as it is. The hud drew it already and its copy does not
//!   change, so a clear hit made again would stay pending and show the next
//!   walled hit's marker.
//!
//! The notes are this game's alone: the collector and the bullets are the
//! world's, as they were.

#![forbid(unsafe_code)]

use crate::vostok::drug::HitType;
use crate::vostok::hit_marker::{self, BulletKey, Collected, CollectorId, Pierce, Through};
use crate::vostok::types::Place;
use crate::vostok::{Context, Flow, GameCell, HitMarkerWallsOnDrawExit, NoExit, Thread};

/// The walled bullets and the made hits kept: a bullet hits in the step it
/// pierced or soon after, a re-simulation goes back a fraction of a second,
/// and a step fires far fewer.
const NOTED: usize = 128;

/// The last of something noted, each once, the oldest overwritten.
struct Recent<T> {
    items: [GameCell<Option<T>>; NOTED],
    next: GameCell<usize>,
}

impl<T: Copy + PartialEq> Recent<T> {
    const fn new() -> Recent<T> {
        Recent { items: [const { GameCell::new(None) }; NOTED], next: GameCell::new(0) }
    }

    fn holds(&self, thread: &Thread, item: T) -> bool {
        // Inserts fill the prefix in order. Once the ring wraps it has no empty slots.
        self.items.iter().map_while(|slot| slot.get(thread)).any(|noted| noted == item)
    }

    fn insert(&self, thread: &Thread, item: T) -> bool {
        if self.holds(thread, item) {
            return false;
        }
        let next = self.next.get(thread);
        self.items[next].set(thread, Some(item));
        self.next.set(thread, (next + 1) % NOTED);
        true
    }
}

/// A bullet hit as this game made it: the bullet, and the collector with
/// whom and when it shows. A re-simulation makes the same again.
type Made = (BulletKey, Collected);

/// A shooter's last bullet hit, until the draw shows it (None: nothing to
/// show, or shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// A clear hit into this collector, not drawn yet: walled hits after it
    /// show with it (a shotgun's pellets, some past the wall's edge).
    Pending(CollectorId),
    /// The collector shows this, and every hit since the last drawn went
    /// through a wall.
    Walled(Collected),
}

impl Mark {
    fn after_hit(last: Option<Mark>, collected: Collected, walled: bool) -> Mark {
        let pending = Mark::Pending(collected.collector());
        if walled && last != Some(pending) { Mark::Walled(collected) } else { pending }
    }

    /// The mark once the draw took `drawn`, and whether it shows no marker.
    fn after_draw(mark: Option<Mark>, drawn: Collected) -> (Option<Mark>, bool) {
        match mark {
            Some(Mark::Walled(shown)) if shown == drawn => (mark, true),
            Some(Mark::Pending(collector)) if collector == drawn.collector() => (None, false),
            _ => (mark, false),
        }
    }
}

// The bullet manager's 192 slots fit below its 256-bullet task threshold.
// The collector is drawn by st_draw (0x1F7F1F), after the mt_draw join (0x1F7D7F).
static WALLED: Recent<BulletKey> = Recent::new();
static MADE: Recent<Made> = Recent::new();
static MARKS: [GameCell<Option<Mark>>; Place::COUNT] = [const { GameCell::new(None) }; Place::COUNT];

fn through_wall(pierce: Pierce) -> bool {
    pierce.kind == Some(HitType::Ranged) && pierce.through == Through::Wall
}

/// check_collision once try_pierce let a bullet through (`bullet.pierced`).
pub fn on_pierced(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(pierce) = hit_marker::pierce(ctx)
        && through_wall(pierce)
    {
        WALLED.insert(ctx.thread(), pierce.bullet);
    }
    Flow::Continue
}

/// A bullet's hit written into its shooter's collector (`damage_collector.hit`).
/// One made before is a re-simulation's: the hud already drew it.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(hit) = hit_marker::collector_hit(ctx) {
        let thread = ctx.thread();
        let made = (hit.bullet, hit.collected);
        if !MADE.insert(thread, made) {
            return Flow::Continue;
        }
        let walled = WALLED.holds(thread, hit.bullet);
        MARKS[hit.shooter.index()].update(thread, |mark| Some(Mark::after_hit(mark, hit.collected, walled)));
    }
    Flow::Continue
}

/// draw_damage_collector with a changed collector, its copy taken
/// (`damage_collector.draw`).
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<HitMarkerWallsOnDrawExit> {
    let Some(drawn) = hit_marker::drawn(ctx) else {
        return Flow::Continue;
    };
    let mut quiet = false;
    for slot in &MARKS {
        let mark = slot.get(ctx.thread());
        let (next, hidden) = Mark::after_draw(mark, drawn);
        if next != mark {
            slot.set(ctx.thread(), next);
        }
        quiet |= hidden;
    }
    if quiet {
        return Flow::Exit(HitMarkerWallsOnDrawExit::Quiet);
    }
    // the marker shown (a reset collector, victim 0FFh, shows none): patch 286's hit registration
    if drawn.victim() != 0xFF {
        let (victim, time) = (drawn.victim(), drawn.time());
        crate::hit_registration::step(ctx.thread(), crate::hit_registration::Event::Marker { victim, time });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: u32 = 0x3000_F534;

    fn at(victim: u8, time: u32) -> Collected {
        Collected::for_test(MINE, victim, time)
    }

    fn pending() -> Mark {
        Mark::Pending(at(0, 0).collector())
    }

    #[test]
    fn a_clear_hit_waits_for_the_draw() {
        assert_eq!(Mark::after_hit(None, at(3, 100), false), pending());
        assert_eq!(Mark::after_hit(Some(Mark::Walled(at(3, 100))), at(3, 100), false), pending());
        assert_eq!(Mark::after_draw(Some(pending()), at(3, 100)), (None, false));
    }

    #[test]
    fn a_walled_hit_hides_unless_a_clear_one_waits() {
        assert_eq!(Mark::after_hit(None, at(3, 100), true), Mark::Walled(at(3, 100)));
        assert_eq!(Mark::after_hit(Some(pending()), at(3, 150), true), pending());
        let other = Collected::for_test(MINE + 0x10000, 3, 100);
        assert_eq!(Mark::after_hit(Some(Mark::Pending(other.collector())), at(3, 150), true), Mark::Walled(at(3, 150)));
        assert_eq!(Mark::after_draw(Some(Mark::Walled(at(3, 150))), at(3, 150)), (Some(Mark::Walled(at(3, 150))), true));
        assert_eq!(Mark::after_draw(Some(Mark::Walled(at(3, 150))), at(0xFF, 0)), (Some(Mark::Walled(at(3, 150))), false));
        assert_eq!(Mark::after_draw(Some(Mark::Walled(at(3, 150))), other), (Some(Mark::Walled(at(3, 150))), false));
    }

    #[test]
    fn walls_are_surfaces_of_armour_for_a_round() {
        let pierce = |kind, through| Pierce { bullet: BulletKey::for_test(1), kind, through };
        for wall in [0.10, 0.23, 20.0, f32::NAN] {
            assert!(through_wall(pierce(Some(HitType::Ranged), Through::surface(wall))));
        }
        for open in [0.0, -0.0] {
            assert!(!through_wall(pierce(Some(HitType::Ranged), Through::surface(open))));
        }
        assert!(!through_wall(pierce(Some(HitType::Ranged), Through::Receiver)));
        assert!(!through_wall(pierce(Some(HitType::Blunt), Through::surface(0.23))));
    }

    #[test]
    fn made_hits_are_told_by_bullet_collector_victim_and_time() {
        let bullet = BulletKey::for_test(1);
        let made = (bullet, at(3, 100));
        assert_eq!(made, (bullet, at(3, 100)));
        assert_ne!(made, (BulletKey::for_test(2), at(3, 100)));
        assert_ne!(made, (bullet, at(4, 100)));
        assert_ne!(made, (bullet, at(3, 101)));
        assert_ne!(made, (bullet, Collected::for_test(MINE + 0x10000, 3, 100)));
    }
}
