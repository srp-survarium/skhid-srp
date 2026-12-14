//! What a bot and its team know (`docs/notes/player_bots_research.md` B1,
//! "Knowledge (Brewer)"): every enemy fact carries the sense it came by
//! ([`Source`]), so the fairness rules of `player_bots_behaviour.md` §2 are
//! rules on types:
//! - the motor aims only at a [`SeenTrack`], which only [`Memory`] makes,
//!   and only from a sight older than the noticing delay: "never aim at
//!   what no sense gave" and "never react faster than noticing" cannot be
//!   broken by a play;
//! - a teammate's word ([`Source::Told`]) and the cheats
//!   ([`Source::Cheat`]) steer routes and where to look, never a shot;
//! - an enemy not sensed for a while becomes a last known position that
//!   fades, then is dropped.

use mapdata::Vec3;

use super::tuning::{CheatTuning, SenseTuning};
use super::view::{BatteryState, MatchView, Place};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CheatKind {
    Thief,
    Radar,
}

/// How a fact came to the bot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Seen,
    Heard,
    /// A bot teammate's callout.
    Told {
        by: Place,
    },
    /// What a human's HUD shows (the kill feed, markers).
    Hud,
    Cheat(CheatKind),
}

impl Source {
    /// How much the bot trusts a report of this kind: its own sight over
    /// its own hearing over a teammate's word (and the HUD) over a cheat.
    pub fn strength(self) -> u8 {
        match self {
            Self::Seen => 3,
            Self::Heard => 2,
            Self::Told { .. } | Self::Hud => 1,
            Self::Cheat(_) => 0,
        }
    }

    /// The team's own senses: a bot's sight or hearing, a teammate's word.
    pub fn own(self) -> bool {
        matches!(self, Self::Seen | Self::Heard | Self::Told { .. })
    }

    /// A track of this kind sensed within this, ms, is fresh: a weaker
    /// report does not replace it. A sight for a moment (as before: a heard
    /// shot from where he went is better than a sight half a second old),
    /// the rest for [`FRESH_MS`].
    pub fn fresh_ms(self) -> u32 {
        match self {
            Self::Seen => 500,
            _ => FRESH_MS,
        }
    }
}

/// A heard or told track sensed within this, ms, is fresh: a weaker report
/// does not replace it (a teammate's callout does not wipe what the bot
/// heard itself a moment ago; play 6's heard shot is as long).
pub const FRESH_MS: u32 = 1_500;

/// The sight windows' defaults (`SenseTuning::sight_untested_ms` and
/// `sight_grace_ms`), ms, on the information clock. `MatchView::clock` is
/// the server's clock: a player's ping changes only how accurate the
/// estimate of his body is, never these.
///
/// A sight that no look has tested goes on this long, ms on the information
/// clock (`MatchView::clock`, what every sight is stamped with): the
/// longest think gap (`ThinkTuning::think_ms`, 400) and a tick (50). A
/// look not made (a starved ray budget, a think not yet due) is no loss of
/// sight, but only this long: after it the next think's test must have its
/// rays, or a starved budget would be sight through a wall.
pub const SIGHT_UNTESTED_MS: u32 = 450;

/// A sight whose look failed (out of range, out of view, blocked) goes on
/// this long, ms on the information clock, from that look: a look away
/// from a corner, a body behind a post. A look that finds him again inside
/// it takes the failure back. At least the target's look gap
/// (`aimpoint::LOOK_AGAIN_MS`, 100) and a tick (50), or one look that
/// found him again could not come in time. 250 ms is the human measurement
/// (247 live recordings, 7,694 breaks of the line of sight on the mesh: a
/// player keeps the trigger down with no change until about 200 ms after
/// a break, and after an occlusion of 500 ms or less 75 % keep it held and
/// fire again at 200 ms; the range is 150 to 400, resolution 100 to 150
/// ms); `SenseTuning::sight_grace_ms` tunes it for the bench.
pub const SIGHT_GRACE_MS: u32 = 250;

// The default grace covers the look gap and a tick.
const _: () = assert!(SIGHT_GRACE_MS >= super::aimpoint::LOOK_AGAIN_MS + 50);

/// The default of `CheatTuning::sight_hold_ms`, ms: the most a sight that is
/// not the target's goes on with no test (the target is looked at every
/// tick). Not shorter than the longest think gap and a tick: a visible
/// enemy is tested at a think, every 200 to 400 ms, and a hold that ends
/// before the next test blanks him for the rest of the gap (the cadence
/// fault the sight refresh is for).
pub const SIGHT_HOLD_MS: u32 = 450;

/// A tick, ms: the hold to the next think reaches one tick past it.
const TICK_MS: u32 = 50;

/// How long a sight goes on without a new sensing when the sight refresh is off (the tip's rule), ms
/// on the tick clock of the read: the last sensing within this.
pub const LEGACY_SIGHT_MS: u32 = 400;

/// The sight windows a [`Memory`] reads ([`SenseTuning`]'s and
/// [`CheatTuning`]'s numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SightWindow {
    /// The sight refresh (`SenseTuning::sight_refresh`). Off: a sight is read as it was before it, on the
    /// tick clock of the read, up to [`LEGACY_SIGHT_MS`] after its last sensing, by a think's sensing alone;
    /// no look, grace or hold is used, and none changes a track.
    pub refresh: bool,
    pub grace_ms: u32,
    pub untested_ms: u32,
    /// A sight that is not the target's goes on without a test at most this
    /// long (`CheatTuning::sight_hold_ms`), and at most `untested_ms`, and
    /// only until the bot's own next think and a tick, the test that comes next.
    pub hold_ms: u32,
}

impl Default for SightWindow {
    /// The refresh off, as the tuning's default is.
    fn default() -> Self {
        Self {
            refresh: false,
            grace_ms: SIGHT_GRACE_MS,
            untested_ms: SIGHT_UNTESTED_MS,
            hold_ms: 0,
        }
    }
}

impl SightWindow {
    /// The refresh on with the windows of the alias that turns it all on (`SRP_BENCH_SIGHT_REFRESH`): the
    /// grace of 250 ms, the untested bound of 450 and the hold of 450 to the next think.
    pub fn refreshed() -> Self {
        Self {
            refresh: true,
            hold_ms: SIGHT_HOLD_MS,
            ..Self::default()
        }
    }

    /// The tuning's windows.
    pub fn of(sense: &SenseTuning, cheats: &CheatTuning) -> Self {
        Self {
            refresh: true,
            grace_ms: sense.sight_grace_ms,
            untested_ms: sense.sight_untested_ms,
            hold_ms: cheats.sight_hold_ms,
        }
    }

    /// Until when a sight not the target's, tested at `time` by a bot whose
    /// next think is at `next_think` (if it knows), is held: to that think
    /// and a tick, or `hold_ms` from the test, whichever is first, and
    /// never past `untested_ms`.
    fn held_until(self, time: u32, next_think: Option<u32>) -> u32 {
        let by_think = next_think.map_or(u32::MAX, |next| next.saturating_add(TICK_MS));
        by_think
            .min(time + self.hold_ms)
            .min(time + self.untested_ms)
            .max(time)
    }
}

/// Why a look at a live sight found nobody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// Farther than `SenseTuning::sight_m`.
    Range,
    /// Outside the view's width (`SenseTuning::view_deg`) at the bot's yaw.
    Cone,
    /// No part of him shows on the bullet mesh.
    Blocked,
    /// No part of him shows, and a smoke cloud hides some (`smoke.rs`): lost as behind a wall.
    Smoke,
    /// Dead, gone, or another life than the one seen (`PlaceView::spawned`).
    Dead,
}

/// What a look at one live sight came to (`sense::look`). A sight ends only
/// by a failed look: one not made is not a negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookOutcome {
    Seen,
    Failed(Miss),
    /// Not tested: the rays ran out. The sight keeps its state, up to
    /// [`SIGHT_UNTESTED_MS`].
    Untested,
}

/// A sense's report: who, where (with its error), when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Percept {
    pub who: Place,
    pub at: Vec3,
    pub error_m: f32,
    pub time: u32,
    pub source: Source,
    /// Seen moving or firing: noticed sooner.
    pub busy: bool,
}

/// [dead tracks] Why a percept of an enemy is of a dead man, if it is: he is dead in the view now, or the percept was sensed
/// no later than his latest death the view knows (`MatchView::deaths`, the last half minute; a callout or a sound made before
/// he died and taken after). Only a sight skipped the dead before (`sense.rs`); the sounds, the footsteps and the mates'
/// callouts did not, so a dead man came back as a track whose spot `Ctx::spot_lives` kept 20 s: 746 of 3,453 battery
/// refusals for "enemies by it" in the owner's final local matches of 2026-11-19 rested on dead men (match 6d6a4356: man 14
/// dead from 99,450 ms, weighed by bot 15 at 102,102).
pub fn dead_percept(percept: &Percept, view: &MatchView) -> Option<DeadPercept> {
    if view.place(percept.who).is_some_and(|p| !p.alive) {
        return Some(DeadPercept::DeadNow);
    }
    view.deaths
        .iter()
        .filter(|d| d.place == percept.who && percept.time <= d.time)
        .map(|d| d.time)
        .max()
        .map(|died| DeadPercept::BeforeDeath { died })
}

/// [dead tracks] How a percept is of a dead man ([`dead_percept`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadPercept {
    /// He is dead in the view now.
    DeadNow,
    /// He died at `died`, after the percept was sensed (he may have respawned since).
    BeforeDeath { died: u32 },
}

/// [dead tracks] The percepts of living men only ([`dead_percept`]); each one dropped is logged with its source, the proof of
/// the path that made it.
pub fn living(percepts: Vec<Percept>, view: &MatchView, me: Place) -> Vec<Percept> {
    percepts
        .into_iter()
        .filter(|p| match dead_percept(p, view) {
            Some(why) => {
                log::info!(
                    "player {me} (the server's bot) at {} ms: percept of dead player {} dropped ({why:?}): {:?} sensed at {} ms at ({:.1}, {:.1}, {:.1})",
                    view.clock,
                    p.who,
                    p.source,
                    p.time,
                    p.at.x,
                    p.at.y,
                    p.at.z
                );
                false
            }
            None => true,
        })
        .collect()
}

/// What a bot knows of one enemy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub who: Place,
    pub at: Vec3,
    pub error_m: f32,
    /// When it was last sensed.
    pub time: u32,
    pub source: Source,
    /// Since when it has been in sight without a break (`Seen` only).
    pub sight_since: Option<u32>,
    /// When it was last seen: set by every sight, kept when a weaker report (heard, told, HUD) later replaces `source` and
    /// `time` (Retreat's `safe_again` reads it).
    pub last_seen: Option<u32>,
    /// The noticing delay for this sight, ms.
    pub notice_ms: u32,
    /// The last place the bot's or its team's own senses gave (seen,
    /// heard, told) and when: a cheat's place does not count.
    pub own: Option<(Vec3, u32)>,
    /// The first look since a sight that found him gone, when and why: the
    /// sight goes on [`SIGHT_GRACE_MS`] from it (`Seen` only).
    pub missed: Option<(u32, Miss)>,
    /// Until when the sight is held with no test if he is not the target
    /// ([`SightWindow::held_until`]; `Seen` only).
    pub held_until: u32,
}

impl Track {
    /// Whether a sight begun and not failed longer ago than
    /// [`SIGHT_GRACE_MS`] at `sight_now` (the information clock) can go on
    /// from a look that finds him: however long since the last one (the
    /// server stalled; a look that finds him is a test, which a stall does
    /// not make a negative).
    fn unbroken(&self, sight_now: u32, window: SightWindow) -> bool {
        if !window.refresh {
            return self.sight_since.is_some() && self.time + LEGACY_SIGHT_MS >= sight_now;
        }
        self.sight_since.is_some()
            && self
                .missed
                .is_none_or(|(at, _)| at + window.grace_ms >= sight_now)
    }

    /// Whether the sight is up at `sight_now`: [`Self::unbroken`] and last
    /// tested within the untested bound ([`SIGHT_UNTESTED_MS`]), or for an
    /// enemy that is not `target` within the hold (`held_until`). What is
    /// read as a sight.
    fn sighted(&self, sight_now: u32, window: SightWindow, target: Option<Place>) -> bool {
        if !window.refresh {
            return self.time + LEGACY_SIGHT_MS >= sight_now;
        }
        let up_to = if target == Some(self.who) {
            self.time + window.untested_ms
        } else {
            self.held_until.min(self.time + window.untested_ms)
        };
        self.unbroken(sight_now, window) && up_to >= sight_now
    }
}

/// An enemy seen, and noticed: the only thing the motor may aim at. Made
/// only by [`Memory::seen`], and by [`Memory::in_sight`] for its one use:
/// the reflex taking back its own last target, lost a moment ago, before
/// he is noticed again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenTrack(Track);

impl SeenTrack {
    pub fn track(&self) -> &Track {
        &self.0
    }

    pub fn who(&self) -> Place {
        self.0.who
    }

    pub fn at(&self) -> Vec3 {
        self.0.at
    }
}

/// One bot's memory of the enemies.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    tracks: Vec<Track>,
    window: SightWindow,
    /// The owner's next think, if it is told ([`Self::set_next_think`]).
    next_think: Option<u32>,
    /// The reflex's target, which is looked at every tick and so is never
    /// held ([`SightWindow::hold_ms`]).
    target: Option<Place>,
    /// [measure] The sight refresh's activity, cumulative (nothing reads it to decide): the sights a look
    /// kept ([`Self::refresh_sight`]), and the times a think found a sight that is not the target's still up
    /// by the hold alone (no sensing of him at that think).
    refreshes: u32,
    hold_uses: u32,
}

impl Memory {
    /// [measure] The sights kept by a look so far.
    pub fn refreshes(&self) -> u32 {
        self.refreshes
    }

    /// [measure] The thinks that found a sight of a non-target up by the hold alone, so far.
    pub fn hold_uses(&self) -> u32 {
        self.hold_uses
    }

    /// The sight windows to read from now on (the tuning's).
    pub fn set_sight_window(&mut self, window: SightWindow) {
        self.window = window;
    }

    /// The bot's next think: a sight tested at a think is held to it.
    pub fn set_next_think(&mut self, next_think: u32) {
        self.next_think = Some(next_think);
    }

    /// The reflex's target: the one sight no hold applies to.
    pub fn set_sight_target(&mut self, target: Option<Place>) {
        self.target = target;
    }

    /// The sights begun and not ended (one failed past the grace is still
    /// listed until a think's sweep or the next sensing of it ends it): who,
    /// and since when (the enemies a think looks at first).
    pub fn live_sights(&self) -> impl Iterator<Item = (Place, u32)> + '_ {
        self.tracks.iter().filter_map(|track| {
            let since = track.sight_since?;
            (track.source == Source::Seen).then_some((track.who, since))
        })
    }

    /// Takes in a think's percepts. `notice_ms(percept)` is the noticing
    /// delay for a new sight, asked only when one begins (or a track is
    /// made); `forget_ms` and `drop_ms` the fading.
    pub fn update(
        &mut self,
        percepts: &[Percept],
        now: u32,
        notice_ms: impl Fn(&Percept) -> u32,
        forget_ms: u32,
        drop_ms: u32,
    ) {
        let (window, target, next_think) = (self.window, self.target, self.next_think);
        for percept in percepts {
            match self.tracks.iter_mut().find(|t| t.who == percept.who) {
                Some(track) => {
                    let seen = percept.source == Source::Seen;
                    // A report replaces the place only if it is no older
                    // than the track and not weaker than a fresh one: a
                    // teammate's callout (sensed a second or more ago) does
                    // not wipe the bot's own hearing, a cheat not a
                    // callout, and nothing a sight.
                    let fresh = track.time + track.source.fresh_ms() >= now;
                    let weaker = percept.source.strength() < track.source.strength();
                    let replaces = percept.time >= track.time && !(fresh && weaker);
                    if replaces {
                        track.at = percept.at;
                        track.error_m = percept.error_m;
                        track.source = percept.source;
                        if seen {
                            track.held_until = window.held_until(percept.time, next_think);
                        }
                    }
                    if percept.source.own()
                        && track.own.is_none_or(|(_, time)| percept.time >= time)
                    {
                        track.own = Some((percept.at, percept.time));
                    }
                    if seen {
                        track.last_seen = Some(track.last_seen.map_or(percept.time, |t| t.max(percept.time)));
                        // A sight goes on if the last one was a moment ago.
                        if !track.unbroken(percept.time, window) {
                            track.sight_since = Some(percept.time);
                            track.notice_ms = notice_ms(percept);
                            track.missed = None;
                        }
                        // A test that found him takes a failed look back.
                        if replaces {
                            track.missed = None;
                        }
                    } else if !track.sighted(percept.time, window, target) {
                        track.sight_since = None;
                    }
                    // When it was last sensed by a report it took: a weaker
                    // one it did not take keeps no sight alive (a cheat's
                    // place of a thief is no sight of him).
                    if replaces {
                        track.time = percept.time;
                    }
                }
                None => self.tracks.push(Track {
                    who: percept.who,
                    at: percept.at,
                    error_m: percept.error_m,
                    time: percept.time,
                    source: percept.source,
                    sight_since: (percept.source == Source::Seen).then_some(percept.time),
                    last_seen: (percept.source == Source::Seen).then_some(percept.time),
                    notice_ms: notice_ms(percept),
                    own: percept.source.own().then_some((percept.at, percept.time)),
                    missed: None,
                    held_until: window.held_until(percept.time, next_think),
                }),
            }
        }
        for track in &mut self.tracks {
            // Out of sight now.
            if !track.sighted(now, window, target) {
                track.sight_since = None;
            } else if window.refresh
                && track.sight_since.is_some()
                && track.source == Source::Seen
                && target != Some(track.who)
                && !percepts.iter().any(|p| p.who == track.who && p.source == Source::Seen)
            {
                self.hold_uses += 1;
            }
            // Not sensed for a while: a last known position, fading.
            if track.time + forget_ms < now {
                track.error_m += 0.5;
            }
        }
        self.tracks.retain(|track| track.time + drop_ms >= now);
    }

    /// The enemy at `who` seen now and noticed. `now` is the clock the
    /// noticing delay and the shot run on (the tick's); `sight_now` the
    /// information clock (`MatchView::clock`), which every sight is stamped
    /// with and its age is read on.
    ///
    /// The two differ by the input lead: since 0a3a5589 a tick's input is
    /// made 50 to 100 ms ahead of the match clock, and since 8e5b39db the
    /// reflex read the sight's age on that tick time against a stamp of
    /// the poll clock, so the 400 ms window was 300 ms in effect and a
    /// think gap over 300 ms lost a target in plain view. The lead is the
    /// time a decision takes effect, not the age of information.
    ///
    /// With the refresh off the sight is read on `now`, as it was before it.
    pub fn seen(&self, who: Place, now: u32, sight_now: u32) -> Option<SeenTrack> {
        let track = self.tracks.iter().find(|t| t.who == who)?;
        let since = track.sight_since?;
        (track.source == Source::Seen
            && now >= since + track.notice_ms
            && track.sighted(self.read_clock(now, sight_now), self.window, self.target))
        .then_some(SeenTrack(*track))
    }

    /// The clock a sight is read on: the information clock with the refresh, the tick's without.
    fn read_clock(&self, now: u32, sight_now: u32) -> u32 {
        if self.window.refresh { sight_now } else { now }
    }

    /// Every enemy seen now and noticed.
    pub fn all_seen(&self, now: u32, sight_now: u32) -> Vec<SeenTrack> {
        self.tracks
            .iter()
            .filter_map(|track| self.seen(track.who, now, sight_now))
            .collect()
    }

    /// A look at the live sight of `who` found him at `at` at `sight_clock`
    /// (`MatchView::clock`): the sight goes on from there. Not a sensing
    /// ([`Self::update`]): it touches only the track's time, place and own
    /// place, so nothing fades or is called out to the team, and a sight
    /// not begun or ended, or a look older than the track, is left as it
    /// is.
    pub fn refresh_sight(&mut self, who: Place, at: Vec3, sight_clock: u32) {
        let (window, next_think) = (self.window, self.next_think);
        if !window.refresh {
            return;
        }
        let Some(track) = self.tracks.iter_mut().find(|t| t.who == who) else {
            return;
        };
        if track.source != Source::Seen || !track.unbroken(sight_clock, window)
            || sight_clock < track.time
        {
            return;
        }
        self.refreshes += 1;
        track.time = sight_clock;
        track.at = at;
        track.own = Some((at, sight_clock));
        track.missed = None;
        track.held_until = window.held_until(sight_clock, next_think);
    }

    /// A look at the live sight of `who` at `sight_clock` found him gone,
    /// for `miss`. The first failure starts the grace ([`SIGHT_GRACE_MS`]),
    /// later ones do not extend it; his death ends the sight at once. The
    /// track keeps its last place.
    pub fn fail_sight(&mut self, who: Place, miss: Miss, sight_clock: u32) {
        let window = self.window;
        if !window.refresh {
            return;
        }
        let Some(track) = self.tracks.iter_mut().find(|t| t.who == who) else {
            return;
        };
        if track.source != Source::Seen || !track.unbroken(sight_clock, window) {
            return;
        }
        if miss == Miss::Dead {
            track.sight_since = None;
            track.missed = None;
        } else {
            track.missed.get_or_insert((sight_clock, miss));
        }
    }

    /// A look's outcome for the sight of `who`, whom it found at `at`: the
    /// sight kept, ended by a failure, or (untested) left as it is.
    pub fn looked(&mut self, who: Place, at: Vec3, outcome: LookOutcome, sight_clock: u32) {
        match outcome {
            LookOutcome::Seen => self.refresh_sight(who, at, sight_clock),
            LookOutcome::Failed(miss) => self.fail_sight(who, miss, sight_clock),
            LookOutcome::Untested => {}
        }
    }

    /// Everything known, however it came and however old.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// TEST ONLY: a memory that holds these tracks.
    #[cfg(test)]
    pub fn with_tracks(tracks: Vec<Track>) -> Self {
        Self { tracks, ..Self::default() }
    }

    /// An enemy died: it is not where it was.
    pub fn forget(&mut self, who: Place) {
        self.tracks.retain(|track| track.who != who);
    }
}

/// A teammate's death at a spot: danger there for a while (and a trade to
/// make).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DangerSpot {
    pub at: Vec3,
    pub time: u32,
    pub victim: Place,
}

/// A teammate's callout "shot from there": hit with no shooter it sensed,
/// it gives the direction its HUD's hit marker showed (no distance, no
/// shooter), from where it stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotFrom {
    pub by: Place,
    pub at: Vec3,
    /// The marker's direction (a yaw, radians, with the marker's error).
    pub bearing: f32,
    /// When the team knows it (the callout's delay after the hit).
    pub time: u32,
}

/// A battery of ours taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theft {
    pub battery: usize,
    /// Where it was last known.
    pub at: Vec3,
    pub time: u32,
    pub thief: Option<Place>,
}

/// A lane cell's side (CG-12's memory of each enemy human), m.
pub const LANE_CELL_M: f32 = 6.0;
/// A lane cell's count halves in this, ms: what he did minutes ago still
/// counts, what he did at the start fades.
pub const LANE_HALF_LIFE_MS: u32 = 180_000;
/// At most one place of a human a this, ms, goes into his lane: the count
/// is the time he was known there, not how many bots knew it.
pub const LANE_SAMPLE_MS: u32 = 1_000;

/// A 6 m cell of an enemy human's lanes: where he was known in it (the
/// mean of his places), how much (decayed by [`LANE_HALF_LIFE_MS`]) and
/// when last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneCell {
    pub cell: (i32, i32),
    pub at: Vec3,
    pub count: f32,
    pub time: u32,
}

impl LaneCell {
    /// Its count at `now`.
    pub fn count_at(&self, now: u32) -> f32 {
        decayed(self.count, now.saturating_sub(self.time))
    }
}

fn decayed(count: f32, ms: u32) -> f32 {
    count * 0.5f32.powf(ms as f32 / LANE_HALF_LIFE_MS as f32)
}

/// What the team knows of one enemy human for the whole match (Cologne
/// CG-12), only from its own senses and its HUD: his lanes (the cells of
/// his places the team saw, heard or was told), the batteries he stole
/// from us, and where he killed us (the kill feed: his kills went up as
/// one of us died).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnemyHuman {
    pub who: Place,
    pub cells: Vec<LaneCell>,
    /// When a place of his last went into his lanes.
    pub last: Option<u32>,
    /// The batteries he stole from us: (battery, when).
    pub thefts: Vec<(usize, u32)>,
    /// Where he killed one of us, and when.
    pub kills: Vec<(Vec3, u32)>,
    /// His kills as the scoreboard last showed them.
    kills_shown: u32,
}

/// The team's memory of each enemy human ([`EnemyHuman`]), kept for the
/// match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HumanLanes {
    pub humans: Vec<EnemyHuman>,
}

impl HumanLanes {
    pub fn get(&self, who: Place) -> Option<&EnemyHuman> {
        self.humans.iter().find(|h| h.who == who)
    }

    fn human_mut(&mut self, who: Place) -> &mut EnemyHuman {
        let i = match self.humans.iter().position(|h| h.who == who) {
            Some(i) => i,
            None => {
                self.humans.push(EnemyHuman {
                    who,
                    ..Default::default()
                });
                self.humans.len() - 1
            }
        };
        &mut self.humans[i]
    }

    /// The team knew `who` at `at` (sensed at `time`): one place a
    /// [`LANE_SAMPLE_MS`] goes into his lanes.
    pub fn knew(&mut self, who: Place, at: Vec3, time: u32) {
        let human = self.human_mut(who);
        if human.last.is_some_and(|last| time < last + LANE_SAMPLE_MS) {
            return;
        }
        human.last = Some(time);
        let cell = (
            (at.x / LANE_CELL_M).floor() as i32,
            (at.z / LANE_CELL_M).floor() as i32,
        );
        match human.cells.iter_mut().find(|c| c.cell == cell) {
            Some(c) => {
                let count = c.count_at(time);
                c.at = (c.at * count + at) * (1.0 / (count + 1.0));
                c.count = count + 1.0;
                c.time = time;
            }
            None => human.cells.push(LaneCell {
                cell,
                at,
                count: 1.0,
                time,
            }),
        }
    }

    /// He stole `battery` from us at `time` (the HUD's theft); a theft is
    /// counted once.
    pub fn stole(&mut self, who: Place, battery: usize, time: u32) {
        let human = self.human_mut(who);
        if !human.thefts.contains(&(battery, time)) {
            human.thefts.push((battery, time));
        }
    }

    /// The scoreboard shows `kills` for him: the kills since the last
    /// showing were at `at`, our latest death, if the team knows one.
    pub fn shown_kills(&mut self, who: Place, kills: u32, at: Option<Vec3>, time: u32) {
        let human = self.human_mut(who);
        if kills > human.kills_shown
            && let Some(at) = at
        {
            human.kills.push((at, time));
        }
        human.kills_shown = kills;
    }

    /// The lanes near `near` (within `within_m`) of the humans who stole
    /// from us, best first: each cell's count at `now` times its human's
    /// thefts, the same cell of two thieves added. For a holder of our
    /// container (CG-1, CG-12): where a thief comes from.
    pub fn thief_lane(&self, near: Vec3, within_m: f32, now: u32) -> Vec<(Vec3, f32)> {
        let mut out: Vec<((i32, i32), Vec3, f32)> = Vec::new();
        for human in self.humans.iter().filter(|h| !h.thefts.is_empty()) {
            let thefts = human.thefts.len() as f32;
            for c in &human.cells {
                if c.at.distance_xz(near) > within_m {
                    continue;
                }
                let weight = c.count_at(now) * thefts;
                match out.iter_mut().find(|o| o.0 == c.cell) {
                    Some(o) => o.2 += weight,
                    None => out.push((c.cell, c.at, weight)),
                }
            }
        }
        out.sort_by(|a, b| b.2.total_cmp(&a.2));
        out.into_iter().map(|(_, at, w)| (at, w)).collect()
    }
}

/// Where a team believes a battery lies (the fair battery knowledge,
/// `player_bots_behaviour.md` §2), used with the battery cheat off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownBattery {
    pub at: Vec3,
    /// When it was last put right.
    pub time: u32,
    /// Shown on the team's HUD: it follows the battery while it lies about
    /// and goes when the game takes it off the HUD. Else seen by a bot of
    /// the team, and left where it was seen until a bot sees that spot
    /// empty.
    pub hud: bool,
}

/// A known battery's spot for a note: where, and whether the HUD shows it.
fn spot(known: KnownBattery) -> String {
    let at = known.at;
    let how = if known.hud { "on the HUD" } else { "seen" };
    format!("[{:.1}, {:.1}, {:.1}] {how}", at.x, at.y, at.z)
}

/// A teammate's death (the kill feed), kept longer than a danger spot for
/// the spawners' search: a spot where the team keeps dying is worth less.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loss {
    pub at: Vec3,
    pub time: u32,
    /// The spawner the bot was going to look at, if it was.
    pub spawner: Option<usize>,
}

/// [A297 `tdm.group`] A teammate bot in a fight: the enemy its reflex targets and since when. Its mates know of it as a
/// human hears his teammate fire and his callout; where the enemy is, each knows only from its own memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighting {
    pub mate: Place,
    pub enemy: Place,
    pub since: u32,
}

/// [A297, fix-team `threat.support_attackers`] A mate's fight given to a bot: the mate, the enemy it covers him from, the bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub mate: Place,
    pub enemy: Place,
    pub bot: Place,
}

/// Fair hearing distance cap (metres) for opening a [`VulnerableCue`] (`Reload`/`Switch`/`PinPull`/`Use`).
pub const VULN_HEARD_MAX_M: f32 = 10.0;
/// Fair visual distance cap (metres) for opening a [`VulnerableCue`] when directly seeing the enemy.
pub const VULN_SEEN_MAX_M: f32 = 22.0;

/// Disarming or channeling action that opens a fair short rush window on an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VulnerableKind {
    Reload,
    Use,
    PinPull,
    Switch,
}

impl VulnerableKind {
    /// Duration of the vulnerable window from observation, ms.
    pub const fn window_ms(self) -> u32 {
        match self {
            Self::Reload | Self::Use => 2_500,
            Self::PinPull | Self::Switch => 1_500,
        }
    }
}

/// A fair team-shared vulnerability cue (`0` extra raycasts), unlocked at `ready_at = time + callout_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VulnerableCue {
    pub who: Place,
    pub at: Vec3,
    pub kind: VulnerableKind,
    pub ready_at: u32,
    pub until: u32,
}

/// Losses are kept this long, ms.
pub const LOSS_KEEP_MS: u32 = 120_000;

/// [A324, `TrapTuning::camper_job`] A held place's way-in point the team wants a trap on, and how far its job has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CamperTrap {
    /// The job's key: the held line's id (`threat::HeldLine::id`: a held spot's, or a battery hold's).
    pub spot: u32,
    pub shooter: Place,
    /// The place he holds (held), where his eye is for the "out of his sight" tests.
    pub held: Vec3,
    /// The point on his way in.
    pub at: Vec3,
    pub kind: CamperTrapKind,
    pub state: CamperTrapState,
    /// [bot traps T1] Whether its place is held still, or since when it is not: the point outlives the hold.
    pub hold: CamperHold,
    /// The sent bot's "enemy seen" refusals at the point, this job.
    pub seen: SeenRefusals,
}

/// [bot traps T1] A camper trap point's place: held (a K2 job runs on it, or the man is held off from at a loose battery), or no
/// longer, since `since`. A point whose hold is over is kept for the team's memory of a camp place
/// (`threat::CAMP_KILLS_KEPT_MS`): no bot is sent to it, a mate whose walk passes it lays the trap (`traps::think`), the human
/// record's way (every holder a human trap caught was caught by one laid before his hold, `docs/notes/bear_traps.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamperHold {
    Held,
    Over { since: u32 },
}

/// Why the team wants the point, and so for how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamperTrapKind {
    /// A held spot the team's K2 job runs on: while it runs.
    Job,
    /// A man the team holds off from at a loose battery (`take.clear_first`): while his hold lives.
    Battery,
}

/// Its job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamperTrapState {
    /// No bot sent (none free with a trap within reach).
    Open,
    /// `placer` was sent at `since`; it had put `placed_before` traps down this life then (one more: trapped).
    Sent { placer: Place, since: u32, placed_before: u8 },
    /// A trap of the team stands on the point (its bot's, or one there already): nothing is sent and the place is not searched
    /// again while the trap stands and the place lasts; when the trap is gone the point is open again.
    Trapped,
}

/// [A324] What a sent bot's job gate saw when it refused for an enemy seen at the point: its camper (the point's holder) or
/// another enemy, with the bot crouched or standing, and the nearest enemy seen, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeenRefusals {
    /// [crouched, standing]
    pub camper: [u16; 2],
    pub other: [u16; 2],
    pub nearest_m: Option<f32>,
}

impl SeenRefusals {
    /// One refusal: whether its camper was among the enemies seen, the bot's pose, the nearest enemy seen (metres).
    pub fn add(&mut self, camper: bool, crouched: bool, nearest_m: f32) {
        let pose = usize::from(!crouched);
        let n = if camper { &mut self.camper[pose] } else { &mut self.other[pose] };
        *n = n.saturating_add(1);
        self.nearest_m = Some(self.nearest_m.map_or(nearest_m, |m| m.min(nearest_m)));
    }

    pub fn total(&self) -> u32 {
        self.camper.iter().chain(&self.other).map(|&n| u32::from(n)).sum()
    }

    /// For a note: `its camper crouched N / standing N, another enemy crouched N / standing N, nearest N m`.
    pub fn said(&self) -> String {
        format!(
            "its camper crouched {} / standing {}, another enemy crouched {} / standing {}{}",
            self.camper[0],
            self.camper[1],
            self.other[0],
            self.other[1],
            self.nearest_m.map_or(String::new(), |m| format!(", nearest {m:.1} m")),
        )
    }
}

/// An enemy a bot of the team saw carrying a battery (a carrier holds it in
/// his hands, in sight).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarrierSeen {
    pub who: Place,
    pub battery: usize,
    pub at: Vec3,
    pub time: u32,
}

/// Seen carriers are kept this long, ms.
pub const CARRIER_SEEN_KEEP_MS: u32 = 60_000;

/// An enemy carrier's place as a bot of the team sensed it (seen, heard,
/// or the thief cheat), with its error: whether he stays put
/// ([`TeamKnowledge::carrier_still`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarrierPlace {
    pub who: Place,
    pub at: Vec3,
    pub error_m: f32,
    pub time: u32,
}

/// Carriers' places are kept this long, ms.
pub const CARRIER_PLACES_KEEP_MS: u32 = 30_000;

/// A bot of the team fell near a battery it went for: it was far off its
/// reckoning there (a ledge by the battery; [`TeamKnowledge::fell_near`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    pub who: Place,
    pub at: Vec3,
    pub time: u32,
}

/// Falls are kept this long, ms; a bot's falls this near in time are one.
pub const FALLS_KEEP_MS: u32 = 120_000;
const FALL_SAME_MS: u32 = 5_000;
/// Falls this near a spot are at it, metres across and up or down.
const FALL_SPOT_M: f32 = 1.5;
const FALL_SPOT_UP_M: f32 = 2.0;

/// A battery an enemy carrier dropped where he died, unseen: the kill feed
/// says he died, the team knew he carried it (a theft of ours, or seen
/// carrying), and the game's HUD shows the dropped battery only to his
/// team. A human walks to where he last saw him; the bots look there.
///
/// Or a battery of ours a thief dropped alive (F2 of the analysis of the
/// owner's matches 0x652d/0x1a09 of 2026-10-16): the HUD told the theft and
/// the container's count, the carrier no longer has it, and the battery is
/// on his team's HUD only. The team looks round its container and where it
/// last sensed him (`theft`: one bot for all these spots).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookSpot {
    pub battery: usize,
    /// His last place the team itself sensed (the killer's sight, else
    /// its last own sight, hearing or callout of him); or a spot of the
    /// ring round our container.
    pub at: Vec3,
    pub time: u32,
    /// Dropped after this (match ms) if nobody has looked.
    pub until: u32,
    /// A spot after a theft whose thief dropped the battery alive.
    pub theft: bool,
}

/// [take.drop_impossible] A battery's HUD place against the grid's floors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FloorBelief {
    /// Not shown on the HUD on a floor yet.
    #[default]
    Unknown,
    /// Last shown lying on a floor, here.
    OnFloor(Vec3),
    /// Shown where no floor holds it: the belief was dropped, and stays dropped while the HUD shows it in such a place (the
    /// floor it last lay on, if any).
    Impossible { last_floor: Option<Vec3> },
}

/// A look spot nobody has looked at is dropped after this, ms.
pub const LOOK_KEEP_MS: u32 = 120_000;

/// A bot's claim on a spot: where its play means it to be (its goal, or
/// its feet when it holds), stamped when it was made. A bot makes it again
/// at every think; one not renewed for [`CLAIM_KEEP_MS`] (the bot died or
/// left) is dropped.
///
/// Root cause (`push-record.md` S1): two teammates chose the same spot in
/// one pass, each seeing only the other's feet, and a standing body is not
/// steered off another. A shared list of goals lets every spot choice skip
/// a spot a teammate already means to take (Jack, GAP ch. 26.6.2, "Hidespot
/// Contention").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claim {
    pub who: Place,
    pub at: Vec3,
    pub time: u32,
}

/// [take.clear_first] A man one of the team's bots knows by his spot alone holding a loose battery (`Ctx::held_battery`): who,
/// his last spot and when the team's own senses gave it, the battery and where it lies, and what the team's looks at his
/// spot found. The commander makes it a held line for a Breach (`threat::HeldLine::at_battery`) while it is not cleared, and
/// keeps it while his track lives ([`keep_hold`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatteryHold {
    pub who: Place,
    pub at: Vec3,
    pub sensed: u32,
    pub battery: usize,
    pub battery_at: Vec3,
    pub look: HoldLook,
}

impl BatteryHold {
    /// A hold no look has tested yet.
    pub fn new(who: Place, at: Vec3, sensed: u32, battery: usize, battery_at: Vec3) -> Self {
        Self { who, at, sensed, battery, battery_at, look: HoldLook::Open }
    }
}

/// What the team's looks at a held battery's man's spot found (the held spots' clearing rule, `threat::seen_empty_now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldLook {
    /// Not seen empty (no teammate's line to it, or a man sensed on it).
    Open,
    /// Seen empty since then, for less than `threat::CLEAR_MS`.
    EmptySince(u32),
    /// Seen empty for `threat::CLEAR_MS`: he is not there; no Breach, no wait, until he is sensed again.
    Cleared,
}

/// [take.clear_first] A commander tick's verdict on `hold`, true to keep it: kept while his track lives (`drop_ms` from its
/// sensing: a player remembers where a man was until he sees otherwise), moved to a newer sensing of him (`newer`: his
/// spot and its time) within `exposed_m` of the battery (the look starts over), dropped when he is dead, sensed elsewhere
/// (a newer sensing farther than `exposed_m` from the battery) or his track is gone. `empty`: a teammate sees his spot empty
/// now (`threat::seen_empty_now`); empty for `threat::CLEAR_MS` it is cleared, and kept so (a bot's own spot of him no newer
/// is no threat, `TeamKnowledge::hold_cleared`).
pub fn keep_hold(hold: &mut BatteryHold, alive: bool, newer: Option<(Vec3, u32)>, empty: bool, now: u32, drop_ms: u32, exposed_m: f32) -> bool {
    if !alive {
        return false;
    }
    if let Some((at, sensed)) = newer.filter(|&(_, t)| t > hold.sensed) {
        if at.distance_xz(hold.battery_at) > exposed_m {
            return false;
        }
        (hold.at, hold.sensed, hold.look) = (at, sensed, HoldLook::Open);
    }
    hold.look = match hold.look {
        HoldLook::Cleared => HoldLook::Cleared,
        _ if !empty => HoldLook::Open,
        HoldLook::EmptySince(since) if now >= since.saturating_add(super::threat::CLEAR_MS) => HoldLook::Cleared,
        HoldLook::EmptySince(since) => HoldLook::EmptySince(since),
        HoldLook::Open => HoldLook::EmptySince(now),
    };
    now <= hold.sensed.saturating_add(drop_ms)
}

/// A claim is dropped when not renewed for this long, ms.
pub const CLAIM_KEEP_MS: u32 = 2_000;

/// The human route a bot's Roam run was drawn on (`plays::roam`, `fresh_claims`): the side's route
/// number and when it was drawn. Renewed at every think of the run, dropped with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteClaim {
    pub who: Place,
    pub side: i32,
    pub route: usize,
    pub drawn: u32,
    seen: u32,
}

/// A bot's claim on a throw spot: the place it decided to throw a grenade
/// at, stamped when it decided. A teammate's roll skips places within
/// `CombatTuning::grenade_claim_m` of one for `grenade_claim_ms`.
///
/// Root cause (`grenades-record.md` 2.4): two bots of a team throwing at
/// one spot waste the second grenade (the blast is 10 m; humans' same-team
/// throws land within 8 m of a teammate's during the next 5 s in 1.7 % of
/// throws, twice the chance level, so they do not avoid it by design). The
/// owner: do not make several bots throw at the same spots. A spot claim
/// is a place where a bot stands, 1.5 m apart ([`Claim`]); a throw claim
/// a blast, metres apart, kept for the fuse and what follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrowClaim {
    pub who: Place,
    pub at: Vec3,
    pub time: u32,
}

/// [smoke.spot_rules] A bot's claim on a smoke it planned: where it is to land and the shooter's eye it is against, stamped
/// when planned. A mate plans no smoke within `smoke.claim_m` of it or against the same shooter for `smoke.claim_ms` (the
/// owner: "several bots at a time should not plan to smoke near same spot"); once thrown, the cloud in the air counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmokeClaim {
    pub who: Place,
    pub at: Vec3,
    pub against: Vec3,
    pub time: u32,
}

/// A throw claim is dropped after this, ms, whatever the roll's own window
/// asks (the fuse is 4 s; `grenade_claim_ms` is 6 s).
pub const THROW_CLAIM_KEEP_MS: u32 = 30_000;

/// The weapon kind a team knows of each enemy: the kind his hands showed when one of the team's bots last saw him, or the
/// kind of the weapon whose shot it last heard (a player sees the gun in another's hands and tells a sniper rifle's shot).
/// A footstep, a callout's place or the HUD's tells no weapon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnownWeapons {
    by_place: Vec<Option<(super::reflex::WeaponKind, u32)>>,
}

impl KnownWeapons {
    /// A sight of `who` (or his shot heard) at `time` showed `kind` (the weapon in his hands then; `None`: not known).
    pub fn learn(&mut self, who: Place, kind: Option<super::reflex::WeaponKind>, time: u32) {
        let Some(kind) = kind else {
            return;
        };
        if self.by_place.len() <= who {
            self.by_place.resize(who + 1, None);
        }
        if self.by_place[who].is_none_or(|(_, was)| was <= time) {
            self.by_place[who] = Some((kind, time));
        }
    }

    /// `who` died or left: what his hands showed is no longer his (a new life may bring another kit). Returns the kind
    /// forgotten, for the log.
    pub fn forget(&mut self, who: Place) -> Option<super::reflex::WeaponKind> {
        self.by_place.get_mut(who).and_then(Option::take).map(|(kind, _)| kind)
    }

    /// The kind the team last saw or heard `who` with; `None`: never.
    pub fn kind(&self, who: Place) -> Option<super::reflex::WeaponKind> {
        self.by_place.get(who).copied().flatten().map(|(kind, _)| kind)
    }
}

/// Timed batteries: the batteries announced so far (`placed`) and the match time (ms) the team first saw that count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Announced {
    pub placed: u32,
    pub at: u32,
}

/// What the team's bots call out to each other: sights and sounds, shots from out of sight, an enemy's weak moment.
#[derive(Clone, Debug, Default)]
pub struct TeamCalls {
    /// Callouts: (when the others know it, the percept, the places that
    /// took it already as a bit mask).
    callouts: Vec<(u32, Percept, u64)>,
    /// "Shot from there" callouts of the last 20 s.
    pub shots_from: Vec<ShotFrom>,
    /// Fair audio/visual enemy vulnerability cues shared at `ready_at = time + callout_ms`.
    pub vulnerable: Vec<VulnerableCue>,
}

/// What the team knows of each enemy: his wounds, his weapon, a human's ways.
#[derive(Clone, Debug, Default)]
pub struct EnemyRecord {
    /// What the team saw land on its enemies, and who goes after a hurt one ([`super::worth`]).
    pub wounds: super::worth::Wounds,
    /// [#1861] The weapon kind the team knows of each enemy ([`KnownWeapons`]).
    pub weapons: KnownWeapons,
    /// Each enemy human's lanes, thefts and kills, for the match (CG-12).
    pub humans: HumanLanes,
}

/// The batteries taken from our container.
#[derive(Clone, Debug, Default)]
pub struct HomeThefts {
    pub thefts: Vec<Theft>,
    /// Batteries of ours taken from home this match, by anyone (the
    /// container holder's need, `guard_lead`; [`Self::thefts`] keeps 60 s).
    pub thefts_match: u32,
    /// Match time (ms) of the most recent theft from our container, for
    /// decaying `guard_lead` holder need after a quiet window.
    pub last_theft_ms: Option<u32>,
}

/// Where the fighting was: deaths, losses, the danger of each region, the zones a frag just cleared.
#[derive(Clone, Debug, Default)]
pub struct CombatGround {
    pub danger: Vec<DangerSpot>,
    /// The team's deaths of the last [`LOSS_KEEP_MS`].
    pub losses: Vec<Loss>,
    /// Compact per-region decayed combat danger & live presence field.
    pub region_field: RegionField,
    /// Fixed 4-slot post-frag flush zones `(at, from_ms, until_ms)` (zero heap allocations).
    pub flushed_zones: [(Vec3, u32, u32); 4],
}

/// The team's bear traps, and the points it wants a trap on.
#[derive(Clone, Debug, Default)]
pub struct TrapSites {
    /// The bear traps the team's bots put down (`trap_know.rs`).
    pub traps: super::trap_know::TrapList,
    /// [A324] The camper trap points the team wants a trap on, and their jobs (`traps::camper_tick`).
    pub camper_traps: Vec<CamperTrap>,
    /// [A324] Held places (their line's id) not searched again while held: no way in out of his sight was found, or [bot traps
    /// T1] the way in found is another place's kept point (within `near_own_m`).
    pub camper_no_way: Vec<u32>,
}

/// Where the team believes the batteries lie, and where it looks for them.
#[derive(Clone, Debug, Default)]
pub struct BatteryWhereabouts {
    /// By battery number.
    pub batteries: Vec<Option<KnownBattery>>,
    /// By battery spawner: when a bot of the team last saw its spot.
    pub spawners_seen: Vec<Option<u32>>,
    /// Timed batteries: the batteries announced so far and when the team first saw that count (the commander's, from the
    /// HUD's clock, [`super::view::BatteryClock::placed`]).
    pub announced: Option<Announced>,
    /// Where enemy carriers died with a battery the team cannot see.
    pub looks: Vec<LookSpot>,
    /// [take.drop_impossible] What the HUD last showed of each battery against the floors (by battery).
    pub floor_beliefs: Vec<FloorBelief>,
    /// What changed in [`Self::batteries`] and why, for the log (taken by
    /// the bots' notes; [`TeamKnowledge::change_battery`]).
    pub battery_notes: Vec<String>,
}

/// How the team's takes of lying batteries go: failed, kept off, fallen at, held by an enemy.
#[derive(Clone, Debug, Default)]
pub struct BatteryTakes {
    /// The team's falls by batteries of the last [`FALLS_KEEP_MS`].
    pub falls: Vec<Fall>,
    /// [take.team_memory] The team's failed takes: stands given up and batteries set aside (`collect::TeamTakes`).
    pub takes: super::plays::collect::TeamTakes,
    /// The known lying batteries of each bot of the team: why it may not
    /// take one now (`None`: it may), and since when (match ms), for the
    /// notes (`collect::take_blocks`): a note goes out when it changes.
    pub take_blocked: Vec<(Place, usize, Option<&'static str>, u32)>,
    /// [take.clear_first] The men the team's bots hold off from at a loose battery ([`BatteryHold`]), one a man, the latest.
    pub battery_holds: Vec<BatteryHold>,
}

/// The enemies who carry a battery, as the team sensed them.
#[derive(Clone, Debug, Default)]
pub struct EnemyCarriers {
    /// Enemies seen carrying lately.
    pub carriers_seen: Vec<CarrierSeen>,
    /// Enemy carriers' places of the last [`CARRIER_PLACES_KEEP_MS`].
    pub carrier_places: Vec<CarrierPlace>,
}

/// The team's bots by the play they run now (the commander's, from the plays it handed out).
#[derive(Clone, Debug, Default)]
pub struct PlaysRunning {
    /// The team's bots checking spawners now and the spawner each looks
    /// at (the commander's, from the plays it handed out).
    pub searching: Vec<(Place, usize)>,
    /// The team's bots in a Station play now (the commander's, from the plays it handed out): in timed batteries they look
    /// for a battery just announced first (`plays::collect`'s spawner search waits for them a moment).
    pub stationed: Vec<Place>,
    /// [A192] The team's bots running Crossfire now and the choke each
    /// covers (the commander's, from the plays it handed out).
    pub crossfiring: Vec<(Place, super::plays::TargetRef)>,
    /// [posts apart] The team's bots running a position play now (Crossfire, HoldExit, Cut: each takes its own spot round a
    /// point; the commander's, from the plays it handed out): their claimed spots are the bearings a new spot keeps apart from
    /// (`plays::goals::apart_from_posts`).
    pub posts: Vec<(Place, super::plays::PlayKind)>,
    /// Teammates actively running `PlayKind::Raid` with their current goal/entry point.
    pub raiders: Vec<(Place, Vec3)>,
}

/// The team's fights now and who answers them (the commander's).
#[derive(Clone, Debug, Default)]
pub struct TeamFights {
    /// [fix-team 3 `threat.support`] The team's bots in a fight now (the commander's, from each one's reflex target): the team hears
    /// their shots and their callouts.
    pub fighting: Vec<Fighting>,
    /// [fix-team 3 `threat.support`] Who answers which fight now: the commander's (`group::answerers`, [fix-team `threat.support_attackers`]
    /// `group::answer_each`).
    pub answers: Vec<Answer>,
}

/// The team's joint moves as the plays read them (the commander's): held spots, Breaches, the push, the strike.
#[derive(Clone, Debug, Default)]
pub struct TeamOrders {
    /// The team's held threat spots and the jobs on them, as the plays read
    /// them (the commander's, `threat::Picture`).
    pub threat: std::sync::Arc<super::threat::Picture>,
    /// [threat.breach] The team's Breaches on held spots, as the plays read them (the commander's, `breach.rs`).
    pub breaches: std::sync::Arc<Vec<super::breach::Breach>>,
    /// [fix-team push `mods.push`] The team's push (`push::Push`), set by the commander at its tick.
    pub push: super::push::Push,
    /// Coordinated TDM strike state (`tdm.strike`), set by the commander at its tick.
    pub tdm_strike: super::tdm_strike::TdmStrike,
}

/// What the team's bots claim, so that no mate takes the same: spots, routes, throws, smokes.
#[derive(Clone, Debug, Default)]
pub struct TeamClaims {
    /// The team's bots' claims on spots, one a bot ([`TeamKnowledge::claim`]).
    claims: Vec<Claim>,
    /// The routes the team's Roam runs were drawn on, one a bot ([`TeamKnowledge::claim_route`]).
    route_claims: Vec<RouteClaim>,
    /// The places the team's bots decided to throw at, each throw a claim
    /// ([`TeamKnowledge::claim_throw`]).
    throws: Vec<ThrowClaim>,
    /// [smoke.spot_rules] The smokes the team's bots planned ([`SmokeClaim`]).
    smoke_claims: Vec<SmokeClaim>,
}

/// What a team's bots share: callouts (one bot's sense, the others' a
/// moment later), danger spots, thefts, and with the battery cheat off
/// what they know of the batteries and the spawners they have looked at.
#[derive(Clone, Debug, Default)]
pub struct TeamKnowledge {
    pub calls: TeamCalls,
    pub enemies: EnemyRecord,
    pub stolen: HomeThefts,
    pub combat: CombatGround,
    pub trapping: TrapSites,
    pub loose: BatteryWhereabouts,
    pub taking: BatteryTakes,
    pub carriers: EnemyCarriers,
    pub running: PlaysRunning,
    pub fights: TeamFights,
    pub orders: TeamOrders,
    pub claimed: TeamClaims,
}

/// Half-life of per-region combat danger decay, seconds.
pub const REGION_DANGER_HALF_LIFE_S: f32 = 20.0;
const REGION_TRACK_WINDOW_MS: u32 = 12_000;
const REGION_TRACK_STAMP_INTERVAL_MS: u32 = 1_000;
const REGION_DANGER_CAP: f32 = 8.0;

/// Compact per-region tactical field maintained on each 500 ms commander tick (`~1–2 KB`).
/// `enemy_danger` decays exponentially (~20 s half-life) and stamps teammate losses, heavy hits,
/// and fresh `Track::own` contacts; `friendly_presence` & `enemy_presence` rebuild each tick
/// with 1-hop neighbor bleed and zero raycasts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegionField {
    pub enemy_danger: Vec<f32>,
    pub friendly_presence: Vec<f32>,
    pub enemy_presence: Vec<f32>,
    last_decay_ms: Option<u32>,
    last_loss_ms: Option<u32>,
    last_hit_ms: Option<u32>,
    stamped_tracks: Vec<(Place, u32)>,
}

fn stamp_region(
    field: &mut [f32],
    regions: &mapdata::regions::Regions,
    region: u32,
    direct: f32,
    bleed: f32,
    cap: Option<f32>,
) {
    let add = |slot: &mut f32, delta: f32| {
        let next = *slot + delta;
        *slot = cap.map_or(next, |c| next.min(c));
    };
    if let Some(slot) = field.get_mut(region as usize) {
        add(slot, direct);
    }
    if bleed <= 0.0 {
        return;
    }
    let out = regions.out(region);
    for (i, &(nbr, _)) in out.iter().enumerate() {
        if nbr == region || out[..i].iter().any(|&(prev, _)| prev == nbr) {
            continue;
        }
        if let Some(slot) = field.get_mut(nbr as usize) {
            add(slot, bleed);
        }
    }
}

impl RegionField {
    /// Decayed enemy combat danger in `region_id` (O(1)).
    pub fn region_danger(&self, region_id: u32) -> f32 {
        self.enemy_danger.get(region_id as usize).copied().unwrap_or(0.0)
    }

    /// Weak-side score (`enemy_danger - 0.5 * friendly_presence`) in `region_id` (O(1)).
    pub fn weak_side_score(&self, region_id: u32) -> f32 {
        let danger = self.region_danger(region_id);
        let friendly = self.friendly_presence.get(region_id as usize).copied().unwrap_or(0.0);
        danger - 0.5 * friendly
    }

    /// Decay `enemy_danger`, rebuild `friendly_presence` & `enemy_presence`, and stamp new
    /// losses, heavy hits, and fresh enemy `Track::own` contacts with 1-hop neighbor bleed.
    pub fn update(
        &mut self,
        tactics: &super::tactics::Tactics,
        now: u32,
        friendlies: &[Vec3],
        tracks: &[(Place, Vec3, u32)],
        losses: &[Loss],
        heavy_hits: &[(Vec3, u32)],
    ) {
        let regions = tactics.regions();
        let n = regions.len();
        if n == 0 {
            return;
        }
        if self.enemy_danger.len() != n {
            self.enemy_danger.resize(n, 0.0);
            self.friendly_presence.resize(n, 0.0);
            self.enemy_presence.resize(n, 0.0);
        }
        if let Some(prev) = self.last_decay_ms
            && now > prev
        {
            let dt_s = (now - prev) as f32 / 1000.0;
            let decay = 0.5_f32.powf(dt_s / REGION_DANGER_HALF_LIFE_S);
            for d in &mut self.enemy_danger {
                *d *= decay;
            }
        }
        self.last_decay_ms = Some(now);
        self.friendly_presence.fill(0.0);
        self.enemy_presence.fill(0.0);

        let region_of = |at: Vec3| tactics.world.grid.locate(at, 3.0).map(|node| regions.of(node));
        for &at in friendlies {
            if let Some(r) = region_of(at) {
                stamp_region(&mut self.friendly_presence, regions, r, 1.0, 0.35, None);
            }
        }
        self.stamped_tracks
            .retain(|&(_, t)| now.saturating_sub(t) <= 15_000);
        for &(who, at, time) in tracks {
            if time > now || now.saturating_sub(time) > REGION_TRACK_WINDOW_MS {
                continue;
            }
            let Some(r) = region_of(at) else {
                continue;
            };
            stamp_region(&mut self.enemy_presence, regions, r, 1.0, 0.35, None);
            let should_stamp = match self.stamped_tracks.iter().position(|&(p, _)| p == who) {
                Some(idx) => {
                    let prev = self.stamped_tracks[idx].1;
                    if time > prev && time >= prev.saturating_add(REGION_TRACK_STAMP_INTERVAL_MS) {
                        self.stamped_tracks[idx].1 = time;
                        true
                    } else {
                        false
                    }
                }
                None => {
                    self.stamped_tracks.push((who, time));
                    true
                }
            };
            if should_stamp {
                stamp_region(&mut self.enemy_danger, regions, r, 0.6, 0.2, Some(REGION_DANGER_CAP));
            }
        }
        let mut max_loss = self.last_loss_ms;
        for loss in losses {
            if loss.time <= now && self.last_loss_ms.is_none_or(|prev| loss.time > prev) {
                if let Some(r) = region_of(loss.at) {
                    stamp_region(&mut self.enemy_danger, regions, r, 1.5, 0.5, Some(REGION_DANGER_CAP));
                }
                max_loss = Some(max_loss.map_or(loss.time, |m| m.max(loss.time)));
            }
        }
        self.last_loss_ms = max_loss;

        let mut max_hit = self.last_hit_ms;
        for &(at, time) in heavy_hits {
            if time <= now && self.last_hit_ms.is_none_or(|prev| time > prev) {
                if let Some(r) = region_of(at) {
                    stamp_region(&mut self.enemy_danger, regions, r, 0.9, 0.3, Some(REGION_DANGER_CAP));
                }
                max_hit = Some(max_hit.map_or(time, |m| m.max(time)));
            }
        }
        self.last_hit_ms = max_hit;
    }
}

/// Whether any slot in `zones` is inside its post-blast `[from, until)` swing window near `at`.
pub fn zone_flushed_in(zones: &[(Vec3, u32, u32); 4], at: Vec3, now: u32, radius_m: f32) -> bool {
    zones.iter().any(|&(z, from, until)| {
        until > 0
            && from <= now
            && now < until
            && z.distance_xz(at) <= radius_m
            && (z.y - at.y).abs() <= super::threat::RELOCATE_DY_M
    })
}

impl TeamKnowledge {
    /// A bot of the team sensed something: its teammates know it after
    /// `delay_ms`. Only first-hand senses are called out.
    pub fn call_out(&mut self, by: Place, percept: &Percept, delay_ms: u32) {
        if !matches!(percept.source, Source::Seen | Source::Heard) {
            return;
        }
        self.calls.callouts.push((
            percept.time + delay_ms,
            Percept {
                source: Source::Told { by },
                ..*percept
            },
            0,
        ));
    }

    /// The callouts the bot at `me` hears by `now` (not its own), each
    /// once (handed back at every think, a callout came again with its old
    /// time and place over what the bot sensed since), and the old ones
    /// dropped.
    pub fn heard_by(&mut self, me: Place, now: u32) -> Vec<Percept> {
        self.calls.callouts.retain(|(at, _, _)| *at + 3_000 >= now);
        // Places past the mask's 64 take a callout at every think, as
        // before (the memory takes none older than what it knows).
        let bit = (me < 64).then(|| 1u64 << me);
        let mut out = Vec::new();
        for (at, percept, taken) in &mut self.calls.callouts {
            if *at > now
                || percept.source == (Source::Told { by: me })
                || bit.is_some_and(|bit| *taken & bit != 0)
            {
                continue;
            }
            *taken |= bit.unwrap_or(0);
            out.push(*percept);
        }
        out
    }

    /// Danger spots of the last `ms`.
    pub fn danger_within(&self, now: u32, ms: u32) -> impl Iterator<Item = &DangerSpot> {
        self.combat.danger.iter().filter(move |spot| spot.time + ms >= now)
    }

    /// [take.clear_first] A bot knows `hold`'s man by his spot at a loose battery: kept, one a man, the latest sensing (a
    /// newer one starts the look over; the same one keeps what the looks found).
    pub fn hold_battery(&mut self, hold: BatteryHold) {
        match self.taking.battery_holds.iter_mut().find(|h| h.who == hold.who) {
            Some(h) if h.sensed < hold.sensed => *h = hold,
            Some(_) => {}
            None => self.taking.battery_holds.push(hold),
        }
    }

    /// [take.clear_first] Whether the team saw `who`'s spot sensed at `sensed` (or later) empty: that spot of him is no threat.
    pub fn hold_cleared(&self, who: Place, sensed: u32) -> bool {
        self.taking.battery_holds.iter().any(|h| h.who == who && h.look == HoldLook::Cleared && h.sensed >= sensed)
    }

    /// `who` means to be at `at` (made again at every think).
    pub fn claim(&mut self, who: Place, at: Vec3, now: u32) {
        match self.claimed.claims.iter_mut().find(|c| c.who == who) {
            Some(c) => (c.at, c.time) = (at, now),
            None => self.claimed.claims.push(Claim { who, at, time: now }),
        }
    }

    /// `who` runs along route `route` of `side`'s, drawn at `drawn`, and is on it at `now`.
    pub fn claim_route(&mut self, who: Place, side: i32, route: usize, drawn: u32, now: u32) {
        let claim = RouteClaim { who, side, route, drawn, seen: now };
        match self.claimed.route_claims.iter_mut().find(|c| c.who == who) {
            Some(c) => *c = claim,
            None => self.claimed.route_claims.push(claim),
        }
    }

    /// `who` runs along no route any more.
    pub fn release_route(&mut self, who: Place) {
        self.claimed.route_claims.retain(|c| c.who != who);
    }

    /// The runs of bots other than `except` on `side`'s route `route`, drawn within `fresh_ms` of `now`.
    pub fn route_claims_of_others(
        &self,
        except: Place,
        side: i32,
        route: usize,
        now: u32,
        fresh_ms: u32,
    ) -> impl Iterator<Item = &RouteClaim> {
        self.claimed.route_claims.iter().filter(move |c| {
            c.who != except
                && c.side == side
                && c.route == route
                && c.seen + CLAIM_KEEP_MS >= now
                && c.drawn <= now
                && now - c.drawn <= fresh_ms
        })
    }

    /// The claims of bots other than `except` that are still kept at `now`.
    pub fn claims_of_others(&self, except: Place, now: u32) -> impl Iterator<Item = &Claim> {
        self.claimed.claims
            .iter()
            .filter(move |c| c.who != except && c.time + CLAIM_KEEP_MS >= now)
    }

    /// `who` planned a smoke to land at `at` against the shooter whose eye is `against`.
    pub fn claim_smoke(&mut self, claim: SmokeClaim) {
        self.claimed.smoke_claims.retain(|c| claim.time.saturating_sub(c.time) <= THROW_CLAIM_KEEP_MS);
        self.claimed.smoke_claims.push(claim);
    }

    /// Whether a smoke landing at `at` against `against` is a mate's (not `except`'s) within `m` of his landing or
    /// against his shooter (within 2 m), planned within `ms` of `now`.
    pub fn smoke_claimed(&self, except: Place, at: Vec3, against: Vec3, now: u32, m: f32, ms: u32) -> bool {
        self.claimed.smoke_claims.iter().any(|c| {
            c.who != except
                && now.saturating_sub(c.time) <= ms
                && (c.at.distance_xz(at) <= m || (c.against.distance_xz(against) <= 2.0 && (c.against.y - against.y).abs() <= 2.0))
        })
    }

    /// `who` decided to throw a grenade at `at` (one claim a throw: a bot's
    /// own volley is not held against it, [`Self::throws_of_others`]).
    pub fn claim_throw(&mut self, who: Place, at: Vec3, now: u32) {
        self.claimed.throws.push(ThrowClaim { who, at, time: now });
    }

    /// The throw claims of bots other than `except` made within `ms` of
    /// `now`.
    pub fn throws_of_others(
        &self,
        except: Place,
        now: u32,
        ms: u32,
    ) -> impl Iterator<Item = &ThrowClaim> {
        self.claimed.throws
            .iter()
            .filter(move |c| c.who != except && c.time + ms >= now)
    }

    /// Record a theft of `battery` from our container at `at` at match time `time`.
    pub fn record_theft(&mut self, battery: usize, at: Vec3, time: u32, thief: Option<Place>) {
        self.stolen.thefts_match += 1;
        self.stolen.last_theft_ms = Some(time);
        self.stolen.thefts.push(Theft { battery, at, time, thief });
    }

    /// The player at `who` left the match: no callout about it is heard,
    /// and no theft names it. The battery it took is still where it was
    /// last known.
    pub fn forget(&mut self, who: Place) {
        self.forget_callouts(who);
        self.enemies.weapons.forget(who);
        self.claimed.claims.retain(|c| c.who != who);
        self.release_route(who);
        self.enemies.wounds.forget(who);
        for theft in &mut self.stolen.thefts {
            if theft.thief == Some(who) {
                theft.thief = None;
            }
        }
    }

    /// The enemy at `who` died: no callout about him is heard any more (he
    /// is not where he was; a callout of the moment before his death would
    /// bring him back to the memories that forgot him), and any battery hold
    /// attributed to him is pruned immediately.
    pub fn forget_callouts(&mut self, who: Place) {
        self.calls.callouts.retain(|(_, percept, _)| percept.who != who);
        self.taking.battery_holds.retain(|h| h.who != who);
        self.calls.vulnerable.retain(|c| c.who != who);
    }

    /// Records a fair vulnerability cue for `cue.who`, replacing any earlier expired/shorter cue on the same player.
    pub fn note_vulnerable(&mut self, cue: VulnerableCue, now: u32) {
        self.calls.vulnerable.retain(|c| c.until > now);
        match self.calls.vulnerable.iter_mut().find(|c| c.who == cue.who) {
            Some(existing) => {
                existing.at = cue.at;
                existing.kind = cue.kind;
                existing.ready_at = existing.ready_at.min(cue.ready_at);
                existing.until = existing.until.max(cue.until);
            }
            None => self.calls.vulnerable.push(cue),
        }
    }

    /// Active vulnerability cue for `who` at `now` (`ready_at <= now < until`).
    pub fn vulnerable_for(&self, who: Place, now: u32) -> Option<VulnerableCue> {
        self.calls.vulnerable
            .iter()
            .copied()
            .find(|c| c.who == who && c.ready_at <= now && now < c.until)
    }

    /// Nearest active vulnerability cue within `max_m` of `from` at `now`.
    pub fn nearest_vulnerable(&self, from: Vec3, now: u32, max_m: f32) -> Option<VulnerableCue> {
        self.calls.vulnerable
            .iter()
            .copied()
            .filter(|c| c.ready_at <= now && now < c.until && c.at.distance_xz(from) <= max_m)
            .min_by(|a, b| a.at.distance_xz(from).total_cmp(&b.at.distance_xz(from)))
    }

    /// Stamps a post-detonation flush window `(at, blast_at + FLUSH_SAFETY_MS, blast_at + FLUSH_POST_BLAST_MS)`
    /// into the fixed 4-slot `flushed_zones` table (zero heap allocations).
    pub fn note_flushed_zone(&mut self, at: Vec3, blast_at: u32) {
        let from = blast_at.saturating_add(super::threat::FLUSH_SAFETY_MS);
        let until = blast_at.saturating_add(super::threat::FLUSH_POST_BLAST_MS);
        if let Some(slot) = self.combat.flushed_zones.iter_mut().find(|(z, _, u)| {
            *u > 0
                && z.distance_xz(at) <= super::threat::AREA_M
                && (z.y - at.y).abs() <= super::threat::RELOCATE_DY_M
        }) {
            *slot = (at, slot.1.min(from), slot.2.max(until));
            return;
        }
        let target_idx = self
            .combat.flushed_zones
            .iter()
            .position(|&(_, _, u)| u == 0)
            .unwrap_or_else(|| {
                self.combat.flushed_zones
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (_, _, u))| *u)
                    .map_or(0, |(idx, _)| idx)
            });
        self.combat.flushed_zones[target_idx] = (at, from, until);
    }

    /// Whether any friendly frag blast within `radius_m` (same floor band) is in its safe post-blast
    /// swing window `[from, until)` at `now`.
    pub fn zone_flushed(&self, at: Vec3, now: u32, radius_m: f32) -> bool {
        zone_flushed_in(&self.combat.flushed_zones, at, now, radius_m)
    }

    /// Where the team believes battery `battery` lies.
    pub fn battery(&self, battery: usize) -> Option<&KnownBattery> {
        self.loose.batteries.get(battery)?.as_ref()
    }

    /// Battery `battery` lies at `at` as far as the team knows (`None`:
    /// it does not know).
    pub fn set_battery(&mut self, battery: usize, known: Option<KnownBattery>) {
        if self.loose.batteries.len() <= battery {
            if known.is_none() {
                return;
            }
            self.loose.batteries.resize(battery + 1, None);
        }
        self.loose.batteries[battery] = known;
    }

    /// [`Self::set_battery`], with a note of the change and `why` when the
    /// team comes to know the battery, forgets it, sees it moved over 1 m,
    /// or it comes onto or goes off the HUD; a spot only put right again
    /// writes nothing.
    pub fn change_battery(
        &mut self,
        battery: usize,
        known: Option<KnownBattery>,
        why: impl FnOnce() -> String,
    ) {
        let was = self.battery(battery).copied();
        let text = match (was, known) {
            (None, Some(now)) => Some(format!(
                "battery {battery} known at {} ({})",
                spot(now),
                why()
            )),
            (Some(then), None) => Some(format!(
                "battery {battery} no longer known at {} ({})",
                spot(then),
                why()
            )),
            (Some(then), Some(now)) if (then.at - now.at).length() > 1.0 || then.hud != now.hud => {
                Some(format!(
                    "battery {battery} known at {}, was {} ({})",
                    spot(now),
                    spot(then),
                    why()
                ))
            }
            _ => None,
        };
        self.loose.battery_notes.extend(text);
        self.set_battery(battery, known);
    }

    /// The batteries on the HUD of team `team`, from two worlds' states
    /// (`player_bots_behaviour.md` §2). The client (PROVEN in 0.21d's
    /// `gather_victory_items_rule::fill_match_hud_state` 0x1FBDF4 and
    /// `victory_item_core::initialize`/`deactivate`, the same in 0.26g's
    /// 0x3140C0, 0x300BEA, 0x30104E, 0x3010A4) shows a lying battery to a
    /// team whose bit is set in the battery's mask; the mask is empty when
    /// the battery appears, set to the picker's team alone on a pickup, to
    /// the carrier's team alone on a drop (a death too), emptied when it is
    /// put in, and a player's spot adds his team. The world carries that
    /// mask (`m_spotted_mask`, `MatchView::marks`; `1 << team`: 1 is team
    /// 0's, 2 team 1's, as the matches of 2026-10-16 show: every drop gave
    /// the carrier's team's alone, never both), and a lying battery is on
    /// our HUD exactly when our bit is set. It stays set when the game puts back a
    /// battery that fell through the floor about 2 m away (level_01's hole
    /// at about (-43.5, 3.8), matches 0x1a09…/0x7298…: team 1 lost its
    /// battery for 125 s and 32 s when the HUD was reckoned from moves).
    /// So:
    /// - a battery dropped by our carrier is on our HUD where it lies,
    ///   wherever the game moves it while it lies;
    /// - one our HUD showed goes from it when anybody picks it up, or when
    ///   it is put in;
    /// - one our teammate carries is known by him (the HUD shows him);
    /// - one only seen by a bot stays where it was seen.
    ///
    /// A view without the masks (a tool or test that gives none) reckons
    /// the HUD from the states: our carrier's drop is ours, and a battery
    /// that moved more than 1 m between two worlds left the HUD.
    /// The commander's poll: what team `team`'s bots know of each enemy
    /// human goes into [`EnemyRecord::humans`] (CG-12). His places from their
    /// own senses and callouts (`tracks`: the bots' memories; the latest of
    /// each human, within [`LANE_CELL_M`] of error), the thefts the HUD
    /// told, and his kills on the scoreboard placed at our latest death of
    /// the last 2 s (the kill feed).
    pub fn learn_humans<'a>(
        &mut self,
        team: u8,
        view: &MatchView,
        tracks: impl Iterator<Item = &'a Track>,
        now: u32,
    ) {
        self.learn_humans_as(team, view, tracks, now, false);
    }

    /// [`Self::learn_humans`], with every body of the other team taken for a human if `enemy_all` (the bench's model of
    /// Player vs Bots, where every enemy of a bot is one: `SRP_BENCH_ENEMY_HUMAN_LANES`; only the lanes read it).
    pub fn learn_humans_as<'a>(
        &mut self,
        team: u8,
        view: &MatchView,
        tracks: impl Iterator<Item = &'a Track>,
        now: u32,
        enemy_all: bool,
    ) {
        let human = |who: Place| {
            view.place(who)
                .is_some_and(|p| (enemy_all || !p.bot) && p.team & 1 != team & 1)
        };
        let mut latest: Vec<(Place, Vec3, u32, f32)> = Vec::new();
        for t in tracks {
            if !t.source.own() || t.error_m > LANE_CELL_M || !human(t.who) {
                continue;
            }
            match latest.iter_mut().find(|l| l.0 == t.who) {
                Some(l) if (t.time, -t.error_m) > (l.2, -l.3) => {
                    *l = (t.who, t.at, t.time, t.error_m)
                }
                Some(_) => {}
                None => latest.push((t.who, t.at, t.time, t.error_m)),
            }
        }
        latest.sort_by_key(|l| l.0);
        for (who, at, time, _) in latest {
            self.enemies.humans.knew(who, at, time);
        }
        for theft in &self.stolen.thefts {
            if let Some(thief) = theft.thief.filter(|&p| human(p)) {
                self.enemies.humans.stole(thief, theft.battery, theft.time);
            }
        }
        let death = self
            .combat.losses
            .iter()
            .filter(|l| l.time + 2_000 >= now)
            .max_by_key(|l| l.time)
            .map(|l| l.at);
        for p in view.places.iter().filter(|p| p.present && human(p.place)) {
            self.enemies.humans.shown_kills(p.place, p.kills, death, now);
        }
    }

    pub fn hud_update(&mut self, team: u8, before: &MatchView, after: &MatchView, time: u32) {
        self.hud_update_on(team, before, after, time, None);
    }

    /// [`Self::hud_update`], with `on_floor` (`take.drop_impossible`): whether a floor can hold a battery lying at a spot. A HUD
    /// spot none can is no belief: the team forgets the battery there and looks where the HUD last showed it on a floor.
    pub fn hud_update_on(
        &mut self,
        team: u8,
        before: &MatchView,
        after: &MatchView,
        time: u32,
        on_floor: Option<&dyn Fn(Vec3) -> bool>,
    ) {
        let team_of = |carrier: Option<Place>| carrier.and_then(|p| after.place(p)).map(|p| p.team);
        if on_floor.is_some() && self.loose.floor_beliefs.len() < after.batteries.len() {
            self.loose.floor_beliefs.resize(after.batteries.len(), FloorBelief::Unknown);
        }
        for (battery, now) in after.batteries.iter().enumerate() {
            let was = before.batteries.get(battery).copied();
            let known = self.battery(battery).copied();
            match *now {
                BatteryState::Free(at) => {
                    let hud = match (after.marks.get(battery), was) {
                        // The client's own HUD.
                        (Some(&mask), _) => mask & (1 << (team & 1)) != 0,
                        // Lying still: as it was.
                        (None, Some(BatteryState::Free(then))) if then.distance_xz(at) <= 1.0 => {
                            known.is_some_and(|k| k.hud)
                        }
                        (None, Some(BatteryState::Carried(carrier))) => {
                            team_of(carrier) == Some(team)
                        }
                        // New, moved unseen, or out of a container.
                        _ => false,
                    };
                    if hud && let Some(on_floor) = on_floor {
                        let belief = self.loose.floor_beliefs[battery];
                        if on_floor(at) {
                            self.loose.floor_beliefs[battery] = FloorBelief::OnFloor(at);
                        } else {
                            let last_floor = match belief {
                                FloorBelief::OnFloor(p) => Some(p),
                                FloorBelief::Impossible { last_floor } => last_floor,
                                FloorBelief::Unknown => None,
                            };
                            self.loose.floor_beliefs[battery] = FloorBelief::Impossible { last_floor };
                            if !matches!(belief, FloorBelief::Impossible { .. }) {
                                self.drop_impossible(battery, at, last_floor, time);
                            }
                            continue;
                        }
                    }
                    if hud {
                        self.change_battery(battery, Some(KnownBattery { at, time, hud }), || {
                            "the HUD shows it".into()
                        });
                    } else if known.is_some_and(|k| k.hud) {
                        self.change_battery(battery, None, || "the HUD no longer shows it".into());
                    }
                }
                BatteryState::Carried(carrier) => {
                    if let Some(belief) = self.loose.floor_beliefs.get_mut(battery) {
                        *belief = FloorBelief::Unknown;
                    }
                    if known.is_some_and(|k| k.hud) || team_of(carrier) == Some(team) {
                        self.change_battery(battery, None, || match carrier {
                            Some(p) => format!("carried by player {p}"),
                            None => "carried".into(),
                        });
                    }
                }
                BatteryState::Home(id) => {
                    if let Some(belief) = self.loose.floor_beliefs.get_mut(battery) {
                        *belief = FloorBelief::Unknown;
                    }
                    if known.is_some_and(|k| k.hud) {
                        self.change_battery(battery, None, || format!("put in container {id}"));
                    }
                }
            }
        }
    }

    /// When a bot of the team last saw spawner `spawner`'s spot.
    pub fn spawner_seen(&self, spawner: usize) -> Option<u32> {
        self.loose.spawners_seen.get(spawner).copied().flatten()
    }

    pub fn saw_spawner(&mut self, spawner: usize, now: u32) {
        if self.loose.spawners_seen.len() <= spawner {
            self.loose.spawners_seen.resize(spawner + 1, None);
        }
        self.loose.spawners_seen[spawner] = Some(now);
    }

    pub fn forget_old(&mut self, now: u32) {
        self.combat.danger.retain(|spot| spot.time + 30_000 >= now);
        self.calls.shots_from.retain(|shot| shot.time + 20_000 >= now);
        self.stolen.thefts.retain(|theft| theft.time + 60_000 >= now);
        self.enemies.wounds.forget_old(now);
        self.combat.losses.retain(|loss| loss.time + LOSS_KEEP_MS >= now);
        self.carriers.carriers_seen
            .retain(|seen| seen.time + CARRIER_SEEN_KEEP_MS >= now);
        self.loose.looks.retain(|look| look.until >= now);
        self.carriers.carrier_places
            .retain(|p| p.time + CARRIER_PLACES_KEEP_MS >= now);
        self.taking.falls.retain(|f| f.time + FALLS_KEEP_MS >= now);
        self.claimed.claims.retain(|c| c.time + CLAIM_KEEP_MS >= now);
        self.claimed.route_claims.retain(|c| c.seen + CLAIM_KEEP_MS >= now);
        self.claimed.throws.retain(|c| c.time + THROW_CLAIM_KEEP_MS >= now);
        self.calls.vulnerable.retain(|c| c.until > now);
        for slot in &mut self.combat.flushed_zones {
            if slot.2 > 0 && slot.2 <= now {
                *slot = (Vec3::ZERO, 0, 0);
            }
        }
    }

    /// `who`, going for a battery lying at `at`, fell near it (once in
    /// [`FALL_SAME_MS`] a bot).
    pub fn fell_near(&mut self, who: Place, at: Vec3, time: u32) {
        if self
            .taking.falls
            .iter()
            .any(|f| f.who == who && f.time + FALL_SAME_MS > time)
        {
            return;
        }
        self.taking.falls.push(Fall { who, at, time });
    }

    /// Whether a battery lying at `at` is set aside for the team: `count`
    /// falls at it within `window_ms`, the last less than `aside_ms` ago
    /// (0x1b8ee975: battery 6 lay 455 s by a ledge, 166 Collect plays, 17
    /// falls, 7 of them deaths).
    pub fn fallen_at(
        &self,
        at: Vec3,
        now: u32,
        count: usize,
        window_ms: u32,
        aside_ms: u32,
    ) -> bool {
        let falls: Vec<u32> = self
            .taking.falls
            .iter()
            .filter(|f| {
                f.at.distance_xz(at) <= FALL_SPOT_M
                    && (f.at.y - at.y).abs() <= FALL_SPOT_UP_M
                    && f.time + window_ms >= now
            })
            .map(|f| f.time)
            .collect();
        count > 0
            && falls.len() >= count
            && falls
                .iter()
                .max()
                .is_some_and(|&last| now < last + aside_ms)
    }

    /// A bot of the team sensed the enemy carrier at `who` at `at`, within
    /// `error_m`. `carrying(place)`: whether a place carries now; the
    /// places of one who no longer does are dropped (a new carry starts
    /// afresh).
    pub fn carrier_at(
        &mut self,
        who: Place,
        at: Vec3,
        error_m: f32,
        time: u32,
        carrying: impl Fn(Place) -> bool,
    ) {
        self.carriers.carrier_places.retain(|p| carrying(p.who));
        self.carriers.carrier_places.push(CarrierPlace {
            who,
            at,
            error_m,
            time,
        });
    }

    /// Where the enemy carrier at `who` has stayed: his places of the last
    /// `window_ms` and more (the first at least that old) all lie within
    /// their error and `still_m` of their middle, three of them at least;
    /// that middle. A thief cheat's place (10 m off) is drawn every 3 s,
    /// so a carrier who walks home on it is seen to move within seconds.
    pub fn carrier_still(&self, who: Place, now: u32, window_ms: u32, still_m: f32) -> Option<Vec3> {
        let places: Vec<&CarrierPlace> = self
            .carriers.carrier_places
            .iter()
            .filter(|p| p.who == who)
            .collect();
        let first = places.iter().map(|p| p.time).min()?;
        if places.len() < 3 || first + window_ms > now {
            return None;
        }
        let n = places.len() as f32;
        let sum = places.iter().fold(Vec3::ZERO, |sum, p| sum + p.at);
        let middle = sum * (1.0 / n);
        places
            .iter()
            .all(|p| p.at.distance_xz(middle) <= p.error_m + still_m)
            .then_some(middle)
    }

    /// A bot of the team saw the enemy at `who` carrying `battery`.
    pub fn saw_carrying(&mut self, who: Place, battery: usize, at: Vec3, time: u32) {
        self.carriers.carriers_seen.retain(|seen| seen.who != who);
        self.carriers.carriers_seen.push(CarrierSeen {
            who,
            battery,
            at,
            time,
        });
    }

    /// Whether a bot of the team saw the enemy at `who` carrying a battery within `within_ms` of `now`.
    pub fn seen_carrying(&self, who: Place, now: u32, within_ms: u32) -> bool {
        self.carriers.carriers_seen.iter().any(|s| s.who == who && now <= s.time.saturating_add(within_ms))
    }

    /// Whether the team knows the enemy at `who` carried `battery`: he
    /// stole it from us (the HUD's theft), or a bot saw him carrying it.
    pub fn knew_carrying(&self, who: Place, battery: usize) -> bool {
        self.stolen.thefts
            .iter()
            .any(|t| t.battery == battery && t.thief == Some(who))
            || self
                .carriers.carriers_seen
                .iter()
                .any(|s| s.who == who && s.battery == battery)
    }

    /// Whether an enemy currently carries a battery stolen from OUR container (`self.thefts`).
    /// Ignores neutral spawner batteries carried by enemies so `Push` never deadlocks on neutral pickups.
    pub fn has_stolen_carrier(&self, view: &MatchView, team: u8) -> bool {
        self.stolen.thefts.iter().any(|theft| {
            matches!(
                view.batteries.get(theft.battery),
                Some(BatteryState::Carried(carrier))
                    if carrier.is_none_or(|p| view.place(p).is_some_and(|v| v.alive && v.team != team))
            )
        })
    }

    /// Decayed enemy combat danger in `region_id` (O(1)).
    pub fn region_danger(&self, region_id: u32) -> f32 {
        self.combat.region_field.region_danger(region_id)
    }

    /// Weak-side score (`enemy_danger - 0.5 * friendly_presence`) in `region_id` (O(1)).
    pub fn weak_side_score(&self, region_id: u32) -> f32 {
        self.combat.region_field.weak_side_score(region_id)
    }

    /// Decayed enemy combat danger at `at` (0.0 if off the grid or uninitialized).
    pub fn danger_at(&self, tactics: &super::tactics::Tactics, at: Vec3) -> f32 {
        if self.combat.region_field.enemy_danger.is_empty() {
            return 0.0;
        }
        tactics
            .world
            .grid
            .locate(at, 3.0)
            .map_or(0.0, |node| self.region_danger(tactics.regions().of(node)))
    }

    /// Weak-side score at `at` (0.0 if off the grid or uninitialized).
    pub fn weak_side_at(&self, tactics: &super::tactics::Tactics, at: Vec3) -> f32 {
        if self.combat.region_field.enemy_danger.is_empty() && self.combat.region_field.friendly_presence.is_empty() {
            return 0.0;
        }
        tactics
            .world
            .grid
            .locate(at, 3.0)
            .map_or(0.0, |node| self.weak_side_score(tactics.regions().of(node)))
    }

    /// Step the team's decaying per-region danger & presence field.
    pub fn update_region_field(
        &mut self,
        tactics: &super::tactics::Tactics,
        now: u32,
        friendlies: &[Vec3],
        tracks: &[(Place, Vec3, u32)],
        heavy_hits: &[(Vec3, u32)],
    ) {
        let CombatGround {
            losses,
            region_field,
            ..
        } = &mut self.combat;
        region_field.update(tactics, now, friendlies, tracks, losses, heavy_hits);
    }

    /// Where the team looks for `battery`, dropped by a carrier it lost.
    /// [take.drop_impossible] The HUD shows `battery` at `at`, where no floor holds it: the team forgets it there, and looks where
    /// it last lay on a floor (`last_floor`), if the HUD ever showed it on one.
    fn drop_impossible(&mut self, battery: usize, at: Vec3, last_floor: Option<Vec3>, time: u32) {
        use super::plays::collect::take_counts::{Count, count};
        count(Count::ImpossibleDropped);
        let why = format!("the HUD shows it at [{:.1}, {:.1}, {:.1}], where no floor holds it", at.x, at.y, at.z);
        if self.battery(battery).is_some() {
            self.change_battery(battery, None, || why);
        } else {
            self.loose.battery_notes.push(format!("battery {battery} not taken in: {why}"));
        }
        if let Some(floor) = last_floor {
            count(Count::ImpossibleLook);
            self.add_look(LookSpot { battery, at: floor, time, until: time + LOOK_KEEP_MS, theft: false });
            self.loose.battery_notes.push(format!(
                "looks for battery {battery} where it last lay on a floor, [{:.1}, {:.1}, {:.1}]",
                floor.x, floor.y, floor.z
            ));
        }
    }

    pub fn add_look(&mut self, look: LookSpot) {
        self.loose.looks.retain(|l| l.battery != look.battery);
        self.loose.looks.push(look);
    }

    /// Where the team looks for `battery`, dropped by a thief alive: the
    /// spots `at`, until `until`.
    pub fn add_theft_looks(&mut self, battery: usize, at: &[Vec3], time: u32, until: u32) {
        self.loose.looks.retain(|l| l.battery != battery);
        self.loose.looks.extend(at.iter().map(|&at| LookSpot {
            battery,
            at,
            time,
            until,
            theft: true,
        }));
    }

    /// The look spots still worth a look for team `team`: not the ones
    /// whose battery the team knows of now (seen lying, on its HUD, home,
    /// or carried by a teammate).
    pub fn settle_looks(&mut self, team: u8, view: &MatchView) {
        if self.loose.looks.is_empty() {
            return;
        }
        let known: Vec<bool> = (0..view.batteries.len())
            .map(|b| {
                self.battery(b).is_some()
                    || match view.batteries[b] {
                        BatteryState::Home(_) => true,
                        BatteryState::Carried(Some(p)) => {
                            view.place(p).is_some_and(|p| p.team == team)
                        }
                        _ => false,
                    }
            })
            .collect();
        self.loose.looks
            .retain(|look| !known.get(look.battery).copied().unwrap_or(true));
    }
}

#[cfg(test)]
mod tests;
