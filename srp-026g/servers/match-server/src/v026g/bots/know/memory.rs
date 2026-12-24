//! What one bot knows of each enemy ([`Memory`]): the percepts of its senses with their source ([`Source`]), the track made of them, and how
//! long a sight holds ([`SightWindow`]). Whom leaves hide it notices later, or not at all ([`Memory::notices`]).

use mapdata::Vec3;

use super::super::tuning::{CheatTuning, SenseTuning};
use super::super::view::{MatchView, Place};
use super::noticing::{Look, Noticing};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CheatKind {
    Thief,
    Radar,
}

/// How a fact came to the bot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Source {
    Seen,
    Heard,
    /// A bot teammate's callout.
    Told {
        by: Place,
    },
    /// What everyone's HUD shows of him (`know::minimap`).
    Hud,
    Cheat(CheatKind),
}

impl Source {
    /// How much the bot trusts a report of this kind: its own sight over
    /// its own hearing over a teammate's word (and the HUD) over a cheat.
    fn strength(self) -> u8 {
        match self {
            Self::Seen => 3,
            Self::Heard => 2,
            Self::Told { .. } | Self::Hud => 1,
            Self::Cheat(_) => 0,
        }
    }

    /// The team's own senses: a bot's sight or hearing, a teammate's word.
    pub(crate) fn own(self) -> bool {
        matches!(self, Self::Seen | Self::Heard | Self::Told { .. })
    }

    /// A track of this kind sensed within this, ms, is fresh: a weaker
    /// report does not replace it. A sight for a moment (as before: a heard
    /// shot from where he went is better than a sight half a second old),
    /// the rest for [`FRESH_MS`].
    fn fresh_ms(self) -> u32 {
        match self {
            Self::Seen => 500,
            _ => FRESH_MS,
        }
    }
}

/// A heard or told track sensed within this, ms, is fresh: a weaker report
/// does not replace it (a teammate's callout does not wipe what the bot
/// heard itself a moment ago; play 6's heard shot is as long).
const FRESH_MS: u32 = 1_500;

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
pub(crate) const SIGHT_UNTESTED_MS: u32 = 450;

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
pub(crate) const SIGHT_GRACE_MS: u32 = 250;

// The default grace covers the look gap and a tick.
const _: () = assert!(SIGHT_GRACE_MS >= super::super::aimpoint::LOOK_AGAIN_MS + 50);

/// The default of `CheatTuning::sight_hold_ms`, ms: the most a sight that is
/// not the target's goes on with no test (the target is looked at every
/// tick). Not shorter than the longest think gap and a tick: a visible
/// enemy is tested at a think, every 200 to 400 ms, and a hold that ends
/// before the next test blanks him for the rest of the gap (the cadence
/// fault the sight refresh is for).
#[cfg(test)]
pub(crate) const SIGHT_HOLD_MS: u32 = 450;

/// A tick, ms: the hold to the next think reaches one tick past it.
const TICK_MS: u32 = 50;

/// How long a sight goes on without a new sensing when the sight refresh is off (the tip's rule), ms
/// on the tick clock of the read: the last sensing within this.
const LEGACY_SIGHT_MS: u32 = 400;

/// The sight windows a [`Memory`] reads ([`SenseTuning`]'s and
/// [`CheatTuning`]'s numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SightWindow {
    /// The sight refresh (`SenseTuning::sight_refresh`). Off: a sight is read as it was before it, on the
    /// tick clock of the read, up to [`LEGACY_SIGHT_MS`] after its last sensing, by a think's sensing alone;
    /// no look, grace or hold is used, and none changes a track.
    pub(super) refresh: bool,
    pub(super) grace_ms: u32,
    pub(super) untested_ms: u32,
    /// A sight that is not the target's goes on without a test at most this
    /// long (`CheatTuning::sight_hold_ms`), and at most `untested_ms`, and
    /// only until the bot's own next think and a tick, the test that comes next.
    pub(super) hold_ms: u32,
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
    #[cfg(test)]
    pub(crate) fn refreshed() -> Self {
        Self {
            refresh: true,
            hold_ms: SIGHT_HOLD_MS,
            ..Self::default()
        }
    }

    /// The tuning's windows.
    pub(crate) fn of(sense: &SenseTuning, cheats: &CheatTuning) -> Self {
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
pub(crate) enum Miss {
    /// Farther than the bot sees so far off the middle of its view (`sense::SightShape`).
    Range,
    /// Outside the view's width (`SenseTuning::view_deg`) at the bot's yaw.
    Cone,
    /// No part of him shows on the bullet mesh.
    Blocked,
    /// No part of him shows, and a smoke cloud hides some (`smoke.rs`): lost as behind a wall.
    Smoke,
    /// He shows, but leaves hide him: not noticed, or lost behind them ([`Memory::notices`]).
    Leaves,
    /// Dead, gone, or another life than the one seen (`PlaceView::spawned`).
    Dead,
}

/// What a look at one live sight came to (`sense::look`). A sight ends only
/// by a failed look: one not made is not a negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LookOutcome {
    Seen,
    Failed(Miss),
    /// Not tested: the rays ran out. The sight keeps its state, up to
    /// [`SIGHT_UNTESTED_MS`].
    Untested,
}

/// A sense's report: who, where (with its error), when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Percept {
    pub(crate) who: Place,
    pub(crate) at: Vec3,
    pub(crate) error_m: f32,
    pub(crate) time: u32,
    pub(crate) source: Source,
    /// Seen moving or firing: noticed sooner.
    pub(crate) busy: bool,
}

/// [dead tracks] Why a percept of an enemy is of a dead man, if it is: he is dead in the view now, or the percept was sensed
/// no later than his latest death the view knows (`MatchView::deaths`, the last half minute; a callout or a sound made before
/// he died and taken after). Only a sight skipped the dead before (`sense.rs`); the sounds, the footsteps and the mates'
/// callouts did not, so a dead man came back as a track whose spot `Ctx::spot_lives` kept 20 s: 746 of 3,453 battery
/// refusals for "enemies by it" in the owner's final local matches of 2026-11-19 rested on dead men (match 6d6a4356: man 14
/// dead from 99,450 ms, weighed by bot 15 at 102,102).
pub(super) fn dead_percept(percept: &Percept, view: &MatchView) -> Option<DeadPercept> {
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
pub(super) enum DeadPercept {
    /// He is dead in the view now.
    DeadNow,
    /// He died at `died`, after the percept was sensed (he may have respawned since).
    BeforeDeath { died: u32 },
}

/// [dead tracks] The percepts of living men only ([`dead_percept`]); each one dropped is logged with its source, the proof of
/// the path that made it.
pub(crate) fn living(percepts: Vec<Percept>, view: &MatchView, me: Place) -> Vec<Percept> {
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
pub(crate) struct Track {
    pub(crate) who: Place,
    pub(crate) at: Vec3,
    pub(crate) error_m: f32,
    /// When it was last sensed.
    pub(crate) time: u32,
    pub(crate) source: Source,
    /// Since when it has been in sight without a break (`Seen` only).
    pub(crate) sight_since: Option<u32>,
    /// When it was last seen: set by every sight, kept when a weaker report (heard, told, HUD) later replaces `source` and
    /// `time` (Retreat's `safe_again` reads it).
    pub(crate) last_seen: Option<u32>,
    /// The noticing delay for this sight, ms.
    pub(crate) notice_ms: u32,
    /// The last place the bot's or its team's own senses gave (seen,
    /// heard, told) and when: a cheat's place does not count.
    pub(crate) own: Option<(Vec3, u32)>,
    /// The first look since a sight that found him gone, when and why: the
    /// sight goes on [`SIGHT_GRACE_MS`] from it (`Seen` only).
    pub(crate) missed: Option<(u32, Miss)>,
    /// Until when the sight is held with no test if he is not the target
    /// ([`SightWindow::held_until`]; `Seen` only).
    pub(crate) held_until: u32,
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
pub(crate) struct SeenTrack(Track);

impl SeenTrack {
    pub(crate) fn track(&self) -> &Track {
        &self.0
    }

    pub(crate) fn who(&self) -> Place {
        self.0.who
    }

    pub(crate) fn at(&self) -> Vec3 {
        self.0.at
    }
}

/// One bot's memory of the enemies.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memory {
    tracks: Vec<Track>,
    window: SightWindow,
    /// The owner's next think, if it is told ([`Self::set_next_think`]).
    next_think: Option<u32>,
    /// The reflex's target, which is looked at every tick and so is never
    /// held ([`SightWindow::hold_ms`]).
    target: Option<Place>,
    /// The men it looks at, for the leaves that may hide them.
    noticing: Noticing,
    /// [measure] The sight refresh's activity, cumulative (nothing reads it to decide): the sights a look
    /// kept ([`Self::refresh_sight`]), and the times a think found a sight that is not the target's still up
    /// by the hold alone (no sensing of him at that think).
    refreshes: u32,
    hold_uses: u32,
}

impl Memory {
    /// [measure] The sights kept by a look so far.
    #[cfg(test)]
    pub(crate) fn refreshes(&self) -> u32 {
        self.refreshes
    }

    /// [measure] The thinks that found a sight of a non-target up by the hold alone, so far.
    #[cfg(test)]
    pub(crate) fn hold_uses(&self) -> u32 {
        self.hold_uses
    }

    /// The sight windows to read from now on (the tuning's).
    pub(crate) fn set_sight_window(&mut self, window: SightWindow) {
        self.window = window;
    }

    /// The bot's next think: a sight tested at a think is held to it.
    pub(crate) fn set_next_think(&mut self, next_think: u32) {
        self.next_think = Some(next_think);
    }

    /// The reflex's target: the one sight no hold applies to.
    pub(crate) fn set_sight_target(&mut self, target: Option<Place>) {
        self.target = target;
    }

    /// The sights begun and not ended (one failed past the grace is still
    /// listed until a think's sweep or the next sensing of it ends it): who,
    /// and since when (the enemies a think looks at first).
    pub(crate) fn live_sights(&self) -> impl Iterator<Item = (Place, u32)> + '_ {
        self.tracks.iter().filter_map(|track| {
            let since = track.sight_since?;
            (track.source == Source::Seen).then_some((track.who, since))
        })
    }

    /// Whether the bot sees the man of `look`, to whom it has a clear line, for the leaves that hide him ([`super::noticing`]):
    /// asked at each look before he becomes a percept. `now` is the clock of [`Self::seen`], `leaves_s` `SenseTuning::leaves_s`.
    pub(crate) fn notices(&mut self, look: &Look, now: u32, leaves_s: f32) -> bool {
        let had = self.seen(look.who, now, look.time).is_some();
        self.noticing.look(look, had, leaves_s)
    }

    /// Whether the look at `who` at `time` gave the bot a glimpse of him, whom it does not see ([`super::noticing`]).
    pub(crate) fn glimpsed(&self, who: Place, time: u32) -> bool {
        self.noticing.glimpsed(who, time)
    }

    /// Takes in a think's percepts. `notice_ms(percept)` is the noticing
    /// delay for a new sight, asked only when one begins (or a track is
    /// made) and not where leaves had a part in it ([`Self::notices`]):
    /// there the delay is what is left at each look; `forget_ms` and
    /// `drop_ms` the fading.
    pub(crate) fn update(
        &mut self,
        percepts: &[Percept],
        now: u32,
        notice_ms: impl Fn(&Percept) -> u32,
        forget_ms: u32,
        drop_ms: u32,
    ) {
        let (window, target, next_think) = (self.window, self.target, self.next_think);
        for heard in percepts.iter().filter(|percept| percept.source == Source::Heard) {
            self.noticing.knows(heard.who, heard.at, heard.time);
        }
        let noticing = &self.noticing;
        let left_ms = |percept: &Percept| (percept.source == Source::Seen).then(|| noticing.left_ms(percept.who, percept.time)).flatten();
        let notice_ms = |percept: &Percept| left_ms(percept).unwrap_or_else(|| notice_ms(percept));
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
                        } else if let (Some(since), Some(left_ms)) = (track.sight_since, left_ms(percept)) {
                            track.notice_ms = percept.time.saturating_sub(since) + left_ms;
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
    pub(crate) fn seen(&self, who: Place, now: u32, sight_now: u32) -> Option<SeenTrack> {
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
    pub(crate) fn all_seen(&self, now: u32, sight_now: u32) -> Vec<SeenTrack> {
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
    pub(super) fn refresh_sight(&mut self, who: Place, at: Vec3, sight_clock: u32) {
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
    /// later ones do not extend it; his death, or the leaves he is lost
    /// behind, end the sight at once: he still shows there, and the next
    /// look at the target would take a failure back. The track keeps its
    /// last place.
    pub(super) fn fail_sight(&mut self, who: Place, miss: Miss, sight_clock: u32) {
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
        if matches!(miss, Miss::Dead | Miss::Leaves) {
            track.sight_since = None;
            track.missed = None;
        } else {
            track.missed.get_or_insert((sight_clock, miss));
        }
    }

    /// A look's outcome for the sight of `who`, whom it found at `at`: the
    /// sight kept, ended by a failure, or (untested) left as it is.
    pub(crate) fn looked(&mut self, who: Place, at: Vec3, outcome: LookOutcome, sight_clock: u32) {
        match outcome {
            LookOutcome::Seen => self.refresh_sight(who, at, sight_clock),
            LookOutcome::Failed(miss) => self.fail_sight(who, miss, sight_clock),
            LookOutcome::Untested => {}
        }
    }

    /// Everything known, however it came and however old.
    pub(crate) fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// TEST ONLY: a memory that holds these tracks.
    #[cfg(test)]
    pub(crate) fn with_tracks(tracks: Vec<Track>) -> Self {
        Self { tracks, ..Self::default() }
    }

    /// Whether it has him in sight, noticed or not.
    pub(crate) fn has_in_sight(&self, who: Place) -> bool {
        self.tracks.iter().any(|track| track.who == who && track.source == Source::Seen && track.sight_since.is_some())
    }

    /// An enemy died: it is not where it was.
    pub(crate) fn forget(&mut self, who: Place) {
        self.tracks.retain(|track| track.who != who);
        self.noticing.forget(who);
    }
}
