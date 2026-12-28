use mission::Name;
use mission::ambush::{Ambush, Post, Spring, Withdrawal};
use mission::story::{Deed, Event, Happening, Order, Step};
use mission::{Metres, Mission, Seconds};

use crate::compile::tests::{compiled, texts as small};
use crate::files::Texts;

const AMBUSH: &str = "format 1
ambush brook group=villagers {
    post at=bridge face=tree_1
    post at=tree_1 face=bridge rear=#true
    kill area=bridge_end
    spring carrier-of=sack
    then to=ford after=30 dead=1
    tell remark=quiet
}
";

const TELL: &str = "format 1
remark quiet baker enter=ford_side if=\"carried(sack) == 1\" {
    line \"Too quiet.\"
}
";

const STAGE: &str = "format 1
stage crossing {
    on entered {
        set bell_rung 1
    }
    on taken=sack {
        order villagers {
            ambush brook
        }
    }
    on sprung=brook {
        set bell_rung 0
    }
    on enter=bridge_end if=\"bell_rung == 1\" {
        win
    }
}
";

/// The small mission with an ambush on the way of whoever carries the sack: its remark is made at a ford far off.
fn texts() -> Texts {
    let mut texts = small();
    for (path, text) in [
        ("first/encounters/brook.kdl", AMBUSH),
        ("first/remarks.kdl", TELL),
        ("first/stages/crossing.kdl", STAGE),
        ("first/things.kdl", "format 1\nthing sack carried at=\"bridge tree_1\" carriers=\"humans baker\"\n"),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    for (path, more) in [
        ("maps/meadow/points.kdl", "point ford x=40 y=0 z=0\n"),
        ("maps/meadow/areas.kdl", "area ford_side circle at=ford r=3\n"),
    ] {
        texts.get_mut(path).unwrap().push_str(more);
    }
    texts
}

fn changed(changes: &[(&str, &str, &str)]) -> Result<Mission, Vec<String>> {
    let mut texts = texts();
    for (path, from, to) in changes {
        let text = texts.get_mut(*path).unwrap();
        assert!(text.contains(from), "{path} has no {from:?}");
        *text = text.replacen(from, to, 1);
    }
    compiled(&texts)
}

/// Whether the ambush, which starts on line 2 of its file, is told that and nothing else.
fn is_told(changes: &[(&str, &str, &str)], told: &str) {
    let expected = format!("first/encounters/brook.kdl:2: {told}");
    assert_eq!(changed(changes).map(drop), Err(vec![expected]), "{changes:?}");
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

#[test]
fn an_ambush_its_order_and_its_spring_are_compiled() {
    let spring = ("first/stages/crossing.kdl", "set bell_rung 0", "set bell_rung 0\n        spring brook");
    let mission = changed(&[spring]).unwrap();
    let post = |at: &str, face: &str, rear| Post { at: name(at), face: name(face), rear };
    let expected = Ambush {
        group: name("villagers"),
        posts: vec![post("bridge", "tree_1", false), post("tree_1", "bridge", true)],
        kill: name("bridge_end"),
        spring: Spring { carrier_of: Some(name("sack")), near: Metres(6.0) },
        withdraw: Some(Withdrawal { to: name("ford"), after: Some(Seconds(30.0)), dead: Some(1) }),
        tells: vec![name("quiet")],
    };
    assert_eq!(mission.ambushes[&name("brook")], expected);
    assert!(mission.is_tell(&name("quiet")));
    let mut rules = mission.stages[&name("crossing")].rules.iter();
    let sprung = rules.find(|rule| rule.on == Event::Happening(Happening::Sprung(name("brook")))).unwrap();
    assert!(sprung.steps.contains(&Step::Deed(Deed::Spring(name("brook")))));
    let mut ordered = Vec::new();
    mission.every_step(|step| {
        if let Step::Deed(Deed::Order { order, .. }) = step {
            ordered.push(order.clone());
        }
    });
    assert_eq!(ordered, [Order::Ambush(name("brook"))]);
}

#[test]
fn an_ambush_that_nothing_springs_is_refused_unless_a_step_does() {
    let no_carrier = [
        ("first/encounters/brook.kdl", " carrier-of=sack", ""),
        ("first/remarks.kdl", "carried(sack) == 1", "alive(villagers) >= 1"),
    ];
    let told = "nothing springs it but its men being found: give its spring line carrier-of=, or a rule the step 'spring'";
    is_told(&no_carrier, told);
    let by_a_step = ("first/stages/crossing.kdl", "set bell_rung 0", "spring brook");
    assert_eq!(changed(&[no_carrier[0], no_carrier[1], by_a_step]).map(drop), Ok(()));
}

#[test]
fn only_the_group_of_an_ambush_is_ordered_into_it_and_falls_back_at_a_said_moment() {
    let others = ("first/stages/crossing.kdl", "order villagers", "order baker");
    is_told(&[others], "'baker' is ordered to lie in wait in it, and only its group= does");
    let no_moment = ("first/encounters/brook.kdl", " after=30 dead=1", "");
    is_told(&[no_moment], "its 'then' line says where to and not when: after= or dead=");
}

#[test]
fn a_tell_comes_outside_the_killing_area_and_before_it() {
    let inside = ("first/remarks.kdl", "enter=ford_side", "enter=bridge_end");
    let told = "the remark 'quiet' warns too late: its area reaches into the killing area";
    let at_the_sack = "the remark 'quiet' is made where 'sack' can lie: who takes it there is inside already";
    assert_eq!(
        changed(&[inside]).map(drop),
        Err(vec![
            format!("first/encounters/brook.kdl:2: {told}"),
            format!("first/encounters/brook.kdl:2: {at_the_sack}"),
        ])
    );
    let on_the_sack = ("first/things.kdl", "bridge tree_1", "bridge ford");
    is_told(&[on_the_sack], at_the_sack);
    let nowhere = ("first/remarks.kdl", "enter=ford_side", "entered");
    is_told(&[nowhere], "the remark 'quiet' warns of it, so it is made as the players come to a place: on enter=");
}

#[test]
fn the_only_tell_cannot_be_used_up_before_its_men_lie() {
    let asks = |condition: &str| {
        let written = format!("if=\"{condition}\"");
        changed(&[("first/remarks.kdl", "if=\"carried(sack) == 1\"", &written)]).map(drop)
    };
    for kept in [
        "alive(villagers) >= 1",
        "carried(sack) == 1 and variant(way) == left",
    ] {
        assert_eq!(asks(kept), Ok(()), "{kept}");
    }
    let used_up = "first/encounters/brook.kdl:2: the remark 'quiet' can be used up before its men lie in wait: if= asks alive(its group) >= 1, or carried(the thing whose taking lays it) == 1, and besides them only the variant";
    for lost in ["variant(way) == left", "carried(sack) == 1 and bell_rung == 1", "alive(locals) >= 1"] {
        assert_eq!(asks(lost), Err(vec![used_up.to_owned()]), "{lost}");
    }
    // Said anew, it is never used up; and nothing that is not laid on the taking is told by the thing.
    assert_eq!(changed(&[("first/remarks.kdl", "if=\"carried(sack) == 1\"", "again=60")]).map(drop), Ok(()));
    let laid_at_the_start = ("first/stages/crossing.kdl", "on taken=sack {", "on entered {");
    assert_eq!(changed(&[laid_at_the_start]).map(drop), Err(vec![used_up.to_owned()]));
}
