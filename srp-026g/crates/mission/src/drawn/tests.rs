use std::collections::BTreeSet;

use super::*;
use crate::cast::{Patrol, People, Routine};
use crate::kept_mission;
use crate::map::{self, Position, PostPlace, Site, WhenWary};
use crate::{Alias, Metres};
use crate::trial::Trial;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn names(words: &str) -> Vec<Name> {
    words.split_whitespace().map(name).collect()
}

/// The kept mission. Its variant `way` has the options `left` and `right`, and `meeting` is the bridge with the one and
/// a tree with the other.
fn kept() -> Mission {
    kept_mission()
}

fn for_match(mission: Mission) -> ForMatch {
    mission.for_match(&name("normal"), 1).unwrap()
}

/// With every number that chance can give.
#[test]
fn an_option_is_drawn_as_often_as_its_weight_says() {
    let mut mission = kept();
    mission.head.variants[0].options[1].weight = Some(3);
    let draw = |number| {
        let drawn = for_match(mission.clone()).draw(&mut |which, all| match which {
            Draw::Options => {
                assert_eq!(all, 4);
                number
            }
            Draw::Posts | Draw::Routes | Draw::Places | Draw::Stashes | Draw::Circles => 0,
        });
        drawn.has(&name("way"), &name("left"))
    };
    assert_eq!([0, 1, 2, 3].map(draw), [true, false, false, false]);
}

#[test]
fn whoever_plays_a_mission_meets_no_alias() {
    for (number, option, point) in [(0, "left", "bridge"), (1, "right", "tree_1")] {
        let mut mission = kept();
        let way = mission.head.variants[0].clone();
        mission.map.respawn_groups = [(name("squad"), vec![name("meeting")])].into();
        let drawn = for_match(mission).draw(&mut |_, all| number % all);
        assert_eq!(drawn.map.respawn_groups[&name("squad")], [name(point)]);
        assert!(!drawn.save().contains("\"meeting\""), "{option}");
        let has = |option: &Choice| drawn.has(&way.name, &option.name);
        let had: Vec<Name> = way.options.iter().filter(|option| has(option)).map(|option| option.name.clone()).collect();
        assert_eq!(had, [name(option)]);
    }
}

/// The kept mission with a mill in place of the lodge. The mill has these posts, all of them alike, and three men: two villagers, and
/// the weaver, who prefers the post `loft`. The baker comes later.
fn with_a_mill(posts: &str, change: impl FnOnce(&mut Site)) -> Mission {
    let mut mission = kept();
    let mut mill = mission.map.sites.remove(&name("lodge")).unwrap();
    let post = mill.posts[0].clone();
    let posts = names(posts).into_iter();
    mill.posts = posts.map(|name| map::Post { name, ..post.clone() }).collect();
    (mill.reliefs, mill.gatherings, mill.when_wary) = Default::default();
    change(&mut mill);
    mission.map.sites.insert(name("mill"), mill);
    let villagers = mission.cast.groups.get_mut(&name("villagers")).unwrap();
    villagers.life = Some(Routine::Site(name("mill")));
    let weaver = villagers.people.iter_mut().find_map(|people| match people {
        People::Character(character) if character.name == name("weaver") => Some(character),
        People::Character(_) | People::Unnamed { .. } | People::Wave { .. } => None,
    });
    weaver.unwrap().prefers = Some(name("loft"));
    mission
}

/// The mission with these numbers for the posts, one after the other.
fn with_posts(mission: Mission, numbers: &[i64]) -> Drawn {
    let mut numbers = numbers.iter();
    let drawn = for_match(mission).draw(&mut |which, all| match which {
        Draw::Posts => *numbers.next().expect("a draw less").min(&(all - 1)),
        Draw::Options | Draw::Routes | Draw::Places | Draw::Stashes | Draw::Circles => 0,
    });
    assert_eq!(numbers.len(), 0, "a draw more");
    drawn
}

fn posts(mission: &Drawn) -> Vec<&str> {
    mission.map.sites[&name("mill")].posts.iter().map(|post| post.name.as_str()).collect()
}

#[test]
fn a_camp_mans_as_many_posts_as_it_has_men_first_those_that_are_always_manned() {
    let mission = with_a_mill("door weir yard loft roof", |mill| mill.posts[3].always = true);
    assert_eq!(posts(&with_posts(mission.clone(), &[0, 0])), ["door", "weir", "loft"]);
    assert_eq!(posts(&with_posts(mission, &[3, 1])), ["weir", "loft", "roof"]);
}

/// Of the first draw, with every number that chance can give.
#[test]
fn a_post_is_drawn_as_often_as_its_weight_says() {
    let mission = with_a_mill("door weir yard loft", |mill| {
        (mill.posts[0].always, mill.posts[1].always) = (true, true);
        mill.posts[2].weight = 3;
    });
    let third = [0, 1, 2, 3].map(|number| posts(&with_posts(mission.clone(), &[number]))[2].to_owned());
    assert_eq!(third, ["yard", "yard", "yard", "loft"]);
}

#[test]
fn a_camp_with_a_man_for_every_post_mans_them_all() {
    let mission = with_a_mill("door loft", |_| {});
    assert_eq!(posts(&with_posts(mission, &[0, 0])), ["door", "loft"]);
}

/// The roof is for after an alarm: it is there whatever is drawn, and no man less has a post for it. The loft is not drawn, but it
/// is to be kept after an alarm: so it is manned then, and no sooner.
#[test]
fn an_alarm_mans_its_posts_whatever_is_drawn() {
    let mission = with_a_mill("roof door weir yard loft", |mill| {
        mill.when_wary = Some(WhenWary {
            keep: names("door loft"),
            man: names("roof"),
            leave: names("yard"),
            pairs: false,
            boss_inside: false,
        });
    });
    let drawn = with_posts(mission, &[0, 0, 0]);
    assert_eq!(posts(&drawn), ["roof", "door", "weir", "yard", "loft"]);
    let mill = &drawn.map.sites[&name("mill")];
    let calm: Vec<&str> = mill.manned_while_calm().map(|post| post.name.as_str()).collect();
    assert_eq!(calm, ["door", "weir", "yard"]);
    let wary = mill.when_wary.as_ref().unwrap();
    assert_eq!([&wary.keep, &wary.man, &wary.leave], [&names("door"), &names("roof loft"), &names("yard")]);
}

/// The loft is not drawn. The fire keeps two of its three places, and the bench only one.
#[test]
fn nothing_names_a_post_that_is_not_manned() {
    let mission = with_a_mill("door weir yard loft", |mill| {
        let lodge = kept_mission().map.sites[&name("lodge")].clone();
        mill.reliefs = ["door", "loft"].map(|post| map::Relief { post: name(post), ..lodge.reliefs[0].clone() }).into();
        let gathering = |posts| map::Gathering { posts: names(posts), ..lodge.gatherings[&name("fire")].clone() };
        mill.gatherings = [(name("fire"), gathering("door weir loft")), (name("bench"), gathering("yard loft"))].into();
    });
    let drawn = with_posts(mission, &[0, 0, 0]);
    let mill = &drawn.map.sites[&name("mill")];
    let reliefs: Vec<&Name> = mill.reliefs.iter().map(|relief| &relief.post).collect();
    assert_eq!(reliefs, [&name("door")]);
    let gatherings: Vec<_> = mill.gatherings.iter().map(|(name, gathering)| (name.as_str(), &gathering.posts)).collect();
    assert_eq!(gatherings, [("fire", &names("door weir"))]);
    assert_eq!(drawn.cast.character(&name("weaver")).prefers, None);
}

/// Two patrols and a post that is a walk. The first has two ways, and the other two have no choice.
fn with_walks(first: &str, second: &str, post: &str) -> Mission {
    let mut mission = with_a_mill("round", |mill| mill.posts[0].place = PostPlace::Route(names(post)));
    let patrol = |routes| Some(Routine::Patrol(Patrol { routes: names(routes), formation: None, gap: None }));
    mission.cast.groups.get_mut(&name("herd")).unwrap().life = patrol(first);
    mission.cast.groups.get_mut(&name("idle")).unwrap().life = patrol(second);
    mission
}

#[test]
fn a_walk_has_one_way_and_nobody_elses_while_another_is_left() {
    let ways = |mission: Mission, number: i64| {
        let drawn = for_match(mission).draw(&mut |which, all| if which == Draw::Routes { number % all } else { 0 });
        let of_group = |group: &str| match &drawn.cast.groups[&name(group)].life {
            Some(Routine::Patrol(patrol)) => patrol.routes.clone(),
            life => panic!("{life:?}"),
        };
        let PostPlace::Route(round) = drawn.map.sites[&name("mill")].posts[0].place.clone() else {
            panic!("the post is no walk");
        };
        [of_group("herd"), of_group("idle"), round].concat()
    };
    for number in 0..6 {
        let ways = ways(with_walks("brook loop lane", "brook", "loop"), number);
        assert_eq!(ways, names("lane brook loop"), "{number}");
    }
    let free = with_walks("brook loop", "lane", "path");
    assert_eq!([ways(free.clone(), 0), ways(free, 1)], [names("brook lane path"), names("loop lane path")]);
    // Whatever the first two take, they leave the third a way of its own.
    for number in 0..6 {
        let ways: BTreeSet<Name> = ways(with_walks("brook loop", "loop lane", "brook lane"), number).into_iter().collect();
        assert_eq!(ways.len(), 3, "{number}: {ways:?}");
    }
    let shared = with_walks("brook loop", "brook", "loop");
    assert_eq!(ways(shared, 1), names("loop brook loop"), "none is left");
}

#[test]
fn a_test_has_the_options_it_names_and_the_rest_by_its_seed() {
    let mut mission = kept();
    let mut time = mission.head.variants[0].clone();
    time.name = name("time");
    mission.head.variants.push(time);
    let trial = |seed, draws| Trial {
        humans: 1,
        level: name("normal"),
        seed,
        draws,
        lies: Vec::new(),
        from: None,
        acts: Vec::new(),
        posts: Vec::new(),
        routes: Vec::new(),
        stages: Vec::new(),
        expect: Vec::new(),
    };
    let is_left = |trial: Trial, variant: &str| {
        for_match(mission.clone())
            .draw_for(&trial)
            .has(&name(variant), &name("left"))
    };
    let by_seed = |variant: &str, draws: &[(Name, Name)]| {
        (0..32)
            .map(|seed| is_left(trial(seed, draws.to_vec()), variant))
            .collect::<Vec<_>>()
    };
    let free = by_seed("time", &[]);
    assert_eq!(by_seed("time", &[]), free);
    assert!(free.contains(&true) && free.contains(&false), "{free:?}");
    let named = [(name("way"), name("left"))];
    assert_eq!(by_seed("way", &named), vec![true; 32]);
    // Naming one variant's option leaves the others' draws as they were.
    assert_eq!(by_seed("time", &named), free);
}

#[test]
fn a_test_mans_the_posts_that_it_names_and_draws_the_others() {
    let mission = with_a_mill("door weir yard loft", |_| {});
    for seed in 0..32 {
        let trial = Trial {
            humans: 1,
            level: name("normal"),
            seed,
            draws: Vec::new(),
            lies: Vec::new(),
            from: None,
            acts: Vec::new(),
            posts: names("loft"),
            routes: Vec::new(),
            stages: Vec::new(),
            expect: Vec::new(),
        };
        let drawn = for_match(mission.clone()).draw_for(&trial);
        assert!(posts(&drawn).contains(&"loft"), "{:?}", posts(&drawn));
        assert_eq!(posts(&drawn).len(), 3);
    }
}

#[test]
fn a_test_walks_the_route_that_it_names_and_no_other_walk_draws_it() {
    let mission = with_walks("brook loop", "brook loop", "lane");
    for seed in 0..32 {
        let trial = Trial {
            humans: 1,
            level: name("normal"),
            seed,
            draws: Vec::new(),
            lies: Vec::new(),
            from: None,
            acts: Vec::new(),
            posts: Vec::new(),
            routes: names("loop"),
            stages: Vec::new(),
            expect: Vec::new(),
        };
        let drawn = for_match(mission.clone()).draw_for(&trial);
        let walks = ["herd", "idle"].map(|group| match &drawn.cast.groups[&name(group)].life {
            Some(Routine::Patrol(patrol)) => patrol.routes.clone(),
            life => panic!("{life:?}"),
        });
        assert!(walks.contains(&names("loop")), "{walks:?}");
    }
}

/// With every number that chance can give.
#[test]
fn a_thing_lies_at_one_of_its_places() {
    let places = |number: i64| {
        let mut mission = kept();
        mission.carried.get_mut(&name("sack")).unwrap().at = names("bridge tree_1 well");
        let drawn = for_match(mission).draw(&mut |which, all| match which {
            Draw::Places => {
                assert_eq!(all, 3);
                number
            }
            Draw::Options | Draw::Posts | Draw::Routes | Draw::Stashes | Draw::Circles => 0,
        });
        drawn.carried[&name("sack")].at.clone()
    };
    assert_eq!(
        [0, 1, 2].map(places),
        ["bridge", "tree_1", "well"].map(names)
    );
}

#[test]
fn the_middle_of_a_circle_is_aside_of_its_thing_and_well_inside() {
    let away = |number: fn(i64) -> i64| {
        let drawn = for_match(kept()).draw(&mut |which, all| match which {
            Draw::Circles => number(all),
            _ => 0,
        });
        let thing = Position { x: 0.0, y: 0.0, z: 0.0 };
        let middle = drawn.middle_of_circle(&name("sack"), thing, Metres(10.0));
        middle.x.hypot(middle.z)
    };
    assert!((away(|_| 0) - 2.0).abs() < 1e-9);
    assert!((away(|all| all - 1) - 7.0).abs() < 1e-9);
}

#[test]
fn a_test_has_a_thing_where_it_says_and_reads_an_alias_as_the_draw_gives_it() {
    let mut mission = with_a_mill("door weir yard loft roof", |_| {});
    mission.carried.get_mut(&name("sack")).unwrap().at = names("bridge tree_1 well");
    for option in &mut mission.head.variants[0].options {
        option.aliases.push(Alias { name: name("high"), names: name("roof") });
        option.aliases.push(Alias { name: name("deep"), names: name("well") });
    }
    for seed in 0..32 {
        let trial = Trial {
            humans: 1,
            level: name("normal"),
            seed,
            draws: Vec::new(),
            lies: vec![(name("sack"), name("deep"))],
            from: None,
            acts: Vec::new(),
            posts: names("high"),
            routes: Vec::new(),
            stages: Vec::new(),
            expect: Vec::new(),
        };
        let drawn = for_match(mission.clone()).draw_for(&trial);
        assert_eq!(drawn.carried[&name("sack")].at, names("well"), "{seed}");
        assert!(posts(&drawn).contains(&"roof"), "{seed}: {:?}", posts(&drawn));
    }
}
