//! A bot whose worlds show it held over its route, through the stages ([`Bots::fixed`]): what it shuts to its searches and tells the
//! match ([`Bots::fix_drops_shut`]).

use std::sync::Arc;

use mapdata::{LinkKind, Vec3};
use survarium::v026g::maps::RuleMode;

use crate::v026g::bots::Bots;
use crate::v026g::bots::body::Fix;
use crate::v026g::bots::body::tests::floor;
use crate::v026g::bots::path::{Route, Waypoint};
use crate::v026g::bots::side::Side;
use crate::v026g::bots::tactics::tests::field_with_solids;
use crate::v026g::bots::trace::Trace;
use crate::v026g::bots::tuning::Tuning;
use crate::v026g::drive::key;

/// The deck of the field, metres up.
const DECK_M: f32 = 4.0;

/// How long the worlds show the body held, ms: longer than the stuck watch waits.
const HELD_MS: u32 = 6_000;

/// The time between two worlds, ms.
const WORLDS_MS: usize = 500;

/// What a body held at the edge of a deck does about the drops there.
#[derive(Debug)]
struct Held {
    /// The landing of the drop off the edge where it stands.
    landing: Vec3,
    /// The landings it shuts to its searches.
    shut: Vec<Vec3>,
    /// The landings of the drops it tells the match it failed, one each time the stuck watch catches it.
    failed: Vec<Vec3>,
}

/// A body held at the edge of a deck with a drop at its feet. The next point of its route is the drop's landing, moved by `off`.
fn held_at_an_edge(off: Vec3) -> Held {
    let world = field_with_solids(&floor(20.0, 10.0, 30.0, 20.0, DECK_M), |_| {});
    let grid = &world.grid;
    let (top, landing) = grid
        .floors_in([28.0, 14.0, 30.0, 16.0])
        .filter(|&from| grid.position(from).y > DECK_M - 0.1)
        .find_map(|from| {
            let (to, _) = grid.links(from).find(|&(_, kind)| matches!(kind, LinkKind::Drop | LinkKind::GapDrop))?;
            Some((grid.position(from), grid.position(to)))
        })
        .expect("a drop off the deck");
    let point = |at: Vec3| Waypoint { at, node: 0, jump: None, low: false };
    let route = Route::new(vec![point(top), point(landing + off)]);
    let teams = Side::of_bytes(&[0, 1]);
    let mut bots = Bots::new(1, RuleMode::TeamDeathmatch, 0, &teams, &[true, false], &[None, None], Arc::new(Tuning::default()), Trace::none(0));
    bots.map_ready(world);
    let from = 1_000;
    for time in (from..=from + HELD_MS).step_by(WORLDS_MS) {
        let fix = Fix {
            time,
            alive: true,
            inserted: 100,
            feet: Some(top),
            yaw: 0.0,
            pitch: 0.0,
            keys: key::FORWARD,
            speed: None,
            fall: None,
            controller: None,
            gates: None,
            jump: None,
            carrying: None,
        };
        bots.fixed(0, fix, None);
        // The first world begins its life, which has no route, and each catch ends the one it has.
        let bot = bots.bots[0].as_mut().expect("the bot");
        bot.routing.route.get_or_insert_with(|| (route.clone(), landing + off));
    }
    let stuck = &mut bots.bots[0].as_mut().expect("the bot").stuck;
    Held {
        landing,
        shut: stuck.shut_landings(from + HELD_MS).map(|shut| shut.landing).collect(),
        failed: stuck.tell_failed_links().iter().map(|link| link.landing).collect(),
    }
}

/// Held at the top of its route's drop, a body shuts the drops there and tells the match its route's own.
#[test]
fn a_body_held_at_its_drops_top_tells_the_match() {
    let held = held_at_an_edge(Vec3::ZERO);
    assert!(held.shut.contains(&held.landing), "{held:?}");
    assert!(!held.failed.is_empty() && held.failed.iter().all(|&failed| failed == held.landing), "{held:?}");
}

/// Held over a leg that is none of the drops there, it shuts those drops and tells the match of none: the leg's end is no drop's
/// landing, and the match would keep every bot off it.
#[test]
fn a_body_held_over_a_walked_leg_tells_the_match_nothing() {
    let held = held_at_an_edge(Vec3::new(6.0, 0.0, 0.0));
    assert!(held.shut.contains(&held.landing), "{held:?}");
    assert!(held.failed.is_empty(), "{held:?}");
}
