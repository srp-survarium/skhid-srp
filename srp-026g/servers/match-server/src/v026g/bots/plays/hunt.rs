//! The Team Deathmatch endgame: the enemy's tickets are out, they can no
//! longer respawn, and the match ends when the last of them dies
//! (`rules::tdm_finished`). The bots go after the survivors.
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
//! it ends the match.
//!
//! The other side of it, a team that can no longer respawn, plays it safe:
//! its aggression is held low by the commander (`Bots::commander`).

use super::{
    Candidate, Ctx, Family, Intent, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations, goals,
};
use crate::v026g::bots::know::Track;
use crate::v026g::bots::nav_log;

super::num::numbers! { Hunt {
    /// `near_m`: inside this of the place it hunts it walks (quiet), farther it runs.
    NEAR_M = 25.0,
}}

/// The radius of a search round a place known this well or better, metres: a sight's or a sound's place is a body's
/// few steps off by the time the bot is there.
const SEARCH_MIN_M: f32 = 5.0;
/// The radius of a search at most, metres: a stale track's error grows 0.5 m a think (`Memory::update`); the radar's
/// blur (15 m) and a few steps of the enemy's walk are inside it.
const SEARCH_MAX_M: f32 = 20.0;
/// The look spots' spacing on and between the rings round the known place, metres.
const SPOT_STEP_M: f32 = 7.0;
/// Two look spots whose floors are nearer than this are one, metres.
const SPOT_APART_M: f32 = 3.0;
/// A look spot is reached within this, metres (the old Seek's arrival).
const SPOT_REACH_M: f32 = 2.0;
/// A ring point's floor is looked for this far across, metres (`WalkGrid::locate`).
const SPOT_LOCATE_M: f32 = 2.0;
/// A search goes on to another known enemy only when his place is nearer the bot than the searched place by this, metres
/// (or he was sensed after the searched one and is nearer): a hunter walking the search's rings passes the midpoint
/// between two known places, and the nearer one changes there; going by the nearer alone, the search would go to the
/// other with its first spot and back again at the same midpoint, and neither area would be walked. Over the search's widest ring (20 m), so a
/// place on the far side of a search never takes it over. Another enemy left is hunted once the search is through.
const SWITCH_MARGIN_M: f32 = 10.0;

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

/// Whether the enemies of `cx`'s bot can no longer respawn in a Team
/// Deathmatch.
fn endgame(cx: &Ctx) -> bool {
    cx.view.objective().enemy_spent(cx.view, cx.me.side)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !endgame(cx) || cx.view.enemies_of(cx.me.side).next().is_none() {
        return;
    }
    out.extend(cx.candidate(PlayKind::Hunt, TargetRef::None, None));
}

/// A sensing of an enemy: who, and when it was last sensed (`Track::time`).
type Sensed = (Place, u32);

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To the nearest known enemy's place, but the one `searched` stands for (searched through, nothing newer sensed).
    Seek { searched: Option<Sensed> },
    /// Round a known place `centre` (the enemy `sensed` there), out to `radius_m`: walking `spots` (nearest first),
    /// `spots[next]` the one it goes to.
    Search {
        centre: Vec3,
        radius_m: f32,
        sensed: Sensed,
        spots: Vec<Vec3>,
        next: usize,
    },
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

/// The radius a search round `track`'s place takes: its error, within [`SEARCH_MIN_M`] and [`SEARCH_MAX_M`].
fn search_radius(track: &Track) -> f32 {
    track.error_m.clamp(SEARCH_MIN_M, SEARCH_MAX_M)
}

/// The nearest known enemy but the sensing `searched` (searched through already).
fn hunted<'a>(cx: &'a Ctx, searched: Option<Sensed>) -> Option<&'a Track> {
    cx.threats()
        .into_iter()
        .find(|t| searched != Some((t.who, t.time)))
}

/// The point a look spot near `point` is walked to, if a hunter may go there: the point the drive searches for it
/// ([`goals::drive_goal`]: its floor, off a lip, so a no-way proof of the drive's is at the spot itself and the spot is
/// skipped, [`next_spot`]), walkable, open to it (its zones now; the enemy's spawn area is open, they cannot respawn:
/// `Intent::into_base`), a way may ever lead there with their spawn area open ([`Ctx::way_ever`]) and no search of its own
/// proved none lately ([`Ctx::no_way_lately`]).
fn spot_floor(cx: &Ctx, point: Vec3) -> Option<Vec3> {
    let grid = &cx.tactics.world.grid;
    let at = goals::drive_goal(grid, point)?;
    let node = grid.locate(at, SPOT_LOCATE_M)?;
    (cx.tactics.walkable(node)
        && cx.tactics.allowed(node, cx.now, cx.bot.map_side, true)
        && cx.way_ever(at, true)
        && !cx.no_way_lately(at))
    .then_some(at)
}

/// `points` in the order a walk from `from` takes them: each the nearest to the one before (the greedy tour).
fn nearest_first(from: Vec3, mut points: Vec<Vec3>) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(points.len());
    let mut at = from;
    while !points.is_empty() {
        let k = (0..points.len())
            .min_by(|&a, &b| {
                points[a]
                    .distance_xz(at)
                    .total_cmp(&points[b].distance_xz(at))
            })
            .unwrap_or(0);
        at = points.swap_remove(k);
        out.push(at);
    }
    out
}

/// The look spots of a search round `centre` out to `radius_m`: the centre and rings every [`SPOT_STEP_M`] out to the
/// radius, a spot every [`SPOT_STEP_M`] round each, each on its floor ([`spot_floor`]; none there: left out), one per
/// [`SPOT_APART_M`], in the order a walk from the bot takes them ([`nearest_first`]).
fn search_spots(cx: &Ctx, centre: Vec3, radius_m: f32) -> Vec<Vec3> {
    let rings = (radius_m / SPOT_STEP_M).ceil().max(1.0) as usize;
    let mut points = vec![centre];
    for ring in 1..=rings {
        let r = radius_m * ring as f32 / rings as f32;
        let n = ((std::f32::consts::TAU * r / SPOT_STEP_M).round() as usize).max(3);
        // Each ring turned half a step against the one inside it, so the spots of two rings do not line up.
        let turn = if ring % 2 == 0 { 0.5 } else { 0.0 };
        points.extend((0..n).map(|k| {
            let yaw = (k as f32 + turn) * std::f32::consts::TAU / n as f32;
            Vec3::new(centre.x + r * yaw.cos(), centre.y, centre.z + r * yaw.sin())
        }));
    }
    let mut spots: Vec<Vec3> = Vec::new();
    for at in points.into_iter().filter_map(|p| spot_floor(cx, p)) {
        if spots.iter().all(|s| (*s - at).length() >= SPOT_APART_M) {
            spots.push(at);
        }
    }
    nearest_first(cx.me.feet, spots)
}

/// The enemy side's spawns a hunter who knows nothing walks ([`spot_floor`] each, one per [`SPOT_APART_M`]), in the
/// order a walk from the bot takes them; none with no side (the old stand).
fn sweep_spots(cx: &Ctx) -> Vec<Vec3> {
    let Some(enemy) = cx.bot.map_side.and_then(|side| cx.enemy_side(side)) else {
        return Vec::new();
    };
    let mut spots: Vec<Vec3> = Vec::new();
    for at in cx
        .tactics
        .world
        .map
        .spawns
        .iter()
        .filter(|s| s.team == enemy)
        .filter_map(|s| spot_floor(cx, s.position))
    {
        if spots.iter().all(|s| (*s - at).length() >= SPOT_APART_M) {
            spots.push(at);
        }
    }
    nearest_first(cx.me.feet, spots)
}

/// The next of `spots` from `*next` on that is not reached ([`SPOT_REACH_M`]) and that no search of its own proved no
/// way to lately (skipped: a goal so proved ends the play, `goal_shut`); `*next` moved to it. None: all walked.
fn next_spot(cx: &Ctx, spots: &[Vec3], next: &mut usize) -> Option<Vec3> {
    while let Some(&at) = spots.get(*next) {
        if cx.me.feet.distance_xz(at) > SPOT_REACH_M && !cx.no_way_lately(at) {
            return Some(at);
        }
        *next += 1;
    }
    None
}

/// The log's line for a spot set: `nav: hunt: <what> spot K of N at (..)` (a nav line: the bench's decision hash leaves it
/// out, `nav_log::PREFIX`).
fn spot_line(cx: &Ctx, what: &str, k: usize, n: usize, at: Vec3) {
    cx.lines.push(
        nav_log::Kind::Play,
        None,
        format!(
            "{}hunt: {what} spot {} of {n} at {}",
            nav_log::PREFIX,
            k + 1,
            nav_log::at(at)
        ),
    );
}

/// The walk to a look spot or a known place: quiet within `near_m` (the enemy may be round the next corner), a run farther;
/// the enemy's spawn area open.
fn walk_to(cx: &Ctx, at: Vec3) -> Step {
    let pace = if cx.me.feet.distance_xz(at) < cx.num(n::NEAR_M) {
        Pace::Walk
    } else {
        Pace::Run
    };
    Step::Continue(Intent::to(at, pace).within(SPOT_REACH_M).into_base())
}

/// What a hunt does about a known enemy ([`go_after`]).
enum Plan {
    /// Walk (or run) to his place, where the drive searches it.
    Walk(Vec3),
    /// Search the area his place stands for: the new [`State::Search`].
    Search(State),
    /// No floor to look from round his place: searched as far as it can be.
    Searched(Sensed),
}

/// The hunt after `track`: far from his place, it goes there; inside the area the place stands for ([`search_radius`]),
/// or with no way to the place itself (the radar's blur can put it over a floor no walk gets to), it walks the area's look
/// spots ([`search_spots`]).
fn go_after(cx: &Ctx, track: &Track) -> Plan {
    let radius_m = search_radius(track);
    if let Some(at) = spot_floor(cx, track.at)
        && cx.me.feet.distance_xz(track.at) > radius_m
    {
        return Plan::Walk(at);
    }
    let sensed = (track.who, track.time);
    let spots = search_spots(cx, track.at, radius_m);
    if spots.is_empty() {
        return Plan::Searched(sensed);
    }
    Plan::Search(State::Search {
        centre: track.at,
        radius_m,
        sensed,
        spots,
        next: 0,
    })
}

/// The known enemy that takes over a search round `centre` (`radius_m`) of the enemy `sensed` there, nearest first:
/// - the same enemy sensed again outside the area, or much sharper than it (a sight, a sound: its own area is a ring
///   step smaller);
/// - another enemy whose place is nearer the bot than `centre` by [`SWITCH_MARGIN_M`], or sensed after `sensed` and
///   nearer than `centre`.
///
/// None: the search goes on.
fn takes_over<'a>(cx: &'a Ctx, centre: Vec3, radius_m: f32, sensed: Sensed) -> Option<&'a Track> {
    let to_centre = cx.me.feet.distance_xz(centre);
    cx.threats().into_iter().find(|t| {
        if (t.who, t.time) == sensed {
            return false;
        }
        if t.who == sensed.0 {
            return t.at.distance_xz(centre) > radius_m
                || search_radius(t) + SPOT_STEP_M < radius_m;
        }
        let to_him = cx.me.feet.distance_xz(t.at);
        to_him + SWITCH_MARGIN_M < to_centre || (t.time > sensed.1 && to_him < to_centre)
    })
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
                    Plan::Walk(at) => return walk_to(cx, at),
                    Plan::Searched(sensed) => {
                        // No floor to look from round it: searched as far as it can be; the next step goes on.
                        *state = State::Seek {
                            searched: Some(sensed),
                        };
                        return Step::Continue(Intent::stay());
                    }
                    Plan::Search(search) => {
                        *state = search;
                        fresh = true;
                        continue;
                    }
                }
            }
            State::Search {
                centre,
                radius_m,
                sensed,
                spots,
                next,
            } => {
                // A newer sensing that takes the search over ([`takes_over`]): the hunt goes to it.
                if let Some(track) = takes_over(cx, *centre, *radius_m, *sensed) {
                    match go_after(cx, track) {
                        Plan::Walk(at) => {
                            *state = State::Seek { searched: None };
                            return walk_to(cx, at);
                        }
                        Plan::Searched(sensed) => {
                            *state = State::Seek {
                                searched: Some(sensed),
                            };
                            return Step::Continue(Intent::stay());
                        }
                        Plan::Search(search) => {
                            *state = search;
                            fresh = true;
                            continue;
                        }
                    }
                }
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
                    spot_line(cx, &what, *next, spots.len(), at);
                }
                return walk_to(cx, at);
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
                        "nothing known, sweeping the enemy spawns:",
                        *next,
                        spots.len(),
                        at,
                    );
                }
                return walk_to(cx, at);
            }
        }
    }
    Step::Continue(Intent::stay())
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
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
        assert!(matches!(state, State::Search { .. }), "{state:?}");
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
            matches!(state, State::Search { centre, .. } if centre == radar),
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
            matches!(state, State::Search { centre, radius_m, .. } if centre == sound && radius_m == SEARCH_MIN_M),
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
            if let State::Search {
                centre,
                next,
                ref spots,
                ..
            } = state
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
