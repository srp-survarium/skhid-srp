use mission::cast::People;
use mission::cutscene::Eye;
use mission::map::Doorway;
use mission::story::{Deed, DoorWord, Event, Fires, Happening, Step};
use mission::{FORM, KEPT_MISSION, Metres, Mission, Name, NameKind, Seconds, Text, TextHash, Unloadable};

use crate::files::tests::{Game, files};
use crate::files::{Texts, read};
use crate::{
    FileFault, cast, compile, encounter, map, scene, shared, story, talk, things, translations,
    trial,
};

/// The small mission without what cannot be compiled yet.
pub(crate) fn texts() -> Texts {
    let mut texts = files();
    texts.remove("first/things.kdl");
    let stage = "format 1
stage crossing {
    on entered {
        set bell_rung 1
    }
    on enter=bridge_end if=\"bell_rung == 1\" {
        win
    }
}
";
    texts.insert("first/stages/crossing.kdl".to_owned(), stage.to_owned());
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    *cast = cast.replace(" pose=sit", "");
    texts
}

pub(crate) fn compiled(texts: &Texts) -> Result<Mission, Vec<String>> {
    let sources = read(texts, "first", &Game).unwrap_or_else(|faults| panic!("{faults:?}"));
    let told = |faults: Vec<FileFault>| faults.iter().map(ToString::to_string).collect();
    compile(&sources, &Game).map_err(told)
}

#[test]
fn a_mission_that_breaks_a_rule_is_not_compiled() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace(
        "set bell_rung 1",
        "checkpoint bridge at=meadow_start\n        set bell_rung 2",
    );
    let told = "first/stages/crossing.kdl:5: 'bell_rung' cannot become 2: its range is 0 to 1";
    assert_eq!(compiled(&texts), Err(vec![told.to_owned()]));
}

/// A match has 19 bodies for one player and 17 for three. The baker, the weaver and the men without a name have theirs from the start, and the villagers
/// are on the players' side: nobody of the wave of four raiders comes in one of theirs.
#[test]
fn a_mission_in_which_somebody_never_gets_a_body_is_not_compiled() {
    let with = |men: u32| {
        let mut texts = full_texts();
        let cast = texts.get_mut("first/cast.kdl").unwrap();
        *cast = cast.replace("characters 2", &format!("characters {men}"));
        compiled(&texts).map(drop)
    };
    assert_eq!(with(14), Ok(()), "three players leave 17 bodies: the wave has one for its four");
    for (men, why) in [(17, "a man of 'raiders' in the wave"), (18, "a match has too few bodies for the men who are there from its start")] {
        let Err(faults) = with(men) else { panic!("{men} are compiled") };
        let [fault] = &faults[..] else { panic!("{faults:?}") };
        assert!(fault.starts_with("first/mission.kdl:") && fault.contains(why), "{fault}");
    }
}

/// Fourteen drifters and the villagers hold all but one of the bodies of a match of two players, so the raiders' wave
/// can come only in bodies of drifters, who are of another side than theirs. A body of the players' side is lent to
/// nobody.
#[test]
fn a_wave_comes_in_the_bodies_of_another_side_but_not_of_the_players() {
    let with_drifters_on = |side: &str| {
        let mut texts = full_texts();
        let cast = texts.get_mut("first/cast.kdl").unwrap();
        let drifters = format!(
            "side wild\ngroup drifters side={side} {{\n    characters 14 look=villager profile=raider name=villager\n    life {{\n        \
             patrol route=brook formation=pair-lead gap=\"3 6\"\n    }}\n}}\ngroup raiders"
        );
        *cast = cast.replacen("group raiders", &drifters, 1);
        compiled(&texts).map(drop)
    };
    assert_eq!(with_drifters_on("wild"), Ok(()));
    let Err(faults) = with_drifters_on("locals") else { panic!("the players' drifters lend their bodies") };
    let [fault] = &faults[..] else { panic!("{faults:?}") };
    assert!(fault.contains("a man of 'raiders' in the wave"), "{fault}");
}

/// A mission with everything that can be compiled, out of the files that the readers' own tests read.
fn full_texts() -> Texts {
    let mut texts = files();
    // A site and a group do not share a name, and an answer needs a question that nobody can ask yet.
    let cast = cast::tests::CAST.replace("meadow_herd", "barn");
    // Nobody of his group can come to hold a post: they walk a patrol.
    let cast = cast.replace(" prefers=door", "");
    // What asks for a name in few places asks for one here.
    let weaver = "        starts at=bridge\n    }";
    let cast = cast.replace(weaver, &format!("        needed if-dead=mill\n{weaver}"));
    // The brief has a row about the pay.
    let offered = "    difficulties normal\n";
    let pays = format!("{offered}    pay bonus=500\n");
    let head = texts["first/mission.kdl"].replace(offered, &pays);
    let head = head.replace("stages crossing", "stages crossing mill");
    // The kept tests are for up to two players.
    let head = head.replace("humans 1 1", "humans 1 2");
    let talk = talk::tests::TALK.replace("hint \"The shop is closed.\"", "release villagers");
    // Profiles for the template group's mix: those of the friends would be refused for hostile people.
    let cast = cast.replace(
        "profile=man name=villager share=2",
        "profile=raider name=villager share=2",
    );
    let cast = cast.replace(
        "profile=guide name=villager share=1",
        "profile=scout name=villager share=1",
    );
    // A wave stands in a stage that nothing leads back to.
    let stage = story::tests::STAGE.replace("goto crossing", "goto mill");
    let mill = "format 1
stage mill {
    on entered {
        wave raiders count=4 per-player=1 from=\"bridge tree_1\" timing=now {
            order {
                stay at=bridge
            }
        }
        encounter defence
        play chat
    }
    on enter=bridge_end {
        win
    }
    on tripped=gate {
        hint \"Mind the grass.\"
    }
}
";
    // No trap lies where another one does or where somebody comes in, whatever is drawn.
    let new = "point well x=9 y=0 z=0 on-ground=#true\npoint pit x=12 y=0 z=0 on-ground=#true\n";
    let looked_at = map::tests::POINTS.replace("point room x=6 y=0 z=0", "point room x=6 y=0 z=0 on-ground=#true");
    let points = format!("{looked_at}{new}");
    let things = things::tests::THINGS.replace("gate at=\"bridge\"", "gate at=\"well\"");
    let things = things.replace("at=\"room meeting\"", "at=\"room pit\" told=\"weaver\"");
    let props = format!(
        "{}prop pack carried model=\"bottle\"\n",
        shared::tests::PROPS
    );
    let profiles = format!(
        "{}profile raider {{\n}}\nprofile scout {{\n}}\n",
        shared::tests::PROFILES
    );
    let sites = map::tests::SITES.replace("site herd", "site lodge");
    let encounters = encounter::tests::ENCOUNTERS.replace("mill", "lodge");
    // A way to the stage it is played in would lead nowhere.
    let scene = scene::tests::SCENE.replace(" goto=mill", "");
    // What this mission does not have: the answer, the searched stash and a restart that could be used.
    let trials = trial::tests::TRIALS
        .replace("        answer stay\n", "")
        .replace("        search sack\n", "")
        .replace("    expect holds=\"restarts-used() == 0\"\n", "");
    for (path, text) in [
        ("shared/factions.kdl", shared::tests::FACTIONS),
        ("shared/props.kdl", &props),
        ("shared/looks.kdl", shared::tests::LOOKS),
        ("shared/profiles.kdl", &profiles),
        ("shared/difficulty.kdl", shared::tests::DIFFICULTIES),
        ("shared/pastimes.kdl", shared::tests::PASTIMES),
        ("shared/barks.tsv", shared::tests::BARKS),
        ("shared/motions.kdl", shared::tests::MOTIONS),
        ("maps/meadow/points.kdl", &points),
        ("maps/meadow/cameras.kdl", map::tests::CAMERAS),
        ("maps/meadow/seats.kdl", map::tests::SEATS),
        ("maps/meadow/areas.kdl", map::tests::AREAS),
        ("maps/meadow/routes.kdl", map::tests::ROUTES),
        ("maps/meadow/sites.kdl", &sites),
        ("first/mission.kdl", &head),
        ("first/cast.kdl", &cast),
        ("first/things.kdl", &things),
        ("first/objectives.kdl", story::tests::OBJECTIVES),
        ("first/stages/crossing.kdl", &stage),
        ("first/stages/mill.kdl", mill),
        ("first/talks/buy.kdl", &talk),
        ("first/scenes/chat.kdl", &scene),
        ("first/encounters/defence.kdl", &encounters),
        ("first/tests/run.kdl", &trials),
        ("first/remarks.kdl", REMARKS),
        ("first/text/de.tsv", translations::tests::TABLE),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    texts
}

#[test]
fn a_rule_can_wait_for_a_group_to_miss_a_mate_or_find_one_dead() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let rules = "on missing=villagers {\n        set bell_rung 1\n    }\n    on body-found=villagers {\n        set bell_rung 1\n    }\n    on entered {";
    *stage = stage.replace("on entered {", rules);
    let mission = compiled(&texts).unwrap();
    let stage = &mission.stages[&Name::new("crossing").unwrap()];
    let villagers = Name::new("villagers").unwrap();
    let on: Vec<_> = stage.rules.iter().map(|rule| rule.on.clone()).collect();
    for heard in [Happening::Missing(villagers.clone()), Happening::BodyFound(villagers)] {
        assert!(on.contains(&Event::Happening(heard)), "{on:?}");
    }
}

const REMARKS: &str = "format 1
remark well baker enter=bridge_end again=30 calm=#true {
    line \"Hm.\"
    line \"Well.\"
}
";

#[test]
fn a_remark_is_compiled_with_its_event_and_its_lines() {
    let mission = compiled(&full_texts()).unwrap();
    let (name, remark) = mission.remarks.first_key_value().expect("the remark");
    assert_eq!(name.as_str(), "well");
    assert_eq!(remark.speaker.as_str(), "baker");
    assert_eq!(remark.fires, Fires::Again(Seconds(30.0)));
    assert!(remark.calm);
    let lines: Vec<_> = remark.lines.iter().map(Text::written).collect();
    assert_eq!(lines, ["Hm.", "Well."]);
}

#[test]
fn a_remark_that_could_not_do_what_it_says_is_refused() {
    let with = |words: &str, lines: &str| {
        let mut texts = full_texts();
        let remarks = format!("format 1\nremark well baker enter=bridge_end {words} {{\n{lines}\n}}\n");
        texts.insert("first/remarks.kdl".to_owned(), remarks);
        compiled(&texts).map(|_| ())
    };
    let (one, two) = ("    line \"Hm.\"", "    line \"Hm.\"\n    line \"Well.\"");
    assert_eq!(with("again=30 each-once=#true low=#true", two), Ok(()));
    for (words, lines, told) in [
        ("again=30 each-once=#true", one, "each-once"),
        ("each-once=#true", two, "each-once"),
        ("point-at=bridge", one, "gesture="),
        ("in-sight=#false", one, "in-sight="),
    ] {
        let faults = with(words, lines).expect_err(words);
        assert!(faults.iter().any(|fault| fault.contains(told)), "{words}: {faults:?}");
    }
}

#[test]
fn a_mission_may_ask_for_more_men_by_its_level_and_its_players() {
    let mut texts = full_texts();
    assert!(texts["shared/difficulty.kdl"].contains("count=1.5"));
    let head = texts.get_mut("first/mission.kdl").unwrap();
    *head = head.replace("difficulties normal", "difficulties normal hard");
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    assert_eq!(cast.matches("characters 2").count(), 1);
    *cast = cast.replace("characters 2", "characters 2 per-player=1");
    assert!(compiled(&texts).is_ok());
}

/// The kept file changes with what a mission is compiled into. `SRP_WRITE_GOLDEN=<that file>` writes it anew.
#[test]
fn a_compiled_mission_is_saved_as_the_kept_file_and_loads_as_it_was() {
    let kept = Mission::load(KEPT_MISSION);
    assert!(
        matches!(kept, Ok(_) | Err(Unloadable::OtherForm(_))),
        "a mission is saved in another way than before: raise FORM in the crate `mission`, then write the kept file anew ({kept:?})"
    );
    let mission = compiled(&full_texts()).unwrap();
    let saved = mission.save();
    if let Some(path) = std::env::var_os("SRP_WRITE_GOLDEN") {
        std::fs::write(path, &saved).unwrap();
    }
    assert_eq!(
        saved, KEPT_MISSION,
        "write the kept file anew if this is meant"
    );
    assert_eq!(Mission::load(&saved), Ok(mission));
}

#[test]
fn a_text_that_is_no_mission_of_this_form_is_refused() {
    let saved = compiled(&full_texts()).unwrap().save();
    let refused = |old: &str, new: &str| {
        assert!(saved.contains(old), "{old}");
        Mission::load(&saved.replacen(old, new, 1)).unwrap_err()
    };
    // One digit more before the form's number, whatever it is: 3 becomes 13.
    let other = refused("\"form\": ", "\"form\": 1");
    assert!(matches!(other, Unloadable::OtherForm(_)), "{other:?}");
    let told = other.to_string();
    assert!(
        told.starts_with("the mission was compiled in form 1"),
        "{told}"
    );

    let unread = |old: &str, new: &str| match refused(old, new) {
        Unloadable::Unread(why) => why,
        other => panic!("{new}: {other:?}"),
    };
    unread("\"form\"", "\"from\"");
    unread("\"version\": 1", "\"version\": 1.5");
    let why = unread("\"camper\"", "\"farmer\"");
    assert!(why.starts_with("'farmer' is none of role"), "{why}");
    let why = unread("\"meadow_start\"", "\"Meadow\"");
    assert!(why.starts_with("'Meadow' is no name"), "{why}");

    let distances = "      \"distances\": null,\n";
    let strange = format!("{distances}      \"weather\": \"rain\",\n");
    for (old, new) in [
        (distances, ""),
        (distances, strange.as_str()),
        ("\"time_limit\": 60.0", "\"time_limit\": 61.0"),
        ("\"hash\": \"", "\"hash\": \"0"),
    ] {
        assert_eq!(refused(old, new), Unloadable::Unlike, "{new}");
    }
    let told = Unloadable::Unlike.to_string();
    assert!(
        told.starts_with("this is not as this build saves a mission"),
        "{told}"
    );
}

#[test]
fn a_mission_that_is_cut_off_is_refused_wherever_it_ends() {
    let saved = compiled(&full_texts()).unwrap().save();
    let whole = saved.trim_end();
    for end in (0..whole.len()).step_by(101) {
        let loaded = Mission::load(&whole[..end]);
        assert!(matches!(loaded, Err(Unloadable::Unread(_))), "{end}");
    }
}

#[test]
fn a_mission_that_lacks_what_it_names_is_not_loaded() {
    let mut mission = compiled(&full_texts()).unwrap();
    mission.map.routes.clear();
    let why = Mission::load(&mission.save()).unwrap_err();
    let told = "the mission asks for the route 'loop', which it does not have";
    assert_eq!(why.to_string(), told);
}

#[test]
fn a_line_that_counts_what_the_mission_lacks_is_not_loaded() {
    let whole = compiled(&full_texts()).unwrap();
    let with = |line: &str| {
        let mut mission = whole.clone();
        mission.head.about = Text::read(line).unwrap();
        Mission::load(&mission.save()).map(drop)
    };
    for line in [
        "{n:villagers} men",
        "One.|{now:bell_rung}.",
        "One.|{now:locals}.",
        "One.|{left:find}.",
    ] {
        assert_eq!(with(line), Ok(()), "{line}");
    }
    for (line, kind) in [
        ("{n:locals} men", NameKind::Group),
        ("One.|{now:find}.", NameKind::Counted),
        ("One.|{left:villagers}.", NameKind::Objective),
    ] {
        let why = with(line).unwrap_err();
        assert!(
            matches!(why, Unloadable::Unknown { kind: own, .. } if own == kind),
            "{line}"
        );
    }
}

#[test]
fn an_alias_becomes_what_the_drawn_option_names() {
    let name = |word: &str| Name::new(word).unwrap();
    let mission = compiled(&texts()).unwrap();
    let mission = Mission::load(&mission.save()).unwrap();
    let mission = mission.for_match(&name("normal"), 1).unwrap();
    for (option, point) in [(0, "bridge"), (1, "tree_1")] {
        let mission = mission.clone().draw(&mut |_, all| option % all);
        let [People::Character(baker)] = &mission.cast.groups[&name("villagers")].people[..] else {
            panic!("{:?}", mission.cast);
        };
        assert_eq!(baker.starts.as_ref().unwrap().at, name(point));
        assert!(!mission.save().contains("\"meeting\""), "{option}");
    }
}

/// The lists of the language without what they say of their rows, and the checker's rules and refusals without
/// their comments.
fn rules_as_written() -> String {
    let lists = include_str!("../../schema.txt").lines();
    let lists = lists.filter(|line| !line.starts_with('#'));
    let mut written: String = lists
        .filter_map(|line| line.rsplit_once('|'))
        .map(|(form, _meaning)| format!("{}\n", form.trim_end()))
        .collect();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.join("rules.rs"), src.join("unfit.rs")];
    let mut folders = vec![src.join("rules")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_name().is_some_and(|name| name != "tests.rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap();
        let code = text.lines().map(str::trim);
        let code = code.filter(|line| !line.is_empty() && !line.starts_with("//"));
        written.extend(code.map(|line| format!("{line}\n")));
    }
    written
}

/// A server trusts a compiled mission by its form number and hash alone, so the number changes with the rules.
/// `SRP_WRITE_RULES=1` writes the record anew.
#[test]
fn a_change_of_the_rules_raises_the_form_number() {
    const RECORD: &str = include_str!("rules.kept");
    let digest = TextHash::of(&rules_as_written()).to_string();
    let now = format!("{FORM} {digest}\n");
    let (form, recorded) = RECORD.trim_end().split_once(' ').unwrap_or_default();
    assert!(
        recorded == digest || form != FORM.to_string(),
        "a rule of the compiler changed: raise FORM in the crate `mission`, then write the record with SRP_WRITE_RULES=1"
    );
    if std::env::var_os("SRP_WRITE_RULES").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compile/rules.kept");
        std::fs::write(path, &now).unwrap();
    }
    assert_eq!(
        now.trim_end(),
        RECORD.trim_end(),
        "write the record anew with SRP_WRITE_RULES=1"
    );
}

#[test]
fn a_chapter_is_compiled_with_what_its_stages_share() {
    let mut texts = texts();
    let head = texts.get_mut("first/mission.kdl").unwrap();
    *head = head.replace("stages crossing", "stages crossing barn");
    let crossing = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *crossing = crossing.replace("        win\n", "        goto barn\n");
    for (path, lines) in [
        ("objectives", "objective light order=1 {\n    goal \"Light it.\"\n}"),
        ("stages/mill/chapter", "chapter mill {\n    goal light timer=dusk\n    corpses fade=20\n    on entered {\n        end-fight\n    }\n}"),
        ("stages/mill/barn", "stage barn {\n    on entered {\n        timer dusk 30\n    }\n    on timer=dusk {\n        win\n    }\n}"),
    ] {
        texts.insert(format!("first/{path}.kdl"), format!("format 1\n{lines}\n"));
    }
    let mission = compiled(&texts).unwrap_or_else(|faults| panic!("{faults:?}"));
    let name = |word: &str| Name::new(word).unwrap();
    let chapter = &mission.chapters[&name("mill")];
    let goal = chapter.goal.as_ref().expect("the chapter's goal");
    assert_eq!((&goal.objective, goal.timer.as_ref()), (&name("light"), Some(&name("dusk"))));
    assert_eq!(chapter.corpses, Some(Seconds(20.0)));
    assert_eq!(chapter.rules[0].steps, [Step::Deed(Deed::EndFight)]);
    let of_stage = |stage: &str| mission.stages[&name(stage)].chapter.clone();
    assert_eq!([of_stage("crossing"), of_stage("barn")], [None, Some(name("mill"))]);
    assert_eq!(Mission::load(&mission.save()), Ok(mission));
}

/// The small mission with a short scene of these lines, which its first stage shows.
fn with_a_cutscene(lines: &str) -> Result<Mission, Vec<String>> {
    let mut texts = texts();
    let cutscene = format!("format 1\ncutscene arrival most=16 {{\n{lines}\n}}\n");
    texts.insert("first/scenes/arrival.kdl".to_owned(), cutscene);
    texts.insert("maps/meadow/cameras.kdl".to_owned(), map::tests::CAMERAS.to_owned());
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    *stage = stage.replace("set bell_rung 1", "set bell_rung 1\n        show arrival");
    compiled(&texts)
}

#[test]
fn a_short_scene_is_compiled_with_its_shots_and_what_stands_beside_them() {
    let mission = with_a_cutscene(
        "    mark at=bridge
    needs calm-within=60 together=10 wait=20
    actors baker
    shot along=\"loft floor\" look-at=bridge for=5 zoom=35 {
        say baker \"Look.\" {
            at-share 50 {
                set bell_rung 0
            }
        }
        at 2 {
            set bell_rung 1
        }
    }
    shot close=baker for=4 through=black
    captions-only {
        say baker \"Look.\"
    }",
    )
    .unwrap_or_else(|faults| panic!("{faults:?}"));
    let arrival = &mission.cutscenes[&name("arrival")];
    let [first, close] = &arrival.shots[..] else {
        panic!("{:?}", arrival.shots);
    };
    assert_eq!(first.eye, Eye::Along(vec![name("loft"), name("floor")]));
    assert!(!first.through_black && close.through_black);
    assert_eq!(close.eye, Eye::Close(name("baker")));
    let after: Vec<Seconds> = first.steps.iter().filter_map(|step| match step {
        Step::Beside { after, steps: _ } => Some(*after),
        _ => None,
    }).collect();
    assert_eq!(after, [Seconds(2.0)]);
    let shares = first.steps.iter().find_map(|step| match step {
        Step::Deed(Deed::Say { shares, .. }) => Some(shares.len()),
        _ => None,
    });
    assert_eq!(shares, Some(1));
    assert_eq!(arrival.captions_only.len(), 1);
    assert!(arrival.needs.is_some() && !arrival.always);
}

#[test]
fn a_shot_that_is_told_no_way_or_two_or_nothing_to_look_at_is_refused() {
    for (shot, told) in [
        ("shot look-at=bridge for=3", "goes one way"),
        ("shot to=floor look-at=bridge for=3", "goes one way"),
        ("shot from=loft close=baker for=3", "goes one way"),
        ("shot from=loft for=3", "says look-at="),
        ("shot close=baker look-at=bridge for=3", "says look-at="),
    ] {
        let Err(faults) = with_a_cutscene(&format!("    actors baker\n    {shot}")) else {
            panic!("{shot} is compiled");
        };
        assert!(faults.iter().any(|fault| fault.contains(told)), "{shot}: {faults:?}");
    }
}

#[test]
fn a_short_scene_that_passes_its_most_is_refused_with_the_language_and_the_time() {
    // Before and after the shot the players are held for 3.8 s, so a shot of 13 s passes the most of 16 s.
    let faults = with_a_cutscene("    shot close=baker for=13").unwrap_err();
    let told = "the scene takes 16.8 s in en, and its most= is 16.0 s: shorten its lines or its shots";
    assert_eq!(faults, [format!("first/scenes/arrival.kdl:2: {told}")]);
}

#[test]
fn a_shot_that_its_waits_hold_longer_counts_with_them() {
    let faults = with_a_cutscene("    shot close=baker for=4 {\n        wait 14\n    }").unwrap_err();
    assert!(faults.iter().any(|fault| fault.contains("the scene takes 17.8 s")), "{faults:?}");
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

#[test]
fn a_choice_is_compiled_and_loaded_with_the_rules_that_ask_its_answer() {
    let mut texts = texts();
    let stage = texts.get_mut("first/stages/crossing.kdl").unwrap();
    let ask = "set bell_rung 1
        do {
            ask toll radio \"Do you pay?\" vote=#true near=10 no-result=stay {
                answer pay \"Yes, gladly.\" {
                    set bell_rung 0
                }
                answer stay \"No, thanks.\" {
                }
            }
        }
    }
    on when=\"answer(toll) == pay\" {
        hint \"Paid.\"";
    *stage = stage.replace("set bell_rung 1", ask);
    let mission = compiled(&texts).unwrap();
    let mut asked = Vec::new();
    for (_, rule) in mission.every_rule() {
        Step::walk(&rule.steps, &mut |step| {
            if let Step::Ask(ask) = step {
                asked.push((ask.is_voted, ask.near, ask.answers.len(), ask.answers[0].answer.steps.len()));
            }
        });
    }
    assert_eq!(asked, [(true, Some(Metres(10.0)), 2, 1)]);
    assert_eq!(Mission::load(&mission.save()), Ok(mission));
}

/// The full mission with a door before the bridge, these lines of leaves on its map and these lines more among its
/// things.
fn with_doors(leaves: &str, things: &str) -> Texts {
    let mut texts = full_texts();
    let points = texts.get_mut("maps/meadow/points.kdl").unwrap();
    points.push_str(leaves);
    let held = texts.get_mut("first/things.kdl").unwrap();
    held.push_str(&format!("door hut at=bridge\n{things}"));
    let mill = texts.get_mut("first/stages/mill.kdl").unwrap();
    *mill = mill.replace("        encounter defence\n", "        encounter defence\n        open hut\n        shut hut\n        lock hut\n        unlock hut\n");
    texts
}

const LEAF: &str = "leaf x=5 y=0 z=2 shut=90 open=0 width=1 height=2 model=pale\n";
/// The other leaf of a double door with [`LEAF`]: it shuts towards it from a hinge 2 m east of its own.
const MATE: &str = "leaf x=7 y=0 z=2 shut=270 open=0 width=1 height=2 model=old-right\n";

#[test]
fn a_door_its_leaf_and_its_words_are_compiled() {
    let mission = compiled(&with_doors(LEAF, "")).unwrap_or_else(|faults| panic!("{faults:?}"));
    let door = &mission.doors[&Name::new("hut").unwrap()];
    assert_eq!((door.starts_open, door.doorway(&mission.map)), (false, Some(Doorway { first: 0, second: None })));
    let mill = &mission.stages[&Name::new("mill").unwrap()];
    let words: Vec<DoorWord> = mill.rules[0]
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Deed(Deed::Door { word, .. }) => Some(*word),
            _ => None,
        })
        .collect();
    assert_eq!(words, [DoorWord::Open, DoorWord::Shut, DoorWord::Lock, DoorWord::Unlock]);
}

#[test]
fn a_door_has_a_leaf_of_its_own_with_no_carried_thing_where_it_stands() {
    let told = |leaves: &str, things: &str| {
        let Err(faults) = compiled(&with_doors(leaves, things)) else { panic!("it is compiled") };
        assert!(faults.iter().all(|fault| fault.starts_with("first/things.kdl:")), "{faults:?}");
        faults.join("\n")
    };
    let far = "leaf x=50 y=0 z=2 shut=90 open=0 width=1 height=2 model=pale\n";
    assert!(told(far, "").contains("the door 'hut' has no leaf"));
    assert!(told(LEAF, "door shed at=bridge\n").contains("is the door"));
    // The shut leaf goes east from its hinge, right past the point of the bridge, where the sack can lie.
    let across = "leaf x=4.5 y=0 z=0.5 shut=90 open=0 width=1 height=2 model=pale\n";
    assert!(told(across, "").contains("'sack' can lie at 'bridge'"));
}

#[test]
fn two_leaves_that_meet_are_one_door_with_both_their_places_clear() {
    let both = format!("{LEAF}{MATE}");
    let mission = compiled(&with_doors(&both, "")).unwrap_or_else(|faults| panic!("{faults:?}"));
    let door = &mission.doors[&Name::new("hut").unwrap()];
    assert_eq!(door.doorway(&mission.map), Some(Doorway { first: 0, second: Some(1) }));
    let second = compiled(&with_doors(&both, "door shed at=bridge\n"));
    assert!(second.is_err_and(|faults| faults.join("\n").contains("is the door")));
    // Only the second leaf, which leads west from its hinge, lies past the point of the bridge.
    let far = "leaf x=2.5 y=0 z=0.5 shut=90 open=0 width=1 height=2 model=pale\n";
    let near = "leaf x=4.5 y=0 z=0.5 shut=270 open=0 width=1 height=2 model=pale\n";
    let held = compiled(&with_doors(&format!("{far}{near}"), ""));
    assert!(held.is_err_and(|faults| faults.join("\n").contains("'sack' can lie at 'bridge'")));
}

#[test]
fn a_short_scene_shuts_its_doors_at_once_and_opens_them_as_any_story_does() {
    let mut texts = with_doors(LEAF, "");
    let shot = "shot close=baker for=4 {\n        shut hut\n        at 1 {\n            shut hut who=baker\n        }\n        open hut who=baker\n    }";
    let cutscene = format!("format 1\ncutscene arrival most=16 {{\n    actors baker\n    {shot}\n}}\n");
    texts.insert("first/scenes/arrival.kdl".to_owned(), cutscene);
    let mill = texts.get_mut("first/stages/mill.kdl").unwrap();
    *mill = mill.replace("play chat", "play chat\n        show arrival");
    let mission = compiled(&texts).unwrap_or_else(|faults| panic!("{faults:?}"));
    let mut words = Vec::new();
    Step::walk(&mission.cutscenes[&name("arrival")].shots[0].steps, &mut |step| {
        if let Step::Deed(Deed::Door { word, who, .. }) = step {
            words.push((*word, who.is_some()));
        }
    });
    assert_eq!(words, [(DoorWord::ShutAtOnce, true), (DoorWord::ShutAtOnce, false), (DoorWord::Open, true)]);
}
