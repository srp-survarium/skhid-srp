use mission::Name;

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
