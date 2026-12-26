use mission::{Mission, Name, Span};

use crate::compile::tests::{compiled, texts as small};
use crate::files::tests::Game;
use crate::files::{Texts, read};

const SITES: &str = "format 1
map \"meadow\"
site lodge center=bridge {
    post door guard prio=40 at=bridge
    post fire guard prio=20 at=room
    post yard guard prio=10 at=tree_1
    post back guard prio=5 at=room
    entry at=room
}
site shed center=tree_1 {
    post plank guard prio=2 at=tree_1
    post bale guard prio=1 at=bridge
}
";

const ROUTES: &str = "format 1
map \"meadow\"
route brook {
    stop at=bridge
    stop at=tree_1
}
";

const RETURNS: &str = "returns of=herd name=villager look=villager profile=guide";

const CAST: &str = "format 1
side locals with-players=#true
side millers
group villagers side=locals {
    character baker name=villager look=villager profile=guide {
        starts at=meeting pose=sit
        needed if-dead=restart why=\"The baker is dead.\"
    }
}
group herd side=millers {
    characters 2 name=villager look=villager profile=guide
    life {
        site shed
    }
}
group lodgers side=millers {
    characters 1 name=villager look=villager profile=guide
    life {
        site lodge
    }
    returns of=herd name=villager look=villager profile=guide
}
";

/// The small mission with a herd whose dead return to the lodgers.
fn texts() -> Texts {
    let mut texts = small();
    texts.insert("first/cast.kdl".to_owned(), CAST.to_owned());
    texts.insert("maps/meadow/sites.kdl".to_owned(), SITES.to_owned());
    texts.insert("maps/meadow/routes.kdl".to_owned(), ROUTES.to_owned());
    texts.get_mut("maps/meadow/points.kdl").unwrap().push_str("point room x=6 y=0 z=0\n");
    texts
}

fn changed(path: &str, from: &str, to: &str) -> Result<Mission, Vec<String>> {
    let mut texts = texts();
    let text = texts.get_mut(path).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    *text = text.replacen(from, to, 1);
    compiled(&texts)
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// What is told of the `returns` line when this stands for that in the file.
fn told(path: &str, from: &str, to: &str) -> Vec<String> {
    let told = changed(path, from, to).err().unwrap_or_default();
    let of_returns = told.into_iter().filter_map(|fault| fault.strip_prefix("first/cast.kdl:21: ").map(str::to_owned));
    of_returns.collect()
}

#[test]
fn a_returns_line_that_says_no_number_has_as_many_return_as_there_are_players() {
    let mission = compiled(&texts()).unwrap();
    let returns = &mission.cast.groups[&name("lodgers")].returns[0];
    assert_eq!((returns.of.as_str(), returns.count, returns.per_player, returns.most), ("herd", 1, Some(1.0), 3));
    assert_eq!(returns.after, Span { low: 20.0, high: 60.0 });
    assert!(returns.from.is_empty());
}

#[test]
fn each_return_has_somebody_to_come_for_and_a_way_and_a_post() {
    let own = RETURNS.replace("of=herd", "of=lodgers");
    let told_of_itself = told("first/cast.kdl", RETURNS, &own);
    assert!(told_of_itself.contains(&"a group's own dead do not return to it: 'of' names another group".to_owned()), "{told_of_itself:?}");
    let many = format!("{RETURNS} count=3 most=3");
    assert_eq!(told("first/cast.kdl", RETURNS, &many), ["up to 3 can return, and 'herd' has 2 men who could die: 'most' is that many at the most"]);
    assert_eq!(
        told("maps/meadow/sites.kdl", "    entry at=room\n", ""),
        ["nobody can come in: this line has no 'from', and the site 'lodge' has no entry"]
    );
    assert_eq!(
        told("maps/meadow/sites.kdl", "    post fire guard prio=20 at=room\n    post yard guard prio=10 at=tree_1\n    post back guard prio=5 at=room\n", ""),
        ["the site 'lodge' has 1 posts for calm men and 3 who live there or return there: whoever returns would find none free"]
    );
}

#[test]
fn a_group_that_is_not_in_the_cast_is_no_group_to_return_for() {
    let unknown = RETURNS.replace("of=herd", "of=nobody");
    let mut texts = texts();
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    *cast = cast.replace(RETURNS, &unknown);
    let told = read(&texts, "first", &Game).err().unwrap_or_default();
    assert!(told.iter().any(|fault| fault.to_string().contains("nobody")), "{told:?}");
}

#[test]
fn a_group_without_a_site_has_nowhere_for_them() {
    let told = changed("first/cast.kdl", "site lodge", "patrol route=brook").map(drop).unwrap_err();
    assert!(told.iter().any(|fault| fault.ends_with("this group lives at none")), "{told:?}");
}
