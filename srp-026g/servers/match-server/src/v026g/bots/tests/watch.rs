//! The men of a mission's group on watch ([`Bots::keep_watch`]): what a player who comes into their sight has of their alarm.

use mission::Span;
use mission::map::Round as Order;
use mission::words::{Alert, Bracket};
use survarium::v026g::match_msgs::{PlayerInput, WireTime};

use super::alert::{Event, Kind, Known, Noise, Shot, Sign, SignKind, Time, Where};
use super::objective::{Mode, TeamMode};
use super::plays::duty::Duty;
use super::plays::round::{Behind, Leg, Round, Stop};
use super::plays::sentry::Post;
use super::side::{Party, Scope};
use super::soak::party_points;
use super::tactics::tests::field_with;
use super::tuning::{CrewTunings, LevelTimes, Metres, Positive};
use super::*;

const PLAYER: Place = 0;
/// He looks at the player, 20 m away.
const GUARD: Place = 1;
/// Nine metres from the guard, he looks at the wall.
const MATE: Place = 2;
/// He looks away from all of them, on the other side of the wall.
const FAR: Place = 3;
/// Where the player stands: in the guard's sight, or where nobody sees or hears him.
const IN_SIGHT: [f32; 2] = [8.0, 10.0];
const HIDDEN: [f32; 2] = [60.0, 30.0];
/// Where each man stands, and what he looks at, by place.
const STANDS: [[f32; 2]; 4] = [IN_SIGHT, [28.0, 10.0], [36.0, 14.0], [75.0, 10.0]];
const LOOKS: [[f32; 2]; 4] = [IN_SIGHT, IN_SIGHT, [39.0, 14.0], [79.0, 10.0]];
const STARTLE_MS: u32 = 2_000;

fn at([x, z]: [f32; 2]) -> Vec3 {
    Vec3::new(x, 0.0, z)
}

/// The scope of the three men.
fn group() -> Scope {
    Scope::of_group(Party::numbered(1), 1)
}

/// One match of the three men and a player who only stands there.
struct Match {
    bots: Bots,
    game: Game,
    clock: u32,
    next_world: u32,
}

impl Match {
    fn with_player_at(player: [f32; 2]) -> Self {
        Self::of(player, group())
    }

    /// The three men are `scope`: with a whole side nobody goes by an alarm.
    fn of(player: [f32; 2], scope: Scope) -> Self {
        let scopes = [Scope::whole(Side::party(0)), scope, scope, scope];
        let tunings = CrewTunings::new(Arc::new(Tuning::bench()));
        let seats: Vec<Seat> = scopes.iter().map(|scope| Seat { side: scope.side(), crew: tunings.crew_of(scope.side()) }).collect();
        let world = field_with(|map| map.spawns = party_points(&[(0, 8.0, 10.0), (1, 34.0, 5.0)]));
        let driven = [false, true, true, true];
        let mode = Mode::Teams(TeamMode::TeamDeathmatch);
        let mut bots = Bots::new_with(0x7A1, mode, 0, &scopes, &driven, &[None; 4], tunings, Trace::none(0));
        let times = LevelTimes { startle_s: Positive::of(STARTLE_MS as f32 / 1000.0), ..LevelTimes::NORMAL };
        bots.keep_watch(&times).expect("times to go by");
        bots.map_ready(world.clone());
        let mut game = Game::seated(world.clone(), &seats, 5, None, None, None);
        for place in 0..4 {
            let feet = at(if place == PLAYER { player } else { STANDS[place] });
            (game.bodies[place].feet, game.bodies[place].node) = (feet, world.grid.locate(feet, 1.0));
            bots.entered(place, true, 0);
            bots.give_duty(place, Some(Duty::Post(Post { at: feet, looks: vec![at(LOOKS[place])] })));
        }
        Self { bots, game, clock: 0, next_world: 1_000 }
    }

    /// 25 ms go by. What this man's hands do in them.
    fn step(&mut self, man: Place) -> u32 {
        self.clock += 25;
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
                for (place, (fix, health)) in fixes.into_iter().zip(health).enumerate() {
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

    /// The player kills this man, who stands at `at` then: with a shot that everybody hears, or with none.
    fn kills(&mut self, man: Place, stands: [f32; 2], to: Shot) {
        self.game.bodies[man].feet = at(stands);
        self.bots.give_duty(man, Some(Duty::Post(Post { at: at(stands), looks: vec![at(LOOKS[man])] })));
        self.until(self.clock + 1_500);
        if to == Shot::Loud {
            self.bots.set_shot_reach_of(PLAYER, Some(240.0));
            let fires = PlayerInput { time: WireTime::tick(self.game.tick), rotation: [0; 4], actions: key::FIRE };
            self.bots.input(PLAYER, self.game.tick, 0, &fires);
        }
        self.game.kill(man, PLAYER, standin::Kill::Enemy, self.game.tick);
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
        let me = PlaceView::for_test(man, group().side(), self.game.bodies[man].feet);
        let watch = self.bots.sides.of_mut(group()).features.alert.as_mut().expect("a group on watch");
        let bot = self.bots.bots[man].as_mut().expect("a bot");
        bot.features.alert.happens(Event::Sign(Sign { kind, at: Where::At(at(at_xz)), time }), time, &me, watch);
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
    }
    let (mut hands, mut mate_first) = (0, None);
    while game.clock < sure + STARTLE_MS + 1_500 {
        hands |= game.step(GUARD);
        mate_first = mate_first.or(Some(game.level(MATE)).filter(|&level| level != Alert::Calm));
    }
    assert_ne!(hands & key::FIRE, 0, "he does not fire");
    assert_eq!((mate_first, game.level(FAR)), (Some(Alert::Searching), Alert::Wary));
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
    game.until(2_000);
    assert_eq!([GUARD, MATE, FAR].map(|man| game.level(man)), [Alert::Wary; 3]);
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

/// He goes there, looks round for 8 s, finds nothing, and is back at his post.
#[test]
fn a_man_sent_to_look_goes_there_and_comes_back() {
    const NOISE: [f32; 2] = [26.0, 24.0];
    let mut game = Match::with_player_at(HIDDEN);
    while game.clock < 2_000 {
        game.step(MATE);
    }
    let sign = Sign { kind: SignKind::Heard(Noise::Step), at: Where::At(at(NOISE)), time: Time::of_clock(2_000) };
    game.bots.bots[MATE].as_mut().expect("a bot").features.alert.send(sign, sign.time);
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

/// He has told, and has the player before him: he fires once the games show him calm no more.
#[test]
fn nobody_fires_whom_the_games_still_show_calm() {
    let mut game = Match::with_player_at(IN_SIGHT);
    game.bots.tell_calm(GUARD, 0, true);
    while game.level(GUARD) != Alert::Fighting {
        game.step(GUARD);
        assert!(game.clock < 8_000, "he does not see the player");
    }
    let told = game.clock + STARTLE_MS;
    while game.clock < told + 1_500 {
        assert_eq!(game.step(GUARD) & key::FIRE, 0, "at {} ms", game.clock);
    }
    game.bots.tell_calm(GUARD, game.clock + 500, false);
    while game.step(GUARD) & key::FIRE == 0 {
        assert!(game.clock < told + 4_000, "he does not fire");
    }
}

/// The games hear of a man only what they do not have of him yet.
#[test]
fn a_calm_man_goes_calmly_but_not_with_a_pistol() {
    let mut game = Match::with_player_at(HIDDEN);
    for (man, item) in [(GUARD, "ak_74m"), (MATE, "tt_33"), (FAR, "ak_74m")] {
        game.holds(man, item);
    }
    assert_eq!(game.bots.calm_to_tell(), [(GUARD, true), (FAR, true)]);
    game.bots.tell_calm(GUARD, 400, true);
    game.bots.tell_calm(FAR, 400, true);
    assert_eq!(game.bots.calm_to_tell(), []);
    game.holds(FAR, "tt_33");
    assert_eq!(game.bots.calm_to_tell(), [(FAR, false)]);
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

    game.bots.give_duty(GUARD, Some(Duty::Post(Post { at: at(STANDS[GUARD]), looks: vec![at(STANDS[MATE])] })));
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
    game.until(died + 4_900);
    assert_eq!((game.level(GUARD), game.known(MATE)), (Alert::Calm, Some(Known::Present)));
    game.until(died + 6_500);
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
    let stop = |xz| Leg::Stop(Stop { at: at(xz), wait: None, looks: Vec::new() });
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

/// His mate hears his cry and goes to look for whoever did it, once he has told. A loud shot tells everybody at once.
#[test]
fn a_man_who_dies_beside_a_mate_or_to_a_loud_gun_is_known_to_be_dead() {
    let beside_the_guard = [32.0, 12.0];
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
    game.until(hit + STARTLE_MS - 50);
    assert_eq!(others(&game), [Alert::Calm; 2]);
    game.until(hit + STARTLE_MS + 1_000);
    assert_eq!(others(&game), [Alert::Searching, Alert::Wary]);
}

/// Whether the guard, who has fought the player for a moment, still looks for him two seconds after he dies: before the guard's eyes, or
/// behind the wall two seconds after he ran there.
fn is_looked_for(scope: Scope, dies_in_sight: bool) -> bool {
    let mut game = Match::of(IN_SIGHT, scope);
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
