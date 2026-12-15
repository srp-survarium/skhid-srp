//! What the reckoning counts, a module a topic, for the bench's lines and the match-end nav lines: it decides nothing.

use super::kept::{Creep, KeptOff};

/// [A388 (e) gap 18] The worlds whose speed level a carrier's computed level gave (the match-end line).
pub(crate) mod carrier_levels {
    use super::super::super::counters::here;

    pub(crate) fn count() {
        here(|c| c.carrier_levels.add(1));
    }

    /// The count since the last call, and zero again.
    pub(crate) fn take() -> u64 {
        here(|c| c.carrier_levels.take())
    }
}

/// [F42] The reckoned steps of bodies with both legs broken by their [`Creep`] state (the match-end line). Decides nothing.
pub(crate) mod creep_steps {
    use super::super::super::counters::{Count, here, parts};

    parts! {
        on_site: Count,
        run: Count,
        unknown: Count,
        worlds: Count,
        stagger: Count,
        agreed: Count,
        missed_run: Count,
        missed_on_site: Count,
        not_reckoned: Count,
    }

    /// A stagger event the reckoning saw (its value moved, [`super::BodyTrack`]'s `stagger_edge`), any body's.
    pub(crate) fn stagger() {
        here(|c| c.creep_steps.stagger.add(1));
    }

    pub(crate) fn step(state: super::Creep) {
        here(|c| {
            match state {
                super::Creep::OnSite => &c.creep_steps.on_site,
                super::Creep::Run => &c.creep_steps.run,
                // The step the legs break on still moves by the state before (free): counted with the not known.
                super::Creep::Unknown | super::Creep::Free => &c.creep_steps.unknown,
            }
            .add(1);
        });
    }

    /// A world that said the state of a body with both legs broken.
    pub(crate) fn world() {
        here(|c| c.creep_steps.worlds.add(1));
    }

    /// A world's state (`said`, on site or run) against the reckoned state at its tick (`reckoned`, none when the trail has no
    /// tick there): the same; a run the reckoning had on site, an on-site state it had running (each an event it did not see);
    /// or not reckoned (no tick, or the state not known).
    pub(crate) fn said(reckoned: Option<super::Creep>, said: super::Creep) {
        here(|c| {
            match Against::of(reckoned, said) {
                Against::Agreed => &c.creep_steps.agreed,
                Against::MissedRun => &c.creep_steps.missed_run,
                Against::MissedOnSite => &c.creep_steps.missed_on_site,
                Against::NotReckoned => &c.creep_steps.not_reckoned,
            }
            .add(1);
        });
    }

    /// A world's state against the reckoned one at its tick ([`said`]).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Against {
        Agreed,
        /// The world has the run, the reckoning had the body on site.
        MissedRun,
        /// The world has it on site, the reckoning had the run.
        MissedOnSite,
        /// No reckoned tick there, or its state not known (or the legs not broken in the reckoning yet).
        NotReckoned,
    }

    impl Against {
        pub(crate) fn of(reckoned: Option<super::Creep>, said: super::Creep) -> Self {
            use super::Creep::{OnSite, Run};
            match (reckoned, said) {
                (Some(OnSite), OnSite) | (Some(Run), Run) => Self::Agreed,
                (Some(OnSite), Run) => Self::MissedRun,
                (Some(Run), OnSite) => Self::MissedOnSite,
                _ => Self::NotReckoned,
            }
        }
    }

    /// The worlds' states against the reckoned ones ([`said`]) since the last call, and zero again.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Said {
        pub(crate) agreed: u64,
        pub(crate) missed_run: u64,
        pub(crate) missed_on_site: u64,
        pub(crate) not_reckoned: u64,
    }

    /// (on site, run, unknown, worlds, stagger events, the worlds against the reckoning) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64, u64, u64, Said) {
        here(|c| {
            let Parts { on_site, run, unknown, worlds, stagger, agreed, missed_run, missed_on_site, not_reckoned } = &c.creep_steps;
            let said = Said {
                agreed: agreed.take(),
                missed_run: missed_run.take(),
                missed_on_site: missed_on_site.take(),
                not_reckoned: not_reckoned.take(),
            };
            (on_site.take(), run.take(), unknown.take(), worlds.take(), stagger.take(), said)
        })
    }
}

/// [A388 step 2b] The lip guard's stop forecasts that the margin point's walker-ground test alone called off ([`stays_up`]), and
/// [phase 2] the margin points whose grid had no client walker to test ([`KeptOff::NoWalker`]) (the match-end line).
/// Decides nothing itself.
pub(crate) mod margin_walk_offs {
    use super::super::super::counters::{Count, here, parts, take_all};

    /// The places of [`count`], [`no_walker`] and [`refused`] in the match's `margin_walk_offs`.
    const ONLY: usize = 0;
    const NO_WALKER: usize = 1;
    const REFUSED: usize = 2;

    // The client rests at the margin points (the match's `margin_rests`).
    parts! {
        made: Count,
        ns: Count,
        max_ns: Count,
        hits: Count,
        /// [lip client rest] The rests made that ended early, the body held still off the ground (`ClientBody::at_rest_or_wedged`).
        held: Count,
    }

    /// [lip client rest cache] A rest answered from the cache ([`super::client_rest_at`]).
    pub(crate) fn rest_hit() {
        here(|c| c.margin_rests.hits.add(1));
    }

    /// The rests answered from the cache since the last call, and zero again.
    pub(crate) fn take_rest_hits() -> u64 {
        here(|c| c.margin_rests.hits.take())
    }

    /// [lip client rest] One client body put at rest at a margin point ([`super::client_rest_at`]) and its wall time.
    pub(crate) fn rest_made(took: std::time::Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        here(|c| {
            c.margin_rests.made.add(1);
            c.margin_rests.ns.add(ns);
            c.margin_rests.max_ns.raise_to(ns);
        });
    }

    /// (rests made, their µs in all, the longest's µs) since the last call, and zero again.
    pub(crate) fn take_rests() -> (u64, f64, f64) {
        here(|c| (c.margin_rests.made.take(), c.margin_rests.ns.take() as f64 / 1e3, c.margin_rests.max_ns.take() as f64 / 1e3))
    }

    pub(crate) fn rest_held() {
        here(|c| c.margin_rests.held.add(1));
    }

    /// [`rest_held`]'s count since the last call, and zero again.
    pub(crate) fn take_rest_held() -> u64 {
        here(|c| c.margin_rests.held.take())
    }

    /// A forecast called off at its margin; `only`: by the walker-ground test alone.
    pub(crate) fn count(only: bool) {
        if only {
            here(|c| c.margin_walk_offs[ONLY].add(1));
        }
    }

    /// A margin point the walker-ground test could not be made at (no walker).
    pub(crate) fn no_walker() {
        here(|c| c.margin_walk_offs[NO_WALKER].add(1));
    }

    /// [lip client rest] A walk-off the walker-ground test called that the client's body at rest refused ([`super::client_rest_at`]).
    pub(crate) fn refused() {
        here(|c| c.margin_walk_offs[REFUSED].add(1));
    }

    /// (called off by the test alone, not tested for no walker, refused by the client's rest) since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64) {
        here(|c| take_all(&c.margin_walk_offs)).into()
    }
}

/// [lip fixpoint] The steps [`stays_up`] skipped at its body's fixpoint, and TEST ONLY its dual run's answers, the same and
/// not (`SRP_BENCH_LIP_DUAL`).
pub(crate) mod lip_fixpoint {
    #[cfg(test)]
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use super::super::super::counters::{here, take_all};

    #[cfg(test)]
    static SAME: AtomicU64 = AtomicU64::new(0);
    #[cfg(test)]
    static DIFFER: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn ended(skipped: u32) {
        here(|c| {
            c.lip_fixpoint[0].add(1);
            c.lip_fixpoint[1].add(u64::from(skipped));
        });
    }

    #[cfg(test)]
    pub(crate) fn dual(same: bool) {
        if same { &SAME } else { &DIFFER }.fetch_add(1, Relaxed);
    }

    /// (forecasts ended at a fixpoint, steps skipped) since the last take, and zero again.
    pub(crate) fn take() -> (u64, u64) {
        here(|c| take_all(&c.lip_fixpoint)).into()
    }

    /// TEST ONLY: the dual run's (same, differ) since the last take, and zero again.
    #[cfg(test)]
    pub(crate) fn take_dual() -> (u64, u64) {
        (SAME.swap(0, Relaxed), DIFFER.swap(0, Relaxed))
    }
}

/// [A388 step 3] The reckoning's jump presses by what flew them ([`JumpFlight::Controller`]): flown short, flown
/// sprint, kept on the clip for a side or back key; and how the flights ended: on the ground, or falling on. For the match-end
/// line; decision-neutral.
pub(crate) mod flown_jumps {
    use super::super::super::counters::{here, take_all};

    #[derive(Clone, Copy)]
    pub(crate) enum Kind {
        Short,
        Sprint,
        NotForward,
        Landed,
        Falling,
    }

    pub(crate) fn count(kind: Kind) {
        here(|c| c.flown_jumps[kind as usize].add(1));
    }

    /// (short, sprint, not forward, landed, falling) since the last call, and zero again.
    pub(crate) fn take() -> [u64; 5] {
        here(|c| take_all(&c.flown_jumps))
    }

    /// [landing walk] The walk after a flown jump's landing ([`super::advance`]), per whose flight (the reckoning's, the press
    /// forecast's): the landings, and the sums in mm/s of the blend's speed it replaced and of the jump's travel it resumes from.
    pub(crate) fn landing_walk(press: bool, blend_ms: f32, travel_ms: f32) {
        let at = if press { 3 } else { 0 };
        here(|c| {
            c.landing_walk[at].add(1);
            c.landing_walk[at + 1].add((blend_ms * 1000.0).round() as u64);
            c.landing_walk[at + 2].add((travel_ms * 1000.0).round() as u64);
        });
    }

    /// The landing walk's tally since the last call, and zero again: (landings, mean replaced blend speed m/s, mean travel m/s)
    /// for the reckoning, then for the press forecast.
    pub(crate) fn take_landing_walk() -> [(u64, f64, f64); 2] {
        let v = here(|c| take_all(&c.landing_walk));
        let mean = |sum: u64, n: u64| if n == 0 { 0.0 } else { sum as f64 / n as f64 / 1000.0 };
        [(v[0], mean(v[1], v[0]), mean(v[2], v[0])), (v[3], mean(v[4], v[3]), mean(v[5], v[3]))]
    }
}

/// Kept for `route/counters.rs` (`open_walks` tally column, always zero now that `Edge::ClientWalksOff` is removed).
#[cfg(test)]
pub(crate) mod open_walks {
    pub(crate) fn counts() -> Vec<u64> {
        vec![0, 0, 0]
    }
}

/// [A366] The reckoned steps the walker's ground held where the grid had the body fall (the bench's count).
#[cfg(test)]
pub(crate) mod walker_holds {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static HELD: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn held() {
        HELD.fetch_add(1, Relaxed);
    }

    pub(crate) fn count() -> u64 {
        HELD.load(Relaxed)
    }
}

/// [A388] The kept controllers' steps and their time, for the match-end CPU line
/// (`Bots::drift_report`): decision-neutral, read only by the log.
pub(crate) mod kept_clock {
    use super::super::super::counters::{Count, here, parts};

    /// Whose kept controller's step.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Of {
        /// The reckoning's (`BodyTrack`).
        Reckoning,
        /// [A388 step 2b] The lip guard's stop forecast's (`stays_up`).
        Forecast,
        /// [press forecast] The press forecast's (`press_forecast`): its ground chain and its flights.
        Press,
        /// The bench's stand-in body's.
        #[cfg(test)]
        StandIn,
    }

    // Each by [`Of`].
    parts! {
        steps: [Count; 4],
        ns: [Count; 4],
        /// [CPU] The steps' time on the thread's CPU (`cpu_time::thread`), beside their wall time (`ns`): in the bench only (a read is
        /// a system call; the server keeps the wall clock alone).
        #[cfg(test)]
        cpu_ns: [Count; 4],
        /// [CPU] Controllers made anew (`WalkGrid::kept_controller_at`: no kept one at the feet).
        anew: [Count; 4],
    }

    /// [CPU] A step's clocks, started: the wall's, and in the bench the thread's CPU.
    pub(crate) struct Timer {
        wall: std::time::Instant,
        #[cfg(test)]
        cpu: std::time::Duration,
    }

    impl Timer {
        pub(crate) fn start() -> Self {
            Self {
                wall: std::time::Instant::now(),
                #[cfg(test)]
                cpu: super::super::super::cpu_time::thread(),
            }
        }

        /// `of`'s step ended: counted with its wall time (and in the bench its CPU time). Its wall time, ns.
        pub(crate) fn stop(self, of: Of) -> u64 {
            #[cfg(test)]
            {
                let cpu_ns = super::super::super::cpu_time::thread().saturating_sub(self.cpu).as_nanos() as u64;
                here(|c| c.kept_clock.cpu_ns[of as usize].add(cpu_ns));
            }
            let ns = self.wall.elapsed().as_nanos() as u64;
            here(|c| {
                c.kept_clock.steps[of as usize].add(1);
                c.kept_clock.ns[of as usize].add(ns);
            });
            ns
        }
    }

    /// [CPU] `of` made a kept controller anew.
    pub(crate) fn anew(of: Of) {
        here(|c| c.kept_clock.anew[of as usize].add(1));
    }

    /// [A388 (e) gap 16] One of the reckoning's controller steps crouched by both legs broken with the crouch key up.
    pub(crate) fn legs_crouched() {
        here(|c| c.legs_crouched.add(1));
    }

    /// [`legs_crouched`]'s count since the last call, and zero again.
    pub(crate) fn take_legs_crouched() -> u64 {
        here(|c| c.legs_crouched.take())
    }

    /// What one clock counted: its steps, their wall time (and in the bench their thread CPU), ns, and the controllers it made anew.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(crate) struct Counted {
        pub(crate) steps: u64,
        pub(crate) ns: u64,
        #[cfg(test)]
        pub(crate) cpu_ns: u64,
        pub(crate) anew: u64,
    }

    /// `of`'s counts since the last call, and zero again.
    pub(crate) fn take(of: Of) -> Counted {
        let i = of as usize;
        here(|c| Counted {
            steps: c.kept_clock.steps[i].take(),
            ns: c.kept_clock.ns[i].take(),
            #[cfg(test)]
            cpu_ns: c.kept_clock.cpu_ns[i].take(),
            anew: c.kept_clock.anew[i].take(),
        })
    }

    /// [CPU] The thread CPU of the bots' own kept steps so far (the reckoning's, the lip guard forecast's, the press forecast's; not
    /// the stand-in's), not zeroed: the bench's split of a poll (`bench_cpu`).
    #[cfg(test)]
    pub(crate) fn bots_cpu_ns() -> u64 {
        here(|c| [Of::Reckoning, Of::Forecast, Of::Press].iter().map(|&of| c.kept_clock.cpu_ns[of as usize].get()).sum())
    }
}

/// [A388 step 2] The steps whose kept controller left the ground ([`kept_off_ground`], the reckoning's and the bench stand-in's), by
/// what they did: left the floor, kept on it by the walker's ground under the feet (a ramp, a stair), held with no
/// floor under them. For the match-end line (`Bots::drift_report`) and the bench; decision-neutral.
pub(crate) mod kept_edges {
    #[cfg(test)]
    use super::super::super::counters::Count;
    use super::super::super::counters::{here, take_all};

    pub(crate) fn count(off: super::KeptOff) {
        let i = match off {
            super::KeptOff::Left(..) => 0,
            super::KeptOff::WalkerGround => 1,
            super::KeptOff::NoFloor => 2,
            // No kept controller without the walker: not a kept step's.
            super::KeptOff::NoWalker => return,
        };
        here(|c| c.kept_edges[i].add(1));
    }

    /// (left the floor, the walker's ground under the feet, no floor under them) so far.
    #[cfg(test)]
    pub(crate) fn counts() -> (u64, u64, u64) {
        here(|c| c.kept_edges.each_ref().map(Count::get)).into()
    }

    /// [`counts`] since the last call, and zero again.
    pub(crate) fn take() -> (u64, u64, u64) {
        here(|c| take_all(&c.kept_edges)).into()
    }
}

/// The reckoning's steps played by the kept controller, for the bench's CPU line.
#[cfg(test)]
pub(crate) mod client_steps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static COUNT: AtomicU64 = AtomicU64::new(0);
    static GROUND: AtomicU64 = AtomicU64::new(0);
    static MOVED: AtomicU64 = AtomicU64::new(0);
    static KEPT: AtomicU64 = AtomicU64::new(0);
    static KEPT_NS: AtomicU64 = AtomicU64::new(0);

    /// [A364 P9] A kept controller's step and its time, ns.
    pub(crate) fn kept(ns: u64) {
        KEPT.fetch_add(1, Relaxed);
        KEPT_NS.fetch_add(ns, Relaxed);
    }

    /// [A364 P9] Kept steps so far and their time, ns.
    pub(crate) fn kept_all() -> (u64, u64) {
        (KEPT.load(Relaxed), KEPT_NS.load(Relaxed))
    }

    pub(crate) fn count() {
        COUNT.fetch_add(1, Relaxed);
    }

    /// A reckoned ground step with a grid.
    pub(crate) fn ground() {
        GROUND.fetch_add(1, Relaxed);
    }

    /// A client step whose feet end 1 mm+ (flat) from the grid's.
    pub(crate) fn moved() {
        MOVED.fetch_add(1, Relaxed);
    }

    /// How many so far.
    pub(crate) fn total() -> u64 {
        COUNT.load(Relaxed)
    }

    /// (reckoned ground steps, client steps, client steps that moved the feet otherwise).
    pub(crate) fn all() -> (u64, u64, u64) {
        (GROUND.load(Relaxed), COUNT.load(Relaxed), MOVED.load(Relaxed))
    }
}

/// The bench's counts of [`FixFloor::UnderInJump`] (all matches of the run): the worlds whose nearest floor and floor under the
/// feet differ, put on the nearest (no jump of its own in the air) and on the floor under the feet (its jump in the air).
#[cfg(test)]
pub(crate) mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static FIX_FLOORS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(crate) fn fix_floor(jumping: bool) {
        FIX_FLOORS[usize::from(jumping)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn fix_floors() -> [u64; 2] {
        std::array::from_fn(|k| FIX_FLOORS[k].load(Ordering::Relaxed))
    }

    static IN_AIR: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    /// [`super::FixFloor::UnderInAir`] A world with the body in the air out of its own jump: put on the floor under its feet
    /// where that differs from the nearest (`moved`), or on the same floor.
    pub(crate) fn fix_floor_in_air(moved: bool) {
        IN_AIR[usize::from(moved)].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn fix_floors_in_air() -> [u64; 2] {
        std::array::from_fn(|k| IN_AIR[k].load(Ordering::Relaxed))
    }

    static STILL: AtomicU64 = AtomicU64::new(0);

    /// [fix-lip] A world whose standing body was kept at its height ([`super::StillKept`]) instead of put in the air.
    pub(crate) fn fix_floor_still() {
        STILL.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn fix_floors_still() -> u64 {
        STILL.load(Ordering::Relaxed)
    }
}
