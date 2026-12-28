//! The radio's roll call ([`RollCall`]): when a man asks the groups that are elsewhere whether all is well, who answers him, and which
//! group does not. Only the match's clock and what [`Radio`] says of the men go in.

use std::collections::{BTreeSet, VecDeque};

use mission::cast::{RollCall, Routine};
use mission::map::{Leg, PostPlace, Route, Site};
use mission::{Mission, Name, drawn_route};

use super::story_clock::StoryTime;
use crate::v026g::registry::Draws;

/// So long after he has asked a group it answers, or he knows that it does not, and asks the next one. Milliseconds.
const ANSWERS_AFTER: u32 = 3_000;
/// A man who is not at the radio so long after he set out for it is called off. Milliseconds.
const COMES_WITHIN: u32 = 30_000;

/// What the match knows of a mission's men now.
pub trait Radio {
    /// Whether the radio at this point works.
    fn works(&self, at: &Name) -> bool;

    /// The men of this group who have nothing better to do than to go to this point and call from there, the nearest first. Each by his
    /// number in the mission's list.
    fn callers(&self, group: &Name, at: &Name) -> Vec<usize>;

    /// Whether he who went to the radio is there. None: he is dead, or something keeps him from it.
    fn is_there(&self, man: usize) -> Option<bool>;

    fn group(&self, group: &Name) -> Asked;
}

/// What becomes of a group that is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Nobody of it has come yet: nobody asks for it.
    IsNotHere,
    /// This man of it answers.
    Answers(usize),
    IsSilent,
}

/// What is done and said over the radio, and by whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// This man goes to the radio, which is at this point.
    GoesTo { man: usize, at: Name },
    /// He goes back to what he did before.
    Leaves(usize),
    /// He asks a group.
    Asks(usize),
    Answers(usize),
    /// He gets no answer from this group. Whoever looks for it goes to these points, one after the other; none: it lives nowhere.
    HearsNothing { man: usize, group: Name, places: Vec<Name> },
}

impl Said {
    /// Who does or says it, by his number in the mission's list.
    pub fn man(&self) -> usize {
        match *self {
            Self::GoesTo { man, .. } | Self::Leaves(man) | Self::Asks(man) | Self::Answers(man) | Self::HearsNothing { man, .. } => man,
        }
    }
}

/// The roll calls of a mission, in the order of its cast.
#[derive(Clone, Debug, PartialEq)]
pub struct RollCalls(Vec<State>);

#[derive(Clone, Debug, PartialEq)]
struct State {
    now: Now,
    /// The groups that have not answered. Nobody asks for them again.
    silent: BTreeSet<Name>,
    /// Those who set out for the radio and did not come in time, though nothing kept them. Others are asked to.
    late: BTreeSet<usize>,
    /// Draws the time from one call to the next. Each roll call has its own, so that a new one changes no other.
    chance: Draws,
}

#[derive(Clone, Debug, PartialEq)]
enum Now {
    Rests { until: StoryTime },
    /// He is on his way to the radio.
    Goes { man: usize, until: StoryTime },
    /// He has asked the first of these groups, and hears by then what becomes of it.
    Waits { man: usize, groups: VecDeque<Name>, until: StoryTime },
}

impl RollCalls {
    /// The first call of each comes as long after `now` as any other after the one before it.
    pub fn begin(mission: &Mission, now: StoryTime, match_id: u32) -> Self {
        let begins = |call: &RollCall| {
            let mut chance = Draws::named(match_id, &["roll call", call.caller.as_str(), call.at.as_str()]);
            let now = Now::Rests { until: next_call(call, now, &mut chance) };
            State { now, silent: BTreeSet::new(), late: BTreeSet::new(), chance }
        };
        Self(mission.cast.roll_calls.iter().map(begins).collect())
    }

    /// The calls as a restart puts them back: whoever is silent stays so, whoever came too late stays late, and every
    /// call rests until a time that is drawn anew.
    pub fn as_kept(&self, mission: &Mission, now: StoryTime) -> RollCalls {
        let calls = mission.cast.roll_calls.iter().zip(&self.0);
        RollCalls(calls.map(|(call, state)| state.as_kept(call, now)).collect())
    }

    /// What is done and said up to `now`.
    pub fn step(&mut self, mission: &Mission, now: StoryTime, radio: &dyn Radio) -> Vec<Said> {
        let calls = mission.cast.roll_calls.iter().zip(&mut self.0);
        calls.flat_map(|(call, state)| state.step(mission, call, now, radio)).collect()
    }
}

fn next_call(call: &RollCall, now: StoryTime, chance: &mut Draws) -> StoryTime {
    now.saturating_add(chance.within(call.every).as_millis() as u32)
}

impl State {
    fn step(&mut self, mission: &Mission, call: &RollCall, now: StoryTime, radio: &dyn Radio) -> Vec<Said> {
        if !radio.works(&call.at) {
            return match self.now {
                Now::Rests { .. } => Vec::new(),
                Now::Goes { man, .. } | Now::Waits { man, .. } => self.ends(call, now, man),
            };
        }
        match &mut self.now {
            Now::Rests { until } if now < *until => Vec::new(),
            // A call that is due is made as soon as there is somebody to make it, and somebody to ask.
            Now::Rests { .. } => {
                let callers = radio.callers(&call.caller, &call.at);
                let man = callers.into_iter().find(|man| !self.late.contains(man));
                let Some(man) = man.filter(|_| !self.to_ask(call, radio).is_empty()) else {
                    return Vec::new();
                };
                self.now = Now::Goes { man, until: now.saturating_add(COMES_WITHIN) };
                vec![Said::GoesTo { man, at: call.at.clone() }]
            }
            Now::Goes { man, until } => {
                let (man, is_late) = (*man, *until <= now);
                match radio.is_there(man) {
                    Some(true) => {
                        self.now = Now::Waits { man, groups: self.to_ask(call, radio), until: now.saturating_add(ANSWERS_AFTER) };
                        vec![Said::Asks(man)]
                    }
                    Some(false) if !is_late => Vec::new(),
                    Some(false) => {
                        log::warn!("The mission's man {man} does not come to the radio '{}' of the group '{}' in time", call.at, call.caller);
                        self.late.insert(man);
                        self.ends(call, now, man)
                    }
                    None => self.ends(call, now, man),
                }
            }
            // Without the man who asked there is nobody to hear an answer.
            Now::Waits { man, .. } if radio.is_there(*man) != Some(true) => {
                let man = *man;
                self.ends(call, now, man)
            }
            Now::Waits { until, .. } if now < *until => Vec::new(),
            Now::Waits { man, groups, until } => {
                let man = *man;
                let mut said = Vec::new();
                if let Some(group) = groups.pop_front() {
                    match radio.group(&group) {
                        Asked::Answers(other) => said.push(Said::Answers(other)),
                        Asked::IsNotHere => {}
                        Asked::IsSilent => {
                            self.silent.insert(group.clone());
                            let places = looked_for_at(mission, call, &group).into_iter().cloned().collect();
                            said.push(Said::HearsNothing { man, group, places });
                        }
                    }
                }
                if groups.is_empty() {
                    said.extend(self.ends(call, now, man));
                } else {
                    *until = now.saturating_add(ANSWERS_AFTER);
                    said.push(Said::Asks(man));
                }
                said
            }
        }
    }

    /// [`RollCalls::as_kept`]. Every field is named: a new one has to be decided here.
    fn as_kept(&self, call: &RollCall, now: StoryTime) -> State {
        let State { now: _, silent, late, chance } = self;
        let mut chance = chance.clone();
        let rests = Now::Rests { until: next_call(call, now, &mut chance) };
        State { now: rests, silent: silent.clone(), late: late.clone(), chance }
    }

    fn to_ask(&self, call: &RollCall, radio: &dyn Radio) -> VecDeque<Name> {
        let is_asked = |group: &&Name| !self.silent.contains(*group) && radio.group(group) != Asked::IsNotHere;
        call.asks.iter().filter(is_asked).cloned().collect()
    }

    fn ends(&mut self, call: &RollCall, now: StoryTime, man: usize) -> Vec<Said> {
        self.now = Now::Rests { until: next_call(call, now, &mut self.chance) };
        vec![Said::Leaves(man)]
    }
}

/// Where a man looks for this group who comes from the radio's site. Of its patrol's stops: the nearest that is no place of that site, where
/// its people stand themselves, and the next one on the way that is farther off. Without such a stop: the farthest of all. Of a group that
/// lives at a site: the middle of it.
fn looked_for_at<'a>(mission: &'a Mission, call: &RollCall, group: &Name) -> Vec<&'a Name> {
    let map = &mission.map;
    let patrol = match &mission.cast.groups[group].life {
        None => return Vec::new(),
        Some(Routine::Site(site)) => return vec![&map.sites[site].center],
        Some(Routine::Patrol(patrol)) => patrol,
    };
    let own = match &mission.cast.groups[&call.caller].life {
        Some(Routine::Site(site)) => places_of(mission, &map.sites[site]),
        Some(Routine::Patrol(_)) | None => BTreeSet::new(),
    };
    let from = map.points[&call.at].position;
    let away = |point: &Name| map.points[point].position.distance(from);
    let stops = stops_of(&map.routes[drawn_route(&patrol.routes)]);
    let outside = |nth: usize| stops.get(nth).copied().filter(|stop| !own.contains(stop));
    let all_outside = (0..stops.len()).filter_map(|nth| Some((nth, outside(nth)?)));
    let Some((nth, first)) = all_outside.min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other))) else {
        return stops.iter().copied().max_by(|one, other| away(one).total_cmp(&away(other))).into_iter().collect();
    };
    let beside = [nth.checked_sub(1), nth.checked_add(1)].into_iter().flatten().filter_map(outside);
    let farther = beside.filter(|stop| away(stop) > away(first)).max_by(|one, other| away(one).total_cmp(&away(other)));
    [first].into_iter().chain(farther).collect()
}

/// In the order of the way; of a fork, all its ways.
fn stops_of(route: &Route) -> Vec<&Name> {
    let stops = route.way.iter().flat_map(|leg| match leg {
        Leg::Stop(stop) => vec![&stop.at],
        Leg::Fork(ways) => ways.values().flatten().map(|stop| &stop.at).collect(),
    });
    stops.collect()
}

/// The points at which the people of the site have something to do.
fn places_of<'a>(mission: &'a Mission, site: &'a Site) -> BTreeSet<&'a Name> {
    let posts = site.posts.iter().flat_map(|post| match &post.place {
        PostPlace::Point(point) => vec![point],
        PostPlace::Route(routes) => stops_of(&mission.map.routes[drawn_route(routes)]),
        PostPlace::Inside => Vec::new(),
    });
    posts.chain([&site.center]).chain(&site.radio).chain(&site.alarm).chain(&site.entries).collect()
}

#[cfg(test)]
mod tests {
    use mission::map::{Point, Position};
    use mission::{Span, kept_mission};

    use super::*;

    /// A man of the herd asks the villagers and the idlers every 60 s.
    const EVERY: Span = Span { low: 60.0, high: 60.0 };

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// Who goes to the radio, whether he is there, and how it stands with the villagers and the idlers.
    struct OnAir {
        works: bool,
        callers: Vec<usize>,
        is_there: Option<bool>,
        villagers: Asked,
        idle: Asked,
    }

    impl Radio for OnAir {
        fn works(&self, _at: &Name) -> bool {
            self.works
        }

        fn callers(&self, group: &Name, at: &Name) -> Vec<usize> {
            assert_eq!((group.as_str(), at.as_str()), ("herd", "log"));
            self.callers.clone()
        }

        fn is_there(&self, man: usize) -> Option<bool> {
            assert!(self.callers.contains(&man), "{man} was not sent");
            self.is_there
        }

        fn group(&self, group: &Name) -> Asked {
            if group.as_str() == "villagers" { self.villagers } else { self.idle }
        }
    }

    fn herd_calls(mission: &mut Mission) -> RollCall {
        let asks = vec![name("villagers"), name("idle")];
        mission.cast.roll_calls = vec![RollCall { caller: name("herd"), at: name("log"), asks, every: EVERY }];
        mission.cast.roll_calls[0].clone()
    }

    struct Camp {
        mission: Mission,
        calls: RollCalls,
        air: OnAir,
    }

    impl Camp {
        fn new() -> Self {
            let mut mission = kept_mission();
            herd_calls(&mut mission);
            let calls = RollCalls::begin(&mission, StoryTime(0), 1);
            let air = OnAir { works: true, callers: vec![7], is_there: Some(true), villagers: Asked::Answers(1), idle: Asked::Answers(4) };
            Self { mission, calls, air }
        }

        /// What is said from second to second, each with its own.
        fn says(&mut self, from: u32, to: u32) -> Vec<(u32, Said)> {
            let mut said = Vec::new();
            for second in from..=to {
                said.extend(self.calls.step(&self.mission, StoryTime(second * 1000), &self.air).into_iter().map(|said| (second, said)));
            }
            said
        }
    }

    fn goes() -> Said {
        Said::GoesTo { man: 7, at: name("log") }
    }

    #[test]
    fn he_goes_to_the_radio_and_asks_one_group_after_another() {
        let mut camp = Camp::new();
        camp.air.is_there = Some(false);
        assert_eq!(camp.says(0, 64), [(60, goes())]);
        camp.air.is_there = Some(true);
        let call = [(65, Said::Asks(7)), (68, Said::Answers(1)), (68, Said::Asks(7)), (71, Said::Answers(4)), (71, Said::Leaves(7))];
        assert_eq!(camp.says(65, 130), call);
        assert_eq!(camp.says(131, 131), [(131, goes())]);
    }

    /// The man is on his way to the radio when the run is kept: the copy has no call under way, and one is made again after
    /// its time. Who was silent is not asked for again.
    #[test]
    fn a_kept_call_rests_and_the_silent_stay_silent() {
        let mut camp = Camp::new();
        camp.air.villagers = Asked::IsSilent;
        camp.says(0, 100);
        camp.air.is_there = Some(false);
        assert_eq!(camp.says(101, 131).last().map(|(_, said)| said.clone()), Some(goes()));
        camp.calls = camp.calls.as_kept(&camp.mission, StoryTime(131_000));
        camp.air.is_there = Some(true);
        assert_eq!(camp.says(132, 190), []);
        let said = camp.says(191, 260);
        assert_eq!(said.first(), Some(&(191, goes())));
        assert!(said.iter().all(|(_, said)| !matches!(said, Said::HearsNothing { .. })), "{said:?}");
    }

    #[test]
    fn a_group_that_does_not_answer_is_missed_once_and_asked_no_more() {
        let mut camp = Camp::new();
        camp.air.villagers = Asked::IsSilent;
        let said = camp.says(0, 100);
        let is_missed = |said: &Said| matches!(said, Said::HearsNothing { man: 7, group, .. } if group.as_str() == "villagers");
        assert_eq!(said.iter().filter(|(_, said)| is_missed(said)).count(), 1);
        assert_eq!(said.last(), Some(&(67, Said::Leaves(7))), "he asks the others too");
        assert_eq!(camp.says(101, 150), [(127, goes()), (128, Said::Asks(7)), (131, Said::Answers(4)), (131, Said::Leaves(7))]);
    }

    #[test]
    fn nobody_asks_for_a_group_that_has_not_come_yet() {
        let mut camp = Camp::new();
        (camp.air.villagers, camp.air.idle) = (Asked::IsNotHere, Asked::IsNotHere);
        assert_eq!(camp.says(0, 90), []);
        camp.air.idle = Asked::Answers(4);
        assert_eq!(camp.says(91, 100), [(91, goes()), (92, Said::Asks(7)), (95, Said::Answers(4)), (95, Said::Leaves(7))]);
    }

    /// The villagers are silent, and nobody hears that when something keeps him on his way or before they should answer.
    #[test]
    fn without_him_at_the_radio_nobody_is_missed() {
        for (is_there, leaves) in [(None, 61), (Some(false), 90)] {
            let mut camp = Camp::new();
            (camp.air.villagers, camp.air.is_there) = (Asked::IsSilent, is_there);
            assert_eq!(camp.says(0, 100), [(60, goes()), (leaves, Said::Leaves(7))]);
        }
        let mut camp = Camp::new();
        camp.air.villagers = Asked::IsSilent;
        assert_eq!(camp.says(0, 62), [(60, goes()), (61, Said::Asks(7))]);
        camp.air.is_there = None;
        assert_eq!(camp.says(63, 100), [(63, Said::Leaves(7))]);
    }

    /// It is cut while he waits for the villagers' answer.
    #[test]
    fn over_a_dead_radio_nobody_calls_and_nobody_is_missed() {
        let mut camp = Camp::new();
        camp.air.villagers = Asked::IsSilent;
        assert_eq!(camp.says(0, 62), [(60, goes()), (61, Said::Asks(7))]);
        camp.air.works = false;
        assert_eq!(camp.says(63, 400), [(63, Said::Leaves(7))]);
    }

    /// The nearest has no way to the radio.
    #[test]
    fn after_a_man_who_does_not_come_another_one_calls() {
        let mut camp = Camp::new();
        (camp.air.callers, camp.air.is_there) = (vec![5, 7], Some(false));
        let goes = |man: usize| Said::GoesTo { man, at: name("log") };
        assert_eq!(camp.says(0, 200), [(60, goes(5)), (90, Said::Leaves(5)), (150, goes(7)), (180, Said::Leaves(7))]);
        assert_eq!(camp.says(201, 400), [], "nobody is left");
    }

    #[test]
    fn a_roll_call_has_its_own_times_whatever_others_there_are() {
        let times = |others: usize| {
            let mut mission = kept_mission();
            let mut call = herd_calls(&mut mission);
            call.every = Span { low: 60.0, high: 90.0 };
            let other = RollCall { caller: name("idle"), asks: vec![name("herd")], ..call.clone() };
            mission.cast.roll_calls = [vec![other; others], vec![call]].concat();
            let RollCalls(calls) = RollCalls::begin(&mission, StoryTime(0), 5);
            let Now::Rests { until } = calls[others].now else { panic!("he rests") };
            until
        };
        assert_eq!(times(0), times(1));
    }

    /// The camp of the numbers has its gate 12.8 m from the radio and its north post 15.8 m, and the road begins at either of them.
    #[test]
    fn a_man_looks_on_the_road_and_not_at_his_own_posts() {
        let places = |road: &[(&str, f64)], life: &str| {
            let mut mission = kept_mission();
            let call = herd_calls(&mut mission);
            let any = mission.map.points[&name("log")];
            let at = mission.map.points[&name("log")].position;
            let point = |away: f64| Point { position: Position { x: at.x + away, ..at }, ..any };
            for &(stop, away) in road.iter().chain(&[("gate", 12.8), ("north", 15.8)]) {
                mission.map.points.insert(name(stop), point(away));
            }
            let mut lodge = mission.map.sites[&name("lodge")].clone();
            let post = lodge.posts[0].clone();
            let posts = ["gate", "north"].map(|at| mission::map::Post { name: name(at), place: PostPlace::Point(name(at)), ..post.clone() });
            lodge.posts = posts.into();
            mission.map.sites.insert(name("lodge"), lodge);
            mission.cast.groups.get_mut(&name("herd")).expect("a herd").life = Some(Routine::Site(name("lodge")));
            let brook = mission.map.routes.get_mut(&name("brook")).expect("a route");
            let Leg::Stop(stop) = brook.way[0].clone() else { panic!("no stop") };
            brook.way = road.iter().map(|(at, _)| Leg::Stop(mission::map::Stop { at: name(at), ..stop.clone() })).collect();
            let places = looked_for_at(&mission, &call, &name(life));
            places.into_iter().map(Name::to_string).collect::<Vec<_>>()
        };
        let by_the_gate = [("gate", 12.8), ("bend", 60.0), ("bridge_far", 110.0), ("mill", 150.0)];
        assert_eq!(places(&by_the_gate, "villagers"), ["bend", "bridge_far"]);
        assert_eq!(places(&[("mill", 90.0), ("well", 45.0), ("north", 15.8)], "villagers"), ["well", "mill"]);
        assert_eq!(places(&[("gate", 12.8), ("bend", 60.0)], "villagers"), ["bend"]);
        assert_eq!(places(&[("gate", 12.8), ("north", 15.8)], "villagers"), ["north"], "it has no other stop");
        assert_eq!(places(&by_the_gate, "idle"), [""; 0], "they live nowhere");
    }
}
