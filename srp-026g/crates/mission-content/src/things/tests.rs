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

/// A thing with lives that work takes is compiled; what fire would do to it is not built.
#[test]
fn a_target_hurt_by_work_has_its_place_its_lives_and_who_mends_it() {
    let targets = |line: &str| {
        let mut texts = files();
        let things = format!("format 1\ntarget relay {line}\n");
        texts.insert("first/things.kdl".to_owned(), things);
        let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        compiled(&texts, super::targets)
    };
    let name = |word| Name::new(word).unwrap();
    let relay = &targets("at=\"tree_1\" title=\"The relay\" lives=3 mend=5").unwrap()[&name("relay")];
    assert_eq!((&relay.at, relay.lives, relay.mend), (&name("tree_1"), 3, Some(mission::Seconds(5.0))));
    assert_eq!((&relay.work, &relay.of, &relay.task), (&None, &None, &None));

    let not_built = |line: &str, what: &str| {
        let told = format!("first/things.kdl:2: '{what}' cannot be compiled yet: nothing plays it");
        assert_eq!(targets(line).map(|targets| targets.len()), Err(vec![told]), "{line}");
    };
    let relay = "at=\"tree_1\" title=\"The relay\" lives=3";
    not_built(&format!("{relay} hurt-by=fire"), "target hurt-by=fire");
    not_built("at=\"tree_1 bridge\" title=\"The relay\" lives=3", "a target at several places");
}
