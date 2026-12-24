//! The last stand (`ObjectiveMap::last_stand`): the enemies who fall now stay
//! down for good, and the match ends when the last of them dies: Team
//! Deathmatch once their tickets are out (`rules::tdm_finished`), Artifact Hunt
//! in sudden death. The bots go after the survivors.
//!
//! Each step heads for the nearest enemy the bot knows of, however it
//! knows (seen, heard, told, the radar cheat). Inside the area that place
//! stands for (its track's error: the radar's blur, 15 m, `CheatTuning::
//! radar_error_m`; a sight's few metres), or with no way to the place
//! itself, it walks look spots round it, nearest first ([`search_spots`]),
//! each where the drive searches it (`goals::drive_goal`), as a human told
//! "somewhere about there" walks the area: the radar's place is the
//! enemy's blurred, so the enemy is anywhere in it, and a bot standing at
//! its middle saw no one (09df503e: three hunters stood 12.4-12.6 m from
//! the last enemy for 10-20 s; B-6). With nothing known, or the place it knew searched through
//! with nothing newer, it walks the enemy side's spawns, nearest first,
//! until something is known: the radar speaks only to one bot of the team
//! (`think.rs`), so the others knew nothing and stood 51 and 57 s in the
//! same match. The reflex shoots once one is seen and noticed. Rank Alarm:
//! it ends the match. Where bringing the mode's item home ends it too, those
//! who go about the item go first, and the others hunt.
//!
//! The other side of it, a team that can no longer respawn, plays it safe
//! while the enemy's dead still come back: its aggression is held low by
//! the commander (`Bots::commander`).

use super::{
    Candidate, Ctx, Family, Intent, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, considerations,
};
use super::search_area::{Plan, SPOT_APART_M, Search, Sensed, go_after, nearest_first, next_spot, spot_floor, spot_line, takes_over, walk_to};
use crate::v026g::bots::know::Track;
use crate::v026g::bots::nav_log;

super::num::numbers! { Hunt {
    /// `near_m`: inside this of the place it hunts it walks (quiet), farther it runs.
    NEAR_M = 25.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Alarm,
        considerations: vec![considerations::health_above(0.2)],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Hunt,
    family: Family::Push,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    lone: false,
    tuning,
    numbers: NUMBERS,
};

/// Whether the enemies of `cx`'s bot who fall now stay down for good.
fn endgame(cx: &Ctx) -> bool {
    cx.view.objective().last_stand(cx.view, cx.me.side)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !endgame(cx) || cx.view.enemies_of(cx.me.side).next().is_none() {
        return;
    }
    let Some(mut candidate) = cx.candidate(PlayKind::Hunt, TargetRef::None, None) else {
        return;
    };
    if cx.view.objective().home().is_some() {
        candidate.rank = candidate.rank.min(Rank::Fight);
    }
    out.push(candidate);
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To the nearest known enemy's place, but the one `searched` stands for (searched through, nothing newer sensed).
    Seek { searched: Option<Sensed> },
    /// Round a known enemy's place.
    Search(Search),
    /// Nothing known (but `searched`): walking the enemy side's spawns `spots` (nearest first), `spots[next]` the one it
    /// goes to, until something is known.
    Sweep {
        searched: Option<Sensed>,
        spots: Vec<Vec3>,
        next: usize,
    },
}

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::Seek { searched: None }
}

/// The nearest known enemy but the sensing `searched` (searched through already).
fn hunted<'a>(cx: &'a Ctx, searched: Option<Sensed>) -> Option<&'a Track> {
    cx.threats()
        .into_iter()
        .find(|t| searched != Some((t.who, t.time)))
}

/// The enemy side's spawns a hunter who knows nothing walks ([`spot_floor`] each, one per [`SPOT_APART_M`]), in the
/// order a walk from the bot takes them; none with no side (the old stand).
fn sweep_spots(cx: &Ctx) -> Vec<Vec3> {
    let Some(enemy) = cx.bot.map_side.and_then(|side| cx.enemy_side(side)) else {
        return Vec::new();
    };
    let mut spots: Vec<Vec3> = Vec::new();
    for at in cx.tactics.spawns.of_side(Some(enemy)).filter_map(|s| spot_floor(cx, s.position)) {
        if spots.iter().all(|s| (*s - at).length() >= SPOT_APART_M) {
            spots.push(at);
        }
    }
    nearest_first(cx.me.feet, spots)
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if !endgame(cx) || cx.view.enemies_of(cx.me.side).next().is_none() {
        // [PL4] The hunt's length, for the endgame's read (taken: `BotFacts::current`).
        if let Some((PlayKind::Hunt, _, since)) = cx.bot.current {
            cx.lines.push(
                nav_log::Kind::Play,
                None,
                format!(
                    "{}hunt: over after {:.1} s: no one left to hunt",
                    nav_log::PREFIX,
                    f64::from(cx.now.saturating_sub(since)) / 1000.0
                ),
            );
        }
        return Step::Done("no one left to hunt");
    }
    // A state goes on to another at most twice in one step (Search -> Search, Sweep -> Seek -> Sweep); `fresh`: the
    // state it is in began this step (its first spot gets its line).
    let mut fresh = false;
    let near_m = cx.num(n::NEAR_M);
    for _ in 0..3 {
        match state {
            State::Seek { searched } => {
                let searched = *searched;
                let Some(track) = hunted(cx, searched) else {
                    let spots = sweep_spots(cx);
                    if spots.is_empty() {
                        // No enemy side to go to: look about.
                        return Step::Continue(Intent::stay());
                    }
                    *state = State::Sweep {
                        searched,
                        spots,
                        next: 0,
                    };
                    fresh = true;
                    continue;
                };
                match go_after(cx, track) {
                    Plan::Walk(at) => return walk_to(cx, at, near_m),
                    Plan::Searched(sensed) => {
                        // No floor to look from round it: searched as far as it can be; the next step goes on.
                        *state = State::Seek {
                            searched: Some(sensed),
                        };
                        return Step::Continue(Intent::stay());
                    }
                    Plan::Search(search) => {
                        *state = State::Search(search);
                        fresh = true;
                        continue;
                    }
                }
            }
            State::Search(search) => {
                // A newer sensing that takes the search over ([`takes_over`]): the hunt goes to it.
                if let Some(track) = takes_over(cx, search) {
                    match go_after(cx, track) {
                        Plan::Walk(at) => {
                            *state = State::Seek { searched: None };
                            return walk_to(cx, at, near_m);
                        }
                        Plan::Searched(sensed) => {
                            *state = State::Seek {
                                searched: Some(sensed),
                            };
                            return Step::Continue(Intent::stay());
                        }
                        Plan::Search(search) => {
                            *state = State::Search(search);
                            fresh = true;
                            continue;
                        }
                    }
                }
                let Search { centre, radius_m, sensed, spots, next } = search;
                let before = *next;
                let Some(at) = next_spot(cx, spots, next) else {
                    *state = State::Seek {
                        searched: Some(*sensed),
                    };
                    continue;
                };
                if fresh || *next != before {
                    let what = format!(
                        "searching round {} ({:.0} m), player {}'s place:",
                        nav_log::at(*centre),
                        radius_m,
                        sensed.0
                    );
                    spot_line(cx, "hunt", &what, *next, spots.len(), at);
                }
                return walk_to(cx, at, near_m);
            }
            State::Sweep {
                searched,
                spots,
                next,
            } => {
                if hunted(cx, *searched).is_some() {
                    *state = State::Seek {
                        searched: *searched,
                    };
                    continue;
                }
                let before = *next;
                let Some(at) = next_spot(cx, spots, next) else {
                    // Every spawn walked: round them again, nearest first from here.
                    *state = State::Seek {
                        searched: *searched,
                    };
                    continue;
                };
                if fresh || *next != before {
                    spot_line(
                        cx,
                        "hunt",
                        "nothing known, sweeping the enemy spawns:",
                        *next,
                        spots.len(),
                        at,
                    );
                }
                return walk_to(cx, at, near_m);
            }
        }
    }
    Step::Continue(Intent::stay())
}

#[cfg(test)]
mod tests {
    use super::super::search_area::{SEARCH_MIN_M, SPOT_REACH_M};
    use super::super::tests::Scenario;
    use super::super::{Go, Pace, Place, goals};
    use super::*;
    use crate::v026g::bots::know::{CheatKind, Percept, Source};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    #[test]
    fn the_hunt_is_on_only_in_a_deathmatch_whose_enemies_cannot_respawn() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
        s.enemy(1, 1, Vec3::new(60.0, 0.0, 30.0), Some(Source::Heard));
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Hunt));
        s.view.standing.set_can_respawn([true, false]);
        let best = s.candidates(0);
        assert_eq!(best[0].kind, PlayKind::Hunt, "{best:#?}");
        // It heads for the last one it knows of.
        let steps = s.run(0, PlayKind::Hunt, TargetRef::None, 3, 300, 3.5);
        assert!(
            matches!(steps[0], Step::Continue(Intent { go: Go::To { at, .. }, .. }) if at.distance_xz(Vec3::new(60.0, 0.0, 30.0)) < 1.0),
            "{steps:?}"
        );
        // Not in the battery modes.
        let mut b = Scenario::field(Mode::Teams(TeamMode::Batteries));
        b.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
        b.enemy(1, 1, Vec3::new(60.0, 0.0, 30.0), Some(Source::Heard));
        b.view.standing.set_can_respawn([true, false]);
        assert!(b.candidates(0).iter().all(|c| c.kind != PlayKind::Hunt));
    }

    /// Sudden death is the last stand of both sides: each hunts the other's men, but below whoever goes about the artefact, which wins as well.
    /// In Team Deathmatch nothing goes before it.
    #[test]
    fn in_sudden_death_both_sides_hunt_below_the_work_on_the_artefact() {
        use crate::v026g::bots::view::{HuntArtefact, RoundClock, RoundShown};
        let ranks = |s: &Scenario| {
            [0, 1].map(|place| s.candidates(place).into_iter().find(|c| c.kind == PlayKind::Hunt).map(|c| c.rank))
        };
        let field = |mode| {
            let mut s = Scenario::field(Mode::Teams(mode));
            s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
            s.bot(1, 1, Vec3::new(60.0, 0.0, 30.0));
            s
        };
        let mut s = field(TeamMode::ArtefactHunt);
        assert_eq!(ranks(&s), [None; 2], "in a round whose dead come back");
        let clock = RoundClock::SuddenDeath { until: 400_000, alive: [1, 1] };
        s.view.hunt.as_mut().expect("the hunt's field has its picture").round = RoundShown::Play { clock, of: HuntArtefact::Awaited };
        assert_eq!(ranks(&s), [Some(Rank::Fight); 2]);

        let mut s = field(TeamMode::TeamDeathmatch);
        s.view.standing.set_can_respawn([true, false]);
        assert_eq!(ranks(&s), [Some(Rank::Alarm), None]);
    }

    /// The bot's feet after each step of [`Scenario::run`] (it moves the bot straight to each goal at `speed` m/s).
    fn walk(s: &mut Scenario, steps: usize, ms: u32, speed: f32) -> (Vec<Step>, Vec<Vec3>) {
        let mut out = Vec::new();
        let mut feet = Vec::new();
        let mut rng = crate::v026g::bots::rng::Rng::new(11);
        s.current = Some((PlayKind::Hunt, TargetRef::None, s.view.clock));
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        for _ in 0..steps {
            let step = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
            if let Step::Continue(Intent {
                go: Go::To { at, .. },
                ..
            }) = step
            {
                let me = s.view.places[0].feet;
                let (dx, dz) = (at.x - me.x, at.z - me.z);
                let d = dx.hypot(dz);
                let reach = speed * ms as f32 / 1000.0;
                let t = if d <= reach { 1.0 } else { reach / d };
                s.view.places[0].feet = Vec3::new(me.x + dx * t, me.y, me.z + dz * t);
            }
            let done = !matches!(step, Step::Continue(_));
            out.push(step);
            feet.push(s.view.places[0].feet);
            s.view.clock += ms;
            if done {
                break;
            }
        }
        (out, feet)
    }

    /// [PL4] 09df503e (B-6): the last enemy stood still, three hunters stood 12.4-12.6 m from him for 10-20 s, the hunt
    /// standing at the radar's place (blurred 15 m) and looking about. The bot stands at the radar's place 12.2 m from the
    /// hidden enemy, who is not seen: the search walks look spots round it out to the blur and passes him close.
    #[test]
    fn a_search_walks_look_spots_round_the_radars_place_out_to_its_blur_and_passes_the_hidden_enemy()
     {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let (radar, hidden) = (Vec3::new(55.0, 0.0, 18.0), Vec3::new(62.0, 0.0, 8.0));
        s.bot(0, 0, radar);
        s.enemy(1, 1, hidden, None);
        s.view.standing.set_can_respawn([true, false]);
        let now = s.view.clock;
        let percept = Percept {
            who: 1,
            at: radar,
            error_m: 15.0,
            time: now,
            source: Source::Cheat(CheatKind::Radar),
            busy: false,
        };
        s.memory.update(&[percept], now, |_| 200, 3_000, 20_000);
        assert_eq!(s.cx(0).threats()[0].error_m, 15.0);
        let (steps, feet) = walk(&mut s, 400, 300, 3.5);
        // It walks at once (it stood before), quiet, and never stands while spots are left.
        assert!(
            matches!(
                steps[0],
                Step::Continue(Intent {
                    go: Go::To { .. },
                    pace: Pace::Walk,
                    ..
                })
            ),
            "{:?}",
            steps[0]
        );
        let goals: Vec<Vec3> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Continue(Intent {
                    go: Go::To { at, .. },
                    ..
                }) => Some(*at),
                _ => None,
            })
            .collect();
        let spots: Vec<Vec3> = goals
            .iter()
            .copied()
            .filter(|g| g.distance_xz(radar) <= 15.0 + 0.5)
            .collect();
        let distinct = spots
            .iter()
            .enumerate()
            .filter(|&(k, g)| k == 0 || spots[k - 1] != *g)
            .count();
        assert!(distinct >= 10, "{distinct} spots: {spots:?}");
        // Out to the blur, and past the hidden enemy within a few metres.
        assert!(
            spots.iter().any(|g| g.distance_xz(radar) > 12.0),
            "{spots:?}"
        );
        let nearest = feet
            .iter()
            .map(|f| f.distance_xz(hidden))
            .fold(f32::MAX, f32::min);
        assert!(nearest <= 5.0, "nearest {nearest:.1} m");
        // Searched through with nothing newer: on to their spawns, not back to the same place.
        assert!(
            goals.last().is_some_and(|g| g.x > 70.0),
            "{:?}",
            goals.last()
        );
    }

    /// [PL4] 09df503e (B-6): bot 16 hunted with nothing known for 51 s, standing (the radar speaks to one bot of the team).
    /// With nothing known it walks the enemy side's spawns, nearest first, and the hunt's end has a line with its length.
    #[test]
    fn with_nothing_known_it_walks_the_enemy_spawns_and_its_end_says_how_long_it_took() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(50.0, 0.0, 30.0));
        s.enemy(1, 1, Vec3::new(30.0, 0.0, 5.0), None);
        s.view.standing.set_can_respawn([true, false]);
        assert!(s.cx(0).threats().is_empty());
        let (steps, feet) = walk(&mut s, 80, 300, 3.5);
        let Step::Continue(Intent {
            go: Go::To { at, .. },
            ..
        }) = steps[0]
        else {
            panic!("it stood: {:?}", steps[0]);
        };
        // Their spawns are at (75, 10) and (75, 20): the nearer first.
        assert!(at.distance_xz(Vec3::new(75.0, 0.0, 20.0)) < 2.5, "{at:?}");
        for spawn in [Vec3::new(75.0, 0.0, 20.0), Vec3::new(75.0, 0.0, 10.0)] {
            assert!(
                feet.iter()
                    .any(|f| f.distance_xz(spawn) <= SPOT_REACH_M + 0.5),
                "{spawn:?} not walked"
            );
        }
        // The last enemy down: the hunt ends, its line with the time it took.
        s.view.places[1].alive = false;
        let cx = s.cx(0);
        let mut state = State::Seek { searched: None };
        let step = step(
            &mut state,
            TargetRef::None,
            &cx,
            &mut crate::v026g::bots::rng::Rng::new(1),
        );
        assert_eq!(step, Step::Done("no one left to hunt"));
        let lines = cx.lines.take();
        assert!(
            lines
                .iter()
                .any(|(_, _, t, _)| t == "nav: hunt: over after 24.0 s: no one left to hunt"),
            "{lines:?}"
        );
    }

    /// [PL4] A newer sensing of the enemy outside the area searched sends the hunt there; one inside it leaves the search
    /// going.
    #[test]
    fn a_newer_place_outside_the_area_searched_sends_the_hunt_there() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let radar = Vec3::new(55.0, 0.0, 18.0);
        s.bot(0, 0, radar);
        s.enemy(1, 1, Vec3::new(62.0, 0.0, 8.0), None);
        s.view.standing.set_can_respawn([true, false]);
        let now = s.view.clock;
        let ping = |at: Vec3, time: u32| Percept {
            who: 1,
            at,
            error_m: 15.0,
            time,
            source: Source::Cheat(CheatKind::Radar),
            busy: false,
        };
        s.memory
            .update(&[ping(radar, now)], now, |_| 200, 3_000, 20_000);
        let mut rng = crate::v026g::bots::rng::Rng::new(1);
        s.current = Some((PlayKind::Hunt, TargetRef::None, now));
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(matches!(state, State::Search(_)), "{state:?}");
        // Inside: the same search.
        s.view.clock += 5_000;
        let later = s.view.clock;
        s.memory.update(
            &[ping(radar + Vec3::new(6.0, 0.0, 0.0), later)],
            later,
            |_| 200,
            3_000,
            20_000,
        );
        step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(
            matches!(state, State::Search(Search { centre, .. }) if centre == radar),
            "{state:?}"
        );
        // Heard inside it, 4 m off (inside its own 5 m): the search is made again round that place.
        s.view.clock += 1_000;
        let heard = s.view.clock;
        let sound = radar + Vec3::new(0.0, 0.0, -4.0);
        let percept = Percept {
            who: 1,
            at: sound,
            error_m: 1.0,
            time: heard,
            source: Source::Heard,
            busy: false,
        };
        s.memory.update(&[percept], heard, |_| 200, 3_000, 20_000);
        step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
        assert!(
            matches!(state, State::Search(Search { centre, radius_m, .. }) if centre == sound && radius_m == SEARCH_MIN_M),
            "{state:?}"
        );
        // Outside: to it (where the drive searches it).
        s.view.clock += 5_000;
        let last = s.view.clock;
        let far = Vec3::new(20.0, 0.0, 35.0);
        s.memory
            .update(&[ping(far, last)], last, |_| 200, 3_000, 20_000);
        let Step::Continue(intent) = step(&mut state, TargetRef::None, &s.cx(0), &mut rng) else {
            panic!("{state:?}");
        };
        let searched = goals::drive_goal(&s.tactics.world.grid, far);
        assert!(
            matches!(intent.go, Go::To { at, .. } if Some(at) == searched),
            "{intent:?} {state:?}"
        );
    }

    /// [PL4] Two enemies known 25 m apart (two radar places): the search of the first is walked through before the hunt
    /// goes to the second, though its rings pass the midpoint between them (where the nearer of the two changes:
    /// [`SWITCH_MARGIN_M`]).
    #[test]
    fn a_search_is_walked_through_before_another_enemy_nearer_than_its_place_takes_it_over() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        let (a, b) = (Vec3::new(60.0, 0.0, 10.0), Vec3::new(60.0, 0.0, 35.0));
        s.bot(0, 0, a);
        s.enemy(1, 1, a, None);
        s.enemy(2, 1, b, None);
        s.view.standing.set_can_respawn([true, false]);
        let now = s.view.clock;
        let ping = |who: Place, at: Vec3| Percept {
            who,
            at,
            error_m: 15.0,
            time: now,
            source: Source::Cheat(CheatKind::Radar),
            busy: false,
        };
        s.memory
            .update(&[ping(1, a), ping(2, b)], now, |_| 200, 3_000, 20_000);
        let mut rng = crate::v026g::bots::rng::Rng::new(11);
        s.current = Some((PlayKind::Hunt, TargetRef::None, now));
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        // (centre, next, spots) of each step's search.
        let mut searches: Vec<(Vec3, usize, usize)> = Vec::new();
        let mut nearer_b = false;
        for _ in 0..400 {
            let step = step(&mut state, TargetRef::None, &s.cx(0), &mut rng);
            if let State::Search(Search {
                centre,
                next,
                ref spots,
                ..
            }) = state
            {
                searches.push((centre, next, spots.len()));
            }
            if let Step::Continue(Intent {
                go: Go::To { at, .. },
                ..
            }) = step
            {
                let me = s.view.places[0].feet;
                let (dx, dz) = (at.x - me.x, at.z - me.z);
                let d = dx.hypot(dz);
                let t = if d <= 1.05 { 1.0 } else { 1.05 / d };
                s.view.places[0].feet = Vec3::new(me.x + dx * t, me.y, me.z + dz * t);
                let feet = s.view.places[0].feet;
                nearer_b |= searches.last().is_some_and(|l| l.0 == a)
                    && feet.distance_xz(b) < feet.distance_xz(a);
            }
            s.view.clock += 300;
        }
        assert_eq!(searches.first().map(|l| l.0), Some(a), "{searches:?}");
        assert!(nearer_b, "the search of a passed the midpoint toward b");
        // Every change of the searched place comes after the last spot of the search before it.
        for w in searches.windows(2) {
            if w[0].0 != w[1].0 {
                assert_eq!(
                    w[0].1 + 1,
                    w[0].2,
                    "left a search at spot {} of {}: {w:?}",
                    w[0].1 + 1,
                    w[0].2
                );
            }
        }
        assert!(
            searches.iter().any(|l| l.0 == b),
            "b is searched once a is through"
        );
    }
}
