use std::collections::BTreeMap;
use std::time::Duration;

use mission::cast::Changed;
use mission::condition::Reading;
use mission::cutscene::Cutscene;
use mission::map::Position;
use mission::story::Happening;
use mission::words::{Alarm, Alert, Bark};
use mission::{Company, Member, Mission, Name, Seconds, Spot, Whereabouts, Who};
use mission::kept_mission;

use super::super::bodies::Presence;
use mission_run::carried::{ThingAt, Things};
use super::super::men_in_places::MenInPlaces;
use mission_run::tell::Does;
use mission_run::watch::{Eye, Lying, Press};
use mission_run::word::{Friend, FriendWord, LastWord};
use super::{Observer, Reckoned, Reckoning};
use crate::v026g::bots::Did;

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

fn at(x: f64) -> Position {
    Position { x, y: 0.0, z: 0.0 }
}

fn alive(x: f64) -> Reckoned {
    let ahead = at(1.0);
    Reckoned::Alive {
        feet: at(x),
        eye: Eye { at: at(x), ahead },
        health: 60.0,
        medkit: false,
    }
}

/// The kept mission in a match of two players, at the places 0 and 1: the baker (2), two villagers (3, 4) and the weaver (5).
struct Match {
    mission: Mission,
    men: MenInPlaces,
    observer: Observer,
    places: [Reckoned; 6],
    presence: [Presence; 4],
    /// What the bots say of each man's group.
    watch: [Option<(Alert, Alarm)>; 4],
    /// Whether his group counts on each man.
    counted: [bool; 4],
    done: Vec<Did>,
    things: Things,
    /// Who holds which post.
    holders: BTreeMap<Name, usize>,
    /// Who sees whom, by their places of the match.
    sees: Vec<(usize, usize)>,
    /// What the baker has been told last.
    told: Option<FriendWord>,
}

impl Match {
    /// The players stand 1 m and 20 m from the bridge, and everybody lives.
    fn new() -> Match {
        let mut places = [alive(30.0); 6];
        places[0] = alive(6.0);
        places[1] = alive(25.0);
        let mission = kept_mission();
        Match {
            men: MenInPlaces::behind(2, &mission.cast),
            mission,
            observer: Observer::default(),
            places,
            presence: [Presence::Alive; 4],
            watch: [None; 4],
            counted: [true; 4],
            done: Vec::new(),
            things: [(name("sack"), ThingAt::Nowhere)].into(),
            holders: BTreeMap::new(),
            sees: Vec::new(),
            told: None,
        }
    }

    fn look<T>(&mut self, millis: u64, asks: impl FnOnce(&super::Look) -> T) -> T {
        let presence = self.presence;
        let at = Duration::from_millis(millis);
        let last = self.told.map(|word| LastWord { word, by: 0, ago: Duration::ZERO });
        let baker = self.mission.cast.man(&name("baker"));
        let (watch, counted) = (self.watch, self.counted);
        let sees = self.sees.clone();
        let friend = |man| (man == baker).then_some(Friend { offers: None, last });
        let holders = &self.holders;
        let reckoning = Reckoning {
            wrecked: &[],
            shots: &[],
            blasts: &[],
            at_work: &[],
            workers: &[],
            calling: &[],
            places: &self.men,
            away: &|_| None,
            reckoned: &self.places,
            presence: &|man| presence[man],
            is_held: &|_| false,
            friends: &friend,
            watch: &|man| watch[man],
            counts_on: &|man| counted[man],
            done: &self.done,
            threatened: &Default::default(),
            things: &self.things,
            sees: &|eye, him| sees.contains(&(eye, him)),
            holder: &|post| holders.get(post).copied(),
            doors: &Default::default(),
            under_fire: &Default::default(),
            relations: &Changed::new(),
            waiting: &Default::default(),
        };
        let look = self.observer.look(&self.mission, at, &reckoning, &BTreeMap::new());
        asks(&look)
    }

    fn number(&mut self, reading: Reading) -> f64 {
        self.look(0, |look| look.scene(&|_, _| true).world.number(&reading))
    }

    /// The presses of the player at place 0 as the watch gets them at this time.
    fn presses(&mut self, millis: u64) -> Vec<Press> {
        self.look(millis, |look| {
            let scene = look.scene(&|_, _| true);
            let player = scene.sight.players.get(&0);
            player.map_or(Vec::new(), |player| player.presses.clone())
        })
    }
}

fn press(down: u64, up: Option<u64>) -> Press {
    let at = Duration::from_millis;
    Press {
        down: at(down),
        up: up.map(at),
    }
}

#[test]
fn players_who_live_are_seen_and_the_characters_who_have_a_body() {
    let mut a_match = Match::new();
    a_match.places[1] = Reckoned::Dead;
    a_match.presence[3] = Presence::Coming;
    a_match.look(1500, |look| {
        let scene = look.scene(&|_, _| true);
        assert_eq!(scene.sight.at, Duration::from_millis(1500));
        assert_eq!(scene.sight.players.keys().collect::<Vec<_>>(), [&0]);
        let characters: Vec<&str> = scene.sight.characters.keys().map(Name::as_str).collect();
        assert_eq!(characters, ["baker"], "the weaver has no body yet");
        assert_eq!(scene.around.place_of(&name("baker")), Some(2));
        assert_eq!(scene.around.place_of(&name("weaver")), None);
        assert_eq!(scene.around.distance(0, &name("baker")), Some(24.0));
        assert_eq!(scene.around.distance(1, &name("baker")), None, "he is dead");
    });
}

/// The baker is dead by the time of the look.
#[test]
fn what_a_man_did_is_told_of_where_he_is_while_he_lives() {
    let mut a_match = Match::new();
    let by = |by| Did {
        by,
        what: Bark::Grenade,
        caused_by: Some(0),
        within_m: None,
    };
    a_match.done = vec![by(2), by(4)];
    a_match.places[2] = Reckoned::Dead;
    a_match.look(0, |look| {
        let scene = look.scene(&|_, _| true);
        let does = Does {
            man: 2,
            what: Bark::Grenade,
            at: at(30.0),
            caused_by: Some(0),
            within: None,
        };
        assert_eq!(scene.done, [does]);
    });
}

/// The baker stands 5 m from one player, and then 45 m from the nearer of the two.
#[test]
fn a_call_for_help_that_nobody_is_near_enough_to_know_of_is_not_told() {
    for (nearer_at, told) in [(25.0, 1), (-15.0, 0)] {
        let mut a_match = Match::new();
        a_match.places[0] = alive(-30.0);
        a_match.places[1] = alive(nearer_at);
        a_match.done = vec![Did { by: 2, what: Bark::CallsHelp, caused_by: None, within_m: None }];
        a_match.look(0, |look| assert_eq!(look.scene(&|_, _| true).done.len(), told, "{nearer_at}"));
    }
}

#[test]
fn a_group_is_as_alert_and_as_alarmed_as_the_bots_say_of_its_men() {
    let mut a_match = Match::new();
    let villagers = a_match.mission.cast.men()[1].group.clone();
    // The second villager's answer is for his whole group.
    a_match.watch[2] = Some((Alert::Searching, Alarm::Fighting));
    a_match.look(0, |look| {
        let world = look.scene(&|_, _| true).world;
        assert_eq!((world.alert(&villagers), world.alarm(&villagers)), (Alert::Searching, Alarm::Fighting));
        let others = name("strangers");
        assert_eq!((world.alert(&others), world.alarm(&others)), (Alert::Calm, Alarm::Calm), "nobody watches for them");
    });
}

/// The baker is dead and his mates do not know it; of the weaver they know that he is gone, who lives.
#[test]
fn a_group_is_counted_as_its_men_count_and_not_as_they_live() {
    let mut a_match = Match::new();
    a_match.presence[0] = Presence::Dead;
    a_match.counted[3] = false;
    a_match.look(0, |look| {
        let world = look.scene(&|_, _| true).world;
        let of = |member| world.number(&Reading::Counted(member));
        assert_eq!(of(Member::Group(name("villagers"))), 3.0);
        assert_eq!(["baker", "weaver"].map(|who| of(Member::Character(name(who)))), [1.0, 0.0]);
    });
}

/// The story hears of a man who saw a player also when he is dead by now, which the players' panels do not.
#[test]
fn every_man_who_tells_that_he_saw_a_player_is_heard_by_the_story() {
    let mut a_match = Match::new();
    let cast = a_match.mission.cast.clone();
    let villagers = cast.men()[1].group.clone();
    let did = |by, what| Did { by, what, caused_by: Some(0), within_m: None };
    // The last saw another of the mission's people.
    let of_another = Did { caused_by: Some(5), ..did(4, Bark::SawYou) };
    let of_nobody = Did { caused_by: None, ..did(4, Bark::SawYou) };
    a_match.done = vec![did(3, Bark::SawYou), did(4, Bark::Suspicious), did(4, Bark::SawYou), of_another, of_nobody];
    a_match.presence[1] = Presence::Dead;
    a_match.places[3] = Reckoned::Dead;
    a_match.look(0, |look| {
        let scene = look.scene(&|_, _| true);
        let seen = Happening::Seen(villagers.clone());
        assert_eq!(scene.sight.groups_call, [seen.clone(), seen]);
        assert_eq!(scene.done.len(), 4, "what the dead man did is told no more");
    });
}

#[test]
fn a_group_that_misses_a_mate_or_finds_one_dead_is_heard_by_the_story() {
    let mut a_match = Match::new();
    let villagers = a_match.mission.cast.men()[1].group.clone();
    let did = |by, what| Did { by, what, caused_by: None, within_m: None };
    a_match.done = vec![did(3, Bark::Missing), did(4, Bark::FoundBody), did(4, Bark::LostSight)];
    a_match.look(0, |look| {
        let scene = look.scene(&|_, _| true);
        let called = [Happening::Missing(villagers.clone()), Happening::BodyFound(villagers.clone())];
        assert_eq!(scene.sight.groups_call, called);
    });
}

/// The area is 5 m round the bridge, which is 5 m east of the origin.
#[test]
fn a_condition_is_asked_of_the_people_as_they_are_reckoned() {
    let mut a_match = Match::new();
    assert_eq!(a_match.number(Reading::Humans), 2.0);
    let inside = || Reading::HumansIn(name("bridge_end"));
    assert_eq!(a_match.number(inside()), 1.0);
    let enters = Happening::Enter { area: name("bridge_end"), who: mission::Who::Humans };
    let is_so =
        |a_match: &mut Match| a_match.look(0, |look| look.scene(&|_, _| true).world.is_so(&enters));
    assert!(is_so(&mut a_match));
    let comes = Happening::Arrived { who: name("weaver"), at: name("bridge") };
    let has_come =
        |a_match: &mut Match| a_match.look(0, |look| look.scene(&|_, _| true).world.is_so(&comes));
    assert!(!has_come(&mut a_match));
    let weaver_is_in = Happening::Enter { area: name("bridge_end"), who: mission::Who::Character(name("weaver")) };
    let is_he_in = |a_match: &mut Match| a_match.look(0, |look| look.scene(&|_, _| true).world.is_so(&weaver_is_in));
    assert!(!is_he_in(&mut a_match), "the player who is there is not he");
    a_match.places[5] = alive(6.0);
    assert!(has_come(&mut a_match));
    assert!(is_he_in(&mut a_match));
    a_match.places[0] = Reckoned::Unseen;
    assert_eq!(a_match.number(Reading::Humans), 2.0, "he has just come in");
    assert_eq!(a_match.number(inside()), 0.0);
    assert!(!is_so(&mut a_match));
    let dead = || Reading::Killed(mission::Who::Humans);
    assert_eq!(a_match.number(dead()), 0.0);
    a_match.places[0] = Reckoned::Dead;
    assert_eq!(a_match.number(dead()), 1.0);
    a_match.places[0] = Reckoned::Empty;
    assert_eq!(a_match.number(Reading::Humans), 1.0, "he has left");
    assert_eq!(a_match.number(dead()), 0.0);
}

/// The players are of the millers' side here, so the villagers are their foes: two stand in the area.
#[test]
fn a_character_sees_the_foes_that_the_server_says_he_does_while_he_stands() {
    let mut a_match = Match::new();
    a_match.mission.cast.players = name("millers");
    (a_match.places[3], a_match.places[4]) = (alive(6.0), alive(6.0));
    a_match.sees = vec![(2, 3), (2, 4), (3, 4)];
    let by_the_baker = || Reading::Sees { by: name("baker"), area: name("bridge_end") };
    assert_eq!(a_match.number(by_the_baker()), 2.0);
    assert_eq!(a_match.number(Reading::Sees { by: name("weaver"), area: name("bridge_end") }), 0.0, "he has seen nobody");
    let lies = Reckoned::Fallen(Lying { feet: at(30.0), medkit: false });
    for (baker, presence) in [(lies, Presence::Alive), (Reckoned::Dead, Presence::Dead)] {
        (a_match.places[2], a_match.presence[0]) = (baker, presence);
        assert_eq!(a_match.number(by_the_baker()), 0.0, "{presence:?}");
    }
}

/// The tracker has him dead until a world shows his new life: a mate who comes back must not lose the squad its mission.
#[test]
fn a_player_who_comes_back_counts_as_standing_until_his_life_shows() {
    let mut a_match = Match::new();
    let standing = |a_match: &mut Match| a_match.number(Reading::HumansStanding);
    let alive = a_match.places[1];
    a_match.places[1] = Reckoned::Empty;
    assert_eq!(standing(&mut a_match), 1.0);
    a_match.places[1] = Reckoned::Dead;
    assert_eq!(standing(&mut a_match), 2.0, "he has come back and has no life yet");
    a_match.places[1] = alive;
    assert_eq!(standing(&mut a_match), 2.0);
    a_match.places[1] = Reckoned::Dead;
    assert_eq!(standing(&mut a_match), 1.0, "he died in the match");
    a_match.places[1] = Reckoned::Empty;
    assert_eq!(standing(&mut a_match), 1.0);
    a_match.places[1] = Reckoned::Killed;
    assert_eq!(standing(&mut a_match), 1.0, "he died while he was away");
}

#[test]
fn a_characters_health_is_his_bodys_and_nothing_hurts_one_without() {
    let mut a_match = Match::new();
    let health = || Reading::Health(name("baker"));
    assert_eq!(a_match.number(health()), 60.0);
    a_match.presence[0] = Presence::Awaited;
    assert_eq!(a_match.number(health()), 100.0);
    a_match.presence[0] = Presence::Dead;
    assert_eq!(a_match.number(health()), 0.0);
}

#[test]
fn a_friend_waits_while_a_players_word_holds_him_and_he_lives() {
    let mut a_match = Match::new();
    let waits = || Reading::Waiting(name("baker"));
    assert_eq!(a_match.number(waits()), 0.0);
    a_match.told = Some(FriendWord::Wait);
    assert_eq!(a_match.number(waits()), 1.0);
    a_match.told = Some(FriendWord::Follow);
    assert_eq!(a_match.number(waits()), 0.0);
    a_match.told = Some(FriendWord::Wait);
    let baker = a_match.mission.cast.man(&name("baker"));
    a_match.presence[baker] = Presence::Dead;
    a_match.places[a_match.men.place_of(baker).expect("a place")] = Reckoned::Dead;
    assert_eq!(a_match.number(waits()), 0.0);
}

#[test]
fn a_press_is_told_until_a_look_has_seen_its_end() {
    let mut a_match = Match::new();
    let key = |a_match: &mut Match, millis, is_down| {
        let at = Duration::from_millis(millis);
        a_match.observer.use_key(0, at, is_down);
    };
    key(&mut a_match, 100, false);
    assert_eq!(a_match.presses(150), []);
    key(&mut a_match, 200, true);
    key(&mut a_match, 250, true);
    assert_eq!(a_match.presses(300), [press(200, None)]);
    assert_eq!(a_match.presses(400), [press(200, None)], "he holds it");
    key(&mut a_match, 420, false);
    key(&mut a_match, 430, true);
    key(&mut a_match, 440, false);
    let both = [press(200, Some(420)), press(430, Some(440))];
    assert_eq!(a_match.presses(500), both);
    assert_eq!(a_match.presses(600), []);
}

#[test]
fn whoever_is_dead_keeps_no_press_that_has_ended() {
    let mut a_match = Match::new();
    a_match.places[0] = Reckoned::Dead;
    a_match
        .observer
        .use_key(0, Duration::from_millis(100), true);
    a_match
        .observer
        .use_key(0, Duration::from_millis(200), false);
    assert_eq!(a_match.presses(300), []);
    a_match.places[0] = alive(6.0);
    assert_eq!(a_match.presses(400), []);
}

#[test]
fn the_sight_tells_which_player_lies_and_which_is_dead() {
    let mut a_match = Match::new();
    a_match.places[0] = Reckoned::Fallen(Lying { feet: at(6.0), medkit: true });
    a_match.places[1] = Reckoned::Dead;
    a_match.look(0, |look| {
        let sight = look.scene(&|_, _| true).sight;
        assert!(sight.players.is_empty());
        assert_eq!((sight.down, sight.dead), ([(0, Lying { feet: at(6.0), medkit: true })].into(), [1].into()));
    });
}

#[test]
fn a_thing_is_where_its_carrier_is_and_his_who_put_it_down() {
    let mut a_match = Match::new();
    let whose = |a_match: &mut Match, asks: fn(Option<Who>) -> Happening| {
        let (baker, villagers) = (Who::Character(name("baker")), Company::Group(name("villagers")));
        let locals = Who::Company(Company::Side(a_match.mission.cast.players.clone()));
        [None, Some(Who::Humans), Some(baker), Some(Who::Company(villagers)), Some(locals)]
            .map(|by| a_match.look(0, |look| look.scene(&|_, _| true).world.is_so(&asks(by))))
    };
    let taken: fn(Option<Who>) -> Happening = |by| Happening::Taken { thing: name("sack"), by };
    let delivered: fn(Option<Who>) -> Happening = |by| Happening::Delivered { thing: name("sack"), by };
    let to_the_bridge = |a_match: &mut Match| {
        let [sack, bridge] = [Spot::Thing(name("sack")), Spot::Point(name("bridge"))];
        a_match.number(Reading::Near(Whereabouts::At(sack), Whereabouts::At(bridge)))
    };
    assert_eq!(to_the_bridge(&mut a_match), f64::INFINITY);
    let is_in = |a_match: &mut Match, thing| a_match.things = [(name("sack"), thing)].into();

    is_in(&mut a_match, ThingAt::Ground(at(8.0)));
    assert_eq!(to_the_bridge(&mut a_match), 3.0);
    assert_eq!(whose(&mut a_match, taken), [false; 5]);

    is_in(&mut a_match, ThingAt::Hands(0));
    assert_eq!(to_the_bridge(&mut a_match), 1.0, "the player stands there");
    assert_eq!(whose(&mut a_match, taken), [true, true, false, false, true]);
    assert_eq!(a_match.number(Reading::Carried(name("sack"))), 1.0);

    is_in(&mut a_match, ThingAt::Hands(2));
    assert_eq!(whose(&mut a_match, taken), [true, false, true, true, true]);
    assert_eq!(whose(&mut a_match, delivered), [false; 5]);
    let held_by = |who| Reading::HeldBy { thing: name("sack"), who };
    assert_eq!(a_match.number(held_by(Who::Humans)), 0.0);
    assert_eq!(a_match.number(held_by(Who::Character(name("baker")))), 1.0);

    is_in(&mut a_match, ThingAt::Delivered { at: at(8.0), by: 2 });
    assert_eq!(whose(&mut a_match, taken), [false; 5]);
    assert_eq!(whose(&mut a_match, delivered), [true, false, true, true, true]);
    assert_eq!(a_match.number(Reading::Delivered(name("sack"))), 1.0);
    assert_eq!(a_match.number(Reading::Carried(name("sack"))), 0.0);
}

/// A short scene with nothing but one part.
fn short_scene(part: &str, post: &str) -> Cutscene {
    Cutscene {
        most: Seconds(10.0),
        always: false,
        mark: None,
        far_return: None,
        needs: None,
        protect: Vec::new(),
        roles: [(name(part), name(post))].into(),
        may_miss: Default::default(),
        cast_wait: Seconds(0.0),
        actors: Vec::new(),
        on_dead: None,
        players: 0,
        shots: Vec::new(),
        asked: Vec::new(),
        after: Vec::new(),
        captions_only: Vec::new(),
    }
}

#[test]
fn every_short_scene_with_parts_at_posts_gets_its_people() {
    let mut game = Match::new();
    game.mission.scenes.clear();
    let scenes = [("first", "keeper", "door"), ("second", "helper", "stove")];
    for (scene, part, post) in scenes {
        game.mission.cutscenes.insert(name(scene), short_scene(part, post));
    }
    game.holders = [(name("door"), 3), (name("stove"), 4)].into();
    for (scene, _, post) in scenes {
        let held = game.look(0, |look| look.scene(&|_, _| true).world.holder(&name(post)));
        assert_eq!(held, game.holders.get(&name(post)).copied(), "{scene}");
    }
}
