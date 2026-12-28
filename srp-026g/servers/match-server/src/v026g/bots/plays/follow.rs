//! A friend who goes with the players ([`Follow`], `Bots::give_duty`): he walks in the steps of the nearest of them, some metres
//! behind, and stands when that player stands. So he comes into nobody's view before the player does, and the cover that the
//! player has found hides him too. While no player stands, or when one has told him to wait, he waits in the nearest cover.
//!
//! Some are to stay out of the front of a fight ([`FightsFrom::BehindThem`]): while enemies search or fight, such a man who is
//! nearer to one of them than the player he follows is goes back to the far side of that player.

use std::collections::VecDeque;

use super::duty::{Duty, Told};
use super::evade::shelter;
use super::lead::Keeps;
use super::left_behind::LeftBehind;
use super::search_area::search_spots;
use super::{Candidate, Ctx, Family, Has, Intent, Look, Pace, PlaceView, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Then, Vec3};
use crate::v026g::bots::drive::STANDS_MPS;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::{MatchView, Place};

/// How far behind them a man keeps with whom he goes, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Follow {
    /// He comes no nearer than this.
    pub(crate) near_m: f32,
    /// He lets nobody who stands be further away than this, and hurries when he is.
    pub(crate) far_m: f32,
    /// Told to wait, he calls out once every player who stands is far past this.
    pub(crate) wait_beyond_m: f32,
    pub(crate) told: Told,
    pub(crate) fights_from: FightsFrom,
}

/// Where a man who goes with the players is while their enemies search or fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FightsFrom {
    /// Wherever going with them has brought him.
    #[default]
    WhereHeIs,
    /// Behind the player he follows, as seen from the enemy.
    BehindThem,
}

impl Default for Follow {
    /// As one whose author says nothing of it.
    fn default() -> Self {
        Self { near_m: 4.0, far_m: 9.0, wait_beyond_m: Keeps::default().wait_beyond_m, told: Told::ToCome, fights_from: FightsFrom::WhereHeIs }
    }
}

super::num::numbers! { Follow {
    /// A step that he remembers of a player lies so far from the one before, metres.
    STEP_M = 1.0,
    /// He goes for a step so far ahead of him on the player's way, metres: nearer, he would halt at each; further, he would cut the corners.
    AHEAD_M = 3.0,
    /// He has come to a step when he is this near it, metres.
    REACHED_M = 1.5,
    /// He stands when he is this near the place where he would be too near, metres.
    HALTS_M = 0.5,
    /// He looks for cover so far round him, metres.
    COVER_M = 15.0,
    /// A place is cover when a wall stands near on this share of the sides of whoever stands there.
    COVER_SHARE = 0.5,
    /// Who is told to wait goes no further for cover, metres.
    WAITS_WITHIN_M = 10.0,
    /// Who is to stay behind the players is this much further from an enemy than the player he follows, metres.
    BEHIND_M = 1.0,
}}

/// Two places are of one floor when neither lies this much over the other, metres: more than a man jumps, less than a storey.
const ONE_FLOOR_M: f32 = 1.5;

/// So many steps of a player are remembered: he walks no further ahead of a man who can follow.
const MOST_STEPS: usize = 100;

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Follow,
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
    if given(cx).is_some() {
        out.extend(cx.candidate(PlayKind::Follow, TargetRef::None, None));
    }
}

fn given(cx: &Ctx) -> Option<Follow> {
    Duty::now(cx).and_then(Duty::follow)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Follows(Trail),
    /// No player stands, or one has told him to wait. He waits at this place.
    Waits { at: Vec3, left: LeftBehind },
}

impl State {
    fn waits_at(at: Vec3) -> Self {
        Self::Waits { at, left: LeftBehind::default() }
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    match leader(None, 0.0, cx) {
        Some(leader) => State::Follows(Trail::of(leader)),
        None => State::waits_at(cover(cx)),
    }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(follow) = given(cx) else {
        return Step::Done("he goes with nobody any more");
    };
    let whom = match state {
        State::Follows(trail) => Some(trail.whom),
        State::Waits { .. } => None,
    };
    if follow.told == Told::ToWait {
        if let State::Follows(_) = state {
            *state = State::waits_at(cover_within(cx.num(n::WAITS_WITHIN_M), cx).unwrap_or(cx.me.feet));
        }
        if let State::Waits { at, left } = state {
            return Step::Continue(waits(*at, cx).saying(left.says(follow.wait_beyond_m, cx)));
        }
    }
    let leads = leader(whom, follow.far_m, cx);
    if let Some((leader, place)) = leads.and_then(|leader| Some((leader, back_behind(follow, leader, cx)?))) {
        *state = State::Follows(Trail::of(leader));
        let intent = Intent::to(place, Pace::Cruise);
        return Step::Continue(if leader.crouched() { intent.crouched() } else { intent });
    }
    Step::Continue(match (leads, &mut *state) {
        (Some(leader), State::Follows(trail)) if trail.whom == leader.place => trail.goes_on(leader, follow, cx),
        (Some(leader), _) => {
            let mut trail = Trail::of(leader);
            let intent = trail.goes_on(leader, follow, cx);
            *state = State::Follows(trail);
            intent
        }
        (None, State::Waits { at, .. }) => waits(*at, cx),
        (None, State::Follows(_)) => {
            let place = cover(cx);
            *state = State::waits_at(place);
            waits(place, cx)
        }
    })
}

/// The players who stand and whom his side does not fight.
pub(super) fn who_stand<'a>(cx: &Ctx<'a>) -> impl Iterator<Item = &'a PlaceView> {
    players_who_stand(cx.view, cx.me.side)
}

/// The same for a man of this side.
pub(in super::super) fn players_who_stand(view: &MatchView, side: Side) -> impl Iterator<Item = &PlaceView> {
    view.places.iter().filter(move |place| !place.bot && place.present && place.alive && !view.is_foe(side, place))
}

/// The player whom he follows: the nearest of those who stand. He stays with the one he has until another is nearer by `margin_m`.
fn leader<'a>(whom: Option<Place>, margin_m: f32, cx: &Ctx<'a>) -> Option<&'a PlaceView> {
    let away = |player: &PlaceView| distance(player.feet, cx.me.feet);
    let nearest = who_stand(cx).min_by(|one, other| away(one).total_cmp(&away(other)))?;
    let his = who_stand(cx).find(|player| Some(player.place) == whom);
    his.filter(|his| away(his) <= away(nearest) + margin_m).or(Some(nearest))
}

/// In all three dimensions: on a stair a man comes back over the place that he left.
pub(super) fn distance(from: Vec3, to: Vec3) -> f32 {
    (to - from).length()
}

/// The steps of a player that a man behind him has not come to yet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trail {
    whom: Place,
    /// The oldest first.
    steps: VecDeque<Vec3>,
    /// Whether he walks. Else he stands.
    walks: bool,
}

impl Trail {
    fn of(leader: &PlaceView) -> Self {
        Self { whom: leader.place, steps: [leader.feet].into(), walks: false }
    }

    fn goes_on(&mut self, leader: &PlaceView, follow: Follow, cx: &Ctx) -> Intent {
        self.remembers(leader.feet, cx);
        let left_m = self.left_m(leader, cx);
        // Behind one who walks he sets off early, and then he need not hurry.
        let lets_go_m = if leader.speed() > STANDS_MPS { (follow.near_m + follow.far_m) / 2.0 } else { follow.far_m };
        let halts_m = follow.near_m + cx.num(n::HALTS_M);
        self.walks = left_m > if self.walks { halts_m } else { lets_go_m };
        let intent = if self.walks {
            let pace = if leader.crouched() {
                Pace::Sneak
            } else if left_m > follow.far_m {
                Pace::Cruise
            } else {
                at_their_pace(Then::GoesOn, cx)
            };
            self.along(leader, left_m, follow.near_m, pace, cx).of_a_way(left_m - follow.near_m)
        } else if !cx.bot.hunters.is_empty() {
            if let Some(spot) = cover_within(follow.near_m, cx) {
                if spot.distance_xz(cx.me.feet) > cx.num(n::REACHED_M) {
                    Intent::to(spot, Pace::Cruise).crouched()
                } else {
                    Intent::stay().looking(Look::Around).crouched()
                }
            } else {
                Intent::stay().looking(Look::Around).crouched()
            }
        } else {
            Intent::stay().looking(Look::Around)
        };
        if leader.crouched() { intent.crouched() } else { intent }
    }

    /// A step more, if the player has made one, and none of those that he has come to himself or that have no way there. Where the
    /// player crosses his own way, what lies between is left out.
    fn remembers(&mut self, feet: Vec3, cx: &Ctx) {
        if self.steps.back().is_none_or(|&last| distance(last, feet) >= cx.num(n::STEP_M)) {
            self.steps.push_back(feet);
        }
        let is_at = |step: &Vec3| step.distance_xz(cx.me.feet) <= cx.num(n::REACHED_M) && (step.y - cx.me.feet.y).abs() < ONE_FLOOR_M;
        if let Some(reached) = self.steps.iter().rposition(is_at) {
            self.steps.drain(..=reached);
        }
        self.steps.retain(|&step| !cx.no_way_lately(step));
        let too_many = self.steps.len().saturating_sub(MOST_STEPS);
        self.steps.drain(..too_many);
    }

    /// How far it is to the player in his steps.
    fn left_m(&self, leader: &PlaceView, cx: &Ctx) -> f32 {
        let (last, to_last_m) = self.way(cx).last().unwrap_or((cx.me.feet, 0.0));
        to_last_m + distance(last, leader.feet)
    }

    /// Each step with how far it is to it.
    fn way(&self, cx: &Ctx) -> impl Iterator<Item = (Vec3, f32)> {
        self.steps.iter().scan((cx.me.feet, 0.0), |(at, gone_m), &step| {
            *gone_m += distance(*at, step);
            *at = step;
            Some((step, *gone_m))
        })
    }

    /// The walk on in the player's steps, up to `near_m` behind him. `left_m`: how far he is.
    fn along(&self, leader: &PlaceView, left_m: f32, near_m: f32, pace: Pace, cx: &Ctx) -> Intent {
        let halts_after_m = left_m - near_m;
        let on_the_way = |&(_, gone_m): &(Vec3, f32)| gone_m <= halts_after_m.min(cx.num(n::AHEAD_M));
        let next = self.way(cx).take_while(on_the_way).last().or_else(|| self.way(cx).next());
        let (at, gone_m) = next.unwrap_or((leader.feet, left_m));
        // The next step may lie past the place where he is to halt.
        Intent::to(at, pace).within((gone_m - halts_after_m).max(1.0))
    }
}

/// The pace of a man who goes as the players do: calm, rifle low, while he is at ease.
pub(super) fn at_their_pace(then: Then, cx: &Ctx) -> Pace {
    if cx.bot.at_ease { Pace::Calm(then) } else { Pace::Walk }
}

/// Where he goes back to who is to stay behind the players, and is not: a place `near_m` beyond the player he follows, as
/// seen from the enemy nearest to him, in cover if some near there keeps him behind that player.
fn back_behind(follow: Follow, leader: &PlaceView, cx: &Ctx) -> Option<Vec3> {
    if follow.fights_from == FightsFrom::WhereHeIs {
        return None;
    }
    let away = |enemy: &Vec3| distance(*enemy, cx.me.feet);
    let enemy = cx.bot.hunters.iter().copied().min_by(|one, other| away(one).total_cmp(&away(other)))?;
    let is_behind = |place: Vec3| distance(enemy, place) >= distance(enemy, leader.feet) + cx.num(n::BEHIND_M);
    if is_behind(cx.me.feet) {
        return None;
    }
    let (dx, dz) = (leader.feet.x - enemy.x, leader.feet.z - enemy.z);
    let length = dx.hypot(dz).max(f32::EPSILON);
    let beyond = leader.feet + Vec3::new(dx / length, 0.0, dz / length) * follow.near_m;
    let spots = sheltered(beyond, follow.near_m, cx).into_iter().filter(|&(spot, _)| is_behind(spot));
    let spots: Vec<(Vec3, f32)> = spots.collect();
    let there = nearest_cover(&spots, beyond, cx).or_else(|| cx.can_go(beyond).then_some(beyond));
    Some(there.unwrap_or(leader.feet))
}

/// The nearest place that is cover, or the best sheltered one if none is.
fn cover(cx: &Ctx) -> Vec3 {
    let spots = sheltered(cx.me.feet, cx.num(n::COVER_M), cx);
    let away = |spot: Vec3| spot.distance_xz(cx.me.feet);
    let best = || spots.iter().max_by(|(one, a), (other, b)| a.total_cmp(b).then(away(*other).total_cmp(&away(*one))));
    nearest_cover(&spots, cx.me.feet, cx).or_else(|| best().map(|&(spot, _)| spot)).unwrap_or(cx.me.feet)
}

/// The nearest place that is cover, no further from him than this.
pub(super) fn cover_within(metres: f32, cx: &Ctx) -> Option<Vec3> {
    nearest_cover(&sheltered(cx.me.feet, metres, cx), cx.me.feet, cx)
}

/// The places about `centre` to which he can go, each with how shut in he is there.
fn sheltered(centre: Vec3, metres: f32, cx: &Ctx) -> Vec<(Vec3, f32)> {
    let spots = search_spots(cx, centre, metres).into_iter().filter(|&spot| cx.can_go(spot));
    spots.map(|spot| (spot, shelter(cx, spot))).collect()
}

/// The one of them that is cover and nearest to `to`.
fn nearest_cover(spots: &[(Vec3, f32)], to: Vec3, cx: &Ctx) -> Option<Vec3> {
    let covers = spots.iter().filter(|(_, share)| *share >= cx.num(n::COVER_SHARE)).map(|&(spot, _)| spot);
    covers.min_by(|one, other| one.distance_xz(to).total_cmp(&other.distance_xz(to)))
}

/// He goes to this place, and crouches there and looks after the players.
pub(super) fn waits(place: Vec3, cx: &Ctx) -> Intent {
    if cx.me.feet.distance_xz(place) > cx.num(n::REACHED_M) {
        return Intent::to(place, Pace::Cruise);
    }
    let nearest = who_stand(cx).min_by(|one, other| distance(one.feet, cx.me.feet).total_cmp(&distance(other.feet, cx.me.feet)));
    Intent::stay().looking(nearest.map_or(Look::Around, |player| Look::At(player.feet))).crouched()
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::side::{Relations, Side};
    use crate::v026g::bots::tactics::Tactics;
    use crate::v026g::bots::tactics::tests::field_with_solids;
    use crate::v026g::bots::body::tests::wall_x;
    use crate::v026g::drive::key;
    use mission::words::Bark;

    const FRIEND: Place = 0;
    const PLAYER: Place = 1;
    const OTHER: Place = 2;
    const FOLLOW: Follow = Follow { near_m: 5.0, far_m: 10.0, wait_beyond_m: 25.0, told: Told::ToCome, fights_from: FightsFrom::WhereHeIs };
    const THINK_MS: u32 = 250;
    const WALK_MPS: f32 = 3.0;

    /// Two players, one of them not there yet, and the friend who goes with them.
    struct Squad {
        s: Scenario,
        state: State,
    }

    impl Squad {
        fn of(friend: Vec3, player: Vec3) -> Self {
            let mut s = Scenario::field(Mode::Mission);
            s.bot(FRIEND, 0, friend);
            s.human(PLAYER, 0, player);
            s.human(OTHER, 0, player).alive = false;
            s.duty = Some(Duty::Follow(FOLLOW));
            let state = start(TargetRef::None, &s.cx(FRIEND), &mut Rng::new(3));
            Self { s, state }
        }

        fn feet(&self, place: Place) -> Vec3 {
            self.s.view.places[place].feet
        }

        /// A moment passes. The friend goes in a straight line to wherever he goes.
        fn think(&mut self) -> Intent {
            let step = step(&mut self.state, TargetRef::None, &self.s.cx(FRIEND), &mut Rng::new(3));
            let Step::Continue(intent) = step else { panic!("{step:?}") };
            if let Go::To { at, within_m } = intent.go {
                let speed = match intent.pace {
                    Pace::Sneak => WALK_MPS / 2.0,
                    Pace::Cruise => WALK_MPS * 1.5,
                    _ => WALK_MPS,
                };
                let feet = &mut self.s.view.places[FRIEND].feet;
                let left = feet.distance_xz(at);
                let goes = (speed * THINK_MS as f32 / 1000.0).min(left - within_m).max(0.0);
                *feet = *feet + (at - *feet) * (goes / left.max(f32::EPSILON));
            }
            self.s.view.clock += THINK_MS;
            intent
        }

        /// The player walks to this place, and the friend does what he does meanwhile. Gives where the friend was at each moment.
        fn player_walks(&mut self, to: Vec3, speed: f32) -> Vec<Vec3> {
            let mut were = Vec::new();
            loop {
                let player = &mut self.s.view.places[PLAYER];
                let left = player.feet.distance_xz(to);
                if left < 0.01 {
                    player.velocity = [0.0, 0.0];
                    return were;
                }
                let way = (to - player.feet) * (1.0 / left);
                player.velocity = [way.x * speed, way.z * speed];
                player.feet = player.feet + way * (speed * THINK_MS as f32 / 1000.0).min(left);
                self.think();
                were.push(self.feet(FRIEND));
            }
        }

        fn thinks(&mut self, seconds: u32) -> Vec<Intent> {
            (0..seconds * 1000 / THINK_MS).map(|_| self.think()).collect()
        }

        fn apart(&self) -> f32 {
            self.feet(FRIEND).distance_xz(self.feet(PLAYER))
        }
    }

    fn off_the_line(at: Vec3, from: Vec3, to: Vec3) -> f32 {
        let way = to - from;
        let along = ((at.x - from.x) * way.x + (at.z - from.z) * way.z) / (way.x * way.x + way.z * way.z);
        at.distance_xz(from + way * along.clamp(0.0, 1.0))
    }

    /// Round the end of the field's wall, which hides the last leg from the first.
    #[test]
    fn he_walks_in_the_players_steps_and_stands_behind_him_when_he_stands() {
        let way = [(20.0, 12.0), (34.0, 12.0), (34.0, 30.0), (46.0, 30.0), (46.0, 12.0)].map(|(x, z)| Vec3::new(x, 0.0, z));
        let mut squad = Squad::of(Vec3::new(15.0, 0.0, 12.0), way[0]);
        for &corner in &way[1..] {
            for at in squad.player_walks(corner, WALK_MPS) {
                let first = off_the_line(at, Vec3::new(15.0, 0.0, 12.0), way[1]);
                let off = way.windows(2).map(|leg| off_the_line(at, leg[0], leg[1])).fold(first, f32::min);
                assert!(off < 1.5, "{at:?} is {off} m off his way");
            }
            assert!(squad.apart() <= FOLLOW.far_m + 0.5, "{} m behind", squad.apart());
        }
        squad.thinks(5);
        let halted = squad.feet(FRIEND);
        assert!((FOLLOW.near_m - 0.1..=FOLLOW.far_m).contains(&squad.apart()), "{}", squad.apart());
        assert!(squad.thinks(5).iter().all(|intent| intent.go == Go::Stay));
        assert_eq!(squad.feet(FRIEND), halted);
    }

    #[test]
    fn a_friend_at_ease_keeps_their_pace_calmly_and_knows_how_far_he_has_in_all() {
        let mut squad = Squad::of(Vec3::new(5.0, 0.0, 30.0), Vec3::new(14.0, 0.0, 30.0));
        squad.s.at_ease = true;
        // Behind one who stands he stays until that one is beyond `far_m`: a pace to keep is one who walks.
        squad.s.view.places[PLAYER].velocity = [WALK_MPS, 0.0];
        let intent = squad.thinks(1).remove(0);
        assert_eq!(intent.pace, Pace::Calm(Then::GoesOn));
        assert_eq!(intent.whole_way_m, Some(9.0 - FOLLOW.near_m));
    }

    #[test]
    fn he_hurries_after_one_who_is_far_ahead_and_comes_no_nearer_than_he_may() {
        let mut squad = Squad::of(Vec3::new(5.0, 0.0, 30.0), Vec3::new(35.0, 0.0, 30.0));
        assert_eq!(squad.think().pace, Pace::Cruise);
        squad.thinks(20);
        assert!((squad.apart() - FOLLOW.near_m).abs() < 0.6, "{}", squad.apart());
        assert_eq!(squad.think().go, Go::Stay);
    }

    #[test]
    fn he_crouches_with_the_player_on_the_way_and_where_he_stands() {
        let mut squad = Squad::of(Vec3::new(5.0, 0.0, 30.0), Vec3::new(20.0, 0.0, 30.0));
        squad.s.view.places[PLAYER].keys = key::CROUCH;
        assert_eq!(squad.think().pace, Pace::Sneak);
        let there = *squad.thinks(20).last().expect("he thinks");
        assert!(there.go == Go::Stay && there.crouch, "{there:?}");
        squad.s.view.places[PLAYER].keys = 0;
        assert!(!squad.think().crouch);
    }

    /// There is no cover about: he crouches where he stands.
    #[test]
    fn he_waits_when_he_is_told_to_until_he_is_told_to_come() {
        let mut squad = Squad::of(Vec3::new(10.0, 0.0, 30.0), Vec3::new(18.0, 0.0, 30.0));
        squad.s.duty = Some(Duty::Follow(Follow { told: Told::ToWait, ..FOLLOW }));
        let begins = squad.feet(FRIEND);
        let ahead = Vec3::new(35.0, 0.0, 30.0);
        squad.player_walks(ahead, WALK_MPS);
        let last = squad.think();
        assert!(last.go == Go::Stay && last.crouch && last.look == Look::At(ahead), "{last:?}");
        assert!(squad.feet(FRIEND).distance_xz(begins) < 0.1);
        squad.s.duty = Some(Duty::Follow(FOLLOW));
        squad.thinks(20);
        assert!(squad.apart() <= FOLLOW.far_m, "{}", squad.apart());
    }

    /// Two walls make a passage a few metres from where he is told, the only cover about.
    #[test]
    fn told_to_wait_he_goes_into_the_near_cover_crouches_there_and_does_not_move_again() {
        let mut solids = wall_x(22.0, 28.0, 38.0).to_vec();
        solids.extend(wall_x(26.0, 28.0, 38.0));
        let begins = Vec3::new(30.0, 0.0, 32.0);
        let mut squad = Squad::of(begins, Vec3::new(33.0, 0.0, 32.0));
        squad.s.tactics = Tactics::new(field_with_solids(&solids, |_| {}), 1.0);
        squad.s.duty = Some(Duty::Follow(Follow { told: Told::ToWait, ..FOLLOW }));
        let Go::To { at, .. } = squad.think().go else { panic!("he does not go for cover") };
        let near_enough = {
            let cx = squad.s.cx(FRIEND);
            assert!(shelter(&cx, at) >= cx.num(n::COVER_SHARE), "{at:?} is no cover");
            assert!(at.distance_xz(begins) <= cx.num(n::WAITS_WITHIN_M) + cx.num(n::REACHED_M), "{at:?}");
            cx.num(n::REACHED_M)
        };
        squad.thinks(10);
        let covered = squad.feet(FRIEND);
        assert!(covered.distance_xz(at) <= near_enough && covered.distance_xz(begins) > near_enough, "{covered:?}, {at:?}");
        squad.player_walks(Vec3::new(60.0, 0.0, 32.0), WALK_MPS);
        let ahead = squad.feet(PLAYER);
        assert!(squad.thinks(10).iter().all(|intent| intent.go == Go::Stay && intent.crouch && intent.look == Look::At(ahead)));
        assert_eq!(squad.feet(FRIEND), covered);
    }

    /// The player is 30 m off: far for one who may fall 10 m behind, near for one who may fall 25 m behind.
    #[test]
    fn told_to_wait_he_calls_out_by_his_own_distance() {
        for (wait_beyond_m, calls) in [(10.0, true), (25.0, false)] {
            let mut squad = Squad::of(Vec3::new(10.0, 0.0, 30.0), Vec3::new(40.0, 0.0, 30.0));
            squad.s.duty = Some(Duty::Follow(Follow { told: Told::ToWait, wait_beyond_m, ..FOLLOW }));
            let called = squad.thinks(30).iter().any(|intent| intent.says == Some(Bark::StillHere));
            assert_eq!(called, calls, "{wait_beyond_m} m");
        }
    }

    /// An enemy searches beyond the player, and the friend stands between the two.
    #[test]
    fn who_is_to_stay_behind_the_players_goes_back_behind_them_in_a_fight() {
        let enemy = Vec3::new(40.0, 0.0, 30.0);
        for (fights_from, goes_back) in [(FightsFrom::BehindThem, true), (FightsFrom::WhereHeIs, false)] {
            let mut squad = Squad::of(Vec3::new(20.0, 0.0, 30.0), Vec3::new(15.0, 0.0, 30.0));
            squad.s.duty = Some(Duty::Follow(Follow { fights_from, ..FOLLOW }));
            assert_eq!(squad.think().go, Go::Stay, "nobody searches or fights");
            squad.s.hunters = vec![enemy];
            squad.thinks(10);
            let further = distance(enemy, squad.feet(FRIEND)) - distance(enemy, squad.feet(PLAYER));
            assert_eq!(further >= 1.0, goes_back, "{fights_from:?}: {:?}", squad.feet(FRIEND));
        }
    }

    /// The stair turns back, so that its upper end lies over the place where the friend stands.
    #[test]
    fn he_comes_up_a_stair_behind_the_player() {
        let stair = [(12.0, 0.0, 30.0), (22.0, 2.0, 30.0), (22.0, 2.0, 32.0), (10.0, 4.4, 32.0)].map(|(x, y, z)| Vec3::new(x, y, z));
        let mut squad = Squad::of(Vec3::new(8.0, 0.0, 30.0), stair[0]);
        for &turn in &stair[1..] {
            squad.player_walks(turn, WALK_MPS);
        }
        squad.thinks(10);
        assert!(squad.feet(FRIEND).y > 2.0, "{:?}", squad.feet(FRIEND));
        assert!(squad.apart() <= FOLLOW.far_m, "{} m behind", squad.apart());
    }

    #[test]
    fn he_follows_the_players_of_another_side_that_his_does_not_fight() {
        let mut squad = Squad::of(Vec3::new(5.0, 0.0, 30.0), Vec3::new(35.0, 0.0, 30.0));
        let (his, theirs) = (Side::party(0), Side::party(1));
        squad.s.view.places[PLAYER].side = theirs;
        assert!(squad.think().crouch, "he waits: they are his foes");
        squad.s.view.relations = Relations::with_peace_between([[his, theirs]]);
        assert_eq!(squad.think().pace, Pace::Cruise);
    }

    /// The other player comes up to be a little nearer, then much nearer.
    #[test]
    fn he_stays_with_one_player_until_another_is_much_nearer() {
        let mut squad = Squad::of(Vec3::new(20.0, 0.0, 30.0), Vec3::new(35.0, 0.0, 30.0));
        let whom = |squad: &Squad| match &squad.state {
            State::Follows(trail) => Some(trail.whom),
            State::Waits { .. } => None,
        };
        let mut with_the_other_at = |x: f32| {
            squad.s.human(OTHER, 0, Vec3::new(x, 0.0, 30.0));
            squad.s.view.places[FRIEND].feet = Vec3::new(20.0, 0.0, 30.0);
            squad.think();
            whom(&squad)
        };
        assert_eq!(with_the_other_at(33.0), Some(PLAYER));
        assert_eq!(with_the_other_at(24.0), Some(OTHER));
    }

    /// Before the wall he has it on one side. There is no better place about.
    #[test]
    fn he_waits_crouched_in_cover_while_nobody_stands_and_goes_on_with_whoever_stands_again() {
        let begins = Vec3::new(30.0, 0.0, 12.0);
        let mut squad = Squad::of(begins, Vec3::new(33.0, 0.0, 12.0));
        squad.think();
        squad.s.view.places[PLAYER].alive = false;
        let last = *squad.thinks(20).last().expect("he thinks");
        assert!(last.go == Go::Stay && last.crouch, "{last:?}");
        let shelter = |at| shelter(&squad.s.cx(FRIEND), at);
        assert!(shelter(squad.feet(FRIEND)) >= shelter(begins));
        squad.s.human(PLAYER, 0, Vec3::new(5.0, 0.0, 12.0));
        assert!(matches!(squad.think().go, Go::To { .. }));
    }
}
