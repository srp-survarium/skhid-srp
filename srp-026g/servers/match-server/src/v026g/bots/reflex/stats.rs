//! What the reflex counts of itself for the bench and the traces: bursts, grenades, reloads, the fire through cover, the hits. Nothing
//! decides by them.

use super::super::guns::WeaponClass;
use super::super::view::Place;
use super::{Reflex, WeaponKind};
#[cfg(test)]
use super::grenade::PlaceSource;

/// [range-fire] The bursts begun by bots, as the match-end line (`the bots' bursts: ...`): by class (SMG, rifle) and routes'
/// band (0-10, 10-20, 20-40, 40+ m, a tally's bins only): bursts drawn from the humans' deciles, of them taps, their planned
/// ms summed; bursts drawn from the best players' rows (the switch off); and the pull against the kick in effect, summed in
/// thousandths over every burst begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BurstStats {
    pub(super) human: [[u32; 4]; 2],
    pub(super) taps: [[u32; 4]; 2],
    pub(super) planned_ms: [[u64; 4]; 2],
    pub(super) rows: [[u32; 4]; 2],
    pub(super) pull_milli: u64,
    pub(super) bursts: u32,
    /// The bursts that fired, by class and band, and their realised length summed, ms: from the first tick to the last tick
    /// the trigger was pressed, one tick (50 ms) more. The bot also stops on its own reasons (the target dead or hidden, the
    /// magazine out), which the humans' held time already holds: the planned ms against these shows the gap.
    pub(super) realised: [[u32; 4]; 2],
    pub(super) realised_ms: [[u64; 4]; 2],
}

/// [measure] [range-fire] A burst begun and not yet ended ([`BurstStats::realise`]): its class (0 SMG, 1 rifle), band, first
/// tick, and the last tick the trigger was pressed in it (none yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OpenBurst {
    pub(super) class: usize,
    pub(super) band: usize,
    pub(super) first: u32,
    pub(super) last: Option<u32>,
}

/// [TR2] [measure] With `tracing`: the burst being fired at one target, for one trace record when it ends
/// ([`Reflex::take_fired_notes`]). It ends at the first decided tick with the trigger up more than a tick after its last
/// press, at a press at another target or by another path, or after a gap of more than [`FIRED_GAP_MS`] between presses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FiredBurst {
    place: Place,
    target: Place,
    distance: f32,
    class: WeaponClass,
    /// `seen`, `through` or `suppress`: the path that fired it.
    how: &'static str,
    /// `seen` only: the aim sprayed at his last seen point, the server's clouds hiding him.
    smoke: bool,
    first: u32,
    pub(super) last: u32,
    presses: u32,
    pub(super) rounds: u32,
}

/// [TR2] Presses further apart than this, ms, are two bursts (one decided tick missed is the same burst).
const FIRED_GAP_MS: u32 = 100;

impl FiredBurst {
    /// The trace record: `t` the first press, `fired` what it was (`hold_ms` as [`BurstStats::realise`]: first to last
    /// press and a tick).
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "t": self.first,
            "bot": self.place,
            "fired": {
                "target": self.target,
                // In f64: an f32 tenth (31.4) reads 31.399999618530273 in the JSON.
                "distance": (f64::from(self.distance) * 10.0).round() / 10.0,
                "rounds": self.rounds,
                "presses": self.presses,
                "hold_ms": self.last.saturating_sub(self.first) + 50,
                "class": format!("{:?}", self.class),
                "how": self.how,
                "smoke": self.smoke,
            }
        })
    }
}

impl BurstStats {
    /// The tally's bin of `distance`: routes' bands.
    pub(super) fn band(distance: f32) -> usize {
        [10.0, 20.0, 40.0].iter().filter(|&&edge| distance >= edge).count()
    }

    /// A burst ended: when it fired, its realised length.
    fn realise(&mut self, open: OpenBurst) {
        if let Some(last) = open.last {
            self.realised[open.class][open.band] += 1;
            self.realised_ms[open.class][open.band] += u64::from(last.saturating_sub(open.first) + 50);
        }
    }

    pub(crate) fn add(&mut self, other: &Self) {
        let add = |a: &mut [[u32; 4]; 2], b: &[[u32; 4]; 2]| a.iter_mut().flatten().zip(b.iter().flatten()).for_each(|(a, b)| *a += b);
        add(&mut self.human, &other.human);
        add(&mut self.taps, &other.taps);
        add(&mut self.rows, &other.rows);
        add(&mut self.realised, &other.realised);
        self.planned_ms.iter_mut().flatten().zip(other.planned_ms.iter().flatten()).for_each(|(a, b)| *a += b);
        self.realised_ms.iter_mut().flatten().zip(other.realised_ms.iter().flatten()).for_each(|(a, b)| *a += b);
        self.pull_milli += other.pull_milli;
        self.bursts += other.bursts;
    }

    /// `smg [h/t/ms ...] rifle [...] rows [...] pull mean`: per band, bursts from the humans' deciles / taps / mean planned ms.
    pub(crate) fn line(&self) -> String {
        let class = |c: usize| {
            (0..4)
                .map(|b| {
                    let n = self.human[c][b];
                    let mean = if n == 0 { 0 } else { self.planned_ms[c][b] / u64::from(n) };
                    format!("{n}/{}/{mean}", self.taps[c][b])
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let realised = |c: usize| {
            (0..4)
                .map(|b| {
                    let n = self.realised[c][b];
                    format!("{n}/{}", if n == 0 { 0 } else { self.realised_ms[c][b] / u64::from(n) })
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let pull = if self.bursts == 0 { 0.0 } else { self.pull_milli as f64 / 1000.0 / f64::from(self.bursts) };
        format!(
            "human bursts/taps/mean ms by band 0-10 10-20 20-40 40+: smg [{}] rifle [{}]; from the rows (switch off, or a class with no human data: machine gun, automatic pistol or shotgun): smg {:?} rifle {:?}; realised bursts/mean ms (first to last press): smg [{}] rifle [{}]; pull in effect mean {pull:.3} over {} bursts",
            class(0),
            class(1),
            self.rows[0],
            self.rows[1],
            realised(0),
            realised(1),
            self.bursts
        )
    }
}

/// Why the side step is or is not held in an aimed fight, in ticks (the `gun_shots` topic's `strafe`, register #24); nothing
/// decides by them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StrafeStats {
    /// Ticks aimed in on a target.
    pub(crate) ticks: u32,
    /// The side step is on a run (a side key held by it).
    pub(crate) running: u32,
    /// Between two runs (`strafe_still_chance`) with the step free to go.
    pub(crate) stopped: u32,
    /// This target was drawn not to be strafed at (`FireTuning::strafe_chance`: a bolt or marksman rifle).
    pub(crate) not_for_target: u32,
    /// The bolt action stands still for its shot.
    pub(crate) bolt_holds: u32,
    /// The legs are the reflex's own or run, and `strafe_walking` does not weave there.
    pub(crate) legs_no_weave: u32,
    /// The step away from a teammate in the line of fire.
    pub(crate) friend_away: u32,
    /// The gait was [`Gait::StandStrafe`].
    pub(crate) stand: u32,
}

/// [reload in cover] [measure] What the rule did this life ([`CombatTuning::reload_in_cover`]); nothing decides by them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ReloadCoverStats {
    /// Tactical reloads due in a known enemy's line of fire that went to cover first, found no spot (and reloaded where
    /// they stood), and kept their way (a carrier, a push).
    pub(super) went: u32,
    pub(super) no_spot: u32,
    pub(super) kept_way: u32,
    /// Hides whose wait a reload under way made longer.
    pub(super) held: u32,
    /// Ways to the cover of a tactical reload run with the view on the way.
    pub(super) ran: u32,
}

/// [measure] The kinds of place, the reasons a throw is refused
/// ([`Refuse`]) and the kinds of arc that passed, as the lengths of
/// [`GrenadeStats`]'s tables. The sources: held, camp, lost, heard
/// ([`PlaceSource`], the fifth a held threat spot); the arc kinds ([`ArcPick::kind`]): flat, another
/// pitch, another yaw.
pub(super) const GRENADE_SOURCES: usize = 5;
const GRENADE_REASONS: usize = 6;
const GRENADE_ARCS: usize = 3;

/// [measure] What the grenade logic of one reflex (one life) did, counted
/// as it ran: nothing here decides anything. The bench's tally reads it
/// ([`Reflex::grenade_stats`]) to say where the throws are lost: no place,
/// the chance, a refused arc. Tables by place source ([`PlaceSource`]:
/// held, camp, lost, heard), refusal reason ([`Refuse::index`]: thrower's
/// blast, steep wall, teammate, out of reach, lands nowhere, off the place)
/// and arc kind (flat, another pitch, another yaw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GrenadeStats {
    /// Which reflex counted this (one is made for each life, [`Reflex::armed`]): the readings of the same reflex are told from
    /// those of the next life by it. The reflex's age ([`Self::thinks`]) cannot tell them: a throw under way changes the counts
    /// (the release, a give-up, a timeout) while no think reaches the roll, so a reading with the same age and other counts was
    /// taken for a new life's and its whole counts were added again.
    pub(crate) born: u32,
    /// Thinks that reached the roll: the reflex's age.
    pub(crate) thinks: u32,
    /// Rolls with at least one place in range (what starts the lockout of
    /// `grenade_roll_ms`), and those the chance sent away.
    pub(crate) rolls: u32,
    pub(crate) chance_no: u32,
    /// The places of those rolls, by source (a place is counted at each
    /// roll it is in).
    pub(crate) places: [u32; GRENADE_SOURCES],
    /// Places dropped from a roll for a teammate's claim.
    pub(crate) claimed: u32,
    /// The places weighed (up to `grenade_places` a roll, nearest first), by
    /// source; of them those refused by reason, and those that passed by arc.
    pub(crate) weighed: [u32; GRENADE_SOURCES],
    pub(crate) refused: [[u32; GRENADE_REASONS]; GRENADE_SOURCES],
    pub(crate) passed: [[u32; GRENADE_ARCS]; GRENADE_SOURCES],
    /// Throws given up at the press or in the hold, by reason.
    pub(crate) given_up: [u32; GRENADE_REASONS],
    /// Throws let go as the 1st, 2nd and 3rd or later of the life.
    pub(crate) nth: [u32; 3],
    /// Throws dropped because the view was not on them within
    /// `grenade_give_up_ms`: by whether a target was in view then (0 none,
    /// 1 one) and the arc kind.
    pub(crate) timeouts: [[u32; GRENADE_ARCS]; 2],
    /// Traces at the press or in the hold that failed for what is in the way
    /// and were searched again (`grenade_repick`): 0 an arc found, 1 none.
    pub(crate) rechecks: [u32; 2],
    /// Throws let go, by the source of their place.
    pub(crate) thrown_from: [u32; GRENADE_SOURCES],
    /// [hold] Throws let go, by their key's hold: a tap (at most [`arc::PULL_PIN_MS`], the launch at the press + 900), up to
    /// 1 s, longer (the humans' 86.2 / 3.3 / 10.5 % of 5,959, [`HUMAN_FRAG_HOLD_MS`]): a long hold that the planning
    /// refuses more often shows as fewer here.
    pub(crate) thrown_hold: [u32; 3],
    /// Pushes after a throw left out (`grenade_push_tracks` off).
    pub(crate) pushes_skipped: u32,
    /// [C20] The volley (`grenade_volley`): windows opened by a throw let
    /// go, rolls made in them, those the chance said no to, second grenades
    /// let go, rolls with evidence of an enemy by the first's place and rolls with none (`grenade_volley_track`).
    pub(crate) volley: [u32; 6],
    /// [G3] The lowered floor (`grenade_near_m`): places refused by the
    /// floor alone that were weighed again under it, those given a way out
    /// of the blast (the throw decided), and throws let go from them.
    pub(crate) near: [u32; 3],
    /// [close] `grenade_close`: rolls with a close place and no throw made at a far one; places weighed; refused by the arc, the
    /// landing or a teammate's blast; refused for a teammate not seen lately; refused for no way out of the blast; throws
    /// decided; throws let go.
    pub(crate) close: [u32; 7],
    /// [close] The funnel of a think with the switch on, for why the throw is rare: thinks with a held spot, camp or enemy track
    /// within the close band by position alone; of those, stopped before the roll by a throw under way, a target in sight, all
    /// the life's grenades thrown, the lockout of the last roll; no frag in the kit; no retreat or map for the check; nothing
    /// left after the track window and the claims; the chance said no; a far place was thrown at instead; reached the close
    /// throw. Then tracks in the band, per track and think, left out for being younger than `grenade_track_gap_ms`, older than
    /// `grenade_track_ms`, or with an error over `grenade_track_error_m`; then the close weighings refused, by [`Refuse::index`].
    pub(crate) close_gate: [u32; 20],
    /// [A170] The held spots of a roll (`grenade_at_held`), thinks that reached the roll with: a held spot of the team, one
    /// whose shooter the team sensed on it lately, one of those in the throw range, one the thrower's feet are not in the lanes
    /// of, one with no mate in its blast and no other place at it, one no mate claimed, and, of those, thinks of a bot with a
    /// frag in its kit. Each is counted once a think, for the furthest a spot got.
    pub(crate) held_funnel: [u32; 7],
    /// [A170] Thinks that did not reach the roll while the team had a sensed held spot, by what stopped them: a throw under
    /// way, a target in sight, all the life's grenades thrown, the lockout of the last roll.
    pub(crate) held_busy: [u32; 4],
    /// [A170] Throws at a held spot given up because the team's picture dropped the spot (`grenade_held_recheck`): before the key
    /// was pressed, in the hold.
    pub(crate) held_dropped: [u32; 2],
    /// [A260] With `grenade_commit`, the refusals (a tick each) from the press to the launch (a throw that can no longer be
    /// taken back): in the hold, between the let-go and the launch; and what followed one: the arc found again for the
    /// place, an arc away from it ([`away_arc`]), none (the view kept).
    pub(crate) committed: [u32; 5],
    /// [G624] Throws let go whose landing was traced at the let-go, by how far the client's flown rest lies from the
    /// old roll's ([`arc::Landing::rolled`]): under each of [`REST_APART_M`], and farther.
    pub(crate) rest_apart: [u32; REST_APART_M.len() + 1],
}

/// [G624] The bounds of [`GrenadeStats::rest_apart`], metres.
pub(super) const REST_APART_M: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// [G624] The names of the refusal reasons by [`Refuse::index`], for the match-end line.
const REFUSE_NAMES: [&str; GRENADE_REASONS] = [
    "lands in the thrower's blast",
    "hits a wall near the thrower",
    "a teammate",
    "out of reach",
    "lands nowhere before the blast",
    "lands off the place",
];

impl GrenadeStats {
    /// [measure] The frags this life let go at a held threat spot (`grenade_at_held`).
    #[cfg(test)]
    pub(crate) fn thrown_at_spots(&self) -> u32 {
        self.thrown_from[PlaceSource::Spot.index()]
    }

    /// The change from `before`, the last reading of the same reflex, and
    /// whether this reading is a new life's: the whole of `self` then (another
    /// reflex counted it, or there was no reading before).
    #[cfg(test)]
    pub(crate) fn since(&self, before: Option<&Self>) -> (Self, bool) {
        let Some(before) = before.filter(|b| b.born == self.born && self.thinks >= b.thinks) else {
            return (*self, true);
        };
        fn sub<const N: usize>(a: [u32; N], b: [u32; N]) -> [u32; N] {
            std::array::from_fn(|i| a[i].saturating_sub(b[i]))
        }
        let change = Self {
            born: self.born,
            thinks: self.thinks.saturating_sub(before.thinks),
            rolls: self.rolls.saturating_sub(before.rolls),
            chance_no: self.chance_no.saturating_sub(before.chance_no),
            claimed: self.claimed.saturating_sub(before.claimed),
            places: sub(self.places, before.places),
            weighed: sub(self.weighed, before.weighed),
            refused: std::array::from_fn(|i| sub(self.refused[i], before.refused[i])),
            passed: std::array::from_fn(|i| sub(self.passed[i], before.passed[i])),
            given_up: sub(self.given_up, before.given_up),
            nth: sub(self.nth, before.nth),
            timeouts: std::array::from_fn(|i| sub(self.timeouts[i], before.timeouts[i])),
            rechecks: sub(self.rechecks, before.rechecks),
            thrown_from: sub(self.thrown_from, before.thrown_from),
            thrown_hold: sub(self.thrown_hold, before.thrown_hold),
            pushes_skipped: self.pushes_skipped.saturating_sub(before.pushes_skipped),
            volley: sub(self.volley, before.volley),
            near: sub(self.near, before.near),
            close: sub(self.close, before.close),
            close_gate: sub(self.close_gate, before.close_gate),
            held_funnel: sub(self.held_funnel, before.held_funnel),
            held_busy: sub(self.held_busy, before.held_busy),
            held_dropped: sub(self.held_dropped, before.held_dropped),
            committed: sub(self.committed, before.committed),
            rest_apart: sub(self.rest_apart, before.rest_apart),
        };
        (change, false)
    }

    /// `other`'s counts added to these.
    pub(crate) fn add(&mut self, other: &Self) {
        fn plus<const N: usize>(a: &mut [u32; N], b: &[u32; N]) {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        self.thinks += other.thinks;
        self.rolls += other.rolls;
        self.chance_no += other.chance_no;
        self.claimed += other.claimed;
        plus(&mut self.places, &other.places);
        plus(&mut self.weighed, &other.weighed);
        for (a, b) in self.refused.iter_mut().zip(&other.refused) {
            plus(a, b);
        }
        for (a, b) in self.passed.iter_mut().zip(&other.passed) {
            plus(a, b);
        }
        plus(&mut self.given_up, &other.given_up);
        plus(&mut self.nth, &other.nth);
        for (a, b) in self.timeouts.iter_mut().zip(&other.timeouts) {
            plus(a, b);
        }
        plus(&mut self.rechecks, &other.rechecks);
        plus(&mut self.thrown_from, &other.thrown_from);
        plus(&mut self.thrown_hold, &other.thrown_hold);
        self.pushes_skipped += other.pushes_skipped;
        plus(&mut self.volley, &other.volley);
        plus(&mut self.near, &other.near);
        plus(&mut self.close, &other.close);
        plus(&mut self.close_gate, &other.close_gate);
        plus(&mut self.held_funnel, &other.held_funnel);
        plus(&mut self.held_busy, &other.held_busy);
        plus(&mut self.held_dropped, &other.held_dropped);
        plus(&mut self.committed, &other.committed);
        plus(&mut self.rest_apart, &other.rest_apart);
    }

    /// [G624] The throws, the flown rests against the old roll's and the refusals by reason, as a match-end log
    /// line: `thrown 3; the flown rest from the old roll's, under 0.5/1/2/4/8/16 m and farther: 1/1/0/1/0/0/0; places
    /// held back: lands in the thrower's blast 4, ...; throws given up: ...`.
    pub(crate) fn landing_line(&self) -> String {
        let join = |n: &[u32]| n.iter().map(u32::to_string).collect::<Vec<_>>().join("/");
        let bounds = REST_APART_M.iter().map(|m| format!("{m}")).collect::<Vec<_>>().join("/");
        let mut held = [0u32; GRENADE_REASONS];
        for by_source in &self.refused {
            for (sum, n) in held.iter_mut().zip(by_source) {
                *sum += n;
            }
        }
        let by_reason = |n: &[u32; GRENADE_REASONS]| {
            REFUSE_NAMES.iter().zip(n).map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join(", ")
        };
        format!(
            "thrown {}; the flown rest from the old roll's, under {bounds} m and farther: {}; places held back: {}; throws given up: {}",
            self.nth.iter().sum::<u32>(),
            join(&self.rest_apart),
            by_reason(&held),
            by_reason(&self.given_up)
        )
    }
}

/// [A227] The bench's counts of the hit marker ([`CombatTuning::hit_bearing`]), by team: what a hit with no shooter sensed
/// led to, so that a by-side bench shows which of its steps the outcome follows. Nothing live.
pub(crate) mod hit_marks {
    use super::super::super::side::Side;
    #[cfg(test)]
    use super::super::super::side::column;

    /// One count of a team.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(not(test), expect(dead_code, reason = "only the tests and the bench make it"))]
    pub(crate) enum Mark {
        /// A hit with no shooter sensed (with the switch on or off: the hits the marker is for) ...
        Unsensed,
        /// ... of them taken while carrying.
        UnsensedCarrying,
        /// The marker's direction turned to (a threat set) ...
        Marked,
        /// ... while carrying.
        MarkedCarrying,
        /// Not turned to: a seen target kept (`hit_bearing_with_target` off); no shot of an enemy aimed at it found.
        KeptTarget,
        NoShooter,
        /// Ticks of the look along a marker's direction: the view turned with the legs going, standing, or the look given
        /// way to a carry or a use (`Override::glance`).
        LookWalking,
        LookStanding,
        LookYielded,
        /// The cover sought from a marker's direction: declined by a carrier (or `hit_cover` off), a spot taken, none found.
        CoverDeclined,
        CoverBegan,
        CoverNoSpot,
        /// A glance along a teammate's marker callout (`know::ShotFrom`).
        CalloutGlance,
        /// [A227b] A shot that meets the bot from an enemy it does not sense (`hit_at_shot`): the marker due ...
        ShotDue,
        /// ... of them from outside its view (the out-of-view shots A222 found live) ...
        ShotDueOutOfView,
        /// ... the marker taken when due, not taken (a threat held the look, a seen target kept) ...
        ShotShown,
        ShotNotShown,
        /// ... and a taken one that a health drop confirmed within `SHOT_MARK_CONFIRM_MS`, or not.
        ShotConfirmed,
        ShotUnconfirmed,
        /// [A274] `hit_shooter` marked, a hit with a shooter sensed: the marker had a seen enemy along it, none (looked along
        /// it), none and a seen target kept; and the marker's enemy was not the nearest one sensed firing (the pick changed).
        ShooterSeen,
        ShooterLook,
        ShooterKept,
        ShooterNotNearest,
    }

    /// The marks in order, and their names in the tally.
    #[cfg(test)]
    pub(crate) const MARKS: [(Mark, &str); 23] = [
        (Mark::Unsensed, "unsensed_hits"),
        (Mark::UnsensedCarrying, "unsensed_hits_carrying"),
        (Mark::Marked, "marked"),
        (Mark::MarkedCarrying, "marked_carrying"),
        (Mark::KeptTarget, "kept_target"),
        (Mark::NoShooter, "no_shooter"),
        (Mark::LookWalking, "look_ticks_walking"),
        (Mark::LookStanding, "look_ticks_standing"),
        (Mark::LookYielded, "look_ticks_yielded"),
        (Mark::CoverDeclined, "cover_declined"),
        (Mark::CoverBegan, "cover_began"),
        (Mark::CoverNoSpot, "cover_no_spot"),
        (Mark::CalloutGlance, "callout_glances"),
        (Mark::ShotDue, "shot_due"),
        (Mark::ShotDueOutOfView, "shot_due_out_of_view"),
        (Mark::ShotShown, "shot_shown"),
        (Mark::ShotNotShown, "shot_not_shown"),
        (Mark::ShotConfirmed, "shot_confirmed"),
        (Mark::ShotUnconfirmed, "shot_unconfirmed"),
        (Mark::ShooterSeen, "mark_seen"),
        (Mark::ShooterLook, "mark_look"),
        (Mark::ShooterKept, "mark_kept"),
        (Mark::ShooterNotNearest, "mark_not_nearest"),
    ];

    #[cfg(test)]
    thread_local! {
        static MARKED: std::cell::Cell<[[u64; MARKS.len()]; 2]> = const { std::cell::Cell::new([[0; MARKS.len()]; 2]) };
    }

    /// `side`'s `mark` happened once.
    #[cfg(test)]
    pub(crate) fn add(side: Side, mark: Mark) {
        MARKED.with(|cell| {
            let mut all = cell.get();
            all[column(side)][mark as usize] += 1;
            cell.set(all);
        });
    }

    #[cfg(not(test))]
    pub(crate) fn add(_: Side, _: Mark) {}

    /// The marks so far, by team and [`MARKS`] order.
    #[cfg(test)]
    pub(crate) fn counted() -> [[u64; MARKS.len()]; 2] {
        MARKED.with(|cell| cell.get())
    }
}

/// [A277] [measure] Reloads at the clip end of the shot that emptied the weapon ([`CombatTuning::empty_reload`]): begun by
/// the count with the key, and left to the habit's key because a jump was in the keys then. The client refuses a reload
/// while the player tries to jump (`can_reload` 0x2E3DA0 -> 0x2E4140 -> `is_trying_to_jump` 0x2FC230: the jump key, then
/// more of the player) or to sprint (0x2E4170 -> `is_trying_to_sprint` 0x2FC1F0: the sprint and forward keys, none of back,
/// fire and crouch, then 0x2DBF40, not decoded); the sprint is taken off with the key, the jump is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EmptyReloads {
    pub(crate) begun: u32,
    pub(crate) blocked: u32,
}

impl std::ops::AddAssign for EmptyReloads {
    fn add_assign(&mut self, other: Self) {
        self.begun += other.begun;
        self.blocked += other.blocked;
    }
}

/// [measure] What fire through cover did in one life of a reflex (the bench's owner counts add the lives up; nothing decides by
/// them): ticks the trigger was pressed at a target not in sight, bursts begun (one per [`CombatTuning::fire_through_gap_ms`] at
/// most), and the chances refused by what: the damage share under the bar, a mate in the line, the gap since the last burst.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ThroughStats {
    pub(crate) ticks: u32,
    pub(crate) bursts: u32,
    pub(crate) refused_share: u32,
    pub(crate) refused_friend: u32,
    pub(crate) refused_gap: u32,
}

impl ThroughStats {
    #[cfg(test)]
    pub(crate) fn total(&self) -> u32 {
        self.ticks + self.bursts + self.refused_share + self.refused_friend + self.refused_gap
    }

    #[cfg(test)]
    pub(crate) fn add(&mut self, other: &Self) {
        self.ticks += other.ticks;
        self.bursts += other.bursts;
        self.refused_share += other.refused_share;
        self.refused_friend += other.refused_friend;
        self.refused_gap += other.refused_gap;
    }
}

/// [measure] What the outranged rule did in one life of a reflex (the bench's owner counts add the lives up; nothing decides by
/// them), in reflex thinks: the target seen was a sniper beyond the weapon's band (`sightings`), and he was facing it
/// (`facing`); of them, thinks with the bot in the open (`exposed`). [FT1] Thinks outranged by a fact ([`OutrangedFact`]):
/// by the fact (`by_fact`: hit me, killed from there) and by his weapon kind (`by_kind`, [`OutrangedStats::KINDS`]); breaks
/// of his sight begun for it (`hides`), refused for want of a spot or a duel (`no_hide`), peeks back dropped from a hit's
/// hide (`peeks_dropped`); thinks it kept its way instead because it acted on the objective (`task_kept`). [FT1] The hits
/// it took from beyond the trigger's range, by his weapon kind (`hits`, `hits_took_milli`, [`OutrangedStats::HITS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OutrangedStats {
    pub(crate) sightings: u32,
    pub(crate) facing: u32,
    pub(crate) exposed: u32,
    pub(crate) by_fact: [u32; 2],
    pub(crate) by_kind: [u32; 6],
    pub(crate) hides: u32,
    pub(crate) no_hide: u32,
    pub(crate) peeks_dropped: u32,
    pub(crate) task_kept: u32,
    /// [FT1] Hits from beyond the trigger's range of a shooter whose weapon is known, by his kind ([`Self::KINDS`]), in
    /// [`Self::HITS`]' slots ([`Reflex::weigh_hit`], [`HitBy::kept`]).
    pub(crate) hits: [[u32; 5]; 6],
    /// [FT1] What the counted ones of them took, thousandths of a pool, summed: the pain (every box feeds it) and the
    /// body pool.
    pub(crate) hits_took_milli: [[u32; 2]; 6],
}

impl OutrangedStats {
    /// The names of [`Self::by_kind`]'s slots: the enemy's weapon kind as the match knows it, none last.
    #[cfg(test)]
    pub(crate) const KINDS: [&'static str; 6] = ["pistol", "smg", "shotgun", "rifle", "sniper", "unknown"];

    /// The slot of [`Self::by_kind`] for `kind`.
    pub(super) const fn kind_index(kind: Option<WeaponKind>) -> usize {
        match kind {
            Some(WeaponKind::Pistol) => 0,
            Some(WeaponKind::Smg) => 1,
            Some(WeaponKind::Shotgun) => 2,
            Some(WeaponKind::Rifle) => 3,
            Some(WeaponKind::Sniper | WeaponKind::IronSniper) => 4,
            None => 5,
        }
    }

    #[cfg(test)]
    pub(crate) fn total(&self) -> u32 {
        self.sightings
            + self.facing
            + self.exposed
            + self.by_fact.iter().sum::<u32>()
            + self.by_kind.iter().sum::<u32>()
            + self.hides
            + self.no_hide
            + self.peeks_dropped
            + self.task_kept
            + self.hits.iter().flatten().sum::<u32>()
            + self.hits_took_milli.iter().flatten().sum::<u32>()
    }

    #[cfg(test)]
    pub(crate) fn add(&mut self, other: &Self) {
        self.sightings += other.sightings;
        self.facing += other.facing;
        self.exposed += other.exposed;
        for (n, o) in self.by_fact.iter_mut().zip(other.by_fact) {
            *n += o;
        }
        for (n, o) in self.by_kind.iter_mut().zip(other.by_kind) {
            *n += o;
        }
        self.hides += other.hides;
        self.no_hide += other.no_hide;
        self.peeks_dropped += other.peeks_dropped;
        self.task_kept += other.task_kept;
        for (n, o) in self.hits.iter_mut().flatten().zip(other.hits.iter().flatten()) {
            *n += o;
        }
        for (n, o) in self.hits_took_milli.iter_mut().flatten().zip(other.hits_took_milli.iter().flatten()) {
            *n += o;
        }
    }
}

impl Reflex {
    /// [measure] [range-fire] Its bursts begun this life.
    pub(crate) fn burst_stats(&self) -> BurstStats {
        let mut stats = self.bursts.burst_stats;
        if let Some(open) = self.bursts.burst_open {
            stats.realise(open);
        }
        stats
    }

    /// [measure] [range-fire] The trigger was pressed at `now`: the open burst's last fire tick; [TR2] with `tracing`, the
    /// fired burst of `place` at `target` (`distance` m) by the path `how` (`smoke`: sprayed into his cloud) goes on, or a
    /// new one begins.
    pub(super) fn burst_fired(
        &mut self,
        now: u32,
        place: Place,
        (target, distance, how, smoke): (Place, f32, &'static str, bool),
        class: WeaponClass,
    ) {
        if let Some(open) = &mut self.bursts.burst_open {
            open.last = Some(now);
        }
        self.shots.fire_target = Some(target);
        if !self.notes.tracing {
            return;
        }
        match &mut self.bursts.fired_burst {
            Some(f) if f.target == target && f.how == how && now <= f.last + FIRED_GAP_MS => {
                f.last = now;
                f.presses += 1;
                f.smoke |= smoke;
            }
            _ => {
                self.close_fired();
                let (first, last, presses, rounds) = (now, now, 1, 0);
                let burst = FiredBurst { place, target, distance, class, how, smoke, first, last, presses, rounds };
                self.bursts.fired_burst = Some(burst);
            }
        }
    }

    /// [TR2] The fired burst ends: its record for the trace.
    pub(super) fn close_fired(&mut self) {
        if let Some(f) = self.bursts.fired_burst.take() {
            self.bursts.fired_notes.push(f.json());
        }
    }

    /// [TR2] The records of the fired bursts that ended since the last call (with `tracing`).
    pub(crate) fn take_fired_notes(&mut self) -> Vec<serde_json::Value> {
        std::mem::take(&mut self.bursts.fired_notes)
    }

    /// [accuracy] The rounds its shots fired at each target at `until` and before, not taken yet.
    pub(crate) fn take_rounds_at(&mut self, until: u32) -> Vec<(Place, u32)> {
        self.shots.rounds_at.take_until(until)
    }

    /// [measure] [range-fire] The open burst ends: its realised length into the stats.
    pub(super) fn close_burst(&mut self) {
        if let Some(open) = self.bursts.burst_open.take() {
            self.bursts.burst_stats.realise(open);
        }
    }

    /// [range-fire] The note of the burst begun last, once: planned length, band, the draw and the pull in effect.
    pub(crate) fn take_burst_note(&mut self) -> Option<serde_json::Value> {
        self.bursts.burst_note.take()
    }

    /// [measure] What fire through cover did this life.
    #[cfg(test)]
    pub(crate) fn through_stats(&self) -> ThroughStats {
        self.through.through_stats
    }

    /// [measure] What the outranged rule did this life.
    #[cfg(test)]
    pub(crate) fn outranged_stats(&self) -> OutrangedStats {
        self.outrange.outranged_stats
    }

    /// [measure] What the grenade logic has done this life, counted as it
    /// ran; nothing decides by it.
    pub(crate) fn grenade_stats(&self) -> GrenadeStats {
        self.grenades.grenade_stats
    }

    /// [reload in cover] [measure] This life's counts ([`ReloadCoverStats`]).
    #[cfg(test)]
    pub(super) fn reload_cover_stats(&self) -> ReloadCoverStats {
        self.cover_reload.reload_cover_stats
    }

    /// The side step's reasons so far ([`StrafeStats`]).
    #[cfg(test)]
    pub(crate) fn strafe_stats(&self) -> StrafeStats {
        self.footwork.strafe_stats
    }
}

/// [D8] The ticks a burst under way was held through a closed ray with a part of its target in sight ([`ray_stops`]).
#[cfg(test)]
pub(crate) mod burst_rays {
    use std::sync::atomic::{AtomicU64, Ordering};

    static HELD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn held(ray: super::super::super::aimpoint::Blocked) {
        let i = usize::from(matches!(ray, super::super::super::aimpoint::Blocked::Aim(_)));
        HELD[i].fetch_add(1, Ordering::Relaxed);
    }

    /// Held ticks [view ray, aim ray].
    pub(crate) fn counts() -> [u64; 2] {
        HELD.each_ref().map(|a| a.load(Ordering::Relaxed))
    }
}
