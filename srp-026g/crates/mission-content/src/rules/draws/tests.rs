use mission::{Alias, Choice, Name, Variant};

use super::Draws;

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// A variant with an option for each of the lists, which says what each alias stands for.
fn variant(word: &str, options: &[&[(&str, &str)]]) -> Variant {
    let options = options.iter().enumerate().map(|(place, aliases)| Choice {
        name: name(&format!("{word}_{place}")),
        weight: None,
        aliases: aliases
            .iter()
            .map(|(alias, thing)| Alias {
                name: name(alias),
                names: name(thing),
            })
            .collect(),
    });
    Variant {
        name: name(word),
        options: options.collect(),
    }
}

#[test]
fn an_alias_stands_for_what_its_options_name() {
    let variants = [variant(
        "way",
        &[&[("gate", "north")], &[("gate", "south")]],
    )];
    let draws = Draws(&variants);
    assert_eq!(draws.names("gate"), ["north", "south"].into());
    assert_eq!(draws.names("north"), ["north"].into());
}

#[test]
fn two_names_can_be_one_thing_only_if_one_way_to_draw_makes_all_of_them_so() {
    let variants = [
        variant(
            "way",
            &[
                &[("gate", "north"), ("yard", "barn")],
                &[("gate", "south"), ("yard", "mill")],
            ],
        ),
        variant("place", &[&[("camp", "north")], &[("camp", "west")]]),
    ];
    let draws = Draws(&variants);
    for (one, other, can) in [
        (vec!["gate"], vec!["north"], true),
        (vec!["gate"], vec!["west"], false),
        (vec!["gate"], vec!["camp"], true),
        (vec!["gate", "yard"], vec!["north", "barn"], true),
        // Each could be, and never both at once.
        (vec!["gate", "yard"], vec!["north", "mill"], false),
        (vec!["gate"], vec!["gate"], true),
        (vec!["gate"], vec!["gate", "yard"], false),
        (vec![], vec![], true),
    ] {
        assert_eq!(draws.can_be_same(&one, &other), can, "{one:?} {other:?}");
    }
}

/// All ways to draw these variants together are more than a computer can hold.
#[test]
fn variants_that_the_words_do_not_depend_on_cost_nothing() {
    let others = (0..60).map(|place| {
        let alias = format!("other_{place}");
        variant(
            &format!("variant_{place}"),
            &[&[(alias.as_str(), "north")], &[(alias.as_str(), "south")]],
        )
    });
    let mut variants: Vec<_> = others.collect();
    variants.push(variant(
        "way",
        &[&[("gate", "north")], &[("gate", "south")]],
    ));
    assert!(Draws(&variants).can_be_same(&["gate"], &["other_7"]));
}
