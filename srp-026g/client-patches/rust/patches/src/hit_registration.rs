//! Patch 286's hit registration (docs/notes/perf-readout.md, "Hit
//! registration"; `srp_validate::hit_report`): of the local player's (in a
//! replay the watched one's) shots, the hit markers the hud showed and the
//! hits the simulation confirmed, counted where the game decides each:
//!
//! - a shot: a bullet `bullet_manager::emit_bullet` made for the player
//!   (`bullet.emitted`), one a fire time (a shotgun's pellets share it; a
//!   re-simulated tick emits the same shot at the same time again);
//! - a hit: the player's bullet writing into its collector
//!   (`damage_collector.hit`), by victim and time (a re-simulation writes the
//!   same again);
//! - a marker: patch 167's draw of the changed collector when it did not keep
//!   it quiet (`hit_marker_walls::on_draw`): it shows the hits of its victim
//!   and time;
//! - a confirmed hit: the world's hit event (type 2) of the player on another
//!   handed sealed (`hud.world_event_hit`), past the event horizon;
//! - a kill or a death: the world's kill event (type 0) of the player on
//!   another, or of another on the player, handed sealed (`kill_feed.line`);
//!   both died when the two are of the same two players within
//!   [`TRADE_MS`] of each other;
//! - a marker settles once the world sealed past its time (each frame's
//!   `game_world.after_move`, against the sealed time the walker of the frame
//!   before had reached): confirmed when one of its hits was, else counted as
//!   a marker with no confirmed hit.
//!
//! The counts are a recording's (perf_collect starts them with the match);
//! counted on the game's thread only while a match is recorded.

#![forbid(unsafe_code)]

use crate::vostok::Lock;
use crate::vostok::Thread;
use crate::vostok::types::Place;
use srp_validate::hit_report::{Counts, MAX_COUNT, MAX_KILLS, TRADE_MS};

/// The recent shots, hits and markers kept to tell a re-simulation's copy
/// and to settle: a re-simulation goes back at most the 500 ms horizon, and
/// a player fires, hits and is shown far fewer in it.
const SHOTS: usize = 64;
const HITS: usize = 64;
const MARKERS: usize = 32;
/// The player's last kills and deaths kept to pair them: a trade's two are
/// 100 ms apart.
const FALLS: usize = 8;

/// A kept kill of the player's, or a death of his: the other player, when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fall {
    other: Place,
    time: u32,
}

/// A hit as the collector holds it: whom, when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hit {
    victim: u8,
    time: u32,
    shown: Shown,
}

/// Whether a marker showed a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    NotYet,
    Shown,
}

/// A marker the hud showed: of the hits of a victim at a time, until its
/// time is sealed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marker {
    victim: u8,
    time: u32,
    outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// None of its hits confirmed yet.
    Open,
    /// One of its hits was.
    Confirmed,
}

/// A ring of the last `N` of something, the oldest overwritten.
#[derive(Clone, Copy)]
struct Ring<T, const N: usize> {
    items: [Option<T>; N],
    next: usize,
}

impl<T: Copy, const N: usize> Ring<T, N> {
    const EMPTY: Ring<T, N> = Ring { items: [None; N], next: 0 };

    /// Adds `item`; the one it overwrote, if any.
    fn push(&mut self, item: T) -> Option<T> {
        let old = self.items[self.next].replace(item);
        self.next = (self.next + 1) % N;
        old
    }

    fn iter_mut(&mut self) -> impl Iterator<Item = &mut Option<T>> {
        self.items.iter_mut()
    }

    fn any(&self, f: impl Fn(&T) -> bool) -> bool {
        self.items.iter().flatten().any(f)
    }
}

/// A recording's hit registration.
#[derive(Clone, Copy)]
struct Registration {
    /// The player counted (the network client's local player: in a replay
    /// the watched one), as the last frame found it.
    player: Option<Place>,
    counts: Counts,
    shots: Ring<u32, SHOTS>,
    hits: Ring<Hit, HITS>,
    markers: Ring<Marker, MARKERS>,
    kills: Ring<Fall, FALLS>,
    deaths: Ring<Fall, FALLS>,
    /// The sealed time the walker had reached as of the last frame's start.
    sealed: Option<u32>,
}

/// What happens to a recording's hit registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A frame's move is done: the player, and the time the world is sealed
    /// to now (this frame's walker will hand the hits up to it).
    Frame { player: Option<Place>, sealed: Option<u32> },
    /// A bullet emitted: its shooter, its fire time.
    Emitted { shooter: Place, fired: u32 },
    /// A bullet's hit written into its shooter's collector.
    Hit { shooter: Place, victim: u8, time: u32 },
    /// The hud showed the player's marker of the hits of `victim` at `time`.
    Marker { victim: u8, time: u32 },
    /// A hit event handed sealed.
    Sealed { shooter: Place, victim: Place, time: u32 },
    /// A kill event handed sealed (no killer: a zone's, a fall's).
    Killed { killer: Option<Place>, victim: Place, time: u32 },
}

fn add(count: &mut u32) {
    *count = count.saturating_add(1).min(MAX_COUNT);
}

fn add_fall(count: &mut u16) {
    *count = count.saturating_add(1).min(MAX_KILLS);
}

impl Registration {
    const EMPTY: Registration = Registration {
        player: None,
        counts: Counts {
            shots: 0,
            markers: 0,
            confirmed: 0,
            markers_unconfirmed: 0,
            confirmed_unmarked: 0,
            markers_unsettled: 0,
            kills: 0,
            deaths: 0,
            both_died: 0,
        },
        shots: Ring::EMPTY,
        hits: Ring::EMPTY,
        markers: Ring::EMPTY,
        kills: Ring::EMPTY,
        deaths: Ring::EMPTY,
        sealed: None,
    };

    fn mine(&self, place: Place) -> bool {
        self.player == Some(place)
    }

    /// The one transition.
    fn step(&mut self, event: Event) {
        match event {
            Event::Frame { player, sealed } => {
                if let Some(before) = self.sealed {
                    self.settle(before);
                }
                self.player = player;
                self.sealed = sealed;
            }
            Event::Emitted { shooter, fired } => {
                if self.mine(shooter) && !self.shots.any(|&t| t == fired) {
                    self.shots.push(fired);
                    add(&mut self.counts.shots);
                }
            }
            Event::Hit { shooter, victim, time } => {
                if self.mine(shooter) && !self.hits.any(|h| h.victim == victim && h.time == time) {
                    self.hits.push(Hit { victim, time, shown: Shown::NotYet });
                }
            }
            Event::Marker { victim, time } => {
                add(&mut self.counts.markers);
                for hit in self.hits.iter_mut().flatten() {
                    if hit.victim == victim && hit.time == time {
                        hit.shown = Shown::Shown;
                    }
                }
                if let Some(old) = self.markers.push(Marker { victim, time, outcome: Outcome::Open }) {
                    self.settled(old);
                }
            }
            Event::Sealed { shooter, victim, time } => {
                if !self.mine(shooter) || shooter == victim {
                    return;
                }
                add(&mut self.counts.confirmed);
                let (v, shown) = (victim.index() as u8, Shown::Shown);
                if self.hits.any(|h| h.victim == v && h.time == time && h.shown == shown) {
                    for marker in self.markers.iter_mut().flatten() {
                        if marker.victim == v && marker.time == time {
                            marker.outcome = Outcome::Confirmed;
                        }
                    }
                } else {
                    add(&mut self.counts.confirmed_unmarked);
                }
            }
            Event::Killed { killer, victim, time } => {
                let Some(killer) = killer.filter(|&killer| killer != victim) else { return };
                let (mine, theirs, other, count) = if self.mine(killer) {
                    (&mut self.kills, &self.deaths, victim, &mut self.counts.kills)
                } else if self.mine(victim) {
                    (&mut self.deaths, &self.kills, killer, &mut self.counts.deaths)
                } else {
                    return;
                };
                // handed again (the hud's walk begun anew): the same kill
                let fall = Fall { other, time };
                if mine.any(|kept| *kept == fall) {
                    return;
                }
                mine.push(fall);
                add_fall(count);
                if theirs.any(|kept| kept.other == other && kept.time.abs_diff(time) <= TRADE_MS) {
                    add_fall(&mut self.counts.both_died);
                }
            }
        }
    }

    /// The markers whose time the world had sealed by `sealed` (the walker
    /// handed their hits sealed, if any): settled.
    fn settle(&mut self, sealed: u32) {
        let mut done = [None; MARKERS];
        for (slot, out) in self.markers.iter_mut().zip(done.iter_mut()) {
            if slot.is_some_and(|m| m.time <= sealed) {
                *out = slot.take();
            }
        }
        for marker in done.into_iter().flatten() {
            self.settled(marker);
        }
    }

    fn settled(&mut self, marker: Marker) {
        if marker.outcome == Outcome::Open {
            add(&mut self.counts.markers_unconfirmed);
        }
    }

    /// The counts now, the markers not settled yet among them.
    fn counts(&self) -> Counts {
        let open = self.markers.items.iter().flatten().count() as u16;
        Counts { markers_unsettled: open, ..self.counts }
    }
}

/// The recording's registration, if one is kept: the game's thread and the
/// bullet manager's both reach it.
static REGISTRATION: Lock<Option<Registration>> = Lock::new(None);

/// A recording starts (None: none is kept, nothing counted).
pub fn start(thread: &Thread, recording: bool) {
    REGISTRATION.with(thread, |r| *r = recording.then_some(Registration::EMPTY));
}

/// Whether a recording is kept.
pub fn kept(thread: &Thread) -> bool {
    REGISTRATION.with(thread, |r| r.is_some())
}

/// An event of the recording, if one is kept.
pub fn step(thread: &Thread, event: Event) {
    REGISTRATION.with(thread, |r| {
        if let Some(r) = r {
            r.step(event);
        }
    });
}

/// The recording's counts now, if one is kept.
pub fn counts(thread: &Thread) -> Option<Counts> {
    REGISTRATION.with(thread, |r| r.as_ref().map(Registration::counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: u32) -> Place {
        Place::new(n).unwrap()
    }

    #[test]
    fn shots_hits_markers_and_confirmations() {
        let mut r = Registration::EMPTY;
        let me = place(3);
        r.step(Event::Frame { player: Some(me), sealed: Some(0) });
        // a shotgun shot (pellets at one time), emitted again by a re-simulation; another's shot
        for _ in 0..2 {
            for _ in 0..8 {
                r.step(Event::Emitted { shooter: me, fired: 1000 });
            }
        }
        r.step(Event::Emitted { shooter: place(4), fired: 1000 });
        r.step(Event::Emitted { shooter: me, fired: 1300 });
        // a hit on 5 at 1010 shown, made again by a re-simulation; a hit on 6 at 1310 never shown (a wall)
        r.step(Event::Hit { shooter: me, victim: 5, time: 1010 });
        r.step(Event::Marker { victim: 5, time: 1010 });
        r.step(Event::Hit { shooter: me, victim: 5, time: 1010 });
        r.step(Event::Hit { shooter: me, victim: 6, time: 1310 });
        // a marker of a hit a late input took back (7 at 1350)
        r.step(Event::Hit { shooter: me, victim: 7, time: 1350 });
        r.step(Event::Marker { victim: 7, time: 1350 });
        let c = r.counts();
        assert_eq!((c.shots, c.markers, c.confirmed, c.markers_unsettled), (2, 2, 0, 2));
        // the walker hands 5 and 6 sealed; another's sealed hit is not counted
        r.step(Event::Frame { player: Some(me), sealed: Some(1400) });
        r.step(Event::Sealed { shooter: me, victim: place(5), time: 1010 });
        r.step(Event::Sealed { shooter: me, victim: place(6), time: 1310 });
        r.step(Event::Sealed { shooter: place(4), victim: place(5), time: 1012 });
        // next frame: both markers settled against 1400, 7's with no confirmed hit
        r.step(Event::Frame { player: Some(me), sealed: Some(1450) });
        let c = r.counts();
        let none = Counts::default();
        assert_eq!(c, Counts { shots: 2, markers: 2, confirmed: 2, markers_unconfirmed: 1, confirmed_unmarked: 1, ..none });
        assert!(srp_validate::hit_report::Summary::new(
            srp_validate::hit_report::When::Ended, c, srp_validate::hit_report::Trial::None).is_some());
    }

    #[test]
    fn a_death_near_the_players_kill_of_his_killer_is_a_trade() {
        let mut r = Registration::EMPTY;
        let (me, a, b) = (place(3), place(5), place(6));
        r.step(Event::Frame { player: Some(me), sealed: None });
        let killed = |killer, victim, time| Event::Killed { killer: Some(killer), victim, time };
        // I kill 5 at 1000 and he kills me at 1050: both died; handed again, the same two
        for _ in 0..2 {
            r.step(killed(me, a, 1000));
            r.step(killed(a, me, 1050));
        }
        // 6 kills me at 9000 and I kill him at 9100, the death first: both died
        r.step(killed(b, me, 9000));
        r.step(killed(me, b, 9100));
        // a kill 101 ms from the death, a death by another than the one killed, others' kills: none
        r.step(killed(me, a, 20_000));
        r.step(killed(a, me, 20_101));
        r.step(killed(me, a, 30_000));
        r.step(killed(b, me, 30_010));
        r.step(killed(a, b, 30_020));
        // no killer (a zone), a kill of oneself: neither a kill nor a death by a player
        r.step(Event::Killed { killer: None, victim: me, time: 40_000 });
        r.step(killed(me, me, 41_000));
        let c = r.counts();
        assert_eq!((c.kills, c.deaths, c.both_died), (4, 4, 2));
        assert!(srp_validate::hit_report::Summary::new(
            srp_validate::hit_report::When::Ended, c, srp_validate::hit_report::Trial::None).is_some());
    }

    #[test]
    fn a_marker_overwritten_unsettled_is_counted_by_its_outcome() {
        let mut r = Registration::EMPTY;
        r.step(Event::Frame { player: Some(place(0)), sealed: None });
        for t in 0..(MARKERS as u32 + 1) {
            r.step(Event::Marker { victim: 1, time: t });
        }
        let c = r.counts();
        assert_eq!((c.markers, c.markers_unconfirmed, c.markers_unsettled), (33, 1, 32));
    }
}
