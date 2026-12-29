//! What the server's bots are told of a mission whose people they play: whose knowledge each of them shares, who is a foe of
//! whom, and what each does while nothing is wrong.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use camp_tactics::retreat::Nerve;
use mapdata::Vec3;
use mission::cast::{Cast, Changed, HelpWay, Helps, Routine};
use camp_tactics::Spot;
use camp_tactics::help::Hearing;
use camp_tactics::home::Home;
use mission::encounter::{OrderBack, Refuge, Retreat, Task};
use mission::Metres;
use mission::map::{Leg, Map, NoiseAnswer, Position, Post, PostPlace, Route, Stop, WhenWary};
use mission::shared::{Difficulty, Fight, Profile, Skill};
use mission::story::{Led, Order, Treats};
use mission::words::{Base, Bracket, Enemies, Gun, How, Relation, SkillFrom};
use mission::{Drawn, Mission, Name, Span, Who, drawn_route};

use super::cast::{Walker, on_patrol, pairs, post_of};
use super::entries::APART;
use super::guard::Footing;
use super::men_in_places::MenInPlaces;
use super::posts::{Posts, Stand};
use crate::v026g::bots;
use crate::v026g::bots::side::{Part, Relations, Scope, Side, Treated};
use crate::v026g::bots::tuning::{AlertTuning, LevelTimes, Positive};

/// Whose knowledge the bot at each place of the match shares: his group's, as its people have one alarm and one set of orders. The
/// players are one whole side. `sides`: of the match's places.
pub(crate) fn scopes(cast: &Cast, places: &MenInPlaces, sides: &[Side]) -> Vec<Scope> {
    let men = cast.men();
    let scope = |(place, &side)| match places.man_at(place) {
        Some(man) => scope_of(cast, men[man].group),
        None => Scope::whole(side),
    };
    sides.iter().enumerate().map(scope).collect()
}

/// Whose knowledge the men of this group share.
pub(crate) fn scope_of(cast: &Cast, group: &Name) -> Scope {
    let number = cast.groups.keys().position(|name| name == group).and_then(|number| u8::try_from(number).ok());
    Scope::of(side_of(cast, &cast.groups[group].side), Part::Group(number.expect("one of the cast's groups, and they are few")))
}

/// The bots' side of the mission's side of this name.
pub(crate) fn side_of(cast: &Cast, name: &Name) -> Side {
    Side::of_party(mission_rule::Side::new(cast.side_number(name)).expect("a mission has no more sides than its rule"))
}

/// Where the mission's traps lie that spare a side, each once with every such side.
pub(crate) fn traps_that_spare(mission: &Mission) -> impl Iterator<Item = (Side, Vec3)> {
    mission.traps.values().flat_map(move |trap| {
        let spared = trap.spares.iter().map(|side| side_of(&mission.cast, side));
        spared.flat_map(move |side| trap.at.iter().map(move |point| (side, at(&mission.map, point))))
    })
}

/// Every group of which somebody is in the match, now or later.
pub(crate) fn groups(cast: &Cast) -> BTreeSet<&Name> {
    cast.men().into_iter().map(|man| man.group).collect()
}

/// The sites' bells, each once for every group that lives there, and where it hangs.
pub(crate) fn bells(mission: &Mission) -> Vec<(Scope, Vec3)> {
    let hangs = |group: &Name| {
        let Some(Routine::Site(site)) = &mission.cast.groups[group].life else {
            return None;
        };
        let bell = mission.map.sites[site].alarm.as_ref()?;
        Some((scope_of(&mission.cast, group), at(&mission.map, bell)))
    };
    groups(&mission.cast).into_iter().filter_map(hangs).collect()
}

/// How the sides of a mission stand to each other, where `changed` by its steps and else as it begins. Every side of the
/// cast is in it: whose men have no body yet come into bodies of others, and are foes or friends from the start.
pub(crate) fn relations(cast: &Cast, changed: &Changed) -> Relations {
    let those = |relation: Relation| {
        let pairs = cast.sides.iter().flat_map(|one| cast.sides.iter().map(move |other| [one, other]));
        let are_so = pairs.filter(move |[one, other]| one < other && cast.relation_since(changed, one, other) == relation);
        are_so.map(|pair| pair.map(|side| side_of(cast, side)))
    };
    Relations::with_peace_between(those(Relation::Neutral)).with_allies(those(Relation::Allied))
}

/// The times that the people of this match go by, at its level.
pub(crate) fn times(mission: &Drawn) -> Result<LevelTimes, String> {
    LevelTimes::of(&mission.shared.difficulties[mission.level()])
}

/// Whether a man can go by the times of this level.
pub(super) fn can_go_by(level: &Difficulty) -> Result<(), String> {
    AlertTuning::default().takes(&LevelTimes::of(level)?)
}

/// What the bots go by of each of the mission's people in one match, read of their profiles as the match is made: a mission
/// that gives a number that no man can go by makes no match.
#[derive(Clone, Debug)]
pub(crate) struct BotNumbers(Arc<[(bots::Kind, bots::Follow)]>);

impl BotNumbers {
    /// The error: what no man can go by, with his profile.
    pub(crate) fn of(mission: &Drawn) -> Result<BotNumbers, String> {
        let men = mission.cast.men().into_iter().enumerate();
        let numbers = men.map(|(man, someone)| {
            let both = kind(mission, man).and_then(|kind| Ok((kind, follow_of(profile(mission, man))?)));
            both.map_err(|why| format!("the profile '{}': {why}", someone.person.profile))
        });
        numbers.collect::<Result<_, _>>().map(BotNumbers)
    }

    pub(crate) fn kind(&self, man: usize) -> bots::Kind {
        self.0[man].0
    }

    /// How this man keeps to those whom he follows.
    pub(crate) fn follow(&self, man: usize, told: bots::Told) -> bots::Follow {
        bots::Follow { told, ..self.0[man].1 }
    }
}

/// What the mission's author says of this man's kind: how far he sees, how soon he is sure, whether his group stands on guard, how
/// he holds his post, how well he fights at this match's level and how he turns while calm.
fn kind(mission: &Drawn, man: usize) -> Result<bots::Kind, String> {
    let level = mission.shared.difficulties[mission.level()].skill;
    let friend = mission.cast.groups[mission.cast.men()[man].group].side == mission.cast.players;
    let profile = profile(mission, man);
    let (bracket, dialled) = skill(profile, level, friend);
    let senses = senses_of(profile)?.fighting_in(bracket, dialled);
    let look = &mission.shared.looks[&mission.cast.men()[man].person.look];
    let artefact = look.artefact.map(|artefact| artefact.when);
    let night_vision = mission.cast.groups[mission.cast.men()[man].group].night_vision;
    let kind = senses.fighting_as(friend && profile.fight.spots, profile.fight.grenade_first).wielding(artefact);
    let kind = if friend {
        kind
    } else {
        let (spread, scale) = enemy_shooting(bracket);
        kind.shooting_as(Positive::of(spread), Positive::of(scale))
    };
    Ok(bots::Kind { night_vision, ..kind })
}

/// Aim spread and aim skill scaling for mission enemies by bracket.
/// Leaves friendly mission actors and non-mission bots at `(1.0, 1.0)`.
fn enemy_shooting(bracket: Bracket) -> (f32, f32) {
    match bracket {
        Bracket::Low => (2.0, 0.75),
        Bracket::Mid => (1.7, 0.85),
        Bracket::High => (1.35, 0.95),
    }
}

/// What a profile says of its men at every level alike. The error: what no man can go by; a mission with such a profile is refused as
/// the server starts.
pub(super) fn senses_of(profile: &Profile) -> Result<bots::Kind, String> {
    bots::Kind::of(profile)?.turning_in(profile.calm.turn)
}

/// How a man of this profile keeps to those whom he follows. The error: as for [`senses_of`].
pub(super) fn follow_of(profile: &Profile) -> Result<bots::Follow, String> {
    let usual = bots::Follow::default();
    let metres = |said: Option<mission::Metres>, usual| said.map_or(usual, |said| said.0 as f32);
    let (near_m, far_m) = (metres(profile.follow.near, usual.near_m), metres(profile.follow.far, usual.far_m));
    let wait_beyond_m = metres(profile.follow.wait_beyond, usual.wait_beyond_m);
    let fights_from = if profile.fight.keep_behind { bots::FightsFrom::BehindThem } else { bots::FightsFrom::WhereHeIs };
    let follow = bots::Follow { near_m, far_m, wait_beyond_m, told: bots::Told::ToCome, fights_from };
    if near_m < far_m { Ok(follow) } else { Err(format!("he follows from {near_m} m on, and no further than {far_m} m")) }
}

/// Where the traps lie that this man was told of.
pub(crate) fn traps_told_of(mission: &Mission, man: usize) -> impl Iterator<Item = Position> + '_ {
    let character = mission.cast.men()[man].character.map(|him| him.name.clone());
    let traps = mission.traps.values();
    let told = traps.filter(move |trap| character.as_ref().is_some_and(|name| trap.told.contains(name)));
    told.flat_map(|trap| trap.at.iter().map(|point| mission.map.points[point].position))
}

/// How his enemies treat this man: by his profile, and as the story's steps have said since (`told`, by character). Whoever
/// `carries` the mission's thing is gone for as anybody is.
pub(crate) fn treated(mission: &Mission, man: usize, told: &BTreeMap<Name, Treats>, carries: bool) -> Treated {
    if carries {
        return Treated::default();
    }
    let Fight { unnoticed, chosen_last, .. } = profile(mission, man).fight;
    let character = mission.cast.men()[man].character.map(|character| &character.name);
    let said = character.and_then(|name| told.get(name)).copied().unwrap_or_default();
    Treated { unnoticed: said.unnoticed.unwrap_or(unnoticed), chosen_last: said.chosen_last.unwrap_or(chosen_last) }
}

/// The bracket a man fights in, and whether the mission's dial moves him inside it (`DESIGN.md`, "Which bracket a man fights in"): a
/// skill that his kind takes from its profile stays as it is, and a friend whose kind says none is a middle man who stays so too.
/// Anybody else fights in the level's bracket, one above it if his kind is high and one below it if low.
fn skill(profile: &Profile, level: Bracket, friend: bool) -> (Bracket, bool) {
    match profile.skill {
        Some(Skill { bracket, from: Some(SkillFrom::Profile) }) => (bracket, false),
        None if friend => (Bracket::Mid, false),
        said => {
            let step = said.map_or(1, |said| rank(said.bracket));
            (bracket_of((rank(level) + step).saturating_sub(1)), true)
        }
    }
}

fn rank(bracket: Bracket) -> u8 {
    match bracket {
        Bracket::Low => 0,
        Bracket::Mid => 1,
        Bracket::High => 2,
    }
}

fn bracket_of(rank: u8) -> Bracket {
    match rank {
        0 => Bracket::Low,
        1 => Bracket::Mid,
        _ => Bracket::High,
    }
}

fn profile(mission: &Mission, man: usize) -> &Profile {
    &mission.shared.profiles[&mission.cast.men()[man].person.profile]
}

/// A camp is its ground for so far round its middle, metres: the men of a site keep about that near.
const CAMP_M: f32 = 12.0;

/// Where this encounter has its group give ground to.
pub(crate) fn haven(mission: &Mission, group: &Name, retreat: &Retreat, boss: Option<usize>) -> bots::Haven {
    let ground = match &retreat.to {
        Refuge::Area(area) => ground(&mission.map, area),
        Refuge::Site(site) => Arc::new(bots::Ground::round(at(&mission.map, &mission.map.sites[site].center), CAMP_M)),
    };
    let nerve = match retreat.nerve {
        mission::encounter::Nerve::Quick => Nerve::Quick,
        mission::encounter::Nerve::Steady => Nerve::Steady,
        mission::encounter::Nerve::Stubborn => Nerve::Stubborn,
    };
    log::debug!("The group {group} gives ground to {:?}", retreat.to);
    bots::Haven { ground, nerve, boss }
}

/// The group's man for whose place as its boss the mission has him.
pub(crate) fn boss_of(mission: &Mission, group: &Name) -> Option<usize> {
    let men = mission.cast.men();
    men.iter().position(|man| {
        let is_boss = man.character.and_then(|character| character.prefers.as_ref()).is_some_and(|post| post.as_str() == WhenWary::BOSS);
        man.group == group && is_boss
    })
}

/// The order back of the camp of this group, which goes to `haven`.
pub(crate) fn order_back(mission: &Mission, group: &Name, order: &OrderBack, retreat: &Retreat, haven: bots::Haven) -> bots::Terms {
    let radio_of = |site: &Name| mission.map.sites[site].radio.as_ref();
    let own = match &mission.cast.groups[group].life {
        Some(Routine::Site(site)) => radio_of(site),
        _ => None,
    };
    let other = match &retreat.to {
        Refuge::Site(site) => radio_of(site),
        Refuge::Area(_) => None,
    };
    let radio = own.zip(other).map(|(own, other)| bots::Radio { at: at(&mission.map, own), ends: [own.clone(), other.clone()] });
    let calls = order.calls.iter().map(|called| scope_of(&mission.cast, called)).collect();
    let given_by = match &retreat.to {
        Refuge::Site(site) => master_of(mission, site),
        Refuge::Area(_) => None,
    };
    bots::Terms { after_dead: order.after_dead, report: order.report.duration(), radio, calls, given_by, haven }
}

/// Who gives orders from this site: the boss of the group that holds it.
fn master_of(mission: &Mission, site: &Name) -> Option<usize> {
    let holds = |group: &Name| matches!(&mission.cast.groups[group].life, Some(Routine::Site(held)) if held == site);
    mission.cast.groups.keys().filter(|group| holds(group)).find_map(|group| boss_of(mission, group))
}

/// The group whose men share this knowledge.
pub(crate) fn group_of(cast: &Cast, scope: Scope) -> Option<&Name> {
    groups(cast).into_iter().find(|group| scope_of(cast, group) == scope)
}

/// The groups that do not walk out for a noise from off their site's ground, each with that ground.
pub(crate) fn quiet_grounds(mission: &Mission) -> Vec<(Scope, Arc<bots::Ground>)> {
    let keeps_in = |group: &Name| {
        let Some(Routine::Site(site)) = &mission.cast.groups[group].life else {
            return None;
        };
        let noise = mission.map.sites[site].outside_noise.as_ref().filter(|noise| noise.answer == NoiseAnswer::Wary)?;
        Some((scope_of(&mission.cast, group), ground(&mission.map, &noise.area)))
    };
    groups(&mission.cast).into_iter().filter_map(keeps_in).collect()
}

/// The groups that stay home, each with the ground that is home: round the posts, the radio and the bell of its site.
pub(crate) fn home_grounds(mission: &Mission) -> Vec<(Scope, Arc<bots::Stays>)> {
    let map = &mission.map;
    let home = |group: &Name, own_fight: Metres| {
        let Some(Routine::Site(site)) = &mission.cast.groups[group].life else {
            return None;
        };
        let site = &map.sites[site];
        let own = [Some(&site.center), site.radio.as_ref(), site.alarm.as_ref()];
        let posts = site.posts.iter().flat_map(|post| stops_of(map, post));
        let places: Vec<Spot> = own.into_iter().flatten().map(|point| at(map, point)).chain(posts).map(|place| Spot::new(place.x, place.z)).collect();
        let home = Home::of(&places, own_fight.0 as f32)?;
        Some((scope_of(&mission.cast, group), Arc::new(bots::Stays::new(home, at(map, &site.center).y))))
    };
    mission.cast.groups.iter().filter_map(|(name, group)| home(name, group.stays_home?)).collect()
}

/// Who comes to whose fight, by the mission's cast.
pub(crate) fn helpers(mission: &Mission) -> Vec<(Scope, Scope, camp_tactics::help::Way, u32, Hearing)> {
    let groups = mission.cast.groups.iter();
    let helps = groups.flat_map(|(name, group)| group.helps.iter().map(move |helps| (name, helps)));
    let scoped = |(name, helps): (&Name, &Helps)| {
        let way = match helps.how {
            HelpWay::Flank => camp_tactics::help::Way::Flank,
            HelpWay::Watch => camp_tactics::help::Way::Watch,
        };
        let after_ms = u32::try_from(helps.after.duration().as_millis()).unwrap_or(u32::MAX);
        let hearing = Hearing { far_m: helps.hears.0 as f32, shots: helps.shots as usize };
        (scope_of(&mission.cast, name), scope_of(&mission.cast, &helps.group), way, after_ms, hearing)
    };
    helps.map(scoped).collect()
}

/// The ground of an area of the map.
pub(crate) fn ground(map: &Map, area: &Name) -> Arc<bots::Ground> {
    Arc::new(bots::Ground::of(map, area).unwrap_or_else(|| panic!("the area '{area}' has a point in it")))
}

/// What this order has a man do in a fight. None: it says nothing of it. `goes_at`: what going at somebody is in this match.
pub(crate) fn fight_of(map: &Map, order: &Order, goes_at: &impl Fn(&Who, Option<&Name>) -> bots::Does) -> Option<bots::Does> {
    match order {
        Order::Hold(area) => Some(bots::Does::Holds(ground(map, area))),
        Order::Attack(area) => Some(bots::Does::Attacks(ground(map, area))),
        Order::AttackThem { target, area } => Some(goes_at(target, area.as_ref())),
        Order::Man(_) | Order::Stay { .. } | Order::Follow { .. } | Order::Walk { .. } | Order::CallHelp { .. } | Order::Wreck { .. } | Order::Carry { .. } | Order::Ambush(_) | Order::Hunt(_) => None,
    }
}

/// To go into this ground and fight there.
pub(crate) fn does_attack(ground: bots::Ground) -> bots::Does {
    bots::Does::Attacks(Arc::new(ground))
}

/// To fight inside this ground and not leave it.
pub(crate) fn does_hold(ground: bots::Ground) -> bots::Does {
    bots::Does::Holds(Arc::new(ground))
}

/// What a group does in a fight by these tasks. A mission that asks for more is refused as the server starts ([`super::unmet`]).
pub(crate) fn tasks(map: &Map, tasks: &[Task], goes_at: &impl Fn(&Who, Option<&Name>) -> bots::Does) -> Vec<bots::Task> {
    let does = |order: &Order| match order {
        Order::Man(_) => bots::Does::Keeps,
        Order::CallHelp { at: radio, seconds } => bots::Does::Calls { at: at(map, radio), takes: seconds.duration() },
        other => fight_of(map, other, goes_at).unwrap_or_else(|| unreachable!("a mission with the task {other:?} is refused as the server starts")),
    };
    let most = |count: i64| usize::try_from(count).unwrap_or(usize::MAX);
    tasks.iter().map(|task| bots::Task { does: does(&task.order), most: task.count.map(most) }).collect()
}

/// How this man goes the route before the players: by the order, and by his profile where the order says nothing.
pub(crate) fn lead(mission: &Mission, man: usize, route: &Name, led: &Led, told: bots::Told) -> bots::Lead {
    let usual = bots::Keeps::default();
    let his = profile(mission, man).follow;
    let metres = |said: Option<mission::Metres>, usual| said.map_or(usual, |said| said.0 as f32);
    let wait_beyond_m = metres(led.wait_beyond.or(his.wait_beyond), usual.wait_beyond_m);
    bots::Lead {
        way: way(mission, &mission.map.routes[route], None),
        how: match led.how {
            None => bots::How::Plain,
            Some(How::Cover) => bots::How::Cover,
            Some(How::Quiet) => bots::How::Quiet,
        },
        in_a_fight: match led.enemies {
            None => bots::InAFight::Joins,
            Some(Enemies::Avoid) => bots::InAFight::KeepsOut,
        },
        // Whom he would wait for he is not to leave behind either.
        keeps: bots::Keeps::new(metres(his.ahead, usual.ahead_m), wait_beyond_m),
        told,
    }
}

/// What the life of his group has for this man while nothing is wrong: he walks with his patrol, or holds his post at the group's site,
/// which may be a round. None: it has no place for him. `footing`: how his group lives; `is_free`: the story has
/// given this man no order.
pub(crate) fn duty(
    mission: &Mission,
    posts: &Posts,
    places: &MenInPlaces,
    footing: Footing,
    is_free: impl Fn(usize) -> bool,
    man: usize,
) -> Option<bots::Duty> {
    let (map, calm_stop) = (&mission.map, profile(mission, man).calm.stop);
    if let Some(Walker { patrol, behind }) = on_patrol(mission, is_free)[man] {
        let gap = patrol.gap.unwrap_or(Span { low: APART, high: APART });
        let behind = behind.and_then(|first| Some(bots::Behind { first: places.place_of(first)?, gap }));
        return Some(bots::Duty::Round(round(mission, footing.walks(map, drawn_route(&patrol.routes)), behind, calm_stop)));
    }
    let (post, stand) = post_of(mission, posts, man)?;
    match stand {
        Stand::At(_) => at_post(mission, post, footing, man),
        Stand::Beside(_) => None,
    }
}

/// What this man does at the post that he holds. None: its holder has no body.
pub(crate) fn at_post(mission: &Mission, post: &Post, footing: Footing, man: usize) -> Option<bots::Duty> {
    let map = &mission.map;
    match &post.place {
        PostPlace::Route(routes) => Some(round_of(mission, man, footing, drawn_route(routes), None)),
        PostPlace::Point(point) => Some(bots::Duty::Post(bots::Post { at: at(map, point), looks: sees_from(map, post, point), pace: None, pose: None, seat: None })),
        PostPlace::Inside => None,
    }
}

/// What the second man of a post does, on guard or as one who comes to relieve the first: he goes its round behind the first, who is at
/// the match's place `first`, or stands at the `spot` beside the post's point and looks at what the first sees. None: as for [`at_post`].
pub(crate) fn beside_post(mission: &Mission, post: &Post, footing: Footing, man: usize, first: usize, spot: impl FnOnce(Vec3) -> Vec3) -> Option<bots::Duty> {
    let map = &mission.map;
    match &post.place {
        PostPlace::Route(routes) => Some(round_of(mission, man, footing, drawn_route(routes), Some(first))),
        PostPlace::Point(point) => Some(bots::Duty::Post(bots::Post { at: spot(at(map, point)), looks: sees_from(map, post, point), pace: None, pose: None, seat: None })),
        PostPlace::Inside => None,
    }
}

/// The calm round of a man on the route `route`, or on the one for a group on guard where the route names one. `first`: the
/// match's place of the man behind whom he walks it.
pub(crate) fn round_of(mission: &Mission, man: usize, footing: Footing, route: &Name, first: Option<usize>) -> bots::Duty {
    let (map, calm_stop) = (&mission.map, profile(mission, man).calm.stop);
    let behind = first.map(|first| bots::Behind { first, gap: Span { low: APART, high: APART } });
    bots::Duty::Round(round(mission, footing.walks(map, route), behind, calm_stop))
}

/// Where one is who is at the post: at its point, or at a stop of its round. Nowhere for a post inside.
pub(crate) fn stops_of<'a>(map: &'a Map, post: &'a Post) -> impl Iterator<Item = Vec3> + 'a {
    let points: Vec<&Name> = match &post.place {
        PostPlace::Point(point) => vec![point],
        PostPlace::Route(routes) => {
            let legs = map.routes[drawn_route(routes)].way.iter();
            legs.flat_map(|leg| match leg {
                Leg::Stop(stop) => vec![&stop.at],
                Leg::Fork(ways) => ways.values().flatten().map(|stop| &stop.at).collect(),
            })
            .collect()
        }
        PostPlace::Inside => Vec::new(),
    };
    points.into_iter().map(move |point| at(map, point))
}

/// What a man at this post, which is at `point`, looks at by turns.
fn sees_from(map: &Map, post: &Post, point: &Name) -> Vec<Vec3> {
    let looks: Vec<Vec3> = looks(post).map(|point| at(map, point)).collect();
    if looks.is_empty() { ahead(map, point).into_iter().collect() } else { looks }
}

/// The places of the mates with whom this man walks or sits meanwhile. `is_free`: as for [`duty`].
pub(crate) fn beside(mission: &Mission, posts: &Posts, places: &MenInPlaces, is_free: impl Fn(usize) -> bool, man: usize) -> Vec<usize> {
    let mate = |[one, other]: [usize; 2]| match man {
        man if man == one => places.place_of(other),
        man if man == other => places.place_of(one),
        _ => None,
    };
    pairs(mission, posts, is_free).into_iter().filter_map(mate).collect()
}

/// Where a point is.
pub(crate) fn at(map: &Map, point: &Name) -> Vec3 {
    let position = map.points[point].position;
    Vec3::new(position.x as f32, position.y as f32, position.z as f32)
}

/// What a man at this point has before him, if the map says which way the point looks.
pub(crate) fn ahead(map: &Map, point: &Name) -> Option<Vec3> {
    /// Far enough that a step aside at his post does not turn him, metres.
    const AHEAD_M: f32 = 20.0;
    let yaw = map.points[point].yaw?.0.to_radians() as f32;
    let at = at(map, point);
    Some(Vec3::new(at.x + yaw.sin() * AHEAD_M, at.y, at.z + yaw.cos() * AHEAD_M))
}

/// The calm walk of a route. `calm_stop`: how long a man of his kind stays at a stop that names no time.
fn round(mission: &Mission, route: &Route, behind: Option<bots::Behind>, calm_stop: Option<Span>) -> bots::Round {
    bots::Round { way: way(mission, route, calm_stop), order: route.round, behind }
}

/// The places of a route, one after the other.
pub(crate) fn way_points(map: &Map, route: &Route) -> Vec<Vec3> {
    let stops = route.way.iter().flat_map(|leg| match leg {
        Leg::Stop(stop) => std::slice::from_ref(stop),
        // Where his way forks he takes the first.
        Leg::Fork(ways) => ways.values().next().map_or(&[][..], Vec::as_slice),
    });
    stops.map(|stop| at(map, &stop.at)).collect()
}

/// Where a man stops on a route, how long, and what he does there. `usual_wait`: how long he stays where the route names no time; None:
/// he goes on.
fn way(mission: &Mission, route: &Route, usual_wait: Option<Span>) -> Vec<bots::Leg> {
    let map = &mission.map;
    let stop = |stop: &Stop| {
        let looks = stop.look.iter().map(|point| at(map, point));
        bots::Stop {
            at: at(map, &stop.at),
            wait: stop.wait.or(usual_wait),
            looks: looks.collect(),
            crouches: stop.pose.as_ref().is_some_and(|pose| mission.shared.motions.poses[pose].base == Base::Crouch),
            act: stop.act.clone(),
            meets: stop.meet,
            gun_ready: stop.gun == Some(Gun::Ready),
        }
    };
    let legs = route.way.iter().map(|leg| match leg {
        Leg::Stop(his) => bots::Leg::Stop(stop(his)),
        Leg::Fork(ways) => bots::Leg::Fork(ways.values().map(|way| way.iter().map(stop).collect()).collect()),
    });
    legs.collect()
}

/// What there is to see from a post: the things that he looks at by turns, or the one that he faces.
fn looks(post: &Post) -> impl Iterator<Item = &Name> {
    let faces = post.face.iter().filter(|_| post.look.is_empty());
    post.look.iter().chain(faces)
}

#[cfg(test)]
mod tests {
    use mission::{Degrees, Metres};
    use mission::map::Round;
    use mission::words::OpensFire;
    use mission::kept_mission;

    use super::*;
    use crate::v026g::bots::side::MatchShape;
    use crate::v026g::missions::cast::posts_at_start;
    use crate::v026g::missions::cast::tests::with_a_herd;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// Of a match of these people and two players.
    fn sides(cast: &Cast) -> Vec<Side> {
        let people = cast.men().into_iter().map(|man| mission_rule::Side::new(man.side).expect("a side").team());
        let teams = [0, 0].into_iter().chain(people);
        teams.map(|team| Side::of(MatchShape::Parties, 0, team).expect("a side")).collect()
    }

    #[test]
    fn a_number_that_no_man_can_go_by_makes_no_numbers_for_the_match() {
        let mut mission = kept_mission();
        mission.shared.profiles.values_mut().for_each(|profile| profile.notice = Some(0.0));
        let level = mission.head.difficulties.first().expect("a level").clone();
        let drawn = mission.for_match(&level, 1).expect("a level that it offers").draw(&mut |_, _| 0);
        let why = BotNumbers::of(&drawn).expect_err("no man can go by it");
        assert!(why.starts_with("the profile '") && why.ends_with("notice: 0 is not above nothing"), "{why}");
    }

    #[test]
    fn a_man_is_of_the_kind_that_his_profile_says() {
        let mut mission = with_a_herd(1);
        let men = mission.cast.men();
        let man = men.iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let profile = men[man].person.profile.clone();
        let his = mission.shared.profiles.get_mut(&profile).expect("his profile");
        (his.sight, his.notice, his.starts_wary, his.calm.turn) = (Some(Metres(90.0)), Some(0.7), true, Some(1.5));
        (his.fight.leave_post, his.fight.run_to_alarm) = (Some(Metres(6.0)), false);
        // Only the players' friends spot for them.
        (his.fight.spots, his.fight.grenade_first) = (true, true);
        (his.fight.fire, his.fight.unnoticed, his.fight.chosen_last) = (Some(OpensFire::WithHumans), true, false);
        let level = mission.head.difficulties.first().expect("a level").clone();
        let drawn = mission.for_match(&level, 1).expect("a level that it offers").draw(&mut |_, _| 0);
        let untold = BTreeMap::new();
        assert_eq!(treated(&drawn, man, &untold, false), Treated { unnoticed: true, chosen_last: false });
        // Whoever carries the mission's thing is gone for as anybody is.
        assert_eq!(treated(&drawn, man, &untold, true), Treated::default());
        let his = BotNumbers::of(&drawn).expect("numbers that a man can go by").kind(man);
        assert_eq!((his.ahead_m.map(|ahead| ahead.get()), his.notice.get(), his.starts_wary), (Some(90.0), 0.7, true));
        assert_eq!((his.leaves_post.map(|limit| limit.get()), his.runs_to_alarm, his.fires_with_players), (Some(6.0), false, true));
        assert_eq!((his.spots, his.grenade_first), (false, true));
        assert_eq!(his.calm_turn_s.map(|turn| turn.get()), Some(1.5));
    }

    /// One whom his profile tells to keep behind the players does so in a fight.
    #[test]
    fn keep_behind_has_a_man_who_follows_stay_behind_the_players_in_a_fight() {
        let mut his = kept_mission().shared.profiles.into_values().next().expect("a profile");
        (his.fight, his.follow) = Default::default();
        assert_eq!(follow_of(&his).map(|follow| follow.fights_from), Ok(bots::FightsFrom::WhereHeIs));
        his.fight.keep_behind = true;
        assert_eq!(follow_of(&his).map(|follow| follow.fights_from), Ok(bots::FightsFrom::BehindThem));
    }

    /// The order's word on how far the players may be behind comes before his profile's, and he goes on from no stop without them.
    #[test]
    fn a_man_leads_as_his_order_and_his_profile_say() {
        let mut mission = kept_mission();
        let man = mission.cast.men().iter().position(|man| man.character.is_some_and(|him| him.name.as_str() == "weaver")).expect("a weaver");
        let profile = mission.cast.men()[man].person.profile.clone();
        let mut lead_of = |wait_beyond, how, [ahead, his_wait_beyond]: [Option<f64>; 2]| {
            let his = mission.shared.profiles.get_mut(&profile).expect("his profile");
            (his.follow.ahead, his.follow.wait_beyond) = (ahead.map(Metres), his_wait_beyond.map(Metres));
            let led = Led { who: mission::Who::Humans, wait_beyond, how, enemies: None, listens: true };
            lead(&mission, man, &name("ring"), &led, bots::Told::ToCome)
        };
        for (wait_beyond, his, keeps) in [
            (None, [None, None], [15.0, 25.0]),
            (None, [Some(20.0), Some(30.0)], [20.0, 30.0]),
            (Some(Metres(12.0)), [Some(20.0), Some(30.0)], [12.0, 12.0]),
        ] {
            let lead = lead_of(wait_beyond, None, his);
            assert_eq!(lead.in_a_fight, bots::InAFight::Joins);
            assert_eq!([lead.keeps.ahead_m, lead.keeps.wait_beyond_m], keeps);
        }
        let lead = lead_of(None, Some(How::Cover), [None, None]);
        assert_eq!((lead.how, lead.way.len()), (bots::How::Cover, 2));
        assert!(lead.way.iter().all(|leg| matches!(leg, bots::Leg::Stop(bots::Stop { wait: None, .. }))), "{:?}", lead.way);
    }

    /// The herd and the idle are of one side and still two groups.
    #[test]
    fn a_man_shares_what_he_knows_with_his_group_alone() {
        let mut cast = with_a_herd(2).cast;
        let herd = cast.groups[&name("herd")].people.clone();
        cast.groups.get_mut(&name("idle")).expect("a group").people = herd;
        let scopes = scopes(&cast, &MenInPlaces::behind(2, &cast), &sides(&cast));
        assert_eq!(scopes[..2], [Scope::whole(Side::party(0)); 2], "the players are one whole");
        let men = cast.men();
        assert_eq!(men.iter().filter(|man| man.side != 0).count(), 4);
        for (one, his) in men.iter().zip(&scopes[2..]) {
            assert_ne!(*his, scopes[0], "nobody is told what the players know");
            for (other, theirs) in men.iter().zip(&scopes[2..]) {
                assert_eq!(his == theirs, one.group == other.group, "{} and {}", one.group, other.group);
            }
        }
    }

    #[test]
    fn two_sides_are_foes_unless_the_mission_says_otherwise() {
        let mut cast = with_a_herd(1).cast;
        let [locals, millers] = [0, 1].map(Side::party);
        let relations = |cast: &Cast| relations(cast, &Changed::new());
        let are_foes = |cast: &Cast| relations(cast).foes(locals, millers);
        for (relation, foes, allies) in [(Relation::Hostile, true, false), (Relation::Neutral, false, false), (Relation::Allied, false, true)] {
            cast.relations[0].relation = relation;
            assert_eq!(are_foes(&cast), foes, "{relation:?}");
            assert_eq!(relations(&cast).are_allies(locals, millers), allies, "{relation:?}");
        }
        cast.relations.clear();
        assert!(are_foes(&cast), "two of whom it says nothing");
        let [one, other] = ["locals", "millers"].map(|side| Name::new(side).unwrap());
        let truce = Changed::from([(Cast::pair(&one, &other), Relation::Neutral)]);
        assert!(!super::relations(&cast, &truce).foes(locals, millers), "a step has made a truce");
    }

    /// The lodge has a door at the bridge, a fire at the log and a bed inside, and no post for a fourth. The fire's has nothing to
    /// look at, and the log looks south.
    #[test]
    fn a_man_stands_at_his_post_if_his_group_has_one_for_him() {
        let mission = with_a_herd(4);
        let men = mission.cast.men();
        let first = men.iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let places = MenInPlaces::behind(1, &mission.cast);
        let at = |point: &str| at(&mission.map, &name(point));
        let posts = [0, 1, 2, 3].map(|man| duty(&mission, &posts_at_start(&mission), &places, Footing::Calm, |_| true, first + man));
        let of = |point, looks| Some(bots::Duty::Post(bots::Post { at: at(point), looks, pace: None, pose: None, seat: None }));
        let south = ahead(&mission.map, &name("log")).expect("the log's yaw");
        assert_eq!(posts, [of("bridge", vec![at("room"), at("log")]), of("log", vec![south]), None, None]);
    }

    /// The herd lives at the lodge, whose bell hangs at the tree. The villagers walk and have none.
    #[test]
    fn a_group_has_the_bell_of_its_site() {
        let mission = with_a_herd(2);
        let bell = mission.map.sites[&name("lodge")].alarm.clone().expect("a bell");
        assert_eq!(bells(&mission), [(scope_of(&mission.cast, &name("herd")), at(&mission.map, &bell))]);
        assert_eq!(bells(&kept_mission()), []);
    }

    /// The second of the lodge has a post with nothing to look at.
    #[test]
    fn a_man_with_nothing_to_look_at_looks_the_way_his_point_does() {
        let mut mission = with_a_herd(2);
        let second = 1 + mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let log = at(&mission.map, &name("log"));
        let places = MenInPlaces::behind(1, &mission.cast);
        for (yaw, east, north) in [(0.0, 0.0, 1.0), (90.0, 1.0, 0.0), (180.0, 0.0, -1.0), (270.0, -1.0, 0.0)] {
            mission.map.points.get_mut(&name("log")).expect("a log").yaw = Some(Degrees(yaw));
            let Some(bots::Duty::Post(post)) = duty(&mission, &posts_at_start(&mission), &places, Footing::Calm, |_| true, second) else {
                panic!("he has no post");
            };
            let [look] = post.looks[..] else {
                panic!("he looks at {:?}", post.looks);
            };
            let far = look.distance_xz(log);
            let off = Vec3::new(log.x + east * far, log.y, log.z + north * far).distance_xz(look);
            assert!(far > 5.0 && off < 0.01, "{yaw}: {look:?} from {log:?}");
        }
    }

    /// The villagers walk along the brook, there and back, but for the one whom the story brings.
    #[test]
    fn a_patrol_walks_its_route_each_man_behind_the_one_before_him() {
        let mission = kept_mission();
        let men = mission.cast.men();
        let places = MenInPlaces::behind(2, &mission.cast);
        let place_of = |man: usize| places.place_of(man).expect("a place");
        let first = men.iter().position(|man| man.group.as_str() == "villagers").expect("villagers");
        let round = |man: usize| match duty(&mission, &posts_at_start(&mission), &places, Footing::Calm, |_| true, man) {
            Some(bots::Duty::Round(round)) => round,
            other => panic!("the man {man} does {other:?}"),
        };
        assert_eq!(duty(&mission, &posts_at_start(&mission), &places, Footing::Calm, |_| true, first), None, "the baker");
        let [before, after] = [first + 1, first + 2].map(round);
        let gap = Span { low: 3.0, high: 6.0 };
        assert_eq!((before.behind, after.behind), (None, Some(bots::Behind { first: place_of(first + 1), gap })));
        let mates = [0, 1, 2].map(|man| beside(&mission, &posts_at_start(&mission), &places, |_| true, first + man));
        assert_eq!(mates, [vec![], vec![place_of(first + 2)], vec![place_of(first + 1)]]);
        let is_free = |man| man != first + 1;
        let Some(bots::Duty::Round(alone)) = duty(&mission, &posts_at_start(&mission), &places, Footing::Calm, is_free, first + 2) else {
            panic!("he walks no more")
        };
        assert_eq!(alone, bots::Round { behind: None, ..after.clone() }, "the first is ordered elsewhere");
        assert!([1, 2].iter().all(|man| beside(&mission, &posts_at_start(&mission), &places, is_free, first + man).is_empty()));
        assert_eq!((&before.way, before.order), (&after.way, Round::ThereAndBack));
        let stop = |point: &str, looks: &[&str], act: Option<&str>| {
            let at = |point: &str| at(&mission.map, &name(point));
            let wait = Some(Span { low: 5.0, high: 12.0 });
            let looks = looks.iter().map(|look| at(look)).collect();
            bots::Leg::Stop(bots::Stop { wait, looks, act: act.map(name), ..bots::Stop::bare(at(point)) })
        };
        assert_eq!(before.way, [stop("bridge", &["room"], None), stop("log", &[], Some("look"))]);
        let Some(bots::Duty::Round(on_guard)) = duty(&mission, &posts_at_start(&mission), &places, Footing::OnGuard, |_| true, first + 2) else {
            panic!("he walks no more")
        };
        assert_eq!((on_guard.order, on_guard.behind, on_guard.way.len()), (Round::EitherWay, after.behind, 3), "they walk the loop");
    }

    #[test]
    fn a_man_fights_in_the_levels_bracket_moved_by_his_kind_and_a_skill_of_his_own_stays() {
        let profile = |skill: Option<(Bracket, Option<SkillFrom>)>| {
            let mut profile = kept_mission().shared.profiles.values().next().expect("a profile").clone();
            profile.skill = skill.map(|(bracket, from)| Skill { bracket, from });
            profile
        };
        let of = |kind, level, friend| skill(&profile(kind), level, friend);
        let dialled = |bracket| Some((bracket, Some(SkillFrom::Dial)));
        assert_eq!(of(dialled(Bracket::Mid), Bracket::Mid, false), (Bracket::Mid, true));
        assert_eq!(of(dialled(Bracket::High), Bracket::Mid, false), (Bracket::High, true));
        assert_eq!(of(dialled(Bracket::Low), Bracket::Mid, false), (Bracket::Low, true));
        assert_eq!(of(dialled(Bracket::High), Bracket::High, false), (Bracket::High, true));
        assert_eq!(of(dialled(Bracket::Low), Bracket::Low, false), (Bracket::Low, true));
        assert_eq!(of(Some((Bracket::High, None)), Bracket::Low, false), (Bracket::Mid, true));
        assert_eq!(of(None, Bracket::High, false), (Bracket::High, true));
        assert_eq!(of(Some((Bracket::Low, Some(SkillFrom::Profile))), Bracket::High, false), (Bracket::Low, false));
        assert_eq!(of(None, Bracket::High, true), (Bracket::Mid, false));
    }

    #[test]
    fn mission_enemies_shoot_softer_by_bracket_while_friends_stay_unchanged() {
        let low = enemy_shooting(Bracket::Low);
        let mid = enemy_shooting(Bracket::Mid);
        let high = enemy_shooting(Bracket::High);
        assert!(low.0 > mid.0 && mid.0 > high.0 && high.0 > 1.0, "spreads: {low:?} {mid:?} {high:?}");
        assert!(low.1 < mid.1 && mid.1 < high.1 && high.1 < 1.0, "scales: {low:?} {mid:?} {high:?}");
        let mission = with_a_herd(1);
        let friend = mission.cast.players.clone();
        let enemy_idx = mission.cast.men().iter().position(|man| mission.cast.groups[man.group].side != friend).expect("an enemy");
        let friend_idx = mission.cast.men().iter().position(|man| mission.cast.groups[man.group].side == friend);
        let level = mission.head.difficulties[0].clone();
        let players = mission.head.humans.least as u8;
        let drawn = mission.for_match(&level, players).expect("a match").draw(&mut |_, _| 0);
        let ek = kind(&drawn, enemy_idx).expect("enemy kind");
        assert!(ek.aim_spread.get() > 1.0 && ek.aim_skill_scale.get() < 1.0 && ek.panic_bloom);
        if let Some(friend_idx) = friend_idx {
            let fk = kind(&drawn, friend_idx).expect("friend kind");
            assert_eq!((fk.aim_spread.get(), fk.aim_skill_scale.get(), fk.panic_bloom), (1.0, 1.0, false));
        }
    }

    #[test]
    fn a_stop_that_names_no_time_has_that_of_the_mans_kind() {
        let mut mission = kept_mission();
        let men = mission.cast.men();
        let man = men.iter().position(|man| man.group.as_str() == "villagers").expect("villagers") + 1;
        let his = men[man].person.profile.clone();
        let Some(Routine::Patrol(patrol)) = mission.cast.groups[&name("villagers")].life.clone() else {
            panic!("the villagers do not walk");
        };
        for leg in &mut mission.map.routes.get_mut(&patrol.routes[0]).expect("a route").way {
            if let Leg::Stop(stop) = leg {
                stop.wait = None;
            }
        }
        let places = MenInPlaces::behind(0, &mission.cast);
        let waits = |mission: &Mission| {
            let Some(bots::Duty::Round(round)) = duty(mission, &posts_at_start(mission), &places, Footing::Calm, |_| true, man) else {
                panic!("he walks");
            };
            let wait = |leg: &bots::Leg| match leg {
                bots::Leg::Stop(stop) => stop.wait,
                bots::Leg::Fork(_) => panic!("the route has no fork"),
            };
            round.way.iter().map(wait).collect::<Vec<_>>()
        };
        let time = Span { low: 2.0, high: 3.0 };
        mission.shared.profiles.get_mut(&his).expect("his profile").calm.stop = None;
        assert_eq!(waits(&mission), [None; 2]);
        mission.shared.profiles.get_mut(&his).expect("his profile").calm.stop = Some(time);
        assert_eq!(waits(&mission), [Some(time); 2]);
    }

    #[test]
    fn a_post_can_be_a_round_with_a_fork() {
        let mut mission = with_a_herd(1);
        mission.map.sites.get_mut(&name("lodge")).expect("a lodge").posts[0].place = PostPlace::Route(vec![name("loop")]);
        let man = mission.cast.men().iter().position(|man| man.group.as_str() == "herd").expect("a herd");
        let Some(bots::Duty::Round(round)) = duty(&mission, &posts_at_start(&mission), &MenInPlaces::behind(1, &mission.cast), Footing::Calm, |_| true, man) else {
            panic!("he stands");
        };
        let stops = |leg: &bots::Leg| match leg {
            bots::Leg::Stop(_) => vec![1],
            bots::Leg::Fork(ways) => ways.iter().map(Vec::len).collect(),
        };
        assert_eq!(round.way.iter().map(stops).collect::<Vec<_>>(), [vec![1], vec![2, 1], vec![1]]);
        assert_eq!((round.order, round.behind), (Round::EitherWay, None));
    }

    #[test]
    fn a_man_with_nothing_to_look_at_faces_what_his_post_faces() {
        let mut door = kept_mission().map.sites[&name("lodge")].posts[0].clone();
        assert_eq!(looks(&door).collect::<Vec<_>>(), [&name("room"), &name("log")]);
        door.look.clear();
        assert_eq!(looks(&door).collect::<Vec<_>>(), [&name("room")]);
        door.face = None;
        assert_eq!(looks(&door).count(), 0);
    }
}
