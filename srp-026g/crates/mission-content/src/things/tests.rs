use std::collections::BTreeMap;

use mission::things::{Carried, Find, Found};
use mission::words::{EffectKind, ShownHow};
use mission::{Company, Metres, Name, Seconds, Text, Who};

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

/// A thing with lives says what takes them; fire asks for the points that all its lives bear.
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
    not_built(&format!("{relay} hurt-by=fire"), "a target that fire hurts without life=");
    not_built(&format!("{relay} hurt-by=both"), "a target that fire hurts without life=");
    not_built("at=\"tree_1 bridge\" title=\"The relay\" lives=3", "a target at several places");
}

#[test]
fn a_target_that_fire_hurts_has_the_points_that_its_lives_bear() {
    let target = |line: &str| {
        let mut texts = files();
        let things = format!("format 1\ntarget relay at=\"tree_1\" title=\"The relay\" lives=3 {line}\n");
        texts.insert("first/things.kdl".to_owned(), things);
        let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
        texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
        let relay = Name::new("relay").unwrap();
        compiled(&texts, super::targets).map(|mut targets| targets.remove(&relay).unwrap())
    };
    let name_of = |line: &str| {
        let target = target(line).unwrap();
        (target.by_work, target.fire_life, target.fire_per_life())
    };
    assert_eq!(name_of("hurt-by=both life=900"), (true, Some(900), Some(300)));
    assert_eq!(name_of("hurt-by=fire life=200"), (false, Some(200), Some(66)));
    assert_eq!(name_of("hurt-by=work"), (true, None, None));
    assert_eq!(name_of(""), (true, None, None));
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
        within: None,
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
        shown: Some(ShownHow::Area),
        within: Some(Metres(20.0)),
        task: Some(name("find")),
        seconds: Seconds(2.0),
        carriers: vec![
            Who::Character(name("baker")),
            Who::Company(Company::Group(name("villagers"))),
        ],
        deliver: Some(name("tree_1")),
        strike: true,
    };
    let line = "thing sack carried at=\"bridge tree_1\" model=pack title=\"A sack\" shown=area within=20 task=find \
                seconds=2 carriers=\"baker villagers\" deliver=tree_1 strike=#true";
    assert_eq!(carried(line), Ok(whole));
}

#[test]
fn what_no_carried_thing_has_yet_is_told() {
    let line = "thing sack carried at=\"bridge\" carriers=\"humans\"";
    for (value, form) in [
        ("copies=2", "thing copies="),
    ] {
        let told = format!("first/things.kdl:2: '{form}' cannot be compiled yet: nothing plays it");
        assert_eq!(carried(&format!("{line} {value}")), Err(vec![told]));
    }
    let told = "first/things.kdl:2: 'thing' cannot be compiled yet: nothing plays it".to_owned();
    assert_eq!(carried("thing sack levers at=\"bridge tree_1\""), Err(vec![told]));
}

/// The things that are found, of a mission whose one stage has nothing to say of them.
fn finds(line: &str) -> Result<BTreeMap<Name, Find>, Vec<String>> {
    let mut texts = files();
    texts.insert("first/things.kdl".to_owned(), format!("format 1\n{line}\n"));
    let props = "format 1\nprop pack find model=\"bottle\"\n";
    texts.insert("shared/props.kdl".to_owned(), props.to_owned());
    let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
    texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
    texts.insert("first/objectives.kdl".to_owned(), crate::story::tests::OBJECTIVES.to_owned());
    compiled(&texts, |definitions| super::things(definitions).finds)
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn not_yet(form: &str) -> Vec<String> {
    vec![format!("first/things.kdl:2: '{form}' cannot be compiled yet: nothing plays it")]
}

#[test]
fn a_lamp_a_fire_and_a_smoke_have_their_kind_their_place_and_how_they_begin() {
    let mut texts = files();
    let things = "format 1\neffect porch lamp at=\"tree_1\" on=#true\neffect flare smoke at=\"bridge\"\n";
    texts.insert("first/things.kdl".to_owned(), things.to_owned());
    let stage = "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n";
    texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
    let effects = compiled(&texts, super::effects).unwrap();
    let told = |word| {
        let effect = &effects[&name(word)];
        (effect.kind, effect.at.clone(), effect.on)
    };
    assert_eq!(told("porch"), (EffectKind::Lamp, name("tree_1"), true));
    assert_eq!(told("flare"), (EffectKind::Smoke, name("bridge"), false));
}

#[test]
fn a_stash_has_its_places_and_the_time_of_its_search_and_nothing_else_yet() {
    let read = finds("thing sack stash at=\"tree_1 bridge\"").unwrap();
    let at = ["tree_1", "bridge"].map(name).to_vec();
    assert_eq!(read[&name("sack")], Find { at, seconds: Seconds(3.0), what: Found::Stash });
    assert_eq!(finds("thing sack stash at=\"bridge\" seconds=5").unwrap()[&name("sack")].seconds, Seconds(5.0));
    assert_eq!(finds("thing sack stash at=\"bridge\" copies=2").map(|_| ()), Err(not_yet("thing copies=")));
}

#[test]
fn a_document_has_a_name_and_a_page_and_a_key_a_name() {
    let line = "thing paper document at=\"tree_1\" model=pack title=\"A letter\" shown=hidden task=find {\n    page \"Come at dawn.\"\n}";
    let read = finds(line).unwrap();
    let Found::Document { page, shows } = &read[&name("paper")].what else { panic!("{read:?}") };
    assert_eq!(page.written(), "Come at dawn.");
    assert_eq!((shows.title.written(), &shows.task), ("A letter", &Some(name("find"))));
    assert_eq!(shows.shown, Some(ShownHow::Hidden));
    let read = finds("thing latch key at=\"tree_1\" title=\"A latch key\" seconds=2").unwrap();
    assert_eq!(read[&name("latch")].seconds, Seconds(2.0));
    assert!(matches!(&read[&name("latch")].what, Found::Key(named) if named.title.written() == "A latch key"));
    let read = finds("thing latch key at=\"tree_1\" title=\"A latch key\" shown=area within=12").unwrap();
    assert!(matches!(&read[&name("latch")].what, Found::Key(named) if named.within == Some(Metres(12.0))), "{read:?}");
    for (written, shown) in [("exact", ShownHow::Exact), ("area", ShownHow::Area)] {
        let read = finds(&format!("thing latch key at=\"tree_1\" title=\"A latch key\" shown={written}")).unwrap();
        assert!(matches!(&read[&name("latch")].what, Found::Key(named) if named.shown == Some(shown)), "{read:?}");
    }
}

#[test]
fn what_players_could_not_read_or_call_is_refused() {
    let told = |line: &str| finds(line).map(|_| ()).unwrap_err();
    let page = "thing paper document at=\"tree_1\" title=\"A letter\"";
    assert_eq!(told(page), ["first/things.kdl:2: a document is read: it needs a page"]);
    let no_title = "first/things.kdl:2: a document or a key needs title=, the name that players know it by";
    assert_eq!(told("thing latch key at=\"tree_1\""), [no_title]);
    let two = format!("{page} {{\n    page \"One.\"\n    page \"Two.\"\n}}");
    assert_eq!(told(&two), ["first/things.kdl:4: 'page' cannot be compiled yet: nothing plays it"]);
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
