//! Arms Race's last rung: a body with the battery in its hands wins the match with one strike (`docs/notes/arms-race.md`,
//! `docs/notes/battery-hit.md`), and has nothing else: it does not shoot, sprint or let go of it, and its strike reaches 1.7 m.
//!
//! So it closes on a man it knows of by the ground he does not see:
//!
//! - **Whom** ([`Approach`]): the one it is likeliest to get at in the least time. How likely goes by the seconds of the walk it would
//!   be in his sight, a second behind his back counting a little and one before his eyes in full, and by how old the sensing of him is.
//!   Never by who he is.
//! - **By where**: straight, or first to a floor near him that he does not see ([`corners`]), whichever is worth more.
//! - **Shot from farther than it runs at him** (`rush_m`): out of the shooter's fire, a moment there, and on by another way.
//!
//! The last metres are not the play's: whatever play such a body runs, the drive takes it at an enemy who comes that near and presses
//! the strike (`drive/strike.rs`). Knowing of nobody the play is not offered: the play under it looks for someone. A death costs it a
//! few seconds and no rung, so it does not wait for the sure chance. Should a strike not kill, it strikes on: nothing here takes a
//! strike for a kill.

use super::goals::Headway;
use super::ground::walks_from;
use super::{
    Candidate, Ctx, DETOUR, Family, Has, Intent, Look, Pace, Place, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, goals,
};
use crate::v026g::bots::leaves::CHEST_M;
use crate::v026g::bots::geom::yaw_to;
use crate::v026g::bots::kin::wrap;
use crate::v026g::bots::know::Track;
use crate::v026g::bots::nav_log;
use crate::v026g::bots::switch_take::{CARRIER_SHARE, RUN_MPS};
use crate::v026g::bots::tactics::{REGION_WALK_FACTOR, SpotQuery};
use crate::v026g::bots::view::still_eye;

super::num::numbers! { Strike {
    /// The play is offered while somebody was sensed within this, seconds (0: never offered).
    FRESH_S = 10.0,
    /// An enemy it sees within this, metres, is run at and struck, whatever it was doing (`drive/strike.rs`; 0: never).
    RUSH_M = 6.0,
    /// How long a body lasts before the eyes of a man with a gun, seconds. GUESS.
    LIVES_S = 1.2,
    /// What a second in his sight counts with his back to it (he hears it, he may turn), and where it does not know how he stands.
    BACK_SHARE = 0.2,
    UNKNOWN_SHARE = 0.6,
    /// What a failed try costs, seconds: the respawn, the battery's take, the way back. GUESS.
    AGAIN_S = 10.0,
    /// Another man is gone for instead only when he is worth this many times more.
    SWITCH_SHARE = 1.3,
    /// Shot from afar it stays out of the shooter's fire this long, seconds: drawn between the two.
    LIE_LOW_MIN_S = 1.0,
    LIE_LOW_MAX_S = 2.5,
    /// Every other body keeps this many seconds of a striker's walk farther from him than his reach (`drive/carrier_keep.rs`). GUESS.
    KEEP_S = 1.0,
}}

/// A floor to come at a man from lies this far from him, metres: past the strike's reach, near enough to run from.
const CORNER_M: (f32, f32) = (2.5, 9.0);
/// The floors sampled for one, and how many of those he does not see are weighed.
const CORNER_SAMPLES: usize = 24;
const CORNERS_ASKED: usize = 5;
/// Out of a shooter's fire: a floor this far off, metres, the first of so many that it can go to.
const COVER_M: (f32, f32) = (1.5, 14.0);
const COVERS_ASKED: usize = 4;
/// Of the men it knows of, the nearest so many are weighed: each asks for sight lines and a walk over the map.
const MEN_WEIGHED: usize = 4;
/// The way to a man is looked over for his sight every so far, at so many points at most.
const LOOK_STEP_M: f32 = 1.5;
const LOOKS_MOST: usize = 10;
/// A man's eyes take in this far to each side of where he faces, radians (the client's view is 90 degrees wide).
const HALF_VIEW: f32 = std::f32::consts::FRAC_PI_4;
/// The way is chosen anew when the man moved this far from where it was made for, metres, and not more often than this, ms.
const MOVED_M: f32 = 3.0;
const CHOOSE_MS: u32 = 1_000;
/// At a corner, and at a man's last known place, within this, metres.
const THERE_M: f32 = 1.5;
/// A man it got nowhere on the way to is not gone for again so long, ms, whatever it senses of him meanwhile.
const ASIDE_MS: u32 = 10_000;
/// A man is missed where he was sensed this long after it at the soonest, ms: a sight takes that to be noticed.
const LOOKED_MS: u32 = 1_000;
/// A hit is answered this long after it, ms (two thinks).
const HIT_FRESH_MS: u32 = 800;

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Objective,
        considerations: Vec::new(),
        numbers: Default::default(),
    }
}

/// This play's row of the table. It fires nothing, so a body with no round left takes it too.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Strike,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    // With a way to nobody it knows of the play under this one runs, not one that ends at its first step.
    let way = |track: &Track| floor_of(cx, track).is_some_and(|at| walk_m(cx, cx.me.feet, at).is_some());
    if cx.view.objective().wins_by_strike(cx.me) && fresh(cx, &Past::new(cx)).into_iter().any(way) {
        out.extend(cx.candidate(PlayKind::Strike, TargetRef::None, None));
    }
}

/// A sensing of an enemy: who, and when he was last sensed (`Track::time`).
type Sensed = (Place, u32);

/// What the bot keeps from one choice to the next.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Past {
    /// Not where they were sensed: each till he is sensed anew.
    missed: Vec<Sensed>,
    /// Not to be got at, each until when ([`ASIDE_MS`]): handed to the bot after the step ([`State::take_set_aside`]), which keeps it over
    /// the play's runs.
    aside: Vec<(Place, u32)>,
    /// Where it got to last. Its own, whichever man and way it is after: he moves, and a way to him is made anew every second. It begins
    /// anew only once a man is set aside for it, and where the bot means to be somewhere else: into the hide, and out of it.
    headway: Headway,
}

impl Past {
    fn new(cx: &Ctx) -> Self {
        Self { missed: Vec::new(), aside: Vec::new(), headway: Headway::new(cx) }
    }
}

/// Why a step after a man ends in another choice.
enum Again {
    /// He is not where he was sensed.
    Missed(Place),
    /// It got nowhere for a while on the way to him.
    Stuck(Place),
    /// Its search found no way to the floor it went to: `Ctx::can_go` leaves that floor out of the next choice.
    Shut,
}

/// What the bot does now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// Whom to go for is chosen at the next step.
    Choose { past: Past },
    /// After `who`, last known `at`, by the floor `corner` while it is not there yet; the way chosen at `chosen`.
    Close { who: Place, at: Vec3, corner: Option<Vec3>, chosen: u32, past: Past },
    /// Out of the fire from `from`, at `at`; once there, until `until`.
    LieLow { at: Vec3, from: Vec3, until: Option<u32>, past: Past },
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    State::Choose { past: Past::new(cx) }
}

/// The enemies it knows of well enough to go for, the [`MEN_WEIGHED`] nearest, nearest first, less those it is through with.
fn fresh<'a>(cx: &'a Ctx, past: &Past) -> Vec<&'a Track> {
    let within_ms = (cx.num(n::FRESH_S) * 1000.0) as u32;
    let aside = |who: Place| {
        past.aside.iter().any(|&(other, until)| other == who && cx.now < until) || cx.set_aside(PlayKind::Strike, TargetRef::Place(who))
    };
    let mut tracks = cx.threats();
    tracks.retain(|t| {
        cx.now < t.time.saturating_add(within_ms) && !past.missed.contains(&(t.who, t.time)) && !aside(t.who) && !gone(cx, t)
    });
    tracks.truncate(MEN_WEIGHED);
    tracks
}

/// Whether he is not where he was sensed last: the bot is near, has that floor in sight, and does not see him.
fn gone(cx: &Ctx, track: &Track) -> bool {
    cx.now >= track.time.saturating_add(LOOKED_MS)
        && cx.me.feet.distance_xz(track.at) <= cx.num(n::RUSH_M)
        && facing(cx, track.who).is_none()
        && cx.tactics.sees(cx.me.eye(), track.at + Vec3::new(0.0, CHEST_M, 0.0))
}

/// Where the drive goes for `track`'s man; none: it cannot go there.
fn floor_of(cx: &Ctx, track: &Track) -> Option<Vec3> {
    goals::drive_goal(&cx.tactics.world.grid, track.at).filter(|&at| cx.can_go(at))
}

/// One way to a man, and what it is worth.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Approach {
    who: Place,
    at: Vec3,
    /// The floor it goes to first; none: straight at him.
    corner: Option<Vec3>,
    /// The chance to get to him, over the time that takes: 1 is his very place, unseen.
    worth: f32,
}

/// The way he faces, while the bot sees him.
fn facing(cx: &Ctx, who: Place) -> Option<f32> {
    cx.memory.seen(who, cx.now, cx.view.clock).and_then(|_| cx.view.place(who)).map(|p| p.yaw)
}

/// What a second under the eyes of the man at `man` counts for a body at `at`, by the way he `faces`.
fn eyes(cx: &Ctx, man: Vec3, faces: Option<f32>, at: Vec3) -> f32 {
    match faces {
        None => cx.num(n::UNKNOWN_SHARE),
        Some(yaw) if wrap(yaw_to(man, at) - yaw).abs() <= HALF_VIEW => 1.0,
        Some(_) => cx.num(n::BACK_SHARE),
    }
}

/// The share of the ground from the bot to `to` that lies under the eyes of the man at `man`, each piece counted by [`eyes`]. The
/// straight line stands for the way: which way it walks is not known yet.
fn seen_share(cx: &Ctx, man: Vec3, faces: Option<f32>, to: Vec3) -> f32 {
    let from = cx.me.feet;
    let looks = ((from.distance_xz(to) / LOOK_STEP_M).ceil() as usize).clamp(1, LOOKS_MOST);
    let (grid, eye) = (&cx.tactics.world.grid, still_eye(man, false));
    let seen: f32 = (0..looks)
        .map(|k| from + (to - from) * ((k as f32 + 0.5) / looks as f32))
        .map(|p| grid.locate(p, 3.0).map_or(p, |node| grid.position(node)))
        .filter(|&p| cx.tactics.sees(eye, p + Vec3::new(0.0, CHEST_M, 0.0)))
        .map(|p| eyes(cx, man, faces, p))
        .sum();
    seen / looks as f32
}

/// The walk from `from` to `to` over the map's regions, metres (one search for each goal, kept: many starts to one goal are one).
/// None: no way.
fn walk_m(cx: &Ctx, from: Vec3, to: Vec3) -> Option<f32> {
    let grid = &cx.tactics.world.grid;
    cx.tactics.walk_estimate(grid.locate(from, 1.5)?, grid.locate(to, 1.5)?)
}

/// The walks from the bot to every region: one search for all the men and corners of a choice.
struct FromHere(Vec<f32>);

impl FromHere {
    fn new(cx: &Ctx) -> Option<Self> {
        let regions = cx.tactics.regions();
        cx.tactics.world.grid.locate(cx.me.feet, 1.5).map(|node| Self(walks_from(regions, regions.of(node))))
    }

    /// The walk to `to`, as [`walk_m`]. None: no way.
    fn walk_m(&self, cx: &Ctx, to: Vec3) -> Option<f32> {
        let walk = self.0[cx.tactics.regions().of(cx.tactics.world.grid.locate(to, 1.5)?) as usize];
        walk.is_finite().then_some(walk * REGION_WALK_FACTOR)
    }
}

/// The seconds a carrier takes from `from` to `to`, `walk_m` by the regions: at the least the straight line's guess.
fn walk_s(from: Vec3, to: Vec3, walk_m: f32) -> f32 {
    walk_m.max(from.distance_xz(to) * DETOUR) / (RUN_MPS * CARRIER_SHARE)
}

/// Floors near the man at `man` that he does not see, nearest him first.
fn corners(cx: &Ctx, man: Vec3, rng: &mut Rng) -> Vec<Vec3> {
    let query = SpotQuery { unseen_by: Some(man), side: cx.bot.map_side, samples: CORNER_SAMPLES, ..SpotQuery::ring(man, CORNER_M.0, CORNER_M.1) };
    cx.tactics.spots(&query, cx.now, CORNERS_ASKED, rng).into_iter().map(|spot| spot.at).collect()
}

/// The best way to `track`'s man, if one leads to him.
fn approach(cx: &Ctx, here: &FromHere, track: &Track, rng: &mut Rng) -> Option<Approach> {
    let at = floor_of(cx, track)?;
    let (me, faces) = (cx.me.feet, facing(cx, track.who));
    let straight_s = walk_s(me, at, here.walk_m(cx, at)?);
    let there = cx.num(n::FRESH_S) / (cx.num(n::FRESH_S) + cx.now.saturating_sub(track.time) as f32 / 1000.0);
    let worth = |seen_s: f32, walk_s: f32| there * (-seen_s / cx.num(n::LIVES_S)).exp() / (1.0 + walk_s / cx.num(n::AGAIN_S));
    let straight = Approach { who: track.who, at, corner: None, worth: worth(seen_share(cx, at, faces, at) * straight_s, straight_s) };
    let round = corners(cx, at, rng).into_iter().filter_map(|corner| {
        // Out of the corner it is under his eyes all the way.
        let there_s = walk_s(me, corner, here.walk_m(cx, corner)?);
        let out_s = walk_s(corner, at, walk_m(cx, corner, at)?);
        let seen_s = seen_share(cx, at, faces, corner) * there_s + eyes(cx, at, faces, corner) * out_s;
        Some(Approach { corner: Some(corner), worth: worth(seen_s, there_s + out_s), ..straight })
    });
    let mut ways: Vec<Approach> = std::iter::once(straight).chain(round).collect();
    ways.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    ways.into_iter().find(|way| way.corner.is_none_or(|corner| cx.can_go(corner)))
}

/// Whom it goes for and how: the man it is `after`, unless another is worth more by [`n::SWITCH_SHARE`].
fn choose(cx: &Ctx, after: Option<Place>, past: &Past, rng: &mut Rng) -> Option<Approach> {
    let here = FromHere::new(cx)?;
    let mut ways: Vec<Approach> = fresh(cx, past).into_iter().filter_map(|track| approach(cx, &here, track, rng)).collect();
    ways.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    let (best, held) = (ways.first().copied()?, ways.iter().find(|way| Some(way.who) == after).copied());
    Some(held.filter(|held| best.worth <= held.worth * cx.num(n::SWITCH_SHARE)).unwrap_or(best))
}

/// Where a shot hit it from a moment ago, if that is farther than it runs at a man.
fn shot_from_afar(cx: &Ctx) -> Option<Vec3> {
    cx.bot
        .hit
        .filter(|hit| cx.now < hit.at.saturating_add(HIT_FRESH_MS) && hit.shooter_at.distance_xz(cx.me.feet) > cx.num(n::RUSH_M))
        .map(|hit| hit.shooter_at)
}

/// The nearest floor out of the fire from `from` that it can go to: one the drive's search refuses would end the play.
fn cover(cx: &Ctx, from: Vec3, rng: &mut Rng) -> Option<Vec3> {
    let query = SpotQuery {
        out_of_fire_of: Some(from),
        cover: cx.tuning.cover.rule().into(),
        side: cx.bot.map_side,
        ..SpotQuery::ring(cx.me.feet, COVER_M.0, COVER_M.1)
    };
    cx.tactics.spots(&query, cx.now, COVERS_ASKED, rng).into_iter().map(|spot| spot.at).find(|&at| cx.can_go(at))
}

/// The walk to `at`, as fast as the battery lets it.
fn go(at: Vec3) -> Step {
    Step::Continue(Intent::to(at, Pace::Run).within(THERE_M * 0.5).into_base().hold_fire())
}

impl State {
    fn past(&mut self) -> &mut Past {
        match self {
            Self::Choose { past } | Self::Close { past, .. } | Self::LieLow { past, .. } => past,
        }
    }

    /// The men it set aside since the last time asked, for the bot to keep (`BotFacts::set_aside`).
    pub(super) fn take_set_aside(&mut self) -> Vec<(PlayKind, TargetRef, u32)> {
        let aside = std::mem::take(&mut self.past().aside);
        aside.into_iter().map(|(who, until)| (PlayKind::Strike, TargetRef::Place(who), until)).collect()
    }

    /// On to the next choice; what it learned of a man is in its past.
    fn choose_again(&mut self, cx: &Ctx, again: Again) {
        let mut past = self.past().clone();
        match again {
            Again::Missed(who) => past.missed.extend(cx.memory.tracks().iter().filter(|t| t.who == who).map(|t| (t.who, t.time))),
            Again::Stuck(who) => {
                past.aside.push((who, cx.now.saturating_add(ASIDE_MS)));
                past.headway = Headway::new(cx);
            }
            Again::Shut => {}
        }
        *self = Self::Choose { past };
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    state.past().missed.retain(|&(who, time)| cx.memory.tracks().iter().any(|t| (t.who, t.time) == (who, time)));
    if !matches!(state, State::LieLow { .. })
        && let Some(from) = shot_from_afar(cx)
        && let Some(at) = cover(cx, from, rng)
    {
        *state = State::LieLow { at, from, until: None, past: Past { headway: Headway::new(cx), ..state.past().clone() } };
    }
    if let State::LieLow { at, from, until, past } = state {
        let there = cx.me.feet.distance_xz(*at) <= THERE_M;
        if there && until.is_none() {
            let draw_s = rng.range(cx.num(n::LIE_LOW_MIN_S), cx.num(n::LIE_LOW_MAX_S));
            *until = Some(cx.now.saturating_add((draw_s * 1000.0) as u32));
        }
        let over = until.map_or_else(|| past.headway.none(cx) || cx.no_way_lately(*at), |until| cx.now >= until);
        if !over {
            return if there { Step::Continue(Intent::stay().looking(Look::At(*from)).hold_fire()) } else { go(*at) };
        }
        *state = State::Choose { past: Past { headway: Headway::new(cx), ..past.clone() } };
    }
    // What ends one choice asks for the next: few of them, each once.
    for _ in 0..3 {
        match close(state, cx, rng) {
            Ok(step) => return step,
            Err(again) => state.choose_again(cx, again),
        }
    }
    Step::Done("nobody to strike at")
}

/// A step after a man. `Err`: another has to be chosen, or another way.
fn close(state: &mut State, cx: &Ctx, rng: &mut Rng) -> Result<Step, Again> {
    let after = match state {
        State::Close { who, .. } => Some(*who),
        State::Choose { .. } | State::LieLow { .. } => None,
    };
    let known = after.and_then(|who| cx.memory.tracks().iter().find(|t| t.who == who));
    if let Some(track) = known.filter(|track| gone(cx, track)) {
        return Err(Again::Missed(track.who));
    }
    // In the air no walk is reckoned from it: it goes on as it was.
    let in_air = cx.tactics.world.grid.locate(cx.me.feet, 1.5).is_none();
    let keeps = matches!((&*state, known), (State::Close { at, chosen, .. }, Some(track))
        if in_air || track.at.distance_xz(*at) <= MOVED_M || cx.now < chosen.saturating_add(CHOOSE_MS));
    if !keeps {
        let Some(way) = choose(cx, after, state.past(), rng) else {
            return Ok(Step::Done("nobody to strike at"));
        };
        set_out_line(cx, &way);
        *state = State::Close { who: way.who, at: way.at, corner: way.corner, chosen: cx.now, past: state.past().clone() };
    }
    let State::Close { who, at, corner, past, .. } = state else {
        return Ok(Step::Done("nobody to strike at"));
    };
    if corner.is_some_and(|corner| cx.me.feet.distance_xz(corner) <= THERE_M) {
        *corner = None;
    }
    let goal = corner.unwrap_or(*at);
    let there = corner.is_none() && cx.me.feet.distance_xz(*at) <= THERE_M;
    if there && facing(cx, *who).is_none() {
        return Err(Again::Missed(*who));
    }
    if cx.no_way_lately(goal) {
        return Err(Again::Shut);
    }
    if past.headway.none(cx) {
        return Err(Again::Stuck(*who));
    }
    Ok(go(goal))
}

/// The log's line for a man set out for (a nav line: the bench's decision hash leaves it out).
fn set_out_line(cx: &Ctx, way: &Approach) {
    let by = way.corner.map_or("straight".to_owned(), |corner| format!("by {}", nav_log::at(corner)));
    cx.lines.push(
        nav_log::Kind::Strike,
        None,
        format!("{}strike: goes for player {} at {}, {by}, worth {:.2}", nav_log::PREFIX, way.who, nav_log::at(way.at), way.worth),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::body::tests::wall_x;
    use crate::v026g::bots::concede::Hit;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::side::Side;
    use crate::v026g::bots::tactics::tests::{field_with_solids, solo_points};
    use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};

    /// Every place alone, and the bot (place 0) at `feet` with the battery in its hands.
    fn last_rung(feet: Vec3) -> Scenario {
        let mut s = Scenario::field(Mode::Lone(LoneMode::ArmsRace));
        s.bot(0, 0, feet).carried = Carried::Battery(0);
        s
    }

    /// An enemy it sees at `feet`, who looks at `at`.
    fn man(s: &mut Scenario, place: Place, feet: Vec3, at: Vec3) {
        s.enemy(place, 1, feet, Some(Source::Seen));
        s.view.places[place].yaw = yaw_to(feet, at);
    }

    fn chosen(s: &Scenario, after: Option<Place>) -> Option<Approach> {
        let cx = s.cx(0);
        choose(&cx, after, &Past::new(&cx), &mut Rng::new(3))
    }

    #[test]
    fn it_is_offered_on_the_last_rung_while_an_enemy_was_sensed_lately() {
        let offered = |s: &Scenario| {
            let mut out = Vec::new();
            candidates(&s.cx(0), &mut out);
            !out.is_empty()
        };
        let (me, him) = (Vec3::new(20.0, 0.0, 30.0), Vec3::new(30.0, 0.0, 30.0));
        let mut s = last_rung(me);
        assert!(!offered(&s), "it knows of nobody");
        man(&mut s, 1, him, me);
        assert!(offered(&s));
        s.view.places[0].carried = Carried::Nothing;
        assert!(!offered(&s), "a gun's rung");
        s.view.places[0].carried = Carried::Battery(0);
        (s.view.mode, s.view.places[0].side) = (Mode::Teams(TeamMode::Batteries), Side::FIRST);
        assert!(!offered(&s), "a team's carrier brings its battery home");
        (s.view.mode, s.view.places[0].side) = (Mode::Lone(LoneMode::ArmsRace), Side::Lone(0));
        s.number(n::FRESH_S, 0.0);
        assert!(!offered(&s), "off");
        s.number(n::FRESH_S, 10.0);
        s.view.clock += 10_000;
        assert!(!offered(&s), "sensed too long ago");
        // Near, with his floor in sight, and he is not there.
        s.view.clock -= 7_000;
        assert!(offered(&s));
        s.view.places[0].feet = Vec3::new(26.0, 0.0, 30.0);
        assert!(!offered(&s), "gone");
        s.view.places[0].feet = me;
        s.no_way_to = vec![(him, s.view.clock + 60_000)];
        assert!(!offered(&s), "no way to him");
    }

    /// The plays a player alone is always offered (Prowl, Roam) rank under it: which of them the table names first decides nothing.
    #[test]
    fn it_ranks_over_every_other_play_of_a_player_alone() {
        let mut s = last_rung(Vec3::new(20.0, 0.0, 30.0));
        man(&mut s, 1, Vec3::new(30.0, 0.0, 30.0), Vec3::ZERO);
        let mut out = Vec::new();
        super::super::candidates(&s.cx(0), &mut out);
        let (strike, others): (Vec<_>, Vec<_>) = out.iter().partition(|c| c.kind == PlayKind::Strike);
        assert_eq!(strike.len(), 1);
        assert!(others.iter().any(|c| c.kind == PlayKind::Prowl), "{others:?}");
        assert!(others.iter().all(|c| c.rank < strike[0].rank), "{others:?}");
        // Its last gun is empty: it needs no round to look for someone.
        s.dry = true;
        out.clear();
        super::super::candidates(&s.cx(0), &mut out);
        assert!(out.iter().any(|c| c.kind == PlayKind::Prowl), "{out:?}");
    }

    /// It gets nowhere on the way to a man: he is not gone for again for a while, though it senses him anew, and the bot keeps that over
    /// the play's runs.
    #[test]
    fn a_man_it_gets_nowhere_on_the_way_to_is_set_aside_for_a_while() {
        let (mut s, him) = (last_rung(Vec3::new(20.0, 0.0, 30.0)), Vec3::new(30.0, 0.0, 30.0));
        man(&mut s, 1, him, Vec3::new(60.0, 0.0, 30.0));
        let mut rng = Rng::new(3);
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        // He moves about: the way to him is made anew, and the bot stands.
        for (later_ms, x) in [(0, 30.0), (5_000, 34.0), (5_000, 30.0)] {
            s.view.clock += later_ms;
            man(&mut s, 1, Vec3::new(x, 0.0, 30.0), Vec3::new(60.0, 0.0, 30.0));
            assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Continue(_)), "his place {x}");
        }
        s.view.clock += 500;
        man(&mut s, 1, him, Vec3::new(60.0, 0.0, 30.0));
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done(_)));
        let aside = state.take_set_aside();
        assert_eq!(aside, [(PlayKind::Strike, TargetRef::Place(1), s.view.clock + ASIDE_MS)]);
        assert!(state.take_set_aside().is_empty(), "handed over once");
        let offered = |aside: &[(PlayKind, TargetRef, u32)]| {
            let (mut cx, mut out) = (s.cx(0), Vec::new());
            cx.bot.set_aside = aside;
            candidates(&cx, &mut out);
            !out.is_empty()
        };
        assert!(!offered(&aside));
        assert!(offered(&[(PlayKind::Strike, TargetRef::Place(1), s.view.clock)]), "over");
        assert!(offered(&[(PlayKind::Strike, TargetRef::Place(2), s.view.clock + ASIDE_MS)]), "another man");
    }

    /// Two men, the nearer facing it over open ground: the farther one, who looks away, is the likelier.
    #[test]
    fn a_man_who_looks_away_is_worth_more_than_a_nearer_one_who_looks_at_it() {
        let me = Vec3::new(20.0, 0.0, 30.0);
        let mut s = last_rung(me);
        man(&mut s, 1, Vec3::new(27.0, 0.0, 30.0), me);
        man(&mut s, 2, Vec3::new(30.0, 0.0, 34.0), Vec3::new(60.0, 0.0, 34.0));
        assert_eq!(chosen(&s, None).map(|way| way.who), Some(2));
        // Who he is, how many he killed or died: no part of it.
        let him = &mut s.view.places[2];
        (him.kills, him.deaths, him.bot) = (30, 1, true);
        assert_eq!(chosen(&s, None).map(|way| way.who), Some(2));
        s.view.places[2].yaw = yaw_to(Vec3::new(30.0, 0.0, 34.0), me);
        assert_eq!(chosen(&s, None).map(|way| way.who), Some(1), "both look at it: the nearer");
    }

    /// He looks at it over the open and a wall by him hides the ground behind it: round by that wall.
    #[test]
    fn it_comes_at_a_man_who_faces_it_by_ground_he_does_not_see() {
        let mut s = last_rung(Vec3::new(30.0, 0.0, 12.0));
        s.play_on(field_with_solids(&wall_x(18.0, 10.0, 17.5), solo_points));
        let him = Vec3::new(15.0, 0.0, 20.0);
        man(&mut s, 1, him, Vec3::new(30.0, 0.0, 12.0));
        let corner = chosen(&s, None).and_then(|way| way.corner).expect("round by the wall");
        assert!(!s.tactics.sees(still_eye(him, false), corner + Vec3::new(0.0, CHEST_M, 0.0)), "{corner:?}");
        assert!(corner.x > 18.0 && corner.distance_xz(him) <= CORNER_M.1 + 0.5, "{corner:?}");
    }

    #[test]
    fn it_keeps_to_its_man_unless_another_is_worth_much_more() {
        let me = Vec3::new(20.0, 0.0, 30.0);
        let mut s = last_rung(me);
        man(&mut s, 1, Vec3::new(30.4, 0.0, 30.0), me);
        man(&mut s, 2, Vec3::new(10.0, 0.0, 30.0), me);
        assert_eq!(chosen(&s, None).map(|way| way.who), Some(2), "the nearer");
        assert_eq!(chosen(&s, Some(1)).map(|way| way.who), Some(1), "not for half a metre");
        s.view.places[2].yaw = yaw_to(Vec3::new(10.0, 0.0, 30.0), Vec3::ZERO);
        assert_eq!(chosen(&s, Some(1)).map(|way| way.who), Some(2), "he turned his back");
    }

    /// A corner no way leads to is another choice, not ten seconds more at the same place.
    #[test]
    fn a_shut_corner_does_not_begin_the_clock_anew() {
        let (me, him) = (Vec3::new(30.0, 0.0, 12.0), Vec3::new(15.0, 0.0, 20.0));
        let mut s = last_rung(me);
        s.play_on(field_with_solids(&wall_x(18.0, 10.0, 17.5), solo_points));
        man(&mut s, 1, him, me);
        let mut rng = Rng::new(3);
        let mut state = start(TargetRef::None, &s.cx(0), &mut rng);
        let Step::Continue(Intent { go: super::super::Go::To { at: corner, .. }, .. }) = step(&mut state, TargetRef::None, &s.cx(0), &mut rng)
        else {
            panic!("{state:?}");
        };
        assert!(corner.distance_xz(him) > 2.0, "round by the wall: {corner:?}");
        s.view.clock += 6_000;
        man(&mut s, 1, him, me);
        s.no_way_to = vec![(corner, s.view.clock + 60_000)];
        assert!(matches!(
            step(&mut state, TargetRef::None, &s.cx(0), &mut rng),
            Step::Continue(Intent { go: super::super::Go::To { at, .. }, .. }) if at != corner
        ));
        s.view.clock += 4_500;
        man(&mut s, 1, him, me);
        assert!(matches!(step(&mut state, TargetRef::None, &s.cx(0), &mut rng), Step::Done(_)), "10.5 s at one place: {state:?}");
        assert_eq!(state.take_set_aside().len(), 1);
    }

    /// The man is gone from where he was seen: it goes there until it has the place in sight, and is through with him.
    #[test]
    fn it_is_done_when_the_man_is_not_where_he_was() {
        let mut s = last_rung(Vec3::new(20.0, 0.0, 30.0));
        let him = Vec3::new(28.0, 0.0, 30.0);
        man(&mut s, 1, him, Vec3::new(60.0, 0.0, 30.0));
        let steps = s.run(0, PlayKind::Strike, TargetRef::None, 40, 250, 3.5);
        assert!(matches!(steps.last(), Some(Step::Done(_))), "{:?}", steps.last());
        assert!(steps.len() > 3 && s.view.places[0].feet.distance_xz(him) <= 6.0, "{} steps, {:?}", steps.len(), s.view.places[0].feet);
        // No way to him: not gone for at all.
        let mut s = last_rung(Vec3::new(20.0, 0.0, 30.0));
        man(&mut s, 1, him, Vec3::new(60.0, 0.0, 30.0));
        s.no_way_to = vec![(him, s.view.clock + 60_000)];
        assert!(matches!(s.run(0, PlayKind::Strike, TargetRef::None, 1, 250, 3.5)[..], [Step::Done(_)]));
    }

    /// Hit from where it cannot get at the shooter: out of his fire, a moment there, then on after its man.
    #[test]
    fn shot_from_afar_it_goes_out_of_the_fire_and_then_on() {
        let (me, shooter) = (Vec3::new(44.0, 0.0, 30.0), Vec3::new(20.0, 0.0, 28.0));
        let him = Vec3::new(56.0, 0.0, 30.0);
        let mut s = last_rung(me);
        man(&mut s, 1, him, Vec3::new(79.0, 0.0, 30.0));
        s.hit = Some(Hit { shooter_at: shooter, from: shooter, at: s.view.clock });
        let steps = s.run(0, PlayKind::Strike, TargetRef::None, 60, 250, 3.5);
        let [Step::Continue(Intent { go: super::super::Go::To { at: hide, .. }, .. }), ..] = steps[..] else {
            panic!("{:?}", steps.first());
        };
        assert!(!s.tactics.sees(still_eye(shooter, false), hide + Vec3::new(0.0, CHEST_M, 0.0)), "{hide:?}");
        let stood = steps.iter().filter(|step| matches!(step, Step::Continue(i) if i.go == super::super::Go::Stay)).count();
        assert!((4..=11).contains(&stood), "1 to 2.5 s there: {stood} steps");
        assert!(s.view.places[0].feet.distance_xz(him) <= 6.0, "and on: {:?}", s.view.places[0].feet);
        // A floor its search found no way to is not the one it hides at.
        let mut s = last_rung(me);
        man(&mut s, 1, him, Vec3::new(79.0, 0.0, 30.0));
        s.hit = Some(Hit { shooter_at: shooter, from: shooter, at: s.view.clock });
        s.no_way_to = vec![(hide, s.view.clock + 60_000)];
        let steps = s.run(0, PlayKind::Strike, TargetRef::None, 1, 250, 3.5);
        assert!(
            matches!(steps[0], Step::Continue(Intent { go: super::super::Go::To { at, .. }, .. }) if at.distance_xz(hide) > 1.0),
            "{:?}",
            steps[0]
        );
        // One it can run at is not hidden from.
        let mut s = last_rung(me);
        man(&mut s, 1, him, me);
        let near = me + Vec3::new(4.0, 0.0, 0.0);
        s.hit = Some(Hit { shooter_at: near, from: near, at: s.view.clock });
        assert!(shot_from_afar(&s.cx(0)).is_none());
    }
}
