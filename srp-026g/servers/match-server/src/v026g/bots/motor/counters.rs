//! What the motor counts, a module a topic, for the bench's lines and the match-end nav lines: it decides nothing.

#[cfg(test)]
use mapdata::Vec3;
#[cfg(test)]
use super::{Feel, SprintBlock};
#[cfg(test)]
use super::landing::LandingFrom;
#[cfg(test)]
use super::press::{BandWatch, FlownOff, WALK_JUMP_TOP_M};

/// The sprint jump counters' bands start here, metres ([`sprint_jumps`]): a little under the standing jump's cap, so that the
/// links of the capped band (the cap to 1.05 m) are counted apart.
#[cfg(test)]
const SPRINT_BAND_FROM_M: f32 = 0.95;

/// [A386] The gap and rim presses backed off from as not flown ([`flown_press_off`]): off the take-off's height, a slow press too
/// fast.
#[cfg(test)]
pub(crate) mod flown_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    pub(crate) fn off(why: super::FlownOff) {
        COUNTS[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// Off the height, too fast, off the lead, off the line, too slow.
    pub(crate) fn counts() -> [u64; 5] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// A run of cut ticks longer than this, ticks (2 s), counts as the body staying above the drop.
#[cfg(test)]
const DROP_AIM_LONG_TICKS: u32 = 40;

/// The landings of route jumps and of planned drops by how far the carried run is from the way (the smaller of its
/// angle to the route's next leg and to the goal): 0-30, 30-60, 60-90, over 90 degrees, and those with a wall within
/// the coast; and how many of them were braked ([`Feel::landing_cancel_deg`], [`Feel::landing_cancel_drops`]).
#[cfg(test)]
pub(crate) mod landings {
    use super::LandingFrom;
    use std::sync::atomic::{AtomicU64, Ordering};

    const BANDS: usize = 4;
    /// By jump then drop: the bands, then the walls, of the landings seen; the same of those braked.
    static COUNTS: [[[AtomicU64; BANDS + 1]; 2]; 2] =
        [const { [const { [const { AtomicU64::new(0) }; BANDS + 1] }; 2] }; 2];

    /// A landing run at `against` radians from the way, into a wall or not, braked or not.
    pub(crate) fn seen(from: LandingFrom, against: f32, wall: bool, braked: bool) {
        let band = if wall { BANDS } else { ((against.to_degrees() / 30.0) as usize).min(BANDS - 1) };
        let counts = &COUNTS[from as usize];
        counts[0][band].fetch_add(1, Ordering::Relaxed);
        if braked {
            counts[1][band].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Seen and braked, by band (the last is the walls), of the route jumps.
    pub(crate) fn counts() -> [[u64; BANDS + 1]; 2] {
        counts_of(LandingFrom::Jump)
    }

    /// The same of the planned drops.
    pub(crate) fn drop_counts() -> [[u64; BANDS + 1]; 2] {
        counts_of(LandingFrom::Drop)
    }

    fn counts_of(from: LandingFrom) -> [[u64; BANDS + 1]; 2] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[from as usize][k][b].load(Ordering::Relaxed)))
    }
}

/// The sprint by the turn ahead ([`Feel::sprint_turns`](super::Feel::sprint_turns), the route tally's `sprint_turns`):
/// of the walking ticks of the legs it is for, those it sprinted, those of them on a stretch the old rule does not sprint
/// (under `sprint_from_m` of straight way ahead, the old rule's start; under `sprint_until_m`, its release before a
/// corner); the sprints it let go of by why ([`End`]); the ticks it took none up for want of room before a sharp
/// turn or before the route's end; and the sprints it held that a later release let go of the same tick ([`Overrule`]).
#[cfg(test)]
pub(crate) mod sprint_turns {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::Feel;

    static COUNTS: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];

    /// Why a sprint held under the rule was let go of.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum End {
        /// The walk stopped to turn on the spot.
        Standing = 4,
        /// The release before a sharp turn or a jump.
        Sharp = 5,
        /// Before the route's end.
        RouteEnd = 6,
        /// The view too far off the way.
        Facing = 7,
    }

    /// A release after the rule that let go of a sprint the rule held, the same tick (they must still win).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Overrule {
        /// A low passage ahead (crouched).
        Low = 10,
        /// Lining up for a jump of the route.
        Jump = 11,
        /// The reckoned bar ([`super::Motor`]'s reserve or a jump the bar is short for).
        Bar = 12,
        /// A planned drop unsafe at a sprint (`Feel::drop_walk`).
        Drop = 13,
    }

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    fn overruled(by: Overrule) {
        add(by as usize);
    }

    /// A walking tick under the rule, with the sprint held or not, `straight` metres of the old rule's straight way ahead.
    fn walked(sprint: bool, straight: f32, feel: &Feel) {
        add(0);
        if sprint {
            add(1);
            if straight < feel.sprint_from_m {
                add(2);
            }
            if straight < feel.sprint_until_m {
                add(3);
            }
        }
    }

    fn ended(end: End) {
        add(end as usize);
    }

    /// A tick facing the way with no room for a sprint before a sharp turn (`sharp`) or before the route's end.
    fn no_room(sharp: bool) {
        add(if sharp { 8 } else { 9 });
    }

    /// A tick of the legs it is for on an edge's floor ([`super::Floor::Edge`]), left to the old rule, with a sprint on at
    /// its start or not.
    fn at_edge(sprinting: bool) {
        add(14);
        if sprinting {
            add(15);
        }
    }

    /// A tick of the legs it is for within [`super::Feel::sprint_from_m`] of a jump, left to the old rule, with a sprint on at
    /// its start or not.
    fn near_jump(sprinting: bool) {
        add(16);
        if sprinting {
            add(17);
        }
    }

    /// Walking ticks, sprinting, sprinting under the old start, sprinting under the old release; let go of standing, at a
    /// sharp turn, before the end, off the way; no room before a sharp turn, before the end; held by the rule and let go of
    /// the same tick for a low passage, a jump, the bar, a planned drop ([`Overrule`]); ticks at an edge left to the old
    /// rule, of them with a sprint on; the same within the old rule's straight of a jump.
    pub(crate) fn counts() -> [u64; 18] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The sprint at planned drops (`Feel::drop_walk`): the ticks it was let go of before one (by what the planner knows of
/// it: unsafe at a sprint, no record by the way the route was made, a descent by walk links only), the ticks the
/// release was skipped as the drop is safe at a sprint, the hard falls (`stuck::HARD_FALL_M` or more) within
/// [`DROP_SPRINTED_WATCH_S`] of a drop's edge crossed at a sprint (the harm); and the releases as episodes (the trace of
/// #671): the seconds and metres from the first tick to the edge, and the seconds from the edge, and from the landing,
/// to the sprint back, in bins.
#[cfg(test)]
pub(crate) mod drop_walks {
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::v026g::bots::path::DropRecord;

    /// Released ticks by kind (unsafe 0, unknown 1), skipped as safe 6, skipped as a descent by walk links 5, hard falls 7,
    /// no edge 14 and unresolved 15; the episodes by kind are apart.
    const HEAD: usize = 16;
    /// The bins: start to edge 0.1 s x 60, start to edge 0.25 m x 24, edge to sprint 0.1 s x 100, landing to sprint 0.1 s x 100.
    const T_EDGE: usize = 60;
    const D_EDGE: usize = 24;
    const T_SPRINT: usize = 100;
    const LEN: usize = HEAD + T_EDGE + D_EDGE + 2 * T_SPRINT;
    static COUNTS: [AtomicU64; LEN] = [const { AtomicU64::new(0) }; LEN];

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    fn kind(record: DropRecord) -> usize {
        match record {
            DropRecord::Unsafe => 0,
            _ => 1,
        }
    }

    /// A tick the sprint was let go of.
    pub(crate) fn released(record: DropRecord) {
        add(kind(record));
    }

    /// A tick the release was skipped as the drops ahead are descents by walk links only.
    pub(crate) fn skipped_as_descent() {
        add(5);
    }

    pub(crate) fn skipped_as_safe() {
        add(6);
    }

    pub(crate) fn hard_fall_sprinted() {
        add(7);
    }

    /// A release begins.
    pub(crate) fn episode(record: DropRecord) {
        EPISODES[kind(record)].fetch_add(1, Ordering::Relaxed);
    }

    static EPISODES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// The edge crossed `seconds` after the release began, the drop's edge `metres` along then.
    pub(crate) fn edge_after(seconds: f32, metres: f32) {
        add(HEAD + ((seconds / 0.1) as usize).min(T_EDGE - 1));
        add(HEAD + T_EDGE + ((metres / 0.25) as usize).min(D_EDGE - 1));
    }

    /// The sprint is back `from_edge` seconds after the edge, and `from_landing` after the landing.
    pub(crate) fn resumed(from_edge: f32, from_landing: Option<f32>) {
        add(HEAD + T_EDGE + D_EDGE + ((from_edge / 0.1) as usize).min(T_SPRINT - 1));
        if let Some(seconds) = from_landing {
            add(HEAD + T_EDGE + D_EDGE + T_SPRINT + ((seconds / 0.1) as usize).min(T_SPRINT - 1));
        }
    }

    /// A release ended without the sprint back: before the edge (the route changed) or after it (10 s).
    pub(crate) fn unresolved(after_edge: bool) {
        add(if after_edge { 15 } else { 14 });
    }

    /// The counts: the head, then the four histograms.
    pub(crate) fn counts() -> Vec<u64> {
        COUNTS.iter().map(|c| c.load(Ordering::Relaxed)).collect()
    }

    /// The episodes by kind (unsafe, unknown).
    pub(crate) fn episodes() -> Vec<u64> {
        EPISODES.iter().map(|c| c.load(Ordering::Relaxed)).collect()
    }

    /// The `q` quantile of the bins `d` (each `width` wide, the last open), in the bins' unit.
    pub(crate) fn quantile(d: &[u64], width: f32, q: f32) -> f32 {
        let total: u64 = d.iter().sum();
        if total == 0 {
            return 0.0;
        }
        let mut seen = 0;
        for (k, &n) in d.iter().enumerate() {
            seen += n;
            if seen as f32 >= q * total as f32 {
                return (k as f32 + 0.5) * width;
            }
        }
        d.len() as f32 * width
    }

    /// The layout for the tally: the four histograms' slices of [`counts`].
    pub(crate) const SLICES: [(usize, usize); 4] = [
        (HEAD, T_EDGE),
        (HEAD + T_EDGE, D_EDGE),
        (HEAD + T_EDGE + D_EDGE, T_SPRINT),
        (HEAD + T_EDGE + D_EDGE + T_SPRINT, T_SPRINT),
    ];
}

/// The side keys on a route jump's line ([`Feel::straight_jumps`], [`Motor::on_jump_line`]), ticks: the reflex's side step
/// woven into the walk and the step apart from a teammate, each added (the switch off) and held off (on).
#[cfg(test)]
pub(crate) mod straight_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// What a tick's side key on a jump's line was.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Slot {
        WeaveAdded,
        WeaveHeld,
        ApartAdded,
        ApartHeld,
    }

    static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    pub(crate) fn add(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// The weave added / held off, the step apart added / held off.
    pub(crate) fn counts() -> [u64; 4] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The sprint gap links of routes ([`Leap::SprintGap`], `Feel::sprint_gaps`): presses by the speed at the press (under
/// 3.5, 3.5-4.5, 4.5 and over m/s: the speed after the turn is a GUESS to read off this), and those given up.
#[cfg(test)]
pub(crate) mod sprint_gaps {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    /// [A386] A sprint link refused by the client's sprint gate with no walking press: the route planned again without it.
    pub(crate) fn refused() {
        COUNTS[7].fetch_add(1, Ordering::Relaxed);
    }

    /// [A386] A sprint link at its press short of the client's sprint jump (the speed under the body's cap, or the sprint not
    /// held): backed off for another run-up.
    pub(crate) fn backed_off() {
        COUNTS[8].fetch_add(1, Ordering::Relaxed);
    }

    /// A press with the sprint key held (4) or not (5): the lining up lets go of it with `band_jump_gate` off.
    pub(crate) fn sprint_held(held: bool) {
        COUNTS[if held { 4 } else { 5 }].fetch_add(1, Ordering::Relaxed);
    }

    /// A gap got across: the body is at the landing after a press.
    pub(crate) fn across() {
        COUNTS[6].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn pressed(speed: f32) {
        let band = if speed < 3.5 { 0 } else if speed < 4.5 { 1 } else { 2 };
        COUNTS[band].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn gave_up() {
        COUNTS[3].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed under 3.5 m/s, 3.5-4.5, 4.5 and over, given up, pressed with the sprint key held and not, got across; [A386]
    /// refused, backed off short of the sprint.
    pub(crate) fn counts() -> [u64; 9] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A386] The ticks the move keys were let go after a gap or rim link's reckoned landing ([`Stay`]).
pub(crate) mod stays {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering};

    #[cfg(test)]
    static LET_GO: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    static HELD: AtomicU64 = AtomicU64::new(0);

    #[cfg(test)]
    pub(crate) fn let_go() {
        LET_GO.fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn count() -> u64 {
        LET_GO.load(Ordering::Relaxed)
    }

    /// [item 10] A held sprint's walk played (`Stay::Held`) and ended at `feet` after `steps` held steps (`off_ground`: the body
    /// left the ground): its nav line, the end against the link's `landing`.
    pub(crate) fn held(feet: mapdata::Vec3, landing: mapdata::Vec3, steps: u32, off_ground: bool) -> String {
        bench!(HELD.fetch_add(1, Ordering::Relaxed));
        // Up when the walk ended at the landing's height (within the grid's landing band, `mapdata::grid::LAND_HEIGHT_M`); a
        // miss ends under it (Rudnya day 2's: 0.35 m under the take-off, the try again from there).
        let up = (feet.y - landing.y).abs() <= mapdata::grid::LAND_HEIGHT_M;
        format!(
            "nav: held sprint {}: forward held {steps} steps{}, ended at ({:.2}, {:.2}, {:.2}), {:.2} m across and {:+.2} m from the landing ({:.2}, {:.2}, {:.2})",
            if up { "up" } else { "missed" },
            if off_ground { " (left the ground)" } else { "" },
            feet.x,
            feet.y,
            feet.z,
            feet.distance_xz(landing),
            feet.y - landing.y,
            landing.x,
            landing.y,
            landing.z
        )
    }

    /// [item 10] The held sprints' landings played.
    #[cfg(test)]
    fn held_count() -> u64 {
        HELD.load(Ordering::Relaxed)
    }
}

/// The ledge jumps of routes whose landing was out of reach of the press from where the feet were ([`Feel::press_in_reach`],
/// [`Ahead::out_of_reach`]): pressed so (the switch off), the ticks held from the press (on), and the jumps given up at the
/// take-off's place under its floor (on).
#[cfg(test)]
pub(crate) mod low_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    fn pressed() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn held() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    fn gave_up() {
        COUNTS[2].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed out of reach, ticks held, given up under the take-off.
    pub(crate) fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A364 P6] Route presses whose walk would not carry the jump to its landing ([`Feel::walk_jump_reach`]): backed off to the run-up,
/// and pressed short all the same (a second arrival, or no run-up clear); and the presses whose walk reaches it.
#[cfg(test)]
pub(crate) mod walk_reach {
    use std::sync::atomic::{AtomicU64, Ordering};

    static REACHED: AtomicU64 = AtomicU64::new(0);
    static BACKED_OFF: AtomicU64 = AtomicU64::new(0);
    static PRESSED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn reached() {
        REACHED.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn backed_off() {
        BACKED_OFF.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn pressed_short() {
        PRESSED.fetch_add(1, Ordering::Relaxed);
    }

    /// Backed off, pressed short, pressed with the walk that reaches.
    pub(crate) fn counts() -> [u64; 3] {
        [BACKED_OFF.load(Ordering::Relaxed), PRESSED.load(Ordering::Relaxed), REACHED.load(Ordering::Relaxed)]
    }
}

/// [loops] The ticks a slow press's body was let go before its window, its rest predicted inside it ([`let_go_travel_m`]).
#[cfg(test)]
pub(super) mod slow_rests {
    use std::sync::atomic::{AtomicU64, Ordering};

    static EARLY: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn let_go_early() {
        EARLY.fetch_add(1, Ordering::Relaxed);
    }

    /// The ticks let go early.
    pub(crate) fn count() -> u64 {
        EARLY.load(Ordering::Relaxed)
    }
}

/// [loops] The waits at a route jump's press point that lasted [`PRESS_WAIT_S`] and spent a try ([`PressWait`]).
#[cfg(test)]
pub(crate) mod press_waits {
    use std::sync::atomic::{AtomicU64, Ordering};

    static SPENT: AtomicU64 = AtomicU64::new(0);
    static BLOCKED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn spent() {
        SPENT.fetch_add(1, Ordering::Relaxed);
    }

    /// [stuck watch] A tick at a route jump that pressed nothing with the walk held and the body still: its wait runs
    /// (`Motor::jump_key`).
    pub(crate) fn blocked() {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
    }

    /// The tries spent by a wait.
    pub(crate) fn count() -> u64 {
        SPENT.load(Ordering::Relaxed)
    }

    /// The ticks a wait ran for a body held still with its walk held ([`blocked`]).
    pub(crate) fn blocked_count() -> u64 {
        BLOCKED.load(Ordering::Relaxed)
    }
}

/// [press forecast] The forecast presses' events ([`PressFlyer`], `Motor::cast_tick`): decide nothing.
/// [take-off rest] The rests brought onto a jump link's take-off before their ask ([`super::CastLink::takeoff`]): the match-end
/// nav line ([`take_match_line`]) and the bench's.
pub(crate) mod takeoff_rests {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::super::counters::{here, take_all};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Slot {
        /// A try's first rest (off the take-off rest) found no press: on to the take-off rest.
        ToTakeOff,
        /// A tap toward the take-off rest.
        Taps,
        /// A rest asked on the take-off rest.
        AskedOn,
        /// A later rest asked off it (no tap brought it nearer, or the taps spent).
        AskedOff,
        /// A press from a rest on the take-off rest.
        PressedOn,
        /// … of them, from a rest that taps brought there.
        PressedAfterTaps,
        /// A press from rest by the standing rule (step 0, [`super::super::press_plan::Plan::decide`]).
        Standing,
        /// [Slow(5)] A stored press's rest asked with its 5-step walk-up's late neighbour (`press_plan::STORED_EXTRA_STEPS`).
        Slow5Asked,
        /// … pressed at its 5th step.
        Slow5Pressed,
    }

    #[cfg(test)]
    pub(crate) const SLOTS: [Slot; 9] = [
        Slot::ToTakeOff,
        Slot::Taps,
        Slot::AskedOn,
        Slot::AskedOff,
        Slot::PressedOn,
        Slot::PressedAfterTaps,
        Slot::Standing,
        Slot::Slow5Asked,
        Slot::Slow5Pressed,
    ];

    #[cfg(test)]
    static ALL: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    pub(crate) fn count(slot: Slot) {
        here(|c| c.takeoff_rests[slot as usize].add(1));
        bench!(ALL[slot as usize].fetch_add(1, Ordering::Relaxed));
    }

    /// Since the process started (the bench's lines).
    #[cfg(test)]
    pub(crate) fn get(slot: Slot) -> u64 {
        ALL[slot as usize].load(Ordering::Relaxed)
    }

    /// The match-end nav line's text, and the match's counts set to zero.
    pub(crate) fn take_match_line() -> String {
        let n = here(|c| take_all(&c.takeoff_rests));
        format!(
            "take-off rests in this match: first rests with no press sent on to the take-off rest {}, taps {}, rests asked on the take-off {} and off it {}, presses from rest on the take-off {} ({} after taps: tries the first rest would have spent), standing presses from rest {}, stored 5-step presses asked with their 6th step {} and pressed {}",
            n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8]
        )
    }
}

pub(crate) mod press_casts {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::super::counters::{here, take_all};

    #[cfg(test)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Slot {
        /// A moving plan made (a chain flown).
        Planned,
        /// A chain whose feet never enter the zone.
        NoZone,
        /// A candidate's flight.
        Flights,
        /// A press on the plan's tick.
        Pressed,
        /// A pass (walk-in or rest) whose longest run of landing ticks was one or two: no press ([`super::super::press_plan::MIN_RUN`]).
        Narrow,
        /// A moving pass with no landing tick.
        NoLanding,
        /// At the bail-out with flights to fly.
        NotFlownInTime,
        /// The body off the chain's place: planned again.
        Moved,
        /// A rest asked.
        RestAsk,
        /// A try spent: no press from the moving pass nor the rest.
        SpentNoPress,
        /// A try spent: at rest where the rest was asked.
        SpentRestAgain,
        /// A try spent: the deadline.
        SpentDeadline,
        /// A press followed to its rest: up on the landing.
        WatchedUp,
        /// … not up.
        WatchedNotUp,
        /// … its rest farther than `CAST_OFF_M` from the forecast's.
        OffForecast,
        /// A walk-in learned with no run (its coarse pass flown in time): later tries skip it.
        LearnedNoRun,
        /// A rest that got up, learned for the link.
        LearnedRest,
        /// A walk-in skipped for what the match learned.
        LearnedSkip,
        /// A press held for a world: the reckoning had the body down off the landing ([`super::WatchPhase::Held`]).
        Held,
        /// … and a world then showed it up on the landing.
        HeldUp,
        /// [S108] A rest that crept off its ask with no key: asked from the end of a hold ([`super::Creep`]).
        Creeps,
        /// [sprint pass] A sprint walk-in's plan made (in [`Slot::Planned`] too).
        SprintPlanned,
        /// … its press (in [`Slot::Pressed`] too).
        SprintPressed,
        /// … no run from it, learned for the link (later tries walk in at the cap).
        SprintNoRun,
        /// [sprint pass] A tick a sprint walk-in's keys kept their sprint through a walking jump's lining up
        /// ([`super::Motor::lined_keys`]).
        SprintKept,
    }

    #[cfg(test)]
    pub(crate) const SLOTS: [Slot; 25] = [
        Slot::Planned,
        Slot::NoZone,
        Slot::Flights,
        Slot::Pressed,
        Slot::Narrow,
        Slot::NoLanding,
        Slot::NotFlownInTime,
        Slot::Moved,
        Slot::RestAsk,
        Slot::SpentNoPress,
        Slot::SpentRestAgain,
        Slot::SpentDeadline,
        Slot::WatchedUp,
        Slot::WatchedNotUp,
        Slot::OffForecast,
        Slot::LearnedNoRun,
        Slot::LearnedRest,
        Slot::LearnedSkip,
        Slot::Held,
        Slot::HeldUp,
        Slot::Creeps,
        Slot::SprintPlanned,
        Slot::SprintPressed,
        Slot::SprintNoRun,
        Slot::SprintKept,
    ];

    #[cfg(test)]
    static COUNTS: [AtomicU64; 25] = [const { AtomicU64::new(0) }; 25];

    /// A chain played (a plan made or a rest asked), for the match-end CPU line.
    pub(crate) fn chained() {
        here(|c| c.press_casts[0].add(1));
    }

    /// [`chained`], passing the chain through.
    pub(crate) fn chained_with<T>(chain: T) -> T {
        chained();
        chain
    }

    /// A flight flown.
    pub(crate) fn flown() {
        here(|c| c.press_casts[1].add(1));
    }

    /// The chains and the flights since the last call (the match-end CPU line).
    pub(crate) fn take_match() -> (u64, u64) {
        here(|c| take_all(&c.press_casts)).into()
    }

    #[cfg(test)]
    pub(crate) fn count(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn get(slot: Slot) -> u64 {
        COUNTS[slot as usize].load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub(crate) mod late_presses {
    use std::sync::atomic::{AtomicU64, Ordering};

    static BACKED_OFF: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn backed_off() {
        BACKED_OFF.fetch_add(1, Ordering::Relaxed);
    }

    /// The arrivals backed off from.
    fn count() -> u64 {
        BACKED_OFF.load(Ordering::Relaxed)
    }
}

/// The sprint-band ledge jumps (a rise over [`WALK_JUMP_TOP_M`], `Feel::band_jump_gate`): the presses by the ground speed
/// at the press and with the sprint key not held; the arrivals backed off from (refused) by reason, the links with no
/// clear run given up, the ticks the body stood at a face (within [`BAND_FACE_M`], under [`STILL_MS`]) with no press,
/// and the faces picked again after giving up. The jumps given up are in [`sprint_jumps`].
#[cfg(test)]
pub(crate) mod band_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::SprintBlock;

    /// The counters, by name.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Slot {
        PressUnder35,
        Press35To40,
        Press40To45,
        Press45Up,
        PressNoSprint,
        RefusedSlow,
        RefusedNoKey,
        RefusedAiming,
        RefusedBusy,
        RefusedReloading,
        RefusedStaggered,
        RefusedTired,
        RefusedCarrying,
        RefusedDirection,
        NoRunUp,
        FaceStill,
        Repicked,
        StrictUp,
        StrictNotUp,
        HeldOff,
        HoldOver,
        PressedAfterHold,
    }

    const COUNT: usize = Slot::PressedAfterHold as usize + 1;
    static COUNTS: [AtomicU64; COUNT] = [const { AtomicU64::new(0) }; COUNT];

    fn add(slot: Slot) {
        COUNTS[slot as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn pressed(speed: f32, sprint_held: bool) {
        add(if !sprint_held {
            Slot::PressNoSprint
        } else if speed < 3.5 {
            Slot::PressUnder35
        } else if speed < 4.0 {
            Slot::Press35To40
        } else if speed < 4.5 {
            Slot::Press40To45
        } else {
            Slot::Press45Up
        });
    }

    /// An arrival backed off from, by the reason: a `block`, else the sprint key not held, else the speed short of the
    /// press speed, or (`crooked`) the speed enough but the run not along the jump's way.
    pub(crate) fn refused(block: Option<SprintBlock>, sprint_held: bool, crooked: bool) {
        add(match block {
            Some(SprintBlock::Aiming) => Slot::RefusedAiming,
            Some(SprintBlock::Busy) => Slot::RefusedBusy,
            Some(SprintBlock::Reloading) => Slot::RefusedReloading,
            Some(SprintBlock::Staggered) => Slot::RefusedStaggered,
            Some(SprintBlock::Tired) => Slot::RefusedTired,
            Some(SprintBlock::Carrying) => Slot::RefusedCarrying,
            None if !sprint_held => Slot::RefusedNoKey,
            None if crooked => Slot::RefusedDirection,
            None => Slot::RefusedSlow,
        });
    }

    pub(crate) fn no_run_up() {
        add(Slot::NoRunUp);
    }

    pub(crate) fn face_tick() {
        add(Slot::FaceStill);
    }

    pub(crate) fn repicked() {
        add(Slot::Repicked);
    }

    /// A hold off the face begun (a block that passes), one that ran out ([`super::BAND_HOLD_S`]: the try counts), a press
    /// made after a hold.
    pub(crate) fn held_off() {
        add(Slot::HeldOff);
    }

    pub(crate) fn hold_over() {
        add(Slot::HoldOver);
    }

    pub(crate) fn pressed_after_hold() {
        add(Slot::PressedAfterHold);
    }

    /// A band press followed to its end: on the landing's floor within 1.5 s with no second press (up), or not.
    pub(crate) fn strict(up: bool) {
        add(if up { Slot::StrictUp } else { Slot::StrictNotUp });
    }

    /// The counts, by [`Slot`].
    pub(crate) fn counts() -> [u64; COUNT] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }

    /// The first of each kind of ending of a band press, to stderr (the trace of #673): when, where from, where to, the
    /// speed and the sprint key at the press, and where the body is.
    pub(crate) fn trace(what: &str, seconds: f32, watch: &super::BandWatch, now: super::Vec3) {
        static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 60 {
            let (f, t, l) = (watch.from, watch.take_off, watch.landing);
            eprintln!(
                "band-press {what} after {seconds:.2} s: press at ({:.2}, {:.2}, {:.2}) speed {:.2} sprint {}; take-off ({:.2}, {:.2}, {:.2}); landing ({:.2}, {:.2}, {:.2}) rise {:.2}; now ({:.2}, {:.2}, {:.2})",
                f.x, f.y, f.z, watch.speed, watch.sprint, t.x, t.y, t.z, l.x, l.y, l.z, l.y - t.y, now.x, now.y, now.z
            );
        }
    }

    /// What happened at a face.
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Event {
        Press,
        Refused,
        Up,
        GaveUp,
    }

    /// Per face (the take-off's metre bin: x, z, y in 2 m), the presses, the arrivals backed off from, the times it was
    /// got up and given up; the faces of a rise over [`super::WALK_JUMP_TOP_M`] only.
    static FACES: std::sync::Mutex<std::collections::BTreeMap<(i32, i32, i32), [u32; 4]>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    pub(crate) fn face(take_off: super::Vec3, rise: f32, event: Event) {
        if rise <= super::WALK_JUMP_TOP_M {
            return;
        }
        if let Ok(mut faces) = FACES.lock() {
            let key = (take_off.x.floor() as i32, take_off.z.floor() as i32, (take_off.y / 2.0).floor() as i32);
            faces.entry(key).or_default()[event as usize] += 1;
        }
    }

    /// The `n` faces with the most presses and arrivals backed off from: ((x, z, y/2), [presses, refused, up, gave up]).
    pub(crate) fn top_faces(n: usize) -> Vec<((i32, i32, i32), [u32; 4])> {
        let mut faces: Vec<_> = FACES.lock().map(|f| f.iter().map(|(&k, &v)| (k, v)).collect()).unwrap_or_default();
        faces.sort_by(|a, b| (b.1[0] + b.1[1]).cmp(&(a.1[0] + a.1[1])).then(a.0.cmp(&b.0)));
        faces.truncate(n);
        faces
    }
}

/// The sprint lift ([`Feel::fight_lift`]) and the jumps pressed up the same tops (a rise of [`LIFT_MAX_RISE_M`] or less),
/// by band of rise: up to 0.80 m (the client's step), 0.80-0.95, 0.95-1.05, 1.05-1.11. Lifts tried (the body stood at the
/// face), got up, given up for the jump after [`LIFT_WAIT_S`]; jumps pressed with the body calm and in a fight or a rush;
/// and the faces a body in a fight or a rush did not lift, by reason.
#[cfg(test)]
pub(crate) mod lifts {
    use std::sync::atomic::{AtomicU64, Ordering};

    const BANDS: usize = 4;
    static COUNTS: [[AtomicU64; BANDS]; 6] = [const { [const { AtomicU64::new(0) }; BANDS] }; 6];
    static REFUSED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// Why a body in a fight or a rush did not lift a face of its route.
    #[derive(Clone, Copy, Debug)]
    enum Refused {
        /// The top is shallower than [`super::LIFT_TOP_M`], or was not measured.
        TopShort,
        /// The client lets the body take no sprint (tired, a battery, staggered).
        Blocked,
        /// Less than [`super::LIFT_RUN_UP_M`] of clear run before the face.
        NoRunUp,
    }

    fn band(rise: f32) -> usize {
        if rise <= 0.8 {
            0
        } else if rise <= 0.95 {
            1
        } else if rise <= 1.05 {
            2
        } else {
            3
        }
    }

    fn add(kind: usize, rise: f32) {
        COUNTS[kind][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    fn tried(rise: f32) {
        add(0, rise);
    }

    fn up(rise: f32) {
        add(1, rise);
    }

    /// A lift given up for the jump; `blocked`: the client took no sprint at the face (a shot, an aim), not the time.
    fn failed(rise: f32, blocked: bool) {
        add(2, rise);
        if blocked {
            add(5, rise);
        }
    }

    /// A jump pressed up a face a lift could climb, `urgent`: the body in a fight or a rush.
    pub(crate) fn jumped(rise: f32, urgent: bool) {
        add(if urgent { 4 } else { 3 }, rise);
    }

    fn refused(why: Refused) {
        REFUSED[why as usize].fetch_add(1, Ordering::Relaxed);
    }

    static LEFT: [[AtomicU64; BANDS]; 4] = [const { [const { AtomicU64::new(0) }; BANDS] }; 4];

    /// A lift that reached its face and was left for the jump with no outcome of its own: by what refused it there (top
    /// short, sprint blocked or the walk aims or the bar is spent, no run), or none (the route went on to another leg).
    fn left(rise: f32, why: Option<Refused>) {
        LEFT[why.map_or(3, |w| w as usize)][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    /// Lifts left, by [`left`]'s cause and band.
    pub(crate) fn left_counts() -> [[u64; BANDS]; 4] {
        std::array::from_fn(|k| std::array::from_fn(|b| LEFT[k][b].load(Ordering::Relaxed)))
    }

    /// Tried, up, failed, jumps calm, jumps in a fight or a rush: by band.
    pub(crate) fn counts() -> [[u64; BANDS]; 6] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[k][b].load(Ordering::Relaxed)))
    }

    /// Faces not lifted: top short, sprint blocked, no run.
    pub(crate) fn refusals() -> [u64; 3] {
        std::array::from_fn(|k| REFUSED[k].load(Ordering::Relaxed))
    }
}

/// The sprint jumps of routes by 0.05 m band of rise from [`SPRINT_BAND_FROM_M`]: pressed, got up, given up, for the
/// bench's failed-jump counter.
#[cfg(test)]
pub(crate) mod sprint_jumps {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The bands: 0.95-1.00, 1.00-1.05 (the capped band), 1.05-1.10, 1.10-1.15, 1.15-1.20, 1.20-1.25, 1.25-1.30, 1.30 and over.
    const BANDS: usize = 8;
    static COUNTS: [[AtomicU64; BANDS]; 3] = [const { [const { AtomicU64::new(0) }; BANDS] }; 3];

    fn band(rise: f32) -> usize {
        (((rise - super::SPRINT_BAND_FROM_M) / 0.05).floor().max(0.0) as usize).min(BANDS - 1)
    }

    pub(crate) fn pressed(rise: f32) {
        COUNTS[0][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn up(rise: f32) {
        COUNTS[1][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn gave_up(rise: f32) {
        COUNTS[2][band(rise)].fetch_add(1, Ordering::Relaxed);
    }

    /// Pressed, up and given up, by band.
    pub(crate) fn counts() -> [[u64; BANDS]; 3] {
        std::array::from_fn(|k| std::array::from_fn(|b| COUNTS[k][b].load(Ordering::Relaxed)))
    }
}

#[cfg(test)]
/// [step aim] The walk ticks whose look-ahead was cut to an up-step's top (`Motor::step_cap`).
pub(crate) mod step_aim {
    use std::sync::atomic::{AtomicU64, Ordering};

    static TICKS: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn tick() {
        TICKS.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 1] {
        [TICKS.load(Ordering::Relaxed)]
    }
}

/// The bench's counts of the walk ticks whose look-ahead was cut to a drop's landing ([`Feel::drop_aim`]), and of
/// the ticks of a run that went on past [`DROP_AIM_LONG_TICKS`] (the body stays above the drop it aims off).
#[cfg(test)]
pub(crate) mod drop_aim {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn tick(run: u32) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        if run > super::DROP_AIM_LONG_TICKS {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(crate) fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The bench's counts (all matches of the run): the route jumps got up at
/// the first press and later, those given up ([`JUMP_TRIES`]), the cuts of
/// a look-ahead to a point a line is not clear to, and the fight's side
/// steps asked and refused (`Tactics::clear_step_for`).
/// [fix-lip] The hops the motor kept off the route's drop take-offs (`Motor::hop_key`).
#[cfg(test)]
pub(crate) mod hop_off_drops {
    use std::sync::atomic::{AtomicU64, Ordering};

    static KEPT: AtomicU64 = AtomicU64::new(0);
    static CLIMBED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn kept() {
        KEPT.fetch_add(1, Ordering::Relaxed);
    }

    /// [fix-lip] A hop let through by a drop ahead: the route climbs a hop's rise before its take-off.
    pub(crate) fn climbed() {
        CLIMBED.fetch_add(1, Ordering::Relaxed);
    }

    /// The hops kept off so far.
    fn count() -> u64 {
        KEPT.load(Ordering::Relaxed)
    }

    /// [fix-lip] The hops let through over a rise before a drop so far.
    pub(crate) fn climbed_count() -> u64 {
        CLIMBED.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub(crate) mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 15] = [const { AtomicU64::new(0) }; 15];

    fn add(k: usize) {
        COUNTS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn up(presses: u32) {
        add(usize::from(presses > 1));
    }

    pub(crate) fn gave_up() {
        add(2);
    }

    pub(crate) fn cut() {
        add(3);
    }

    pub(crate) fn side_step(clear: bool) {
        add(if clear { 4 } else { 5 });
    }

    /// The lip guard: a tick's keys changed to ones that stop on the floor, and one with none that does.
    pub(crate) fn lip_guard(changed: bool) {
        add(if changed { 6 } else { 7 });
    }

    /// A walk tick whose look-ahead ended on a point the body does not walk to in a line.
    pub(crate) fn unclear() {
        add(8);
    }

    /// Of those, ticks that steered at a clear route point back of the progress instead.
    pub(crate) fn unclear_back() {
        add(9);
    }

    /// Of those, ticks with no clear route point at all: reported off the route.
    pub(crate) fn unclear_off() {
        add(10);
    }

    /// An ahead cut by a point that is not clear at the line between the legs' ends and is at the floor's height:
    /// the false clear tests of a hump ([`Feel::floor_height_clear`] off).
    pub(crate) fn cut_false() {
        add(11);
    }

    /// Of the unclear look-aheads (rule on), those with a planned jump or drop within reach: steered at, not back.
    pub(crate) fn unclear_link() {
        add(13);
    }

    /// Of the unclear look-aheads (rule on), those with a riser of the route within reach (none within reach planned): steered
    /// at, not back.
    pub(crate) fn unclear_riser() {
        add(14);
    }

    /// Of the unclear look-aheads (rule on), those clear at the floor's heights: steered at, not back.
    fn unclear_floor() {
        add(12);
    }

    static LIP_GAPS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];

    /// The lip guard's gaps ([`Feel::lip_guard_full`]): 0 asked for a glide (no move key, speed), 1 of those a swap or brake, 2 asked
    /// only because of the floors about the reckoned feet, 3 of those a swap or brake, 4 a walk the shifted feet would have fallen from
    /// (held, the plain stop was safe), 5 given up (entered `GaveUp`), 6 watched again after moving or changing keys, 7 ticks
    /// asked for a glide only while given up, 8 walks changed while given up because their own forecast falls (`fall_after_give_up`), 9 such falls let go because they come down
    /// on the route's way.
    pub(crate) fn lip_gap(k: usize) {
        LIP_GAPS[k].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn lip_gaps() -> [u64; 10] {
        std::array::from_fn(|k| LIP_GAPS[k].load(Ordering::Relaxed))
    }

    static OPEN_GUARD: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// The lip guard asked only because of an open side (`kin::Edge::ClientWalksOff`, `WalkGrid::near_open_side`): asked, and of
    /// those a swap or brake.
    fn open_guard(changed: bool) {
        OPEN_GUARD[usize::from(changed)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn open_guards() -> [u64; 2] {
        std::array::from_fn(|k| OPEN_GUARD[k].load(Ordering::Relaxed))
    }

    /// What made the keys the lip guard changed (A269c): the route walked facing its way, the same with the lane's shifted steering
    /// point (`spacing.lane`), the route walked aiming (the eight keys), the reflex's side step, the step apart from a teammate, a walk
    /// by keys with no route, a glide with no move key.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum GuardFrom {
        Route,
        RouteLane,
        RouteAimed,
        SideStep,
        Apart,
        Keys,
        Glide,
    }

    const GUARD_FROMS: usize = 7;
    static GUARD_FROM: [AtomicU64; GUARD_FROMS * 3] = [const { AtomicU64::new(0) }; GUARD_FROMS * 3];

    /// A swap or brake of the lip guard by what made the keys, on `floor` (`drive::GUARD_FLOOR`: 0 a lip's floors, 1 only an open
    /// side's with a deep fall's route cost, 2 only an open side's with none).
    pub(crate) fn guard_from(from: GuardFrom, floor: usize) {
        GUARD_FROM[floor.min(2) * GUARD_FROMS + from as usize].fetch_add(1, Ordering::Relaxed);
    }

    /// [`guard_from`]'s counts, by floor then by [`GuardFrom`].
    pub(crate) fn guard_froms() -> [u64; GUARD_FROMS * 3] {
        std::array::from_fn(|k| GUARD_FROM[k].load(Ordering::Relaxed))
    }

    static SLIDES: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

    /// A refused side step of the reflex's own, asked the other side too: whether that side is clear (the
    /// step could slide to it) or both are refused (the bot stands), standing to aim or weaving a walk,
    /// from a floor in a lip's band or not.
    pub(crate) fn slide_asked(other_clear: bool, weave: bool, in_band: bool) {
        SLIDES[usize::from(!other_clear) * 4 + usize::from(weave) * 2 + usize::from(in_band)]
            .fetch_add(1, Ordering::Relaxed);
    }

    /// The step was taken to the other side (`clear_step_slides_along`).
    pub(crate) fn slid() {
        SLIDES[8].fetch_add(1, Ordering::Relaxed);
    }

    /// (other side clear: still out of the band, still in it, weave out, weave in; both refused: the same
    /// four; slid).
    pub(crate) fn slides() -> [u64; 9] {
        std::array::from_fn(|k| SLIDES[k].load(Ordering::Relaxed))
    }

    static KEYS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    /// One tick of the walk keys: whether the plan goes on from a tick
    /// before, whether the key set changed, and how long the set before
    /// was held.
    pub(crate) fn key(continued: bool, changed: bool, held: u32) {
        KEYS[0].fetch_add(1, Ordering::Relaxed);
        if continued && changed {
            KEYS[1].fetch_add(1, Ordering::Relaxed);
            KEYS[2].fetch_add(1, Ordering::Relaxed);
            if held <= 1 {
                KEYS[3].fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// (walk key ticks, set changes, holds ended, of them one tick long).
    fn keys() -> [u64; 4] {
        std::array::from_fn(|k| KEYS[k].load(Ordering::Relaxed))
    }

    /// (up at the first press, up later, given up, look-ahead cuts, side
    /// steps clear, side steps refused, lip guard changed, lip guard none, look-ahead ended unclear, of them steered back
    /// to a clear point, of them off the route, ahead cuts by a false clear at a hump, unclear look-aheads clear at the floor's
    /// heights, unclear look-aheads at a planned jump or drop, at a riser).
    pub(crate) fn counts() -> [u64; 15] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}
