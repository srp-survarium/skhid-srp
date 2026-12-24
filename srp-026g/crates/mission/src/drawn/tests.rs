use super::*;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// The kept mission. Its variant `way` has the options `left` and `right`, and `meeting` is the bridge with the one and
/// a tree with the other.
fn kept() -> Mission {
    Mission::load(include_str!(
        "../../../mission-content/src/compile/first.json"
    ))
    .unwrap()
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
