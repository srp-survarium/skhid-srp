//! A friend who knows the way and goes it before the players ([`Lead`], `Bots::give_duty`), at their pace. From a stop there can be more
//! than one next stop: he takes any one of them.
//!
//! From cover to cover ([`How::Cover`]) every stop is a cover. He looks ahead from it, crouched, and leaves it for the next one when the
//! players are near; on the way between two covers he never halts. The quiet guide ([`How::Quiet`]) does the same, and leaves a cover only
//! when nobody would notice the players who go with him: he tells them "wait" and "now" ([`Gap`]). Where he takes up his way off its
//! stops, he does so from where he stands before he goes to one. Else he walks the way through, and halts
//! wherever they have fallen behind. Whoever is far behind is asked to catch up, once at each stop.
//!
//! Told to wait, he goes to cover near by, if there is any. The quiet guide who is on his way goes on to the next stop: the gap was
//! reckoned to there, and nowhere else.
//!
//! Players who have all gone past him need no guide: he comes after them, and leads again once he is before them. A quiet guide whom
//! calm men notice, as one who carries the mission's thing, still waits for his own gap then: their going first takes no eyes off him.

use std::collections::VecDeque;

use mission::words::Bark;

use super::duty::{Duty, InAFight, Told, goes_low};
use super::follow::{at_their_pace, cover_within, distance, waits, who_stand};
use super::along_the_way::Way;
use super::left_behind::LeftBehind;
use super::round::{Leg, Stop};
use super::sentry::Gaze;
use super::{Candidate, Ctx, Family, Has, Intent, Look, Pace, PlaceView, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Then, Vec3};
use crate::v026g::bots::alert::{Gap, ArmSignal};
use crate::v026g::bots::geom::flat_to_segment_hypot;

/// A way that a man goes before the players, and how.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lead {
    pub(crate) way: Vec<Leg>,
    pub(crate) how: How,
    pub(crate) in_a_fight: InAFight,
    pub(crate) keeps: Keeps,
    pub(crate) told: Told,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// Straight on, past the stops that have no wait.
    Plain,
    Cover,
    Quiet,
}

/// How far before them a man keeps with whom he goes, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Keeps {
    /// He goes on when the nearest of them is within this.
    pub(crate) ahead_m: f32,
    /// He halts when the nearest of them is further behind.
    pub(crate) wait_beyond_m: f32,
}

impl Keeps {
    /// A man goes on no further off than he halts, whatever is written: else he would halt and go on by turns, and wave each time.
    pub(crate) fn new(ahead_m: f32, wait_beyond_m: f32) -> Self {
        Self { ahead_m: ahead_m.min(wait_beyond_m), wait_beyond_m }
    }
}

impl Default for Keeps {
    /// As one whose author says nothing of it.
    fn default() -> Self {
        Self { ahead_m: 15.0, wait_beyond_m: 25.0 }
    }
}

super::num::numbers! { Lead {
    /// He stands at a stop when he is this near it, metres.
    AT_M = 1.0,
    /// He is on his way to the next stop when he is this near one that he goes past, metres.
    PASSES_M = 2.0,
    /// A player is past him who is so much further on his way, metres.
    PASSED_M = 3.0,
    /// So much of his way he counts for that, metres.
    LOOKS_FOR_THEM_M = 60.0,
    /// Who is told to wait goes no further for cover, metres.
    WAITS_WITHIN_M = 10.0,
    /// Whoever is this near the way to a next stop, and not behind him as he looks along it, is ahead, metres.
    AHEAD_IS_M = 40.0,
    /// So long he looks ahead from a cover that names no time, seconds.
    LOOKS_S = 1.0,
    /// The quiet guide goes with the players who are this near to him, metres: "now" is said to them, and reckoned for them.
    TOLD_M = 8.0,
    /// He holds his "now" for another who comes up to him from no further than this, metres.
    COMES_UP_M = 16.0,
    /// Between his "wait" and his "now" lies this much at the least, seconds: he does not change his mind at every glance.
    MIND_S = 2.0,
    /// After so long without a gap he says that there is none, seconds.
    NO_GAP_S = 45.0,
    /// He stays turned to them so long for a signal, seconds.
    TURNS_S = 4.0,
    /// He sets out on no stretch that an enemy who searches or fights is this near to, metres.
    CLEAR_M = 15.0,
    /// Such an enemy who is this near makes him hurry, metres.
    HUNTED_M = 40.0,
}}

/// He makes for a place this near a stop, metres: he is there before his legs halt.
const WITHIN_M: f32 = 0.5;
/// Standing at a stop, he has left it when this far from it: he stepped out of a player's way, and goes back.
const STRAYED_M: f32 = 1.0;

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Lead,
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
        out.extend(cx.candidate(PlayKind::Lead, TargetRef::None, None));
    }
}

fn given<'a>(cx: &Ctx<'a>) -> Option<&'a Lead> {
    Duty::now(cx).and_then(Duty::lead)
}

/// What is left of the way after a stop.
#[derive(Clone, Debug, PartialEq)]
struct Ahead(VecDeque<Leg>);

impl Ahead {
    /// The stops that can be his next: one of each way of a fork.
    fn next(&self) -> Vec<&Stop> {
        match self.0.front() {
            None => Vec::new(),
            Some(Leg::Stop(stop)) => vec![stop],
            Some(Leg::Fork(ways)) => ways.iter().filter_map(|way| way.first()).collect(),
        }
    }

    /// He goes to this one of them: what is left is what comes after it.
    fn goes_to(&mut self, next: &Stop) {
        if let Some(Leg::Fork(ways)) = self.0.pop_front() {
            let taken = ways.into_iter().find(|way| way.first() == Some(next)).unwrap_or_default();
            taken.into_iter().skip(1).rev().for_each(|stop| self.0.push_front(Leg::Stop(stop)));
        }
    }
}

impl Lead {
    /// The players are near enough behind for him to go on from a stop.
    fn near_enough_m(&self, cx: &Ctx) -> f32 {
        match self.how {
            How::Plain => self.keeps.wait_beyond_m,
            How::Cover => self.keeps.ahead_m,
            How::Quiet => cx.num(n::TOLD_M),
        }
    }

    /// Every stop with what is left after it.
    fn stops(&self) -> Vec<(Stop, Ahead)> {
        let mut found = Vec::new();
        for (n, leg) in self.way.iter().enumerate() {
            let rest = &self.way[n + 1..];
            let ways = match leg {
                Leg::Stop(stop) => vec![vec![stop.clone()]],
                Leg::Fork(ways) => ways.clone(),
            };
            for way in ways {
                let after = |n: usize| way[n + 1..].iter().cloned().map(Leg::Stop).chain(rest.iter().cloned()).collect();
                found.extend(way.iter().enumerate().map(|(n, stop)| (stop.clone(), Ahead(after(n)))));
            }
        }
        found
    }

    /// Where the next stretch of a man who is `at` this place ends: at the stop that he would take up, or at those after it if
    /// he stands at it.
    pub(super) fn goes_on_to(&self, at: Vec3, near_m: f32) -> Vec<Vec3> {
        match self.taken_up(at, near_m) {
            Some((stop, ahead)) if distance(stop.at, at) <= near_m => ahead.next().iter().map(|next| next.at).collect(),
            Some((stop, _)) => vec![stop.at],
            None => Vec::new(),
        }
    }

    /// Where a man who stands `at` this place takes up the way: at the nearest stop, or at the next one if he is on his way there already.
    fn taken_up(&self, at: Vec3, near_m: f32) -> Option<(Stop, Ahead)> {
        let stops = self.stops();
        let (stop, mut ahead) = stops.into_iter().min_by(|(one, _), (other, _)| distance(one.at, at).total_cmp(&distance(other.at, at)))?;
        let has_left = |next: &Stop| distance(stop.at, at) > near_m && distance(next.at, at) < distance(next.at, stop.at);
        match ahead.next().into_iter().find(|next| has_left(next)).cloned() {
            Some(next) => {
                ahead.goes_to(&next);
                Some((next, ahead))
            }
            None => Some((stop, ahead)),
        }
    }

    /// Where a man who takes up the way `at` this place begins. The quiet guide sets out on no stretch that he has not asked about, the
    /// first one neither: off his stops, he begins where he stands, and the stop that he would go to is still ahead of him.
    fn begins(&self, at: Vec3, near_m: f32) -> Option<(Stop, Ahead)> {
        let (stop, mut ahead) = self.taken_up(at, near_m)?;
        if self.how != How::Quiet || distance(stop.at, at) <= near_m {
            return Some((stop, ahead));
        }
        ahead.0.push_front(Leg::Stop(stop));
        Some((bare(at), ahead))
    }
}

/// Whether calm men notice him: they overlook a careful friend, unless he carries the mission's thing.
fn is_noticed(cx: &Ctx) -> bool {
    !cx.view.relations.treated(cx.me.place).unnoticed
}

/// A stop that no author made: he neither has to stay there nor to look anywhere.
fn bare(at: Vec3) -> Stop {
    Stop::bare(at)
}

/// What is known of a stop to which the quiet guide wants to lead the players.
fn gap_to(stop: &Stop, cx: &Ctx) -> Gap {
    cx.bot.gaps.iter().find(|(at, _)| *at == stop.at).map_or(Gap::NotKnownYet, |&(_, gap)| gap)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    numbers: Rng,
    /// The stop that he goes to, or stands at.
    stop: Stop,
    ahead: Ahead,
    /// The stops that he has left, the latest last.
    walked: Vec<Vec3>,
    does: Does,
    /// What he says now.
    says: Option<Bark>,
    /// What he signals to them now, and since when he has turned to them for it.
    signals: Option<ArmSignal>,
    signalled: Option<u32>,
    /// Since he was told to wait.
    left: LeftBehind,
}

#[derive(Clone, Debug, PartialEq)]
enum Does {
    Goes,
    /// Between two stops: the players have fallen behind.
    Halts,
    /// A player has told him to wait, and he does it at this place, off his stops.
    Hides(Vec3),
    /// At his stop, at least until then.
    Stands { until: u32, gaze: Gaze, waits: Option<Waits>, told: ToldOnce },
}

/// What he has told the players at this stop already.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ToldOnce {
    /// What he saw ahead.
    what_is_ahead: bool,
    /// To come after him.
    to_catch_up: bool,
}

/// The quiet guide waits for a gap, and has told the players so.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Waits {
    since: u32,
    /// He has said that there is no gap here.
    gave_up: bool,
    /// He has called back one who went on.
    called_back: bool,
}

impl State {
    /// The stop at which he stands now.
    pub(super) fn stands_at(&self) -> Option<&Stop> {
        matches!(self.does, Does::Stands { .. }).then_some(&self.stop)
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, rng: &mut Rng) -> State {
    let begins = given(cx).and_then(|lead| lead.begins(cx.me.feet, cx.num(n::AT_M)));
    // A way without a stop is where he stands.
    let (stop, ahead) = begins.unwrap_or_else(|| (bare(cx.me.feet), Ahead(VecDeque::new())));
    State { numbers: rng.fork(), stop, ahead, walked: Vec::new(), does: Does::Goes, says: None, signals: None, signalled: None, left: LeftBehind::default() }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let Some(lead) = given(cx) else {
        return Step::Done("he leads nobody any more");
    };
    let squad = Squad::of(cx);
    state.goes_on(lead, &squad, cx);
    Step::Continue(state.intent(lead, &squad, cx))
}

/// The players who stand, and how far the nearest of them is from him, metres.
struct Squad<'a> {
    stand: Vec<&'a PlaceView>,
    nearest: Option<(&'a PlaceView, f32)>,
}

impl<'a> Squad<'a> {
    fn of(cx: &Ctx<'a>) -> Self {
        let stand: Vec<&PlaceView> = who_stand(cx).collect();
        let away = stand.iter().map(|&player| (player, distance(player.feet, cx.me.feet)));
        let nearest = away.min_by(|(_, one), (_, other)| one.total_cmp(other));
        Self { stand, nearest }
    }

    fn is_within(&self, metres: f32) -> bool {
        self.nearest.is_some_and(|(_, away)| away <= metres)
    }

    /// Somebody is about to be near enough for the quiet guide's word.
    fn comes_up(&self, cx: &Ctx) -> bool {
        /// Who comes nearer by less than this only turns about, metres a second.
        const COMES_MPS: f32 = 0.5;
        self.stand.iter().any(|player| {
            let (away, to_him) = (distance(player.feet, cx.me.feet), cx.me.feet - player.feet);
            let nearer_mps = (player.velocity[0] * to_him.x + player.velocity[1] * to_him.z) / away.max(f32::EPSILON);
            away > cx.num(n::TOLD_M) && away <= cx.num(n::COMES_UP_M) && nearer_mps >= COMES_MPS
        })
    }
}

impl State {
    /// From what he does to what he does next, if the time has come.
    fn goes_on(&mut self, lead: &Lead, squad: &Squad, cx: &Ctx) {
        let needs_a_guide = !self.have_passed(squad, cx);
        if lead.told == Told::ToWait {
            self.says = self.left.says(lead.keeps.wait_beyond_m, cx);
            return self.waits_as_told(lead, cx);
        }
        self.left = LeftBehind::default();
        match &self.does {
            Does::Hides(_) => self.does = Does::Goes,
            Does::Goes if self.is_there(lead, cx) => {
                self.comes_to_his_stop(lead, cx);
                // Where the story has him stop on the plain way, they are to stay behind him.
                if lead.how == How::Plain && self.stop.wait.is_some() {
                    self.signal(ArmSignal::Halt, cx.now);
                }
            }
            Does::Goes if lead.how == How::Plain && needs_a_guide && !squad.is_within(lead.keeps.wait_beyond_m) => {
                self.does = Does::Halts;
                self.says = squad.nearest.map(|_| Bark::WaitUp);
                if squad.nearest.is_some() {
                    self.signal(ArmSignal::Come, cx.now);
                }
            }
            Does::Halts if !needs_a_guide || squad.is_within(lead.keeps.ahead_m) => self.does = Does::Goes,
            Does::Goes | Does::Halts | Does::Stands { .. } => {}
        }
        if matches!(self.does, Does::Stands { until, .. } if cx.now >= until) {
            self.says = self.tells_once(lead, squad, cx);
            self.leaves(lead, squad, cx);
        }
    }

    /// He stands at his stop already, or finds a place to wait at: cover near by, else his next stop if he does not halt before it.
    fn signal(&mut self, signal: ArmSignal, now: u32) {
        (self.signals, self.signalled) = (Some(signal), Some(now));
    }

    /// The player to whom he has turned to give a signal.
    fn turned_to<'a>(&self, squad: &Squad<'a>, cx: &Ctx) -> Option<&'a PlaceView> {
        let turned_ms = (cx.num(n::TURNS_S) * 1000.0) as u32;
        self.signalled.filter(|&since| cx.now < since + turned_ms).and(squad.nearest).map(|(player, _)| player)
    }

    fn waits_as_told(&mut self, lead: &Lead, cx: &Ctx) {
        match &self.does {
            Does::Goes if self.is_there(lead, cx) => self.comes_to_his_stop(lead, cx),
            Does::Goes if lead.how == How::Quiet => {}
            Does::Goes | Does::Halts => {
                let cover = cover_within(cx.num(n::WAITS_WITHIN_M), cx);
                match cover.or((lead.how == How::Plain).then_some(cx.me.feet)) {
                    Some(place) => self.does = Does::Hides(place),
                    None => self.does = Does::Goes,
                }
            }
            Does::Hides(_) | Does::Stands { .. } => {}
        }
    }

    /// Whether all who stand are further on the way than he. A way may come back to where it was, so where the players are is asked of
    /// what he has walked as well.
    fn have_passed(&self, squad: &Squad, cx: &Ctx) -> bool {
        let to_come = std::iter::once(vec![std::slice::from_ref(&self.stop)]).chain(self.ahead.0.iter().map(|leg| match leg {
            Leg::Stop(stop) => vec![std::slice::from_ref(stop)],
            Leg::Fork(ways) => ways.iter().map(Vec::as_slice).collect(),
        }));
        let way = Way::of(&self.walked, cx.me.feet, to_come, cx.num(n::LOOKS_FOR_THEM_M));
        !squad.stand.is_empty() && squad.stand.iter().all(|player| way.along_m(player.feet) >= cx.num(n::PASSED_M))
    }

    /// A stop that he finds no way to does not hold him.
    fn is_there(&self, lead: &Lead, cx: &Ctx) -> bool {
        let near_m = cx.num(if self.passes(lead) { n::PASSES_M } else { n::AT_M });
        distance(cx.me.feet, self.stop.at) <= near_m || cx.no_way_lately(self.stop.at)
    }

    /// Whether he goes on from his stop as he comes to it.
    fn passes(&self, lead: &Lead) -> bool {
        lead.how == How::Plain && self.stop.wait.is_none()
    }

    fn comes_to_his_stop(&mut self, lead: &Lead, cx: &Ctx) {
        let stays_s = match self.stop.wait {
            Some(wait) => self.numbers.range(wait.low as f32, wait.high as f32),
            None if self.passes(lead) => 0.0,
            None => cx.num(n::LOOKS_S),
        };
        let gaze = Gaze::begins(&self.sees(), cx, &mut self.numbers);
        self.does = Does::Stands { until: cx.now + (stays_s * 1000.0) as u32, gaze, waits: None, told: ToldOnce::default() };
    }

    /// From a cover, what is ahead as he has looked. And to those who are too far behind, that they are to come. The quiet guide's
    /// "wait" and "now" say what is ahead.
    fn tells_once(&mut self, lead: &Lead, squad: &Squad, cx: &Ctx) -> Option<Bark> {
        let next: Vec<Vec3> = self.ahead.next().into_iter().map(|stop| stop.at).collect();
        let are_behind = squad.nearest.is_some_and(|(_, away)| away > lead.keeps.wait_beyond_m) && !self.have_passed(squad, cx);
        let Does::Stands { told, .. } = &mut self.does else {
            return None;
        };
        if lead.how == How::Cover && !next.is_empty() && !std::mem::replace(&mut told.what_is_ahead, true) {
            let is_ahead = |at: Vec3| {
                let me = cx.me.feet;
                let is_behind = |next: Vec3| (at.x - me.x) * (next.x - me.x) + (at.z - me.z) * (next.z - me.z) <= 0.0;
                next.iter().any(|&next| !is_behind(next) && flat_to_segment_hypot(at, me, next) <= cx.num(n::AHEAD_IS_M))
            };
            let knows_of_men = cx.memory.tracks().iter().any(|track| is_ahead(track.at));
            return Some(if knows_of_men { Bark::MenAhead } else { Bark::WayClear });
        }
        (are_behind && !std::mem::replace(&mut told.to_catch_up, true)).then_some(Bark::WaitUp)
    }

    /// He sets out for the next stop if the players are near or past him, and if a stretch is clear.
    fn leaves(&mut self, lead: &Lead, squad: &Squad, cx: &Ctx) {
        if !squad.is_within(lead.near_enough_m(cx)) && !self.have_passed(squad, cx) {
            return;
        }
        if self.ahead.0.is_empty() {
            return;
        }
        let is_clear = |next: &&Stop| cx.bot.hunters.iter().all(|&at| flat_to_segment_hypot(at, cx.me.feet, next.at) > cx.num(n::CLEAR_M));
        let next: Vec<Stop> = self.ahead.next().into_iter().filter(is_clear).cloned().collect();
        let next = if lead.how == How::Quiet && (!self.have_passed(squad, cx) || is_noticed(cx)) {
            self.finds_a_gap(next, squad, cx)
        } else {
            next.get(self.numbers.below(next.len())).cloned()
        };
        if let Some(next) = next {
            self.ahead.goes_to(&next);
            self.walked.push(self.stop.at);
            (self.stop, self.does) = (next, Does::Goes);
        }
    }

    /// The nearest of these stops to which nobody would notice them go now, or one to which there is no quiet to keep. While there is
    /// none he has them wait.
    fn finds_a_gap(&mut self, next: Vec<Stop>, squad: &Squad, cx: &Ctx) -> Option<Stop> {
        // Who went first on the guide's word, or without it, is not called back.
        let have_passed = self.have_passed(squad, cx);
        let Does::Stands { waits, .. } = &mut self.does else {
            return None;
        };
        let has_waited = |waits: &Waits, seconds| cx.now >= waits.since + (cx.num(seconds) * 1000.0) as u32;
        if waits.as_ref().is_none_or(|waits| has_waited(waits, n::MIND_S)) {
            let away = |stop: &Stop| distance(stop.at, cx.me.feet);
            let nearest = |gap| next.iter().filter(|stop| gap_to(stop, cx) == gap).min_by(|one, other| away(one).total_cmp(&away(other)));
            if let Some(free) = nearest(Gap::Free).filter(|_| !squad.comes_up(cx)) {
                self.says = Some(Bark::GuideNow);
                return Some(free.clone());
            }
            if let Some(loud) = nearest(Gap::Loud) {
                return Some(loud.clone());
            }
        }
        let has_none = || next.iter().all(|stop| gap_to(stop, cx) == Gap::Shut);
        let goes_too_early = |player: &&PlaceView| {
            next.iter().any(|stop| distance(player.feet, stop.at) + cx.num(n::PASSED_M) <= distance(cx.me.feet, stop.at))
        };
        self.says = match waits {
            None => {
                *waits = Some(Waits { since: cx.now, gave_up: false, called_back: false });
                Some(Bark::GuideWait)
            }
            Some(waits) if !waits.called_back && !have_passed && squad.stand.iter().any(goes_too_early) => {
                waits.called_back = true;
                Some(Bark::GuideEarly)
            }
            Some(waits) if !waits.gave_up && has_waited(waits, n::NO_GAP_S) && has_none() => {
                waits.gave_up = true;
                Some(Bark::GuideNoGap)
            }
            Some(_) => None,
        };
        None
    }

    /// The stops to which he would go if nobody noticed the players on the way.
    pub(super) fn wants_a_gap_to(&self, lead: &Lead) -> Vec<Vec3> {
        let is_at_his_stop = lead.how == How::Quiet && lead.told == Told::ToCome && matches!(self.does, Does::Stands { .. });
        self.ahead.next().into_iter().filter(|_| is_at_his_stop).map(|stop| stop.at).collect()
    }

    /// What there is to see from his stop: what its author says, else the ways on.
    fn sees(&self) -> Vec<Vec3> {
        if self.stop.looks.is_empty() { self.ahead.next().iter().map(|next| next.at).collect() } else { self.stop.looks.clone() }
    }

    fn intent(&mut self, lead: &Lead, squad: &Squad, cx: &Ctx) -> Intent {
        let pace = self.pace(lead, squad, cx);
        let things = self.sees();
        let turned_to = self.turned_to(squad, cx);
        let intent = match &mut self.does {
            Does::Goes => Intent::to(self.stop.at, pace).within(WITHIN_M).way_drawn(),
            Does::Hides(place) => waits(*place, cx),
            Does::Halts => Intent::stay().looking(squad.nearest.map_or(Look::Path, |(player, _)| Look::At(player.feet))),
            // `keep_apart::way` holds him back for as long as a player is on the place.
            Does::Stands { .. } if cx.me.feet.distance_xz(self.stop.at) > STRAYED_M => Intent::to(self.stop.at, pace).within(WITHIN_M),
            Does::Stands { until, gaze, .. } => {
                let behind = squad.nearest.filter(|&(_, away)| cx.now >= *until && away > lead.near_enough_m(cx));
                let waits_for = turned_to.or(behind.map(|(player, _)| player));
                let look = waits_for.map_or_else(|| gaze.rests_on(&things, cx), |player| Look::At(player.feet));
                let stands = Intent::stay().looking(look);
                if lead.how == How::Plain { stands } else { stands.crouched() }
            }
        };
        intent.saying(self.says.take()).signalling(self.signals.take())
    }

    /// He hurries after players who are past him, and while somebody near by hunts them. The quiet guide goes as the players are to go,
    /// and does not hurry under eyes that would notice him. Else he goes as the nearest of them does.
    fn pace(&self, lead: &Lead, squad: &Squad, cx: &Ctx) -> Pace {
        let hurries_after = self.have_passed(squad, cx) && !(lead.how == How::Quiet && is_noticed(cx));
        let is_hunted = cx.bot.hunters.iter().any(|&at| distance(at, cx.me.feet) <= cx.num(n::HUNTED_M));
        if !is_hunted && lead.in_a_fight == InAFight::KeepsOut && goes_low(cx) {
            Pace::Sneak
        } else if hurries_after || is_hunted {
            Pace::Cruise
        } else if lead.how == How::Quiet || squad.nearest.is_some_and(|(player, _)| player.crouched()) {
            Pace::Sneak
        } else {
            at_their_pace(Then::Stands, cx)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Go;
    use super::super::tests::Scenario;
    use super::*;
    use mission::Span;

    use crate::v026g::bots::alert::ArmSignal;
    use crate::v026g::bots::know::Source;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::side::Treated;
    use crate::v026g::bots::view::Place;
    use crate::v026g::drive::key;

    const GUIDE: Place = 0;
    const PLAYER: Place = 1;
    const OTHER: Place = 2;
    const THINK_MS: u32 = 250;
    const WALK_MPS: f32 = 3.0;
    /// Every 20 m along the open side of the field.
    const COVERS: [Vec3; 4] = [Vec3::new(5.0, 0.0, 32.0), Vec3::new(25.0, 0.0, 32.0), Vec3::new(45.0, 0.0, 32.0), Vec3::new(65.0, 0.0, 32.0)];

    fn stop(at: Vec3) -> Stop {
        Stop::bare(at)
    }

    fn leads(how: How) -> Lead {
        let way = COVERS.map(|at| Leg::Stop(stop(at))).into();
        Lead { way, how, in_a_fight: InAFight::Joins, keeps: Keeps::default(), told: Told::ToCome }
    }

    fn at_x(x: f32) -> Vec3 {
        Vec3::new(x, 0.0, 32.0)
    }

    /// A guide at the first stop of his way, a player beside him, and another who does not stand yet.
    struct Squad {
        s: Scenario,
        state: State,
    }

    impl Squad {
        fn of(lead: Lead) -> Self {
            Self::with_guide_at(COVERS[0], lead)
        }

        fn with_guide_at(guide: Vec3, lead: Lead) -> Self {
            let mut s = Scenario::field(Mode::Mission);
            s.bot(GUIDE, 0, guide);
            s.human(PLAYER, 0, at_x(3.0));
            s.human(OTHER, 0, at_x(3.0)).alive = false;
            s.duty = Some(Duty::Lead(lead));
            let state = start(TargetRef::None, &s.cx(GUIDE), &mut Rng::new(3));
            Self { s, state }
        }

        fn guide(&self) -> Vec3 {
            self.s.view.places[GUIDE].feet
        }

        fn player_is_at(&mut self, x: f32) {
            self.s.view.places[PLAYER].feet = at_x(x);
        }

        /// He goes in a straight line to wherever he goes.
        fn think(&mut self) -> Intent {
            let step = step(&mut self.state, TargetRef::None, &self.s.cx(GUIDE), &mut Rng::new(3));
            let Step::Continue(intent) = step else { panic!("{step:?}") };
            if let Go::To { at, within_m } = intent.go {
                let feet = &mut self.s.view.places[GUIDE].feet;
                let left = feet.distance_xz(at);
                let goes = (WALK_MPS * THINK_MS as f32 / 1000.0).min(left - within_m).max(0.0);
                *feet = *feet + (at - *feet) * (goes / left.max(f32::EPSILON));
            }
            self.s.view.clock += THINK_MS;
            intent
        }

        fn thinks(&mut self, seconds: u32) -> Vec<Intent> {
            (0..seconds * 1000 / THINK_MS).map(|_| self.think()).collect()
        }

        /// The stop that he stands at after so long.
        fn stands_at(&mut self, seconds: u32) -> Vec3 {
            let last = *self.thinks(seconds).last().expect("he thinks");
            assert_eq!(last.go, Go::Stay, "he still goes, at {:?}", self.guide());
            self.state.stop.at
        }
    }

    #[test]
    fn on_the_plain_way_he_signals_come_as_he_halts_and_halt_at_a_stop_of_the_story() {
        let signals = |thoughts: &[Intent]| thoughts.iter().filter_map(|intent| intent.signals).collect::<Vec<_>>();
        let mut squad = Squad::of(Lead { keeps: Keeps::new(15.0, 10.0), ..leads(How::Plain) });
        assert_eq!(signals(&squad.thinks(10)), [ArmSignal::Come], "the player stays where he is");

        let waits = Stop { wait: Some(Span { low: 8.0, high: 8.0 }), ..stop(COVERS[1]) };
        for (told, seen) in [(Told::ToCome, vec![ArmSignal::Halt]), (Told::ToWait, vec![])] {
            let way = vec![Leg::Stop(stop(COVERS[0])), Leg::Stop(waits.clone()), Leg::Stop(stop(COVERS[2]))];
            let mut squad = Squad::of(Lead { way, told, ..leads(How::Plain) });
            squad.player_is_at(20.0);
            assert_eq!(signals(&squad.thinks(10)), seen, "{told:?}");
        }
    }

    #[test]
    fn from_a_cover_he_goes_on_when_the_players_are_near_and_never_halts_on_the_way() {
        let mut squad = Squad::of(leads(How::Cover));
        assert_eq!(squad.stands_at(15), COVERS[1], "the player has not come after him");
        let there = squad.think();
        assert!(there.crouch && there.look == Look::At(at_x(3.0)), "he looks for them: {there:?}");
        squad.player_is_at(12.0);
        squad.think();
        squad.player_is_at(3.0);
        let way = squad.thinks(5);
        assert!(way.iter().all(|intent| matches!(intent.go, Go::To { .. }) && intent.way_drawn), "{way:?}");
        assert_eq!(squad.stands_at(5), COVERS[2]);
    }

    #[test]
    fn he_looks_ahead_from_a_cover_before_he_leaves_it() {
        let mut squad = Squad::of(leads(How::Cover));
        let looks = squad.thinks(1);
        assert!(looks.iter().all(|intent| intent.go == Go::Stay && intent.look == Look::At(COVERS[1])), "{looks:?}");
        assert!(matches!(squad.think().go, Go::To { at, .. } if at == COVERS[1]));
    }

    #[test]
    fn without_covers_he_walks_through_and_halts_where_they_have_fallen_behind_until_they_are_near() {
        let mut squad = Squad::of(leads(How::Plain));
        while squad.guide().x < 27.0 {
            assert!(matches!(squad.think().go, Go::To { .. }), "at {:?}", squad.guide());
        }
        assert_eq!(squad.thinks(5).last().map(|intent| intent.go), Some(Go::Stay));
        let halted = squad.guide();
        assert!((27.0..30.0).contains(&halted.x), "{halted:?}");
        squad.player_is_at(halted.x - 20.0);
        assert_eq!(squad.think().go, Go::Stay);
        squad.player_is_at(halted.x - 14.0);
        assert!(matches!(squad.think().go, Go::To { .. }));
    }

    /// The player is further on than he may fall behind, and nearer to the stop that the guide goes to than to any that comes after it.
    #[test]
    fn he_goes_on_to_a_player_who_is_further_along_his_way_than_he_is() {
        let way = [5.0, 25.0, 105.0].map(|x| Leg::Stop(stop(at_x(x))));
        let mut squad = Squad::of(Lead { way: way.into(), ..leads(How::Plain) });
        squad.player_is_at(55.0);
        let goes = squad.thinks(8);
        assert!(goes.iter().skip(1).all(|intent| matches!(intent.go, Go::To { .. }) && intent.signals.is_none()), "{goes:?}");
        assert!(squad.guide().x > 25.0, "{:?}", squad.guide());
    }

    /// The way comes back beside itself, and the player has stayed where it began.
    #[test]
    fn he_waits_for_a_player_behind_him_who_is_near_a_later_stretch_of_his_way() {
        let way = [[5.0, 32.0], [25.0, 32.0], [25.0, 37.0], [3.0, 37.0]].map(|[x, z]| Leg::Stop(stop(Vec3::new(x, 0.0, z))));
        let mut squad = Squad::of(Lead { way: way.into(), keeps: Keeps::new(8.0, 10.0), ..leads(How::Plain) });
        squad.s.view.places[PLAYER].feet = Vec3::new(3.0, 0.0, 33.0);
        assert_eq!(squad.thinks(10).last().map(|intent| intent.go), Some(Go::Stay), "at {:?}", squad.guide());
    }

    /// They are far beyond his next stop, or one of them is.
    #[test]
    fn he_waits_for_nobody_who_has_gone_past_him_and_comes_after_them() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.player_is_at(64.0);
        assert_eq!(squad.thinks(3).last().map(|intent| intent.pace), Some(Pace::Cruise));
        assert_eq!(squad.stands_at(40), COVERS[3], "his way ends there");
        let mut squad = Squad::of(leads(How::Cover));
        squad.player_is_at(64.0);
        squad.s.human(OTHER, 0, at_x(-15.0));
        assert_eq!(squad.stands_at(10), COVERS[0], "one is behind");
    }

    #[test]
    fn a_quiet_guide_whom_calm_men_notice_asks_for_a_gap_though_the_players_are_past_him() {
        let mut squad = Squad::of(leads(How::Quiet));
        squad.player_is_at(64.0);
        let waits = squad.thinks(10);
        assert!(waits.iter().all(|intent| intent.go == Go::Stay && intent.crouch));
        assert_eq!(said(&waits), [Bark::GuideWait], "and calls nobody back");
        assert_eq!(squad.state.wants_a_gap_to(&leads(How::Quiet)), [COVERS[1]]);
        squad.s.gaps = vec![(COVERS[1], Gap::Free)];
        let goes = squad.think();
        assert!(goes.pace == Pace::Sneak && matches!(goes.go, Go::To { at, .. } if at == COVERS[1]), "{goes:?}");
        let mut squad = Squad::of(leads(How::Quiet));
        squad.s.view.relations.treat(GUIDE, Treated { unnoticed: true, ..Treated::default() });
        squad.player_is_at(64.0);
        assert_eq!(squad.thinks(3).last().map(|intent| intent.pace), Some(Pace::Cruise), "one whom they overlook needs no gap");
    }

    /// Its last stop is beside the first, where the player still stands.
    #[test]
    fn a_player_behind_him_has_not_passed_him_where_the_way_comes_back() {
        let there = COVERS.map(|at| Leg::Stop(stop(at)));
        let back = [65.0, 45.0, 25.0, 4.0].map(|x| Leg::Stop(stop(Vec3::new(x, 0.0, 37.0))));
        let mut squad = Squad::of(Lead { way: there.into_iter().chain(back).collect(), ..leads(How::Cover) });
        squad.player_is_at(3.0);
        assert_eq!(squad.stands_at(20), COVERS[1]);
    }

    #[test]
    fn he_waits_in_his_cover_while_no_player_stands() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.s.view.places[PLAYER].alive = false;
        assert_eq!(squad.stands_at(10), COVERS[0]);
        squad.s.view.places[PLAYER].alive = true;
        assert!(matches!(squad.think().go, Go::To { .. }));
    }

    #[test]
    fn he_goes_as_low_as_the_player_does() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.s.view.places[PLAYER].keys = key::CROUCH;
        assert_eq!(squad.thinks(3).last().map(|intent| intent.pace), Some(Pace::Sneak));
        squad.s.view.places[PLAYER].keys = 0;
        assert_eq!(squad.think().pace, Pace::Walk);
    }

    #[test]
    fn he_does_not_hurry_after_a_player_who_goes_beside_him() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.thinks(3);
        squad.player_is_at(squad.guide().x + 2.0);
        assert_eq!(squad.think().pace, Pace::Walk);
        squad.player_is_at(squad.guide().x + 6.0);
        assert_eq!(squad.think().pace, Pace::Cruise);
    }

    #[test]
    fn he_sets_out_on_no_stretch_that_a_hunter_is_near() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.s.hunters = vec![Vec3::new(15.0, 0.0, 20.0)];
        assert_eq!(squad.stands_at(10), COVERS[0]);
        squad.s.hunters = vec![Vec3::new(15.0, 0.0, 16.0)];
        assert_eq!(squad.think().pace, Pace::Cruise, "he hurries");
        squad.s.hunters = vec![Vec3::new(75.0, 0.0, 5.0)];
        assert_eq!(squad.think().pace, Pace::Walk, "that one is far away");
    }

    /// The way parts after the first stop and comes together at the last.
    fn forked() -> Lead {
        let ways = [[25.0, 38.0], [25.0, 28.0]].map(|[x, z]| vec![stop(Vec3::new(x, 0.0, z)), stop(Vec3::new(x + 20.0, 0.0, z))]);
        let way = vec![Leg::Stop(stop(COVERS[0])), Leg::Fork(ways.into()), Leg::Stop(stop(COVERS[3]))];
        Lead { way, ..leads(How::Cover) }
    }

    #[test]
    fn at_a_fork_he_takes_any_way_and_keeps_to_it() {
        let taken: Vec<Vec<f32>> = (0..20).map(|seed| {
            let mut squad = Squad::of(forked());
            squad.state.numbers = Rng::new(seed);
            let mut went = Vec::new();
            for _ in 0..4 * 60 {
                if let Go::To { at, .. } = squad.think().go {
                    went.push(at);
                }
                squad.s.view.places[PLAYER].feet = squad.guide();
            }
            went.dedup();
            assert_eq!(went.last(), Some(&COVERS[3]));
            went.iter().map(|at| at.z).collect()
        }).collect();
        for way in [38.0, 28.0] {
            assert!(taken.contains(&vec![way, way, 32.0]), "{taken:?}");
        }
        assert!(taken.iter().all(|way| way.len() == 3 && way[0] == way[1]), "{taken:?}");
    }

    #[test]
    fn at_a_fork_he_leaves_the_way_that_a_hunter_is_near() {
        for seed in 0..10 {
            let mut squad = Squad::of(forked());
            squad.state.numbers = Rng::new(seed);
            squad.s.hunters = vec![Vec3::new(25.0, 0.0, 14.0)];
            squad.thinks(2);
            assert_eq!(squad.state.stop.at.z, 38.0);
        }
    }

    /// What he said in these thoughts, in order.
    fn said(thoughts: &[Intent]) -> Vec<Bark> {
        thoughts.iter().filter_map(|intent| intent.says).collect()
    }

    #[test]
    fn the_quiet_guide_waits_for_a_gap_and_goes_with_his_word() {
        let mut squad = Squad::of(leads(How::Quiet));
        let waits = squad.thinks(10);
        assert_eq!(said(&waits), [Bark::GuideWait]);
        assert!(waits.iter().all(|intent| intent.go == Go::Stay && intent.crouch));
        squad.s.gaps = vec![(COVERS[1], Gap::Free)];
        let goes = squad.think();
        assert_eq!((goes.says, goes.pace), (Some(Bark::GuideNow), Pace::Sneak));
        assert!(squad.thinks(3).iter().all(|intent| matches!(intent.go, Go::To { .. }) && intent.says.is_none()));
    }

    #[test]
    fn the_quiet_guide_asks_for_a_gap_before_he_goes_to_his_first_stop_too() {
        let before_it = at_x(-3.0);
        // The player is behind him: one who is past him needs no guide, and is hurried after without a word.
        let behind_him = |how| {
            let mut squad = Squad::with_guide_at(before_it, leads(how));
            squad.player_is_at(-6.0);
            squad
        };
        let mut squad = behind_him(How::Quiet);
        let waits = squad.thinks(10);
        assert_eq!(said(&waits), [Bark::GuideWait]);
        assert!(waits.iter().all(|intent| intent.go == Go::Stay && intent.crouch));
        assert_eq!(squad.state.wants_a_gap_to(&leads(How::Quiet)), [COVERS[0]]);
        squad.s.gaps = vec![(COVERS[0], Gap::Free)];
        let goes = squad.think();
        assert!(goes.says == Some(Bark::GuideNow) && matches!(goes.go, Go::To { at, .. } if at == COVERS[0]), "{goes:?}");
        let mut squad = behind_him(How::Cover);
        assert!(matches!(squad.think().go, Go::To { at, .. } if at == COVERS[0]), "no other guide asks");
    }

    #[test]
    fn a_gap_that_is_there_already_needs_no_wait_and_one_that_comes_at_once_is_let_go_by() {
        let mut squad = Squad::of(leads(How::Quiet));
        squad.s.gaps = vec![(COVERS[1], Gap::Free)];
        assert_eq!(said(&squad.thinks(2)), [Bark::GuideNow]);
        let mut squad = Squad::of(leads(How::Quiet));
        while said(&[squad.think()]).is_empty() {}
        squad.s.gaps = vec![(COVERS[1], Gap::Free)];
        let first = (0..).find(|_| squad.think().says == Some(Bark::GuideNow)).expect("he goes");
        assert!((6..=8).contains(&first), "{first} thoughts after his \"wait\"");
    }

    #[test]
    fn the_quiet_guide_takes_the_nearest_of_the_stops_that_are_free() {
        let far = Vec3::new(35.0, 0.0, 28.0);
        let near = Vec3::new(20.0, 0.0, 36.0);
        let way = vec![Leg::Stop(stop(COVERS[0])), Leg::Fork(vec![vec![stop(far)], vec![stop(near)]])];
        for (free, taken) in [(vec![far, near], near), (vec![far], far)] {
            let mut squad = Squad::of(Lead { way: way.clone(), ..leads(How::Quiet) });
            squad.s.gaps = free.into_iter().map(|stop| (stop, Gap::Free)).collect();
            squad.thinks(2);
            assert_eq!(squad.state.stop.at, taken);
        }
    }

    #[test]
    fn the_quiet_guide_calls_back_once_and_says_once_that_there_is_no_gap() {
        let mut squad = Squad::of(leads(How::Quiet));
        squad.thinks(3);
        squad.s.human(OTHER, 0, at_x(9.0));
        assert_eq!(said(&squad.thinks(60)), [Bark::GuideEarly], "it is not known yet whether there is one");
        squad.s.gaps = vec![(COVERS[1], Gap::Shut)];
        assert_eq!(said(&squad.thinks(60)), [Bark::GuideNoGap]);
    }

    #[test]
    fn the_quiet_guide_asks_for_a_gap_at_his_stop_alone_and_needs_none_where_there_is_no_quiet_to_keep() {
        let lead = leads(How::Quiet);
        let mut squad = Squad::of(lead.clone());
        squad.think();
        assert_eq!(squad.state.wants_a_gap_to(&lead), [COVERS[1]]);
        squad.s.hunters = vec![Vec3::new(70.0, 0.0, 5.0)];
        assert_eq!(said(&squad.thinks(3)), [Bark::GuideWait], "that enemy does not see the way");
        squad.s.gaps = vec![(COVERS[1], Gap::Loud)];
        assert_eq!(said(&squad.thinks(1)), []);
        assert!(matches!(squad.think().go, Go::To { .. }));
        assert_eq!(squad.state.wants_a_gap_to(&lead), []);
    }

    #[test]
    fn the_quiet_guide_holds_his_now_for_whoever_is_coming_up_to_him() {
        let with_another = |velocity| {
            let mut squad = Squad::of(leads(How::Quiet));
            squad.s.gaps = vec![(COVERS[1], Gap::Free)];
            squad.s.human(OTHER, 0, at_x(-7.0)).velocity = velocity;
            squad
        };
        for stays_or_leaves in [[0.0, 0.0], [-2.0, 0.0]] {
            assert_eq!(said(&with_another(stays_or_leaves).thinks(4)), [Bark::GuideNow]);
        }
        let mut squad = with_another([2.0, 0.0]);
        assert_eq!(said(&squad.thinks(4)), [Bark::GuideWait]);
        squad.s.human(OTHER, 0, at_x(-1.0));
        assert_eq!(said(&squad.thinks(3)), [Bark::GuideNow]);
    }

    /// Those who are further off are not told, and nothing is reckoned for them.
    #[test]
    fn the_quiet_guide_waits_until_the_players_are_beside_him() {
        let mut squad = Squad::of(leads(How::Quiet));
        squad.s.gaps = vec![(COVERS[1], Gap::Free)];
        squad.player_is_at(-5.0);
        assert_eq!(said(&squad.thinks(10)), []);
        squad.player_is_at(-1.0);
        assert_eq!(said(&squad.thinks(1)), [Bark::GuideNow]);
    }

    #[test]
    fn told_to_wait_he_waits_at_his_stop_until_he_is_told_to_come() {
        let mut squad = Squad::of(leads(How::Cover));
        squad.s.duty = Some(Duty::Lead(Lead { told: Told::ToWait, ..leads(How::Cover) }));
        assert_eq!(squad.stands_at(10), COVERS[0]);
        squad.s.duty = Some(Duty::Lead(leads(How::Cover)));
        assert!(matches!(squad.think().go, Go::To { at, .. } if at == COVERS[1]));
    }

    /// There is no cover about: he goes on to the next one, or crouches where he is if his way has none.
    #[test]
    fn told_to_wait_on_his_way_he_goes_on_to_the_next_cover_or_waits_where_he_is() {
        for (how, waits_at) in [(How::Cover, COVERS[1].x), (How::Quiet, COVERS[1].x), (How::Plain, 11.0)] {
            let mut squad = Squad::of(leads(how));
            squad.s.gaps = vec![(COVERS[1], Gap::Free)];
            while squad.guide().x < 11.0 {
                squad.think();
            }
            squad.s.duty = Some(Duty::Lead(Lead { told: Told::ToWait, ..leads(how) }));
            let last = *squad.thinks(15).last().expect("he thinks");
            assert!(last.go == Go::Stay, "{how:?}: {last:?}");
            assert!((squad.guide().x - waits_at).abs() < 1.5, "{how:?}: at {}", squad.guide().x);
            squad.s.duty = Some(Duty::Lead(leads(how)));
            squad.player_is_at(squad.guide().x);
            squad.s.gaps = vec![(COVERS[2], Gap::Free)];
            assert!(squad.thinks(3).iter().any(|intent| matches!(intent.go, Go::To { .. })), "{how:?}");
        }
    }

    #[test]
    fn from_each_cover_he_says_once_whether_there_are_men_ahead() {
        let mut squad = Squad::of(leads(How::Cover));
        assert_eq!(said(&squad.thinks(12)), [Bark::WayClear, Bark::WayClear], "at the first cover and at the second");
        for (x, says) in [(20.0, Bark::MenAhead), (1.0, Bark::WayClear)] {
            let mut squad = Squad::of(leads(How::Cover));
            squad.s.enemy(OTHER, 1, Vec3::new(x, 0.0, 10.0), Some(Source::Seen));
            assert_eq!(said(&squad.thinks(3)), [says], "of a man at {x}, he himself is at 5");
        }
    }

    #[test]
    fn he_asks_whoever_falls_far_behind_once_to_catch_up() {
        for how in [How::Plain, How::Cover, How::Quiet] {
            let mut squad = Squad::of(leads(how));
            squad.s.gaps = vec![(COVERS[1], Gap::Free)];
            squad.thinks(2);
            squad.player_is_at(-10.0);
            let words = said(&squad.thinks(40));
            assert_eq!(words.iter().filter(|&&word| word == Bark::WaitUp).count(), 1, "{how:?}: {words:?}");
        }
    }

    #[test]
    fn at_the_end_of_his_way_the_quiet_guide_has_nobody_wait() {
        let mut squad = Squad::of(Lead { way: vec![Leg::Stop(stop(COVERS[0]))], ..leads(How::Quiet) });
        assert_eq!(said(&squad.thinks(60)), []);
    }

    /// He was called away. He does not go back to a stop that he has left.
    #[test]
    fn he_takes_up_his_way_where_he_is_on_it() {
        let takes_up = |lead: Lead, x: f32, z: f32| lead.taken_up(Vec3::new(x, 0.0, z), 1.0).map(|(stop, _)| (stop.at.x, stop.at.z));
        for (x, first) in [(-10.0, 5.0), (5.5, 5.0), (9.0, 25.0), (20.0, 25.0), (30.0, 45.0), (70.0, 65.0)] {
            assert_eq!(takes_up(leads(How::Cover), x, 32.0), Some((first, 32.0)), "from {x}");
        }
        assert_eq!(takes_up(forked(), 30.0, 28.0), Some((45.0, 28.0)), "on the second way of the fork");
        assert_eq!(takes_up(Lead { way: Vec::new(), ..leads(How::Plain) }, 5.0, 32.0), None);
    }
}
