use mission::{Name, Seconds};
use mission::things::Stash;

use crate::files::tests::{compiled, files};

pub(crate) const THINGS: &str = "format 1
trap ditch at=\"room meeting\" of=millers
trap gate at=\"bridge\"
";

#[test]
fn a_trap_has_its_places_and_the_sides_that_it_spares() {
    let traps = |line: &str| {
        let mut texts = files();
        let things = format!("format 1\ntrap gate at=\"tree_1 bridge\" {line}\n");
        texts.insert("first/things.kdl".to_owned(), things);
        // The small mission's own stage is about a thing that is not here.
        let stage =
            "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        let cast = texts.get_mut("first/cast.kdl").unwrap();
        cast.push_str("side guards\nside bakers\n");
        compiled(&texts, super::traps)
    };
    let name = |word| Name::new(word).unwrap();
    for (line, sides) in [
        ("", vec![]),
        ("of=guards", vec!["guards"]),
        ("spares=\"locals bakers\"", vec!["locals", "bakers"]),
        // Its own word counts, whoever laid it.
        ("of=guards spares=\"locals\"", vec!["locals"]),
    ] {
        let trap = &traps(line).unwrap()[&name("gate")];
        assert_eq!(trap.at, ["tree_1", "bridge"].map(name), "{line}");
        assert_eq!(trap.spares, sides.into_iter().map(name).collect(), "{line}");
    }
    let told = "first/things.kdl:2: 'trap told=' cannot be compiled yet: nothing plays it";
    assert_eq!(traps("told=\"baker\""), Err(vec![told.to_owned()]));
}

#[test]
fn a_stash_has_its_places_and_the_time_of_its_search_and_nothing_else_yet() {
    let stashes = |line: &str| {
        let mut texts = files();
        texts.insert("first/things.kdl".to_owned(), format!("format 1\n{line}\n"));
        let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        compiled(&texts, super::stashes)
    };
    let name = |word| Name::new(word).unwrap();
    let read = stashes("thing sack stash at=\"tree_1 bridge\"").unwrap();
    assert_eq!(read[&name("sack")], Stash { at: ["tree_1", "bridge"].map(name).to_vec(), seconds: Seconds(3.0) });
    assert_eq!(stashes("thing sack stash at=\"bridge\" seconds=5").unwrap()[&name("sack")].seconds, Seconds(5.0));
    let not_yet = |form: &str| vec![format!("first/things.kdl:2: '{form}' cannot be compiled yet: nothing plays it")];
    assert_eq!(stashes("thing sack stash at=\"bridge\" copies=2").map(|_| ()), Err(not_yet("thing copies=")));
    assert_eq!(stashes("thing sack key at=\"bridge\" title=\"A key\"").map(|_| ()), Err(not_yet("thing")));
}
