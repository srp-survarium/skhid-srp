//! Publish native medical-effect timing without changing simulation state.
//!
//! A drug a bullet stopped (patch 84) shows red for a second: the slot's
//! drug was seen in use, and is now ended with time left (what
//! set_active(0) leaves; a spent drug has none), for the first
//! `INTERRUPTED_MS` of the local player's simulation clock after that was
//! first seen. What is kept between updates is each quick slot's drug
//! identity and that time: presentation only, nothing of the simulation.
//!
//! An oxygen tank's slot shows its countdown in Spring's blue while its
//! holder's Oxygen Rush runs (patch 180; the owner, 2026-11-23: "since both
//! are for speed").
//!
//! A worn artefact's slot shows one number, its power for its holder (patch
//! 109, docs/notes/artefacts.md); a restoring copy's climbs from the time it
//! was first seen restoring, which is kept with the copy's id.
#![forbid(unsafe_code)]
use crate::vostok::consumable::{DrugId, GameTime, Observed, Shown, Strength};
use crate::vostok::key_text::TANK_CELL;
use crate::vostok::{ConsumableActivityOnUpdateExit, Context, Flow, GameCell, QuickSlotActivity};

/// The hud's cells: the six quick keys' and the worn tank's (patch 254).
const CELLS: usize = TANK_CELL as usize + 1;

/// How long a stopped drug's slot shows red (the owner, 2026-10-31).
const INTERRUPTED_MS: u32 = 1000;

/// What a quick slot's last update saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Idle,
    InUse(DrugId),
    /// Stopped while seen in use, first seen so at `at`.
    Stopped { drug: DrugId, at: GameTime },
    /// Artefact `id` restoring towards the use that is back at `back`, first seen so at `since`.
    Restoring { id: u8, back: GameTime, since: GameTime },
}

static SEEN: GameCell<[Seen; CELLS]> = GameCell::new([Seen::Idle; CELLS]);

/// One update of a slot: what it saw before and sees now, at `now`.
///
/// A restoring artefact's number climbs (the owner, 2026-12-12: "ui is updated only like once a
/// minute"; 2026-12-17: "it should still be one number") from the power it was first seen to work
/// with, after its use or a pause, to its power once the next use is back, reached at that use's
/// instant; it then climbs on from there towards the following one.
fn step(seen: Seen, observed: Observed, now: GameTime) -> (Seen, Shown) {
    match (seen, observed) {
        (_, Observed::Idle) => (Seen::Idle, Shown::Inactive),
        (_, Observed::Artefact { id, wear, rate, strength: Strength::Steady(power) }) => {
            (Seen::Idle, Shown::Artefact { id, wear, rate, power })
        }
        (seen, Observed::Artefact { id, wear, rate, strength: Strength::Restoring { power, next, left } }) => {
            let back = now.after(left);
            let since = match seen {
                Seen::Restoring { id: was, back: then, since } if was == id && then == back => since,
                _ => now,
            };
            let power = power.towards(next, now.since(since), left);
            (Seen::Restoring { id, back, since }, Shown::Artefact { id, wear, rate, power })
        }
        (_, Observed::Boosted) => (Seen::Idle, Shown::Boosted),
        (_, Observed::Disabled) => (Seen::Idle, Shown::Disabled),
        (_, Observed::InUse { drug, course }) => (Seen::InUse(drug), Shown::InUse(course)),
        (Seen::InUse(was), Observed::Stopped { drug }) if was == drug => {
            (Seen::Stopped { drug, at: now }, Shown::Interrupted)
        }
        (Seen::Stopped { drug: was, at }, Observed::Stopped { drug }) if was == drug => {
            let shown = if now.since(at) < INTERRUPTED_MS { Shown::Interrupted } else { Shown::Inactive };
            (seen, shown)
        }
        // Ended with time left, never seen in use: a previous life's drug,
        // a late join's, another item in the slot.
        (_, Observed::Stopped { .. }) => (Seen::Idle, Shown::Inactive),
    }
}

pub fn on_update(ctx: &mut Context<'_>) -> Flow<ConsumableActivityOnUpdateExit> {
    if let Some(slot) = QuickSlotActivity::at_update(ctx) {
        let index = slot.slot();
        if index < CELLS {
            let mut seen = SEEN.get(ctx.thread());
            let (next, shown) = step(seen[index], slot.observed(), slot.now());
            seen[index] = next;
            SEEN.set(ctx.thread(), seen);
            slot.publish(shown);
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::consumable::Course;

    fn run(observed: &[(Observed, u32)]) -> std::vec::Vec<Shown> {
        let mut seen = Seen::Idle;
        observed.iter().map(|&(o, t)| {
            let (next, shown) = step(seen, o, GameTime::at(t));
            seen = next;
            shown
        }).collect()
    }

    const A: DrugId = DrugId::new(0x1000);
    const B: DrugId = DrugId::new(0x2000);
    fn using(drug: DrugId) -> Observed {
        Observed::InUse { drug, course: Course::waiting(900, 2000) }
    }
    fn stopped(drug: DrugId) -> Observed {
        Observed::Stopped { drug }
    }

    #[test]
    fn a_stop_shows_red_for_a_second() {
        let shown = run(&[(using(A), 0), (stopped(A), 100), (stopped(A), 1099), (stopped(A), 1100), (stopped(A), 5000)]);
        assert_eq!(shown[1..], [Shown::Interrupted, Shown::Interrupted, Shown::Inactive, Shown::Inactive]);
    }

    #[test]
    fn a_natural_end_a_death_or_a_stale_drug_shows_none() {
        assert_eq!(run(&[(using(A), 0), (Observed::Idle, 50)])[1], Shown::Inactive);
        // dead: the reader says Idle; after the respawn the old drug's timers
        // still say stopped, never seen in use in this life
        assert_eq!(run(&[(using(A), 0), (Observed::Idle, 50), (stopped(A), 8000)])[2], Shown::Inactive);
        assert_eq!(run(&[(stopped(A), 0)])[0], Shown::Inactive);
        assert_eq!(run(&[(using(B), 0), (stopped(A), 50)])[1], Shown::Inactive);
    }

    #[test]
    fn an_artefact_a_coil_disables_shows_grey_while_it_does() {
        let shown = run(&[(Observed::Disabled, 0), (Observed::Disabled, 9000), (Observed::Idle, 10000)]);
        assert_eq!(shown, [Shown::Disabled, Shown::Disabled, Shown::Inactive]);
    }

    #[test]
    fn a_tank_in_oxygen_rush_shows_blue_until_it_ends() {
        let shown = run(&[(Observed::Boosted, 0), (Observed::Boosted, 50), (Observed::Idle, 100)]);
        assert_eq!(shown, [Shown::Boosted, Shown::Boosted, Shown::Inactive]);
    }

    #[test]
    fn a_rollback_that_takes_the_hit_back_ends_the_red() {
        let shown = run(&[(using(A), 0), (stopped(A), 100), (using(A), 150), (Observed::Idle, 3000)]);
        assert!(matches!(shown[2], Shown::InUse(_)));
        assert_eq!(shown[3], Shown::Inactive);
        // the clock run back by a rollback keeps it red, not expired
        assert_eq!(run(&[(using(A), 0), (stopped(A), 500), (stopped(A), 400)])[2], Shown::Interrupted);
    }

    /// An Onyx of a holder with the whole Pilgrim set (x1.15) and the Artifact-master (90 % kept):
    /// its number, in millionths, and the count the slot is told.
    fn onyx(observed: &[(u8, u16, Strength, u32)]) -> std::vec::Vec<(u16, u32)> {
        use srp_validate::world::{ArtefactWear, WearRate};
        let observed: std::vec::Vec<_> = observed.iter().map(|&(id, uses, strength, t)| {
            (Observed::Artefact { id, wear: ArtefactWear::new(uses), rate: WearRate::Master, strength }, t)
        }).collect();
        run(&observed).into_iter().map(|shown| match shown {
            Shown::Artefact { wear, power, .. } => (wear.uses(), power.millionths()),
            other => panic!("{other:?}"),
        }).collect()
    }

    #[test]
    fn a_restoring_artefact_climbs_from_its_power_to_the_next_use_s_as_it_comes_back() {
        let (fresh, one, two) = (1.15, 0.9 * 1.15, 0.81 * 1.15);
        let steady = Strength::steady;
        let back = |power, next, left| Strength::restoring(power, next, left);
        // Fresh, active (the press paid its use: told the count it fires with), its cooldown
        // starting with the first use back 62 s on: at the power after the use, then climbing to
        // the fresh power at that instant.
        let shown = onyx(&[(7, 0, steady(fresh), 1_000), (7, 0, steady(fresh), 2_000),
            (7, 1, back(one, fresh, 62_000), 5_000), (7, 1, back(one, fresh, 31_000), 36_000),
            (7, 1, back(one, fresh, 1), 66_999), (7, 0, steady(fresh), 67_000)]);
        assert_eq!(shown, [(0, 1_150_000), (0, 1_150_000), (1, 1_035_000), (1, 1_092_500), (1, 1_149_998), (0, 1_150_000)]);
        // Two spent: the second use's climb ends where the first's begins, at its instant.
        let shown = onyx(&[(7, 2, back(two, one, 112_500), 100_000), (7, 2, back(two, one, 1), 212_499),
            (7, 1, back(one, fresh, 125_000), 212_500), (7, 1, back(one, fresh, 87_500), 250_000)]);
        assert_eq!(shown, [(2, 931_500), (2, 1_034_999), (1, 1_035_000), (1, 1_069_500)]);
        // Pressed mid-climb: it fires with its power, not the climb's, and the next climb starts
        // from the power after the use.
        let shown = onyx(&[(7, 1, back(one, fresh, 125_000), 0), (7, 1, back(one, fresh, 62_500), 62_500),
            (7, 1, steady(one), 62_550), (7, 2, back(two, one, 120_000), 65_000)]);
        assert_eq!(shown, [(1, 1_035_000), (1, 1_092_500), (1, 1_035_000), (2, 931_500)]);
        // Another copy in the cell, or the same one towards another instant, starts its own climb.
        let shown = onyx(&[(7, 1, back(one, fresh, 125_000), 0), (8, 1, back(one, fresh, 62_500), 62_500),
            (8, 1, back(one, fresh, 100_000), 62_550)]);
        assert_eq!(shown, [(1, 1_035_000), (1, 1_035_000), (1, 1_035_000)]);
    }
}
