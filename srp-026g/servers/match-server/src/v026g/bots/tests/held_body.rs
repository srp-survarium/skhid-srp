//! A body the game holds where it is, whatever keys its bot sends (half through a handrail): a player alone gives that life up after half a
//! minute of trying (`stuck::Nowhere`). Through the polls and the worlds as in a match: between two worlds the server reckons the bot's body
//! on by its keys, and each world sets it back.

use super::*;

use crate::v026g::bots::objective::{LoneMode, Mode};
use crate::v026g::bots::tuning::CrewTunings;

/// Where the worlds show the body, on the open west half of the tests' field.
const HELD: Vec3 = Vec3::new(24.0, 0.0, 14.0);
/// The live matches' time between two worlds, about, and how far a world is behind the clock, ms.
const WORLD_MS: u32 = 2_000;
const BEHIND_MS: u32 = 300;

/// What a match showed of a bot alone in it.
struct Seen {
    /// Its notes, with the clock.
    notes: Vec<(u32, String)>,
    /// The farthest the server's reckoning had the body from where the worlds show it, metres.
    reckoned_m: f32,
}

impl Seen {
    fn self_kill(&self) -> Option<&(u32, String)> {
        self.notes.iter().find(|(_, text)| text.contains("self_kill: "))
    }
}

/// `ms` of a match whose worlds show the bot's body at [`HELD`]; those of the times `comes` says.
fn held(ms: u32, comes: impl Fn(u32) -> bool) -> Seen {
    let world = super::tactics::tests::field_with(super::tactics::tests::solo_points);
    let tunings = CrewTunings::new(Arc::new(Tuning::default()));
    let mut bots = Bots::new_with(0x4E1D, Mode::Lone(LoneMode::FreeForAll), 0, &[0, 1].map(Side::Lone), &[true, false], &[None; 2], tunings, Trace::none(0));
    bots.map_ready(world);
    bots.entered(0, true, 0);
    let mut seen = Seen { notes: Vec::new(), reckoned_m: 0.0 };
    // Its latest input: the keys, the yaw and the pitch, as the game takes them.
    let (mut keys, mut yaw, mut pitch) = (0, 0.0, 0.0);
    for clock in (1_000..=ms).step_by(25) {
        let mut notes = Vec::new();
        if clock % WORLD_MS == 0 && comes(clock) {
            let time = (clock - BEHIND_MS) / TICK_MS * TICK_MS;
            let fix = Fix { fall: None, controller: None, gates: None, jump: None, carrying: None, time, alive: true, inserted: 100, feet: Some(HELD), yaw, pitch, keys, speed: Some(0.0) };
            notes.extend(bots.fixed(0, fix, Some(1.0)));
        }
        let (made, polled) = bots.poll(Clock { clock, time_left_s: 600.0, total_s: 900.0, match_runs: true });
        for made in &made {
            let r = made.input.rotation;
            keys = made.input.actions;
            (yaw, pitch) = (half_value(u16::from_le_bytes([r[0], r[1]])), half_value(u16::from_le_bytes([r[2], r[3]])));
        }
        seen.notes.extend(notes.into_iter().chain(polled).map(|note| (clock, note.text)));
        if let Some(at) = bots.tracker.body(0).and_then(|body| body.estimate()) {
            seen.reckoned_m = seen.reckoned_m.max(at.feet.distance_xz(HELD));
        }
    }
    seen
}

/// The reckoning walks on metres between two worlds, and the body has still not moved.
#[test]
fn a_body_the_worlds_show_held_is_given_up_after_half_a_minute() {
    let seen = held(75_000, |_| true);
    assert!(seen.reckoned_m > 1.0, "the reckoning stood still too: {} m", seen.reckoned_m);
    let Some((clock, text)) = seen.self_kill() else {
        panic!("it never gave up: {:#?}", seen.notes);
    };
    assert!(text.contains("self_kill: nowhere") && text.contains("no key moved the body"), "{text}: {:#?}", seen.notes);
    assert!((30_000..=60_000).contains(clock), "at {clock} ms: {:#?}", seen.notes);
}

/// With no new world the server does not know where the body is: not a reason to give it up.
#[test]
fn a_body_no_new_world_shows_is_not_given_up() {
    let seen = held(75_000, |clock| clock <= 12_000);
    assert!(!seen.notes.iter().any(|(_, text)| text.contains("self_kill: nowhere")), "{:#?}", seen.notes);
}

/// Nor is the time without worlds held against it when they come again: the blind stop had taken its keys.
#[test]
fn the_time_without_worlds_does_not_count_when_they_come_again() {
    let seen = held(60_000, |clock| !(12_001..52_000).contains(&clock));
    assert!(!seen.notes.iter().any(|(_, text)| text.contains("self_kill: nowhere")), "{:#?}", seen.notes);
}
