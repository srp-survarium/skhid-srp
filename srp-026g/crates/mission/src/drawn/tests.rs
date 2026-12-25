use super::*;
use crate::kept_mission;
use crate::trial::Trial;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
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
        let drawn = for_match(mission.clone()).draw(&mut |all| {
            assert_eq!(all, 4);
            number
        });
        drawn.has(&name("way"), &name("left"))
    };
    assert_eq!([0, 1, 2, 3].map(draw), [true, false, false, false]);
}

#[test]
fn whoever_plays_a_mission_meets_no_alias() {
    for (option, point) in [("left", "bridge"), ("right", "tree_1")] {
        let mut mission = kept();
        let way = mission.head.variants[0].clone();
        mission.map.respawn_groups = [(name("squad"), vec![name("meeting")])].into();
        let options = [(way.name.clone(), name(option))].into();
        let drawn = for_match(mission).drawn(&options).unwrap();
        assert_eq!(drawn.map.respawn_groups[&name("squad")], [name(point)]);
        assert!(!drawn.save().contains("\"meeting\""), "{option}");
        let has = |option: &Choice| drawn.has(&way.name, &option.name);
        assert_eq!(way.options.iter().filter(|option| has(option)).count(), 1);
    }
}

#[test]
fn a_mission_is_not_drawn_while_a_variant_has_no_option_named() {
    let not_drawn = Err(NotDrawn(name("way")));
    assert_eq!(for_match(kept()).drawn(&BTreeMap::new()), not_drawn);
    let of_another = [(name("way"), name("middle"))].into();
    assert_eq!(for_match(kept()).drawn(&of_another), not_drawn);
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
        from: None,
        acts: Vec::new(),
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
