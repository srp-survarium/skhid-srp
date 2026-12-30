//! The men of a mission's group on watch ([`Bots::keep_watch`]): what a player who comes into their sight has of their alarm.

use std::time::Duration;

use std::sync::Arc;

use mission::{Span, Who};
use mission::map::Round as Order;
use mission::words::{Alarm, Alert, Bark, Bracket};
use mission_rule::CalmPace;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::{PlayerInput, WireTime};

use super::alert::{Call, Does, Errand, Event, Ground, Guard, Job, Kind, Known, LastKnown, Noise, Quarry, Shot, Sign, SignKind, Task, Time, Where};
use super::pools::Pools;
use super::geom::yaw_to;
use super::kin::wrap;
use super::objective::{Mode, TeamMode};
use super::plays::duty::{Duty, Told};
use super::plays::lead::{How, Keeps, Lead};
use super::plays::round::{Behind, Leg, Round, Stop};
use super::plays::sentry::Post;
use super::side::{Party, Relations, Scope, Treated};
use super::soak::party_points;
use super::tactics::tests::field_with_solids;
use super::tuning::{CrewTunings, LevelTimes, Metres, Positive};
use super::*;

mod crossing;
mod giving_ground;
mod guided;
mod home;
mod order_back;
mod seen_by_a_friend;

const PLAYER: Place = 0;
/// He looks at the player, 20 m away.
const GUARD: Place = 1;
/// How the games have a calm man go.
const WALKS: Option<CalmPace> = Some(CalmPace::Walk);
/// Nine metres from the guard, he looks at the wall.
const MATE: Place = 2;
/// He looks away from all of them, on the other side of the wall.
const FAR: Place = 3;
/// A second player, if there is one.
const SECOND: Place = 4;
/// Where the player stands: in the guard's sight, or where nobody sees or hears him.
const IN_SIGHT: [f32; 2] = [8.0, 10.0];
const HIDDEN: [f32; 2] = [60.0, 30.0];
/// Where each man stands, and what he looks at, by place.
const STANDS: [[f32; 2]; 4] = [IN_SIGHT, [28.0, 10.0], [36.0, 14.0], [75.0, 10.0]];
const LOOKS: [[f32; 2]; 4] = [IN_SIGHT, IN_SIGHT, [39.0, 14.0], [79.0, 10.0]];
const STARTLE_MS: u32 = 2_000;
/// A mission's dead come back by its story alone: longer than any of these matches lasts.
const NEVER_AGAIN_S: u32 = 3_600;

fn at([x, z]: [f32; 2]) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// The scope of the three men.
fn group() -> Scope {
    Scope::of_group(Party::numbered(1), 1)
}

/// The group of a man of another side.
fn other_group() -> Scope {
    Scope::of_group(Party::numbered(2), 2)
}

/// One match of the three men and a player who only stands there, or two.
struct Match {
    bots: Bots,
    game: Game,
    clock: u32,
    next_world: u32,
    /// Who has come in, by place. No world shows a man before that, and his life begins with the first that does.
    is_in: Vec<bool>,
    /// He stays badly hurt, whatever he does about it.
    badly_hurt: Option<Place>,
    /// So many ms go by at a step.
    step_ms: u32,
}

/// How a [`Match`] begins.
struct Setup {
    mode: Mode,
    player: [f32; 2],
    /// Of the three men: in a whole side nobody goes by an alarm.
    scope: Scope,
    tuning: Tuning,
    /// He comes in later ([`Match::enters`]).
    late: Option<Place>,
    /// He goes with the player.
    friend: Option<Place>,
    /// Where [`SECOND`] stands.
    second: Option<[f32; 2]>,
    /// The field with these solids in it.
    solids: Vec<mapdata::Triangle>,
    seed: u32,
    /// He is of the men's side and a group of his own.
    apart: Option<Place>,
    /// He is a group of another side.
    stranger: Option<Place>,
}

impl Setup {
    fn with_player_at(player: [f32; 2]) -> Self {
        let mode = Mode::Teams(TeamMode::TeamDeathmatch);
        let (scope, tuning) = (group(), Tuning::bench());
        Self { mode, player, scope, tuning, late: None, friend: None, second: None, solids: Vec::new(), seed: 0x7A1, apart: None, stranger: None }
    }

    /// The men are alone: a man who searches looks round, and there is no place out of all their sight.
    fn with_nobody_about() -> Self {
        Self { late: Some(PLAYER), ..Self::with_player_at(HIDDEN) }
    }

    fn begins(self) -> Match {
        let Self { mode, player, scope, tuning, late, friend, second, solids, seed, apart, stranger } = self;
        let mut scopes = vec![Scope::whole(Side::party(0)), scope, scope, scope];
        scopes.extend(second.map(|_| Scope::whole(Side::party(0))));
        if let Some(friend) = friend {
            scopes[friend] = Scope::of_group(Party::numbered(0), 2);
        }
        if let Some(apart) = apart {
            scopes[apart] = Scope::of_group(Party::numbered(1), 2);
        }
        if let Some(stranger) = stranger {
            scopes[stranger] = other_group();
        }
        let tunings = CrewTunings::new(Arc::new(tuning));
        let seats: Vec<Seat> = scopes.iter().map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) }).collect();
        let world = field_with_solids(&solids, |map| map.spawns = party_points(&[(0, 8.0, 10.0), (1, 34.0, 5.0)]));
        let driven: Vec<bool> = (0..scopes.len()).map(|place| ![PLAYER, SECOND].contains(&place)).collect();
        let mut bots = Bots::new_with(seed, mode, 0, &scopes, &driven, &vec![None; scopes.len()], tunings, Trace::none(0));
        let times = LevelTimes { startle_s: Positive::of(STARTLE_MS as f32 / 1000.0), ..LevelTimes::NORMAL };
        bots.keep_watch(&times).expect("times to go by");
        bots.map_ready(world.clone());
        let mut game = Game::seated(world, &seats, 5, None, None, None);
        game.respawn_rule = Some((NEVER_AGAIN_S, 0.0));
        let mut begun = Match { bots, game, clock: 0, next_world: 1_000, is_in: vec![false; scopes.len()], badly_hurt: None, step_ms: 25 };
        for place in (0..4).filter(|&place| Some(place) != late) {
            begun.enters(place, if place == PLAYER { player } else { STANDS[place] });
        }
        if let Some(second) = second {
            begun.comes_in(SECOND, at(second));
        }
        begun
    }
}

impl Match {
    fn with_player_at(player: [f32; 2]) -> Self {
        Setup::with_player_at(player).begins()
    }

    /// He comes into the match there, and that is his post.
    fn enters(&mut self, place: Place, stands: [f32; 2]) {
        let feet = at(stands);
        self.comes_in(place, feet);
        self.game.bodies[place].yaw = yaw_to(feet, at(LOOKS[place]));
        self.bots.give_duty(place, Some(Duty::Post(Post { at: feet, looks: vec![at(LOOKS[place])], pace: None, pose: None, seat: None })));
    }

    fn comes_in(&mut self, place: Place, feet: Vec3) {
        self.stands_at(place, feet);
        self.is_in[place] = true;
        self.bots.entered(place, true, self.clock);
    }

    /// His body is there from now on.
    fn stands_at(&mut self, place: Place, feet: Vec3) {
        let node = self.game.world.grid.locate(feet, 1.0);
        (self.game.bodies[place].feet, self.game.bodies[place].node) = (feet, node);
    }

    /// [`MATE`] stands there from now on and leads the players this way, as the quiet guide. He fires only in a fight of theirs: with a
    /// free hand he would shoot at a guard whom he sees, and that is no quiet way.
    fn leads(&mut self, starts: Vec3, lead: Lead) {
        self.stands_at(MATE, starts);
        self.bots.set_kind(MATE, FIRES_WITH_PLAYERS);
        self.bots.give_duty(MATE, Some(Duty::Lead(lead)));
    }

    /// A step goes by, 25 ms unless the match says otherwise. What this man's hands do in it.
    fn step(&mut self, man: Place) -> u32 {
        self.clock += self.step_ms;
        if let Some(man) = self.badly_hurt {
            self.game.bodies[man].health = 0.1;
        }
        while self.game.tick + TICK_MS <= self.clock {
            self.game.step();
        }
        if self.clock >= self.next_world {
            self.next_world += 1_000;
            let world = self.clock / TICK_MS * TICK_MS - 300;
            if let Some((_, fixes, health, facts)) = self.game.world_at(world) {
                self.bots.received_damage(self.game.received_at(world));
                for (place, hurt) in self.game.hurts_at(world).unwrap_or_default().into_iter().enumerate() {
                    self.bots.hurt(place, hurt);
                    self.bots.hit_kind(place, world);
                }
                let shown = fixes.into_iter().zip(health).enumerate().filter(|&(place, _)| self.is_in[place]);
                for (place, (fix, health)) in shown {
                    self.bots.fixed(place, fix, Some(health));
                }
                self.bots.facts(facts);
            }
        }
        let (made, _) = self.bots.poll(Clock::running(self.clock, 600.0, 900.0));
        for made in &made {
            self.game.take_input(&self.bots, made);
        }
        made.iter().filter(|made| made.place == man).fold(0, |keys, made| keys | made.input.actions)
    }

    fn until(&mut self, clock: u32) {
        while self.clock < clock {
            self.step(GUARD);
        }
    }

    /// The guard has set out to look into a noise, and from now on is kept where no shout of his mate reaches him or comes from.
    fn with_kept_guard() -> Self {
        let mut game = Setup::with_nobody_about().begins();
        game.until(2_000);
        game.senses(GUARD, SignKind::Heard(Noise::QuietShot), [8.0, 32.0]);
        game.until(6_000);
        game
    }

    fn keeps_the_guard_off(&mut self) {
        /// Far from every man of the group and from the place that he went to.
        const OFF: [f32; 2] = [-30.0, 70.0];
        self.game.bodies[GUARD].feet = at(OFF);
        self.step(MATE);
    }

    /// The player kills this man, who stands at `at` then: with a shot that everybody hears, or with none.
    fn kills(&mut self, man: Place, stands: [f32; 2], to: Shot) {
        self.game.bodies[man].feet = at(stands);
        self.bots.give_duty(man, Some(Duty::Post(Post { at: at(stands), looks: vec![at(LOOKS[man])], pace: None, pose: None, seat: None })));
        self.until(self.clock + 1_500);
        if to == Shot::Loud {
            self.player_fires(240.0);
        }
        self.game.kill(man, PLAYER, standin::Kill::Enemy, self.game.tick);
    }

    /// Once, with a gun that is heard this far.
    fn player_fires(&mut self, reach_m: f32) {
        self.bots.set_shot_reach_of(PLAYER, Some(reach_m));
        let fires = PlayerInput { time: WireTime::tick(self.game.tick), rotation: [0; 4], actions: key::FIRE };
        self.bots.input(PLAYER, self.game.tick, 0, &fires);
    }

    /// He has this gun of the game's in his hands, and no other.
    fn holds(&mut self, man: Place, item: &str) {
        let gun = guns::gun(item).expect("a gun of the game data");
        let arms = guns::Arms { primary: (gun, 100), pistol: None, reserve: 100 };
        self.bots.bots[man].as_mut().expect("a bot").reflex.rearm(Box::leak(Box::new(arms)), 100);
    }

    fn known(&self, man: Place) -> Option<Known> {
        self.bots.sides.of(group()).features.alert.as_ref().expect("a watch").known(man)
    }

    /// This man senses a thing at `at_xz`, now.
    fn senses(&mut self, man: Place, kind: SignKind, at_xz: [f32; 2]) {
        let time = Time::of_clock(self.clock);
        self.happens(man, Event::Sign(Sign { kind, at: Where::At(at(at_xz)), time }));
    }

    /// This man makes out the player at `at_xz`: he fights from now on.
    fn makes_out(&mut self, man: Place, at_xz: [f32; 2]) {
        self.happens(man, Event::Enemy(Where::At(at(at_xz))));
    }

    fn happens(&mut self, man: Place, event: Event) {
        let time = Time::of_clock(self.clock);
        let me = PlaceView::for_test(man, group().side(), self.game.bodies[man].feet);
        let watch = self.bots.sides.of_mut(group()).features.alert.as_mut().expect("a group on watch");
        let bot = self.bots.bots[man].as_mut().expect("a bot");
        bot.features.alert.happens(event, time, &me, watch);
    }

    /// The farthest that each of these men gets from where he stands in so many ms.
    fn goes_m(&mut self, men: [Place; 2], ms: u32) -> [f32; 2] {
        let until = self.clock + ms;
        let mut farthest = [0.0_f32; 2];
        while self.clock < until {
            self.step(men[0]);
            for (far, man) in farthest.iter_mut().zip(men) {
                *far = far.max(self.game.bodies[man].feet.distance_xz(at(STANDS[man])));
            }
        }
        farthest
    }

    /// How alert the group is at `now` and how alarmed it ever was, as the story is told.
    fn told_the_story(&self, now: u32) -> (Alert, Alarm) {
        (self.bots.alert_of(FAR, now).expect("a group on watch"), self.bots.was_alarmed(FAR).expect("a group on watch"))
    }

    fn threatened(&self) -> std::collections::BTreeSet<Place> {
        self.bots.threatened(&self.bots.view(&Clock::running(self.clock, 600.0, 900.0)))
    }

    fn level(&self, man: Place) -> Alert {
        self.bots.bots[man].as_ref().and_then(|bot| bot.features.alert.level()).expect("a man on watch")
    }
}

/// From the moment he is sure of the player the guard turns his gun on him for two seconds, stands, and nobody else knows. Then he fires,
/// and his mate, whom his shout reaches, searches: he fights once he sees the player himself. The man behind the wall is out of its reach:
/// the group is raised, and he is wary.
#[test]
fn a_player_has_two_seconds_before_the_guard_fires_and_his_mates_know() {
    const LEGS: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
    let mut game = Match::with_player_at(IN_SIGHT);
    let mut hands = 0;
    while game.level(GUARD) != Alert::Fighting {
        hands |= game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
        assert_eq!(hands & key::FIRE, 0, "at {} ms", game.clock);
    }
    let sure = game.clock;
    while game.clock < sure + STARTLE_MS - 50 {
        assert_eq!(game.step(GUARD) & (key::FIRE | LEGS), 0, "at {} ms, sure since {sure}", game.clock);
        assert_eq!([MATE, FAR].map(|man| game.level(man)), [Alert::Calm; 2], "at {} ms", game.clock);
        assert_eq!(game.told_the_story(game.clock), (Alert::Looking, Alarm::Calm), "at {} ms", game.clock);
    }
    let (mut hands, mut mate_first) = (0, None);
    while game.clock < sure + STARTLE_MS + 1_500 {
        hands |= game.step(GUARD);
        mate_first = mate_first.or(Some(game.level(MATE)).filter(|&level| level != Alert::Calm));
    }
    assert_ne!(hands & key::FIRE, 0, "he does not fire");
    assert_eq!((mate_first, game.level(FAR)), (Some(Alert::Searching), Alert::Wary));
    assert_eq!(game.told_the_story(game.clock), (Alert::Fighting, Alarm::Fighting));
}

/// The guard is stopped quietly inside his two seconds, before the eyes of his mate: of what the guard saw nobody is told, and what the mate
/// then sees and calls out is the mate's own.
#[test]
fn a_man_stopped_inside_his_two_seconds_calls_nothing_and_his_mate_calls_for_himself() {
    let mut game = Match::with_player_at(IN_SIGHT);
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    // His mate turns round from the wall only now: he has no time to be sure of the player before the guard falls.
    game.bots.give_duty(MATE, Some(Duty::Post(Post { at: at(STANDS[MATE]), looks: vec![at(STANDS[GUARD])], pace: None, pose: None, seat: None })));
    game.until(game.clock + STARTLE_MS / 2);
    game.game.kill(GUARD, PLAYER, standin::Kill::Enemy, game.game.tick);
    game.until(game.clock + 15_000);
    let saw: Vec<Place> = game.bots.take_done().iter().filter(|did| did.what == Bark::SawYou).map(|did| did.by).collect();
    assert!(!saw.is_empty() && saw.iter().all(|&by| by == MATE), "{saw:?}");
}

/// What a talk of the story goes by: a body that a foe sees, before he has fired a shot.
#[test]
fn a_man_whom_a_foe_sees_is_threatened() {
    let mut game = Match::with_player_at(IN_SIGHT);
    assert!(game.threatened().is_empty());
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    assert_eq!(game.threatened(), [PLAYER].into());
}

/// Out of everybody's sight: a shot that falls near him threatens him, and one that falls far off does not.
#[test]
fn a_man_near_whom_a_shot_falls_is_threatened() {
    for (near_bang_m, threatened) in [(60.0, true), (0.5, false)] {
        let mut setup = Setup::with_player_at(HIDDEN);
        setup.tuning.alert.hears.near_bang_m = Metres::of(near_bang_m);
        let mut game = setup.begins();
        game.until(2_000);
        assert!(game.threatened().is_empty());
        game.player_fires(240.0);
        game.until(game.clock + 100);
        assert_eq!(game.threatened().contains(&PLAYER), threatened, "a shot's near is {near_bang_m} m");
    }
}

/// From the guard's first glance at the player to his shout, and nothing of his two seconds or of the mate whom he tells.
#[test]
fn the_player_is_told_what_the_guard_who_sees_him_does() {
    let mut game = Match::with_player_at(IN_SIGHT);
    while !game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.features.alert.has_told()) {
        game.step(GUARD);
        assert!(game.clock < 12_000, "he does not tell");
    }
    let done = game.bots.take_done();
    let what: Vec<Bark> = done.iter().map(|did| did.what).collect();
    assert_eq!((what.first(), what.last()), (Some(&Bark::Suspicious), Some(&Bark::SawYou)), "{what:?}");
    assert_eq!(what.iter().filter(|&&what| what == Bark::SawYou).count(), 1);
    assert!(done.iter().all(|did| (did.by, did.caused_by) == (GUARD, Some(PLAYER))), "{done:?}");
    game.game.bodies[PLAYER].health = 1.0;
    game.until(game.clock + 500);
    assert!(game.bots.take_done().iter().all(|did| did.by == GUARD), "a man who was told shows nothing new");
}

/// The guard's post is where `post` is, and he looks at `looks`.
fn posts_the_guard(game: &mut Match, post: [f32; 2], looks: [f32; 2]) {
    let feet = at(post);
    let node = game.game.world.grid.locate(feet, 1.0);
    (game.game.bodies[GUARD].feet, game.game.bodies[GUARD].node) = (feet, node);
    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: feet, looks: vec![at(looks)], pace: None, pose: None, seat: None })));
}

/// What the players are told of a man's doing is told the player who caused it at any distance: so it names him from 47 m as from 20.
#[test]
fn what_a_man_does_about_a_player_far_off_names_the_player() {
    const WHERE: [f32; 2] = [23.0, 32.0];
    let mut game = Match::with_player_at(WHERE);
    posts_the_guard(&mut game, [70.0, 32.0], WHERE);
    while !game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.features.alert.has_told()) {
        game.step(GUARD);
        assert!(game.clock < 20_000, "he does not see the player: {:?}", game.level(GUARD));
    }
    let done: Vec<_> = game.bots.take_done().into_iter().filter(|did| did.by == GUARD).map(|did| (did.what, did.caused_by)).collect();
    assert!(!done.is_empty() && done.iter().all(|&(_, by)| by == Some(PLAYER)), "{done:?}");
}

/// A shot near enough to alarm him is the shooter's doing, and the players read that he searches.
#[test]
fn a_man_whom_a_shot_alarms_is_reported_with_the_shooter() {
    let mut game = Match::with_player_at([20.0, 32.0]);
    posts_the_guard(&mut game, [70.0, 32.0], [79.0, 32.0]);
    game.until(2_000);
    assert_eq!(game.level(GUARD), Alert::Calm);
    game.player_fires(240.0);
    game.until(5_000);
    let done: Vec<_> = game.bots.take_done().into_iter().filter(|did| did.by == GUARD).map(|did| (did.what, did.caused_by)).collect();
    // He may go on to see the shooter: that is the shooter's doing too.
    assert_eq!(done.first(), Some(&(Bark::LostSight, Some(PLAYER))), "{done:?}");
    assert!(done.iter().all(|&(_, by)| by == Some(PLAYER)), "{done:?}");
}

/// Men whom one thing sets searching give up each in his own time: none before the search's shortest, 25 s of the level's 30, none
/// after its longest, 40 s, and not all at once.
#[test]
fn men_who_search_together_give_up_each_in_his_own_time() {
    let men = [GUARD, MATE, FAR];
    // Nobody to find: a man who searches walks far enough to see a player who is in the match, and then searches anew.
    let mut game = Setup { late: Some(PLAYER), ..Setup::with_player_at(HIDDEN) }.begins();
    game.until(2_000);
    for man in men {
        game.senses(man, SignKind::NearBang, STANDS[man]);
    }
    assert_eq!(men.map(|man| game.level(man)), [Alert::Searching; 3]);
    let began = game.clock;
    let mut gave_up = [None; 3];
    while gave_up.contains(&None) {
        game.step(GUARD);
        for (gave_up, man) in gave_up.iter_mut().zip(men) {
            if game.level(man) < Alert::Searching {
                gave_up.get_or_insert(game.clock - began);
            }
        }
        assert!(game.clock < began + 45_000, "{gave_up:?}");
    }
    let mut took = gave_up.map(Option::unwrap_or_default);
    took.sort_unstable();
    assert!(took[0] >= 25_000 && took[2] <= 40_500 && took[2] - took[0] > 500, "{took:?}");
}

/// He goes to a noise that nobody is seen to make, finds nothing and goes back.
#[test]
fn the_players_are_told_that_a_man_goes_to_look_and_that_he_calms_down() {
    const NOISE: [f32; 2] = [24.0, 22.0];
    let mut game = Match::with_player_at(HIDDEN);
    game.until(1_000);
    game.senses(GUARD, SignKind::Heard(Noise::QuietShot), NOISE);
    game.until(5_000);
    while game.level(GUARD) != Alert::Calm {
        game.step(GUARD);
        // The group stays wary for a minute and a half after a look that found nothing.
        assert!(game.clock < 130_000, "he does not calm down: {:?}", game.level(GUARD));
    }
    let done: Vec<_> = game.bots.take_done().into_iter().filter(|did| did.by == GUARD).map(|did| (did.what, did.caused_by)).collect();
    assert_eq!(done, [(Bark::Suspicious, None), (Bark::LostSight, None), (Bark::CalmAgain, None)]);
}

/// The guard finds a man who was killed far from him: that is told to the killer, whom nobody has seen.
#[test]
fn a_body_is_the_doing_of_the_killer() {
    let mut game = Match::with_player_at(HIDDEN);
    game.until(2_000);
    game.kills(MATE, STANDS[MATE], Shot::Quiet);
    // He turns only when it is over: else he sees him fall.
    game.until(game.clock + 2_000);
    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(STANDS[GUARD]), looks: vec![at(STANDS[MATE])], pace: None, pose: None, seat: None })));
    while !game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.features.alert.has_told()) {
        game.step(GUARD);
        assert!(game.clock < 16_000, "he does not find him");
    }
    let done: Vec<_> = game.bots.take_done().into_iter().map(|did| (did.by, did.what, did.caused_by)).collect();
    assert_eq!(done, [Bark::Suspicious, Bark::FoundBody, Bark::LostSight].map(|what| (GUARD, what, Some(PLAYER))));
}

/// A guard who is stopped inside his two seconds has alarmed nobody. With nobody left of the group its alarm goes down as it always does,
/// and that it was raised stays so.
#[test]
fn the_story_hears_of_an_alarm_when_the_group_does_and_of_its_end() {
    let mut game = Match::with_player_at(IN_SIGHT);
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    game.game.kill(GUARD, PLAYER, standin::Kill::Enemy, game.game.tick);
    game.until(game.clock + 1_500);
    let (alert, was_alarmed) = game.told_the_story(game.clock);
    assert!(alert <= Alert::Looking && was_alarmed == Alarm::Calm, "{alert:?}, {was_alarmed:?}");

    let mut game = Match::with_player_at(IN_SIGHT);
    while game.told_the_story(game.clock).1 != Alarm::Fighting {
        game.step(GUARD);
        assert!(game.clock < 12_000, "nobody tells");
    }
    for man in [GUARD, MATE, FAR] {
        game.game.kill(man, PLAYER, standin::Kill::Enemy, game.game.tick);
    }
    game.until(game.clock + 1_500);
    // The group counts on the longest search a man of it may have.
    let later = [0, 50_000].map(|ms| game.told_the_story(game.clock + ms));
    assert_eq!(later, [(Alert::Fighting, Alarm::Fighting), (Alert::Wary, Alarm::Fighting)]);
}

/// The player stands 20 m before the guard.
#[test]
fn a_man_sees_as_far_as_his_kind_does() {
    let level_of = |kind| {
        let mut game = Match::with_player_at(IN_SIGHT);
        game.bots.set_kind(GUARD, kind);
        game.until(8_000);
        game.level(GUARD)
    };
    assert_ne!(level_of(Kind::ANY_MAN), Alert::Calm);
    let short_sighted = Kind { ahead_m: Some(Metres::of(10.0)), ..Kind::ANY_MAN };
    assert_eq!(level_of(short_sighted), Alert::Calm);
}

#[test]
fn a_man_of_a_higher_bracket_fights_better_than_his_mate() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.set_kind(GUARD, Kind::ANY_MAN.fighting_in(Bracket::High, false));
    game.bots.set_kind(MATE, Kind::ANY_MAN.fighting_in(Bracket::Low, false));
    let skill = |man: Place| game.bots.bots[man].as_ref().expect("a bot").skill;
    assert!(skill(GUARD) > skill(MATE), "{} and {}", skill(GUARD), skill(MATE));
}

#[test]
fn a_group_with_a_man_posted_on_guard_is_wary_from_the_start() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.set_kind(FAR, Kind { starts_wary: true, ..Kind::ANY_MAN });
    game.bots.enters(FAR);
    game.until(2_000);
    assert_eq!([GUARD, MATE, FAR].map(|man| game.level(man)), [Alert::Wary; 3]);
}

/// A friend of the players is calm when everybody has stood for a while, and no more as soon as a player fires.
#[test]
fn a_friend_goes_calmly_while_everybody_stands_and_nobody_fights() {
    let mut game = Setup { friend: Some(MATE), ..Setup::with_player_at([12.0, 10.0]) }.begins();
    game.bots.set_kind(MATE, FIRES_WITH_PLAYERS);
    for man in [GUARD, FAR] {
        game.stands_at(man, at([78.0, 1.0]));
        game.bots.give_duty(man, Some(Duty::Post(Post { at: at([78.0, 1.0]), looks: vec![at([79.0, 1.0])], pace: None, pose: None, seat: None })));
    }
    let calm = |game: &Match| game.bots.calm_to_tell().contains(&(MATE, WALKS));
    game.until(1_000);
    assert!(!calm(&game), "they have only just stopped");
    game.until(5_000);
    assert!(calm(&game));
    // He turns to who talks to him.
    game.bots.talks_with(Some((MATE, PLAYER)));
    game.until(game.clock + 2_000);
    let [man, talker] = [MATE, PLAYER].map(|place| game.game.bodies[place].feet);
    assert!(wrap(yaw_to(man, talker) - game.game.bodies[MATE].yaw).abs() < 0.2);
    game.bots.tell_calm(MATE, game.game.tick, WALKS);
    game.player_fires(240.0);
    game.until(game.clock + 500);
    assert!(game.bots.calm_to_tell().contains(&(MATE, None)), "a player beside him has fired");
}

/// His group is on guard as he comes in, before any man of it has thought, and not before that.
#[test]
fn nobody_goes_calmly_in_a_group_with_a_man_posted_on_guard() {
    for (starts_wary, go) in [(false, vec![(GUARD, WALKS), (MATE, WALKS), (FAR, WALKS)]), (true, vec![])] {
        let mut game = Match::with_player_at(HIDDEN);
        game.bots.set_kind(FAR, Kind { starts_wary, ..Kind::ANY_MAN });
        assert_eq!(game.bots.calm_to_tell().len(), 3);
        game.bots.enters(FAR);
        assert_eq!(game.bots.calm_to_tell(), go);
    }
}

/// Another man of the group gets the body of the dead guard: calm, of his own kind and with no duty yet, and his group counts on him.
#[test]
fn the_next_man_of_a_body_has_nothing_of_the_last() {
    let mut game = Match::with_player_at(IN_SIGHT);
    game.bots.set_kind(GUARD, Kind { runs_to_alarm: false, ..Kind::ANY_MAN });
    game.bots.treat(GUARD, Treated { unnoticed: true, ..Treated::default() });
    game.bots.put_beside(GUARD, vec![MATE]);
    game.kills(GUARD, STANDS[GUARD], Shot::Loud);
    game.until(game.clock + 5_000);
    assert_eq!(game.known(GUARD), Some(Known::Dead));

    let kind = Kind { leaves_post: Some(Metres::of(6.0)), ..Kind::ANY_MAN };
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    let profile = bot_profile(1, 1, BotRole::ALL[0], equipment);
    game.bots.takes_away(GUARD);
    let him = Seated { scope: group(), kind, treated: Treated::default(), hides_gun: false, profile: &profile, identity: None, kit: 0, seed: 1 };
    game.bots.seat(GUARD, him).expect("a kit of the game data");
    let bot = game.bots.bots[GUARD].as_ref().expect("a bot");
    assert_eq!((bot.features.alert.kind(), bot.features.alert.level()), (kind, Some(Alert::Calm)));
    assert!(bot.playing.duty.is_none() && bot.playing.beside.is_empty());
    let view = game.bots.view(&Clock::running(game.clock, 600.0, 900.0));
    assert_eq!(view.relations.treated(GUARD), Treated::default());
    assert_eq!(game.known(GUARD), Some(Known::Present));
}

/// The story puts a man's gun out of the picture and gives it back.
#[test]
fn a_man_whose_gun_is_hidden_takes_no_part_until_he_has_it_again() {
    let mut game = a_guard_at_rest();
    let takes_part = |game: &Match| {
        let alert = &game.bots.bots[GUARD].as_ref().expect("a bot").features.alert;
        (!alert.is_unarmed(), alert.man().is_some())
    };
    assert_eq!(takes_part(&game), (true, true));
    game.bots.sees_gun(GUARD, false);
    assert_eq!(takes_part(&game), (false, false), "he holds his fire and stands aside");
    game.bots.sees_gun(GUARD, true);
    assert_eq!(takes_part(&game), (true, true), "he is of his group again");
}

/// The guard with a kit of the game data, calm on his post with nobody about.
fn a_guard_at_rest() -> Match {
    let mut game = Setup::with_nobody_about().begins();
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    let profile = bot_profile(1, 1, BotRole::ALL[0], equipment);
    game.bots.takes_away(GUARD);
    let him = Seated { scope: group(), kind: Kind::ANY_MAN, treated: Treated::default(), hides_gun: false, profile: &profile, identity: None, kit: 0, seed: 1 };
    game.bots.seat(GUARD, him).expect("a kit of the game data");
    game.until(3_000);
    game
}

#[test]
fn a_man_at_rest_can_give_up_his_body_and_one_who_is_hurt_or_has_fired_cannot() {
    let mut game = a_guard_at_rest();
    assert!(game.bots.can_give_up(GUARD, game.clock));
    game.bots.stand_in_pools(GUARD, Pools { head: 0.1, ..Pools::FULL });
    assert!(!game.bots.can_give_up(GUARD, game.clock), "hurt");
    game.bots.stand_in_pools(GUARD, Pools::FULL);
    let bot = game.bots.bots[GUARD].as_mut().expect("a bot");
    let arms = bot.gear.worn().expect("a kit").arms;
    bot.reflex.rearm(arms, bot.gear.life_carried - 1);
    assert!(!game.bots.can_give_up(GUARD, game.clock), "a round short");
}

#[test]
fn a_man_who_fights_or_is_waited_for_keeps_his_body() {
    let mut game = a_guard_at_rest();
    let sign = Sign { kind: SignKind::Heard(Noise::Step), at: Where::At(at(HIDDEN)), time: Time::of_clock(game.clock) };
    game.happens(MATE, Event::Heard { by: GUARD, call: Call::Look(sign) });
    assert!(!game.bots.can_give_up(GUARD, game.clock), "his mate waits to hear of him");
    let mut game = a_guard_at_rest();
    game.makes_out(GUARD, HIDDEN);
    assert!(!game.bots.can_give_up(GUARD, game.clock), "he fights");
}

#[test]
fn who_comes_back_knows_what_he_knew() {
    let mut game = a_guard_at_rest();
    // Something that a man who is new to the match does not know.
    game.happens(GUARD, Event::Group(Guard::WARY_FOR_GOOD));
    let remembered = game.bots.remembers(GUARD).expect("a man of a group");
    let before = game.bots.bots[GUARD].as_ref().expect("a bot").features.alert.man().cloned();
    game.bots.takes_away(GUARD);
    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    let profile = bot_profile(1, 1, BotRole::ALL[0], equipment);
    let him = Seated { scope: group(), kind: Kind::ANY_MAN, treated: Treated::default(), hides_gun: false, profile: &profile, identity: None, kit: 0, seed: 2 };
    game.bots.seat(GUARD, him).expect("a kit of the game data");
    assert_ne!(game.bots.bots[GUARD].as_ref().expect("a bot").features.alert.man().cloned(), before);
    game.bots.recalls(GUARD, remembered);
    assert_eq!(game.bots.bots[GUARD].as_ref().expect("a bot").features.alert.man().cloned(), before);
}

/// A player who stops the guard inside his two seconds has given nothing away: all that his group knows then of its enemies, to the last
/// field, is what it knows on a day without him. (That the guard stands otherwise, and does another thing, his mates may see: it brings
/// their commander's next pass at another time, and nothing else.)
#[test]
fn a_man_who_has_not_told_leaves_his_group_as_if_he_had_seen_nobody() {
    let mut game = Match::with_player_at(IN_SIGHT);
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    let sure = game.clock;
    while game.clock < sure + STARTLE_MS - 50 {
        game.step(GUARD);
    }
    let mut without_him = Match::with_player_at(HIDDEN);
    while without_him.clock < game.clock {
        without_him.step(GUARD);
    }
    assert_eq!(without_him.level(GUARD), Alert::Calm);
    let of_its_enemies = |game: &Match| {
        let state = game.bots.sides.of(group());
        let (knows, features) = (&state.knowledge, &state.features);
        let ground = (&knows.combat.danger, &knows.combat.losses, &knows.combat.region_field.enemy_danger, &knows.combat.flushed_zones);
        let told = (&knows.calls, &knows.enemies, ground, &knows.fights, &knows.orders);
        format!("{:#?}", (told, &features.alert, &features.threat.spots, &state.signals))
    };
    let [knows, as_ever] = [&game, &without_him].map(of_its_enemies);
    let differ: Vec<_> = knows.lines().zip(as_ever.lines()).enumerate().filter(|(_, (one, other))| one != other).take(40).collect();
    assert!(knows == as_ever, "what the group knows differs in the lines {differ:#?}");
}

/// He goes there, looks round for 8 s, finds nothing, and is back at his post. He himself has sensed nobody, and both are told to the player
/// who stirred his mate.
#[test]
fn a_man_sent_to_look_goes_there_and_comes_back() {
    const NOISE: [f32; 2] = [26.0, 24.0];
    let mut game = Match::with_player_at(HIDDEN);
    while game.clock < 2_000 {
        game.step(MATE);
    }
    let sign = Sign { kind: SignKind::Heard(Noise::Step), at: Where::At(at(NOISE)), time: Time::of_clock(2_000) };
    game.bots.bots[MATE].as_mut().expect("a bot").features.alert.send(sign, Some(PLAYER), sign.time);
    let mut comes_near = |place: [f32; 2], within_m: f32, by: u32| {
        while game.game.bodies[MATE].feet.distance_xz(at(place)) > within_m {
            game.step(MATE);
            assert!(game.clock < by, "he is at {:?}, {:?}", game.game.bodies[MATE].feet, game.level(MATE));
        }
        (game.clock, game.level(MATE))
    };
    let (there, level) = comes_near(NOISE, 2.5, 14_000);
    assert_eq!(level, Alert::Looking);
    let (back, level) = comes_near(STANDS[MATE], 1.5, there + 22_000);
    assert!(back > there + 8_000 && level == Alert::Wary, "back after {} ms, {level:?}", back - there);
    let done: Vec<_> = game.bots.take_done().into_iter().filter(|did| did.by == MATE).map(|did| (did.what, did.caused_by)).collect();
    assert_eq!(done, [Bark::LostSight, Bark::CalmAgain].map(|what| (what, Some(PLAYER))));
}

/// The guard goes to look into a noise more than a shout from his mate, finds nothing and calls that out there, where the mate does not
/// hear it. Back at his post he is not missed: the mate searches for nobody.
#[test]
fn a_man_who_found_nothing_beyond_a_shout_is_not_missed_once_he_is_back() {
    // Nearer to the guard than to his mate, so he is the one who goes.
    const NOISE: [f32; 2] = [8.0, 32.0];
    let mut game = Setup::with_nobody_about().begins();
    game.until(2_000);
    game.senses(GUARD, SignKind::Heard(Noise::QuietShot), NOISE);
    let heard = game.clock;
    let mut farthest_m = 0.0_f32;
    while game.clock < heard + 90_000 {
        game.step(MATE);
        farthest_m = farthest_m.max(game.game.bodies[GUARD].feet.distance_xz(at(STANDS[MATE])));
        let (known, level, after) = (game.known(GUARD), game.level(MATE), game.clock - heard);
        assert!(known == Some(Known::Present) && level < Alert::Searching, "{known:?}, {level:?} after {after} ms");
    }
    assert!(farthest_m > 27.0, "he was never out of a shout: {farthest_m} m");
    assert!(game.game.bodies[GUARD].feet.distance_xz(at(STANDS[GUARD])) < 2.0, "he is not back");
}

/// The guard never leaves his post. The player, 20 m away and in his sight, fires: the guard is down where he stands.
#[test]
fn a_guard_who_never_leaves_his_post_gets_down_on_it_when_he_is_shot_at() {
    let mut game = Match::with_player_at(IN_SIGHT);
    game.bots.set_kind(GUARD, Kind { leaves_post: Some(Metres::of(0.0)), ..Kind::ANY_MAN });
    game.until(500);
    game.player_fires(240.0);
    let stops = game.clock + 2_000;
    let mut held = 0;
    while game.clock < stops {
        held |= game.step(GUARD);
    }
    assert!(held & key::CROUCH != 0, "he stays on his feet");
    assert!(game.game.bodies[GUARD].feet.distance_xz(at(STANDS[GUARD])) < 1.0, "he has left his post");
}

/// The same man in a fight of half a minute, unhurt or badly hurt: his reflexes turn him and fire, and walk him nowhere.
#[test]
fn a_man_who_never_leaves_his_post_is_not_walked_off_it_by_his_reflexes() {
    for is_hurt in [false, true] {
        let mut game = Match::with_player_at(IN_SIGHT);
        game.bots.set_kind(GUARD, Kind { leaves_post: Some(Metres::of(0.0)), ..Kind::ANY_MAN });
        game.badly_hurt = is_hurt.then_some(GUARD);
        game.until(500);
        game.player_fires(240.0);
        let stops = game.clock + 30_000;
        let (mut held, mut farthest_m) = (0, 0.0_f32);
        while game.clock < stops {
            held |= game.step(GUARD);
            farthest_m = farthest_m.max(game.game.bodies[GUARD].feet.distance_xz(at(STANDS[GUARD])));
        }
        assert!(held & key::FIRE != 0, "hurt {is_hurt}: there was no fight");
        assert!(farthest_m < 0.5, "hurt {is_hurt}: he went {farthest_m} m from his post");
    }
}

/// The guard goes to look into a noise and is kept far off longer than his mate waits for him, who searches then. He is back at his
/// post as soon as that search begins, or once his mate is on the way: either way the search ends, and nobody else goes on looking.
#[test]
fn a_mate_who_is_back_late_ends_the_search_for_him() {
    for is_on_the_way in [false, true] {
        let mut game = Match::with_kept_guard();
        let gone = game.clock;
        let is_due = |game: &Match| {
            let way_m = game.game.bodies[MATE].feet.distance_xz(at(STANDS[MATE]));
            // The group knows that it misses him once the man who waited has told it.
            let is_missed = game.known(GUARD) == Some(Known::Missed);
            is_missed && game.level(MATE) == Alert::Searching && (!is_on_the_way || way_m > 3.0)
        };
        while !is_due(&game) {
            game.keeps_the_guard_off();
            assert!(game.clock < gone + 120_000, "on the way {is_on_the_way}: nobody searches");
        }
        game.game.bodies[GUARD].feet = at(STANDS[GUARD]);
        let back = game.clock;
        while game.clock < back + 40_000 {
            game.step(MATE);
            let (level, after) = (game.level(MATE), game.clock - back);
            assert!(after < 5_000 || level < Alert::Searching, "on the way {is_on_the_way}: {level:?} after {after} ms");
        }
        assert_eq!(game.known(GUARD), Some(Known::Present), "on the way {is_on_the_way}");
        assert!(game.level(FAR) < Alert::Looking, "on the way {is_on_the_way}: {:?}", game.level(FAR));
        assert!(game.game.bodies[MATE].feet.distance_xz(at(STANDS[MATE])) < 2.0, "on the way {is_on_the_way}: he is not back");
    }
}

/// The guard who never comes back is missed, searched for for the whole of a search, and stays missed.
#[test]
fn a_mate_who_stays_away_is_still_missed() {
    let mut game = Match::with_kept_guard();
    let gone = game.clock;
    let mut searched_ms = 0;
    while game.clock < gone + 150_000 {
        game.keeps_the_guard_off();
        if game.level(MATE) == Alert::Searching {
            searched_ms += 25;
        }
    }
    assert!(searched_ms > 10_000, "searched for {searched_ms} ms");
    assert_eq!(game.known(GUARD), Some(Known::Missed));
}

/// The guard hears no answer from a group that should be 22 m from his mate, or then 10 m farther on. The mate goes there though he leaves
/// his post for 5 m at the most, and says by radio that he goes: the far man stands out of every shout. If he does not come back all miss
/// him; and so they do if he is dead already when he is sent.
#[test]
fn one_man_goes_after_a_group_that_does_not_answer() {
    const PLACES: [[f32; 2]; 2] = [[20.0, 30.0], [10.0, 30.0]];
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Mate {
        Lives,
        DiesOnTheRoad,
        IsDead,
        NeverLeavesHisPost,
    }
    for mate in [Mate::Lives, Mate::DiesOnTheRoad, Mate::IsDead, Mate::NeverLeavesHisPost] {
        let mut game = Setup::with_nobody_about().begins();
        let leaves_post = if mate == Mate::NeverLeavesHisPost { 0.0 } else { 5.0 };
        for man in [MATE, FAR] {
            game.bots.set_kind(man, Kind { leaves_post: Some(Metres::of(leaves_post)), ..Kind::ANY_MAN });
        }
        game.until(2_000);
        if mate == Mate::IsDead {
            // Behind the wall, where nobody finds him first.
            game.kills(MATE, [42.0, 14.0], Shot::Quiet);
        }
        game.bots.hears_no_answer(GUARD, PLACES.map(at).into(), game.clock);
        if mate == Mate::IsDead {
            let sent = game.clock;
            while game.known(MATE) == Some(Known::Present) {
                game.step(GUARD);
                assert!(game.clock < sent + 9_000, "nobody misses him");
            }
            assert_eq!(game.known(MATE), Some(Known::Missed), "he does not set out");
            continue;
        }
        let [mate_m, guard_m] = game.goes_m([MATE, GUARD], 9_000);
        assert_eq!(mate_m > 6.0, mate != Mate::NeverLeavesHisPost, "{mate:?} went {mate_m} m");
        assert!(guard_m < 1.5, "{mate:?}: the guard stays, and went {guard_m} m");
        if mate == Mate::DiesOnTheRoad {
            game.game.kill(MATE, PLAYER, standin::Kill::Enemy, game.game.tick);
        }
        let stops = game.clock + 80_000;
        let mut nearest = PLACES.map(|_| f32::MAX);
        let mut highest = Alert::Calm;
        while game.clock < stops {
            game.step(MATE);
            let feet = game.game.bodies[MATE].feet;
            nearest = [0, 1].map(|nth| nearest[nth].min(feet.distance_xz(at(PLACES[nth]))));
            highest = highest.max(game.bots.bots[FAR].as_ref().and_then(|bot| bot.features.alert.on_watch()).expect("he lives").1);
        }
        assert_eq!(highest, if mate == Mate::DiesOnTheRoad { Alert::Searching } else { Alert::Wary }, "{mate:?}");
        if mate == Mate::Lives {
            assert!(nearest.iter().all(|&near| near <= 2.5), "he has not been everywhere: {nearest:?}");
            assert!(game.game.bodies[MATE].feet.distance_xz(at(STANDS[MATE])) < 2.0, "he is not back");
        }
    }
}

/// The one who was to relieve the guard does not come and is missed. The mate goes where he would have come from, and the guard stays
/// and watches him go. The group is on guard from then on.
#[test]
fn a_man_goes_to_look_for_a_mate_who_does_not_come() {
    const PLACE: [f32; 2] = [10.0, 30.0];
    let mut game = Setup::with_nobody_about().begins();
    game.until(2_000);
    game.bots.misses_a_mate(GUARD, FAR, at(PLACE), 1, game.clock);
    assert_eq!(game.known(FAR), Some(Known::Missed));
    let [mate_m, guard_m] = game.goes_m([MATE, GUARD], 9_000);
    assert!(mate_m > 6.0 && guard_m < 1.5, "{mate_m} m and {guard_m} m");
    assert_eq!(game.level(GUARD), Alert::Suspicious, "he waits to hear of his mate");
    let watch = game.bots.sides.of(group()).features.alert.as_ref().expect("a group on watch");
    assert!(watch.is_on_guard(game.clock + 600_000));
}

/// He hears a noise on his way, looks into that, and goes on to where he was sent.
#[test]
fn a_noise_does_not_take_a_man_off_the_road() {
    const PLACE: [f32; 2] = [10.0, 32.0];
    let mut game = Match::with_player_at(HIDDEN);
    game.until(2_000);
    game.bots.hears_no_answer(GUARD, vec![at(PLACE)], game.clock);
    game.until(5_000);
    game.senses(MATE, SignKind::Heard(Noise::Step), [30.0, 30.0]);
    let away = |game: &Match, place: [f32; 2]| game.game.bodies[MATE].feet.distance_xz(at(place));
    let mut looked = false;
    while away(&game, PLACE) > 2.5 {
        game.step(MATE);
        looked |= away(&game, [30.0, 30.0]) < 2.5;
        assert!(game.clock < 60_000, "he does not go on: {:?}", game.game.bodies[MATE].feet);
    }
    assert!(looked, "he does not look into the noise");
}

/// He has come to the place, and a noise 15 m from there draws him on. If he dies there, unseen, the others miss him all the same.
#[test]
fn a_man_drawn_away_from_where_he_was_sent_is_missed_if_he_dies() {
    const PLACE: [f32; 2] = [20.0, 30.0];
    const NOISE: [f32; 2] = [34.0, 24.0];
    let mut game = Setup::with_nobody_about().begins();
    let away = |game: &Match, place: [f32; 2]| game.game.bodies[MATE].feet.distance_xz(at(place));
    game.until(2_000);
    game.bots.hears_no_answer(GUARD, vec![at(PLACE)], game.clock);
    for place in [PLACE, NOISE] {
        while away(&game, place) > 2.0 {
            game.step(MATE);
            assert!(game.clock < 40_000, "he does not come to {place:?}: {:?}", game.game.bodies[MATE].feet);
        }
        game.until(game.clock + 1_000);
        if place == PLACE {
            game.senses(MATE, SignKind::Heard(Noise::Step), NOISE);
        }
    }
    game.game.kill(MATE, PLAYER, standin::Kill::Enemy, game.game.tick);
    let died = game.clock;
    while game.known(MATE) != Some(Known::Missed) {
        game.step(GUARD);
        assert!(game.clock < died + 80_000, "nobody misses him: {:?}", game.known(MATE));
    }
}

/// He is 22 m from his post at the most when he meets an enemy. The guard, who leaves his post for 5 m else, goes to him as far as that; the
/// far man, who never leaves his, stands to there.
#[test]
fn who_goes_to_a_man_out_there_goes_as_far_as_he_was_sent() {
    const PLACE: [f32; 2] = [20.0, 30.0];
    let mut game = Setup::with_nobody_about().begins();
    for (man, leaves_post) in [(GUARD, 5.0), (FAR, 0.0)] {
        game.bots.set_kind(man, Kind { leaves_post: Some(Metres::of(leaves_post)), ..Kind::ANY_MAN });
    }
    game.until(2_000);
    game.bots.hears_no_answer(GUARD, vec![at(PLACE)], game.clock);
    game.until(5_000);
    game.makes_out(MATE, [12.0, 36.0]);
    let [guard_m, far_m] = game.goes_m([GUARD, FAR], 15_000);
    assert!((15.0..=25.0).contains(&guard_m) && far_m < 1.5, "{guard_m} m and {far_m} m");
}

/// The mate stands 4 m from the radio.
#[test]
fn a_man_goes_to_the_radio_and_back_to_his_post() {
    let mut game = Match::with_player_at(HIDDEN);
    let radio = at([STANDS[MATE][0] - 4.0, STANDS[MATE][1]]);
    game.until(2_000);
    assert_eq!(game.bots.is_at_the_radio(MATE), None);
    game.bots.speaks_at(MATE, Some(radio));
    while game.bots.is_at_the_radio(MATE) != Some(true) {
        game.step(MATE);
        assert!(game.clock < 15_000, "he is at {:?}", game.game.bodies[MATE].feet);
    }
    game.until(game.clock + 6_000);
    assert_eq!(game.bots.is_at_the_radio(MATE), Some(true), "he stays there");
    game.bots.speaks_at(MATE, None);
    game.until(game.clock + 15_000);
    assert!(game.game.bodies[MATE].feet.distance_xz(at(STANDS[MATE])) < 2.0);
}

/// The first noise that was nothing makes the group wary for a while, the second too, and the third for good. It settles to that when the
/// man who looked is back.
#[test]
fn a_noise_draws_nobody_for_ever() {
    const NOISE: [f32; 2] = [24.0, 22.0];
    let mut game = Match::with_player_at(HIDDEN);
    game.until(1_000);
    for noise in 1..=3 {
        game.senses(GUARD, SignKind::Heard(Noise::QuietShot), NOISE);
        assert!(!game.bots.has_settled_on_guard(FAR, game.clock), "he looks");
        let heard = game.clock;
        game.until(heard + 5_000);
        while [GUARD, MATE].iter().any(|&man| game.level(man) > Alert::Wary) {
            game.step(GUARD);
            assert!(game.clock < heard + 45_000, "noise {noise}: they look for ever");
        }
        assert_eq!(game.bots.has_settled_on_guard(FAR, game.clock), noise == 3, "after noise {noise}");
    }
}

/// He tells of a body and dies unseen as he searches, far from his mates. They reckon with him, and do not wait for him to end his search.
#[test]
fn a_group_settles_though_a_man_died_as_he_searched() {
    let mut game = Setup::with_nobody_about().begins();
    game.until(1_000);
    game.senses(FAR, SignKind::Body(MATE), LOOKS[FAR]);
    game.until(1_000 + STARTLE_MS + 500);
    assert_eq!(game.level(FAR), Alert::Searching);
    game.game.kill(FAR, PLAYER, standin::Kill::Enemy, game.game.tick);
    let died = game.clock;
    while !game.bots.has_settled_on_guard(GUARD, game.clock) {
        game.step(GUARD);
        assert!(game.clock < died + 60_000, "it does not settle");
    }
    let counted = [FAR, MATE].map(|man| game.bots.is_counted_on(man));
    assert_eq!(counted, [Some(true), Some(false)], "{:?}", [FAR, MATE].map(|man| game.known(man)));
}

/// Two men hear one noise. One of them goes to look, and the other stays where he is and watches.
#[test]
fn one_man_of_two_goes_to_a_noise_that_both_hear() {
    let mut game = Match::with_player_at(HIDDEN);
    game.goes_m([GUARD, MATE], 2_000);
    for man in [GUARD, MATE] {
        game.senses(man, SignKind::Heard(Noise::QuietShot), [34.0, 24.0]);
    }
    let mut went = game.goes_m([GUARD, MATE], 6_000);
    went.sort_by(f32::total_cmp);
    assert!(went[0] < 1.5 && went[1] > 4.0, "{went:?}");
}

/// His mate died unseen, too far away for the guard to find him. The guard turns to a noise much nearer to where the mate stood, and the
/// group has the mate go: the guard stays. Nobody sets out, and he misses the mate. To a noise nearer to himself he goes, and misses nobody.
#[test]
fn a_mate_who_died_unseen_is_still_chosen_to_go_and_look() {
    const DIES: [f32; 2] = [30.0, 32.0];
    for (noise, goes) in [([36.0, 36.0], false), ([19.0, 19.0], true)] {
        let mut game = Match::with_player_at(HIDDEN);
        game.until(1_000);
        game.kills(MATE, DIES, Shot::Quiet);
        game.until(game.clock + 1_500);
        assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Calm, Some(Known::Present)));
        game.senses(GUARD, SignKind::Heard(Noise::QuietShot), noise);
        let [guard_m, _] = game.goes_m([GUARD, MATE], 7_000);
        assert!(if goes { guard_m > 4.0 } else { guard_m < 1.5 }, "to {noise:?} he goes {guard_m} m");
        game.until(game.clock + 2_500);
        assert_eq!(game.known(MATE) == Some(Known::Present), goes, "{noise:?}");
    }
}

/// A shot from far away draws nobody out: they believe in an enemy, stay at their posts and face the place. To a mate who falls they go.
#[test]
fn a_shot_from_far_away_draws_nobody_from_his_post() {
    for (kind, go) in [(SignKind::ShotAt, false), (SignKind::MateFell(FAR), true)] {
        let mut game = Match::with_player_at(HIDDEN);
        game.goes_m([GUARD, MATE], 2_000);
        game.senses(GUARD, kind, [34.0, 24.0]);
        game.goes_m([GUARD, MATE], STARTLE_MS + 500);
        assert_eq!([GUARD, MATE].map(|man| game.level(man)), [Alert::Searching; 2], "{kind:?}");
        let went = game.goes_m([GUARD, MATE], 8_000);
        assert!(went.iter().all(|&far| if go { far > 4.0 } else { far < 1.5 }), "{kind:?}: {went:?}");
    }
}

const FIRES_WITH_PLAYERS: Kind = Kind { fires_with_players: true, ..Kind::ANY_MAN };

/// A match in which a friend of the player, whom his enemies treat so, stands in the guard's sight, 12 m from him.
fn with_a_friend_in_sight(player: [f32; 2], treated: Treated) -> Match {
    let mut game = Setup { friend: Some(FAR), late: Some(FAR), ..Setup::with_player_at(player) }.begins();
    game.bots.set_kind(FAR, FIRES_WITH_PLAYERS);
    game.bots.treat(FAR, treated);
    game.enters(FAR, [16.0, 13.0]);
    game
}

/// The guard sees the friend, who is the nearer, and the player: what he calls out is of the player.
#[test]
fn a_man_who_sees_a_player_and_his_friend_tells_of_the_player() {
    let mut game = with_a_friend_in_sight(IN_SIGHT, Treated::default());
    let mut saw = Vec::new();
    while saw.is_empty() {
        game.step(GUARD);
        saw.extend(game.bots.take_done().into_iter().filter(|did| did.what == Bark::SawYou && did.by == GUARD));
        assert!(game.clock < 12_000, "he does not tell");
    }
    assert_eq!(saw[0].caused_by, Some(PLAYER));
}

/// Once the guard is after somebody he sees the friend as he sees anybody.
#[test]
fn a_friend_goes_unnoticed_by_a_man_who_is_not_alarmed() {
    let unnoticed = Treated { unnoticed: true, ..Treated::default() };
    // The most he ever is: the two of them may kill each other.
    let level_of = |treated, alarmed: bool| {
        let mut game = with_a_friend_in_sight(HIDDEN, treated);
        // Their lives begin with the first world.
        game.until(1_500);
        if alarmed {
            game.senses(GUARD, SignKind::MateFell(MATE), IN_SIGHT);
        }
        let mut highest = Alert::Calm;
        while game.clock < 8_000 {
            game.step(GUARD);
            highest = highest.max(game.level(GUARD));
        }
        highest
    };
    assert_eq!(level_of(Treated::default(), false), Alert::Fighting);
    assert_eq!(level_of(unnoticed, false), Alert::Calm);
    assert_eq!(level_of(unnoticed, true), Alert::Fighting);
}

/// The friend is nearer to the guard than the player.
#[test]
fn a_man_aims_at_the_player_before_a_friend_who_is_chosen_last() {
    let aims_at = |player, chosen_last| {
        let mut game = with_a_friend_in_sight(player, Treated { chosen_last, ..Treated::default() });
        while game.level(GUARD) != Alert::Fighting {
            game.step(GUARD);
            assert!(game.clock < 8_000, "he sees nobody");
        }
        // Before he fires.
        game.until(game.clock + STARTLE_MS - 100);
        game.bots.bots[GUARD].as_ref().expect("a bot").reflex.target()
    };
    assert_eq!([(IN_SIGHT, false), (IN_SIGHT, true), (HIDDEN, true)].map(|(player, last)| aims_at(player, last)), [Some(FAR), Some(PLAYER), Some(FAR)]);
}

/// He has the guard before him, 9 m away, who looks the other way.
#[test]
fn a_friend_of_the_player_fires_in_his_fight_and_at_nobody_who_has_noticed_nothing() {
    let begins = || {
        let mut game = Setup { friend: Some(MATE), ..Setup::with_player_at(HIDDEN) }.begins();
        game.bots.set_kind(MATE, FIRES_WITH_PLAYERS);
        game.bots.give_duty(MATE, Some(Duty::Post(Post { at: at(STANDS[MATE]), looks: vec![at(STANDS[GUARD])], pace: None, pose: None, seat: None })));
        game
    };
    let fires_within = |game: &mut Match, ms: u32| {
        let until = game.clock + ms;
        std::iter::from_fn(|| (game.clock < until).then(|| game.step(MATE))).any(|keys| keys & key::FIRE != 0)
    };
    let mut game = begins();
    assert!(!fires_within(&mut game, 4_000), "nobody fights");
    game.senses(GUARD, SignKind::MateFell(FAR), [28.0, 6.0]);
    assert_eq!(game.level(GUARD), Alert::Searching);
    assert!(!fires_within(&mut game, STARTLE_MS - 100), "the guard is after somebody, and the player does not fight");

    let mut game = begins();
    game.until(4_000);
    game.player_fires(5.0);
    assert!(!fires_within(&mut game, 3_000), "the guard is calm");
    game.senses(GUARD, SignKind::MateFell(FAR), [28.0, 6.0]);
    assert!(!fires_within(&mut game, STARTLE_MS - 100), "a silenced shot does not start a loud squad fight");

    let mut game = Setup { friend: Some(MATE), ..Setup::with_player_at([95.0, 30.0]) }.begins();
    game.bots.set_kind(MATE, FIRES_WITH_PLAYERS);
    game.bots.give_duty(MATE, Some(Duty::Post(Post { at: at(STANDS[MATE]), looks: vec![at(STANDS[GUARD])], pace: None, pose: None, seat: None })));
    game.until(4_000);
    game.player_fires(240.0);
    assert!(!fires_within(&mut game, 3_000), "the guard is wary, not searching");
    game.senses(GUARD, SignKind::MateFell(FAR), [28.0, 6.0]);
    assert!(fires_within(&mut game, 5_000), "the guard searches in a fight");
}

/// The noise is nearer to the mate, 11 m from his post.
#[test]
fn a_man_goes_to_look_no_further_from_his_post_than_his_kind_does() {
    for (leaves_m, [guard_goes, mate_goes]) in [(None, [false, true]), (Some(12.0), [false, true]), (Some(8.0), [true, false]), (Some(0.0), [true, false])] {
        let mut game = Match::with_player_at(HIDDEN);
        game.bots.set_kind(MATE, Kind { leaves_post: leaves_m.map(Metres::of), ..Kind::ANY_MAN });
        game.goes_m([GUARD, MATE], 2_000);
        for man in [GUARD, MATE] {
            game.senses(man, SignKind::Heard(Noise::QuietShot), [34.0, 25.0]);
        }
        let went = game.goes_m([GUARD, MATE], 6_000);
        assert_eq!(went.map(|far| far > 4.0), [guard_goes, mate_goes], "{leaves_m:?}: {went:?}");
    }
}

/// A mate falls out of sight, 33 m from the guard and 25 m from the other. The guard goes as far as he may and stands there. He runs, and
/// is up to 3 m farther before he has thought of it and stopped.
#[test]
fn a_man_who_comes_to_an_alarm_halts_at_the_limit_of_his_kind_or_holds_his_post() {
    for (kind, from_m, to_m) in [
        (Kind { leaves_post: Some(Metres::of(6.0)), ..Kind::ANY_MAN }, 5.5, 9.0),
        (Kind { leaves_post: Some(Metres::of(0.0)), ..Kind::ANY_MAN }, 0.0, 1.5),
        (Kind { runs_to_alarm: false, ..Kind::ANY_MAN }, 0.0, 1.5),
    ] {
        let mut game = Match::with_player_at(HIDDEN);
        game.bots.set_kind(GUARD, kind);
        game.goes_m([GUARD, MATE], 2_000);
        game.senses(GUARD, SignKind::MateFell(FAR), [10.0, 36.0]);
        game.goes_m([GUARD, MATE], STARTLE_MS + 500);
        let [guard_m, mate_m] = game.goes_m([GUARD, MATE], 10_000);
        assert!((from_m..=to_m).contains(&guard_m) && mate_m > 9.0, "{kind:?}: {guard_m} m, the other {mate_m} m");
    }
}

/// The guard and his mate have this to do from now on.
fn plans(game: &mut Match, does: Does) {
    game.bots.plans(GUARD, vec![Task { does, most: None }]);
}

/// Round the posts of the guard and his mate; the third man stands far off it.
fn yard() -> Ground {
    Ground::round(at([32.0, 12.0]), 9.0)
}

/// An enemy shows 32 m from the guard. Without a plan the guard and his mate go there. Whoever holds the yard stays on it, and the third man,
/// whose post is far off and out of their shout, comes to it once the bell tells him of the enemy.
#[test]
fn a_group_that_holds_a_ground_goes_to_no_trouble_off_it() {
    for (does, stays) in [(Does::Keeps, false), (Does::Holds(yard().into()), true)] {
        // With a player about, the third man would see him on his way and fight him where he stands.
        let mut game = Setup::with_nobody_about().begins();
        plans(&mut game, does);
        game.goes_m([GUARD, MATE], 2_000);
        game.happens(GUARD, Event::Enemy(Where::At(at([10.0, 36.0]))));
        game.happens(FAR, Event::Bell(Where::At(at([10.0, 36.0]))));
        game.goes_m([GUARD, MATE], STARTLE_MS + 500);
        let mut went_off = false;
        for _ in 0..200 {
            game.until(game.clock + 100);
            went_off |= [GUARD, MATE].iter().any(|&man| !yard().has(game.game.bodies[man].feet));
        }
        assert_eq!(went_off, !stays);
        let is_in = |game: &Match| yard().has(game.game.bodies[FAR].feet);
        // The third man's way is long, round the end of the wall: he is given the time of it, and has to be there still a while later.
        if stays {
            let began = game.clock;
            while !is_in(&game) {
                game.until(game.clock + 100);
                assert!(game.clock < began + 20_000, "he is at {:?}", game.game.bodies[FAR].feet);
            }
            game.until(game.clock + 5_000);
        }
        assert_eq!(is_in(&game), stays, "{:?}", game.game.bodies[FAR].feet);
    }
}

/// The player shows himself on the far side and is fired at: nobody who holds the yard runs out after him.
#[test]
fn who_holds_a_ground_fights_on_it() {
    let mut game = Match::with_player_at(IN_SIGHT);
    plans(&mut game, Does::Holds(yard().into()));
    let fires = (0..400).fold(0, |keys, _| keys | game.step(GUARD)) & key::FIRE;
    for _ in 0..200 {
        for man in [GUARD, MATE] {
            let feet = game.game.bodies[man].feet;
            assert!(yard().has(feet), "man {man} is at {feet:?} at {} ms", game.clock);
        }
        game.until(game.clock + 100);
    }
    assert_ne!(fires, 0);
}

#[test]
fn a_man_who_never_leaves_his_post_leaves_it_for_no_ground() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.set_kind(FAR, Kind { leaves_post: Some(Metres::of(0.0)), ..Kind::ANY_MAN });
    plans(&mut game, Does::Holds(yard().into()));
    game.goes_m([FAR, GUARD], 2_000);
    game.happens(FAR, Event::Enemy(Where::At(at([60.0, 36.0]))));
    let [far_m, _] = game.goes_m([FAR, GUARD], 15_000);
    assert!(far_m < 1.5, "{far_m} m");
}

/// Far off the posts of all three.
fn bank() -> Ground {
    Ground::round(at([60.0, 36.0]), 9.0)
}

impl Match {
    /// Time goes until the guard stands on the ground.
    fn until_the_guard_is_on(&mut self, ground: &Ground) {
        let began = self.clock;
        while !ground.has(self.game.bodies[GUARD].feet) {
            self.step(GUARD);
            assert!(self.clock < began + 90_000, "he is at {:?}", self.game.bodies[GUARD].feet);
        }
    }
}

/// Nothing has happened, and his kind leaves its post by 2 m. Once he has been on the ground, a mate off it does not draw him away.
#[test]
fn who_attacks_a_ground_goes_to_it_and_holds_it() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.set_kind(GUARD, Kind { leaves_post: Some(Metres::of(2.0)), ..Kind::ANY_MAN });
    plans(&mut game, Does::Attacks(bank().into()));
    game.until_the_guard_is_on(&bank());
    game.happens(GUARD, Event::Enemy(Where::At(at([10.0, 36.0]))));
    for _ in 0..100 {
        game.until(game.clock + 100);
        let feet = game.game.bodies[GUARD].feet;
        assert!(bank().has(feet), "he is at {feet:?} at {} ms", game.clock);
    }
}

#[test]
fn the_story_s_word_to_a_man_stands_above_the_plan_of_his_group() {
    let mut game = Match::with_player_at(HIDDEN);
    plans(&mut game, Does::Holds(yard().into()));
    game.bots.has_an_order(GUARD, true);
    game.bots.is_told_to(GUARD, Some(Does::Attacks(bank().into())));
    game.until_the_guard_is_on(&bank());
}

/// To go at the player, told that he was there, or told nothing; `otherwise` is attacked until then.
fn goes_at_the_player(told: Option<[f32; 2]>, otherwise: Option<Ground>) -> Does {
    let told = told.map(|place| LastKnown::at(at(place), 0));
    Does::GoesAt(Quarry { of: Who::Humans, foes: vec![PLAYER], told, otherwise: otherwise.map(Arc::new) })
}

/// Where he is said to have been: far from where anybody stands.
const SAID: [f32; 2] = [10.0, 36.0];

fn orders(game: &mut Match, man: Place, does: Does) {
    game.bots.has_an_order(man, true);
    game.bots.is_told_to(man, Some(does));
}

/// The player is elsewhere, and moves on unseen: the guard goes where the story said, and never after him.
#[test]
fn a_man_goes_to_where_they_were_and_not_to_where_they_are() {
    let mut game = Match::with_player_at(HIDDEN);
    orders(&mut game, GUARD, goes_at_the_player(Some(SAID), None));
    game.until_the_guard_is_on(&Ground::round(at(SAID), 9.0));
    let moved = [55.0, 5.0];
    game.stands_at(PLAYER, at(moved));
    for _ in 0..600 {
        game.until(game.clock + 100);
        let feet = game.game.bodies[GUARD].feet;
        assert!(feet.distance_xz(at(moved)) > 20.0, "he is at {feet:?} at {} ms", game.clock);
    }
}

/// The man behind the wall hears no shout of the guard. What the guard has seen and told moves him all the same, for he goes by what
/// his group knows; one whom the order does not name moves nobody.
#[test]
fn what_his_group_has_seen_of_them_moves_a_man_who_goes_at_them() {
    for (foe, comes) in [(PLAYER, true), (SECOND, false)] {
        let mut game = Match::with_player_at(IN_SIGHT);
        let Does::GoesAt(quarry) = goes_at_the_player(Some([60.0, 36.0]), None) else { unreachable!() };
        orders(&mut game, FAR, Does::GoesAt(Quarry { foes: vec![foe], ..quarry }));
        let mut nearest_m = f32::MAX;
        for _ in 0..600 {
            game.until(game.clock + 100);
            nearest_m = nearest_m.min(game.game.bodies[FAR].feet.distance_xz(at(IN_SIGHT)));
        }
        assert_eq!(nearest_m < 12.0, comes, "{nearest_m} m");
    }
}

#[test]
fn who_is_told_nothing_stays_until_he_is_or_attacks_the_area() {
    let mut game = Match::with_player_at(HIDDEN);
    orders(&mut game, GUARD, goes_at_the_player(None, None));
    let [guard_m, _] = game.goes_m([GUARD, MATE], 10_000);
    assert!(guard_m < 1.5, "{guard_m} m");
    orders(&mut game, GUARD, goes_at_the_player(Some(SAID), None));
    game.until_the_guard_is_on(&Ground::round(at(SAID), 9.0));

    let mut game = Match::with_player_at(HIDDEN);
    orders(&mut game, GUARD, goes_at_the_player(None, Some(bank())));
    game.until_the_guard_is_on(&bank());
}

/// The plan would have one man of the three attack: the guard, who has the shortest way, unless he is badly hurt; then his mate, who has the
/// next shortest.
#[test]
fn who_is_badly_hurt_is_not_sent_to_attack() {
    for (hurt, sent) in [(None, GUARD), (Some(GUARD), MATE)] {
        let mut game = Setup::with_nobody_about().begins();
        game.badly_hurt = hurt;
        // His mates know how he is once a world has shown him.
        game.goes_m([GUARD, MATE], 2_000);
        let ground = Ground::round(at([8.0, 24.0]), 9.0);
        game.bots.plans(GUARD, vec![Task { does: Does::Attacks(ground.into()), most: Some(1) }]);
        let farthest_m = game.goes_m([GUARD, MATE], 40_000);
        assert_eq!(farthest_m.map(|far_m| far_m > 5.0), [GUARD, MATE].map(|man| man == sent), "{farthest_m:?}");
    }
}

/// The group's plan has a man call for help over a radio 9 m from the guard, for 6 s.
fn asks_for_help(game: &mut Match) {
    let radio = Does::Calls { at: at([28.0, 19.0]), takes: Duration::from_secs(6) };
    game.bots.plans(GUARD, vec![Task { does: radio, most: Some(1) }]);
}

/// Time goes for up to half a minute, until a man has called. Who did.
fn calls_within_30_s(game: &mut Match) -> Option<Place> {
    let until = game.clock + 30_000;
    while game.clock < until {
        game.step(GUARD);
        if let [man] = game.bots.take_calls()[..] {
            return Some(man);
        }
    }
    None
}

#[test]
fn an_alarmed_group_calls_for_help_once_and_a_calm_one_not() {
    let mut game = Match::with_player_at(HIDDEN);
    asks_for_help(&mut game);
    assert_eq!(calls_within_30_s(&mut game), None);
    let began = game.clock;
    game.happens(GUARD, Event::Enemy(Where::At(at([10.0, 36.0]))));
    assert!(calls_within_30_s(&mut game).is_some());
    assert!(game.clock >= began + 6_000, "after {} ms", game.clock - began);
    assert_eq!(calls_within_30_s(&mut game), None);
}

/// Whoever ran is badly hurt before he is through: a while later another runs in his place.
#[test]
fn another_man_runs_for_help_when_the_first_is_lost() {
    let calls = |hurt: Option<Place>| {
        // A player whom the runner makes out on his way keeps him there, and this is not about that.
        let mut game = Setup::with_nobody_about().begins();
        asks_for_help(&mut game);
        // Told before the first world shows him, he would forget it as his life begins.
        game.goes_m([GUARD, MATE], 2_000);
        game.happens(GUARD, Event::Enemy(Where::At(at([10.0, 36.0]))));
        game.goes_m([GUARD, MATE], STARTLE_MS + 1_000);
        game.badly_hurt = hurt;
        calls_within_30_s(&mut game).expect("a call")
    };
    let first = calls(None);
    assert_ne!(calls(Some(first)), first);
}

/// What the men of the guard's group say of their plan while it is told them.
fn says_of(game: &mut Match, does: Does) -> Vec<Bark> {
    plans(game, does);
    let mut said = Vec::new();
    for _ in 0..100 {
        game.until(game.clock + 100);
        said.extend(game.bots.take_done().into_iter().map(|did| did.what));
    }
    said.retain(|what| matches!(what, Bark::DigsIn | Bark::FallsBack | Bark::Pushes));
    said
}

#[test]
fn a_man_of_the_group_says_each_change_of_its_plan_once() {
    let mut game = Match::with_player_at(HIDDEN);
    // A man's life begins with the first world that shows him: what he is told before that is gone with it.
    game.goes_m([GUARD, MATE], 2_000);
    game.happens(GUARD, Event::Enemy(Where::At(at([10.0, 36.0]))));
    game.goes_m([GUARD, MATE], STARTLE_MS + 500);
    assert_eq!(says_of(&mut game, Does::Holds(yard().into())), [Bark::DigsIn]);
    assert_eq!(says_of(&mut game, Does::Holds(bank().into())), [Bark::FallsBack]);
    assert_eq!(says_of(&mut game, Does::Attacks(yard().into())), [Bark::Pushes]);
}

/// The guard comes in 20 m from his post, further than his kind leaves it, and hears a mate fall behind him.
#[test]
fn a_man_on_the_way_to_his_post_is_not_held_by_how_far_he_leaves_it() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.set_kind(GUARD, Kind { leaves_post: Some(Metres::of(6.0)), ..Kind::ANY_MAN });
    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(IN_SIGHT), looks: Vec::new(), pace: None, pose: None, seat: None })));
    game.goes_m([GUARD, MATE], 1_000);
    let comes_from = game.game.bodies[GUARD].feet;
    game.senses(GUARD, SignKind::MateFell(FAR), [28.0, 36.0]);
    game.goes_m([GUARD, MATE], STARTLE_MS + 5_000);
    let goes_m = game.game.bodies[GUARD].feet.distance_xz(comes_from);
    assert!(goes_m > 4.0, "{goes_m} m");
}

/// He has told, and has the player before him: he fires once the games show him calm no more.
#[test]
fn nobody_fires_whom_the_games_still_show_calm() {
    let mut game = Match::with_player_at(IN_SIGHT);
    game.bots.tell_calm(GUARD, 0, WALKS);
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    let told = game.clock + STARTLE_MS;
    while game.clock < told + 1_500 {
        assert_eq!(game.step(GUARD) & key::FIRE, 0, "at {} ms", game.clock);
    }
    game.bots.tell_calm(GUARD, game.clock + 500, None);
    while game.step(GUARD) & key::FIRE == 0 {
        assert!(game.clock < told + 4_000, "he does not fire");
    }
}

/// The games hear of a man only what they do not have of him yet. A man with a pistol goes calmly as one with a rifle does.
#[test]
fn a_man_with_a_pistol_goes_calmly_too_and_each_is_told_once() {
    let mut game = Match::with_player_at(HIDDEN);
    for (man, item) in [(GUARD, "ak_74m"), (MATE, "tt_33"), (FAR, "ak_74m")] {
        game.holds(man, item);
    }
    assert_eq!(game.bots.calm_to_tell(), [(GUARD, WALKS), (MATE, WALKS), (FAR, WALKS)]);
    game.bots.tell_calm(GUARD, 400, WALKS);
    game.bots.tell_calm(FAR, 400, WALKS);
    assert_eq!(game.bots.calm_to_tell(), [(MATE, WALKS)]);
    game.bots.tell_calm(MATE, 400, WALKS);
    assert_eq!(game.bots.calm_to_tell(), []);
}

/// He falls 9 m behind the guard's back, to a gun that nobody hears. For his group he is at his post until the guard turns and finds him:
/// it is wary then, and nobody is after an enemy whom nobody has seen.
#[test]
fn a_man_who_dies_unnoticed_is_missed_by_nobody_until_he_is_found() {
    let mut game = Match::with_player_at(HIDDEN);
    game.until(2_000);
    game.kills(MATE, STANDS[MATE], Shot::Quiet);
    game.until(8_000);
    assert_eq!((game.level(GUARD), game.level(FAR), game.known(MATE)), (Alert::Calm, Alert::Calm, Some(Known::Present)));

    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(STANDS[GUARD]), looks: vec![at(STANDS[MATE])], pace: None, pose: None, seat: None })));
    while game.level(GUARD) == Alert::Calm {
        game.step(GUARD);
        assert!(game.clock < 14_000, "he does not find him");
    }
    assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Searching, Some(Known::Present)), "he has not told yet");
    game.until(game.clock + STARTLE_MS + 1_000);
    assert_eq!((game.level(GUARD), game.level(FAR), game.known(MATE)), (Alert::Searching, Alert::Wary, Some(Known::Dead)));
}

/// The same with the mission's word that the two are together: 5 s later the guard misses him, and says so once his two seconds are over.
#[test]
fn a_man_who_dies_unnoticed_is_missed_by_the_mate_he_was_with() {
    let mut game = Match::with_player_at(HIDDEN);
    game.bots.put_beside(GUARD, vec![MATE]);
    game.until(2_000);
    game.kills(MATE, STANDS[MATE], Shot::Quiet);
    let died = game.clock;
    game.until(died + 2_900);
    assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Calm, Some(Known::Present)));
    game.until(died + 4_500);
    assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Searching, Some(Known::Present)), "he has not told yet");
    while game.known(MATE) == Some(Known::Present) {
        game.step(GUARD);
        assert!(game.clock < died + 10_000, "he does not say it");
    }
    game.until(game.clock + 500);
    assert_eq!(game.level(FAR), Alert::Wary);
}

/// The guard walks behind his mate and is away at a noise when the mate dies far from him. Back at his round he has nobody to follow, and
/// misses him.
#[test]
fn a_man_who_comes_back_to_a_dead_mates_round_misses_him() {
    const NOISE: [f32; 2] = [24.0, 22.0];
    let mut game = Match::with_player_at(HIDDEN);
    let stop = |xz| Leg::Stop(Stop::bare(at(xz)));
    let behind = Some(Behind { first: MATE, gap: Span { low: 1.0, high: 3.0 } });
    let round = Round { way: vec![stop(STANDS[GUARD]), stop([20.0, 8.0])], order: Order::OneWay, behind };
    game.bots.give_duty(GUARD, Some(Duty::Round(round)));
    game.bots.put_beside(GUARD, vec![MATE]);
    game.until(2_000);
    game.senses(GUARD, SignKind::Heard(Noise::QuietShot), NOISE);
    game.kills(MATE, [58.0, 24.0], Shot::Quiet);
    game.until(game.clock + 3_000);
    assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Looking, Some(Known::Present)));
    while game.known(MATE) == Some(Known::Present) {
        game.step(GUARD);
        assert!(game.clock < 50_000, "he waits for him for ever");
    }
    assert_eq!(game.known(MATE), Some(Known::Missed));
}

/// The guard fights, and a mate dies quietly behind the wall. A minute after all that a man of the group comes in there, in hearing of both:
/// his group is on its guard for good, and he goes after nobody. He looks at the wall, and the player is behind him.
#[test]
fn a_man_who_comes_in_after_a_fight_goes_after_nobody() {
    let mut game = Setup { late: Some(FAR), ..Setup::with_player_at(IN_SIGHT) }.begins();
    while !game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.features.alert.has_told()) {
        game.step(GUARD);
        game.game.bodies[PLAYER].health = 1.0;
        assert!(game.clock < 12_000, "he does not fight");
    }
    let hidden = at(HIDDEN);
    (game.game.bodies[PLAYER].feet, game.game.bodies[PLAYER].node) = (hidden, game.game.world.grid.locate(hidden, 1.0));
    game.kills(MATE, [37.0, 14.0], Shot::Quiet);
    game.until(75_000);
    game.enters(FAR, [43.0, 14.0]);
    // As he comes in. Turning round he would look at the player.
    game.bots.give_duty(FAR, Some(Duty::Post(Post { at: at([43.0, 14.0]), looks: vec![at([41.0, 14.0])], pace: None, pose: None, seat: None })));
    while game.clock < 80_000 {
        game.step(FAR);
        assert!(game.level(FAR) <= Alert::Wary, "{:?} at {} ms", game.level(FAR), game.clock);
    }
    assert_eq!(game.level(FAR), Alert::Wary);
}

/// He hears somebody 13 m away again and again, has his frags, and throws at whatever he hears. On his guard he throws none.
#[test]
fn nobody_throws_at_a_sound_before_his_group_is_alarmed() {
    const HEARD: [f32; 2] = [36.0, 27.0];
    for (is_alarmed, throws) in [(false, false), (true, true)] {
        let mut tuning = Tuning::bench();
        tuning.skill.tactics = None;
        tuning.aim.combat.grenade_track_chance = 1.0;
        let mut game = Setup { tuning, ..Setup::with_player_at(HIDDEN) }.begins();
        game.until(2_000);
        if is_alarmed {
            game.senses(MATE, SignKind::ShotAt, HEARD);
        }
        for second in 0..20 {
            let time = game.clock;
            let sound = know::Percept { who: PLAYER, at: at(HEARD), error_m: 0.0, time, source: know::Source::Heard, busy: false };
            let bot = game.bots.bots[MATE].as_mut().expect("a bot");
            bot.memory.update(&[sound], time, |_| 300, 3_000, 20_000);
            game.until(3_000 + second * 1_000);
        }
        let thrown = game.bots.bots[MATE].as_ref().expect("a bot").reflex.grenades_thrown();
        assert_eq!(thrown > 0, throws, "{thrown} thrown, alarmed: {is_alarmed}");
    }
}

/// His mate hears his cry and goes to look for whoever did it, once he has told. A loud shot tells everybody at once.
#[test]
fn a_man_who_dies_beside_a_mate_or_to_a_loud_gun_is_known_to_be_dead() {
    let beside_the_guard = [30.5, 11.0];
    let mut cries = Match::with_player_at(HIDDEN);
    cries.until(2_000);
    cries.kills(MATE, beside_the_guard, Shot::Quiet);
    cries.until(cries.clock + 1_500);
    assert_eq!((cries.level(GUARD), cries.known(MATE)), (Alert::Searching, Some(Known::Present)));
    cries.until(cries.clock + STARTLE_MS + 1_000);
    assert_eq!((cries.level(FAR), cries.known(MATE)), (Alert::Wary, Some(Known::Dead)));

    let mut bangs = Match::with_player_at(HIDDEN);
    bangs.until(2_000);
    bangs.kills(MATE, STANDS[MATE], Shot::Loud);
    bangs.until(bangs.clock + 1_500);
    assert_eq!(bangs.known(MATE), Some(Known::Dead));
}

/// A man is hit from out of his sight. Nobody hears of it before his two seconds are over. Then the guard, whom his shout reaches,
/// searches, and the man behind the wall is wary with the group.
#[test]
fn a_man_who_is_hit_tells_it_after_his_two_seconds() {
    let mut game = Match::with_player_at(HIDDEN);
    game.until(2_000);
    let mate = &mut game.game.bodies[MATE];
    (mate.health, mate.last_hit, mate.received) = (0.6, game.game.tick, mate.received + 1.0);
    while game.level(MATE) != Alert::Fighting {
        game.step(MATE);
        assert!(game.clock < 5_000, "he does not feel it");
    }
    let hit = game.clock;
    let others = |game: &Match| [GUARD, FAR].map(|man| game.level(man));
    game.until(hit + 300);
    assert_eq!(others(&game), [Alert::Calm; 2]);
    game.until(hit + 1_350);
    assert_eq!(others(&game), [Alert::Searching, Alert::Wary]);
}

/// Whether the guard, who has fought the player for a moment, still looks for him two seconds after he dies: before the guard's eyes, or
/// behind the wall two seconds after he ran there.
fn is_looked_for(scope: Scope, dies_in_sight: bool) -> bool {
    let mut game = Setup { scope, ..Setup::with_player_at(IN_SIGHT) }.begins();
    // Nobody's shot hurts him: he is to live until the end.
    game.game.flank_only = Some(PLAYER);
    let has_track = |game: &Match| game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.memory.tracks().iter().any(|track| track.who == PLAYER));
    game.until(6_000);
    if !dies_in_sight {
        let hidden = at(HIDDEN);
        (game.game.bodies[PLAYER].feet, game.game.bodies[PLAYER].node) = (hidden, game.game.world.grid.locate(hidden, 1.0));
        game.until(game.clock + 3_000);
    }
    let tracks = |game: &Match| game.bots.bots[GUARD].as_ref().map(|bot| bot.memory.tracks().to_vec());
    let lives = [PLAYER, GUARD].map(|place| game.game.bodies[place].alive);
    assert!(has_track(&game), "he does not know of the player at {} ms: {scope:?}, {lives:?}, {:?}", game.clock, tracks(&game));
    game.game.kill(PLAYER, PLAYER, standin::Kill::Own, game.game.tick);
    game.until(game.clock + 2_000);
    has_track(&game)
}

/// A whole side reads of a foe's death wherever it was. The men of a group know what one of them saw.
#[test]
fn a_group_looks_on_for_a_player_who_died_where_none_of_it_saw() {
    assert!(is_looked_for(group(), false));
    assert!(!is_looked_for(group(), true));
    assert!(!is_looked_for(Scope::whole(Side::party(1)), false));
}

/// Two men go to a shot near them, and the guard, who is left, runs to the bell. It is rung if he comes there. Else nobody rings it: he
/// died, and the two others are gone.
#[test]
fn the_man_who_is_left_rings_the_bell_if_nobody_stops_him() {
    const HANGS: [f32; 2] = [10.0, 32.0];
    for is_stopped in [false, true] {
        let mut game = Match::with_player_at(HIDDEN);
        game.bots.hang_the_bell(group(), at(HANGS));
        game.until(1_000);
        game.player_fires(240.0);
        let fired = game.clock;
        let bell = |game: &Match| game.bots.sides.of(group()).features.alert.as_ref().and_then(|watch| watch.bell()).expect("a bell");
        let from_it = |game: &Match| game.game.bodies[GUARD].feet.distance_xz(at(HANGS));
        while from_it(&game) > 12.0 {
            game.step(GUARD);
            assert!(game.clock < fired + 12_000, "he runs to nothing: {:?}, {:?}", game.game.bodies[GUARD].feet, bell(&game));
        }
        assert_eq!((bell(&game).runner(), bell(&game).has_rung()), (Some(GUARD), None));
        if is_stopped {
            game.game.kill(GUARD, PLAYER, standin::Kill::Enemy, game.game.tick);
        }
        game.until(game.clock + 6_000);
        assert_eq!(bell(&game).has_rung().is_some(), !is_stopped);
        let strikes: Vec<Vec3> = game.bots.take_strikes().into_iter().map(|strike| strike.at).collect();
        let told = game.bots.take_done().into_iter().filter(|did| did.what == Bark::Bell).map(|did| did.by);
        let times = usize::from(!is_stopped);
        assert_eq!((strikes, told.collect::<Vec<_>>()), (vec![at(HANGS); times], vec![GUARD; times]));
    }
}

/// The far man is a group of his own at the same site, and calm when the others' bell rings. He goes there if he is one who comes to an
/// alarm, and else holds his post.
#[test]
fn a_bell_raises_every_group_of_its_site() {
    let enemy = Where::At(at(HIDDEN));
    for (hears, runs_to_alarm) in [(true, true), (true, false), (false, true)] {
        let mut game = Setup { apart: Some(FAR), ..Setup::with_nobody_about() }.begins();
        let bell = at([10.0, 32.0]);
        game.bots.hang_the_bell(group(), bell);
        game.bots.hang_the_bell(Scope::of_group(Party::numbered(1), 2), if hears { bell } else { at(HIDDEN) });
        game.bots.set_kind(FAR, Kind { runs_to_alarm, ..Kind::ANY_MAN });
        game.until(1_000);
        assert_eq!([GUARD, FAR].map(|man| game.level(man)), [Alert::Calm; 2]);
        game.bots.sides.of_mut(group()).features.alert.as_mut().expect("a watch").bell_rings(enemy);
        game.until(game.clock + 1_000);
        let far = if hears { Alert::Searching } else { Alert::Calm };
        assert_eq!([GUARD, FAR].map(|man| game.level(man)), [Alert::Searching, far]);
        let [far_m, _] = game.goes_m([FAR, GUARD], 6_000);
        assert_eq!(far_m > 4.0, hears && runs_to_alarm, "hears it: {hears}, runs to an alarm: {runs_to_alarm}, went {far_m} m");
    }
}

/// The far man is of another group, and dies unseen 8 m before the guard's eyes or where nobody comes. Whoever finds him tells his own group.
#[test]
fn a_dead_man_of_another_group_of_the_side_is_a_body_like_any_other() {
    for (dies_at, is_found) in [([20.0, 10.0], true), ([75.0, 10.0], false)] {
        let mut game = Setup { apart: Some(FAR), ..Setup::with_player_at(HIDDEN) }.begins();
        game.until(1_000);
        game.kills(FAR, dies_at, Shot::Quiet);
        game.until(game.clock + 8_000);
        let guard = if is_found { Alert::Searching } else { Alert::Calm };
        assert_eq!([GUARD, MATE].map(|man| game.level(man)), [guard; 2], "he dies at {dies_at:?}");
    }
}

/// A mission's dial goes by the fights of the players with its men: kills of men who saw nobody leave it where it was. A man who comes in
/// later is there when it is looked at.
#[test]
fn a_missions_dial_counts_the_men_killed_in_a_fight_alone() {
    for (in_a_fight, moves) in [(false, false), (true, true)] {
        let mut tuning = Tuning::bench();
        tuning.skill.min_events = 2;
        let look_ms = tuning.skill.every_s * 1000;
        let mut run = Setup { mode: Mode::Mission, tuning, late: Some(FAR), ..Setup::with_player_at(HIDDEN) }.begins();
        run.until(2_000);
        for man in [GUARD, MATE] {
            if in_a_fight {
                run.makes_out(man, HIDDEN);
            }
            run.kills(man, STANDS[man], Shot::Quiet);
        }
        run.until(look_ms - 2_000);
        run.enters(FAR, STANDS[FAR]);
        run.until(look_ms + 1_000);
        let sides = &run.bots.sides;
        let moved = sides.crew_of(sides.slot_of(group())).dial.moved();
        assert_eq!(moved > 0.0, moves, "in a fight: {in_a_fight}, moved {moved}");
    }
}

/// The friend and the player are behind the wall. Their way to the next cover leads round its end, 23 m from the guard. The player stays
/// where he is, and in the end the friend tells him to come up.
#[test]
fn the_guide_says_now_when_the_guard_looks_away_and_never_while_he_looks_at_the_way() {
    let said = |guard_looks_at: [f32; 2]| {
        let mut game = Setup { friend: Some(MATE), late: Some(FAR), ..Setup::with_player_at([46.0, 16.0]) }.begins();
        game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(STANDS[GUARD]), looks: vec![at(guard_looks_at)], pace: None, pose: None, seat: None })));
        let [starts, next] = [[44.0, 18.0], [22.0, 34.0]].map(at);
        game.leads(starts, guided::quiet([starts, next].map(|at| Leg::Stop(Stop::bare(at))).into()));
        let mut said = Vec::new();
        while game.clock < 20_000 {
            game.step(MATE);
            said.extend(game.bots.take_done().into_iter().filter(|did| did.by == MATE).map(|did| did.what));
        }
        assert_eq!(game.level(GUARD), Alert::Calm);
        said
    };
    assert_eq!(said([38.0, 33.0]), [Bark::GuideWait]);
    let last_of_the_guard = said(LOOKS[GUARD]).into_iter().rfind(|what| [Bark::GuideWait, Bark::GuideNow].contains(what));
    assert_eq!(last_of_the_guard, Some(Bark::GuideNow));
}

/// Calm men overlook this guide, so while no player is beside him nobody would be noticed. The guard looks at the way all the time.
#[test]
fn a_guide_whom_nobody_notices_says_nothing_of_the_way_before_the_players_are_beside_him() {
    let mut game = Setup { friend: Some(MATE), late: Some(FAR), ..Setup::with_player_at([46.0, 6.0]) }.begins();
    game.bots.treat(MATE, Treated { unnoticed: true, ..Treated::default() });
    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(STANDS[GUARD]), looks: vec![at([38.0, 33.0])], pace: None, pose: None, seat: None })));
    let [starts, next] = [[44.0, 18.0], [22.0, 34.0]].map(at);
    game.leads(starts, guided::quiet([starts, next].map(|at| Leg::Stop(Stop::bare(at))).into()));
    let said = |game: &mut Match, until: u32| {
        while game.clock < until {
            game.step(MATE);
        }
        game.bots.take_done().into_iter().filter(|did| did.by == MATE).map(|did| did.what).collect::<Vec<_>>()
    };
    assert_eq!(said(&mut game, 5_000), []);
    let comes_up = at([46.0, 16.0]);
    (game.game.bodies[PLAYER].feet, game.game.bodies[PLAYER].node) = (comes_up, game.game.world.grid.locate(comes_up, 1.0));
    assert_eq!(said(&mut game, 15_000), [Bark::GuideWait]);
}

/// He walks his round close behind the wall that hides the stretch from him, and looks that way often enough.
#[test]
fn a_man_who_walks_behind_a_wall_keeps_no_guide_waiting() {
    let mut game = Setup { friend: Some(MATE), late: Some(FAR), ..Setup::with_player_at([45.0, 10.0]) }.begins();
    let round = [[34.0, 4.0], [34.0, 20.0]].map(|stop| Leg::Stop(Stop::bare(at(stop))));
    game.bots.give_duty(GUARD, Some(Duty::Round(Round { way: round.into(), order: Order::ThereAndBack, behind: None })));
    let [starts, next] = [[44.0, 6.0], [60.0, 6.0]].map(at);
    game.leads(starts, guided::quiet([starts, next].map(|at| Leg::Stop(Stop::bare(at))).into()));
    let says_now = |game: &mut Match| game.bots.take_done().iter().any(|did| did.by == MATE && did.what == Bark::GuideNow);
    while !says_now(&mut game) {
        game.step(MATE);
        assert!(game.clock < 12_000, "the stretch is free");
    }
}

/// Of the three men [`orders_to_wreck`] a thing 6 m from the guard: whose turn it is by what each of them would do.
fn at_work(game: &Match) -> Vec<Place> {
    let is_his = |man: &Place| {
        let errand = game.bots.bots[*man].as_ref().and_then(|bot| bot.features.alert.errand());
        matches!(errand, Some(Errand::Wrecks(_)))
    };
    [GUARD, MATE, FAR].into_iter().filter(is_his).collect()
}

/// Where the thing is that they are to wreck.
const THING: [f32; 2] = [22.0, 10.0];

fn orders_to_wreck(game: &mut Match) {
    let target = mission::Name::new("relay").expect("a name");
    let job = Job { target, at: at(THING), means: Means::Work(Duration::from_secs(6)) };
    for man in [GUARD, MATE, FAR] {
        game.bots.orders_to_wreck(man, Some(job.clone()));
    }
}

/// Under the order to destroy it by fire a man fires at the thing, and stops when the order is taken back.
#[test]
fn a_man_fires_at_a_thing_that_he_is_to_destroy() {
    let mut game = Setup::with_nobody_about().begins();
    game.until(1_000);
    let target = mission::Name::new("radio").expect("a name");
    let means = Means::Fire { middle: at(THING) + Vec3::new(0.0, 0.4, 0.0) };
    game.bots.orders_to_wreck(GUARD, Some(Job { target, at: at(THING), means }));
    while game.step(GUARD) & key::FIRE == 0 {
        assert!(game.clock < 20_000, "he does not fire at it");
    }
    game.bots.orders_to_wreck(GUARD, None);
    game.until(game.clock + 2_000);
    for _ in 0..100 {
        assert_eq!(game.step(GUARD) & key::FIRE, 0, "at {} ms", game.clock);
    }
}

/// The nearest goes, alone, and stays at the thing until a part of it is broken. Killed, he leaves the turn to the next.
#[test]
fn one_man_at_a_time_goes_to_a_thing_and_works_at_it_until_a_part_of_it_is_broken() {
    for is_stopped in [false, true] {
        let mut game = Setup::with_nobody_about().begins();
        game.until(1_000);
        orders_to_wreck(&mut game);
        let (mut first, mut last) = (None, None);
        let mut wrecked = Vec::new();
        while wrecked.is_empty() {
            game.step(GUARD);
            assert!(game.clock < 60_000, "nothing is broken: {:?}", at_work(&game));
            let his = at_work(&game);
            assert!(his.len() <= 1, "{his:?}");
            last = his.first().copied().or(last);
            if let (None, Some(&man)) = (first, his.first()) {
                first = Some(man);
                if is_stopped {
                    game.game.kill(man, PLAYER, standin::Kill::Enemy, game.game.tick);
                }
            }
            wrecked = game.bots.take_wrecked();
        }
        assert_eq!(wrecked.len(), 1);
        assert_eq!(first != last, is_stopped, "{first:?} {last:?}");
        let feet = game.game.bodies[last.expect("a man")].feet;
        assert!(feet.distance_xz(at(THING)) <= 2.5, "{feet:?}");
    }
}

/// An enemy who stands where he sees the thing keeps them from it.
#[test]
fn nobody_goes_to_a_thing_that_an_enemy_watches() {
    let mut game = Match::with_player_at(IN_SIGHT);
    // He lives through it: nobody's shot hurts him.
    game.game.flank_only = Some(PLAYER);
    game.until(8_000);
    orders_to_wreck(&mut game);
    while game.clock < 25_000 {
        game.step(GUARD);
        assert_eq!(at_work(&game), [] as [Place; 0], "at {} ms", game.clock);
    }
    assert!(game.bots.take_wrecked().is_empty());
}

/// Whether a man of an allied side, 9 m from the guard, has heard the guard's shout.
fn has_heard_the_guard(allied: bool) -> bool {
    let mut game = Setup { stranger: Some(MATE), ..Setup::with_player_at(IN_SIGHT) }.begins();
    let [theirs, others] = [group(), other_group()].map(|scope| scope.side());
    let relations = if allied {
        Relations::default().with_allies([[theirs, others]])
    } else {
        Relations::with_peace_between([[theirs, others]])
    };
    game.bots.set_relations(relations);
    game.until(8_000);
    let watch = game.bots.sides.state(game.bots.sides.slot_of(other_group())).features.alert.as_ref();
    watch.expect("a group on watch").callers().contains(&GUARD)
}

#[test]
fn a_shout_reaches_the_men_of_an_allied_side_and_of_no_other() {
    assert!(has_heard_the_guard(true));
    assert!(!has_heard_the_guard(false));
}

#[test]
fn a_man_who_is_no_enemy_is_not_fought_and_is_told_to_keep_away_once() {
    let near = [25.0, 10.0];
    let mut game = Match::with_player_at(near);
    game.bots.set_relations(Relations::with_peace_between([[Side::party(0), group().side()]]));
    game.until(8_000);
    assert_eq!(game.level(GUARD), Alert::Calm);
    let told: Vec<Place> = game.bots.take_done().iter().filter(|did| did.what == Bark::Stranger).map(|did| did.by).collect();
    assert_eq!(told.iter().filter(|&&by| by == GUARD).count(), 1, "{told:?}");
}

#[test]
fn a_truce_makes_the_men_forget_those_whom_they_fought() {
    let mut game = Match::with_player_at(IN_SIGHT);
    let has_him_in_sight = |game: &Match| game.bots.bots[GUARD].as_ref().is_some_and(|bot| bot.memory.has_in_sight(PLAYER));
    while !has_him_in_sight(&game) {
        game.step(GUARD);
        assert!(game.clock < 8_000, "the guard does not see the player");
    }
    game.bots.set_relations(Relations::with_peace_between([[Side::party(0), group().side()]]));
    assert!(!has_him_in_sight(&game));
}

#[test]
fn moving_a_bot_to_a_fresh_group_resets_its_watch_cursors() {
    let mut game = Setup { stranger: Some(MATE), ..Setup::with_player_at(IN_SIGHT) }.begins();
    game.until(8_000);
    let old_slot = game.bots.sides.slot_of(group());
    let old_calls = game.bots.sides.state(old_slot).features.alert.as_ref().expect("old watch").callers().len();
    assert!(old_calls > 0, "expected the old group to have recorded calls");
    // Move the bot into a fresh group that has no calls yet.
    game.bots.moves_to_group(GUARD, other_group());
    game.step(GUARD);
}
