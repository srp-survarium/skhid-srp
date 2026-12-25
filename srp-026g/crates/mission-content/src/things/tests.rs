use mission::things::{Carried, Stash};
use mission::words::ShownHow;
use mission::{Company, Name, Seconds, Text, Who};

use crate::files::tests::{compiled, files};

pub(crate) const THINGS: &str = "format 1
trap ditch at=\"room meeting\" of=millers
trap gate at=\"bridge\"
thing sack carried at=\"bridge tree_1\" model=pack title=\"A sack\" shown=exact task=find seconds=2 carriers=\"humans baker\" deliver=bridge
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
    let told = &traps("told=\"baker\"").unwrap()[&name("gate")].told;
    assert_eq!(*told, [name("baker")].into());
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

/// What the line of one thing is compiled into, in a mission with a task.
fn carried(line: &str) -> Result<Carried, Vec<String>> {
    let mut texts = files();
    for (path, text) in [
        ("first/things.kdl", format!("format 1\n{line}\n")),
        (
            "first/objectives.kdl",
            crate::story::tests::OBJECTIVES.to_owned(),
        ),
        (
            "shared/props.kdl",
            "format 1\nprop pack carried model=\"bottle\"\n".to_owned(),
        ),
    ] {
        texts.insert(path.to_owned(), text);
    }
    let mut things = compiled(&texts, |definitions| super::things(definitions).carried)?;
    let (name, thing) = things.pop_first().unwrap();
    assert_eq!((name.as_str(), things.len()), ("sack", 0));
    Ok(thing)
}

#[test]
fn a_carried_thing_has_its_places_and_those_who_may_carry_it() {
    let name = |word| Name::new(word).unwrap();
    let least = Carried {
        at: vec![name("bridge")],
        model: None,
        title: None,
        shown: None,
        task: None,
        seconds: Seconds(3.0),
        carriers: vec![Who::Humans],
        deliver: None,
        strike: false,
    };
    let line = "thing sack carried at=\"bridge\" carriers=\"humans\"";
    assert_eq!(carried(line), Ok(least.clone()));
    assert_eq!(carried(&format!("{line} hands=full")), Ok(least));
    let whole = Carried {
        at: vec![name("bridge"), name("tree_1")],
        model: Some(name("pack")),
        title: Some(Text::read("A sack").unwrap()),
        shown: Some(ShownHow::Exact),
        task: Some(name("find")),
        seconds: Seconds(2.0),
        carriers: vec![
            Who::Character(name("baker")),
            Who::Company(Company::Group(name("villagers"))),
        ],
        deliver: Some(name("tree_1")),
        strike: true,
    };
    let line = "thing sack carried at=\"bridge tree_1\" model=pack title=\"A sack\" shown=exact task=find seconds=2 \
                carriers=\"baker villagers\" deliver=tree_1 strike=#true";
    assert_eq!(carried(line), Ok(whole));
}

#[test]
fn what_no_carried_thing_has_yet_is_told() {
    let line = "thing sack carried at=\"bridge\" carriers=\"humans\"";
    for (value, form) in [
        ("within=20", "thing within="),
        ("shown=area", "thing shown=<not exact>"),
        ("shown=hidden", "thing shown=<not exact>"),
    ] {
        let told = format!("first/things.kdl:2: '{form}' cannot be compiled yet: nothing plays it");
        assert_eq!(carried(&format!("{line} {value}")), Err(vec![told]));
    }
    let told = "first/things.kdl:2: 'thing' cannot be compiled yet: nothing plays it".to_owned();
    assert_eq!(carried("thing sack key at=\"bridge\""), Err(vec![told]));
}

#[test]
fn a_stash_has_its_places_and_the_time_of_its_search_and_nothing_else_yet() {
    let stashes = |line: &str| {
        let mut texts = files();
        texts.insert("first/things.kdl".to_owned(), format!("format 1\n{line}\n"));
        let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        compiled(&texts, |definitions| super::things(definitions).stashes)
    };
    let name = |word| Name::new(word).unwrap();
    let read = stashes("thing sack stash at=\"tree_1 bridge\"").unwrap();
    assert_eq!(read[&name("sack")], Stash { at: ["tree_1", "bridge"].map(name).to_vec(), seconds: Seconds(3.0) });
    assert_eq!(stashes("thing sack stash at=\"bridge\" seconds=5").unwrap()[&name("sack")].seconds, Seconds(5.0));
    let not_yet = |form: &str| vec![format!("first/things.kdl:2: '{form}' cannot be compiled yet: nothing plays it")];
    assert_eq!(stashes("thing sack stash at=\"bridge\" copies=2").map(|_| ()), Err(not_yet("thing copies=")));
    assert_eq!(stashes("thing sack key at=\"bridge\" title=\"A key\"").map(|_| ()), Err(not_yet("thing")));
}

#[test]
fn levers_are_two_or_three_places_with_the_time_that_one_stays_held_and_a_title() {
    let levers = |line: &str| {
        let mut texts = files();
        texts.insert("first/things.kdl".to_owned(), format!("format 1\n{line}\n"));
        let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        compiled(&texts, |definitions| super::things(definitions).levers)
    };
    let name = |word| Name::new(word).unwrap();
    let read = levers("thing power levers at=\"tree_1 bridge\" together=6 title=\"Switch\"").unwrap();
    let power = &read[&name("power")];
    assert_eq!(power.at, ["tree_1", "bridge"].map(name).to_vec());
    assert_eq!((power.seconds, power.together), (Seconds(3.0), Seconds(6.0)));
    let told = |what: &str| vec![format!("first/things.kdl:2: {what}")];
    let fault = |line: &str| levers(line).map(|_| ()).unwrap_err();
    assert_eq!(
        fault("thing power levers at=\"bridge\" together=6 title=\"Switch\""),
        told("levers are two or three places, at= names 1")
    );
    assert_eq!(fault("thing power levers at=\"tree_1 bridge\" title=\"Switch\""), told("levers need together="));
    assert_eq!(fault("thing power levers at=\"tree_1 bridge\" together=6"), told("levers need title="));
}
