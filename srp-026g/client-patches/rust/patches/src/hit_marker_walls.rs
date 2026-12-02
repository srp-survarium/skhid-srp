//! Patch 167: no white hit marker for a hit through a wall (the owner,
//! 2026-11-21; docs/notes/hit-marker-walls.md).
//!
//! - A bullet that went through a wall, a surface of armour above 0 (not
//!   glass, foliage, cloth, paper), is noted (by its key) when it does.
//! - Each bullet hit the game writes into a shooter's collector is kept: the
//!   bullet, what the collector then shows (whom, when) and whether the
//!   bullet was noted. A re-simulation making it again keeps it once.
//! - A changed collector is drawn without the marker when the hit it shows
//!   was made through a wall and no pellet of that shot hit the victim
//!   clear, as "Kill marker only" treats a hit; the draw still takes its
//!   copy. The kill's marker is another call.
//! - The draw decides from what the collector shows, not from what came
//!   before it: a rollback that changes or undoes hits leaves no mark behind.
//!
//! The notes are this game's alone: the collector and the bullets are the
//! world's, as they were.

#![forbid(unsafe_code)]

use crate::vostok::drug::HitType;
use crate::vostok::hit_marker::{self, BulletKey, Collected, Pierce, Through};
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

    fn iter<'a>(&'a self, thread: &'a Thread) -> impl Iterator<Item = T> + Clone + 'a {
        // Inserts fill the prefix in order. Once the ring wraps it has no empty slots.
        self.items.iter().map_while(|slot| slot.get(thread))
    }

    fn insert(&self, thread: &Thread, item: T) {
        if self.iter(thread).any(|noted| noted == item) {
            return;
        }
        let next = self.next.get(thread);
        self.items[next].set(thread, Some(item));
        self.next.set(thread, (next + 1) % NOTED);
    }
}

/// A bullet hit as this game made it: the bullet, what the collector showed
/// after it, and whether the bullet came through a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Made {
    bullet: BulletKey,
    collected: Collected,
    walled: bool,
}

/// Whether a collector showing `drawn` gets the marker: unless the hit it
/// shows was made here through a wall and no pellet of that shot hit the
/// same victim clear. A hit not made here (a loaded world's) shows, as in
/// the original.
fn shows(made: impl Iterator<Item = Made> + Clone, drawn: Collected) -> bool {
    let mut shown = made.clone().filter(|hit| hit.collected == drawn).peekable();
    shown.peek().is_none()
        || shown.any(|hit| {
            made.clone().any(|other| {
                !other.walled && other.collected.same_victim(drawn) && other.bullet.same_shot(hit.bullet)
            })
        })
}

// The bullet manager's 192 slots fit below its 256-bullet task threshold.
// The collector is drawn by st_draw (0x1F7F1F), after the mt_draw join (0x1F7D7F).
static WALLED: Recent<BulletKey> = Recent::new();
static MADE: Recent<Made> = Recent::new();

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
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(hit) = hit_marker::collector_hit(ctx) {
        let thread = ctx.thread();
        let walled = WALLED.iter(thread).any(|bullet| bullet == hit.bullet);
        MADE.insert(thread, Made { bullet: hit.bullet, collected: hit.collected, walled });
    }
    Flow::Continue
}

/// draw_damage_collector with a changed collector, its copy taken
/// (`damage_collector.draw`).
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<HitMarkerWallsOnDrawExit> {
    match hit_marker::drawn(ctx) {
        Some(drawn) if !shows(MADE.iter(ctx.thread()), drawn) => Flow::Exit(HitMarkerWallsOnDrawExit::Quiet),
        _ => Flow::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINE: u32 = 0x3000_F534;

    fn at(victim: u8, time: u32) -> Collected {
        Collected::for_test(MINE, victim, time)
    }

    fn hit(id: u32, shot: u32, collected: Collected, walled: bool) -> Made {
        Made { bullet: BulletKey::for_test(id, shot), collected, walled }
    }

    fn quiet(made: &[Made], drawn: Collected) -> bool {
        !shows(made.iter().copied(), drawn)
    }

    #[test]
    fn the_shown_hit_decides() {
        let made = [hit(1, 10, at(3, 100), false), hit(2, 20, at(3, 150), true), hit(3, 30, at(3, 200), true)];
        assert!(!quiet(&made, at(3, 100)));
        assert!(quiet(&made, at(3, 150)));
        assert!(quiet(&made, at(3, 200)));
        // A hit not made here, a loaded world's: as the original.
        assert!(!quiet(&made, at(3, 250)));
        assert!(!quiet(&made, Collected::for_test(MINE + 0x10000, 3, 150)));
    }

    #[test]
    fn a_clear_pellet_of_the_shot_shows_it() {
        let made = [hit(1, 10, at(3, 100), false), hit(2, 10, at(3, 100), true)];
        assert!(!quiet(&made, at(3, 100)));
        let made = [hit(1, 10, at(3, 100), true), hit(2, 10, at(3, 101), false), hit(3, 10, at(3, 102), true)];
        assert!(!quiet(&made, at(3, 102)));
        // Another victim's clear pellet, or another shot's clear hit, does not.
        let made = [hit(1, 10, at(4, 100), false), hit(2, 10, at(3, 100), true), hit(3, 5, at(3, 90), false)];
        assert!(quiet(&made, at(3, 100)));
    }

    #[test]
    fn walls_are_surfaces_of_armour_for_a_round() {
        let pierce = |kind, through| Pierce { bullet: BulletKey::for_test(1, 2), kind, through };
        for wall in [0.10, 0.23, 20.0, f32::NAN] {
            assert!(through_wall(pierce(Some(HitType::Ranged), Through::surface(wall))));
        }
        for open in [0.0, -0.0] {
            assert!(!through_wall(pierce(Some(HitType::Ranged), Through::surface(open))));
        }
        assert!(!through_wall(pierce(Some(HitType::Ranged), Through::Receiver)));
        assert!(!through_wall(pierce(Some(HitType::Blunt), Through::surface(0.23))));
    }
}
