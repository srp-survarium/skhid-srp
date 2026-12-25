//! The same ways before men on watch: the man of a mission's group, with his alarm and his duty, as a match has him. What the alarm does
//! is tested in `tests/watch.rs`; these tables say what a player who sneaks up meets, and are kept (`data/sneak_watch_*.txt`), so that a
//! changed number shows as changed rows.
//!
//! A man alone is walked past while he is calm, after a faint noise that he has just heard where he looks, and while his group is wary.
//! Two men who stand together, and a man on his round, are asked about some of the ways while calm. A try ends when a man is sure of the
//! walker and has told the others of it, when the walker reaches him, or some seconds after the walker's way: a man on watch takes his time
//! to turn, and to set off.

use mission::Span;
use mission::map::Round as Order;
use mission::words::Alert;

use super::*;
use crate::v026g::bots::alert::{Errand, Event, Kind, Noise, Sign, SignKind, Time, Where};
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::plays::duty::Duty;
use crate::v026g::bots::plays::round::{Leg as RoundLeg, Round, Stop};
use crate::v026g::bots::plays::sentry::Post;
use crate::v026g::bots::reflex::WeaponKind;
use crate::v026g::bots::side::{Party, Scope};
use crate::v026g::bots::tuning::{CrewTunings, LevelTimes};
use ways::watch_ways;

/// The second man of a pair.
const MATE: Place = 2;
/// The mate stands so far beside the man, metres.
const BESIDE_M: f32 = 4.0;
/// The man on his round goes so far ahead of his post and back, metres.
const ROUND_M: f32 = 15.0;
/// After his way the walker stands for so long, ms.
const LINGER_WATCH_MS: u32 = 8_000;
/// A man who is sure of the walker has told the others within so long, ms, or the try ends without it.
const TELL_WITHIN_MS: u32 = 4_000;

/// Those of [`ways`] that two men and a man on his round are asked about too.
const COMPANY_WAYS: [&str; 9] = [
    "sprints at his front from 60 m",
    "walks at his front from 60 m",
    "crouch-walks at his front from 60 m",
    "walks across his view at 10 m",
    "walks at his back from 30 m",
    "crouch-walks at his back from 30 m",
    "sprints up beside him, 12 m off",
    "reloads 8 m behind him",
    "fires a silenced gun 15 m behind him",
];

/// How a man is when the walker sets out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Calm,
    /// He has just heard a faint noise where he looks, and has stopped to face it.
    Stirred,
    Wary,
}

/// Whom the walker comes at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Company {
    Alone,
    Pair,
    Round,
}

impl Company {
    fn men(self) -> &'static [Place] {
        match self {
            Self::Alone | Self::Round => &[MAN],
            Self::Pair => &[MAN, MATE],
        }
    }
}

/// What came of a try, each the first time it was so. Once a man is sure, only his telling is still taken down.
#[derive(Clone, Copy, Default)]
struct Met {
    heard: Option<Moment>,
    /// A man's level rose.
    stirs: Option<Moment>,
    /// Of which of them it rose first; of both, if in one poll.
    stirred_first: [bool; 2],
    /// A man set out to look or to search, and so for how many of them.
    goes: Option<Moment>,
    set_out: [bool; 2],
    sure: Option<Moment>,
    /// A man's mates know what he knows: from then on the group fights.
    told: Option<Moment>,
    /// The highest level a man got to.
    highest: Option<Alert>,
    throws: Option<Moment>,
    reached: bool,
}

static WATCH_BASE: OnceLock<Arc<TacticsBase>> = OnceLock::new();

fn group() -> Scope {
    Scope::of_group(Party::numbered(1), 1)
}

/// Where the man at `place` of a `company` stands, or begins his round.
fn stands(way: &Way, company: Company, place: Place, n: u32) -> Vec3 {
    match (company, place) {
        (Company::Pair, MATE) => way.post + Vec3::new(0.0, 0.0, BESIDE_M),
        // Somewhere on his way, by the try.
        (Company::Round, _) => way.post + Vec3::new(ROUND_M * (n * 5 % TRIES) as f32 / TRIES as f32, 0.0, 0.0),
        _ => way.post,
    }
}

/// A walker before a man, or men, on watch.
fn on_watch(way: &Way, chance: Chance, state: State, company: Company) -> Sneak<'_> {
    let n = chance.seed;
    let men = company.men();
    let scopes: Vec<Scope> = std::iter::once(Scope::whole(Side::party(0))).chain(men.iter().map(|_| group())).collect();
    let tunings = CrewTunings::new(Arc::new(Tuning::default()));
    let seats: Vec<Seat> = scopes.iter().map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) }).collect();
    let places = scopes.len();
    let driven: Vec<bool> = (0..places).map(|place| place != WALKER).collect();
    let mode = Mode::Teams(TeamMode::TeamDeathmatch);
    let mut bots = Bots::new_with(n, mode, 0, &scopes, &driven, &vec![None; places], tunings, Trace::none(0));
    bots.keep_watch(&LevelTimes::NORMAL).expect("times to go by");
    bots.map_ready_on(WATCH_BASE.get_or_init(|| bots.base_on(field())).clone());
    bots.tactics.as_mut().expect("the field is ready").leaves = Leaves::hiding(way.hidden);
    bots.sides.iter_mut().for_each(|state| state.cheats = None);
    bots.set_weapons(vec![Some(WeaponKind::Rifle); places]);
    bots.tracker.set_shot_reach_of(WALKER, Some(reach_of(GUN, Muzzle::Own).expect("a row of the table")));

    let mut game = Game::seated(field(), &seats, n.into(), None, None, None);
    let ats = std::iter::once((WALKER, way.start(chance.on_m))).chain(men.iter().map(|&man| (man, stands(way, company, man, n))));
    for (place, at) in ats {
        let body = &mut game.bodies[place];
        (body.node, body.feet) = (field().grid.locate(at, 1.0), at);
        bots.entered(place, true, 0);
    }
    for &man in men {
        let at = stands(way, company, man, n);
        let looks = way.look() + (at - way.post);
        game.bodies[man].yaw = yaw_to(at, looks);
        let duty = if company == Company::Round {
            let far = way.post + Vec3::new(ROUND_M, 0.0, 0.0);
            let beyond = way.post + Vec3::new(ROUND_M + 20.0, 0.0, 0.0);
            let stop = |at, looks| RoundLeg::Stop(Stop { wait: Some(Span { low: 4.0, high: 8.0 }), looks: vec![looks], ..Stop::bare(at) });
            Duty::Round(Round { way: vec![stop(way.post, way.look()), stop(far, beyond)], order: Order::ThereAndBack, behind: None })
        } else {
            Duty::Post(Post { at, looks: vec![looks], pace: None, pose: None, seat: None })
        };
        bots.give_duty(man, Some(duty));
        if state == State::Wary {
            bots.set_kind(man, Kind { starts_wary: true, ..Kind::ANY_MAN });
            bots.enters(man);
        }
    }
    if company == Company::Pair {
        bots.put_beside(MAN, vec![MATE]);
        bots.put_beside(MATE, vec![MAN]);
    }
    let next_world = BEGIN_MS + chance.world_ms - DEFAULT_PVB_WORLD_MS;
    Sneak { bots, game, walker: Walker::new(way), chance, relayed: VecDeque::new(), next_world, clock: 0 }
}

impl Sneak<'_> {
    /// The way begins: each man has his skill and a first think ahead, and is as `state` has him.
    fn begin_watch(&mut self, state: State, company: Company) {
        let skill = Tuning::default().skill.tiers[&SkillBracket::Low].start;
        for (at, &man) in company.men().iter().enumerate() {
            let bot = self.bots.bots[man].as_mut().expect("a man");
            bot.take_skill(LifeSkill::even(skill));
            bot.clocks.next_think = self.clock + (self.chance.think_ms + 200 * at as u32) % 400;
            if state == State::Stirred {
                let time = Time::of_clock(self.clock);
                let me = PlaceView::for_test(man, group().side(), self.game.bodies[man].feet);
                let watch = self.bots.sides.of_mut(group()).features.alert.as_mut().expect("a group on watch");
                let sign = Sign { kind: SignKind::Heard(Noise::Use), at: Where::At(self.walker.way.look()), time };
                bot.features.alert.happens(Event::Sign(sign), time, &me, watch);
            }
        }
    }

    /// Takes down in `met` what is so now for the first time; `was`: each man's level at the last take.
    fn watch_note(&self, company: Company, was: &mut [Alert; 2], met: &mut Met) {
        let apart = company.men().iter().map(|&man| self.game.bodies[WALKER].feet.distance_xz(self.game.bodies[man].feet));
        let moment = Moment { apart_m: apart.fold(f32::INFINITY, f32::min), after_ms: self.clock - BEGIN_MS };
        let first = |known: &mut Option<Moment>, now: bool| {
            if now {
                known.get_or_insert(moment);
            }
        };
        let stirred_before = met.stirs.is_some();
        for (at, &man) in company.men().iter().enumerate() {
            let bot = self.bots.bots[man].as_ref().expect("a man");
            // A man who has told: his gun is free.
            first(&mut met.told, bot.features.alert.has_told());
            if met.sure.is_some_and(|sure| sure.after_ms < moment.after_ms) {
                continue;
            }
            let level = bot.features.alert.level().expect("a man on watch");
            first(&mut met.stirs, level > was[at]);
            met.stirred_first[at] |= !stirred_before && level > was[at];
            was[at] = level;
            met.highest = met.highest.max(Some(level));
            let out = matches!(bot.features.alert.errand(), Some(Errand::GoesTo(_) | Errand::Searches(_)));
            met.set_out[at] |= out;
            first(&mut met.goes, out);
            first(&mut met.heard, bot.memory.tracks().iter().any(|track| track.who == WALKER && track.source == Source::Heard));
            first(&mut met.sure, bot.memory.seen(WALKER, self.clock, self.clock).is_some());
            first(&mut met.throws, bot.reflex.grenades_thrown() > 0);
        }
        met.reached = met.sure.is_none() && moment.apart_m <= melee_distance_m();
    }
}

fn meet(way: &Way, state: State, company: Company, n: u32) -> Met {
    let mut sneak = on_watch(way, Chance::of_try(n), state, company);
    while sneak.clock < BEGIN_MS {
        sneak.step();
    }
    sneak.begin_watch(state, company);
    let level_of = |man: Option<&Bot>| man.expect("a man").features.alert.level().expect("a man on watch");
    let mut was = [Alert::Calm; 2];
    for (at, &man) in company.men().iter().enumerate() {
        was[at] = level_of(sneak.bots.bots[man].as_ref());
    }
    let mut met = Met::default();
    while !met.reached && !is_over(&met, &sneak) {
        sneak.step();
        sneak.watch_note(company, &mut was, &mut met);
    }
    met
}

/// Whether a man is sure and has told or has had his time for it; with nobody sure, whether the walker is through.
fn is_over(met: &Met, sneak: &Sneak) -> bool {
    match met.sure {
        Some(sure) => met.told.is_some() || sneak.clock >= BEGIN_MS + sure.after_ms + TELL_WITHIN_MS,
        None => sneak.walker.is_through(sneak.clock, LINGER_WATCH_MS),
    }
}

/// How many tries got how high, the highest first; calm ones are not told.
fn levels(tries: &[Met]) -> String {
    let all = [Alert::Fighting, Alert::Searching, Alert::Looking, Alert::Suspicious, Alert::Wary];
    let told = all.iter().filter_map(|&level| {
        let count = tries.iter().filter(|met| met.highest == Some(level)).count();
        (count > 0).then(|| format!("{count} {level:?}"))
    });
    let told: Vec<String> = told.collect();
    if told.is_empty() { "-".to_owned() } else { told.join(", ").to_lowercase() }
}

/// Told: in how many tries, how far off the walker was in the middle one, and how long after a man was sure of him the
/// others knew, in the same try: the middle one of those times over the tries that had both. A man may tell of a shot or a
/// mate's fall before anybody sees the walker, and the time is then less than nothing.
fn told_cell(tries: &[Met]) -> String {
    let told = cell(tries.iter().map(|met| met.told), |moment| format!("{:.1} m", moment.apart_m));
    let mut after_sure: Vec<i64> =
        tries.iter().filter_map(|met| Some(i64::from(met.told?.after_ms) - i64::from(met.sure?.after_ms))).collect();
    after_sure.sort_unstable();
    match after_sure.get(after_sure.len() / 2) {
        None => told,
        Some(&ms) => format!("{told}, {:+.1} s", ms as f32 / 1000.0),
    }
}

/// A line of a watch table.
fn watch_line(way: &str, [heard, stirs, goes, sure, told, highest, throws, reached]: [&str; 8]) -> String {
    format!("{way:<62} | {heard:<10} | {stirs:<10} | {goes:<15} | {sure:<18} | {told:<18} | {highest:<26} | {throws:<10} | {reached}\n")
}

fn watch_row(way: &Way, state: State, company: Company) -> String {
    let tries: Vec<Met> = (0..TRIES).map(|n| meet(way, state, company, n)).collect();
    let metres = |moment: Moment| format!("{:.1} m", moment.apart_m);
    // On his round each try begins at another point of it: the time of the middle try by distance says nothing there.
    let sure = |moment: Moment| match company {
        Company::Round => metres(moment),
        Company::Alone | Company::Pair => format!("{}, {:.1} s", metres(moment), moment.after_ms as f32 / 1000.0),
    };
    let both = tries.iter().filter(|met| met.set_out == [true; 2]).count();
    let mut goes = cell(tries.iter().map(|met| met.goes), metres);
    if both > 0 {
        goes = format!("{goes}, {both} both");
    }
    let mut stirs = cell(tries.iter().map(|met| met.stirs), metres);
    if company == Company::Pair {
        let first = |who: [bool; 2]| tries.iter().filter(|met| met.stirred_first == who).count();
        stirs = format!("{stirs}; first {}/{}/{}", first([true, false]), first([false, true]), first([true, true]));
    }
    let reached = match tries.iter().filter(|met| met.reached).count() {
        0 => "-".to_owned(),
        n => n.to_string(),
    };
    watch_line(
        &way.name,
        [
            &cell(tries.iter().map(|met| met.heard), metres),
            &stirs,
            &goes,
            &cell(tries.iter().map(|met| met.sure), sure),
            &told_cell(&tries),
            &levels(&tries),
            &cell(tries.iter().map(|met| met.throws), metres),
            &reached,
        ],
    )
}

const HEAD: &str = "Each way is walked 16 times. `9: 5.5 m`: it was so in 9 of them, and at the middle one the player was 5.5 m off the nearest man.\n\
    The middle one is the middle by that distance, taken for each column by itself.\n\
    Heard: for the first time. Stirs: a man's level rises; `first a/b/c`: of two men, it rose first of the man, of his mate, of both at once.\n\
    Goes: a man sets out to look or to search; `both`: of two men, in so many tries. Sure: a man has him in sight, and how long after the way's begin\n\
    (not told of a man on his round: each try begins at another point of it).\n\
    Told: the others know it, and the man may fire; `+2.2 s`: so long after he was sure, in the same try. Highest: the levels the tries reached before anybody was sure, and as he was.\n\
    Throws: a grenade left a man's hand. Reached: the player came within the reach of a gun's stock before anybody was sure of him.\n";

fn heading() -> String {
    watch_line("the player", ["heard", "stirs", "goes", "sure", "told", "highest", "throws", "reached"])
}

/// A man alone, in one of his states.
fn alone_table(state: State) -> String {
    let how = match state {
        State::Calm => "who is calm",
        State::Stirred => "who has just heard a faint noise where he looks",
        State::Wary => "whose group is wary",
    };
    let mut table = format!("What a player meets before a man of a mission on watch {how}.\n{HEAD}\n{}", heading());
    for way in ways().into_iter().chain(watch_ways()) {
        table += &watch_row(&way, state, Company::Alone);
    }
    table
}

/// Two men who stand together, and a man on his round: both calm. The shots are aimed by where the post is: in the round's
/// rows `him` is the man as he would stand there, not where he walks.
fn company_table() -> String {
    let chosen = || {
        let chosen: Vec<Way> = ways().into_iter().filter(|way| COMPANY_WAYS.contains(&way.name.as_str())).collect();
        assert_eq!(chosen.len(), COMPANY_WAYS.len(), "a way of the company table is no way of the table");
        chosen.into_iter().chain(watch_ways())
    };
    let mut table = format!("What a player meets before two calm men who stand {BESIDE_M} m apart.\n{HEAD}\n{}", heading());
    for way in chosen() {
        table += &watch_row(&way, State::Calm, Company::Pair);
    }
    table += &format!("\nThe same before a calm man who walks {ROUND_M} m ahead of his post and back, a while at each end.\n\n{}", heading());
    for way in chosen() {
        table += &watch_row(&way, State::Calm, Company::Round);
    }
    table
}

#[test]
fn what_a_player_meets_before_a_calm_man_on_watch_is_what_it_was() {
    hold_to_kept(alone_table(State::Calm), "sneak_watch_calm.txt", include_str!("../data/sneak_watch_calm.txt"));
}

#[test]
fn what_a_player_meets_before_a_man_who_has_just_heard_a_noise_is_what_it_was() {
    hold_to_kept(alone_table(State::Stirred), "sneak_watch_stirred.txt", include_str!("../data/sneak_watch_stirred.txt"));
}

#[test]
fn what_a_player_meets_before_a_wary_man_on_watch_is_what_it_was() {
    hold_to_kept(alone_table(State::Wary), "sneak_watch_wary.txt", include_str!("../data/sneak_watch_wary.txt"));
}

#[test]
fn what_a_player_meets_before_a_pair_and_a_man_on_his_round_is_what_it_was() {
    hold_to_kept(company_table(), "sneak_watch_company.txt", include_str!("../data/sneak_watch_company.txt"));
}
